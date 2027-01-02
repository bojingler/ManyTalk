//! Golden-disassembly suite: representative methods compiled against a fixed class context
//! and compared, as disassembly text, with `tests/golden/methods.txt`.
//!
//! The cases written before ADR-012 compile under the `#classic` policy, so their output is the
//! pre-ADR-012 compiler's to the byte; the `ADR-012` cases compile under `#immutable` (the
//! default) and show assign-once bindings (`popBindTemporary`), `var` cells, initialised
//! bindings and the inlined loops whose block stays a closure (ADR-012 §3, §5).
//!
//! Run with `MANYTALK_UPDATE_GOLDEN=1` to rewrite the golden file after an intended change
//! to the compiler or the disassembler, then review the diff, and regenerate the in-image
//! compiler's copy of the cases (`python3 tests/golden/to_smalltalk.py`, which rewrites
//! `corpus/Kernel-Compiler-Tests/CodeGeneratorTest.class.st`'s golden cases; `--check` compares).

use std::path::PathBuf;

use mt_bytecode::EffectCategory;
use mt_compiler::{
    ClassContext, ClassSideForm, ClassVariable, CompileOptions, GlobalNames, TemporariesPolicy,
    compile_doit_source_with, compile_method_source_with, disassemble_method,
};

#[derive(Clone, Copy)]
enum Side {
    Instance,
    Class,
    DoIt,
}

struct Case {
    name: &'static str,
    side: Side,
    source: &'static str,
    policy: TemporariesPolicy,
    /// Whether the context declares the class-side forms of ADR-021 F.1 (`LocalCache`,
    /// `DynamicCurrent`, `OnceDefault`, `localTally`); a standard-form case compiles against the
    /// same names as constants holding the facilities.
    forms: bool,
}

const fn case(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::Instance,
        source,
        policy: TemporariesPolicy::Classic,
        forms: true,
    }
}

const fn class_side(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::Class,
        source,
        policy: TemporariesPolicy::Classic,
        forms: true,
    }
}

const fn doit(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::DoIt,
        source,
        policy: TemporariesPolicy::Classic,
        forms: true,
    }
}

/// An instance-side case under `#immutable` (ADR-012).
const fn immutable(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::Instance,
        source,
        policy: TemporariesPolicy::Immutable,
        forms: true,
    }
}

/// A doit; doits compile under `#immutable` (ADR-012 §6).
const fn immutable_doit(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::DoIt,
        source,
        policy: TemporariesPolicy::Immutable,
        forms: true,
    }
}

/// The standard form of a class-side forms case (ADR-021 F.1): the names are constants holding
/// the facilities, so `value` and `value:` are written out.
const fn standard_form(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::Instance,
        source,
        policy: TemporariesPolicy::Immutable,
        forms: false,
    }
}

/// The standard form of a class-side forms case on the class side.
const fn class_side_standard_form(name: &'static str, source: &'static str) -> Case {
    Case {
        name,
        side: Side::Class,
        source,
        policy: TemporariesPolicy::Classic,
        forms: false,
    }
}

