//! Round trip of a small hand-made corpus through the real heap: build, save, load at another
//! base, and check every layout decision of `mt_boot::lower` against `mt_core::layout` and
//! `mt_bytecode::layout`.

use std::path::{Path, PathBuf};

use mt_boot::inspect::INSPECT_BASE;
use mt_boot::{
    BootOptions, BootPlan, CompleterError, HeapBuildError, HeapImageBuilder, ImageView, LiveHeap,
    LowerError, ValuesCompleter, build_image_bytes, class_index_of, image_flags, image_meta,
    inspect_image, known_classes, lower_plan, open_image_bytes, persisted_values_state,
    plan_corpus, restore_values,
};
use mt_bytecode::layout::{block, method};
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::layout::{
    IMAGE_SHARED_TAG, RUNTIME_LAYOUT_VERSION, class_object, global_binding, method_dictionary,
    special_objects, symbol_table, well_known_classes,
};
use mt_core::{Branch, Format, Oop, Tag};
use mt_heap::method_dictionary::MethodDictionary;
use mt_heap::{Heap, HeapConfig};
use mt_syntax::tonel::{ClassKind, InstanceShape};
use mt_values::{Constraint, DeclarationError, DomainId, ValuesState};

const SHARED: Tag = Tag(IMAGE_SHARED_TAG);

/// Writes a corpus with the classes the lowering needs plus a few test classes.
fn write_kernel(dir: &Path, extra_classes: &[(&str, &str)], globals: &str) {
    let kernel = dir.join("Kernel");
    std::fs::create_dir_all(&kernel).unwrap();
    std::fs::write(
        kernel.join("package.st"),
        format!("\"The test kernel.\"\nPackage {{ #name : #Kernel{globals} }}"),
    )
    .unwrap();
    let classes: Vec<(&str, &str)> = vec![
        (
            "Object",
            "\"The root.\"\nClass { #name : #Object, #superclass : nil, #category : 'Kernel' }\n{ #category : #accessing }\nObject >> yourself [ ^ self ]\nObject >> isNil [ ^ false ]\nObject class >> describe [ ^ self ]",
        ),
        (
            "IdentityObject",
            "Class { #name : #IdentityObject, #superclass : #Object }",
        ),
        (
            "ValueObject",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
        ),
        (
            "UndefinedObject",
            "Class { #name : #UndefinedObject, #superclass : #ValueObject, #kind : #value, #fields : [ ] }\nUndefinedObject >> isNil [ ^ true ]",
        ),
        (
            "Boolean",
            "Class { #name : #Boolean, #superclass : #ValueObject, #kind : #abstract }",
        ),
        (
            "True",
            "Class { #name : #True, #superclass : #Boolean, #kind : #value, #fields : [ ] }",
        ),
        (
            "False",
            "Class { #name : #False, #superclass : #Boolean, #kind : #value, #fields : [ ] }",
        ),
        (
            "Behavior",
            "Class { #name : #Behavior, #superclass : #IdentityObject }",
        ),
        (
            "ClassDescription",
            "Class { #name : #ClassDescription, #superclass : #Behavior }",
        ),
        (
            "Class",
            "Class { #name : #Class, #superclass : #ClassDescription }",
        ),
        (
            "Metaclass",
            "Class { #name : #Metaclass, #superclass : #ClassDescription }",
        ),
        (
            "ValueSequence",
            "Class { #name : #ValueSequence, #superclass : #ValueObject, #kind : #abstract }",
        ),
        (
            "String",
            "Class { #name : #String, #superclass : #ValueSequence, #kind : #value, #domain : #text, #type : #variableByte }",
        ),
        (
            "Symbol",
            "Class { #name : #Symbol, #superclass : #String, #kind : #value, #domain : #symbol, #type : #variableByte }",
        ),
        (
            "ByteArray",
            "Class { #name : #ByteArray, #superclass : #ValueSequence, #kind : #value, #domain : #bytes, #type : #variableByte }",
        ),
        (
            "LiteralArray",
            "Class { #name : #LiteralArray, #superclass : #ValueSequence, #kind : #value, #domain : #literalArray, #type : #variable }",
        ),
        (
            "Array",
            "Class { #name : #Array, #superclass : #IdentityObject, #type : #variable }",
        ),
        (
            "Magnitude",
            "Class { #name : #Magnitude, #superclass : #ValueObject, #kind : #abstract }",
        ),
        (
            "Number",
            "Class { #name : #Number, #superclass : #Magnitude, #kind : #abstract }",
        ),
        (
            "Integer",
            "Class { #name : #Integer, #superclass : #Number, #kind : #abstract }",
        ),
        (
            "SmallInteger",
            "Class { #name : #SmallInteger, #superclass : #Integer, #kind : #value, #domain : #numeric, #type : #immediate }",
        ),
        (
            "LargeInteger",
            "Class { #name : #LargeInteger, #superclass : #Integer, #kind : #value, #domain : #numeric, #type : #variableByte }",
        ),
        (
            "Float",
            "Class { #name : #Float, #superclass : #Number, #kind : #value, #domain : #numeric, #type : #variableWord }",
        ),
        (
            "Fraction",
            "Class { #name : #Fraction, #superclass : #Number, #kind : #value, #domain : #numeric, #fields : [ #numerator, #denominator ] }",
        ),
        (
            "Character",
            "Class { #name : #Character, #superclass : #Magnitude, #kind : #value, #domain : #character, #type : #immediate }",
        ),
        (
            "CompiledMethod",
            "Class { #name : #CompiledMethod, #superclass : #IdentityObject }",
        ),
        (
            "CompiledBlock",
            "Class { #name : #CompiledBlock, #superclass : #IdentityObject }",
        ),
        (
            "CaptureManifest",
            "Class { #name : #CaptureManifest, #superclass : #IdentityObject, #instVars : [ 'immutableBindings', 'mutableCells', 'referencesSelf', 'homeDescriptor', 'nestedDependencies', 'hasNonLocalReturn' ] }",
        ),
        (
            "ValueDescriptor",
            "Class { #name : #ValueDescriptor, #superclass : #IdentityObject, #instVars : [ 'valueClass', 'fieldNames', 'equalityKey', 'domain', 'constraints' ] }",
        ),
        (
            "SystemDictionary",
            "Class { #name : #SystemDictionary, #superclass : #IdentityObject }",
        ),
        (
            "TranscriptStream",
            "Class { #name : #TranscriptStream, #superclass : #IdentityObject, #instVars : [ 'listeners' ] }",
        ),
    ];
    for (name, text) in classes.iter().chain(extra_classes) {
        std::fs::write(kernel.join(format!("{name}.class.st")), text).unwrap();
    }
}

const TEST_CLASSES: &[(&str, &str)] = &[
    (
        "Point",
        "\"A pair.\"\nClass { #name : #Point, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #equalityKey : [ #x ], #constraints : { #x : #number }, #category : 'Kernel-Values' }\n{ #category : #accessing }\nPoint >> x [ ^ x ]\nPoint >> y [ ^ y ]\nPoint >> + aPoint [ ^ Point x: x + aPoint x y: y + aPoint y ]\nPoint class >> x: ax y: ay [ ^ self basicNew setX: ax y: ay ]\nPoint >> setX: ax y: ay [ x := ax. y := ay ]",
    ),
    (
        "Counter",
        "Class { #name : #Counter, #superclass : #IdentityObject, #instVars : [ 'count' ], #classVars : [ 'var Default' ], #classInstVars : [ 'var instances' ] }\nCounter >> increment [ count := (count ifNil: [ 0 ]) + 1. ^ count ]\nCounter class >> default [ ^ Default ifNil: [ Default := self new ] ]\nCounter class >> noteInstance [ instances := (instances ifNil: [ 0 ]) + 1. ^ instances ]\nCounter >> resetter [ ^ [ Default := nil ] ]",
    ),
    (
        "Literals",
        "Class { #name : #Literals, #superclass : #IdentityObject }\nLiterals >> literals [ ^ #(1 $a 'str' #sym #(nested 2) #[1 2 3] nil true false 1.5 123456789012345678901234567890 -5000000000000000000000 16r7FFFFFFFFFFFFFFF) ]\nLiterals >> big [ ^ 4611686018427387904 ]\nLiterals >> blocks [ | var x | x := 1. ^ [ :y | x := x + y. [ ^ x ] ] ]\nLiterals >> withPrimitive [ <primitive: #yourself module: #Kernel effect: #pure error: code> ^ code ]\nLiterals >> pragma [ <conforms: 'F-1'> ^ Transcript ]\nLiterals >> arithmetic: n [ ^ n + 1 < 3 ]",
    ),
];

const GLOBALS: &str =
    ", #globals : { #Smalltalk : #SystemDictionary, #Transcript : #TranscriptStream }";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-boot-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plan_kernel(name: &str, extra: &[(&str, &str)], globals: &str) -> BootPlan {
    let dir = temp_dir(name);
    write_kernel(&dir, extra, globals);
    let plan = plan_corpus(&dir, &BootOptions::default()).unwrap_or_else(|e| panic!("{e}"));
    let _ = std::fs::remove_dir_all(&dir);
    plan
}

/// The class object of `oop`'s class.
fn class_of(view: &ImageView<'_>, oop: Oop) -> Oop {
    let heap = view.heap();
    heap.classes()
        .get(heap.class_index_of(oop).unwrap())
        .unwrap()
        .class_object
}

fn decode_large_integer(view: &ImageView<'_>, oop: Oop) -> i128 {
    mt_boot::bigint::BigInt::from_twos_complement_le(view.bytes(oop).unwrap())
        .to_i128()
        .unwrap()
}

