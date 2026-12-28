//! The `compilerCompile` round trip of slice M7.0 (ADR-021 B.1, K "Slice M7.0"): a method's
//! source compiled in its class's scope through `mt_boot::compile_method_into_image` — the path
//! behind `Compiler compile:in:classified:` — equals the method `manytalk build` installed, slot
//! by slot: header, bytecodes, temps, pragmas, source, category, the literal frame with its
//! binding objects, classes, array literals and capture-plan literals (ADR-022 J row 3:
//! the live lowering builds the boot's plan value, its hash included), and every nested
//! `CompiledBlock` with its capture manifest. Then the façade itself through `manytalk run --eval`: the method is
//! answered uninstalled, a compile error is `CompilationError`, and the send is refused inside
//! a transaction. Runs under `MANYTALK_GC_STRESS=N` too: the in-process leg sets the heap's
//! stress period from the environment, the CLI leg's binary reads it itself; the image is built
//! without it (a boot under stress would take hours and proves nothing here).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use mt_boot::{ImageView, compile_method_into_image, open_image_bytes};
use mt_bytecode::layout::{block, method};
use mt_core::layout::{class_object, special_objects};
use mt_core::{Format, Oop};
use mt_heap::{HeapConfig, Roots, Visit};
use mt_interp::PrimitiveRegistry;

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Builds the kernel image into a per-test temporary directory, without collector stress
/// (the boot phase is not what this test exercises); `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-compile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = common::manytalk_command()
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(built.status.success(), "{}", stderr(&built));
    Some(image)
}

fn expect(image: &Path, expression: &str, printed: &str) {
    let output = manytalk(&[
        "run",
        "--eval",
        expression,
        "--image",
        image.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "{expression}: exit {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        stdout(&output),
        stderr(&output)
    );
    assert_eq!(stdout(&output), format!("{printed}\n"), "{expression}");
}

/// The installed methods the round trip recompiles: `(class, class side, selector)` — an
/// identity class, a value class with a cascade, a class-side method over a class variable, a
/// block with a non-local return and blocks as arguments, a primitive declaration, a pragma,
/// the façade itself, and the capture-plan literals of ADR-022 J row 3 (slice WS-B8.1): an empty
/// plan, and plans of names in the method and in its blocks.
const METHODS: &[(&str, bool, &str)] = &[
    ("OrderedCollection", false, "addLast:"),
    ("SystemChange", false, "printOn:"),
    ("SystemChangeNotifier", true, "notify:"),
    ("Iterable", false, "detect:ifNone:"),
    ("Behavior", false, "basicNew"),
    ("ValueEqualityTest", false, "testIdenticalFieldsUnequal"),
    ("Compiler", true, "compile:in:classified:"),
    ("Generator", true, "on:"),
    ("CodeGeneratorFixture", false, "plans:with:"),
    ("CapturePlanTest", false, "testALiteralPlanIsBuiltOnce"),
];

/// The oops a test holds across the lowering's allocations: the moving collector updates them.
struct Held(Vec<Oop>);

impl Roots for Held {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.iter_mut().for_each(visitor);
    }
}

/// A textual shape of a compiled-code object graph, equal for two methods exactly when the
/// lowering produced the same thing: the objects the lowering allocates (compiled code, literal
/// arrays, strings, byte and word values, pragmas, primitive declarations, manifests) are
/// described structurally with their tags; everything else — Symbols, classes, metaclasses,
/// binding objects, the well-known objects — by identity, since both methods must refer to the
/// image's own object; a reference to the method itself (a block's home) is `<home>`.
struct Shape<'v, 'h> {
    view: &'v ImageView<'h>,
    home: Oop,
}

impl Shape<'_, '_> {
    fn code(&self, oop: Oop, is_method: bool) -> String {
        let view = self.view;
        let slots = view.slots(oop);
        let header = if is_method {
            vec![
                ("numArgs", method::NUM_ARGS),
                ("numTemps", method::NUM_TEMPS),
                ("maxStack", method::MAX_STACK),
                ("selector", method::SELECTOR),
                ("class", method::CLASS),
                ("primitive", method::PRIMITIVE),
                ("bytecodes", method::BYTECODES),
                ("temps", method::TEMPS),
                ("pragmas", method::PRAGMAS),
                ("source", method::SOURCE),
                ("category", method::CATEGORY),
            ]
        } else {
            vec![
                ("numArgs", block::NUM_ARGS),
                ("numTemps", block::NUM_TEMPS),
                ("maxStack", block::MAX_STACK),
                ("home", block::HOME_METHOD),
                ("homeDepth", block::HOME_DEPTH),
                ("containsNlr", block::CONTAINS_NLR),
                ("bytecodes", block::BYTECODES),
                ("temps", block::TEMPS),
                ("manifest", block::MANIFEST),
                ("source", block::SOURCE),
                ("reserved", block::RESERVED),
            ]
        };
        let mut out = format!(
            "{}[{:?}] {{\n",
            if is_method {
                "CompiledMethod"
            } else {
                "CompiledBlock"
            },
            view.heap().tag(oop)
        );
        for (name, index) in header {
            out.push_str(&format!("  {name}: {}\n", self.describe(slots[index], 0)));
        }
        for (i, literal) in slots[method::LITERALS_START..].iter().enumerate() {
            out.push_str(&format!("  literal {i}: {}\n", self.describe(*literal, 0)));
        }
        out.push('}');
        out
    }

