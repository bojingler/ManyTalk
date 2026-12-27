//! Property tests over the local Pharo 12 `.sources` file. Set `MANYTALK_PHARO_SOURCES` to the
//! file's path; without it each test prints "skipped".
//!
//! - [`every_pharo_method_compiles_or_fails_by_policy`]: under the `#classic` policy every
//!   method either compiles or fails with a ManyTalk-policy or undeclared-variable error, and
//!   the compiler never panics (M1b).
//! - [`converted_pharo_methods_compile_as_bindings`] (ADR-012 §8): every method that compiles
//!   under `#classic` is converted by [`mt_compiler::convert`] (in memory: the scratch copy),
//!   and the converted text compiles under `#immutable` with zero rejections, to bytecode
//!   identical to the classic compile except for the `TEMPS` kinds of the reclassified slots,
//!   the manifest classification of their captures and their store instructions
//!   ([`mt_compiler::convert::equivalent_modulo_bindings`]). It prints how many temporaries
//!   gained `var`, by reason.
//!
//! The methods are compiled against an empty [`ClassContext`] (so every instance-variable
//! reference is an undeclared variable) and [`PermissiveGlobals`] (every capitalised name is
//! a global). The counts are printed for the report.

use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::time::Instant;

use mt_compiler::bindings::{DeclarationForm, analyse_method};
use mt_compiler::convert::{
    ConvertMode, MarkReason, apply_edits, convert_method, equivalent_modulo_bindings,
};
use mt_compiler::{
    ClassContext, CompileErrorKind, CompileOptions, PermissiveGlobals, PolicyRule,
    TemporariesPolicy, compile_method_with,
};
use mt_syntax::chunk::{Chunk, ChunkReader};
use mt_syntax::parse_method;

#[derive(Default)]
struct Counts {
    methods: usize,
    parse_failures: usize,
    compiled: usize,
    policy: BTreeMap<PolicyRule, usize>,
    undeclared: usize,
    undeclared_var: usize,
    other: BTreeMap<String, usize>,
    panics: usize,
    blocks: usize,
    bytecodes: usize,
}

fn classic() -> CompileOptions {
    CompileOptions::with_temporaries(TemporariesPolicy::Classic)
}

#[test]
fn every_pharo_method_compiles_or_fails_by_policy() {
    let Ok(path) = std::env::var("MANYTALK_PHARO_SOURCES") else {
        println!("skipped: MANYTALK_PHARO_SOURCES is not set");
        return;
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let started = Instant::now();
    let mut counts = Counts::default();
    let mut samples: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut panic_samples: Vec<String> = Vec::new();
    // Silence the default hook while panics are being caught and counted.
    let previous_hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    for chunk in ChunkReader::new(&bytes) {
        let Chunk::Method {
            class_name,
            is_meta,
            source,
            ..
        } = chunk
        else {
            continue;
        };
        counts.methods += 1;
        let Ok(node) = parse_method(&source) else {
            counts.parse_failures += 1;
            continue;
        };
        let class = ClassContext::empty(class_name.clone(), is_meta);
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            compile_method_with(&node, &class, &PermissiveGlobals, classic())
        }));
        let reference = format!("{}>>{}", class.method_class_name(), node.selector);
        match outcome {
            Ok(Ok(method)) => {
                counts.compiled += 1;
                counts.blocks += method.blocks().len();
                counts.bytecodes += method.bytecodes.len();
            }
            Ok(Err(error)) => {
                let label = match error.kind {
                    CompileErrorKind::Policy(rule) => {
                        *counts.policy.entry(rule).or_default() += 1;
                        format!("policy: {}", rule.name())
                    }
                    CompileErrorKind::UndeclaredVariable => {
                        counts.undeclared += 1;
                        if error.message == "undeclared variable var" {
                            counts.undeclared_var += 1;
                        }
                        "undeclared".to_string()
                    }
                    other => {
                        *counts.other.entry(format!("{other:?}")).or_default() += 1;
                        format!("other: {other:?}")
                    }
                };
                let list = samples.entry(label).or_default();
                if list.len() < 3 {
                    list.push(format!("{reference}: {}", error.describe(&source)));
                }
            }
            Err(payload) => {
                counts.panics += 1;
                let message = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "non-string panic".to_string());
                if panic_samples.len() < 10 {
                    panic_samples.push(format!("{reference}: {message}\n{source}"));
                }
            }
        }
    }
    panic::set_hook(previous_hook);
    let elapsed = started.elapsed();
    let policy_total: usize = counts.policy.values().sum();
    let other_total: usize = counts.other.values().sum();
    println!(
        "{path}: {} methods ({} unparsable) in {elapsed:.2?} under #classic: {} compiled ({} blocks, {} bytecode bytes), {policy_total} policy-rejected, {} undeclared ({} of them a temporary named `var`, now the ADR-012 marker), {other_total} other, {} panics",
        counts.methods,
        counts.parse_failures,
        counts.compiled,
        counts.blocks,
        counts.bytecodes,
        counts.undeclared,
        counts.undeclared_var,
        counts.panics
    );
    for (rule, count) in &counts.policy {
        println!("  policy {:<28} {count}", rule.name());
    }
    for (kind, count) in &counts.other {
        println!("  other  {kind:<28} {count}");
    }
    for (label, list) in &samples {
        println!("  samples for {label}:");
        for sample in list {
            println!("    {}", sample.replace('\n', "\n      "));
        }
    }
    for sample in &panic_samples {
        println!("PANIC {sample}\n");
    }
    assert!(
        counts.methods > 100_000,
        "unexpectedly few methods: {}",
        counts.methods
    );
    assert_eq!(
        counts.panics, 0,
        "the compiler panicked on {} methods",
        counts.panics
    );
    assert_eq!(
        other_total, 0,
        "{other_total} methods failed with neither a policy nor an undeclared-variable error"
    );
    assert!(
        counts.policy.keys().all(|rule| !rule.is_binding_rule()),
        "a binding rule fired under #classic: {:?}",
        counts.policy
    );
}

