//! Structural checks on compiled output: capture manifests (§6.8.3), non-local-return
//! flags (§6.9.6), temporary kinds (ADR-012: assign-once bindings, `var` cells, initialised
//! bindings), special sends, inlining decisions and the verifier run.

use mt_bytecode::{
    CaptureEntry, CaptureKind, CompiledBlock, CompiledMethod, EffectCategory, Instruction, Literal,
    TempKind, verify_method,
};
use mt_compiler::{
    ClassContext, CompileOptions, GlobalNames, PermissiveGlobals, TemporariesPolicy,
    compile_doit_source, compile_method_source, compile_method_source_with,
};
use mt_syntax::parse_doit;

fn class() -> ClassContext {
    ClassContext::new("Point", &["x", "y"], &["Registry"], false)
}

fn compile(source: &str) -> CompiledMethod {
    let method = compile_method_source(source, &class(), &PermissiveGlobals)
        .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
    verify_method(&method).unwrap();
    method
}

fn compile_classic(source: &str) -> CompiledMethod {
    let options = CompileOptions::with_temporaries(TemporariesPolicy::Classic);
    let method = compile_method_source_with(source, &class(), &PermissiveGlobals, options)
        .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
    verify_method(&method).unwrap();
    method
}

fn block(method: &CompiledMethod, index: usize) -> &CompiledBlock {
    block_in(&method.literals, index)
}

fn block_in(literals: &[Literal], index: usize) -> &CompiledBlock {
    literals[index].as_block().expect("a block literal")
}

fn instructions(code: &[u8]) -> Vec<Instruction> {
    Instruction::decode_all(code)
        .unwrap()
        .into_iter()
        .map(|(_, i)| i)
        .collect()
}

fn entry(name: &str, kind: CaptureKind, level: u16, index: u16) -> CaptureEntry {
    CaptureEntry {
        name: name.into(),
        kind,
        scope_level: level,
        index,
    }
}

#[test]
fn manifests_classify_dependencies_and_propagate_from_nested_blocks() {
    // foo: arg | var tmp | ^ [ :x | [ tmp := arg + x. self ] ]
    let method = compile("foo: arg | var tmp | ^ [ :x | [ tmp := arg + x. self ] ]");
    let outer = block(&method, 0);
    assert_eq!(outer.home_depth, 1);
    assert_eq!(
        outer.manifest.entries,
        vec![
            entry("arg", CaptureKind::ImmutableBinding, 1, 0),
            entry("tmp", CaptureKind::MutableCell, 1, 1),
            CaptureEntry::self_reference(),
        ]
    );
    let inner = block_in(&outer.literals, 0);
    assert_eq!(inner.home_depth, 2);
    assert_eq!(
        inner.manifest.entries,
        vec![
            entry("x", CaptureKind::ImmutableBinding, 1, 0),
            entry("arg", CaptureKind::ImmutableBinding, 2, 0),
            entry("tmp", CaptureKind::MutableCell, 2, 1),
            CaptureEntry::self_reference(),
        ]
    );
    assert_eq!(inner.manifest.home_descriptor.class_name, "Point");
    assert_eq!(inner.manifest.home_descriptor.selector, "foo:");
    assert_eq!(inner.manifest.home_descriptor.depth, 2);
    assert!(!inner.manifest.home_descriptor.has_non_local_return);
    // A block that uses nothing from outside has an empty manifest; an unused outer
    // variable is not captured (§6.8.3).
    let method = compile("foo: arg | tmp | tmp := arg. ^ [ 1 ]");
    assert!(block(&method, 0).manifest.entries.is_empty());
}

#[test]
fn self_reference_comes_from_receiver_instance_variables_and_super() {
    for source in [
        "foo ^ [ self ]",
        "foo ^ [ x ]",
        "foo ^ [ x := 1 ]",
        "foo ^ [ super bar ]",
    ] {
        let method = compile(source);
        assert_eq!(
            block(&method, 0).manifest.entries,
            vec![CaptureEntry::self_reference()],
            "{source}"
        );
    }
    for source in [
        "foo ^ [ thisContext ]",
        "foo ^ [ Registry ]",
        "foo ^ [ Transcript ]",
    ] {
        let method = compile(source);
        assert!(block(&method, 0).manifest.entries.is_empty(), "{source}");
    }
}

#[test]
fn non_local_return_flags() {
    let method = compile("foo ^ [ :a | a ifTrue: [ [ ^ a ] ] ifFalse: [ [ a ] ] ]");
    let outer = block(&method, 0);
    assert!(outer.contains_lexical_nlr);
    assert!(outer.manifest.home_descriptor.has_non_local_return);
    let with_return = block_in(&outer.literals, 0);
    let without_return = block_in(&outer.literals, 1);
    assert!(with_return.contains_lexical_nlr);
    assert!(!without_return.contains_lexical_nlr);
    assert!(!without_return.manifest.home_descriptor.has_non_local_return);
    // A return in an inlined block inside a closure is a non-local return of the closure.
    let method = compile("foo ^ [ true ifTrue: [ ^ 1 ]. 2 ]");
    let closure = block(&method, 0);
    assert!(closure.contains_lexical_nlr);
    assert!(instructions(&closure.bytecodes).contains(&Instruction::ReturnNonLocal));
    // A return in an inlined block at method level is a method return.
    let method = compile("foo true ifTrue: [ ^ 1 ]. ^ 2");
    assert!(method.literals.iter().all(|l| l.as_block().is_none()));
    assert!(!instructions(&method.bytecodes).contains(&Instruction::ReturnNonLocal));
}