    fn describe(&self, oop: Oop, depth: usize) -> String {
        let view = self.view;
        if oop == self.home {
            return "<home>".into();
        }
        if !oop.is_reference() {
            if let Some(i) = oop.small_integer_value() {
                return i.to_string();
            }
            if let Some(c) = oop.character_value() {
                return format!("${c}");
            }
            return format!("immediate({:#x})", oop.raw());
        }
        if oop == view.nil() {
            return "nil".into();
        }
        if oop == view.special(special_objects::TRUE) {
            return "true".into();
        }
        if oop == view.special(special_objects::FALSE) {
            return "false".into();
        }
        assert!(depth < 64, "the shape recurses too deep");
        let class = view.class_of(oop);
        let class_name = class
            .and_then(|c| view.class_name(c))
            .unwrap_or_else(|| "?".into());
        let tag = view.heap().tag(oop);
        let format = view.heap().format(oop);
        match class_name.as_str() {
            "Symbol" => format!("#{}", view.text(oop).unwrap_or_default()),
            "String" => format!("'{}'", view.text(oop).unwrap_or_default()),
            "CompiledMethod" => self.code(oop, true),
            "CompiledBlock" => self.code(oop, false),
            "ByteArray" | "LargeInteger" | "LargePositiveInteger" | "LargeNegativeInteger"
                if format == Format::Bytes =>
            {
                format!("{class_name}[{tag:?}]({:02x?})", view.heap().bytes(oop))
            }
            "Float" => {
                let words: Vec<u64> = (0..view.heap().len(oop))
                    .map(|i| view.heap().word(oop, i))
                    .collect();
                format!("Float[{tag:?}]({words:#x?})")
            }
            "Array" | "Pragma" | "PrimitiveDeclaration" | "CaptureManifest"
                if format == Format::Pointers =>
            {
                let items: Vec<String> = view
                    .slots(oop)
                    .into_iter()
                    .map(|slot| self.describe(slot, depth + 1))
                    .collect();
                format!("{class_name}[{tag:?}]({})", items.join(", "))
            }
            // An array literal (ADR-042) and a capture-plan literal (ADR-022 J row 3; slice
            // WS-B8.1): values the lowering builds, structurally, with their completion and the
            // hash completion gave them.
            "LiteralArray" | "CapturePlan" if format == Format::Pointers => {
                let items: Vec<String> = view
                    .slots(oop)
                    .into_iter()
                    .map(|slot| self.describe(slot, depth + 1))
                    .collect();
                format!(
                    "{class_name}[{tag:?}, completed {}, hash {:#x}]({})",
                    view.heap().header0(oop).completed(),
                    view.heap().ident_hash(oop),
                    items.join(", ")
                )
            }
            // A class, a metaclass, a binding object or any other object of the image: the
            // same object on both sides, or a difference.
            _ => {
                let is_class =
                    class.is_some_and(|c| view.slot(c, class_object::THIS_CLASS) == Some(oop));
                let name = if is_class {
                    format!("class {}", view.class_name(oop).unwrap_or_default())
                } else if class_name == "Metaclass" {
                    let this = view.slot(oop, class_object::THIS_CLASS);
                    format!(
                        "metaclass of {}",
                        this.and_then(|c| view.class_name(c)).unwrap_or_default()
                    )
                } else {
                    format!("a {class_name}")
                };
                format!("{name}@{:#x}", oop.raw())
            }
        }
    }
}

fn effects() -> BTreeMap<String, mt_bytecode::EffectCategory> {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
    .table()
    .into_iter()
    .map(|(name, effect)| (name.to_string(), effect))
    .collect()
}

/// The interpreter resolves a method's primitive only if the method has the arguments that the
/// primitive takes (ADR-011's amendment on a primitive's arguments): the table of these numbers names
/// every row of the registry and nothing else, and the methods of the corpus have them.
#[test]
fn every_primitive_has_its_number_of_arguments() {
    use mt_interp::primitives::ARGUMENTS;
    let registry = PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]);
    let table: BTreeMap<&str, u16> = ARGUMENTS.iter().map(|&(n, k)| (n, u16::from(k))).collect();
    assert!(
        ARGUMENTS.is_sorted_by(|a, b| a.0 < b.0),
        "the table is searched by the names' order"
    );
    let rows: Vec<&str> = registry.names().collect();
    let without: Vec<_> = rows.iter().filter(|n| !table.contains_key(**n)).collect();
    assert!(
        without.is_empty(),
        "primitives without a number: {without:?}"
    );
    let unknown: Vec<_> = table.keys().filter(|n| !rows.contains(*n)).collect();
    assert!(
        unknown.is_empty(),
        "numbers without a primitive: {unknown:?}"
    );
    // The least number of arguments of the corpus's methods with each primitive.
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let options = mt_boot::BootOptions {
        primitive_effects: effects(),
        ..mt_boot::BootOptions::default()
    };
    let plan = mt_boot::plan_corpus(&corpus, &options).expect("the corpus plans");
    let mut least: BTreeMap<&str, u16> = BTreeMap::new();
    for planned in &plan.methods {
        if let Some(primitive) = &planned.method.primitive {
            let args = planned.method.num_args;
            least
                .entry(&primitive.name)
                .and_modify(|k| *k = args.min(*k))
                .or_insert(args);
        }
    }
    for (name, number) in &table {
        assert_eq!(
            least.get(name),
            Some(number),
            "{name}: the corpus, the table"
        );
    }
}

