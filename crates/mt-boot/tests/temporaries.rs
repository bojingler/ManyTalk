//! ADR-012 §7–§8 on the repository corpus (`corpus/`), with the real class contexts:
//!
//! - the corpus is converted: converting any method again changes nothing;
//! - it has no redundant snapshot plan left (`manytalk lint`, check `redundant-snapshot`);
//! - it compiles under its package policies to the bytecode of its `--to-classic` form
//!   compiled under `#classic`, except for the reclassified temporaries
//!   ([`mt_compiler::convert::equivalent_modulo_bindings`]): the migration changed what the
//!   temporaries are, never what the code does, and no loop was de-inlined.

use std::path::Path;

use mt_boot::{BootOptions, BootPlan};
use mt_compiler::convert::{
    ConvertMode, TextEdit, apply_edits, convert_method, equivalent_modulo_bindings,
};
use mt_compiler::plans::redundant_snapshots;
use mt_syntax::Span;
use mt_syntax::TemporariesPolicy;
use mt_syntax::tonel::{MethodDef, TonelFile, TonelPackage, parse_file, read_corpus};

/// The text of a file converted by `mode`, method by method.
fn converted(text: &str, methods: &[MethodDef], mode: ConvertMode) -> String {
    let mut edits: Vec<TextEdit> = Vec::new();
    for method in methods {
        let conversion = convert_method(&method.node, &method.source, mode).unwrap();
        edits.extend(conversion.edits.into_iter().map(|edit| TextEdit {
            span: Span::new(
                edit.span.start + method.source_offset,
                edit.span.end + method.source_offset,
            ),
            text: edit.text,
        }));
    }
    edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
    apply_edits(text, &edits)
}

/// The package in its classic form: every file converted `--to-classic`, compiled `#classic`.
fn classic_form(package: &TonelPackage) -> TonelPackage {
    let mut classic = package.clone();
    classic.temporaries = TemporariesPolicy::Classic;
    for class in &mut classic.classes {
        let text = converted(&class.source, &class.methods, ConvertMode::ToClassic);
        match parse_file(&class.path, &text).unwrap_or_else(|e| panic!("{e}")) {
            TonelFile::Class(parsed) => *class = *parsed,
            _ => panic!("{} is no longer a class file", class.path.display()),
        }
    }
    for extension in &mut classic.extensions {
        let text = converted(
            &extension.source,
            &extension.methods,
            ConvertMode::ToClassic,
        );
        match parse_file(&extension.path, &text).unwrap_or_else(|e| panic!("{e}")) {
            TonelFile::Extension(parsed) => *extension = parsed,
            _ => panic!(
                "{} is no longer an extension file",
                extension.path.display()
            ),
        }
    }
    classic
}

#[test]
fn the_corpus_is_converted_and_equals_its_classic_form() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !root.is_dir() {
        println!("skipped: {} is not a directory", root.display());
        return;
    }
    let packages = read_corpus(&root).unwrap_or_else(|e| panic!("{e}"));
    let mut methods = 0usize;
    for package in &packages {
        for (path, methods_of_file) in package
            .classes
            .iter()
            .map(|c| (&c.path, &c.methods))
            .chain(package.extensions.iter().map(|e| (&e.path, &e.methods)))
        {
            for method in methods_of_file {
                methods += 1;
                let conversion = convert_method(
                    &method.node,
                    &method.source,
                    ConvertMode::ToImmutable { initialised: false },
                )
                .unwrap();
                assert!(
                    !conversion.changes(),
                    "{}: {} is not converted: {:?}",
                    path.display(),
                    method.selector,
                    conversion.marked
                );
            }
        }
    }
    let options = BootOptions::default();
    let plan = BootPlan::build(&packages, &options);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    for planned in &plan.methods {
        let node = mt_syntax::parse_method(&planned.source).unwrap();
        let findings = redundant_snapshots(&node, &planned.source, &planned.method).unwrap();
        assert!(
            findings.is_empty(),
            "{}: {} names immutable bindings in a snapshot plan: {:?}",
            planned.path.display(),
            planned.selector,
            findings
        );
    }
    let classic: Vec<TonelPackage> = packages.iter().map(classic_form).collect();
    let classic_plan = BootPlan::build(&classic, &options);
    assert!(classic_plan.is_ok(), "{:#?}", classic_plan.errors);
    assert_eq!(plan.methods.len(), classic_plan.methods.len());
    let mut reclassified = 0usize;
    for (immutable, classic) in plan.methods.iter().zip(&classic_plan.methods) {
        assert_eq!(
            (
                &immutable.class_name,
                immutable.class_side,
                &immutable.selector
            ),
            (&classic.class_name, classic.class_side, &classic.selector)
        );
        if let Err(difference) = equivalent_modulo_bindings(&classic.method, &immutable.method) {
            panic!(
                "{}>>{}: the #immutable compile differs from the classic form: {difference}\n{}",
                immutable.class_name, immutable.selector, immutable.source
            );
        }
        reclassified += immutable
            .method
            .temps
            .iter()
            .zip(&classic.method.temps)
            .filter(|(a, b)| a.kind != b.kind)
            .count();
    }
    println!(
        "{} methods: converted, no redundant plan, {} equal to their classic form ({reclassified} method-level slots are bindings instead of cells)",
        methods,
        plan.methods.len()
    );
}