const CASES: &[Case] = &[
    case("unary accessor", "x ^ x"),
    case("empty method answers self", "empty"),
    case(
        "binary with globals and special sends",
        "+ aPoint ^ Point x: x + aPoint x y: y + aPoint y",
    ),
    case(
        "keyword with temporaries and instance variable stores",
        "setX: ax y: ay | old | old := x. x := ax. y := ay. ^ old",
    ),
    case(
        "assignment chain and store in value position",
        "chain | a b | a := b := 3. ^ x := a",
    ),
    case(
        "literals of every kind in a large brace array",
        "literals ^ { 42. -7. 16rFF. 1e3. 3.14. 1.5e-3. 2r1.1e2. 1.5s2. 3s. 'str''ing'. #sym. #at:put:. #+. #'with space'. $a. $ . #(1 $b 'c' #d #(e f) #[1 2] nil true false foo:bar: +). #[1 2 255]. nil. true. false }",
    ),
    case(
        "brace arrays up to six elements",
        "braces ^ { {}. { 1 }. { 1. 2. 3. 4. 5. 6 } }",
    ),
    case(
        "cascade",
        "cascade Transcript show: 'a'; cr; show: 'b'. ^ self",
    ),
    case("cascade to super", "superCascade super foo; bar: 1. ^ self"),
    case(
        "super send",
        "printOn: aStream super printOn: aStream. aStream nextPutAll: ' point'",
    ),
    case(
        "ifTrue: statements with returns",
        "sign x > 0 ifTrue: [ ^ 1 ]. x < 0 ifTrue: [ ^ -1 ]. ^ 0",
    ),
    case(
        "conditional forms as values",
        "logic: a with: b | r | r := a ifTrue: [ 1 ] ifFalse: [ 2 ]. r := a ifFalse: [ 3 ] ifTrue: [ 4 ]. r := a ifFalse: [ 5 ]. r := a and: [ b ]. r := a or: [ b ]. ^ r",
    ),
    case(
        "both arms return",
        "diverge: a a ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]",
    ),
    case(
        "inlined block temporaries and a closure inside inlined code",
        "nested: a ^ a ifTrue: [ | t | t := 1. t ifEmpty: [ 2 ] ] ifFalse: [ 3 ]",
    ),
    case(
        "while loops and repeat",
        "loops | i | i := 0. [ i < 10 ] whileTrue: [ i := i + 1 ]. [ i = 0 ] whileFalse: [ i := i - 1 ]. [ i := i + 1. i < 5 ] whileTrue. [ i := i - 1. i = 0 ] whileFalse. [ i := i + 1. i > 100 ifTrue: [ ^ i ] ] repeat",
    ),
    case(
        "to:do: with expression and literal limits",
        "sumTo: n | sum | sum := 0. 1 to: n do: [ :i | sum := sum + i ]. 1 to: 10 do: [ :i | | t | t := i. sum := sum - t ]. ^ sum",
    ),
    case(
        "to:do: whose loop variable is captured evaluates its block",
        "collectBlocks | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | blocks add: [ i ] ]. ^ blocks",
    ),
    case(
        "literal blocks sent value, of every arity",
        "bindings | r | r := [ :a | a + 1 ] value: 2. r := [ :a :b | a + b ] value: r value: 3. r := [ :a :b :c | a + b + c ] value: 1 value: 2 value: 3. r := [ :a :b :c :d | a + b + c + d ] value: 1 value: 2 value: 3 value: 4. r := [ 42 ] value. r := [ :a :b | a - b ] valueWithArguments: #(10 3). ^ r",
    ),
    case(
        "literal blocks sent value inside a loop",
        "bindingInLoop | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | [ :j | blocks add: [ j ] ] value: i. [ :k | blocks add: k ] value: i ]. ^ blocks",
    ),
    case(
        "the parameter of a literal block sent value, captured by a closure in it",
        "bindingCaptured ^ [ :input | [ Point evaluate: input ] ] value: self computeInput",
    ),
    case(
        "control messages that are not inlined",
        "notInlined: aBlock | r | r := aBlock value. r := x ifTrue: aBlock. r := aBlock whileTrue: [ 1 ]. r := [ :a | a ] value. r := [ 1 ] value: 2. r := x ifTrue: [ :a | a ]. r := [ :a | a ] valueWithArguments: { 1 }. ^ r",
    ),
    case(
        "nested closures with outer access two levels out and a non-local return",
        "search: aCollection | found | found := nil. aCollection do: [ :each | each isNil ifFalse: [ aCollection do: [ :inner | inner = each ifTrue: [ found := inner. ^ found ] ] ] ]. ^ found",
    ),
    // ADR-004's amendment of slice WS-K90: the ifNil: family with literal blocks is an identity
    // test with nil, the arms in source order; what stays a send; the loop exclusions.
    case(
        "ifNil: forms inlined as an identity test with nil",
        "nilTests: a | r | r := a ifNil: [ 1 ]. r := a ifNotNil: [ :v | v + 1 ]. r := a ifNotNil: [ 2 ]. r := a ifNil: [ 3 ] ifNotNil: [ :v | v + r ]. r := a ifNotNil: [ :v | v ] ifNil: [ 4 ]. ^ r",
    ),
    case(
        "ifNil: forms with returns and for effect",
        "nilReturns: a a ifNil: [ ^ 0 ]. a ifNotNil: [ :v | x := v ]. ^ a ifNotNil: [ :v | ^ v ] ifNil: [ ^ 1 ]",
    ),
    case(
        "ifNil: forms that are not inlined",
        "nilSends: aBlock | r | r := x ifNil: aBlock. r := x ifNotNil: [ :a :b | a ]. r := x ifNil: [ :a | a ]. r := super ifNil: [ 1 ]. r := x ifNil: [ 1 ] ifNotNil: aBlock. r := x ifNotNil: aBlock ifNil: [ 2 ]. ^ r",
    ),
    case(
        "ifNotNil: parameter captured inside a loop: the arm is evaluated",
        "nilInLoop: q | out | out := OrderedCollection new. q do: [ :e | e ifNotNil: [ :v | out add: [ v ] ] ]. 1 to: 3 do: [ :i | (q at: i) ifNotNil: [ :v | out add: v ]. (q at: i) ifNotNil: [ :v | out add: [ v ] ] ]. ^ out",
    ),
    case(
        "thisContext inside an inlined ifNotNil: is the method frame",
        "contextNil: a ^ a ifNotNil: [ :v | thisContext ]",
    ),
    case("thisContext", "context ^ thisContext"),
    case(
        "thisContext inside an inlined block is the method frame",
        "contextInlined ^ true ifTrue: [ thisContext ] ifFalse: [ nil ]",
    ),
    case(
        "class variables and globals",
        "registry Registry isNil ifTrue: [ Registry := Smalltalk new ]. Default := Registry. ^ Registry",
    ),
    case("empty block", "emptyBlock ^ [ ]"),
    case(
        "block with arguments and temporaries using self",
        "adder ^ [ :a :b | | sum | sum := a + b. self note: sum. sum ]",
    ),
    case(
        "repeat as the last statement",
        "forever [ self step ] repeat",
    ),
    class_side(
        "class-side constructor",
        "x: ax y: ay ^ self basicNew setX: ax y: ay",
    ),
    class_side(
        "class-side instance variable",
        "count instanceCount := (instanceCount ifNil: [ 0 ]) + 1. ^ instanceCount",
    ),
    case(
        "primitive with effect from the table",
        "basicAt: index <primitive: #basicAt module: #Kernel> ^ self primitiveFailed",
    ),
    case(
        "primitive with declared effect, error variable and another pragma",
        "foo <primitive: #foo effect: #external error: ec> <conforms: 'F-1.2-003'> ec ifNotNil: [ ^ self error: ec ]. ^ nil",
    ),
    case(
        "unclassified primitive",
        "bar <primitive: 'bar' module: 'Mod'> ^ nil",
    ),
    doit(
        "doit answering its last expression",
        "| a | a := 3 + 4. a * 2",
    ),
    doit("doit with explicit return", "^ Transcript"),
    doit("empty doit", ""),
    immutable(
        "ADR-012 assign-once temporary bound by its statement",
        "setX: ax y: ay | old | old := x. x := ax. y := ay. ^ old",
    ),
    immutable(
        "ADR-012 initialised binding and a var cell",
        "count: n | total := 0 var sum | sum := total. 1 to: n do: [ :i | sum := sum + i ]. ^ sum",
    ),
    immutable(
        "ADR-012 captured temporary is an immutable binding",
        "adder: n | k | k := n * 2. ^ [ :a | a + k ]",
    ),
    immutable(
        "ADR-012 captured var cell is a mutable cell",
        "counter | var n | n := 0. ^ [ n := n + 1 ]",
    ),
    immutable(
        "ADR-012 binding statement as the value of a block",
        "last ^ [ :a | | t | t := a + 1 ]",
    ),
    immutable(
        "ADR-012 inlined block bindings are reset and bound by popBindTemporary",
        "nested: a ^ a ifTrue: [ | t | t := 1. t + 1 ] ifFalse: [ | u := 2 | u ]",
    ),
    immutable(
        "ADR-012 to:do: body binding captured by a closure: the block is evaluated",
        "collectBlocks | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | | t | t := i * 2. blocks add: [ t ] ]. ^ blocks",
    ),
    immutable(
        "ADR-012 while body binding captured by a closure: the block is evaluated",
        "drain: q | out | out := OrderedCollection new. [ q isEmpty ] whileFalse: [ | e | e := q next. out add: [ e ] ]. ^ out",
    ),
    immutable(
        "ADR-012 conditional inside a loop with a captured binding: the arm is evaluated",
        "keep: q | out | out := OrderedCollection new. [ q isEmpty ] whileFalse: [ q next > 0 ifTrue: [ | e | e := q next. out add: [ e ] ] ]. ^ out",
    ),
    immutable(
        "ADR-012 ifNotNil: arm binding captured inside a loop: the arm is evaluated",
        "keepNil: q | out | out := OrderedCollection new. [ q isEmpty ] whileFalse: [ q next ifNotNil: [ :v | | t | t := v * 2. out add: [ t ] ] ]. ^ out",
    ),
    immutable(
        "ADR-012 loop body binding not captured stays inlined",
        "sumTo: n | var sum | sum := 0. 1 to: n do: [ :i | | t | t := i * i. sum := sum + t ]. ^ sum",
    ),
    immutable_doit(
        "ADR-012 doit with a binding and a cell",
        "| a var b | a := 3. b := a. b := b + 1. b",
    ),
    // ADR-021 F.1: the class-side forms. `LocalCache` is declared `local`, `DynamicCurrent`
    // `dynamic`, `OnceDefault` `once`, the class-side instance variable `localTally` `local`;
    // each shortcut case is followed by its standard form, which compiles to the same code.
    immutable(
        "ADR-021 F.1 local class variable read and store (shortcut)",
        "fillAt: k put: v LocalCache at: k put: v. LocalCache := Dictionary new. ^ LocalCache",
    ),
    standard_form(
        "ADR-021 F.1 local class variable read and store (standard form)",
        "fillAt: k put: v LocalCache value at: k put: v. LocalCache value: Dictionary new. ^ LocalCache value",
    ),
    immutable(
        "ADR-021 F.1 dynamic class variable read (shortcut)",
        "current ^ DynamicCurrent ifNil: [ 0 ]",
    ),
    standard_form(
        "ADR-021 F.1 dynamic class variable read (standard form)",
        "current ^ DynamicCurrent value ifNil: [ 0 ]",
    ),
    immutable(
        "ADR-021 F.1 once class variable read and store in value position (shortcut)",
        "default ^ OnceDefault ifNil: [ OnceDefault := self ]",
    ),
    standard_form(
        "ADR-021 F.1 once class variable read and store in value position (standard form)",
        "default ^ OnceDefault value ifNil: [ OnceDefault value: self ]",
    ),
    class_side(
        "ADR-021 F.1 local class-side instance variable (shortcut)",
        "bump localTally := (localTally ifNil: [ 0 ]) + 1. ^ localTally",
    ),
    class_side_standard_form(
        "ADR-021 F.1 local class-side instance variable (standard form)",
        "bump localTally value: (localTally value ifNil: [ 0 ]) + 1. ^ localTally value",
    ),
    class_side(
        "ADR-021 F.1 initializeDeclaredBindings binds the facilities themselves",
        "initializeDeclaredBindings LocalCache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable. DynamicCurrent := DynamicBinding default: nil. OnceDefault := WriteOnce rule: [ self new ] asSafeCallable. localTally := ProcessLocal default: nil",
    ),
    class_side(
        "ADR-021 F.1 a rule in initializeDeclaredBindings names the values (4.9.3, 4.9.4)",
        "initializeDeclaredBindings OnceDefault := WriteOnce rule: [ OnceDefault := LocalCache. DynamicCurrent ] asSafeCallable",
    ),
    // ADR-022 J row 3 (slice WS-B8.1): a literal array of Symbols as the plan argument of an
    // `under:` form is a capture-plan literal — equal plans share a slot, a repeated name merges,
    // `#()` is the empty plan, a cascade's messages are messages —, while a literal array
    // elsewhere and the private façade's keep theirs; the standard form beside it stays a send.
    immutable(
        "ADR-022 J row 3 literal plans of under: forms (shortcut)",
        "plans: r | var total var count | total := 1. count := 2. Transcript fork: [ count ] under: #(count); fork: [ total ] under: #(total). ^ { [ total ] futureUnder: #(total). Task execute: [ count ] transferTo: r under: #(count count). [ total + count ] futureUnder: #(total count). (Generator on: [ :y | y yield: total ] under: #(total)) capacity: 2. [ 7 ] futureUnder: #(). #(total) size. [ 7 ] privateSpawnUnder: #() transferTo: nil on: nil controlled: false }",
    ),
    immutable(
        "ADR-022 J row 3 literal plans of under: forms (standard form)",
        "plans: r | var total var count | total := 1. count := 2. ^ { [ total ] futureUnder: (CapturePlan snapshotting: #(total)). [ total + count ] futureUnder: #(total) asCapturePlan , #(count) }",
    ),
    immutable(
        "to:by:do: with a literal step, up, down and by a Float; a step that is no literal; a block that stays a closure",
        "steps: n by: k | var sum | sum := 0. 1 to: n by: 2 do: [ :i | sum := sum + i ]. n to: 1 by: -1 do: [ :i | | t := i | sum := sum - t ]. 0.0 to: 1.0 by: 0.25 do: [ :x | sum := sum + x ]. 1 to: n by: k do: [ :i | sum := sum + i ]. n to: 1 by: -1 do: [ :i | sum := sum + ([ i ] value: k) ]. ^ sum",
    ),
    immutable(
        "a cell that a closure keeps in every loop form",
        "keep: x | var n | n := 0. 3 to: 1 by: -1 do: [ :i | | var t | t := i. x add: [ t ] ]. [ | var t | t := n. x add: [ t ]. n < 3 ] whileTrue: [ | var u | u := n. x add: [ u ]. n := n + 1 ]. [ | var t | t := n. x add: [ t ]. n > 9 ifTrue: [ ^ x ]. n := n + 1 ] repeat",
    ),
];

