//! Tonel package directories for the source-level commands (`convert`, `lint`, `inspect
//! <corpus-dir>`): which directories are packages, the per-file mapping of method edits to file
//! offsets, and the corpus report with each package's temporaries policy (ADR-012 §6) and
//! class-variables policy (ADR-014 §6) and the class-side variables declared with a form —
//! `var` (ADR-014 §2), `local`, `dynamic` and `once` with their rules (ADR-021 F.1).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mt_compiler::convert::TextEdit;
use mt_syntax::tonel::{MethodDef, TonelError, TonelPackage, read_corpus, read_package};
use mt_syntax::{ClassSideForm, Span};

/// The package directories of `dir`: `dir` itself when it holds a `package.st`, otherwise its
/// subdirectories that do, sorted by name.
pub fn package_dirs(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if dir.join("package.st").is_file() {
        return Ok(vec![dir.to_path_buf()]);
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("cannot read directory {}: {error}", dir.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("package.st").is_file())
        .collect();
    dirs.sort();
    if dirs.is_empty() {
        return Err(format!(
            "{} is neither a package directory nor a corpus of packages",
            dir.display()
        ));
    }
    Ok(dirs)
}

/// Reads every package of `dir` (see [`package_dirs`]) without ordering them.
pub fn read_packages(dir: &Path) -> Result<Vec<TonelPackage>, String> {
    package_dirs(dir)?
        .iter()
        .map(|package| read_package(package).map_err(|error: TonelError| error.to_string()))
        .collect()
}

/// One source file of a package with its methods.
pub struct SourceFile<'p> {
    /// The file.
    pub path: &'p Path,
    /// Its text.
    pub text: &'p str,
    /// Its methods.
    pub methods: &'p [MethodDef],
}

/// The class and extension files of a package, in file order.
pub fn source_files(package: &TonelPackage) -> Vec<SourceFile<'_>> {
    let classes = package.classes.iter().map(|class| SourceFile {
        path: &class.path,
        text: &class.source,
        methods: &class.methods,
    });
    let extensions = package.extensions.iter().map(|extension| SourceFile {
        path: &extension.path,
        text: &extension.source,
        methods: &extension.methods,
    });
    classes.chain(extensions).collect()
}

/// Moves the edits of one method's source to file offsets.
pub fn file_edits(method: &MethodDef, edits: &[TextEdit]) -> Vec<TextEdit> {
    edits
        .iter()
        .map(|edit| TextEdit {
            span: Span::new(
                edit.span.start + method.source_offset,
                edit.span.end + method.source_offset,
            ),
            text: edit.text.clone(),
        })
        .collect()
}

/// `path:line:column` of a file offset.
pub fn position(path: &Path, text: &str, offset: usize) -> String {
    let (line, column) = Span::new(offset, offset).line_column(text);
    format!("{}:{line}:{column}", path.display())
}

/// `manytalk inspect <corpus-dir>`: the packages in load order with their temporaries policy
/// (ADR-012 §6), class-variables policy (ADR-014 §6), classes, methods and requirements, and the
/// class-side variables declared with a form — one line per form, `var`, `local`, `dynamic` and
/// `once`, each entry `Class.name` with its rule when it has one (ADR-021 F.1).
pub fn inspect_corpus(dir: &Path) -> ExitCode {
    let packages = match read_corpus(dir) {
        Ok(packages) => packages,
        Err(error) => {
            errln!("manytalk inspect: {error}");
            return ExitCode::from(1);
        }
    };
    outln!("{}:", dir.display());
    outln!(
        "  {:<28} {:<11} {:<14} {:>7} {:>8}  requires",
        "package",
        "temporaries",
        "classVariables",
        "classes",
        "methods"
    );
    for package in &packages {
        outln!(
            "  {:<28} {:<11} {:<14} {:>7} {:>8}  {}",
            package.name,
            format!("#{}", package.temporaries.symbol()),
            format!("#{}", package.class_variables.symbol()),
            package.classes.len(),
            package.method_count(),
            package.requires.join(" ")
        );
    }
    let classic: Vec<&str> = packages
        .iter()
        .filter(|p| p.temporaries == mt_syntax::TemporariesPolicy::Classic)
        .map(|p| p.name.as_str())
        .collect();
    outln!(
        "packages:         {} ({} under #classic{}{})",
        packages.len(),
        classic.len(),
        if classic.is_empty() { "" } else { ": " },
        classic.join(", ")
    );
    let classic_class_variables: Vec<&str> = packages
        .iter()
        .filter(|p| p.class_variables == mt_syntax::ClassVariablesPolicy::Classic)
        .map(|p| p.name.as_str())
        .collect();
    outln!(
        "class variables:  {} package(s) under #classic{}{}",
        classic_class_variables.len(),
        if classic_class_variables.is_empty() {
            ""
        } else {
            ": "
        },
        classic_class_variables.join(", ")
    );
    for form in [
        ClassSideForm::Var,
        ClassSideForm::Local,
        ClassSideForm::Dynamic,
        ClassSideForm::Once,
    ] {
        let declarations: Vec<String> = packages
            .iter()
            .flat_map(|p| &p.classes)
            .flat_map(|class| {
                class
                    .class_side
                    .iter()
                    .filter(move |d| d.form == form)
                    .map(move |d| match &d.rule {
                        Some(rule) => format!("{}.{} := {}", class.name, d.name, rule.source),
                        None => format!("{}.{}", class.name, d.name),
                    })
            })
            .collect();
        outln!(
            "{:<20}{}{}",
            format!("{} class-side:", form.symbol()),
            declarations.len(),
            if declarations.is_empty() {
                String::new()
            } else {
                format!(" ({})", declarations.join(" "))
            }
        );
    }
    outln!(
        "methods:          {} in {} classes",
        packages
            .iter()
            .map(TonelPackage::method_count)
            .sum::<usize>(),
        packages.iter().map(|p| p.classes.len()).sum::<usize>()
    );
    ExitCode::SUCCESS
}
