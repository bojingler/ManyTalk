//! Acceptance for M1b slice 1: the repository corpus (`corpus/`) reads without error and every
//! method compiles in its class context; prints the summary. Passes trivially only while the
//! corpus directory is missing or empty.

use std::path::Path;

use mt_boot::{BootOptions, plan_corpus};

#[test]
fn repository_corpus_plans() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !root.is_dir() {
        println!("skipped: {} is not a directory", root.display());
        return;
    }
    let plan =
        plan_corpus(&root, &BootOptions::default()).unwrap_or_else(|error| panic!("{error}"));
    if plan.packages.is_empty() {
        println!("skipped: no packages under {}", root.display());
        return;
    }
    println!(
        "{}: {} (corpus hash {})",
        root.display(),
        plan.summary,
        plan.corpus_hash_hex()
    );
    for error in &plan.errors {
        println!("  {error}");
    }
    for class in &plan.classes {
        println!(
            "  {} < {} [{}] instance {:?} class-side {:?}",
            class.name,
            class.superclass.as_deref().unwrap_or("nil"),
            class.package,
            class.layout.instance,
            class.layout.class_side
        );
    }
    assert!(
        plan.is_ok(),
        "{} methods of the corpus do not compile or the hierarchy is inconsistent",
        plan.errors.len()
    );
}