fn class_context(side: Side, forms: bool) -> ClassContext {
    let form = |declared: ClassSideForm| {
        if forms {
            declared
        } else {
            ClassSideForm::Constant
        }
    };
    let mut class = match side {
        Side::Instance | Side::DoIt => {
            ClassContext::new("Point", &["x", "y"], &["Registry"], false)
        }
        Side::Class => {
            let mut class = ClassContext::new(
                "Point",
                &["instanceCount", "localTally"],
                &["Registry"],
                true,
            );
            class
                .slot_forms
                .insert("localTally".into(), form(ClassSideForm::Local));
            class
        }
    };
    class.class_variables.push(ClassVariable {
        name: "Default".into(),
        declaring_class: "ValueObject".into(),
        form: ClassSideForm::Constant,
    });
    for (name, declared) in [
        ("LocalCache", ClassSideForm::Local),
        ("DynamicCurrent", ClassSideForm::Dynamic),
        ("OnceDefault", ClassSideForm::Once),
    ] {
        class.class_variables.push(ClassVariable {
            name: name.into(),
            declaring_class: "Point".into(),
            form: form(declared),
        });
    }
    class
}

fn globals() -> GlobalNames {
    let mut globals = GlobalNames::new([
        "Array",
        "CapturePlan",
        "Dictionary",
        "DynamicBinding",
        "Generator",
        "Point",
        "ProcessLocal",
        "Task",
        "Transcript",
        "Smalltalk",
        "Object",
        "OrderedCollection",
        "WriteOnce",
    ]);
    globals.declare_primitive("basicAt", EffectCategory::ManagedReadWrite);
    globals
}