#[test]
fn temporary_slot_kinds() {
    let method = compile(
        "foo: a | var t | 1 to: 2 do: [ :i | t := i ]. [ :b | t := b ] value: a. ^ [ :c | | u | u := c ]",
    );
    let kinds: Vec<(&str, TempKind)> = method
        .temps
        .iter()
        .map(|t| (t.name.as_str(), t.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("a", TempKind::Argument),
            ("t", TempKind::Temporary),
            ("i", TempKind::Binding),
            ("b", TempKind::Binding),
        ]
    );
    assert_eq!(method.num_args, 1);
    assert_eq!(method.num_temps, 4);
    let closure = method
        .literals
        .iter()
        .find_map(Literal::as_block)
        .expect("the closure literal");
    assert_eq!(closure.num_args, 1);
    assert_eq!(closure.num_temps, 2);
    assert_eq!(closure.temps[0].kind, TempKind::Argument);
    // `u` is assigned once by its own statement: an assign-once binding (ADR-012).
    assert_eq!(closure.temps[1].kind, TempKind::Binding);
    // Bindings are initialised with popBindTemporary, never stored.
    let code = instructions(&method.bytecodes);
    assert!(code.contains(&Instruction::PopBindTemporary(2)));
    assert!(code.contains(&Instruction::PopBindTemporary(3)));
    assert!(!code.iter().any(|i| matches!(
        i,
        Instruction::StoreTemporary(2 | 3) | Instruction::PopStoreTemporary(2 | 3)
    )));
}

#[test]
fn special_selectors_and_ordinary_sends() {
    let method = compile("foo ^ (x + y) * (x - y) // 2 \\\\ 3 < 4");
    let code = instructions(&method.bytecodes);
    let specials = code
        .iter()
        .filter(|i| matches!(i, Instruction::SendSpecial(_)))
        .count();
    assert_eq!(specials, 6);
    assert!(
        method
            .literals
            .iter()
            .all(|l| !matches!(l, Literal::Symbol(_)))
    );
    // `+` sent to super or with a keyword form is an ordinary send.
    let method = compile("foo ^ super + 1");
    assert!(matches!(
        instructions(&method.bytecodes)[2],
        Instruction::SuperSend { .. }
    ));
    let method = compile("foo ^ self max: 1");
    assert!(matches!(
        instructions(&method.bytecodes)[2],
        Instruction::Send { arity: 1, .. }
    ));
}

