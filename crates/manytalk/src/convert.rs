//! `manytalk convert`: the source converter of ADR-012 §7 over Tonel packages.
//!
//! Every method of every class and extension file is converted by
//! [`mt_compiler::convert::convert_method`] (textual edits from the span-carrying AST and the
//! compiler's own analysis); the edits are moved to file offsets and applied per file. Package
//! manifests are not touched. The converted text of every changed file is read back and, for
//! the `#immutable` direction, every method is analysed again: a remaining violation is a
//! converter defect and nothing is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mt_compiler::TemporariesPolicy;
use mt_compiler::bindings::analyse_method;
use mt_compiler::convert::{ConvertMode, MarkReason, TextEdit, apply_edits, convert_method};
use mt_syntax::tonel::parse_file;

use crate::packages::{file_edits, package_dirs, position, read_packages, source_files};

/// Help of `manytalk convert`.
pub const CONVERT_USAGE: &str = "\
Usage: manytalk convert <dir> [--in-place | --out <dir>] [--to-classic] [--initialised] [--verbose]

Converts the methods of the Tonel packages in <dir> (a corpus or one package directory)
between classic temporaries and the ADR-012 default, method by method, with the compiler's own
analysis. To #immutable (the default direction) a plain temporary that is reassigned, assigned
inside a block or an expression, read or captured before its assignment, never assigned, or
captured in a loop body the classic compile shares between iterations, is marked `var`; every
other temporary stays an assign-once binding and nothing else changes. Converting converted
code changes nothing. Package manifests are not touched.

Without --in-place or --out nothing is written: the changes are listed and counted.

Options:
  --in-place                 rewrite the changed files
  --out <dir>                write a converted copy of the packages (all their files) to <dir>
  --to-classic               the inverse: drop `var` markers and expand `| x := e |` into
                             `| x | x := e.` (for export; round-trips with the default direction)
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
}

/// Runs `manytalk convert`.
pub fn run(args: &ConvertArgs) -> ExitCode {
    let packages = match read_packages(&args.dir) {
        Ok(packages) => packages,
        Err(error) => {
            eprintln!("manytalk convert: {error}");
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
    // (file, new text) for every changed file.
    let mut rewritten: Vec<(PathBuf, String)> = Vec::new();
    let mut failures = 0usize;
    for package in &packages {
        if package.temporaries == TemporariesPolicy::Classic {
            totals.classic_packages.push(package.name.clone());
        }
        for file in source_files(package) {
            let mut edits: Vec<TextEdit> = Vec::new();
            for method in file.methods {
                totals.methods += 1;
                let conversion = convert_method(&method.node, &method.source, mode);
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
                        println!("{at}: var {} ({reason})", marked.name);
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
                eprintln!("manytalk convert: {problem}");
                failures += 1;
                continue;
            }
            totals.changed_files += 1;
            rewritten.push((file.path.to_path_buf(), text));
        }
    }
    report(&totals, mode, &rewritten, args);
    if failures > 0 {
        eprintln!("manytalk convert: {failures} file(s) failed the check; nothing written");
        return ExitCode::from(1);
    }
    if args.in_place {
        for (path, text) in &rewritten {
            if let Err(error) = std::fs::write(path, text) {
                eprintln!("manytalk convert: cannot write {}: {error}", path.display());
                return ExitCode::from(1);
            }
        }
        println!("rewrote {} file(s) in place", rewritten.len());
    } else if let Some(out) = &args.out {
        match write_copy(&args.dir, out, &rewritten) {
            Ok(files) => println!("wrote {files} file(s) to {}", out.display()),
            Err(error) => {
                eprintln!("manytalk convert: {error}");
                return ExitCode::from(1);
            }
        }
    } else if !rewritten.is_empty() {
        println!("dry run: nothing written (use --in-place or --out <dir>)");
    }
    ExitCode::SUCCESS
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
        if let Some(violation) =
            analyse_method(&method.node, TemporariesPolicy::Immutable).first_violation()
        {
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
            println!("{}: converted", path.display());
        }
    }
    println!(
        "{} methods read, {} changed in {} files",
        totals.methods, totals.changed_methods, totals.changed_files
    );
    match mode {
        ConvertMode::ToImmutable { initialised } => {
            let marked: usize = totals.marked.values().sum();
            println!(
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
                println!("  var: {reason:<40} {count}");
            }
            if totals.unused > 0 {
                println!(
                    "  ({} of the unassigned temporaries are never read)",
                    totals.unused
                );
            }
            if !totals.classic_packages.is_empty() {
                println!(
                    "note: {} declare #temporaries : #classic; the converted sources also compile under #immutable — remove the key to adopt the default",
                    totals.classic_packages.join(", ")
                );
            }
        }
        ConvertMode::ToClassic => println!(
            "{} `var` markers removed, {} initialisers expanded into statements",
            totals.unmarked, totals.expanded
        ),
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
