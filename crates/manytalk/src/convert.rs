//! `manytalk convert`: the source converter of ADR-012 §7 and ADR-014 §6 over Tonel packages.
//!
//! Every method of every class and extension file is converted by
//! [`mt_compiler::convert::convert_method`] (textual edits from the span-carrying AST and the
//! compiler's own analysis); the edits are moved to file offsets and applied per file. The
//! class-side declarations of the class headers are converted by
//! [`mt_compiler::class_side::convert_class_side`] over all the packages at once (a class
//! variable may be assigned by a subclass or an extension in another package). Package manifests
//! are not touched. The converted text of every changed file is read back and, for the
//! `#immutable` direction, every method is analysed again and the class-side scan is run again
//! over the converted packages: a remaining violation is a converter defect and nothing is
//! written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mt_compiler::TemporariesPolicy;
use mt_compiler::bindings::analyse_method;
use mt_compiler::class_side::convert_class_side;
use mt_compiler::convert::{ConvertMode, MarkReason, TextEdit, apply_edits, convert_method};
use mt_syntax::ClassVariablesPolicy;
use mt_syntax::tonel::{ClassSideList, TonelFile, TonelPackage, parse_file};

use crate::packages::{file_edits, package_dirs, position, read_packages, source_files};

/// Help of `manytalk convert`.
pub const CONVERT_USAGE: &str = "\
Usage: manytalk convert <dir> [--in-place | --out <dir>] [--to-classic] [--initialised] [--verbose]

Converts the Tonel packages in <dir> (a corpus or one package directory) between classic
Smalltalk and the ManyTalk defaults, with the compiler's own analysis. To #immutable (the
default direction) a plain temporary that is reassigned, assigned inside a block or an
expression, read or captured before its assignment, never assigned, or captured in a loop body
the classic compile shares between iterations, is marked `var` (ADR-012); so is a class
variable or class-side instance variable that a method of its class, of a subclass or of an
extension assigns outside a class-side `initialize` (ADR-014: the rest are sealed after the
boot phase). Every other temporary stays an assign-once binding, every other class-side
variable a constant, and nothing else changes. Converting converted code changes nothing.
Package manifests are not touched.

Without --in-place or --out nothing is written: the changes are listed and counted.

Options:
  --in-place                 rewrite the changed files
  --out <dir>                write a converted copy of the packages (all their files) to <dir>
  --to-classic               the inverse: drop `var` markers (temporaries and class-side
                             declarations) and expand `| x := e |` into `| x | x := e.` (for
                             export; round-trips with the default direction)
  --initialised              also fold a scope's first binding statement into `| x := e |`
  --verbose                  list every marked temporary with its reason
";

/// Arguments of `manytalk convert`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConvertArgs {
    /// The corpus or package directory.
    pub dir: PathBuf,
    /// `--in-place`.
    pub in_place: bool,
    /// `--out`.
    pub out: Option<PathBuf>,
    /// `--to-classic`.
    pub to_classic: bool,
    /// `--initialised`.
    pub initialised: bool,
    /// `--verbose`.
    pub verbose: bool,
}

/// Parses the arguments after `convert`; `Ok(None)` asks for the help text.
pub fn parse(args: &[&String]) -> Result<Option<ConvertArgs>, String> {
    let mut parsed = ConvertArgs::default();
    let mut dir = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--in-place" => parsed.in_place = true,
            "--out" | "-o" => {
                i += 1;
                let value = args.get(i).ok_or("--out needs a directory")?;
                parsed.out = Some(PathBuf::from(value.as_str()));
            }
            "--to-classic" => parsed.to_classic = true,
            "--initialised" | "--initialized" => parsed.initialised = true,
            "--verbose" | "-v" => parsed.verbose = true,
            "--help" | "-h" => return Ok(None),
            flag if flag.starts_with('-') => {
                return Err(format!("unknown convert option `{flag}`"));
            }
            path => {
                if dir.is_some() {
                    return Err(format!("unexpected argument `{path}`"));
                }
                dir = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }
    parsed.dir = dir.ok_or("convert needs a corpus or package directory")?;
    if parsed.in_place && parsed.out.is_some() {
        return Err("convert takes --in-place or --out, not both".to_string());
    }
    if parsed.to_classic && parsed.initialised {
        return Err(
            "--initialised folds statements; it does not apply with --to-classic".to_string(),
        );
    }
    Ok(Some(parsed))
}