#[test]
fn inlining_decisions() {
    let has_send = |method: &CompiledMethod, selector: &str| {
        method
            .literals
            .iter()
            .any(|l| matches!(l, Literal::Symbol(s) if s == selector))
    };
    let inlined = [
        ("foo ^ x ifTrue: [ 1 ]", "ifTrue:"),
        ("foo ^ x ifFalse: [ 1 ]", "ifFalse:"),
        ("foo ^ x ifTrue: [ 1 ] ifFalse: [ 2 ]", "ifTrue:ifFalse:"),
        ("foo ^ x ifFalse: [ 1 ] ifTrue: [ 2 ]", "ifFalse:ifTrue:"),
        ("foo ^ x and: [ y ]", "and:"),
        ("foo ^ x or: [ y ]", "or:"),
        ("foo ^ [ x ] whileTrue: [ y ]", "whileTrue:"),
        ("foo ^ [ x ] whileFalse: [ y ]", "whileFalse:"),
        ("foo ^ [ x ] whileTrue", "whileTrue"),
        ("foo ^ [ x ] whileFalse", "whileFalse"),
        ("foo [ x ] repeat", "repeat"),
        ("foo ^ 1 to: x do: [ :i | y := i ]", "to:do:"),
        ("foo ^ 1 to: x by: 2 do: [ :i | y := i ]", "to:by:do:"),
        ("foo ^ x to: 1 by: -1 do: [ :i | y := i ]", "to:by:do:"),
        ("foo ^ 0.0 to: x by: 0.25 do: [ :i | y := i ]", "to:by:do:"),
        (
            "foo ^ x to: 1 by: -1 do: [ :i | x to: i by: -2 do: [ :j | y := i + j ] ]",
            "to:by:do:",
        ),
        (
            "foo ^ x to: 1 by: -1 do: [ :i | | t var u | t := i. t = 3 ifTrue: [ ^ t ]. u := t ]",
            "to:by:do:",
        ),
        ("foo ^ [ 1 ] value", "value"),
        ("foo ^ [ :a | a ] value: 1", "value:"),
        ("foo ^ [ :a :b | a ] value: 1 value: 2", "value:value:"),
        (
            "foo ^ [ :a :b :c | a ] value: 1 value: 2 value: 3",
            "value:value:value:",
        ),
        (
            "foo ^ [ :a :b :c :d | a ] value: 1 value: 2 value: 3 value: 4",
            "value:value:value:value:",
        ),
        (
            "foo ^ [ :a | a ] valueWithArguments: #(1)",
            "valueWithArguments:",
        ),
        // ADR-004's amendment of slice WS-K90: the ifNil: family with literal blocks.
        ("foo ^ x ifNil: [ 1 ]", "ifNil:"),
        ("foo ^ x ifNotNil: [ 1 ]", "ifNotNil:"),
        ("foo ^ x ifNotNil: [ :a | a ]", "ifNotNil:"),
        (
            "foo ^ x ifNil: [ 1 ] ifNotNil: [ :a | a ]",
            "ifNil:ifNotNil:",
        ),
        ("foo ^ x ifNil: [ 1 ] ifNotNil: [ 2 ]", "ifNil:ifNotNil:"),
        (
            "foo ^ x ifNotNil: [ :a | a ] ifNil: [ 1 ]",
            "ifNotNil:ifNil:",
        ),
        ("foo ^ x ifNotNil: [ 2 ] ifNil: [ 1 ]", "ifNotNil:ifNil:"),
        ("foo ^ self ifNil: [ 1 ]", "ifNil:"),
        (
            "foo 1 to: 3 do: [ :i | x ifNotNil: [ :a | y := a + i ] ]",
            "ifNotNil:",
        ),
    ];
    for (source, selector) in inlined {
        let method = compile(source);
        assert!(
            !has_send(&method, selector),
            "{source} should inline {selector}"
        );
        assert!(
            method.literals.iter().all(|l| l.as_block().is_none()),
            "{source} creates a block"
        );
    }
    let not_inlined = [
        ("foo: b ^ x ifTrue: b", "ifTrue:"),
        ("foo ^ x ifTrue: [ :a | a ]", "ifTrue:"),
        ("foo ^ x ifTrue: [ 1 ] ifFalse: 2", "ifTrue:ifFalse:"),
        ("foo: b ^ b whileTrue: [ 1 ]", "whileTrue:"),
        ("foo ^ [ :a | a ] whileTrue", "whileTrue"),
        ("foo: b ^ b repeat", "repeat"),
        ("foo: b ^ 1 to: 3 do: b", "to:do:"),
        ("foo ^ 1 to: 3 do: [ :i :j | i ]", "to:do:"),
        ("foo ^ 1 to: 3 do: [ :i | [ i ] ]", "to:do:"),
        ("foo: b ^ 3 to: 1 by: -1 do: b", "to:by:do:"),
        ("foo: b ^ 3 to: 1 by: b do: [ :i | i ]", "to:by:do:"),
        ("foo ^ 3 to: 1 by: 0 do: [ :i | i ]", "to:by:do:"),
        ("foo ^ 3 to: 1 by: -0.0 do: [ :i | i ]", "to:by:do:"),
        ("foo ^ 3 to: 1 by: 1s2 do: [ :i | i ]", "to:by:do:"),
        (
            "foo ^ 3 to: 1 by: 4611686018427387904 do: [ :i | i ]",
            "to:by:do:",
        ),
        ("foo ^ 3 to: 1 by: -1 do: [ :i :j | i ]", "to:by:do:"),
        ("foo ^ 3 to: 1 by: -1 do: [ x ]", "to:by:do:"),
        ("foo super to: 3 by: 1 do: [ :i | y := i ]", "to:by:do:"),
        // With a closure in the body it stays a send, also where `to:do:` is inlined: each
        // iteration has cells of its own.
        ("foo ^ 3 to: 1 by: -1 do: [ :i | [ i ] ]", "to:by:do:"),
        (
            "foo ^ 3 to: 1 by: -1 do: [ :i | y do: [ :e | e ] ]",
            "to:by:do:",
        ),
        (
            "foo ^ 3 to: 1 by: -1 do: [ :i | | var t | t := i. y add: [ t ] ]",
            "to:by:do:",
        ),
        (
            "foo ^ 3 to: 1 by: -1 do: [ :i | x ifTrue: [ | var t | t := i. y add: [ t ] ] ]",
            "to:by:do:",
        ),
        ("foo: b ^ b value", "value"),
        ("foo ^ [ :a | a ] value", "value"),
        ("foo ^ [ 1 ] value: 2", "value:"),
        (
            "foo ^ [ :a | a ] valueWithArguments: #(1 2)",
            "valueWithArguments:",
        ),
        (
            "foo ^ [ :a | a ] valueWithArguments: { 1 }",
            "valueWithArguments:",
        ),
        (
            "foo ^ [ :a :b :c :d :e | a ] value: 1 value: 2 value: 3 value: 4 value: 5",
            "value:value:value:value:value:",
        ),
        ("foo [ [ :a | [ a ] ] value: 1 ] repeat", "value:"),
        ("foo 1 to: 3 do: [ :i | [ :a | [ a ] ] value: i ]", "value:"),
        // The ifNil: family: a non-literal argument, a wrong arity, a `super` receiver (inlined,
        // `super` would be a value), a not-nil parameter a closure captures inside a loop.
        ("foo: b ^ x ifNil: b", "ifNil:"),
        ("foo: b ^ x ifNotNil: b", "ifNotNil:"),
        ("foo ^ x ifNil: [ :a | a ]", "ifNil:"),
        ("foo ^ x ifNotNil: [ :a :b | a ]", "ifNotNil:"),
        ("foo: b ^ x ifNil: [ 1 ] ifNotNil: b", "ifNil:ifNotNil:"),
        (
            "foo: b ^ x ifNil: b ifNotNil: [ :a | a ]",
            "ifNil:ifNotNil:",
        ),
        (
            "foo: b ^ x ifNotNil: [ :a | a ] ifNil: b",
            "ifNotNil:ifNil:",
        ),
        (
            "foo ^ x ifNotNil: [ :a | a ] ifNil: [ :a | a ]",
            "ifNotNil:ifNil:",
        ),
        ("foo ^ super ifNil: [ 1 ]", "ifNil:"),
        ("foo ^ super ifNotNil: [ :a | a ]", "ifNotNil:"),
        (
            "foo [ x ifNotNil: [ :a | y add: [ a ] ] ] repeat",
            "ifNotNil:",
        ),
        (
            "foo 1 to: 3 do: [ :i | x ifNil: [ 0 ] ifNotNil: [ :a | y add: [ a ] ] ]",
            "ifNil:ifNotNil:",
        ),
    ];
    for (source, selector) in not_inlined {
        let method = compile(source);
        assert!(
            has_send(&method, selector),
            "{source} should send {selector}"
        );
    }
    // Inside a real block within a loop, the frame is fresh per activation: inlined.
    let method = compile("foo [ x do: [ :e | [ :a | [ a ] ] value: e ] ] repeat");
    let inner = block(&method, 0);
    assert!(
        !inner
            .literals
            .iter()
            .any(|l| matches!(l, Literal::Symbol(s) if s == "value:"))
    );
}

