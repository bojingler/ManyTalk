//! The declaration of an offerable restart's parameters and the arguments that fit one (§19.12.2;
//! ADR-041 D), on the hand-built mini image: every kind against one argument of each sort, and the
//! copy of a declaration with a collection at every allocation. `nil` and the Booleans, which are
//! objects with identity there, are asked in `tests/image.rs`.

mod common;

use common::*;
use mt_core::layout::exception_escape_schema::{ANSWER_KINDS, REPRESENTATION_KINDS};
use mt_core::{Oop, Tag};
use mt_interp::declarations::{SEQUENCE_LIMIT, arguments_satisfy, declare, satisfies};
use mt_interp::{StubValues, ValueSemantics};
use mt_process::Process;

type Handle = usize;

/// An instance of `class` with `elements`: a value is completed.
fn holding(w: &mut World, class: &str, elements: &[Handle]) -> Handle {
    let fields = match class {
        "Array" | "LiteralArray" => 0,
        _ => elements.len(),
    };
    let object = w.instance(class, elements.len() - fields);
    for (index, &element) in elements.iter().enumerate() {
        let (oop, element) = (w.oop(object), w.oop(element));
        w.heap.set_slot(oop, index, element);
    }
    if class != "Array" {
        let oop = w.oop(object);
        StubValues.complete(&mut w.heap, oop).unwrap();
    }
    object
}

fn read_only(w: &mut World, elements: &[Handle]) -> Handle {
    let array = holding(w, "Array", elements);
    w.heap.set_tag(w.oop(array), Tag::VALUE);
    array
}

fn int(w: &mut World, value: i64) -> Handle {
    w.hold_oop(Oop::small_integer(value).unwrap())
}

/// `#(optional kind)`.
fn optional(w: &mut World, kind: Handle) -> Handle {
    let name = w.intern("optional");
    holding(w, "LiteralArray", &[name, kind])
}

/// `#(boundedSequence kind bound)`.
fn sequence(w: &mut World, kind: Handle, bound: i64) -> Handle {
    let (name, bound) = (w.intern("boundedSequence"), int(w, bound));
    holding(w, "LiteralArray", &[name, kind, bound])
}

fn accepts(w: &World, kind: Handle, argument: Handle) -> bool {
    let interp = w.interp.as_ref().unwrap();
    satisfies(interp, &w.heap, w.oop(kind), w.oop(argument))
}

/// A process of the finished image, whose collections run at every allocation from now on.
fn process(w: &mut World) -> Process {
    w.install(
        "Script",
        false,
        &method("Script", "run", &[], &[], vec![], &[ps(), ret()]),
    );
    let script = w.instance("Script", 0);
    w.finish();
    w.spawn(w.oop(script), "Script", "run", &[])
}

/// The checked copy of `declaration` for so many parameters.
fn copy(
    w: &mut World,
    process: &mut Process,
    declaration: Handle,
    parameters: usize,
) -> Option<Handle> {
    let declaration = w.oop(declaration);
    let interp = w.interp.as_mut().unwrap();
    let copy = declare(interp, &mut w.heap, process, declaration, parameters)
        .unwrap()
        .unwrap()?;
    Some(w.hold_oop(copy))
}

#[test]
fn each_kind_accepts_its_instances_alone() {
    let mut w = World::new();
    w.finish_with_stress(false);
    let character = w.hold_oop(Oop::character(65).unwrap());
    let [one, two] = [1, 2].map(|value| int(&mut w, value));
    let text = w.string("text");
    let symbol = w.intern("aSymbol");
    let bytes = w.byte_value("ByteArray", b"\x01\x02");
    let object = w.instance("TestObject", 0);
    let mutable = holding(&mut w, "Array", &[one]);
    let arguments = [
        ("integer", one),
        ("character", character),
        ("fraction", holding(&mut w, "Fraction", &[one, two])),
        ("string", text),
        ("symbol", symbol),
        ("bytes", bytes),
        ("value", holding(&mut w, "Pt", &[one, two])),
        ("value of an object", holding(&mut w, "Pt", &[one, object])),
        ("no text yet", w.instance("String", 3)),
        ("no value yet", w.instance("Pt", 0)),
        ("literal", holding(&mut w, "LiteralArray", &[one, two])),
        (
            "literal of a text",
            holding(&mut w, "LiteralArray", &[text]),
        ),
        ("empty literal", holding(&mut w, "LiteralArray", &[])),
        ("read-only", read_only(&mut w, &[one, two])),
        ("read-only of an object", read_only(&mut w, &[object])),
        ("object", object),
        ("mutable", mutable),
    ];
    let scalar = w.intern("scalar");
    let reference = w.intern("admissibleReference");
    let scalars = ["integer", "character", "fraction"];
    let values = [
        &scalars[..],
        &["string", "symbol", "bytes", "value", "value of an object"],
        &["literal", "literal of a text", "empty literal"],
    ]
    .concat();
    let references = ["read-only", "read-only of an object", "object", "mutable"];
    let expected: Vec<(&str, Handle, Vec<&str>)> = vec![
        ("scalar", scalar, scalars.to_vec()),
        (
            "immutableText",
            w.intern("immutableText"),
            vec!["string", "symbol"],
        ),
        ("immutableBytes", w.intern("immutableBytes"), vec!["bytes"]),
        ("completedValue", w.intern("completedValue"), values.clone()),
        ("admissibleReference", reference, references.to_vec()),
        ("optional", w.intern("optional"), values.clone()),
        (
            "boundedSequence",
            w.intern("boundedSequence"),
            vec!["literal", "literal of a text", "empty literal", "read-only"],
        ),
        (
            "optional reference",
            optional(&mut w, reference),
            references.to_vec(),
        ),
        (
            "two scalars",
            sequence(&mut w, scalar, 2),
            vec!["literal", "empty literal", "read-only"],
        ),
        (
            "one scalar",
            sequence(&mut w, scalar, 1),
            vec!["empty literal"],
        ),
        (
            "references",
            sequence(&mut w, reference, 1),
            vec!["empty literal", "read-only of an object"],
        ),
        ("no kind", w.intern("survivingReference"), vec![]),
    ];
    for (name, kind, instances) in expected {
        for (sort, argument) in arguments {
            assert_eq!(
                accepts(&w, kind, argument),
                instances.contains(&sort),
                "{sort} as {name}"
            );
        }
    }
}