fn render() -> String {
    let globals = globals();
    let mut out = String::new();
    for case in CASES {
        let class = class_context(case.side, case.forms);
        let options = CompileOptions::with_temporaries(case.policy);
        let compiled = match case.side {
            Side::DoIt => compile_doit_source_with(case.source, &class, &globals, options),
            _ => compile_method_source_with(case.source, &class, &globals, options),
        };
        let method =
            compiled.unwrap_or_else(|e| panic!("{}: {}", case.name, e.describe(case.source)));
        out.push_str(&format!(
            "=== {}\n{}\n---\n{}\n",
            case.name,
            case.source,
            disassemble_method(&method)
        ));
    }
    out
}

#[test]
fn golden_disassembly() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/methods.txt");
    let actual = render();
    if std::env::var_os("MANYTALK_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
        println!("updated {}", path.display());
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e} (set MANYTALK_UPDATE_GOLDEN=1 to create it)",
            path.display()
        )
    });
    if expected != actual {
        let first_difference = expected
            .lines()
            .zip(actual.lines())
            .position(|(e, a)| e != a)
            .unwrap_or(expected.lines().count().min(actual.lines().count()));
        let expected_line = expected.lines().nth(first_difference).unwrap_or("<end>");
        let actual_line = actual.lines().nth(first_difference).unwrap_or("<end>");
        panic!(
            "golden disassembly differs at line {}:\n  expected: {expected_line}\n  actual:   {actual_line}\nrun with MANYTALK_UPDATE_GOLDEN=1 to accept the new output",
            first_difference + 1
        );
    }
}

#[test]
fn golden_cases_have_unique_names() {
    let mut names: Vec<&str> = CASES.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CASES.len());
}