#[test]
fn doits_and_class_side_contexts() {
    let doit = parse_doit("| a | a := x. ^ a").unwrap();
    let method = mt_compiler::compile_doit(&doit, &class(), &PermissiveGlobals).unwrap();
    assert_eq!(method.selector, "DoIt");
    assert_eq!(method.num_args, 0);
    assert_eq!(method.class_name, "Point");
    let meta = ClassContext::new("Point", &["instanceCount"], &["Registry"], true);
    let method = compile_method_source("count ^ instanceCount", &meta, &PermissiveGlobals).unwrap();
    assert_eq!(method.class_name, "Point class");
    assert_eq!(
        instructions(&method.bytecodes)[0],
        Instruction::PushReceiverVariable(0)
    );
    let method = compile_doit_source("", &meta, &GlobalNames::default()).unwrap();
    assert_eq!(method.class_name, "Point class");
    assert_eq!(method.max_stack, 1);
}

#[test]
fn primitives_and_pragmas_are_recorded() {
    let mut globals = GlobalNames::new(["Array"]);
    globals.declare_primitive("basicAt", EffectCategory::ManagedReadWrite);
    let method = compile_method_source(
        "basicAt: i <conforms: 'F-1'> <primitive: #basicAt module: #Kernel> <flag> ^ nil",
        &class(),
        &globals,
    )
    .unwrap();
    let primitive = method.primitive.unwrap();
    assert_eq!(primitive.name, "basicAt");
    assert_eq!(primitive.module.as_deref(), Some("Kernel"));
    assert_eq!(primitive.effect, EffectCategory::ManagedReadWrite);
    assert_eq!(primitive.error_variable, None);
    assert_eq!(method.pragmas.len(), 2);
    assert_eq!(method.pragmas[0].selector, "conforms:");
    assert_eq!(method.pragmas[0].arguments, [Literal::String("F-1".into())]);
    assert_eq!(method.pragmas[1].selector, "flag");
    // The error variable is declared unless the method already declares it.
    let method = compile("foo <primitive: #p error: ec> ^ ec");
    assert_eq!(method.temps.len(), 1);
    assert_eq!(method.temps[0].name, "ec");
    assert_eq!(
        method.primitive.as_ref().unwrap().effect,
        EffectCategory::Unclassified
    );
    let method = compile("foo | ec | <primitive: #p error: ec> ^ ec");
    assert_eq!(method.temps.len(), 1);
}

#[test]
fn literals_are_deduplicated_and_arrays_are_literals() {
    let method = compile("foo ^ { #a. #a. 'a'. 'a'. #(1 2). #(1 2). 1. 1.0 }");
    let count = |literal: &Literal| method.literals.iter().filter(|l| *l == literal).count();
    assert_eq!(count(&Literal::Symbol("a".into())), 1);
    assert_eq!(count(&Literal::String("a".into())), 1);
    assert_eq!(
        count(&Literal::Array(vec![
            Literal::Integer {
                text: "1".into(),
                value: Some(1)
            },
            Literal::Integer {
                text: "2".into(),
                value: Some(2)
            },
        ])),
        1
    );
    // `#(1 2)` is pushed as a literal, not constructed.
    let text = mt_compiler::disassemble_method(&method);
    assert!(text.contains("; #(1 2)"), "{text}");
    assert!(
        !text.contains("#with:with:\n") || text.contains("#at:put:"),
        "{text}"
    );
}