#[derive(Default)]
struct Totals {
    methods: usize,
    changed_methods: usize,
    changed_files: usize,
    marked: BTreeMap<String, usize>,
    unused: usize,
    conforming: usize,
    folded: usize,
    unmarked: usize,
    expanded: usize,
    classic_packages: Vec<String>,
    class_side_marked: usize,
    class_side_constants: usize,
    class_side_unmarked: usize,
    classic_class_variables: Vec<String>,
}

/// Runs `manytalk convert`.
pub fn run(args: &ConvertArgs) -> ExitCode {
    let packages = match read_packages(&args.dir) {
        Ok(packages) => packages,
        Err(error) => {
            errln!("manytalk convert: {error}");
            return ExitCode::from(1);
        }
    };
    let mode = if args.to_classic {
        ConvertMode::ToClassic
    } else {
        ConvertMode::ToImmutable {
            initialised: args.initialised,
        }
    };
    let mut totals = Totals::default();
    // ADR-014 §6: the class-side declarations, over every package at once.
    let class_side = match convert_class_side(&packages, mode) {
        Ok(class_side) => class_side,
        Err(no_stack) => {
            errln!("manytalk convert: {no_stack}; nothing converted");
            return ExitCode::from(1);
        }
    };
    totals.class_side_marked = class_side.marked.len();
    totals.class_side_constants = class_side.constants;
    totals.class_side_unmarked = class_side.unmarked;
    if args.verbose {
        for mark in &class_side.marked {
            let list = match mark.declaration.list {
                ClassSideList::ClassVars => "class variable",
                ClassSideList::ClassInstVars => "class-side instance variable",
            };
            let declared = position(
                &mark.path,
                source_text(&packages, &mark.path),
                mark.declaration.span.start,
            );
            let assigned = position(
                &mark.writer_path,
                source_text(&packages, &mark.writer_path),
                mark.writer_span.start,
            );
            outln!(
                "{declared}: var {} ({list} assigned outside the class-side initialize, in {} at {assigned})",
                mark.declaration.name,
                mark.writer
            );
        }
    }
    // (file, new text) for every changed file.
    let mut rewritten: Vec<(PathBuf, String)> = Vec::new();
    let mut failures = 0usize;
    // Methods that were not looked at.
    let mut left = 0usize;
    for package in &packages {
        if package.temporaries == TemporariesPolicy::Classic {
            totals.classic_packages.push(package.name.clone());
        }
        if package.class_variables == ClassVariablesPolicy::Classic {
            totals.classic_class_variables.push(package.name.clone());
        }
        for file in source_files(package) {
            let mut edits: Vec<TextEdit> = class_side.edits_for(file.path).cloned().collect();
            for method in file.methods {
                totals.methods += 1;
                let conversion = match convert_method(&method.node, &method.source, mode) {
                    Ok(conversion) => conversion,
                    Err(no_stack) => {
                        errln!(
                            "manytalk convert: {}: {} is not converted: {no_stack}",
                            position(file.path, file.text, method.source_offset),
                            method.selector
                        );
                        left += 1;
                        continue;
                    }
                };
                totals.conforming += conversion.conforming;
                totals.folded += conversion.folded;
                totals.unmarked += conversion.unmarked;
                totals.expanded += conversion.expanded;
                for marked in &conversion.marked {
                    let reason = match marked.reason {
                        MarkReason::Rule(rule) => rule.name().to_string(),
                        MarkReason::LoopShared => {
                            "captured in a re-executed inlined block".to_string()
                        }
                    };
                    if args.verbose {
                        let at = position(
                            file.path,
                            file.text,
                            method.source_offset + marked.declaration.start,
                        );
                        outln!("{at}: var {} ({reason})", marked.name);
                    }
                    if !marked.read
                        && marked.reason
                            == MarkReason::Rule(mt_compiler::PolicyRule::UnassignedBinding)
                    {
                        totals.unused += 1;
                    }
                    *totals.marked.entry(reason).or_default() += 1;
                }
                if conversion.changes() {
                    totals.changed_methods += 1;
                    edits.extend(file_edits(method, &conversion.edits));
                }
            }
            if edits.is_empty() {
                continue;
            }
            edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
            let text = apply_edits(file.text, &edits);
            if let Err(problem) = check(file.path, &text, mode) {
                errln!("manytalk convert: {problem}");
                failures += 1;
                continue;
            }
            totals.changed_files += 1;
            rewritten.push((file.path.to_path_buf(), text));
        }
    }
    if failures == 0
        && matches!(mode, ConvertMode::ToImmutable { .. })
        && let Err(problem) = check_class_side(&packages, &rewritten)
    {
        errln!("manytalk convert: {problem}");
        failures += 1;
    }
    report(&totals, mode, &rewritten, args);
    if left > 0 {
        errln!("manytalk convert: {left} method(s) not converted; nothing written");
        return ExitCode::from(1);
    }
    if failures > 0 {
        errln!("manytalk convert: {failures} file(s) failed the check; nothing written");
        return ExitCode::from(1);
    }
    if args.in_place {
        for (path, text) in &rewritten {
            if let Err(error) = std::fs::write(path, text) {
                errln!("manytalk convert: cannot write {}: {error}", path.display());
                return ExitCode::from(1);
            }
        }
        outln!("rewrote {} file(s) in place", rewritten.len());
    } else if let Some(out) = &args.out {
        match write_copy(&args.dir, out, &rewritten) {
            Ok(files) => outln!("wrote {files} file(s) to {}", out.display()),
            Err(error) => {
                errln!("manytalk convert: {error}");
                return ExitCode::from(1);
            }
        }
    } else if !rewritten.is_empty() {
        outln!("dry run: nothing written (use --in-place or --out <dir>)");
    }
    ExitCode::SUCCESS
}

