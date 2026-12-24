//! Acceptance for M1b: the repository corpus (`corpus/`) reads without error, every method
//! compiles in its class context, and the plan lowers into an image that loads, validates and
//! is byte-identical across two builds. Prints the summary, the image size and the build time.
//! Passes trivially only while the corpus directory is missing or empty.

use std::path::Path;
use std::time::Instant;

use mt_boot::{
    BootOptions, ImageView, ValuesCompleter, build_image, build_image_bytes, class_index_of,
    inspect_image, open_image, plan_corpus,
};
use mt_bytecode::Instruction;
use mt_bytecode::layout::method;
use mt_core::layout::{special_objects, well_known_classes};
use mt_core::{Format, Tag};
use mt_heap::Heap;
use mt_syntax::tonel::ClassKind;

#[test]
fn repository_corpus_plans_and_builds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !root.is_dir() {
        println!("skipped: {} is not a directory", root.display());
        return;
    }
    let started = Instant::now();
    let plan =
        plan_corpus(&root, &BootOptions::default()).unwrap_or_else(|error| panic!("{error}"));
    let planned = started.elapsed();
    if plan.packages.is_empty() {
        println!("skipped: no packages under {}", root.display());
        return;
    }
    println!(
        "{}: {} (corpus hash {}) planned in {:.3} s",
        root.display(),
        plan.summary,
        plan.corpus_hash_hex(),
        planned.as_secs_f64()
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

    // Build into a temporary directory.
    let dir = std::env::temp_dir().join(format!("mt-boot-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("kernel.mtimage");
    let options = BootOptions::default();
    let report = build_image(&plan, &options, Box::new(ValuesCompleter::new()), &path)
        .unwrap_or_else(|error| panic!("{error}"));
    println!("build: {report}");
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes.len(), report.image_bytes);
    assert_eq!(report.stats.classes, plan.summary.classes);
    assert_eq!(report.stats.methods, plan.summary.methods);
    assert_eq!(report.stats.blocks, plan.summary.blocks);
    let value_classes = plan
        .classes
        .iter()
        .filter(|c| c.kind == ClassKind::Value)
        .count();
    assert_eq!(report.stats.value_classes, value_classes);

    // Load, validate, inspect.
    let inspected = inspect_image(&bytes).unwrap_or_else(|error| panic!("{error}"));
    print!("{inspected}");
    assert_eq!(inspected.classes, plan.summary.classes);
    assert_eq!(inspected.methods, plan.summary.methods);
    assert_eq!(inspected.header.corpus_hash_hex(), plan.corpus_hash_hex());
    assert!(inspected.header.has_sources());
    assert!(inspected.has_smalltalk);
    assert_eq!(inspected.persisted_roots, 1);
    assert_eq!(inspected.descriptors, value_classes);
    assert!(inspected.value_state.is_some(), "the values state restores");
    let opened = open_image(&path).unwrap_or_else(|error| panic!("{error}"));
    let opened_view = opened.view().unwrap();
    let fraction = opened_view.class_named("Fraction").unwrap();
    let fraction_descriptor = opened
        .values
        .describe_class(
            &opened.heap,
            class_index_of(&opened_view, fraction).unwrap(),
        )
        .expect("Fraction is declared");
    assert_eq!(fraction_descriptor.field_names.len(), 2);
    // ADR-027 B.2, the owner's decision D62 (Windows only): the image opens into a heap of the
    // caller's configuration, the switch `zeroed_semispaces` among it (a smaller reservation keeps
    // the test's commit charge small).
    #[cfg(windows)]
    {
        let switched = mt_heap::HeapConfig {
            max_words: 1 << 24,
            zeroed_semispaces: true,
            ..mt_heap::HeapConfig::default()
        };
        let zeroed =
            mt_boot::open_image_with(&path, switched).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(zeroed.heap.config().max_words, switched.max_words);
        assert!(zeroed.heap.config().zeroed_semispaces);
        assert!(!opened.heap.config().zeroed_semispaces, "off by default");
        assert_eq!(
            zeroed.heap.raw_words(),
            opened.heap.raw_words(),
            "the same heap"
        );
    }
    println!(
        "value classes declared: {value_classes}; next nominal domain id {}",
        opened.values.state().next_domain
    );
    let missing: Vec<&str> = inspected
        .well_known
        .iter()
        .filter(|(_, present)| !present)
        .map(|(name, _)| *name)
        .collect();
    assert!(
        missing.is_empty(),
        "well-known classes missing from the corpus: {missing:?}"
    );

    let loaded = Heap::load(&bytes, 0x0000_3000_0000_0000).unwrap();
    let view = ImageView::new(&loaded.heap).unwrap();
    let object = view.class_named("Object").unwrap();
    assert_eq!(view.well_known(well_known_classes::OBJECT), object);
    // Slice WS-K81 (the size audit's F21): `global_binding` is a binary search of the globals
    // table, sorted by name in byte order. Every name — the first and the last among them — finds
    // the binding at its place; a name before the first (a proper prefix of it), between two
    // (`Object class`, right after `Object`) and after the last is no global.
    let names = view.global_names();
    let bindings = view.global_bindings();
    assert_eq!(names.len(), bindings.len());
    assert!(names.windows(2).all(|w| w[0].as_bytes() < w[1].as_bytes()));
    for (name, binding) in names.iter().zip(&bindings) {
        assert_eq!(view.global_binding(name), Some(*binding), "{name}");
        assert!(view.is_global(name), "{name}");
    }
    let (first, last) = (&names[0], &names[names.len() - 1]);
    assert_eq!(view.global_binding(first), bindings.first().copied());
    assert_eq!(view.global_binding(last), bindings.last().copied());
    let before = &first[..first.len() - 1];
    let after = format!("{last}~");
    for absent in ["", before, "Object class", &after, "NoSuchGlobalAnywhere"] {
        assert_eq!(view.global_binding(absent), None, "{absent:?}");
        assert!(!view.is_global(absent), "{absent:?}");
    }
    let yourself = view.lookup(object, "yourself").unwrap();
    let decoded = Instruction::decode_all(view.bytecodes(yourself).unwrap()).unwrap();
    assert_eq!(
        decoded.iter().map(|(_, i)| *i).collect::<Vec<_>>(),
        [Instruction::PushSelf, Instruction::ReturnMethod]
    );
    assert_eq!(
        view.slot(yourself, method::SELECTOR),
        view.find_symbol("yourself")
    );
    // Every method of the corpus decodes and names its class.
    let mut methods = 0;
    for class in view.class_table() {
        for selector in view.selectors(class) {
            let compiled = view.method_at(class, &selector).unwrap();
            assert_eq!(view.slot(compiled, method::CLASS), Some(class));
            assert_eq!(loaded.heap.format(compiled), Format::CompiledCode);
            assert_eq!(loaded.heap.tag(compiled), Tag::RUNTIME);
            Instruction::decode_all(view.bytecodes(compiled).unwrap()).unwrap_or_else(|e| {
                panic!("{} >> {selector}: {e:?}", view.class_name(class).unwrap())
            });
            methods += 1;
        }
    }
    assert_eq!(methods, plan.summary.methods);
    // ADR-022 B.4's census (slice WS-B8.1): read from the image's methods, it counts what the
    // compiler's models count (the summary is a function of the bytecodes, B.3).
    let speculable = plan
        .methods
        .iter()
        .filter(|m| mt_bytecode::summary::candidacy(&m.method).may_speculate())
        .count();
    println!(
        "speculable methods: {} of {} (by their bytecode, ADR-022 B.3)",
        inspected.speculable_methods, inspected.census_methods
    );
    assert_eq!(inspected.census_methods, plan.summary.methods);
    assert_eq!(inspected.speculable_methods, speculable);
    assert!(speculable > 0 && speculable < plan.summary.methods);
    // ADR-022 J row 3 (slice WS-B8.1): every capture-plan literal of a method's frame is the
    // completed CapturePlan value its standard form `CapturePlan snapshotting: #(…)` answers —
    // the names, one empty Array for the empty facets, the sorted key, no request key, and the two
    // facets of restart offers (ADR-041 G): no answer plan, not supervised.
    let plan_class = view.class_named("CapturePlan").unwrap();
    let mut plans = 0;
    for planned in &plan.methods {
        for (i, literal) in planned.method.literals.iter().enumerate() {
            let mt_bytecode::Literal::CapturePlan(names) = literal else {
                continue;
            };
            let label = format!("{} >> {}", planned.class_name, planned.selector);
            let class = view.class_named(&planned.class_name).unwrap();
            let owner = if planned.class_side {
                view.class_of(class).unwrap()
            } else {
                class
            };
            let installed = view.method_at(owner, &planned.selector).unwrap();
            let value = view.slot(installed, method::LITERALS_START + i).unwrap();
            assert_eq!(view.class_of(value), Some(plan_class), "{label}");
            assert_eq!(loaded.heap.tag(value), Tag::VALUE, "{label}");
            assert!(loaded.heap.header0(value).completed(), "{label}");
            let fields = view.slots(value);
            assert_eq!(fields.len(), 7, "{label}");
            let texts = |array| -> Vec<String> {
                view.slots(array)
                    .into_iter()
                    .map(|name| view.text(name).unwrap())
                    .collect()
            };
            assert_eq!(&texts(fields[0]), names, "{label}");
            assert!(view.slots(fields[1]).is_empty(), "{label}");
            assert_eq!(fields[1], fields[2], "{label}: one empty facet Array");
            if names.is_empty() {
                assert_eq!(fields[0], fields[1], "{label}: the empty plan's one Array");
            }
            for array in &fields[..3] {
                assert_eq!(loaded.heap.tag(*array), Tag::VALUE, "{label}");
            }
            let mut sorted = names.clone();
            sorted.sort();
            assert_eq!(view.text(fields[3]), Some(sorted.join(" ")), "{label}");
            assert_eq!(fields[4], view.nil(), "{label}");
            assert_eq!(fields[5], view.nil(), "{label}: no answer plan");
            assert_eq!(
                fields[6],
                view.special(special_objects::FALSE),
                "{label}: not supervised"
            );
            plans += 1;
        }
    }
    assert_eq!(report.stats.capture_plans, {
        let mut all = 0;
        fn count(literals: &[mt_bytecode::Literal], all: &mut usize) {
            for literal in literals {
                match literal {
                    mt_bytecode::Literal::CapturePlan(_) => *all += 1,
                    mt_bytecode::Literal::Block(block) => count(&block.literals, all),
                    _ => {}
                }
            }
        }
        for planned in &plan.methods {
            count(&planned.method.literals, &mut all);
        }
        all
    });
    assert!(plans > 0, "the corpus has literal under: plans");
    assert_eq!(view.symbols().len(), inspected.symbols);
    assert!(
        view.symbols()
            .iter()
            .all(|s| loaded.heap.tag(*s) == Tag::VALUE)
    );
    assert_eq!(
        view.global("Smalltalk"),
        Some(view.special(special_objects::SMALLTALK))
    );
    assert!(view.global("Processor").is_some());
    assert!(view.global("Transcript").is_some());

    // Determinism: a second build is byte-identical.
    let (again, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    assert_eq!(again, bytes, "two builds of the corpus differ");
    println!(
        "image {} bytes ({} objects, {} heap words), lowered and saved in {:.3} s",
        bytes.len(),
        inspected.objects,
        inspected.heap_words,
        report.elapsed.as_secs_f64()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