/// ADR-022 J row 3 (slice WS-B8.1): the plan argument of an `under:` form — the last keyword
/// `under:` after another, or the one keyword `<operation>Under:` — written as a literal array of
/// Symbols compiles to a capture-plan literal pushed by `pushLiteral`, its names merged in
/// first-occurrence order and equal plans sharing a slot; a literal array elsewhere, one with an
/// element that is not a Symbol, a private selector's, a plan that is not a literal and the
/// standard form `CapturePlan snapshotting: #(…)` keep their code.
#[test]
fn literal_plans_are_capture_plan_literals() {
    let plan = |names: &[&str]| Literal::CapturePlan(names.iter().map(|n| n.to_string()).collect());
    let array = |names: &[&str]| {
        Literal::Array(
            names
                .iter()
                .map(|n| Literal::Symbol(n.to_string()))
                .collect(),
        )
    };
    let method = compile(
        "foo: r | var a var b | a := 1. b := 2. ^ { [ a ] futureUnder: #(a). Task execute: [ b ] transferTo: r under: #(b b). [ a + b ] futureUnder: #(a b a). [ a ] futureUnder: #(a). [ 7 ] futureUnder: #() }",
    );
    let count = |literal: &Literal| method.literals.iter().filter(|l| *l == literal).count();
    assert_eq!(count(&plan(&["a"])), 1, "equal plans share one slot");
    assert_eq!(count(&plan(&["b"])), 1, "a repeated name merges");
    assert_eq!(count(&plan(&["a", "b"])), 1);
    assert_eq!(count(&plan(&[])), 1);
    assert!(
        !method
            .literals
            .iter()
            .any(|l| matches!(l, Literal::Array(_))),
        "{:?}",
        method.literals
    );
    let pushed: Vec<&Literal> = instructions(&method.bytecodes)
        .into_iter()
        .filter_map(|i| match i {
            Instruction::PushLiteral(k) => Some(&method.literals[usize::from(k)]),
            _ => None,
        })
        .filter(|l| matches!(l, Literal::CapturePlan(_)))
        .collect();
    assert_eq!(
        pushed,
        [
            &plan(&["a"]),
            &plan(&["b"]),
            &plan(&["a", "b"]),
            &plan(&["a"]),
            &plan(&[])
        ]
    );
    let text = mt_compiler::disassemble_method(&method);
    assert!(text.contains("; CapturePlan(#a #b)"), "{text}");
    assert!(text.contains("; CapturePlan()"), "{text}");
    // A cascade's messages are messages too; a super send is a send.
    let method = compile(
        "foo: s | var a | a := 1. s fork: [ a ] under: #(a); fork: [ a ] under: #(a). ^ super fooUnder: #(a)",
    );
    assert_eq!(
        method
            .literals
            .iter()
            .filter(|l| **l == plan(&["a"]))
            .count(),
        1
    );
    // Every other position keeps its literal array or its send.
    for (source, kept) in [
        ("foo ^ #(a) size", array(&["a"])),
        ("foo ^ self foo: #(a) under: 1", array(&["a"])),
        ("foo ^ self under: #(a)", array(&["a"])),
        ("foo ^ self fooUnder: #(a) bar: 1", array(&["a"])),
        (
            "foo ^ [ 7 ] privateSpawnUnder: #(a) transferTo: nil on: nil controlled: false",
            array(&["a"]),
        ),
        (
            "foo ^ [ 7 ] futureUnder: #(1 #a)",
            Literal::Array(vec![
                Literal::Integer {
                    text: "1".into(),
                    value: Some(1),
                },
                Literal::Symbol("a".into()),
            ]),
        ),
        (
            "foo ^ [ 7 ] futureUnder: (CapturePlan snapshotting: #(a))",
            array(&["a"]),
        ),
        ("foo ^ [ 7 ] futureUnder: #(a) asCapturePlan", array(&["a"])),
        (
            "foo ^ [ 7 ] futureUnder: #(#(a))",
            Literal::Array(vec![array(&["a"])]),
        ),
    ] {
        let method = compile(source);
        assert!(
            method.literals.contains(&kept),
            "{source}: {:?}",
            method.literals
        );
        assert!(
            !method
                .literals
                .iter()
                .any(|l| matches!(l, Literal::CapturePlan(_))),
            "{source}: {:?}",
            method.literals
        );
    }
    let method = compile("foo ^ [ 7 ] futureUnder: (CapturePlan snapshotting: #(a))");
    assert!(
        method
            .literals
            .contains(&Literal::Symbol("snapshotting:".into()))
    );
}

#[test]
fn max_stack_is_tight() {
    // A deliberately deep expression: each nested send keeps its receiver on the stack.
    let method = compile("foo ^ x foo: (y foo: (x foo: (y foo: 1 bar: 2) bar: 3) bar: 4) bar: 5");
    assert_eq!(method.max_stack, 6);
    let method = compile("foo ^ 1");
    assert_eq!(method.max_stack, 1);
    let method = compile("foo");
    assert_eq!(method.max_stack, 1);
}