/// The text of a class or extension file of `packages`.
fn source_text<'p>(packages: &'p [TonelPackage], path: &Path) -> &'p str {
    packages
        .iter()
        .flat_map(source_files)
        .find(|file| file.path == path)
        .map_or("", |file| file.text)
}

/// ADR-014 §6 on the converted packages: the class-side scan finds nothing more to mark.
fn check_class_side(
    packages: &[TonelPackage],
    rewritten: &[(PathBuf, String)],
) -> Result<(), String> {
    let mut converted = packages.to_vec();
    for (path, text) in rewritten {
        let file = parse_file(path, text).map_err(|error| {
            format!("converted text does not read back ({error}); this is a converter defect")
        })?;
        for package in &mut converted {
            match &file {
                TonelFile::Class(class) => {
                    if let Some(slot) = package.classes.iter_mut().find(|c| c.path == *path) {
                        *slot = (**class).clone();
                    }
                }
                TonelFile::Extension(extension) => {
                    if let Some(slot) = package.extensions.iter_mut().find(|e| e.path == *path) {
                        *slot = extension.clone();
                    }
                }
                TonelFile::Package(_) => {}
            }
        }
    }
    let again = convert_class_side(&converted, ConvertMode::ToImmutable { initialised: false })
        .map_err(|no_stack| no_stack.to_string())?;
    match again.marked.first() {
        None => Ok(()),
        Some(mark) => Err(format!(
            "{}: {} still needs `var` after conversion (assigned in {}); this is a converter defect",
            mark.path.display(),
            mark.declaration.name,
            mark.writer
        )),
    }
}