#[test]
fn a_sequence_without_a_bound_has_the_encoders() {
    let mut w = World::new();
    let one = int(&mut w, 1);
    let kind = w.intern("boundedSequence");
    let [fits, exceeds] = [SEQUENCE_LIMIT, SEQUENCE_LIMIT + 1]
        .map(|len| holding(&mut w, "LiteralArray", &vec![one; len]));
    w.finish();
    assert!(accepts(&w, kind, fits));
    assert!(!accepts(&w, kind, exceeds), "an argument is never cut");
}

#[test]
fn the_kinds_of_an_answer_are_declared_and_no_other_of_a_schema() {
    let mut w = World::new();
    let parameter = w.intern("given");
    let mut names = [&ANSWER_KINDS[..], &REPRESENTATION_KINDS].concat();
    names.push("number");
    let declarations: Vec<Handle> = names
        .iter()
        .map(|name| {
            let kind = w.intern(name);
            let pair = holding(&mut w, "Association", &[parameter, kind]);
            holding(&mut w, "Array", &[pair])
        })
        .collect();
    let mut process = process(&mut w);
    for (name, declaration) in names.into_iter().zip(declarations) {
        assert_eq!(
            copy(&mut w, &mut process, declaration, 1).is_some(),
            ANSWER_KINDS.contains(&name),
            "{name}"
        );
    }
}

#[test]
fn a_declaration_is_copied_and_its_arguments_compared_by_position() {
    let mut w = World::new();
    let [count, given, scalar, text, optional] =
        ["count", "given", "scalar", "immutableText", "optional"].map(|name| w.intern(name));
    let kind = holding(&mut w, "Array", &[optional, scalar]);
    let first = holding(&mut w, "Association", &[count, kind]);
    let second = holding(&mut w, "Association", &[given, text]);
    let twice = holding(&mut w, "Association", &[count, text]);
    let declaration = holding(&mut w, "Array", &[first, second]);
    let same_names = holding(&mut w, "Array", &[first, twice]);
    let empty = holding(&mut w, "LiteralArray", &[]);
    let (one, words, nil) = (int(&mut w, 1), w.string("words"), w.nil());
    let nil = w.hold_oop(nil);
    let mut process = process(&mut w);
    let mut copy = |w: &mut World, declaration, parameters| {
        copy(w, &mut process, declaration, parameters)
    };
    assert_eq!(copy(&mut w, declaration, 1), None, "one of two");
    assert_eq!(copy(&mut w, same_names, 2), None, "one name twice");
    assert_eq!(copy(&mut w, kind, 2), None, "no Associations");
    let none = copy(&mut w, empty, 0).expect("no parameters");
    let checked = copy(&mut w, declaration, 2).expect("a declaration");
    let fits = |w: &World, declaration, arguments: &[Handle]| {
        let arguments: Vec<Oop> = arguments.iter().map(|&a| w.oop(a)).collect();
        let interp = w.interp.as_ref().unwrap();
        arguments_satisfy(interp, &w.heap, w.oop(declaration), &arguments)
    };
    assert!(fits(&w, checked, &[one, words]));
    assert!(fits(&w, checked, &[nil, words]));
    assert!(!fits(&w, checked, &[words, one]));
    assert!(!fits(&w, checked, &[one]));
    assert!(!fits(&w, checked, &[one, words, one]));
    assert!(fits(&w, none, &[]));
    assert!(!fits(&w, none, &[nil]));
    // A store into the program's Arrays does not reach the copy.
    let (kind, text) = (w.oop(kind), w.oop(text));
    w.heap.set_slot(kind, 1, text);
    assert!(fits(&w, checked, &[one, words]));
    let pair = w.heap.slot(w.oop(checked), 0);
    assert!(w.is_symbol(w.heap.slot(pair, 0), "count"));
    assert_eq!(w.class_name(w.heap.slot(pair, 1)), "LiteralArray");
}