#[test]
fn recompiled_methods_equal_the_installed_ones() {
    let Some(image) = kernel("round-trip") else {
        return;
    };
    let bytes = std::fs::read(&image).unwrap();
    let opened = open_image_bytes(&bytes, HeapConfig::default().base).expect("the image opens");
    let mut heap = opened.heap;
    if let Some(every) = std::env::var("MANYTALK_GC_STRESS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
    {
        heap.set_gc_stress_every(every);
    }
    let values = opened.values;
    let effects = effects();
    for &(class_name, class_side, selector) in METHODS {
        let (owner, installed, source, category) = {
            let view = ImageView::new(&heap).unwrap();
            let class = view
                .class_named(class_name)
                .unwrap_or_else(|| panic!("the image has no class {class_name}"));
            let owner = if class_side {
                view.class_of(class).expect("a class has a metaclass")
            } else {
                class
            };
            let installed = view
                .method_at(owner, selector)
                .unwrap_or_else(|| panic!("{class_name} has no method {selector}"));
            let source = view
                .text(view.slot(installed, method::SOURCE).unwrap())
                .expect("the image carries sources");
            let category = view
                .slot(installed, method::CATEGORY)
                .and_then(|c| view.text(c));
            (owner, installed, source, category)
        };
        let mut held = Held(vec![owner, installed]);
        let compiled = compile_method_into_image(
            &mut heap,
            &mut held,
            &values,
            &source,
            owner,
            category.as_deref(),
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{class_name}>>{selector}: {e}"));
        let (owner, installed) = (held.0[0], held.0[1]);
        let view = ImageView::new(&heap).unwrap();
        let label = format!(
            "{class_name}{} >> {selector}",
            if class_side { " class" } else { "" }
        );
        // A fresh object, installed nowhere: the dictionary still answers the image's method.
        assert_ne!(compiled, installed, "{label}");
        assert_eq!(view.method_at(owner, selector), Some(installed), "{label}");
        let expected = Shape {
            view: &view,
            home: installed,
        }
        .code(installed, true);
        let actual = Shape {
            view: &view,
            home: compiled,
        }
        .code(compiled, true);
        assert_eq!(actual, expected, "{label}");
        assert!(
            expected.contains("bytecodes: ByteArray"),
            "{label}: {expected}"
        );
    }
}

#[test]
fn compile_in_classified_answers_an_uninstalled_method() {
    let Some(image) = kernel("facade") else {
        return;
    };
    expect(
        &image,
        "| source m | source := (OrderedCollection >> #addLast:) sourceCode. \
         m := Compiler compile: source in: OrderedCollection classified: #adding. \
         { m class name asSymbol. m selector. m methodClass name asSymbol. m category. m numArgs. \
         m sourceCode = source. (OrderedCollection >> #addLast:) == m. \
         OrderedCollection includesSelector: #addLast: }",
        "#(#CompiledMethod #addLast: #OrderedCollection #adding 1 true false true)",
    );
    // A class-side method compiles in the metaclass's scope, with `nil` as its category.
    expect(
        &image,
        "| m | m := Compiler compile: 'answerSeven ^ 3 + 4' in: Object class classified: nil. \
         { m selector. m methodClass == Object class. m category. Object class includesSelector: #answerSeven }",
        "#(#answerSeven true nil false)",
    );
    // The compiler's own message, as `evaluate:` signals it (ADR-012's merge note).
    expect(
        &image,
        "[ Compiler compile: 'broken ^ undeclaredName' in: Object classified: #x ] \
         on: CompilationError do: [ :e | (e messageText includesSubstring: 'undeclaredName') ]",
        "true",
    );
    expect(
        &image,
        "[ Compiler compile: 'broken ^ ' in: Object classified: #x ] \
         on: CompilationError do: [ :e | e class name asSymbol ]",
        "#CompilationError",
    );
    // A scope that is not a class: the primitive fails into the body's generic error.
    expect(
        &image,
        "[ Compiler compile: 'fine ^ 1' in: 42 classified: #x ] \
         on: CompilationError do: [ :e | (e messageText includesSubstring: 'cannot compile') ]",
        "true",
    );
    // Code modification is refused inside a transaction, before effect (§28.3).
    expect(
        &image,
        "[ Transaction atomic: [ Compiler compile: 'fine ^ 1' in: Object classified: #x ] ] \
         on: TransactionEffectError do: [ :e | e class name asSymbol ]",
        "#TransactionEffectError",
    );
}