/// Reads a converted file back; in the `#immutable` direction every method must satisfy
/// ADR-012 §2.
fn check(path: &Path, text: &str, mode: ConvertMode) -> Result<(), String> {
    let file = parse_file(path, text).map_err(|error| {
        format!("converted text does not read back ({error}); this is a converter defect")
    })?;
    if matches!(mode, ConvertMode::ToClassic) {
        return Ok(());
    }
    let methods = match &file {
        mt_syntax::tonel::TonelFile::Class(class) => class.methods.as_slice(),
        mt_syntax::tonel::TonelFile::Extension(extension) => extension.methods.as_slice(),
        mt_syntax::tonel::TonelFile::Package(_) => &[],
    };
    for method in methods {
        let analysis = analyse_method(&method.node, TemporariesPolicy::Immutable)
            .map_err(|no_stack| no_stack.to_string())?;
        if let Some(violation) = analysis.first_violation() {
            return Err(format!(
                "{}: {} still breaks the rule after conversion ({}); this is a converter defect",
                position(path, text, method.source_offset + violation.span.start),
                method.selector,
                violation.message
            ));
        }
    }
    Ok(())
}

fn report(totals: &Totals, mode: ConvertMode, rewritten: &[(PathBuf, String)], args: &ConvertArgs) {
    if !args.verbose {
        for (path, _) in rewritten {
            outln!("{}: converted", path.display());
        }
    }
    outln!(
        "{} methods read, {} changed in {} files",
        totals.methods,
        totals.changed_methods,
        totals.changed_files
    );
    match mode {
        ConvertMode::ToImmutable { initialised } => {
            let marked: usize = totals.marked.values().sum();
            outln!(
                "temporaries: {marked} marked `var`, {} left as assign-once bindings{}",
                totals.conforming,
                if initialised {
                    format!(
                        ", {} first statements folded into initialisers",
                        totals.folded
                    )
                } else {
                    String::new()
                }
            );
            for (reason, count) in &totals.marked {
                outln!("  var: {reason:<40} {count}");
            }
            if totals.unused > 0 {
                outln!(
                    "  ({} of the unassigned temporaries are never read)",
                    totals.unused
                );
            }
            if !totals.classic_packages.is_empty() {
                outln!(
                    "note: {} declare #temporaries : #classic; the converted sources also compile under #immutable — remove the key to adopt the default",
                    totals.classic_packages.join(", ")
                );
            }
            outln!(
                "class-side variables: {} marked `var` (assigned outside the class-side initialize), {} left constants (sealed after the boot phase)",
                totals.class_side_marked,
                totals.class_side_constants
            );
            if !totals.classic_class_variables.is_empty() {
                outln!(
                    "note: {} declare #classVariables : #classic; the converted sources also run sealed — remove the key to adopt the default",
                    totals.classic_class_variables.join(", ")
                );
            }
        }
        ConvertMode::ToClassic => {
            outln!(
                "{} `var` markers removed, {} initialisers expanded into statements",
                totals.unmarked,
                totals.expanded
            );
            outln!(
                "class-side variables: {} `var` markers removed",
                totals.class_side_unmarked
            );
        }
    }
}

/// Writes the packages of `root` to `out`, the rewritten files with their new text and every
/// other file of a package directory as it is.
fn write_copy(root: &Path, out: &Path, rewritten: &[(PathBuf, String)]) -> Result<usize, String> {
    let single = root.join("package.st").is_file();
    let mut files = 0;
    for dir in package_dirs(root)? {
        let target_dir = if single {
            out.to_path_buf()
        } else {
            out.join(dir.file_name().unwrap_or_default())
        };
        std::fs::create_dir_all(&target_dir)
            .map_err(|error| format!("cannot create {}: {error}", target_dir.display()))?;
        let entries = std::fs::read_dir(&dir)
            .map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let target = target_dir.join(entry.file_name());
            match rewritten.iter().find(|(file, _)| *file == path) {
                Some((_, text)) => std::fs::write(&target, text),
                None => std::fs::copy(&path, &target).map(|_| ()),
            }
            .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
            files += 1;
        }
    }
    Ok(files)
}