#[test]
fn odd_but_legal_inputs_compile_and_verify() {
    let sources = [
        "foo ^ [ ] value",
        "foo ^ [ :a | ] value: 1",
        "foo [ ] repeat",
        "foo [ ^ 1 ] repeat",
        "foo [ ^ 1 ] whileTrue",
        "foo [ ^ 1 ] whileTrue: [ 2 ]",
        "foo [ true ] whileTrue: [ ^ 2 ]",
        "foo ^ true ifTrue: [ ^ 1 ] ifFalse: [ 2 ]",
        "foo ^ true ifTrue: [ 1 ] ifFalse: [ ^ 2 ]",
        "foo true ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]. self bar",
        "foo ^ (true ifTrue: [ ^ 1 ]) foo: 2",
        "foo ^ self foo: (true ifTrue: [ ^ 1 ]) bar: 2",
        "foo ^ x := true ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]",
        "foo ^ { 1. true ifTrue: [ ^ 2 ]. 3 }",
        "foo ^ [ :a | ^ a ] value: 1",
        "foo ^ 1 to: 0 do: [ :i | ^ i ]",
        "foo ^ 1 to: (true ifTrue: [ ^ 3 ]) do: [ :i | i ]",
        "foo ^ (true ifTrue: [ ^ 3 ]) to: 4 do: [ :i | i ]",
        "foo ^ true and: [ ^ 1 ]",
        "foo ^ true or: [ ^ 1 ]",
        "foo ^ [ [ [ ^ 1 ] ] ]",
        "foo ^ [ :a | [ :b | [ :c | a + b + c ] ] ]",
        "foo | var a | ^ [ a := [ a ] ]",
        "foo ^ #(1 2 3) , #[1 2] , 'x' , #x",
        "foo ^ thisContext yourself; printString",
        "foo ^ super yourself; printString",
        "foo ^ self foo; bar; baz: [ :e | e ]",
        "foo ^ 1e100 + 2r1010 + 16rFF + 1.5s2 + -3",
        "foo ^ 100000000000000000000000",
        "foo | var a var b var c var d var e var f var g var h | ^ { a. b. c. d. e. f. g. h }",
        "foo | a := 1 b := (a + 1) c := [ :x | x + b ] d := { a. b } | ^ c value: d size",
    ];
    for source in sources {
        let method = compile(source);
        assert!(!method.bytecodes.is_empty(), "{source}");
    }
}

/// ADR-012 §5: assign-once and initialised temporaries are `#binding` slots written only by
/// `popBindTemporary`, imported as immutable bindings; `var` cells are `#temporary` slots and
/// mutable cells; under `#classic` every plain temporary is a cell.
#[test]
fn temporaries_are_bindings_by_default() {
    let source = "foo: a | b var c d := (a + 1) | b := a * 2. c := b. c := c + d. ^ [ b + c + d ]";
    let method = compile(source);
    let kinds: Vec<(&str, TempKind)> = method
        .temps
        .iter()
        .map(|t| (t.name.as_str(), t.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("a", TempKind::Argument),
            ("b", TempKind::Binding),
            ("c", TempKind::Temporary),
            ("d", TempKind::Binding),
        ]
    );
    let code = instructions(&method.bytecodes);
    assert!(code.contains(&Instruction::PopBindTemporary(1)));
    assert!(code.contains(&Instruction::PopBindTemporary(3)));
    assert!(code.contains(&Instruction::PopStoreTemporary(2)));
    assert!(!code.iter().any(|i| matches!(
        i,
        Instruction::StoreTemporary(1 | 3) | Instruction::PopStoreTemporary(1 | 3)
    )));
    // The initialiser runs before the first statement.
    assert_eq!(
        &code[..4],
        &[
            Instruction::PushTemporary(0),
            Instruction::PushLiteral(0),
            Instruction::SendSpecial(mt_bytecode::SpecialSelector::Plus),
            Instruction::PopBindTemporary(3),
        ]
    );
    assert_eq!(
        block(&method, 2).manifest.entries,
        vec![
            entry("b", CaptureKind::ImmutableBinding, 1, 1),
            entry("c", CaptureKind::MutableCell, 1, 2),
            entry("d", CaptureKind::ImmutableBinding, 1, 3),
        ]
    );
    // The same method in classic form: every plain temporary is a cell.
    let classic = compile_classic(
        "foo: a | b c d | d := a + 1. b := a * 2. c := b. c := c + d. ^ [ b + c + d ]",
    );
    assert!(
        classic.temps[1..]
            .iter()
            .all(|t| t.kind == TempKind::Temporary)
    );
    let manifest = &classic
        .literals
        .iter()
        .find_map(Literal::as_block)
        .unwrap()
        .manifest;
    assert!(
        manifest
            .entries
            .iter()
            .all(|e| e.kind == CaptureKind::MutableCell)
    );
}

/// ADR-004's amendment of slice WS-K90: the ifNil: family compiles to an identity test with nil
/// (`dup pushNil sendSpecial ==` and a conditional jump), the not-nil arm's parameter a binding
/// slot bound to the receiver, a missing arm leaving the receiver as the answer.
#[test]
fn the_ifnil_family_is_an_identity_test_with_nil() {
    use Instruction::*;
    use mt_bytecode::SpecialSelector;
    let test = [Dup, PushNil, SendSpecial(SpecialSelector::Identical)];
    let method = compile("foo ^ x ifNotNil: [ :v | v ]");
    let code = instructions(&method.bytecodes);
    assert_eq!(code[0], PushReceiverVariable(0));
    assert_eq!(code[1..4], test);
    assert!(matches!(code[4], JumpIfTrue(_)), "{code:?}");
    assert_eq!(
        code[5..],
        [PopBindTemporary(0), PushTemporary(0), ReturnMethod]
    );
    assert_eq!(method.temps[0].kind, TempKind::Binding);
    assert_eq!(method.temps[0].name, "v");
    // ifNil: alone: the nil arm drops the receiver; past it the receiver is the answer.
    let code = instructions(&compile("foo ^ x ifNil: [ 3 ]").bytecodes);
    assert_eq!(code[1..4], test);
    assert!(matches!(code[4], JumpIfFalse(_)), "{code:?}");
    assert_eq!(code[5], Pop);
    assert_eq!(code[7..], [ReturnMethod]);
    // Both arms, in source order: ifNotNil:ifNil: runs its not-nil arm first.
    let code = instructions(&compile("foo ^ x ifNotNil: [ 1 ] ifNil: [ 2 ]").bytecodes);
    assert!(matches!(code[4], JumpIfTrue(_)), "{code:?}");
    assert_eq!(code[5], Pop);
    assert!(matches!(code[7], Jump(_)), "{code:?}");
    assert_eq!(code[8], Pop);
    let code = instructions(&compile("foo ^ x ifNil: [ 1 ] ifNotNil: [ :v | v ]").bytecodes);
    assert!(matches!(code[4], JumpIfFalse(_)), "{code:?}");
    assert_eq!(code[8], PopBindTemporary(0));
    // No closure, no send of the selector, in a block too: the block's own manifest is unchanged.
    let method = compile("foo: c ^ c do: [ :each | each ifNotNil: [ :v | x add: v ] ]");
    let inner = block(&method, 0);
    assert!(inner.literals.iter().all(|l| l.as_block().is_none()));
    assert!(
        !inner
            .literals
            .iter()
            .any(|l| matches!(l, Literal::Symbol(s) if s == "ifNotNil:"))
    );
    assert_eq!(inner.temps[1].kind, TempKind::Binding);
    // thisContext inside the arm is the enclosing frame's: the method has no block literal.
    let method = compile("foo ^ x ifNotNil: [ :v | thisContext ]");
    assert!(method.literals.iter().all(|l| l.as_block().is_none()));
    assert!(instructions(&method.bytecodes).contains(&PushThisContext));
}