#[derive(Default)]
struct ConversionCounts {
    methods: usize,
    compiled_classic: usize,
    converted_changed: usize,
    rejected: usize,
    differing: usize,
    temporaries: usize,
    plain: usize,
    marked: usize,
    by_reason: BTreeMap<String, usize>,
    unused: usize,
    classic_compile_failed: usize,
}

/// The ADR-012 §8 check; see the module documentation.
#[test]
fn converted_pharo_methods_compile_as_bindings() {
    let Ok(path) = std::env::var("MANYTALK_PHARO_SOURCES") else {
        println!("skipped: MANYTALK_PHARO_SOURCES is not set");
        return;
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let started = Instant::now();
    let mut counts = ConversionCounts::default();
    let mut samples: Vec<String> = Vec::new();
    let mut converted_sources = String::new();
    for chunk in ChunkReader::new(&bytes) {
        let Chunk::Method {
            class_name,
            is_meta,
            source,
            ..
        } = chunk
        else {
            continue;
        };
        counts.methods += 1;
        let Ok(node) = parse_method(&source) else {
            continue;
        };
        let class = ClassContext::empty(class_name.clone(), is_meta);
        let Ok(classic_method) = compile_method_with(&node, &class, &PermissiveGlobals, classic())
        else {
            continue;
        };
        counts.compiled_classic += 1;
        let analysis = analyse_method(&node, TemporariesPolicy::Immutable).unwrap();
        counts.temporaries += analysis.temporaries.len();
        counts.plain += analysis
            .temporaries
            .iter()
            .filter(|t| t.form == DeclarationForm::Plain)
            .count();
        let conversion = convert_method(
            &node,
            &source,
            ConvertMode::ToImmutable { initialised: false },
        )
        .unwrap();
        if conversion.classic_compile_failed {
            counts.classic_compile_failed += 1;
        }
        counts.marked += conversion.marked.len();
        for marked in &conversion.marked {
            let reason = match marked.reason {
                MarkReason::Rule(rule) => rule.name().to_string(),
                MarkReason::LoopShared => "captured in a re-executed inlined block".to_string(),
            };
            *counts.by_reason.entry(reason).or_default() += 1;
            if marked.reason == MarkReason::Rule(PolicyRule::UnassignedBinding) && !marked.read {
                counts.unused += 1;
            }
        }
        let converted = apply_edits(&source, &conversion.edits);
        if conversion.changes() {
            counts.converted_changed += 1;
        }
        if converted_sources.len() < 4_000_000 {
            converted_sources.push_str(&converted);
            converted_sources.push_str("\n!\n");
        }
        let reference = format!("{}>>{}", class.method_class_name(), node.selector);
        let converted_node = match parse_method(&converted) {
            Ok(node) => node,
            Err(error) => {
                counts.rejected += 1;
                if samples.len() < 10 {
                    samples.push(format!(
                        "{reference}: converted text does not parse: {}\n{converted}",
                        error.describe(&converted)
                    ));
                }
                continue;
            }
        };
        let immutable = match compile_method_with(
            &converted_node,
            &class,
            &PermissiveGlobals,
            CompileOptions::default(),
        ) {
            Ok(method) => method,
            Err(error) => {
                counts.rejected += 1;
                if samples.len() < 10 {
                    samples.push(format!(
                        "{reference}: rejected under #immutable: {}\n{converted}",
                        error.describe(&converted)
                    ));
                }
                continue;
            }
        };
        if let Err(difference) = equivalent_modulo_bindings(&classic_method, &immutable) {
            counts.differing += 1;
            if samples.len() < 10 {
                samples.push(format!(
                    "{reference}: bytecode differs: {difference}\n{converted}"
                ));
            }
        }
    }
    let elapsed = started.elapsed();
    let percent = |part: usize, whole: usize| 100.0 * part as f64 / whole.max(1) as f64;
    println!(
        "{path}: {} methods, {} compile under #classic; converted in memory and compiled under #immutable in {elapsed:.2?}: {} methods changed, {} rejected, {} with differing bytecode",
        counts.methods,
        counts.compiled_classic,
        counts.converted_changed,
        counts.rejected,
        counts.differing
    );
    println!(
        "  temporaries: {} declared ({} plain); {} gained `var` ({:.1} % of the plain ones), {} stay assign-once bindings; {} methods without the loop-shared check",
        counts.temporaries,
        counts.plain,
        counts.marked,
        percent(counts.marked, counts.plain),
        counts.plain - counts.marked,
        counts.classic_compile_failed
    );
    for (reason, count) in &counts.by_reason {
        println!("  var: {reason:<40} {count}");
    }
    println!(
        "  of the unassigned ones, {} are never read either (unused)",
        counts.unused
    );
    for sample in &samples {
        println!("SAMPLE {sample}\n");
    }
    if let Ok(dir) = std::env::var("MANYTALK_CONVERTED_SCRATCH") {
        let out = std::path::Path::new(&dir).join("pharo-converted-sample.st");
        std::fs::write(&out, &converted_sources).unwrap();
        println!(
            "  wrote a sample of the converted sources to {}",
            out.display()
        );
    }
    assert!(counts.compiled_classic > 80_000);
    assert_eq!(
        counts.rejected, 0,
        "{} converted methods were rejected",
        counts.rejected
    );
    assert_eq!(
        counts.differing, 0,
        "{} converted methods compiled to different bytecode",
        counts.differing
    );
}
