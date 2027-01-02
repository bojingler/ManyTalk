//! Negative tests: every ManyTalk policy rule (ADR-004), the immutable-binding rules of
//! ADR-012 §2, undeclared and duplicate variables, `super` misuse, malformed primitive pragmas,
//! syntax errors and resource limits.

use mt_bytecode::EffectCategory;
use mt_compiler::{
    ClassContext, ClassSideForm, ClassVariable, CompileError, CompileErrorKind, CompileOptions,
    GlobalNames, PermissiveGlobals, PolicyRule, TemporariesPolicy, compile_doit_source,
    compile_method, compile_method_source, compile_method_source_with,
};
use mt_syntax::Span;
use mt_syntax::ast::{Expression, Literal, MethodNode, Statement, Variable};

fn class() -> ClassContext {
    ClassContext::new("Point", &["x", "y"], &["Registry"], false)
}

fn error(source: &str) -> CompileError {
    match compile_method_source(source, &class(), &PermissiveGlobals) {
        Ok(method) => panic!(
            "{source:?} compiled:\n{}",
            mt_compiler::disassemble_method(&method)
        ),
        Err(error) => error,
    }
}

fn policy(source: &str, rule: PolicyRule, excerpt: &str) {
    let error = error(source);
    assert_eq!(
        error.kind,
        CompileErrorKind::Policy(rule),
        "{source:?}: {error}"
    );
    assert!(error.is_policy());
    assert_eq!(error.span.slice(source), excerpt, "{source:?}: {error}");
    assert!(!error.message.is_empty());
}

fn kind(source: &str, kind: CompileErrorKind, excerpt: &str) {
    let error = error(source);
    assert_eq!(error.kind, kind, "{source:?}: {error}");
    assert_eq!(error.span.slice(source), excerpt, "{source:?}: {error}");
}

#[test]
fn statements_after_return() {
    let rule = PolicyRule::StatementAfterReturn;
    policy("foo ^ 1. self bar", rule, "self bar");
    policy("foo ^ 1. ^ 2", rule, "^ 2");
    policy("foo [ ^ 1. 2 ] value", rule, "2");
    policy("foo true ifTrue: [ ^ 1. 2 ]", rule, "2");
    policy("foo ^ [ ^ 1. 2 ]", rule, "2");
    policy("foo ^ [ :a | a. ^ 1. 2 ]", rule, "2");
    let error = compile_doit_source("^ 1. 2", &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Policy(rule));
    // A statement after a conditional return is reachable and fine.
    compile_method_source(
        "foo true ifTrue: [ ^ 1 ]. ^ 2",
        &class(),
        &PermissiveGlobals,
    )
    .unwrap();
}

#[test]
fn no_class_defines_a_protected_selector() {
    // §1.7.4 (F-34.3-350; first the administrator's decision D190, slice WS-K93): the runtime
    // answers `==`, `~~`, `~=` and `identityHash` before any lookup, so a method of one of them is
    // refused in every class — `Object` and the metaclasses included —, first among the method's
    // errors, at the pattern; `Kernel-Compiler`'s `CodeGenerator` refuses it with the same text
    // (`MethodCompilerTest >> testNoClassDefinesAProtectedSelector`). A send of one, and a longer
    // binary selector, stay what they were.
    let rule = PolicyRule::IdentityDefinition;
    for (selector, pattern, source) in [
        ("==", "== anObject", "== anObject ^ true"),
        ("~~", "~~ anObject", "~~ anObject ^ false"),
        ("~=", "~= anObject", "~= anObject ^ false"),
        ("identityHash", "identityHash", "identityHash ^ 7"),
    ] {
        for (name, meta) in [
            ("Point", false),
            ("Point", true),
            ("Object", false),
            ("Object", true),
            ("IdentityObject", false),
            ("UndefinedObject", false),
            ("ProtoObject", false),
        ] {
            let context = ClassContext::empty(name, meta);
            let error = compile_method_source(source, &context, &PermissiveGlobals).unwrap_err();
            assert_eq!(
                error.kind,
                CompileErrorKind::Policy(rule),
                "{source} {name}"
            );
            assert_eq!(error.span.slice(source), pattern);
            let class = if meta {
                format!("{name} class")
            } else {
                name.to_string()
            };
            assert_eq!(
                error.message,
                format!(
                    "{selector} cannot be defined in {class}: ==, ~~, ~= and identityHash are \
                     operations of the runtime, answered before any lookup, and no class defines \
                     them"
                )
            );
        }
    }
    policy("== x ^ 1. 2", rule, "== x");
    policy("~~ x <primitive: 60> ^ 1", rule, "~~ x");
    policy("identityHash <primitive: 60> ^ 1", rule, "identityHash");
    assert_eq!(rule.name(), "identity definition");
    for source in [
        "same: x ^ self == x | (x ~~ self) | (self ~= x) | (x identityHash = 3)",
        "= x ^ self == x",
        "hash ^ self identityHash",
    ] {
        compile_method_source(source, &class(), &PermissiveGlobals).unwrap();
    }
}