/// A captured binding is never rebound (§6.8.4): an inlined block that runs more than once
/// per activation and declares a binding a closure captures becomes a real block.
#[test]
fn reexecuted_inlined_blocks_with_captured_bindings_are_real_sends() {
    let sends = |method: &CompiledMethod, selector: &str| {
        method
            .literals
            .iter()
            .any(|l| matches!(l, Literal::Symbol(s) if s == selector))
    };
    let real = [
        (
            "foo 1 to: 3 do: [ :i | | t | t := i. x add: [ t ] ]",
            "to:do:",
        ),
        (
            "foo [ x ] whileTrue: [ | t | t := y. x add: [ t ] ]",
            "whileTrue:",
        ),
        (
            "foo [ | t | t := y. x add: [ t ]. t ] whileTrue",
            "whileTrue",
        ),
        ("foo [ | t | t := y. x add: [ t ] ] repeat", "repeat"),
        (
            "foo [ x ] whileTrue: [ y ifTrue: [ | t | t := y. x add: [ t ] ] ]",
            "ifTrue:",
        ),
        (
            "foo 1 to: 3 do: [ :i | y ifTrue: [ | t := i | x add: [ t ] ] ]",
            "ifTrue:",
        ),
        (
            "foo [ x ] whileTrue: [ [ :a | | t | t := a. x add: [ t ] ] value: y ]",
            "value:",
        ),
        (
            "foo [ x ] whileTrue: [ y ifNotNil: [ :a | | t | t := a. x add: [ t ] ] ]",
            "ifNotNil:",
        ),
        (
            "foo 1 to: 3 do: [ :i | y ifNil: [ | t := i | x add: [ t ] ] ]",
            "ifNil:",
        ),
    ];
    for (source, selector) in real {
        let method = compile(source);
        assert!(sends(&method, selector), "{source} should send {selector}");
    }
    let inlined = [
        // Not captured, a cell, or not re-executed: inlined as before.
        ("foo 1 to: 3 do: [ :i | | t | t := i. x add: t ]", "to:do:"),
        (
            "foo 1 to: 3 do: [ :i | | var t | t := i. x add: [ t ] ]",
            "to:do:",
        ),
        ("foo ^ y ifTrue: [ | t | t := y. [ t ] ]", "ifTrue:"),
        (
            "foo [ x ] whileTrue: [ y ifTrue: [ | t | t := y. x add: t ] ]",
            "ifTrue:",
        ),
        (
            "foo [ x ] whileTrue: [ x do: [ :e | | t | t := e. y add: [ t ] ] ]",
            "whileTrue:",
        ),
        (
            "foo ^ y ifNotNil: [ :a | | t | t := a. [ t ] ]",
            "ifNotNil:",
        ),
        (
            "foo [ x ] whileTrue: [ y ifNotNil: [ :a | | t | t := a. x add: t ] ]",
            "ifNotNil:",
        ),
    ];
    for (source, selector) in inlined {
        let method = compile(source);
        assert!(
            !sends(&method, selector),
            "{source} should inline {selector}"
        );
    }
    // Under #classic the same loops stay inlined (the cell is shared, as before ADR-012).
    let method = compile_classic("foo 1 to: 3 do: [ :i | | t | t := i. x add: [ t ] ]");
    assert!(!sends(&method, "to:do:"));
}