#[test]
fn builds_and_reloads_a_small_kernel() {
    let plan = plan_kernel("round-trip", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let options = BootOptions::default();
    let (bytes, report) =
        build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    assert_eq!(report.stats.classes, plan.classes.len());
    assert_eq!(report.stats.methods, plan.methods.len());
    assert_eq!(
        report.stats.blocks, 3,
        "the reset block storing the class variable and the two nested ones; ifNil:'s literal \
         blocks are inlined (ADR-004's amendment of slice WS-K90)"
    );
    assert_eq!(report.stats.large_integers, 4);
    assert_eq!(report.stats.floats, 1);
    assert_eq!(report.stats.literal_arrays, 2);
    assert_eq!(report.image_bytes, bytes.len());
    assert!(report.to_string().contains("image"));

    // Load at a different base and validate.
    let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
    assert_eq!(loaded.meta, image_meta(&plan, true));
    assert_eq!(
        image_flags::layout_version(loaded.meta.flags),
        RUNTIME_LAYOUT_VERSION
    );
    assert_eq!(loaded.roots.len(), 1, "the value-domain state root");
    let heap = &loaded.heap;
    let view = ImageView::new(heap).unwrap();
    assert_eq!(heap.format(loaded.roots[0]), Format::Bytes);
    assert_eq!(heap.len(loaded.roots[0]), ValuesState::BYTES);
    assert_eq!(heap.tag(loaded.roots[0]), Tag::VALUE);

    // Special objects.
    let nil = view.special(special_objects::NIL);
    assert_eq!(nil, heap.nil());
    let t = view.special(special_objects::TRUE);
    let f = view.special(special_objects::FALSE);
    for (object, class_name) in [(nil, "UndefinedObject"), (t, "True"), (f, "False")] {
        assert!(heap.is_completed(object));
        assert_eq!(heap.tag(object), Tag::VALUE);
        assert_eq!(heap.branch(object), Branch::Value);
        assert_eq!(heap.len(object), 0);
        let class = view.class_named(class_name).unwrap();
        let index = view
            .integer(view.slot(class, class_object::CLASS_INDEX).unwrap())
            .unwrap();
        assert_eq!(i64::from(heap.class_index(object).get()), index);
        assert_eq!(class_of(&view, object), class);
    }
    assert_eq!(view.special(special_objects::ENTRY_POINT), nil);
    assert_eq!(heap.len(view.special_objects()), special_objects::COUNT);
    assert_eq!(heap.tag(view.special_objects()), Tag::RUNTIME);

    // Class table: classes at 0..n, metaclasses at n..2n, records patched.
    let n = plan.classes.len();
    let table = view.class_table();
    assert_eq!(table.len(), 2 * n);
    assert_eq!(heap.classes().len(), 2 * n);
    for (k, class) in plan.classes.iter().enumerate() {
        let class_object = table[k];
        let metaclass = table[n + k];
        assert_eq!(view.class_name(class_object).unwrap(), class.name);
        assert_eq!(
            view.class_name(metaclass).unwrap(),
            format!("{} class", class.name)
        );
        let record = heap.classes().get(heap.class_index(class_object)).unwrap();
        assert_eq!(
            record.class_object, metaclass,
            "a class is an instance of its metaclass"
        );
        let expected_superclass = match &class.superclass {
            Some(s) => {
                let position = plan.classes.iter().position(|c| &c.name == s).unwrap();
                Some(mt_core::ClassIndex::new((n + position) as u32).unwrap())
            }
            None => plan
                .classes
                .iter()
                .position(|c| c.name == "Class")
                .map(|p| mt_core::ClassIndex::new(p as u32).unwrap()),
        };
        assert_eq!(
            record.superclass, expected_superclass,
            "a metaclass record's superclass is the superclass's metaclass record, or Class for the root"
        );
        assert_eq!(
            view.text(record.name_symbol).unwrap(),
            format!("{} class", class.name)
        );
        assert_eq!(heap.tag(class_object), Tag::RUNTIME);
        assert_eq!(heap.tag(metaclass), Tag::RUNTIME);
        assert_eq!(
            view.slot(metaclass, class_object::THIS_CLASS),
            Some(class_object)
        );
        assert_eq!(view.slot(class_object, class_object::THIS_CLASS), Some(nil));
        assert_eq!(view.slot(metaclass, class_object::NAME), Some(nil));
        assert_eq!(
            class_of(&view, metaclass),
            view.class_named("Metaclass").unwrap(),
            "every metaclass is an instance of Metaclass"
        );
        assert_eq!(heap.len(class_object), class.layout.class_side.len());
        assert_eq!(heap.len(metaclass), class_object::SLOT_COUNT);
        assert_eq!(
            view.integer(view.slot(class_object, class_object::CLASS_INDEX).unwrap()),
            Some(k as i64)
        );
        assert_eq!(
            view.integer(view.slot(metaclass, class_object::CLASS_INDEX).unwrap()),
            Some((n + k) as i64)
        );
        assert_eq!(
            view.text(view.slot(class_object, class_object::PACKAGE).unwrap())
                .as_deref(),
            Some("Kernel")
        );
        // ADR-014: the metaclass holds the class side's declarations record (the names the
        // class declares `var`), runtime-protected until the boot phase seals the class side.
        // Since runtime layout version 8 (ADR-021 F.1) every entry is a read-only
        // `{ name. form }` pair, and every form the corpus declares is `#var`.
        let declarations = view
            .slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS)
            .unwrap();
        assert_eq!(heap.tag(declarations), Tag::RUNTIME);
        let entries = view.slots(declarations);
        assert_eq!(entries.len(), class.declarations.len(), "{}", class.name);
        for (entry, declared) in entries.iter().zip(&class.declarations) {
            assert_eq!(heap.tag(*entry), Tag::IMMUTABLE, "{}", class.name);
            let pair = view.slots(*entry);
            assert_eq!(pair.len(), 2, "{}", class.name);
            assert_eq!(view.text(pair[0]).as_deref(), Some(declared.name.as_str()));
            assert_eq!(view.text(pair[1]).as_deref(), Some(declared.form.symbol()));
        }
        assert_eq!(
            view.declarations(class_object),
            class
                .declarations
                .iter()
                .map(|d| (d.name.clone(), d.form.symbol().to_string()))
                .collect::<Vec<_>>()
        );
        assert!(!view.class_side_sealed(class_object));
    }

    // Object: root of the hierarchy.
    let object = view.class_named("Object").unwrap();
    assert_eq!(view.slot(object, class_object::SUPERCLASS), Some(nil));
    let object_meta = class_of(&view, object);
    assert_eq!(
        view.slot(object_meta, class_object::SUPERCLASS),
        view.class_named("Class"),
        "the root metaclass inherits from Class"
    );
    assert_eq!(
        view.text(view.slot(object, class_object::COMMENT).unwrap())
            .as_deref(),
        Some("The root.")
    );
    assert_eq!(
        view.text(view.slot(object, class_object::CATEGORY).unwrap())
            .as_deref(),
        Some("Kernel")
    );
    let subclasses = view.slots(view.slot(object, class_object::SUBCLASSES).unwrap());
    let names: Vec<String> = subclasses
        .iter()
        .map(|c| view.class_name(*c).unwrap())
        .collect();
    assert_eq!(names, ["IdentityObject", "ValueObject"]);
    let meta_subclasses = view.slots(view.slot(object_meta, class_object::SUBCLASSES).unwrap());
    assert_eq!(meta_subclasses.len(), 2);
    assert_eq!(
        view.class_name(meta_subclasses[0]).unwrap(),
        "IdentityObject class"
    );
    assert_eq!(
        view.integer(view.slot(object, class_object::KIND).unwrap()),
        Some(class_object::KIND_IDENTITY)
    );
    assert_eq!(view.slot(object, class_object::DESCRIPTOR), Some(nil));
    assert_eq!(view.slot(object, class_object::DOMAIN), Some(nil));

    // Object >> yourself through the method dictionary.
    let yourself = view.lookup(object, "yourself").unwrap();
    assert_eq!(heap.format(yourself), Format::CompiledCode);
    assert_eq!(heap.tag(yourself), Tag::RUNTIME);
    assert_eq!(
        class_of(&view, yourself),
        view.class_named("CompiledMethod").unwrap()
    );
    let code = view.bytecodes(yourself).unwrap();
    let decoded: Vec<Instruction> = Instruction::decode_all(code)
        .unwrap()
        .into_iter()
        .map(|(_, i)| i)
        .collect();
    assert_eq!(decoded, [Instruction::PushSelf, Instruction::ReturnMethod]);
    let bytecodes = view.slot(yourself, method::BYTECODES).unwrap();
    assert!(heap.is_completed(bytecodes));
    assert_eq!(heap.tag(bytecodes), Tag::VALUE);
    assert_eq!(
        class_of(&view, bytecodes),
        view.class_named("ByteArray").unwrap()
    );
    assert_eq!(
        view.integer(view.slot(yourself, method::NUM_ARGS).unwrap()),
        Some(0)
    );
    assert_eq!(
        view.integer(view.slot(yourself, method::NUM_TEMPS).unwrap()),
        Some(0)
    );
    assert_eq!(
        view.slot(yourself, method::SELECTOR),
        view.find_symbol("yourself"),
        "selectors are interned symbols"
    );
    assert_eq!(view.slot(yourself, method::CLASS), Some(object));
    assert_eq!(view.slot(yourself, method::PRIMITIVE), Some(nil));
    assert_eq!(view.slot(yourself, method::PRAGMAS), Some(nil));
    let temps = view.slot(yourself, method::TEMPS).unwrap();
    assert_eq!(heap.len(temps), 0);
    assert_eq!(heap.tag(temps), Tag::RUNTIME);
    let source = view
        .text(view.slot(yourself, method::SOURCE).unwrap())
        .unwrap();
    assert!(source.starts_with("yourself"), "{source}");
    assert_eq!(heap.len(yourself), method::LITERALS_START);
    assert_eq!(
        view.slot(yourself, method::CATEGORY),
        view.find_symbol("accessing"),
        "the method protocol is interned into CATEGORY (bytecode version 2)"
    );
    // Inherited lookup and own-dictionary lookup differ.
    let literals_class = view.class_named("Literals").unwrap();
    assert_eq!(view.lookup(literals_class, "yourself"), Some(yourself));
    assert_eq!(view.method_at(literals_class, "yourself"), None);
    assert_eq!(view.lookup(object, "zork"), None);
    // The lookups by name probe the hashed symbol table (ADR-038 B), they do not scan it (slice
    // WS-K94, the size audit's F23): with `yourself`'s Symbol moved past an empty slot of its probe
    // sequence, which the loader refuses in an image, `find_symbol` finds nothing, and with it
    // `method_at` and `lookup`, where a scan of the table, F23's O(S) a lookup, would find it.
    let symbols = view
        .slot(
            view.special(special_objects::SYMBOL_TABLE),
            symbol_table::SYMBOLS,
        )
        .unwrap();
    let symbol = view.find_symbol("yourself").unwrap();
    let slots = view.slots(symbols);
    let mask = slots.len() - 1;
    let at = slots.iter().position(|s| *s == symbol).unwrap();
    // From its slot on, itself taken out: the first empty slot is its own or a later one, which a
    // probe ends at; the next empty slot after that is where the Symbol is put.
    let mut empty = (at + 1..at + 1 + mask).filter(|i| slots[i & mask] == nil);
    let beyond = empty.nth(1).unwrap() & mask;
    heap.set_slot(symbols, at, nil);
    heap.set_slot(symbols, beyond, symbol);
    assert_eq!(view.symbols().len(), report.stats.symbols, "still held");
    assert_eq!(view.find_symbol("yourself"), None);
    assert_eq!(view.method_at(object, "yourself"), None);
    assert_eq!(view.lookup(literals_class, "yourself"), None);
    heap.set_slot(symbols, beyond, nil);
    heap.set_slot(symbols, at, symbol);
    assert_eq!(view.find_symbol("yourself"), Some(symbol));
    assert_eq!(view.lookup(literals_class, "yourself"), Some(yourself));
    let undefined = view.class_named("UndefinedObject").unwrap();
    assert_ne!(
        view.lookup(undefined, "isNil"),
        view.lookup(object, "isNil")
    );
    // The dictionaries are hashed (ADR-039 B): their slots follow no order of the sources.
    let sorted = |class| {
        let mut selectors = view.selectors(class);
        selectors.sort();
        selectors
    };
    assert_eq!(sorted(object), ["isNil", "yourself"]);
    assert_eq!(sorted(object_meta), ["describe"]);

    // Symbols: interned once, completed, hashed into a table a quarter full at most (ADR-038 B).
    let counts = heap.check_symbols().unwrap();
    assert_eq!(
        (counts.symbols, counts.tombstones),
        (report.stats.symbols, 0)
    );
    assert_eq!(counts.slots, mt_heap::symbols::slots_for(counts.symbols));
    let symbols = view.symbols();
    assert_eq!(symbols.len(), report.stats.symbols);
    let mut texts: Vec<Vec<u8>> = Vec::new();
    for symbol in &symbols {
        assert!(heap.is_completed(*symbol));
        assert_eq!(heap.tag(*symbol), Tag::VALUE);
        assert_eq!(
            heap.class_index(*symbol),
            heap.class_index(view.find_symbol("yourself").unwrap())
        );
        texts.push(view.bytes(*symbol).unwrap().to_vec());
    }
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), symbols.len(), "each spelling once");
    assert!(view.find_symbol("Point class").is_some());
    assert!(view.find_symbol("argument").is_some());
    assert!(view.find_symbol("zork").is_none());
    // The probe (ADR-038 B) finds every Symbol of the table, and none for a name not in it.
    for symbol in view.symbols() {
        let text = std::str::from_utf8(view.bytes(symbol).unwrap()).unwrap();
        assert_eq!(view.find_symbol(text), Some(symbol), "{text}");
        assert_eq!(view.find_symbol(&format!("{text}\u{1}")), None, "{text}");
    }
    assert_eq!(view.find_symbol("\u{1}"), None);
    assert_eq!(view.find_symbol("\u{7f}\u{7f}"), None);
    let special_selectors = view.slots(view.special(special_objects::SPECIAL_SELECTORS));
    assert_eq!(special_selectors.len(), SpecialSelector::ALL.len());
    for (i, selector) in SpecialSelector::ALL.iter().enumerate() {
        assert_eq!(
            special_selectors[i],
            view.find_symbol(selector.selector()).unwrap()
        );
    }

    // Value classes: Point.
    let point = view.class_named("Point").unwrap();
    assert_eq!(
        view.text(view.slot(point, class_object::NAME).unwrap())
            .as_deref(),
        Some("Point")
    );
    assert_eq!(
        class_object::decode(
            view.integer(view.slot(point, class_object::FORMAT).unwrap())
                .unwrap()
        ),
        Some((Format::Pointers, 2))
    );
    let names: Vec<String> = view
        .slots(
            view.slot(point, class_object::INSTANCE_VARIABLE_NAMES)
                .unwrap(),
        )
        .into_iter()
        .map(|s| view.text(s).unwrap())
        .collect();
    assert_eq!(names, ["x", "y"]);
    assert_eq!(
        view.integer(view.slot(point, class_object::KIND).unwrap()),
        Some(class_object::KIND_VALUE)
    );
    let descriptor = view.slot(point, class_object::DESCRIPTOR).unwrap();
    assert_ne!(descriptor, nil);
    assert_eq!(
        class_of(&view, descriptor),
        view.class_named("ValueDescriptor").unwrap()
    );
    assert_eq!(heap.tag(descriptor), mt_values::layout::DESCRIPTOR_TAG);
    assert_eq!(
        heap.len(descriptor),
        mt_values::layout::value_descriptor::SLOT_COUNT
    );
    let point_record = heap
        .classes()
        .get(
            mt_core::ClassIndex::new(
                view.integer(view.slot(point, class_object::CLASS_INDEX).unwrap())
                    .unwrap() as u32,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(point_record.descriptor, Some(descriptor));
    assert_eq!(point_record.branch, Branch::Value);
    assert_eq!(point_record.instance_size, 2);
    assert_eq!(
        view.slot(point, class_object::SUPERCLASS),
        view.class_named("ValueObject")
    );
    assert_eq!(view.slot(point, class_object::DOMAIN), Some(nil));
    assert_eq!(
        view.text(view.slot(point, class_object::CATEGORY).unwrap())
            .as_deref(),
        Some("Kernel-Values")
    );
    let value_object = view.class_named("ValueObject").unwrap();
    assert_eq!(
        view.integer(view.slot(value_object, class_object::KIND).unwrap()),
        Some(class_object::KIND_ABSTRACT)
    );
    assert_eq!(view.slot(value_object, class_object::DESCRIPTOR), Some(nil));
    let string = view.class_named("String").unwrap();
    assert_eq!(
        view.text(view.slot(string, class_object::DOMAIN).unwrap())
            .as_deref(),
        Some("text")
    );
    assert_eq!(
        class_object::decode(
            view.integer(view.slot(string, class_object::FORMAT).unwrap())
                .unwrap()
        ),
        Some((Format::Bytes, 0))
    );
    let small_integer = view.class_named("SmallInteger").unwrap();
    let small_integer_index = view
        .integer(view.slot(small_integer, class_object::CLASS_INDEX).unwrap())
        .unwrap();
    assert_eq!(
        heap.classes()
            .immediates()
            .small_integer
            .map(|c| i64::from(c.get())),
        Some(small_integer_index)
    );
    assert_eq!(
        heap.class_index_of(Oop::small_integer(7).unwrap())
            .map(|c| i64::from(c.get())),
        Some(small_integer_index)
    );
    assert!(heap.classes().immediates().character.is_some());
    // One class for the immediate Floats and the others.
    let float = view
        .class_named("Float")
        .and_then(|class| view.integer(view.slot(class, class_object::CLASS_INDEX).unwrap()));
    assert_eq!(
        heap.classes()
            .immediates()
            .small_float
            .map(|c| i64::from(c.get())),
        float
    );

    // Class variables and class-instance variables.
    let counter = view.class_named("Counter").unwrap();
    let class_variables = view.slots(view.slot(counter, class_object::CLASS_VARIABLES).unwrap());
    assert_eq!(class_variables.len(), 1);
    let default_binding = class_variables[0];
    assert_eq!(heap.tag(default_binding), SHARED);
    assert!(!view.is_sealed_binding(default_binding));
    // Lazy initialisation needs `var` (ADR-014 §4); the image records the declarations as
    // `{ name. #var }` pairs (runtime layout version 8), which `var_declarations` reads back.
    assert_eq!(view.var_declarations(counter), ["Default", "instances"]);
    assert_eq!(
        view.slot(default_binding, global_binding::KEY),
        view.find_symbol("Default")
    );
    assert_eq!(view.slot(default_binding, global_binding::VALUE), Some(nil));
    // Layout version 7 (ADR-019 A.2): the inline orec of the binding's VALUE, Unlocked(0).
    assert_eq!(
        view.slot(default_binding, global_binding::OREC),
        Oop::small_integer(global_binding::OREC_UNLOCKED_ZERO)
    );
    let counter_meta = class_of(&view, counter);
    let default = view.method_at(counter_meta, "default").unwrap();
    let literals = view.slots(default);
    assert!(
        literals[method::LITERALS_START..].contains(&default_binding),
        "the class-variable literal is the binding object"
    );
    let mut of_meta = view.selectors(counter_meta);
    of_meta.sort();
    assert_eq!(of_meta, ["default", "noteInstance"]);
    let meta_names: Vec<String> = view
        .slots(
            view.slot(counter_meta, class_object::INSTANCE_VARIABLE_NAMES)
                .unwrap(),
        )
        .into_iter()
        .map(|s| view.text(s).unwrap())
        .collect();
    assert_eq!(meta_names, ["instances"]);
    assert_eq!(heap.len(counter), class_object::SLOT_COUNT + 1);
    let note = view.method_at(counter_meta, "noteInstance").unwrap();
    let decoded = Instruction::decode_all(view.bytecodes(note).unwrap()).unwrap();
    assert!(
        decoded
            .iter()
            .any(|(_, i)| *i == Instruction::PushReceiverVariable(class_object::SLOT_COUNT as u16)),
        "the class-instance variable sits after the runtime slots: {decoded:?}"
    );
    assert_eq!(
        class_object::decode(
            view.integer(view.slot(counter_meta, class_object::FORMAT).unwrap())
                .unwrap()
        ),
        Some((Format::Pointers, class_object::SLOT_COUNT as u32 + 1))
    );

    // Globals.
    let transcript = view.global("Transcript").unwrap();
    assert_eq!(
        class_of(&view, transcript),
        view.class_named("TranscriptStream").unwrap()
    );
    assert_eq!(heap.len(transcript), 1);
    assert_eq!(heap.slot(transcript, 0), nil);
    assert_eq!(heap.tag(transcript), SHARED);
    assert_eq!(heap.branch(transcript), Branch::Identity);
    let smalltalk = view.global("Smalltalk").unwrap();
    assert_eq!(view.special(special_objects::SMALLTALK), smalltalk);
    assert_eq!(heap.len(smalltalk), 0);
    assert_eq!(view.global("Object"), Some(object));
    let binding = view.global_binding("Object").unwrap();
    assert_eq!(heap.tag(binding), SHARED);
    assert_eq!(heap.len(binding), global_binding::SLOT_COUNT);
    assert_eq!(
        view.slot(binding, global_binding::KEY),
        view.find_symbol("Object")
    );
    assert_eq!(
        view.slot(binding, global_binding::OREC),
        Oop::small_integer(0),
        "every binding's orec starts Unlocked(0) (layout version 7)"
    );
    assert_eq!(heap.tag(view.special(special_objects::GLOBALS)), SHARED);
    let mut global_names = view.global_names();
    assert_eq!(global_names.len(), plan.globals.len());
    let sorted_names = {
        global_names.sort();
        global_names
    };
    assert_eq!(view.global_names(), sorted_names);
    assert_eq!(view.global("zork"), None);
    let pragma_method = view.method_at(literals_class, "pragma").unwrap();
    assert!(
        view.slots(pragma_method)[method::LITERALS_START..]
            .contains(&view.global_binding("Transcript").unwrap()),
        "a global literal is the binding object"
    );

    // Literals of every kind.
    let literals_method = view.method_at(literals_class, "literals").unwrap();
    let array = view.slot(literals_method, method::LITERALS_START).unwrap();
    let literal_array = view.class_named("LiteralArray").unwrap();
    assert_eq!(heap.tag(array), Tag::VALUE);
    assert!(
        heap.is_completed(array),
        "an array literal is a completed value (§1.11, ADR-042)"
    );
    assert_eq!(heap.branch(array), Branch::Value);
    assert_eq!(class_of(&view, array), literal_array);
    let items = view.slots(array);
    assert_eq!(items.len(), 13);
    assert_eq!(items[0].small_integer_value(), Some(1));
    assert_eq!(items[1].character_value(), Some(u32::from('a')));
    assert_eq!(view.text(items[2]).as_deref(), Some("str"));
    assert!(heap.is_completed(items[2]));
    assert_eq!(heap.tag(items[2]), Tag::VALUE);
    assert_eq!(class_of(&view, items[2]), string);
    assert_eq!(Some(items[3]), view.find_symbol("sym"));
    assert_eq!(heap.tag(items[4]), Tag::VALUE);
    assert_eq!(heap.branch(items[4]), Branch::Value);
    assert_eq!(class_of(&view, items[4]), literal_array);
    let nested = view.slots(items[4]);
    assert_eq!(Some(nested[0]), view.find_symbol("nested"));
    assert_eq!(nested[1].small_integer_value(), Some(2));
    assert_eq!(view.bytes(items[5]), Some(&[1u8, 2, 3][..]));
    assert_eq!(heap.tag(items[5]), Tag::VALUE);
    assert_eq!(
        class_of(&view, items[5]),
        view.class_named("ByteArray").unwrap()
    );
    assert_eq!(items[6], nil);
    assert_eq!(items[7], t);
    assert_eq!(items[8], f);
    assert_eq!(items[9].small_float_value(), Some(1.5));
    assert_eq!(
        class_of(&view, items[9]),
        view.class_named("Float").unwrap()
    );
    for (item, expected) in [
        (items[10], 123_456_789_012_345_678_901_234_567_890i128),
        (items[11], -5_000_000_000_000_000_000_000i128),
        (items[12], i128::from(i64::MAX)),
    ] {
        assert_eq!(heap.format(item), Format::Bytes);
        assert!(heap.is_completed(item));
        assert_eq!(heap.tag(item), Tag::VALUE);
        assert_eq!(
            class_of(&view, item),
            view.class_named("LargeInteger").unwrap()
        );
        assert_eq!(decode_large_integer(&view, item), expected);
    }
    assert_eq!(
        view.bytes(items[12]).unwrap(),
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F]
    );
    let big = view.method_at(literals_class, "big").unwrap();
    let two_62 = view.slot(big, method::LITERALS_START).unwrap();
    assert_eq!(decode_large_integer(&view, two_62), 1i128 << 62);
    assert_eq!(view.bytes(two_62).unwrap(), &[0, 0, 0, 0, 0, 0, 0, 0x40]);

    // Blocks and manifests.
    let blocks = view.method_at(literals_class, "blocks").unwrap();
    let outer = view.slots(blocks)[method::LITERALS_START..]
        .iter()
        .copied()
        .find(|l| l.is_reference() && heap.format(*l) == Format::CompiledCode)
        .unwrap();
    assert_eq!(
        class_of(&view, outer),
        view.class_named("CompiledBlock").unwrap()
    );
    assert_eq!(heap.tag(outer), Tag::RUNTIME);
    assert_eq!(view.slot(outer, block::HOME_METHOD), Some(blocks));
    assert_eq!(
        view.integer(view.slot(outer, block::HOME_DEPTH).unwrap()),
        Some(1)
    );
    assert_eq!(view.slot(outer, block::CONTAINS_NLR), Some(t));
    assert_eq!(
        view.integer(view.slot(outer, block::NUM_ARGS).unwrap()),
        Some(1)
    );
    let outer_temps = view.slots(view.slot(outer, block::TEMPS).unwrap());
    assert_eq!(outer_temps.len(), 1);
    let pair = view.slots(outer_temps[0]);
    assert_eq!(view.text(pair[0]).as_deref(), Some("y"));
    assert_eq!(view.text(pair[1]).as_deref(), Some("argument"));
    let span = view.slots(view.slot(outer, block::SOURCE).unwrap());
    assert_eq!(span.len(), 2);
    let (start, end) = (
        view.integer(span[0]).unwrap() as usize,
        view.integer(span[1]).unwrap() as usize,
    );
    let blocks_source = view
        .text(view.slot(blocks, method::SOURCE).unwrap())
        .unwrap();
    assert_eq!(&blocks_source[start..end], "[ :y | x := x + y. [ ^ x ] ]");
    let manifest = view.slot(outer, block::MANIFEST).unwrap();
    assert_eq!(
        class_of(&view, manifest),
        view.class_named("CaptureManifest").unwrap()
    );
    assert_eq!(heap.tag(manifest), Tag::VALUE, "manifests are read-only");
    assert_eq!(heap.branch(manifest), Branch::Identity);
    let manifest_layout = &plan.class("CaptureManifest").unwrap().layout.instance;
    let slot_of = |name: &str| manifest_layout.iter().position(|n| n == name).unwrap();
    let immutable = view.slots(view.slot(manifest, slot_of("immutableBindings")).unwrap());
    assert!(immutable.is_empty());
    let mutable = view.slots(view.slot(manifest, slot_of("mutableCells")).unwrap());
    assert_eq!(mutable.len(), 1);
    assert_eq!(heap.tag(mutable[0]), Tag::VALUE);
    let triple = view.slots(mutable[0]);
    assert_eq!(view.text(triple[0]).as_deref(), Some("x"));
    assert_eq!(view.integer(triple[1]), Some(1));
    assert_eq!(view.integer(triple[2]), Some(0));
    assert_eq!(view.slot(manifest, slot_of("referencesSelf")), Some(f));
    assert_eq!(view.slot(manifest, slot_of("hasNonLocalReturn")), Some(t));
    let home = view.slots(view.slot(manifest, slot_of("homeDescriptor")).unwrap());
    assert_eq!(view.text(home[0]).as_deref(), Some("Literals"));
    assert_eq!(view.text(home[1]).as_deref(), Some("blocks"));
    assert_eq!(view.integer(home[2]), Some(1));
    assert_eq!(home[3], t);
    let nested = view.slots(view.slot(manifest, slot_of("nestedDependencies")).unwrap());
    assert_eq!(nested.len(), 1);
    let inner = view.slots(outer)[block::LITERALS_START..]
        .iter()
        .copied()
        .find(|l| l.is_reference() && heap.format(*l) == Format::CompiledCode)
        .unwrap();
    assert_eq!(view.slot(inner, block::MANIFEST), Some(nested[0]));
    assert_eq!(view.slot(inner, block::HOME_METHOD), Some(blocks));
    assert_eq!(
        view.integer(view.slot(inner, block::HOME_DEPTH).unwrap()),
        Some(2)
    );
    let inner_mutable = view.slots(view.slot(nested[0], slot_of("mutableCells")).unwrap());
    let inner_triple = view.slots(inner_mutable[0]);
    assert_eq!(view.integer(inner_triple[1]), Some(2));
    assert_eq!(
        view.slots(view.slot(nested[0], slot_of("nestedDependencies")).unwrap())
            .len(),
        0
    );
    let inner_code = Instruction::decode_all(view.bytecodes(inner).unwrap()).unwrap();
    assert!(
        inner_code
            .iter()
            .any(|(_, i)| *i == Instruction::ReturnNonLocal)
    );

    // Primitive declarations and pragmas.
    let with_primitive = view.method_at(literals_class, "withPrimitive").unwrap();
    let primitive = view.slots(view.slot(with_primitive, method::PRIMITIVE).unwrap());
    assert_eq!(primitive.len(), 4);
    assert_eq!(Some(primitive[0]), view.find_symbol("yourself"));
    assert_eq!(Some(primitive[1]), view.find_symbol("Kernel"));
    assert_eq!(Some(primitive[2]), view.find_symbol("pure"));
    assert_eq!(view.integer(primitive[3]), Some(0));
    let temps = view.slots(view.slot(with_primitive, method::TEMPS).unwrap());
    let pair = view.slots(temps[0]);
    assert_eq!(view.text(pair[0]).as_deref(), Some("code"));
    assert_eq!(view.text(pair[1]).as_deref(), Some("temporary"));
    assert_eq!(view.slot(with_primitive, method::PRAGMAS), Some(nil));
    let pragma_method = view.method_at(literals_class, "pragma").unwrap();
    let pragmas = view.slots(view.slot(pragma_method, method::PRAGMAS).unwrap());
    assert_eq!(pragmas.len(), 1);
    let pragma = view.slots(pragmas[0]);
    assert_eq!(Some(pragma[0]), view.find_symbol("conforms:"));
    let arguments = view.slots(pragma[1]);
    assert_eq!(view.text(arguments[0]).as_deref(), Some("F-1"));
    assert_eq!(heap.tag(pragmas[0]), Tag::RUNTIME);
    assert_eq!(
        heap.tag(pragma[1]),
        Tag::VALUE,
        "pragma arguments are a read-only Array the corpus can read"
    );
    let arithmetic = view.method_at(literals_class, "arithmetic:").unwrap();
    let decoded = Instruction::decode_all(view.bytecodes(arithmetic).unwrap()).unwrap();
    assert!(
        decoded
            .iter()
            .any(|(_, i)| matches!(i, Instruction::SendSpecial(_)))
    );

    // Well-known classes.
    assert_eq!(view.well_known(well_known_classes::OBJECT), object);
    assert_eq!(view.well_known(well_known_classes::MESSAGE), nil);
    assert_eq!(
        view.well_known(well_known_classes::CAPTURE_MANIFEST),
        view.class_named("CaptureManifest").unwrap()
    );
    // The kernel's class of a name: at its place there, or the first that the class table has.
    for name in ["Object", "CaptureManifest", "Message"] {
        assert_eq!(view.kernel_class(name), view.class_named(name), "{name}");
    }
    assert_eq!(
        heap.len(view.special(special_objects::WELL_KNOWN_CLASSES)),
        well_known_classes::COUNT
    );

    // The inspect report agrees.
    let inspected = inspect_image(&bytes).unwrap();
    assert_eq!(inspected.classes, plan.classes.len());
    assert_eq!(inspected.class_records, 2 * plan.classes.len());
    assert_eq!(inspected.methods, plan.methods.len());
    assert_eq!(inspected.symbols, report.stats.symbols);
    assert_eq!(inspected.globals, plan.globals.len());
    assert!(inspected.has_smalltalk);
    assert_eq!(inspected.persisted_roots, 1);
    assert_eq!(inspected.value_state_bytes, ValuesState::BYTES);
    assert!(inspected.value_state.is_some());
    assert_eq!(inspected.descriptors, report.stats.value_classes);
    assert!(inspected.objects > 100);
    assert!(inspected.well_known.contains(&("Object", true)));
    assert!(inspected.well_known.contains(&("Message", false)));
    assert_eq!(inspected.header.corpus_hash_hex(), plan.corpus_hash_hex());
    assert!(inspected.header.has_sources());
    let text = inspected.to_string();
    assert!(
        text.contains("corpus hash:") && text.contains("missing: "),
        "{text}"
    );
    assert!(
        INSPECT_BASE.is_multiple_of(8),
        "the inspect base is a heap base"
    );
}