#[test]
fn return_in_brace_array() {
    policy("foo ^ { 1. ^ 2 }", PolicyRule::ReturnInBraceArray, "^ 2");
    policy("foo ^ { ^ 2 }", PolicyRule::ReturnInBraceArray, "^ 2");
    policy(
        "foo ^ [ { 1. ^ 2 } ]",
        PolicyRule::ReturnInBraceArray,
        "^ 2",
    );
}

#[test]
fn reserved_words_as_selectors() {
    let rule = PolicyRule::ReservedWordSelector;
    policy("foo ^ self true", rule, "self true");
    policy("foo ^ self false", rule, "self false");
    policy("foo ^ 3 nil", rule, "3 nil");
    policy("foo ^ self bar nil", rule, "self bar nil");
    policy("foo ^ [ self nil ]", rule, "self nil");
    // Keyword selectors containing the words are ordinary.
    compile_method_source("foo ^ self nil: 1 true: 2", &class(), &PermissiveGlobals).unwrap();
}

#[test]
fn stores_into_arguments_and_bindings() {
    let rule = PolicyRule::CannotStoreIntoArgument;
    policy("foo: a a := 1", rule, "a");
    policy("foo: a ^ [ a := 1 ]", rule, "a");
    policy("foo ^ [ :a | a := 1 ]", rule, "a");
    policy("foo ^ [ :a | [ a := 1 ] ]", rule, "a");
    policy("foo ^ [ :b | b := 2 ] value: 1", rule, "b");
    policy("foo ^ [ :b | [ b := 2 ] ] value: 1", rule, "b");
    policy("foo ^ [ :b :c | c := 2 ] value: 1 value: 2", rule, "c");
    policy("foo ^ [ :b | b := 2 ] valueWithArguments: #(1)", rule, "b");
    policy("foo 1 to: 3 do: [ :i | i := 0 ]", rule, "i");
    policy("foo 3 to: 1 by: -1 do: [ :i | i := 0 ]", rule, "i");
    policy("foo: k 3 to: 1 by: k do: [ :i | i := 0 ]", rule, "i");
    policy(
        "foo 1 to: 3 do: [ :i | true ifTrue: [ i := 0 ] ]",
        rule,
        "i",
    );
    policy("foo true ifTrue: [ [ :a | a := 1 ] value: 2 ]", rule, "a");
    let err = error("foo: a a := 1");
    assert!(err.message.contains("argument a"), "{}", err.message);
    // A literal block that is sent value is a closure, and its parameter an argument.
    let err = error("foo ^ [ :b | b := 2 ] value: 1");
    assert!(err.message.contains("argument b"), "{}", err.message);
    // An inlined ifNotNil: arm's parameter is a binding of the enclosing scope (ADR-004's
    // amendment of slice WS-K90); the arm as a real closure's argument is an argument.
    policy("foo ^ x ifNotNil: [ :v | v := 2 ]", rule, "v");
    policy("foo ^ x ifNil: [ 1 ] ifNotNil: [ :v | v := 2 ]", rule, "v");
    policy("foo ^ x ifNotNil: [ :v | v := 2 ] ifNil: [ 1 ]", rule, "v");
    let err = error("foo ^ x ifNotNil: [ :v | v := 2 ]");
    assert!(
        err.message
            .contains("binding (a binding-block parameter, an ifNotNil: parameter"),
        "{}",
        err.message
    );
    let err = error("foo: b ^ super ifNotNil: [ :v | v := 2 ]");
    assert!(err.message.contains("argument v"), "{}", err.message);
    // A temporary of an inlined block is bound by its own statement (ADR-012), a `var` one
    // is a mutable cell.
    compile_method_source(
        "foo ^ [ :b | | t | t := b. t ] value: 1",
        &class(),
        &PermissiveGlobals,
    )
    .unwrap();
    compile_method_source(
        "foo ^ [ :b | | var t | t := b. t := t + 1. t ] value: 1",
        &class(),
        &PermissiveGlobals,
    )
    .unwrap();
}