/// Whether a loop is inlined decides if a `var` cell in it is one for all iterations or one for each,
/// which a closure that keeps the cell can tell. So a loop that is a send for the sake of the block of
/// a `to:by:do:` in it stays one beside another closure, although that block is none any more; and
/// where no closure is left, everything is inlined.
#[test]
fn a_loop_around_a_loop_with_a_step_is_inlined_as_before() {
    let sends = |literals: &[Literal], selector: &str| {
        let is = |l: &Literal| matches!(l, Literal::Symbol(s) if s == selector);
        literals.iter().any(is)
    };
    let real = [
        (
            "foo 1 to: 3 do: [ :i | | var t | t := 0. 2 to: 1 by: -1 do: [ :j | t := t + i ]. x add: [ t ] ]",
            "to:do:",
        ),
        (
            "foo 1 to: 3 do: [ :i | | var t | t := 0. 1 to: 2 do: [ :k | t := t + i. 2 to: 1 by: -1 do: [ :j | t := t + k ] ]. x add: [ t ] ]",
            "to:do:",
        ),
        (
            "foo [ x ] whileTrue: [ | b var t | b := y. t := 0. 2 to: 1 by: -1 do: [ :j | t := t + b ]. x add: [ t ] ]",
            "whileTrue:",
        ),
    ];
    for (source, selector) in real {
        let method = compile(source);
        assert!(
            sends(&method.literals, selector),
            "{source} should send {selector}"
        );
        let mut blocks = method.literals.iter().filter_map(Literal::as_block);
        let body = blocks
            .find(|block| block.literals.iter().any(|l| l.as_block().is_some()))
            .expect("the loop's block makes a closure");
        assert!(!sends(&body.literals, "to:by:do:"), "{source}");
    }
    for source in [
        "foo 1 to: 3 do: [ :i | | var t | t := 0. 2 to: 1 by: -1 do: [ :j | t := t + i ]. x add: t ]",
        "foo 1 to: 3 do: [ :i | | t | t := i. 1 to: 2 do: [ :k | 2 to: 1 by: -1 do: [ :j | y := t + i + k + j ] ] ]",
        "foo [ x ] whileTrue: [ | b | b := y. [ :c | 2 to: 1 by: -1 do: [ :j | y := b + c ] ] value: b ]",
    ] {
        let method = compile(source);
        let closure = method.literals.iter().any(|l| l.as_block().is_some());
        assert!(!closure, "{source} makes no closure");
    }
}

/// In an inlined block every temporary without an initialiser is reset before any initialiser
/// runs, so an initialiser that reads a later-declared `var` cell sees `nil` on every iteration,
/// as in a real block's fresh frame (ADR-012 §3).
#[test]
fn inlined_cells_are_reset_before_initialisers_run() {
    let method =
        compile("foo: q [ q isEmpty ] whileFalse: [ | a := b var b | b := q next. self note: a ]");
    let slot = |name: &str| method.temps.iter().position(|t| t.name == name).unwrap() as u16;
    let (a, b) = (slot("a"), slot("b"));
    let code = instructions(&method.bytecodes);
    let reset = code
        .windows(2)
        .position(|w| w == [Instruction::PushNil, Instruction::PopStoreTemporary(b)])
        .expect("the cell is reset");
    let initialised = code
        .windows(2)
        .position(|w| {
            w == [
                Instruction::PushTemporary(b),
                Instruction::PopBindTemporary(a),
            ]
        })
        .expect("the initialiser binds a");
    assert!(reset < initialised, "{code:?}");
}

/// The runtime counts a selector's arguments by its characters (`mt_bytecode::selector_arity`), the
/// compiler by the pattern: for whatever name the lexer begins, the two agree.
#[test]
fn a_selectors_arity_is_its_patterns() {
    for (source, selector) in [
        ("änder ^ 1", "änder"),
        ("ändere: a ^ 1", "ändere:"),
        ("ändere: a zu: b ^ 1", "ändere:zu:"),
        ("ªx ^ 1", "ªx"),
        ("数える ^ 1", "数える"),
        ("数える: a から: b ^ 1", "数える:から:"),
        ("عدد ^ 1", "عدد"),
        ("_x ^ 1", "_x"),
        ("_: a ^ 1", "_:"),
        ("× a ^ 1", "×"),
        ("·± a ^ 1", "·±"),
        ("->> a ^ 1", "->>"),
    ] {
        let method = compile(source);
        assert_eq!(method.selector, selector);
        assert_eq!(
            usize::from(method.num_args),
            mt_bytecode::selector_arity(selector.as_bytes()),
            "{source}"
        );
    }
}

/// A loop without an end is a value that never comes. The return or the store behind it is not
/// reached, but the block contains it, as it contains a statement behind such a loop: the flag and
/// the manifest that say so are those of the code. `compile` verifies each.
#[test]
fn a_loop_without_an_end_may_be_returned_or_assigned_in_a_block() {
    let returned = compile("m ^ [ ^ [ self foo ] repeat ]");
    let block = returned.blocks()[0];
    assert!(block.contains_lexical_nlr);
    assert!(block.manifest.references_self());

    let source = "m: b | var t | b on: Error do: [ :e | t := [ e retry ] repeat ]";
    let assigned = compile(source);
    assert_eq!(
        assigned.blocks()[0].manifest.entries,
        [entry("t", CaptureKind::MutableCell, 1, 1)]
    );
    // A return that the code has anyway is not added again.
    let twice = compile("m ^ [ :x | ^ x ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ] ]");
    let code = mt_compiler::disassemble_method(&twice);
    assert_eq!(code.matches("returnNonLocal").count(), 2, "{code}");
    // At the method's top level nothing says that the instruction is there, and it is left out.
    for source in [
        "m ^ [ self foo ] repeat",
        "m | var t | t := [ self foo ] repeat",
    ] {
        let code = mt_compiler::disassemble_method(&compile(source));
        assert!(!code.contains("popStoreTemporary"), "{code}");
    }
}
