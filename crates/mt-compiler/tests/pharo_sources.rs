//! Property test over the local Pharo 12 `.sources` file: every method either compiles or
//! fails with a ManyTalk-policy or undeclared-variable error, and the compiler never panics.
//! Set `MANYTALK_PHARO_SOURCES` to the file's path; without it the test prints "skipped".
//!
//! The methods are compiled against an empty [`ClassContext`] (so every instance-variable
//! reference is an undeclared variable) and [`PermissiveGlobals`] (every capitalised name is
//! a global). The counts are printed for the report.

use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::time::Instant;

use mt_compiler::{ClassContext, CompileErrorKind, PermissiveGlobals, PolicyRule, compile_method};
use mt_syntax::chunk::{Chunk, ChunkReader};
use mt_syntax::parse_method;

#[derive(Default)]
struct Counts {
    methods: usize,
    parse_failures: usize,
    compiled: usize,
    policy: BTreeMap<PolicyRule, usize>,
    undeclared: usize,
    other: BTreeMap<String, usize>,
    panics: usize,
    blocks: usize,
    bytecodes: usize,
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
            compile_method(&node, &class, &PermissiveGlobals)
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
        "{path}: {} methods ({} unparsable) in {elapsed:.2?}: {} compiled ({} blocks, {} bytecode bytes), {policy_total} policy-rejected, {} undeclared, {other_total} other, {} panics",
        counts.methods,
        counts.parse_failures,
        counts.compiled,
        counts.blocks,
        counts.bytecodes,
        counts.undeclared,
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
}