#[test]
fn stores_into_reserved_words_from_hand_built_asts() {
    // The parser never produces these, so build the tree by hand.
    for name in ["self", "super", "thisContext", "nil", "true", "false"] {
        let node = MethodNode {
            selector: "foo".into(),
            arguments: vec![],
            temporaries: vec![],
            pragmas: vec![],
            statements: vec![Statement::Expression(Expression::Assignment {
                target: Variable {
                    name: name.into(),
                    span: Span::new(4, 4 + name.len()),
                },
                value: Box::new(Expression::Literal {
                    value: Literal::Nil,
                    span: Span::new(10, 13),
                }),
                span: Span::new(4, 13),
            })],
            comments: vec![],
            span: Span::new(0, 13),
            levels: 2,
        };
        let error = compile_method(&node, &class(), &PermissiveGlobals).unwrap_err();
        assert_eq!(
            error.kind,
            CompileErrorKind::Policy(PolicyRule::CannotStoreIntoReservedWord),
            "{name}"
        );
        assert_eq!(error.span, Span::new(4, 4 + name.len()));
    }
    // Declaring a reserved word as a variable is rejected the same way.
    let node = MethodNode {
        selector: "foo:".into(),
        arguments: vec![Variable {
            name: "self".into(),
            span: Span::new(5, 9),
        }],
        temporaries: vec![],
        pragmas: vec![],
        statements: vec![],
        comments: vec![],
        span: Span::new(0, 9),
        levels: 0,
    };
    let error = compile_method(&node, &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(
        error.kind,
        CompileErrorKind::Policy(PolicyRule::CannotStoreIntoReservedWord)
    );
}

#[test]
fn numbered_primitives() {
    policy(
        "foo <primitive: 60> ^ nil",
        PolicyRule::NumberedPrimitive,
        "<primitive: 60>",
    );
    policy(
        "foo <primitive: 117 error: ec> ^ nil",
        PolicyRule::NumberedPrimitive,
        "<primitive: 117 error: ec>",
    );
}

#[test]
fn undeclared_variables() {
    let undeclared = CompileErrorKind::UndeclaredVariable;
    kind("foo ^ zork", undeclared, "zork");
    kind("foo zork := 1", undeclared, "zork");
    kind("foo ^ [ zork ]", undeclared, "zork");
    kind("foo ^ [ :a | a zork: zork ]", undeclared, "zork");
    kind("foo ^ 1 to: 3 do: [ :i | zork ]", undeclared, "zork");
    // Capitalised names are globals only when the scope says so.
    compile_method_source("foo ^ Zork", &class(), &PermissiveGlobals).unwrap();
    let error = compile_method_source("foo ^ Zork", &class(), &GlobalNames::default()).unwrap_err();
    assert_eq!(error.kind, undeclared);
    assert!(error.message.contains("Zork"));
    // Instance variables and class variables resolve; the names go out of scope with their
    // inlined block.
    compile_method_source("foo ^ x + y + Registry", &class(), &GlobalNames::default()).unwrap();
    kind("foo true ifTrue: [ | t | t := 1 ]. ^ t", undeclared, "t");
    kind("foo [ :a | a ] value: 1. ^ a", undeclared, "a");
}

#[test]
fn duplicate_variables() {
    let duplicate = CompileErrorKind::DuplicateVariable;
    kind("foo: a bar: a ^ a", duplicate, "a");
    kind("foo: a | a | ^ a", duplicate, "a");
    kind("foo | a a | ^ a", duplicate, "a");
    kind("foo ^ [ :a :a | a ]", duplicate, "a");
    kind("foo ^ [ :a | | a | a ]", duplicate, "a");
    kind("foo ^ true ifTrue: [ | a a | a ]", duplicate, "a");
    kind("foo ^ [ :a :a | a ] value: 1 value: 2", duplicate, "a");
    // Shadowing an outer name is allowed.
    compile_method_source("foo: a ^ [ :a | a ]", &class(), &PermissiveGlobals).unwrap();
    compile_method_source("foo: a ^ [ :a | a ] value: 1", &class(), &PermissiveGlobals).unwrap();
}

#[test]
fn super_must_be_a_receiver() {
    let rule = PolicyRule::SuperAsValue;
    policy("foo ^ super", rule, "super");
    policy("foo | t | t := super. ^ t", rule, "super");
    policy("foo ^ [ super ]", rule, "super");
    policy("foo ^ self bar: super", rule, "super");
    compile_method_source("foo ^ super bar: 1; baz", &class(), &PermissiveGlobals).unwrap();
}

#[test]
fn malformed_primitive_pragmas() {
    let invalid = CompileErrorKind::InvalidPragma;
    kind(
        "foo <primitive: #a> <primitive: #b> ^ nil",
        invalid,
        "<primitive: #b>",
    );
    kind(
        "foo <primitive: #a module: 3> ^ nil",
        invalid,
        "<primitive: #a module: 3>",
    );
    let method = compile_method_source(
        "foo <primitive: 'a' module: ''> ^ nil",
        &class(),
        &PermissiveGlobals,
    )
    .unwrap();
    assert_eq!(method.primitive.unwrap().module, None);
    kind(
        "foo <primitive: #a effect: #weird> ^ nil",
        invalid,
        "<primitive: #a effect: #weird>",
    );
    kind(
        "foo <primitive: #a foo: 1> ^ nil",
        invalid,
        "<primitive: #a foo: 1>",
    );
    kind("foo <primitive: $a> ^ nil", invalid, "<primitive: $a>");
    kind(
        "foo <primitive: #a error: 'x'> ^ nil",
        invalid,
        "<primitive: #a error: 'x'>",
    );
    // The disassembly writes the names without quotes: this one was the text of a name and a module.
    for pragma in [
        "<primitive: #'a module #b' effect: #pure>",
        "<primitive: 'a b'>",
        "<primitive: #a module: 'Some Module'>",
        "<primitive: #a error: #'e c'>",
        "<primitive: #a module: #'b>'>",
    ] {
        kind(&format!("foo {pragma} ^ nil"), invalid, pragma);
    }
    let mut globals = GlobalNames::default();
    globals.declare_primitive("a", EffectCategory::ManagedReadWrite);
    let error = compile_method_source(
        "foo <primitive: #a effect: #pure> ^ nil",
        &class(),
        &globals,
    )
    .unwrap_err();
    assert_eq!(error.kind, invalid);
    assert!(
        error.message.contains("primitive table"),
        "{}",
        error.message
    );
    let method = compile_method_source(
        "foo <primitive: #a effect: #managedReadWrite> ^ nil",
        &class(),
        &globals,
    )
    .unwrap();
    assert_eq!(
        method.primitive.unwrap().effect,
        EffectCategory::ManagedReadWrite
    );
    let unknown_effect = error_message("foo <primitive: #a effect: #weird> ^ nil");
    assert!(
        unknown_effect.contains("pure, immutableRead"),
        "{unknown_effect}"
    );
}

fn error_message(source: &str) -> String {
    error(source).message
}

#[test]
fn syntax_errors_are_reported_with_their_span() {
    let error = compile_method_source("foo ^ 1 +", &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Syntax);
    assert!(error.message.contains("expected"), "{}", error.message);
    let error = compile_doit_source("1 + ", &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Syntax);
}

#[test]
fn limits_on_literals_and_jumps() {
    // 65 540 distinct literals need more than a u16 literal index.
    let mut source = String::from("big | var t | ");
    for i in 0..65_540 {
        source.push_str(&format!("t := {i}. "));
    }
    source.push_str("^ t");
    let error = compile_method_source(&source, &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Limit);
    assert!(error.message.contains("literals"), "{}", error.message);

    // A conditional arm longer than 65 535 bytes cannot be jumped over.
    let mut source = String::from("far true ifTrue: [ ");
    for _ in 0..14_000 {
        source.push_str("self foo. ");
    }
    source.push_str("]. ^ nil");
    let error = compile_method_source(&source, &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Limit);
    assert!(error.message.contains("jump"), "{}", error.message);

    // Just below the limit everything is fine and the ext prefix is used for literals.
    let mut source = String::from("many | var t | ");
    for i in 0..300 {
        source.push_str(&format!("t := {i}. "));
    }
    source.push_str("^ t");
    let method = compile_method_source(&source, &class(), &PermissiveGlobals).unwrap();
    assert_eq!(method.literals.len(), 300);
    let text = mt_compiler::disassemble_method(&method);
    assert!(text.contains("pushLiteral 299"), "{text}");
}

/// A variable has an entry in the manifest of every block between its use and its scope, so blocks one
/// in another whose innermost uses the variables of all of them have as many as the square of the
/// depth. Their sum is bounded, not the depth alone.
#[test]
fn a_limit_on_the_captures_of_a_method() {
    let source = |blocks: usize| {
        let names = |block: usize| (0..32).map(move |i| format!("a{block}x{i}"));
        let mut source = "foo ^ ".to_string();
        for block in 0..blocks {
            source += "[ ";
            source.extend(names(block).map(|name| format!(":{name} ")));
            source += "| ";
        }
        source.extend((0..blocks).flat_map(names).map(|name| name + ". "));
        source + &"] ".repeat(blocks)
    };
    // Block k of n uses the 32 arguments of each of the k - 1 around it.
    let entries = |blocks: usize| 32 * blocks * (blocks - 1) / 2;
    assert!(entries(256) <= 1 << 20 && 1 << 20 < entries(257));
    let method = compile_method_source(&source(256), &class(), &PermissiveGlobals).unwrap();
    assert_eq!(method.blocks().len(), 256);
    let used_twice = source(256).replace("a0x0. ", "a0x0. a0x0. ");
    compile_method_source(&used_twice, &class(), &PermissiveGlobals).unwrap();

    let source = source(257);
    let error = compile_method_source(&source, &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Limit);
    assert_eq!(
        error.message,
        "too many captured variables (at most 1048576, each counted in every block that captures it)"
    );
    // The arguments of the 128 outermost blocks are far more than half of them; the last one that has
    // room is in block 240.
    let name = &source[error.span.start..error.span.end];
    assert!(name.starts_with("a24"), "{name}");
}

/// Every block keeps the selector and the class's name, and the name of every variable that it
/// captures; a literal frame keeps the name of the class that declares a class variable. A long one
/// is counted each time.
#[test]
fn a_limit_on_the_names_that_a_method_keeps() {
    // 838 names of 40,000 bytes are within 32 MiB, 839 are not; the letters take two bytes.
    let long = "ä".repeat(20_000);
    let refused = |source: &str, class: &ClassContext, at: &str| {
        let error = compile_method_source(source, class, &PermissiveGlobals).unwrap_err();
        assert_eq!(error.kind, CompileErrorKind::Limit);
        assert_eq!(
            error.message,
            "names too long (at most 33554432 bytes together, one of more than 64 counted in every \
             block that keeps it)"
        );
        assert_eq!(&source[error.span.start..error.span.end], at);
        error.span.start
    };
    let compiles = |source: &str, class: &ClassContext| {
        compile_method_source(source, class, &PermissiveGlobals).unwrap()
    };

    let blocks = |count: usize| format!("{long} {}^ self", "[ 1 ]. ".repeat(count));
    compiles(&blocks(838), &class());
    let source = blocks(2_000);
    let at = refused(&source, &class(), "[ 1 ]");
    assert_eq!(source[..at].matches('[').count(), 838);

    let nested = |count: usize| {
        let (open, close) = ("[ ".repeat(count), " ]".repeat(count));
        format!("foo: {long} ^ {open}{long}{close}")
    };
    compiles(&nested(838), &class());
    refused(&nested(839), &class(), &long);

    let mut owner = ClassContext::new("T", &[], &[], false);
    owner.class_variables.push(ClassVariable {
        name: "Known".to_string(),
        declaring_class: long.clone(),
        form: ClassSideForm::Constant,
    });
    let uses = |count: usize| format!("foo {}^ 1", "[ Known ]. ".repeat(count));
    compiles(&uses(838), &owner);
    refused(&uses(839), &owner, "Known");

    // A name of 64 bytes is no more than what refers to it.
    let short = "a".repeat(64);
    compiles(
        &format!("{short} {}^ self", "[ 1 ]. ".repeat(60_000)),
        &class(),
    );
}

/// ADR-012 §2: each rule with its error kind, the span it points at and the fix it names.
#[test]
fn immutable_binding_rules() {
    let cases: &[(&str, PolicyRule, &str)] = &[
        (
            "foo | x | x := 1. x := 2. ^ x",
            PolicyRule::ReassignedBinding,
            "x := 2",
        ),
        (
            "foo | x | x := 1. x := x + 1",
            PolicyRule::ReassignedBinding,
            "x := x + 1",
        ),
        (
            "foo | x := 1 | x := 2. ^ x",
            PolicyRule::ReassignedBinding,
            "x := 2",
        ),
        (
            "foo | x | true ifTrue: [ x := 1 ]. ^ x",
            PolicyRule::AssignmentInsideBlock,
            "x := 1",
        ),
        (
            "foo | x | 1 to: 3 do: [ :i | x := i ]. ^ x",
            PolicyRule::AssignmentInsideBlock,
            "x := i",
        ),
        (
            "foo | x | [ x < 3 ] whileTrue: [ x := 3 ]",
            PolicyRule::AssignmentInsideBlock,
            "x := 3",
        ),
        (
            "foo | x | #(1) do: [ :e | x := e ]. ^ x",
            PolicyRule::AssignmentInsideBlock,
            "x := e",
        ),
        (
            "foo | x | [ :a | x := a ] value: 1. ^ x",
            PolicyRule::AssignmentInsideBlock,
            "x := a",
        ),
        (
            "foo | x | ^ x := 1",
            PolicyRule::AssignmentInExpression,
            "x := 1",
        ),
        (
            "foo | x | (x := self bar) isNil ifTrue: [ ^ nil ]. ^ x",
            PolicyRule::AssignmentInExpression,
            "(x := self bar)",
        ),
        (
            "foo | a b | a := b := 1. ^ a",
            PolicyRule::AssignmentInExpression,
            "b := 1",
        ),
        (
            "foo | x | self bar: x. x := 1",
            PolicyRule::UseBeforeAssignment,
            "x",
        ),
        ("foo | x | x := x", PolicyRule::UseBeforeAssignment, "x"),
        (
            "foo | a := b b := 1 | ^ a",
            PolicyRule::UseBeforeAssignment,
            "b",
        ),
        (
            "foo | x b | b := [ x ]. x := 1. ^ b",
            PolicyRule::CaptureBeforeAssignment,
            "x",
        ),
        (
            "foo | x | true ifTrue: [ self bar: x ]. x := 1",
            PolicyRule::CaptureBeforeAssignment,
            "x",
        ),
        ("foo | x | ^ x", PolicyRule::UnassignedBinding, "x"),
        ("foo | x | ^ 1", PolicyRule::UnassignedBinding, "x"),
        (
            "foo ^ [ :a | | t | a > 0 ifTrue: [ t := a ]. t ]",
            PolicyRule::AssignmentInsideBlock,
            "t := a",
        ),
    ];
    for (source, rule, excerpt) in cases {
        policy(source, *rule, excerpt);
        let error = error(source);
        assert!(error.is_binding_rule(), "{source}");
        // The text names the variable and what to do, and no record of ours.
        assert!(
            error.message.contains('`') && !error.message.contains("ADR-"),
            "{source}: {}",
            error.message
        );
    }
    for source in [
        "foo | x | x := 1. x := 2. ^ x",
        "foo | x | true ifTrue: [ x := 1 ]. ^ x",
        "foo | x | ^ x := 1",
        "foo | x | self bar: x. x := 1",
        "foo | x b | b := [ x ]. x := 1. ^ b",
        "foo | x | ^ x",
    ] {
        let message = error(source).message;
        assert!(message.contains("| var x |"), "{source}: {message}");
    }
    // Other errors are reported before a binding violation.
    kind(
        "foo | x | x := zork. x := 2",
        CompileErrorKind::UndeclaredVariable,
        "zork",
    );
    policy(
        "foo | t | t := super. ^ t",
        PolicyRule::SuperAsValue,
        "super",
    );
    // The first violation in source order wins.
    let error = error("foo | a b | b := 1. a := 1. a := 2. b := 2");
    assert_eq!(
        error
            .span
            .slice("foo | a b | b := 1. a := 1. a := 2. b := 2"),
        "a := 2"
    );
}

/// The forms that satisfy the rule compile, and `#classic` accepts what `#immutable` rejects.
#[test]
fn conforming_forms_and_the_classic_policy() {
    for source in [
        "foo | x | x := 1. ^ x",
        "foo | x | self bar. x := 1. ^ [ x ]",
        "foo | var x | x := 1. x := 2. ^ [ x := 3 ]",
        "foo | var x | ^ x",
        "foo | x := 1 y := (x + 1) | ^ y",
        "foo | count := 0  var total  item | total := count. item := 3. ^ total + item",
        "foo ^ [ :a | | t | t := a + 1 ]",
        "foo 1 to: 3 do: [ :i | | t | t := i * i. self bar: t ]",
        "foo | ec | <primitive: #p error: ec> ^ ec",
        "foo <primitive: #p error: ec> ^ ec",
    ] {
        compile_method_source(source, &class(), &PermissiveGlobals)
            .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
    }
    let classic = CompileOptions::with_temporaries(TemporariesPolicy::Classic);
    for source in [
        "foo | x | x := 1. x := 2. ^ x",
        "foo | x | true ifTrue: [ x := 1 ]. ^ x",
        "foo | x | ^ x := 1",
        "foo | x | ^ x",
        "foo | var x x2 := 3 | x := 1. ^ x2",
    ] {
        compile_method_source_with(source, &class(), &PermissiveGlobals, classic)
            .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
    }
    // An initialised binding stays a binding under #classic.
    let error = compile_method_source_with(
        "foo | x := 1 | x := 2",
        &class(),
        &PermissiveGlobals,
        classic,
    )
    .unwrap_err();
    assert_eq!(
        error.kind,
        CompileErrorKind::Policy(PolicyRule::ReassignedBinding)
    );
    // Doits compile under #immutable.
    let error =
        compile_doit_source("| a | a := 1. a := 2. a", &class(), &PermissiveGlobals).unwrap_err();
    assert_eq!(
        error.kind,
        CompileErrorKind::Policy(PolicyRule::ReassignedBinding)
    );
    compile_doit_source("| var a | a := 1. a := 2. a", &class(), &PermissiveGlobals).unwrap();
}

#[test]
fn error_display_and_describe() {
    let err = error("foo\n\t^ 1.\n\tself bar");
    assert_eq!(
        err.to_string(),
        "statement after ^ is unreachable: ^ ends the method; remove the statement or the ^ at 11..19"
    );
    let described = err.describe("foo\n\t^ 1.\n\tself bar");
    assert!(
        described.starts_with("3:2: statement after ^"),
        "{described}"
    );
}