#[test]
fn an_image_carrying_a_second_nil_true_or_false_is_refused() {
    // The administrator's decision D190 (2), slice WS-K93: nil, true and false are the one
    // instance of their class each — the `== nil` fast paths answer false for every other
    // reference on that ground —, so the loader refuses an image that carries another object of
    // `UndefinedObject`, `True` or `False`, completed (a second nil by representation) or
    // construction storage, wherever it lies. The image as built, and saved again, loads.
    let plan = plan_kernel("singletons", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    for (special, completed) in [
        (None, false),
        (Some(special_objects::NIL), true),
        (Some(special_objects::TRUE), false),
        (Some(special_objects::FALSE), true),
    ] {
        let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
        let mut heap = loaded.heap;
        let mut roots = mt_heap::RootSet {
            oops: loaded.roots.clone(),
        };
        if let Some(k) = special {
            let one = ImageView::new(&heap).unwrap().special(k);
            let class = heap.class_index_of(one).unwrap();
            let worker = heap.worker();
            let second = heap
                .alloc(
                    worker,
                    &mut roots,
                    mt_heap::AllocRequest::new(class, Format::Pointers, 0).in_branch(Branch::Value),
                )
                .unwrap();
            if completed {
                heap.complete_value(second, heap.ident_hash(one)).unwrap();
            }
            roots.push(second);
        }
        let saved = heap
            .save(&mut [&mut roots], &image_meta(&plan, true))
            .unwrap();
        let reloaded = Heap::load(&saved, 0x5000_0000);
        match special {
            None => assert!(reloaded.is_ok(), "the image as built"),
            Some(_) => assert_eq!(
                reloaded.err(),
                Some(mt_heap::ImageError::Corrupt(
                    "a second instance of nil's, true's or false's class"
                )),
                "{special:?}"
            ),
        }
    }
}

#[test]
fn an_image_carrying_a_held_or_a_lent_cell_is_refused() {
    // ADR-019 D.6 (§3.4): a hold lasts one step, so a save finds none, and an access that meets one
    // waits until it ends. The loader refuses an image in which a cell of a shared storage is held,
    // whichever cell; one whose cells are unlocked at any version loads. So it is with a cell that a
    // grant covers (§4.14.1): an image keeps no lease, and nobody could return it.
    use mt_core::layout::{shared_storage_object as so, well_known_classes};
    let plan = plan_kernel(
        "held-cell",
        &[(
            "SharedStorage",
            "Class { #name : #SharedStorage, #superclass : #IdentityObject }",
        )],
        GLOBALS,
    );
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    for held in [
        None,
        Some((0, so::OREC_TX_LOCKED)),
        Some((2, so::OREC_TX_LOCKED)),
        Some((1, so::OREC_GRANTED)),
        Some((2, so::OREC_LENT)),
    ] {
        let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
        let mut heap = loaded.heap;
        let mut roots = mt_heap::RootSet {
            oops: loaded.roots.clone(),
        };
        let class = {
            let classes = ImageView::new(&heap)
                .unwrap()
                .special(special_objects::WELL_KNOWN_CLASSES);
            let class = heap.slot(classes, well_known_classes::SHARED_STORAGE);
            heap.classes()
                .iter()
                .find(|(_, record)| record.class_object == class)
                .expect("the kernel has the class")
                .0
        };
        let worker = heap.worker();
        let storage = heap
            .alloc(
                worker,
                &mut roots,
                mt_heap::AllocRequest::new(class, Format::Pointers, so::slot_count(3)),
            )
            .unwrap();
        let int = |n| Oop::small_integer(n).unwrap();
        heap.set_slot(storage, so::STATE, int(0));
        heap.set_slot(storage, so::SIZE, int(3));
        for i in 0..3 {
            let state = (held.filter(|&(cell, _)| cell == i)).map_or(so::OREC_UNLOCKED, |(_, s)| s);
            heap.set_slot(storage, so::value_slot(i), int(1));
            heap.set_slot(
                storage,
                so::orec_slot(i),
                int(9 << so::OREC_STATE_BITS | state),
            );
        }
        roots.push(storage);
        let saved = heap
            .save(&mut [&mut roots], &image_meta(&plan, true))
            .unwrap();
        assert_eq!(
            Heap::load(&saved, 0x5000_0000).err(),
            held.map(|_| mt_heap::ImageError::Corrupt("a held or lent cell of a shared storage")),
            "{held:?}"
        );
    }
}

/// Slice WS-LY2 (§28.3; ADR-005's amendment): a method that goes to a variable by name means
/// something in its session alone, so no image is saved with one. The save names the method, whether
/// the instruction is the method's own or that of a block deep in it, on either side of the class.
#[test]
fn a_save_refuses_code_that_goes_to_a_variable_by_name() {
    let purse = "Class { #name : #Purse, #superclass : #IdentityObject, #instVars : [ 'a' ] }\n\
                 Purse >> plain [ ^ a ]\n\
                 Purse >> deep: x [ ^ [ [ a yourself ] ] ]\n\
                 Purse class >> deep: x [ ^ [ [ x yourself ] ] ]";
    let plan = plan_kernel("session-code", &[("Purse", purse)], GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    // The side, the selector, and how many blocks deep the instruction lies.
    for (seeded, refused) in [
        (None, None),
        (Some((false, "plain", 0)), Some("Purse >> plain")),
        (Some((false, "deep:", 2)), Some("Purse >> deep:")),
        (Some((true, "deep:", 1)), Some("Purse class >> deep:")),
    ] {
        let mut heap = Heap::load(&bytes, 0x4000_0000).unwrap().heap;
        let named = |heap: &Heap, name: &str| {
            let is_it = |oop: Oop| oop.is_reference() && heap.bytes(oop) == name.as_bytes();
            let mut classes = heap.classes().iter();
            classes.find(|(_, c)| is_it(c.name_symbol)).unwrap()
        };
        let (byte_array, _) = named(&heap, "ByteArray");
        if let Some((class_side, selector, depth)) = seeded {
            let mut roots = mt_heap::RootSet::new();
            let request = mt_heap::AllocRequest::bytes(byte_array, 3).in_branch(Branch::Value);
            let by_name = heap.alloc(heap.worker(), &mut roots, request).unwrap();
            let code = [
                Instruction::PushReceiverVariableByName(0),
                Instruction::ReturnMethod,
            ];
            heap.set_bytes(
                by_name,
                &code.iter().flat_map(|i| i.encoded()).collect::<Vec<u8>>(),
            );
            let class = named(&heap, "Purse").1.class_object;
            let class = if class_side {
                let side = heap.class_index(class);
                heap.classes().get(side).unwrap().class_object
            } else {
                class
            };
            let dictionary = MethodDictionary::of_class(&heap, class).unwrap().unwrap();
            let (_, mut at) = dictionary
                .entries(&heap)
                .find(|(name, _)| heap.bytes(*name) == selector.as_bytes())
                .unwrap();
            for _ in 0..depth {
                at = (method::LITERALS_START..heap.len(at))
                    .map(|k| heap.slot(at, k))
                    .find(|l| l.is_reference() && heap.format(*l) == Format::CompiledCode)
                    .unwrap();
            }
            heap.set_slot(at, block::BYTECODES, by_name);
        }
        let saved = mt_boot::save_heap(
            &mut heap,
            byte_array,
            &[0; 16],
            &mut |heap, oop| {
                heap.complete_value(oop, 1).unwrap();
                Ok(())
            },
            &image_meta(&plan, true),
            &[],
        );
        match (saved, refused) {
            (Ok(_), None) => {}
            (Err(error @ HeapBuildError::SessionCode(_)), Some(method)) => {
                let text = error.to_string();
                assert!(text.starts_with(method), "{text}");
            }
            (saved, _) => panic!("{seeded:?}: {:?}", saved.map(|image| image.len())),
        }
    }
}

/// The live compiler's interning (`LiveHeap::intern_symbol`; ADR-038 B) through two rehashes of the
/// table it shares with the interpreter: it allocates the array the rule asks for, every name is one
/// Symbol, and the image's own stay found.
#[test]
fn the_live_compiler_interns_through_a_rehash() {
    use mt_boot::ImageBuilder;
    let plan = plan_kernel("live-rehash", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let options = BootOptions::default();
    let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
    let mut heap = loaded.heap;
    let values = restore_values(&heap, &loaded.roots).unwrap();
    let mut roots = mt_heap::RootSet { oops: loaded.roots };
    let yourself = ImageView::new(&heap).unwrap().find_symbol("yourself");
    let before = heap.check_symbols().unwrap();
    let mut live = LiveHeap::new(&mut heap, &mut roots, &values).unwrap();
    let mut names = Vec::new();
    while live.heap().check_symbols().unwrap().slots < 4 * before.slots {
        let name = format!("live{}", names.len());
        let symbol = live.intern_symbol(&name).unwrap();
        let again = live.intern_symbol(&name).unwrap();
        assert_eq!(
            live.oop(symbol).unwrap(),
            live.oop(again).unwrap(),
            "{name}"
        );
        names.push((name, symbol));
    }
    for (name, symbol) in &names {
        let hash = live.heap().symbol_hash(name.as_bytes());
        let found = live.heap().find_symbol(hash, name.as_bytes()).unwrap();
        assert_eq!(found, Some(live.oop(*symbol).unwrap()), "{name}");
    }
    let after = heap.check_symbols().unwrap();
    assert_eq!(after.symbols, before.symbols + names.len());
    let view = ImageView::new(&heap).unwrap();
    assert_eq!(view.find_symbol("yourself"), yourself);
}

#[test]
fn an_image_whose_method_dictionary_holds_no_selector_or_no_method_is_refused() {
    // ADR-039 E.1, the review of slice WS-M1: in a kernel image a selector is an instance of the
    // image's own Symbol, not any completed byte value, and a method one of its CompiledMethod, not
    // any compiled code — a block's, whose slots a send would read as a method's. The image as
    // built, and saved again, loads.
    let plan = plan_kernel("dictionaries", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    for refusal in [
        None,
        Some("a method dictionary's selector is no Symbol"),
        Some("a method dictionary's method is no CompiledMethod"),
    ] {
        let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
        let mut heap = loaded.heap;
        let mut roots = mt_heap::RootSet {
            oops: loaded.roots.clone(),
        };
        if let Some(refusal) = refusal {
            let selector = refusal.contains("selector");
            let view = ImageView::new(&heap).unwrap();
            let object = view.well_known(well_known_classes::OBJECT);
            let (index, request) = if selector {
                let class = known_classes(&view).unwrap().string;
                (
                    method_dictionary::SELECTORS,
                    mt_heap::AllocRequest::bytes(class, 3).in_branch(Branch::Value),
                )
            } else {
                let class = view.well_known(well_known_classes::COMPILED_BLOCK);
                (
                    method_dictionary::METHODS,
                    mt_heap::AllocRequest::new(
                        class_index_of(&view, class).unwrap(),
                        Format::CompiledCode,
                        block::LITERALS_START,
                    )
                    .with_tag(Tag::RUNTIME),
                )
            };
            let worker = heap.worker();
            roots.push(object);
            let other = heap.alloc(worker, &mut roots, request).unwrap();
            let object = roots.pop().unwrap();
            let dictionary = MethodDictionary::of_class(&heap, object).unwrap().unwrap();
            let [_, selectors, _] = dictionary.oops();
            let (held, _) = dictionary.entries(&heap).next().unwrap();
            let slot = (0..dictionary.capacity())
                .find(|k| heap.slot(selectors, *k) == held)
                .unwrap();
            if selector {
                // The hash of the Symbol it replaces: the entry stays reachable.
                heap.complete_value(other, heap.ident_hash(held)).unwrap();
            }
            let array = heap.slot(dictionary.oops()[0], index);
            heap.set_slot(array, slot, other);
        }
        let saved = heap
            .save(&mut [&mut roots], &image_meta(&plan, true))
            .unwrap();
        assert_eq!(
            Heap::load(&saved, 0x5000_0000).err(),
            refusal.map(mt_heap::ImageError::Corrupt)
        );
    }
}

#[test]
fn builds_are_deterministic_and_sources_are_optional() {
    let plan = plan_kernel("determinism", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let options = BootOptions::default();
    let (a, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    let (b, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    assert_eq!(a, b, "two builds of the same plan are byte-identical");

    let other_salt = BootOptions {
        hash_salt: 12345,
        ..BootOptions::default()
    };
    let (c, _) = build_image_bytes(&plan, &other_salt, Box::new(ValuesCompleter::new())).unwrap();
    assert_ne!(a, c, "the salt changes the hashes");
    assert_eq!(a.len(), c.len());

    let without_sources = BootOptions {
        include_sources: false,
        ..BootOptions::default()
    };
    let (d, report) =
        build_image_bytes(&plan, &without_sources, Box::new(ValuesCompleter::new())).unwrap();
    assert!(d.len() < a.len(), "{} < {}", d.len(), a.len());
    assert!(report.stats.strings < 20);
    let loaded = Heap::load(&d, 0x8000).unwrap();
    assert!(!image_flags::has_sources(loaded.meta.flags));
    let view = ImageView::new(&loaded.heap).unwrap();
    let object = view.class_named("Object").unwrap();
    let yourself = view.lookup(object, "yourself").unwrap();
    assert_eq!(view.slot(yourself, method::SOURCE), Some(view.nil()));
    let literals = view.class_named("Literals").unwrap();
    let blocks = view.method_at(literals, "blocks").unwrap();
    let outer = view.slots(blocks)[method::LITERALS_START..]
        .iter()
        .copied()
        .find(|l| l.is_reference() && loaded.heap.format(*l) == Format::CompiledCode)
        .unwrap();
    assert_eq!(view.slot(outer, block::SOURCE), Some(view.nil()));
    assert!(view.lookup(object, "isNil").is_some());
}

#[test]
fn handles_survive_collection_at_every_allocation() {
    let plan = plan_kernel("gc-stress", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let options = BootOptions::default();
    let mut builder = HeapImageBuilder::with_config(
        Box::new(ValuesCompleter::new()),
        HeapConfig {
            initial_words: 1 << 14,
            gc_stress: true,
            hash_salt: options.hash_salt,
            id_key: options.id_key,
            ..HeapConfig::default()
        },
    );
    let stats = lower_plan(&plan, &options, &mut builder).unwrap();
    let collections = builder.heap().stats().collections;
    assert!(collections > 500, "{collections} collections");
    let bytes = builder.image_bytes(&image_meta(&plan, true)).unwrap();
    let report = inspect_image(&bytes).unwrap();
    assert_eq!(report.methods, stats.methods);
    assert_eq!(report.classes, stats.classes);
    assert_eq!(report.symbols, stats.symbols);
    let loaded = Heap::load(&bytes, 0x1_0000).unwrap();
    let view = ImageView::new(&loaded.heap).unwrap();
    let object = view.class_named("Object").unwrap();
    let yourself = view.lookup(object, "yourself").unwrap();
    assert_eq!(
        Instruction::decode_all(view.bytecodes(yourself).unwrap())
            .unwrap()
            .len(),
        2
    );
    // The same reachability graph in the same order: identical to the unstressed build
    // except for the saved base, so the counts and every symbol agree.
    let (plain, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new())).unwrap();
    let plain_report = inspect_image(&plain).unwrap();
    assert_eq!(plain_report.objects, report.objects);
    assert_eq!(plain_report.heap_words, report.heap_words);
}

#[test]
fn lowering_errors_name_the_cause() {
    // A plan with errors is refused.
    let mut plan = plan_kernel("errors", TEST_CLASSES, GLOBALS);
    plan.errors.push(mt_boot::BootError {
        kind: mt_boot::BootErrorKind::Hierarchy,
        path: PathBuf::from("x"),
        line: 0,
        column: 0,
        message: "boom".into(),
    });
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert_eq!(error, LowerError::PlanErrors(1));

    // A missing required class.
    let dir = temp_dir("missing-class");
    write_kernel(&dir, &[], "");
    std::fs::remove_file(dir.join("Kernel/Metaclass.class.st")).unwrap();
    let plan = plan_corpus(&dir, &BootOptions::default()).unwrap();
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert!(
        matches!(&error, LowerError::MissingClass { name, .. } if name == "Metaclass"),
        "{error}"
    );
    assert!(error.to_string().contains("Metaclass"));
    let _ = std::fs::remove_dir_all(&dir);

    // ADR-023 A.6, D.2 (slice WS-W2.1, runtime layout version 10): a `#weak` class plans and
    // lowers to the heap's weak format, its class record and FORMAT slot naming it, and the image
    // of the binary's layout (10 then, 11 since slice WS-PF6) travels with it.
    let plan = plan_kernel(
        "weak",
        &[(
            "Weakling",
            "Class { #name : #Weakling, #superclass : #IdentityObject, #type : #weak }",
        )],
        "",
    );
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
    const { assert!(RUNTIME_LAYOUT_VERSION >= 10) };
    assert_eq!(
        image_flags::layout_version(loaded.meta.flags),
        RUNTIME_LAYOUT_VERSION
    );
    let view = ImageView::new(&loaded.heap).unwrap();
    let weakling = view.class_named("Weakling").unwrap();
    let record = loaded
        .heap
        .classes()
        .get(
            mt_core::ClassIndex::new(
                view.integer(view.slot(weakling, class_object::CLASS_INDEX).unwrap())
                    .unwrap() as u32,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!((record.format, record.instance_size), (Format::Weak, 0));
    assert_eq!(
        view.integer(view.slot(weakling, class_object::FORMAT).unwrap())
            .and_then(class_object::decode),
        Some((Format::Weak, 0))
    );

    // ADR-023 A.6, D.1, D.6 (slice WS-W2.2): an `#ephemeron` class plans and lowers to the heap's
    // format kind 5 — the lowering's guard of a shape without a heap format is gone with the last
    // such shape —, its class record and FORMAT slot naming it with its two named slots, the key
    // first, and the image of layout 10 travels with it.
    let plan = plan_kernel(
        "ephemeron",
        &[(
            "Pairing",
            "Class { #name : #Pairing, #superclass : #IdentityObject, #type : #ephemeron, #instVars : [ 'key', 'value' ] }",
        )],
        "",
    );
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    assert_eq!(
        plan.classes
            .iter()
            .find(|c| c.name == "Pairing")
            .unwrap()
            .shape,
        InstanceShape::Ephemeron
    );
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    let loaded = Heap::load(&bytes, 0x4000_0000).unwrap();
    assert_eq!(
        image_flags::layout_version(loaded.meta.flags),
        RUNTIME_LAYOUT_VERSION
    );
    let view = ImageView::new(&loaded.heap).unwrap();
    let pairing = view.class_named("Pairing").unwrap();
    let record = loaded
        .heap
        .classes()
        .get(
            mt_core::ClassIndex::new(
                view.integer(view.slot(pairing, class_object::CLASS_INDEX).unwrap())
                    .unwrap() as u32,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        (record.format, record.instance_size),
        (Format::Ephemeron, 2)
    );
    assert_eq!(
        view.integer(view.slot(pairing, class_object::FORMAT).unwrap())
            .and_then(class_object::decode),
        Some((Format::Ephemeron, 2))
    );

    // A global bound to a value class.
    let plan = plan_kernel(
        "value-global",
        TEST_CLASSES,
        ", #globals : { #Smalltalk : #SystemDictionary, #Transcript : #TranscriptStream, #Origin : #Point }",
    );
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert_eq!(
        error,
        LowerError::ValueGlobal {
            global: "Origin".into(),
            class: "Point".into(),
        }
    );

    // A scaled-decimal literal needs the corpus's ScaledDecimal (D175), which this kernel lacks.
    let plan = plan_kernel(
        "scaled",
        &[(
            "Scaled",
            "Class { #name : #Scaled, #superclass : #IdentityObject }\nScaled >> x [ ^ 1.5s2 ]",
        )],
        "",
    );
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert_eq!(
        error,
        LowerError::MissingClass {
            name: "ScaledDecimal".into(),
            needed_for: "scaled-decimal literals".into(),
        }
    );

    // Without `Smalltalk` among the globals the special object is nil; without a class a
    // well-known slot is nil.
    let plan = plan_kernel("no-smalltalk", &[], "");
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    let report = inspect_image(&bytes).unwrap();
    assert!(!report.has_smalltalk);
    assert!(report.well_known.contains(&("Context", false)));
    assert_eq!(report.methods, plan.methods.len());
}

/// D175 (the review of slice WS-L1a2): a loaded image finds `ScaledDecimal` by class, as the
/// one class besides the other numeric ones whose descriptor declares the numeric domain,
/// whatever the global `ScaledDecimal` holds; it refuses a class table with a second such class,
/// and takes a completed ScaledDecimal whose scale exceeds `Number::MAX_SCALE` for no number.
#[test]
fn scaled_decimals_are_found_by_class_and_their_scale_is_bounded() {
    let scaled_decimal = "\"Exact decimals.\"\nClass { #name : #ScaledDecimal, #superclass : \
         #ValueObject, #kind : #value, #domain : #numeric, #fields : [ #numerator, #denominator, \
         #scale ], #category : 'Kernel' }";
    let holder =
        "Class { #name : #Scaled, #superclass : #IdentityObject }\nScaled >> x [ ^ 1.5s2 ]";
    let plan = plan_kernel(
        "scaled-class",
        &[("ScaledDecimal", scaled_decimal), ("Scaled", holder)],
        GLOBALS,
    );
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, report) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    assert_eq!(report.stats.scaled_decimals, 1);
    let opened = open_image_bytes(&bytes, 0x5000_0000).unwrap();
    let heap = &opened.heap;
    let view = opened.view().unwrap();
    let class = class_index_of(&view, view.class_named("ScaledDecimal").unwrap()).unwrap();
    assert_eq!(opened.values.known().scaled_decimal, Some(class));
    let method = view
        .method_at(view.class_named("Scaled").unwrap(), "x")
        .unwrap();
    let literal = view.slot(method, method::LITERALS_START).unwrap();
    assert_eq!(heap.class_index_of(literal), Some(class));
    let number = opened.values.number_of(heap, literal).unwrap();
    assert_eq!(number.scaled_decimal_text().as_deref(), Some("1.5s2"));

    // The global rebound (to nil here): the class is still found, its instances still numbers.
    let binding = view.global_binding("ScaledDecimal").unwrap();
    heap.set_slot(binding, global_binding::VALUE, view.nil());
    assert_eq!(known_classes(&view).unwrap().scaled_decimal, Some(class));
    let values = restore_values(heap, &opened.roots).unwrap();
    assert!(values.number_of(heap, literal).is_some());

    // A completed ScaledDecimal with the scale 1001, which only a crafted image holds: the
    // image opens (the loader re-checks no completion rule), and the object is no number, so
    // nothing computes with its scale (`ScaledDecimal >> printOn:base:` prints its fields).
    let scale = view.slot(literal, 2).unwrap();
    heap.set_slot(literal, 2, Oop::small_integer(1001).unwrap());
    let values = restore_values(heap, &opened.roots).unwrap();
    assert!(values.number_of(heap, literal).is_none());
    assert!(values.semantic_equal(heap, literal, literal).unwrap());
    heap.set_slot(literal, 2, scale);
    assert!(values.number_of(heap, literal).is_some());
    assert!(restore_values(heap, &opened.roots).is_ok());

    // A second class declaring the numeric domain, which no declaration grants: refused.
    let other = class_index_of(&view, view.class_named("Scaled").unwrap()).unwrap();
    let record = heap.classes().get(other).unwrap();
    let descriptor = heap.classes().get(class).unwrap().descriptor;
    heap.classes()
        .set(
            other,
            mt_heap::ClassRecord {
                descriptor,
                instance_size: 3,
                ..record
            },
        )
        .unwrap();
    let error = known_classes(&view).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("both declare the numeric domain"),
        "{error}"
    );
    assert!(restore_values(heap, &opened.roots).is_err());
    // The live compiler's classes take the class from the session's values, found when the image
    // opened, not from a walk of the class table for each method (slice WS-K94): the walk, which
    // this table now refuses, is not made, and values that know none answer none.
    let classes = mt_boot::live::code_classes(&view, &opened.values).unwrap();
    assert_eq!(classes.scaled_decimal, Some(class));
    assert_eq!(mt_boot::inspect::scaled_decimal_class(&view), None);
    let unknowing = mt_values::Values::new(
        heap,
        mt_values::KnownClasses {
            scaled_decimal: None,
            ..*opened.values.known()
        },
    );
    let classes = mt_boot::live::code_classes(&view, &unknowing).unwrap();
    assert_eq!(classes.scaled_decimal, None);
    heap.classes().set(other, record).unwrap();
    assert!(restore_values(heap, &opened.roots).is_ok());
}

#[test]
fn descriptors_and_state_come_from_mt_values() {
    let plan = plan_kernel("descriptors", TEST_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, report) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    let value_classes = plan
        .classes
        .iter()
        .filter(|c| c.kind == ClassKind::Value)
        .count();
    assert_eq!(report.stats.value_classes, value_classes);
    assert_eq!(value_classes, 13);

    let opened = open_image_bytes(&bytes, 0x5000_0000).unwrap();
    let view = opened.view().unwrap();
    let heap = &opened.heap;
    let state = persisted_values_state(&view, &opened.roots).unwrap();
    assert_eq!(opened.values.state(), state);
    let descriptors = heap
        .classes()
        .iter()
        .filter(|(_, r)| r.descriptor.is_some())
        .count();
    assert_eq!(descriptors, value_classes);

    // A nominal class: fields are the interned Symbols, key and constraints by index.
    let point = view.class_named("Point").unwrap();
    let point_index = class_index_of(&view, point).unwrap();
    let descriptor = opened
        .values
        .describe_class(heap, point_index)
        .expect("Point is declared");
    assert_eq!(
        descriptor.field_names,
        [
            view.find_symbol("x").unwrap(),
            view.find_symbol("y").unwrap()
        ]
    );
    assert_eq!(descriptor.equality_key, [0]);
    assert_eq!(descriptor.constraints, [Some(Constraint::Number), None]);
    assert_eq!(descriptor.class_object, point);
    assert_eq!(
        heap.classes().get(point_index).unwrap().descriptor,
        Some(view.slot(point, class_object::DESCRIPTOR).unwrap())
    );
    // Privileged classes name their domain; nominal classes get fresh ids.
    let string = view.class_named("String").unwrap();
    let string_descriptor = opened
        .values
        .describe_class(heap, class_index_of(&view, string).unwrap())
        .unwrap();
    assert_eq!(string_descriptor.domain, DomainId::TEXT);
    assert!(string_descriptor.field_names.is_empty());
    let fraction = view.class_named("Fraction").unwrap();
    let fraction_descriptor = opened
        .values
        .describe_class(heap, class_index_of(&view, fraction).unwrap())
        .unwrap();
    assert_eq!(fraction_descriptor.domain, DomainId::NUMERIC);
    assert_eq!(fraction_descriptor.field_names.len(), 2);
    let undefined = view.class_named("UndefinedObject").unwrap();
    let undefined_descriptor = opened
        .values
        .describe_class(heap, class_index_of(&view, undefined).unwrap())
        .unwrap();
    assert!(undefined_descriptor.field_names.is_empty());
    assert_ne!(undefined_descriptor.domain, descriptor.domain);
    assert_ne!(undefined_descriptor.domain, DomainId::TEXT);
    // Abstract classes have none.
    let boolean = view.class_named("Boolean").unwrap();
    assert!(
        opened
            .values
            .describe_class(heap, class_index_of(&view, boolean).unwrap())
            .is_none()
    );
    // nil/true/false and every Symbol are completed values of mt-values' making.
    for oop in [view.nil(), view.special(special_objects::TRUE)] {
        assert!(opened.values.is_completed(heap, oop));
    }
    assert!(
        opened
            .values
            .is_completed(heap, view.find_symbol("Point").unwrap())
    );
    // Symbols are equal by identity and by mt-values' semantic equality.
    let a = view.find_symbol("x").unwrap();
    assert!(opened.values.semantic_equal(heap, a, a).unwrap());
    assert!(
        !opened
            .values
            .semantic_equal(heap, a, view.find_symbol("y").unwrap())
            .unwrap()
    );
}

#[test]
fn declaration_errors_are_reported() {
    // A constraint outside the vocabulary is an error of the plan (§1.9.2), which is not lowered;
    // mt-values rejects it from a plan that says nothing.
    let mut plan = plan_kernel(
        "bad-constraint",
        &[(
            "Weird",
            "Class { #name : #Weird, #superclass : #ValueObject, #kind : #value, #fields : [ #x ], #constraints : { #x : #weird } }",
        )],
        "",
    );
    assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
    assert_eq!(plan.errors[0].kind, mt_boot::BootErrorKind::Value);
    assert!(
        plan.errors[0]
            .to_string()
            .ends_with("Weird.class.st:1:7: #constraints entry #x of Weird has the unsupported constraint #weird (#number, #integer, #text, #value or #identity)"),
        "{}",
        plan.errors[0]
    );
    plan.errors.clear();
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert_eq!(
        error,
        LowerError::Builder(HeapBuildError::Completer(CompleterError::Declaration(
            DeclarationError::UnknownConstraint { index: 0 }
        )))
    );
    assert!(error.to_string().contains("constraint 0"), "{error}");

    // mt-values needs every privileged class.
    let dir = temp_dir("no-fraction");
    write_kernel(&dir, &[], "");
    std::fs::remove_file(dir.join("Kernel/Fraction.class.st")).unwrap();
    let plan = plan_corpus(&dir, &BootOptions::default()).unwrap();
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let error = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert!(
        matches!(
            &error,
            LowerError::Builder(HeapBuildError::Completer(CompleterError::Rejected(why)))
                if why.contains("Fraction")
        ),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR-016's classes: the `ExportProjection` descriptor (its layout is fixed by
/// `mt_core::layout::export_projection`), a kernel collection with a built-in projection and a
/// class that declares one.
const PROJECTION_CLASSES: &[(&str, &str)] = &[
    (
        "ExportProjection",
        "Class { #name : #ExportProjection, #superclass : #IdentityObject, #instVars : [ 'projectedClass', 'version', 'fields', 'kernel', 'depthLimit', 'nodeLimit', 'byteLimit', 'sequenceLimit' ] }",
    ),
    (
        "OrderedCollection",
        "Class { #name : #OrderedCollection, #superclass : #IdentityObject, #instVars : [ 'array', 'firstIndex', 'lastIndex' ] }",
    ),
    (
        "Report",
        "Class { #name : #Report, #superclass : #IdentityObject, #instVars : [ 'source', 'items', 'scratch' ], #exportProjection : { #fields : { #source : #immutableText, #items : #projection }, #limits : { #depth : 4, #sequenceLength : 10 } } }\nReport >> literals [ ^ #(#nested 2) ]",
    ),
    (
        "SpecialReport",
        "Class { #name : #SpecialReport, #superclass : #Report, #instVars : [ 'secret' ] }",
    ),
];

#[test]
fn export_projections_and_reference_free_marks_survive_the_image() {
    // ADR-016 §2–3, ADR-005 note "runtime layout version 3": the class object's sixteenth slot
    // holds the class's own established projection, a fresh read-only descriptor saved with
    // the image; the reference-free marks completion wrote come back with the headers.
    let plan = plan_kernel("projections", PROJECTION_CLASSES, GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, report) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    assert_eq!(
        report.stats.export_projections, 3,
        "Report's and the kernel ones of Array and OrderedCollection"
    );
    let loaded = Heap::load(&bytes, 0x6000_0000).unwrap();
    let heap = &loaded.heap;
    let view = ImageView::new(heap).unwrap();
    let nil = heap.nil();
    let class = |name: &str| view.class_named(name).unwrap();
    let projection_class = class("ExportProjection");
    let projection_of = |name: &str| {
        view.slot(class(name), class_object::EXPORT_PROJECTION)
            .unwrap()
    };
    use mt_core::layout::export_projection as ep;

    let declared = projection_of("Report");
    assert_eq!(class_of(&view, declared), projection_class);
    assert_eq!(heap.tag(declared), Tag::VALUE, "read-only");
    assert_eq!(
        heap.branch(declared),
        Branch::Identity,
        "its identity is the tag"
    );
    assert_eq!(heap.len(declared), ep::SLOT_COUNT);
    assert_eq!(
        view.slot(declared, ep::PROJECTED_CLASS),
        Some(class("Report"))
    );
    assert_eq!(
        view.integer(view.slot(declared, ep::VERSION).unwrap()),
        Some(1)
    );
    assert_eq!(view.slot(declared, ep::KERNEL), Some(nil));
    let fields = view.slot(declared, ep::FIELDS).unwrap();
    assert_eq!(heap.tag(fields), Tag::VALUE);
    let pairs: Vec<(String, String)> = view
        .slots(fields)
        .into_iter()
        .map(|pair| {
            assert_eq!(heap.tag(pair), Tag::VALUE);
            (
                view.text(view.slot(pair, 0).unwrap()).unwrap(),
                view.text(view.slot(pair, 1).unwrap()).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("source".to_string(), "immutableText".to_string()),
            ("items".to_string(), "projection".to_string())
        ]
    );
    assert_eq!(
        view.integer(view.slot(declared, ep::DEPTH_LIMIT).unwrap()),
        Some(4)
    );
    assert_eq!(view.slot(declared, ep::NODE_LIMIT), Some(nil));
    assert_eq!(view.slot(declared, ep::BYTE_LIMIT), Some(nil));
    assert_eq!(
        view.integer(view.slot(declared, ep::SEQUENCE_LIMIT).unwrap()),
        Some(10)
    );
    // The kernel projection names its extraction; a class without a projection, a subclass
    // (projections are found along the chain by the encoder, never copied) and every metaclass
    // hold nil.
    let kernel = projection_of("OrderedCollection");
    assert_eq!(class_of(&view, kernel), projection_class);
    assert_eq!(
        view.text(view.slot(kernel, ep::KERNEL).unwrap()).as_deref(),
        Some("ordered")
    );
    assert!(
        view.slots(view.slot(kernel, ep::FIELDS).unwrap())
            .is_empty()
    );
    assert_eq!(projection_of("SpecialReport"), nil);
    assert_eq!(projection_of("Object"), nil);
    assert_eq!(
        view.slot(
            class_of(&view, class("Report")),
            class_object::EXPORT_PROJECTION
        ),
        Some(nil)
    );

    // Reference-free marks after save and load: nil, true, false and every Symbol, String and
    // array literal carry them; identity objects, read-only ones included, never do.
    for special in [
        special_objects::NIL,
        special_objects::TRUE,
        special_objects::FALSE,
    ] {
        assert!(heap.is_reference_free(view.special(special)));
    }
    let name = view.slot(class("Report"), class_object::NAME).unwrap();
    assert!(heap.is_reference_free(name), "a Symbol");
    assert!(!heap.is_reference_free(class("Report")));
    assert!(!heap.is_reference_free(declared));
    let method = view.method_at(class("Report"), "literals").unwrap();
    let literal = view.slot(method, method::LITERALS_START).unwrap();
    assert_eq!(heap.tag(literal), Tag::VALUE);
    assert!(
        heap.is_reference_free(literal),
        "an array literal is a completed value of data alone (§1.11)"
    );
    assert!(
        !heap.is_reference_free(fields),
        "a read-only identity Array"
    );
    // Every marked object of the image is a completed value whose slots keep it reference-free.
    let mut marked = 0;
    for chunk in heap.chunks() {
        let mut i = chunk.start;
        while i < chunk.top {
            let oop = Oop::from_address(heap.base() + 8 * i as u64);
            i += heap.object_words(oop);
            if heap.is_reference_free(oop) {
                marked += 1;
                assert!(heap.is_completed(oop) && heap.branch(oop) == Branch::Value);
                if heap.format(oop) == Format::Pointers {
                    for slot in view.slots(oop) {
                        assert!(heap.keeps_reference_free(slot), "{oop:?}");
                    }
                }
            }
        }
    }
    assert!(marked > 100, "{marked}");

    // Declarations are validated completely by the plan (BootErrorKind::Projection).
    let bad = plan_kernel(
        "bad-projections",
        &[
            PROJECTION_CLASSES[0],
            PROJECTION_CLASSES[1],
            (
                "Broken",
                "Class { #name : #Broken, #superclass : #IdentityObject, #instVars : [ 'a' ], #exportProjection : { #fields : { #a : #serializer, #ghost : #projection }, #limits : { #depth : 65 }, #sealed : true } }",
            ),
            (
                "Set",
                "Class { #name : #Set, #superclass : #IdentityObject, #exportProjection : { #fields : { } } }",
            ),
        ],
        GLOBALS,
    );
    let projection_errors: Vec<String> = bad
        .errors
        .iter()
        .filter(|e| e.kind == mt_boot::BootErrorKind::Projection)
        .map(ToString::to_string)
        .collect();
    for expected in [
        "unsupported kind #serializer",
        "names the field ghost, which is not an instance variable",
        "limits #depth to 65, outside 1..64",
        "unknown key #sealed",
        "Set has a built-in kernel projection",
    ] {
        assert!(
            projection_errors.iter().any(|e| e.contains(expected)),
            "{expected:?} missing from {projection_errors:#?}"
        );
    }
    assert_eq!(projection_errors.len(), 5, "{projection_errors:#?}");
    // Without the descriptor class, a declared projection cannot be established.
    let missing = plan_kernel("no-projection-class", &PROJECTION_CLASSES[2..3], GLOBALS);
    assert!(missing.is_ok(), "{:#?}", missing.errors);
    let error = build_image_bytes(
        &missing,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("ExportProjection"), "{error}");
}

#[test]
fn literals_of_ascii_bytes_have_the_ascii_kind_through_the_image() {
    // ADR-021 E.4 b (slice WS-A11.3; ADR-005 notes "runtime layout version 9"): the builder's
    // completer gives every completed byte value whose bytes are all ASCII — String, Symbol and
    // ByteArray literals, the Symbols of the names — the ASCII kind and no other value; the kind
    // comes back with the image, the loader having checked it, and `manytalk inspect` counts it.
    let texts = (
        "Texts",
        "Class { #name : #Texts, #superclass : #IdentityObject }\nTexts >> ascii [ ^ #('plain' #plain #[1 2 127] '' 'a quote''s') ]\nTexts >> other [ ^ #('pr\u{e9}cis' #[200] #'\u{2192}') ]",
    );
    let plan = plan_kernel("ascii-kind", &[texts], GLOBALS);
    assert!(plan.is_ok(), "{:#?}", plan.errors);
    let (bytes, _) = build_image_bytes(
        &plan,
        &BootOptions::default(),
        Box::new(ValuesCompleter::new()),
    )
    .unwrap();
    let loaded = Heap::load(&bytes, 0x5000_0000).unwrap();
    let heap = &loaded.heap;
    let view = ImageView::new(heap).unwrap();
    let class = view.class_named("Texts").unwrap();
    let elements = |selector: &str| {
        let method = view.method_at(class, selector).unwrap();
        view.slots(view.slot(method, method::LITERALS_START).unwrap())
    };
    let ascii = elements("ascii");
    assert_eq!(ascii.len(), 5);
    for literal in ascii {
        assert!(heap.is_ascii(literal), "{:?}", view.bytes(literal));
        assert_eq!(heap.format(literal), Format::Bytes);
    }
    let other = elements("other");
    assert_eq!(other.len(), 3);
    for literal in other {
        assert!(!heap.is_ascii(literal) && heap.is_completed(literal));
    }
    let name = view.slot(class, class_object::NAME).unwrap();
    assert!(heap.is_ascii(name), "the class's name Symbol");
    // Over the whole image: the kind exactly on the completed byte values of ASCII bytes.
    let (mut values, mut kinds) = (0, 0);
    for chunk in heap.chunks() {
        let mut i = chunk.start;
        while i < chunk.top {
            let oop = Oop::from_address(heap.base() + 8 * i as u64);
            i += heap.object_words(oop);
            let h0 = heap.header0(oop);
            if h0.format() != Some(Format::Bytes) {
                continue;
            }
            let value = h0.completed() && h0.branch() == Branch::Value;
            assert_eq!(h0.ascii(), value && heap.bytes(oop).is_ascii(), "{oop:?}");
            values += usize::from(value);
            kinds += usize::from(h0.ascii());
        }
    }
    assert!(kinds > 100 && values > kinds, "{kinds} of {values}");
    let report = inspect_image(&bytes).unwrap();
    assert_eq!(
        (report.byte_values, report.ascii_byte_values),
        (values, kinds)
    );
    assert!(
        report.to_string().contains(&format!(
            "byte values:      {values} completed, {kinds} of the ASCII kind"
        )),
        "{report}"
    );
}
