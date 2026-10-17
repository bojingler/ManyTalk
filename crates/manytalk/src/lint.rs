//! `manytalk lint`: source checks over a compiled corpus. One check exists, `redundant-snapshot`
//! (ADR-012 §4, §7): a snapshot-plan entry (`futureSnapshotting:`, `asSafeCallableSnapshotting:`,
//! `execute:snapshotting:`, `on:snapshotting:`, the `snapshotting:` keyword of any plan message)
//! that names an immutable binding. The runtime accepts such an entry — the copy it asks for is
//! the import of the binding anyway — so the check reports rather than rejects; `--fix` removes
//! the entries, turning an empty plan into the plain message where the corpus defines one
//! ([`mt_compiler::plans`]).
//!
//! The corpus is planned exactly as `manytalk build` plans it (each package under its
//! temporaries policy), so every finding is decided by the capture manifest the runtime would
//! see. A corpus that does not compile is reported and not checked.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use mt_boot::{BootOptions, BootPlan};
use mt_compiler::convert::{TextEdit, apply_edits};
use mt_compiler::plans::redundant_snapshots;
use mt_syntax::tonel::read_corpus;

use crate::packages::{file_edits, position, source_files};
use crate::session::primitive_effects;

/// Help of `manytalk lint`.
pub const LINT_USAGE: &str = "\
Usage: manytalk lint <corpus-dir> [--fix]

Compiles the corpus as `manytalk build` does and reports, as file:line:column, every
snapshot-plan entry that names an immutable binding (check `redundant-snapshot`, ADR-012 §4):
`futureSnapshotting:`, `asSafeCallableSnapshotting:`, `execute:snapshotting:`,
`on:snapshotting:` and the `snapshotting:` keyword of any plan message whose block is a literal.
Such an entry is accepted at run time and changes nothing. Exit status 1 when there are
findings (0 after --fix).

Options:
  --fix                      remove the redundant entries; an empty plan becomes the plain message
                             (futureSnapshotting: #() → future, asSafeCallableSnapshotting: #() →
                             asSafeCallable, execute: b snapshotting: #() → execute: b, ...)
";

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

/// Runs `manytalk lint`.
pub fn run(args: &LintArgs) -> ExitCode {
    let packages = match read_corpus(&args.corpus) {
        Ok(packages) => packages,
        Err(error) => {
            eprintln!("manytalk lint: {error}");
            return ExitCode::from(1);
        }
    };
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
        return ExitCode::from(1);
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
    let mut findings = 0usize;
    let mut fixed_files = 0usize;
    for package in &packages {
        for file in source_files(package) {
            let mut edits: Vec<TextEdit> = Vec::new();
            for method in file.methods {
                let key = (
                    file.path.to_path_buf(),
                    method.class_side,
                    method.selector.clone(),
                );
                let Some(compiled) = compiled.get(&key) else {
                    continue;
                };
                for finding in redundant_snapshots(&method.node, &method.source, compiled) {
                    findings += 1;
                    let at = position(
                        file.path,
                        file.text,
                        method.source_offset + finding.plan.start,
                    );
                    println!(
                        "{at}: redundant-snapshot: {} names the immutable binding{} {}; {}",
                        finding.selector,
                        if finding.redundant.len() == 1 {
                            ""
                        } else {
                            "s"
                        },
                        finding.redundant.join(", "),
                        if finding.remaining.is_empty() {
                            format!("write {}", finding.replacement)
                        } else {
                            format!("keep {}", finding.replacement)
                        }
                    );
                    edits.extend(file_edits(method, std::slice::from_ref(&finding.fix)));
                }
            }
            if args.fix && !edits.is_empty() {
                edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
                let text = apply_edits(file.text, &edits);
                if let Err(error) = std::fs::write(file.path, text) {
                    eprintln!(
                        "manytalk lint: cannot write {}: {error}",
                        file.path.display()
                    );
                    return ExitCode::from(1);
                }
                fixed_files += 1;
            }
        }
    }
    println!(
        "{} methods checked: {findings} redundant snapshot plan{}",
        plan.methods.len(),
        if findings == 1 { "" } else { "s" }
    );
    if args.fix {
        println!("fixed {findings} plan(s) in {fixed_files} file(s)");
        return ExitCode::SUCCESS;
    }
    if findings > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
