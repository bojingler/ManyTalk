//! Tests of the representation size: two values that are `==` have one record and one count
//! however each was built, on random graphs with sharing; the size of numbers by their bits; limits,
//! one within another; and the walk's cost and nesting.

use mt_core::{AllocationClass, Oop};

use super::*;
use crate::compare::tests::{Fx, Graphs, int};
use crate::{Integer, Number, representation_identical};

/// A set over `fx`'s classes under one limit.
fn set(fx: &Fx, nodes: usize, bytes: usize) -> Representations {
    let mut set = Representations::default();
    set.begin(Some(fx.known));
    set.open(nodes, bytes);
    set
}

/// What `value` counts on its own: its nodes and bytes.
fn size(fx: &Fx, value: Oop) -> (usize, usize) {
    let mut set = set(fx, usize::MAX, usize::MAX);
    set.add(&fx.heap, value).unwrap();
    (usize::MAX - set.nodes_left(), usize::MAX - set.bytes_left())
}

/// `leaf` below `levels` pairs of the level below with itself, each reference to a component of its
/// own that was built separately from every other as far as `copies` go.
fn built_apart(fx: &mut Fx, leaf: impl Fn(&mut Fx) -> Oop, levels: usize) -> Oop {
    let mut level = [leaf(fx), leaf(fx)];
    for _ in 0..levels {
        let [a, b] = level;
        level = [fx.value(fx.pair, &[a, b]), fx.value(fx.pair, &[b, a])];
    }
    level[0]
}

/// F-34.3-361, F-34.3-362: the same value from one component and from two.
#[test]
fn equal_values_count_alike_however_they_were_built() {
    let mut fx = Fx::new(1 << 20);
    let string = fx.known.string;
    let leaf = |fx: &mut Fx| {
        let text = fx.text(string, "leaf");
        fx.value(fx.pair, &[text, int(1000)])
    };
    let one = leaf(&mut fx);
    let shared = fx.shared(one, 64);
    let apart = built_apart(&mut fx, leaf, 64);
    assert_eq!(representation_identical(&fx.heap, shared, apart), Ok(true));
    // Two fields a level and the leaf's; the text's four bytes and the two of 1000's ten bits.
    assert_eq!(size(&fx, shared), (65 * 2, 6));
    assert_eq!(size(&fx, apart), (65 * 2, 6));
    // At a limit that is just enough and at one that is one short, both alike.
    for (nodes, bytes, answer) in [
        (130, 6, None),
        (129, 6, Some(Refusal::Nodes)),
        (130, 5, Some(Refusal::Bytes)),
    ] {
        for value in [shared, apart] {
            let mut set = set(&fx, nodes, bytes);
            let added = set.add(&fx.heap, value);
            assert_eq!(added.err(), answer, "{nodes} nodes, {bytes} bytes");
            let left = if answer.is_none() {
                (0, 0)
            } else {
                (nodes, bytes)
            };
            assert_eq!((set.nodes_left(), set.bytes_left()), left);
            assert_eq!(set.is_empty(), answer.is_some(), "a refusal leaves nothing");
        }
    }
    // Together they count once (F-34.3-363).
    let mut both = set(&fx, 130, 6);
    let first = both.add(&fx.heap, shared).unwrap().unwrap();
    let second = both.add(&fx.heap, apart).unwrap().unwrap();
    assert_eq!((first.root, second.root), (second.root, first.root));
    assert_eq!(second.first_new, both.len(), "no new record");
}

/// One record for two values exactly where they are `==`, and one size.
#[test]
fn records_are_the_classes_of_identity_on_random_graphs() {
    let (mut alike, mut different) = (0, 0);
    for seed in 0..20 {
        let mut graphs = Graphs::new(seed, seed % 3 == 2);
        for round in 0..10 {
            let length = 1 + graphs.rng.below([6, 30, 100][round % 3]);
            let nodes = graphs.graph(length);
            let root = *nodes.last().unwrap();
            let mut values = vec![root];
            for variant in 0..4 {
                let swap = graphs.rng.pick(&[0, 0, 5]);
                values.push(graphs.copy(root, variant, swap, variant == 3));
                values.push(graphs.rng.pick(&nodes));
            }
            let fx = &graphs.fx;
            let mut all = set(fx, usize::MAX, usize::MAX);
            let records: Vec<usize> = values
                .iter()
                .map(|&value| all.add(&fx.heap, value).unwrap().unwrap().root)
                .collect();
            for (i, &a) in values.iter().enumerate() {
                for (j, &b) in values.iter().enumerate().skip(i + 1) {
                    let identical = representation_identical(&fx.heap, a, b).unwrap();
                    assert_eq!(records[i] == records[j], identical, "seed {seed}, {i}, {j}");
                    if identical {
                        assert_eq!(size(fx, a), size(fx, b), "seed {seed}, {i}, {j}");
                        alike += 1;
                    } else {
                        different += 1;
                    }
                }
            }
            // The set's own collection of the addresses changes nothing.
            all.collected();
            for (&value, &record) in values.iter().zip(&records) {
                let again = all.add(&fx.heap, value).unwrap().unwrap();
                assert_eq!((again.root, again.first_new), (record, all.len()));
            }
        }
    }
    assert!(alike > 300 && different > 300, "{alike}, {different}");
}

/// F-34.3-364 to F-34.3-366: §1.4's table, in bytes.
#[test]
fn a_number_counts_its_bits() {
    let mut fx = Fx::new(1 << 20);
    let power = |bits: i64| Integer::from_i64(1).bit_shift(bits);
    let rational = |n: Integer, d: Integer| Number::rational(n, d).unwrap();
    let one = Integer::from_i64(1);
    let cases = [
        (Number::Integer(Integer::zero()), 1),
        (Number::Integer(Integer::from_i64(-1)), 1),
        (Number::Integer(Integer::from_i64(255)), 1),
        (Number::Integer(Integer::from_i64(-255)), 1),
        (Number::Integer(Integer::from_i64(256)), 9),
        (Number::Integer(Integer::from_i64(-256)), 9),
        (Number::Integer(&power(8000) - &one), 8000),
        (Number::Integer(-&(&power(8000) - &one)), 8000),
        (Number::Integer(power(8000)), 8001),
        (Number::Integer(-&power(8000)), 8001),
        // A small numerator and a large denominator, as one integer of their bits.
        (rational(one.clone(), power(7999)), 8001),
        (rational(Integer::from_i64(-3), power(7999)), 8002),
        // 1/8 with the scale 3: one bit, four bits, two bits.
        (
            Number::scaled_decimal(one.clone(), Integer::from_i64(8), 3).unwrap(),
            7,
        ),
        (
            Number::scaled_decimal(one.clone(), one.clone(), 0).unwrap(),
            3,
        ),
        (
            Number::scaled_decimal(one.clone(), power(900), 900).unwrap(),
            1 + 901 + 10,
        ),
        (Number::Float(0.0), 64),
        (Number::Float(1.5), 64),
        (Number::Float(f64::MAX), 64),
        (Number::Float(f64::NAN), 64),
    ];
    for (number, bits) in cases {
        let value = fx.number(&number);
        let bytes = usize::div_ceil(bits, 8);
        assert_eq!(size(&fx, value), (0, bytes), "{number:?}");
        assert_eq!(number_bytes(Some(&fx.known), &fx.heap, value), Some(bytes));
        // In a field: the field and the number, the number once.
        let pair = fx.value(fx.pair, &[value, value]);
        assert_eq!(size(&fx, pair), (2, bytes), "{number:?} in two fields");
    }
    let text = fx.text(fx.known.string, "text");
    for other in [text, fx.identity(), Oop::character(0x20AC).unwrap()] {
        assert_eq!(number_bytes(Some(&fx.known), &fx.heap, other), None);
    }
    assert_eq!(size(&fx, Oop::character(0x20AC).unwrap()), (0, 3), "€");
}

/// An inner limit counts what the outer one has counted before, and ends with its close.
#[test]
fn limits_nest() {
    let mut fx = Fx::new(1 << 20);
    let component = fx.shared(int(1), 3);
    let whole = fx.value(fx.pair, &[component, int(300)]);
    let other = fx.value(fx.pair, &[int(5), int(6)]);
    let mut set = set(&fx, 20, 20);
    assert!(set.position());
    set.add(&fx.heap, component).unwrap();
    assert_eq!((set.nodes_left(), set.bytes_left()), (13, 19));
    // Within seven nodes the component does not fit beside the pair around it, though the outer
    // limit has counted it.
    set.open(7, 20);
    assert_eq!(set.add(&fx.heap, whole).err(), Some(Refusal::Nodes));
    assert_eq!((set.nodes_left(), set.bytes_left()), (7, 19));
    set.add(&fx.heap, component).unwrap();
    assert!(set.position());
    assert!(!set.position(), "a spent limit admits no position");
    set.close();
    assert_eq!((set.nodes_left(), set.bytes_left()), (12, 19));
    // Within eight it does, and the outer limit counts the pair and 300 alone.
    set.open(8, 20);
    set.add(&fx.heap, whole).unwrap();
    assert_eq!((set.nodes_left(), set.bytes_left()), (0, 17));
    set.open(8, 2);
    assert_eq!(
        set.add(&fx.heap, whole).err(),
        Some(Refusal::Bytes),
        "the middle one has counted it, the inner one has not"
    );
    assert_eq!(
        set.add(&fx.heap, other).err(),
        Some(Refusal::Nodes),
        "the middle one is spent"
    );
    set.close();
    set.close();
    assert_eq!((set.nodes_left(), set.bytes_left()), (10, 17));
}

/// A mark takes back what came after it, a record made anew included.
#[test]
fn a_mark_takes_back_what_was_added() {
    let mut fx = Fx::new(1 << 20);
    let kept = fx.shared(int(1), 3);
    let dropped = fx.value(fx.pair, &[kept, int(2)]);
    let mut set = set(&fx, 20, 20);
    set.add(&fx.heap, kept).unwrap();
    let before = (set.len(), set.nodes_left(), set.bytes_left());
    let mark = set.mark();
    assert!(set.position());
    set.add(&fx.heap, dropped).unwrap();
    set.back_to(mark);
    assert_eq!((set.len(), set.nodes_left(), set.bytes_left()), before);
    let again = set.add(&fx.heap, dropped).unwrap().unwrap();
    assert_eq!(again.first_new, before.0);
    assert_eq!(
        (set.nodes_left(), set.bytes_left()),
        (before.1 - 2, before.2 - 1)
    );
}

/// Identity references are parts, not components, and are told apart by their identity; anything
/// that is no completed value counts nothing.
#[test]
fn identity_references_are_no_components() {
    let mut fx = Fx::new(1 << 20);
    let (a, b) = (fx.identity(), fx.identity());
    let string = fx.known.string;
    let pair = fx.pair;
    let [with_a, again, with_b] = [a, a, b].map(|object| {
        let text = fx.text(string, "same");
        fx.value(pair, &[object, text])
    });
    let mut set = set(&fx, 100, 100);
    let mut root = |value| set.add(&fx.heap, value).unwrap().map(|added| added.root);
    assert_eq!(root(with_a), root(again));
    assert_ne!(root(with_a), root(with_b));
    assert_eq!(root(a), None);
    assert_eq!(root(Oop::NULL), None);
    let record = root(with_a).unwrap();
    assert_eq!((set.nodes_left(), set.bytes_left()), (96, 96));
    assert_eq!(set.field(&fx.heap, record, 0), a);
    assert_eq!(fx.heap.bytes(set.field(&fx.heap, record, 1)), b"same");
    assert_eq!(
        set.with_bytes(&fx.heap, string, b"same"),
        Some(set.field(&fx.heap, record, 1))
    );
    assert_eq!(set.with_bytes(&fx.heap, string, b"other"), None);
}

/// Neither nesting nor sharing costs more than the parts, on a small stack.
#[test]
fn a_million_levels_need_no_native_stack() {
    let mut fx = Fx::new(1 << 25);
    const LEVELS: usize = 1_000_000;
    let deep = fx.nested(int(0), LEVELS, false);
    let shared = fx.shared(int(0), LEVELS);
    let small = std::thread::Builder::new().stack_size(128 << 10);
    let counted = small.spawn(move || {
        assert_eq!(size(&fx, deep).0, 2 * LEVELS);
        assert_eq!(size(&fx, shared), (2 * LEVELS, 1));
        // A limit ends the walk of a value far beyond it early: the records made are the limit's.
        let mut small = set(&fx, 1000, 1000);
        assert_eq!(small.add(&fx.heap, shared).err(), Some(Refusal::Nodes));
    });
    counted.unwrap().join().unwrap();
}

/// Working storage that cannot be had refuses the value and leaves the set as it was.
#[test]
fn working_storage_that_cannot_be_had_is_a_refusal() {
    let mut fx = Fx::new(1 << 20);
    let (first, second) = (fx.shared(int(1), 5), fx.nested(int(9), 200, true));
    let mut refusals = 0;
    for after in 0.. {
        let mut set = set(&fx, 10_000, 10_000);
        set.add(&fx.heap, first).unwrap();
        let before = (set.len(), set.nodes_left(), set.bytes_left());
        fx.heap
            .inject_allocation_failure(AllocationClass::Reporting, after);
        let added = set.add(&fx.heap, second);
        fx.heap
            .inject_allocation_failure(AllocationClass::Settlement, u64::MAX);
        match added {
            Err(refusal) => {
                assert_eq!(refusal, Refusal::Exhausted);
                assert_eq!((set.len(), set.nodes_left(), set.bytes_left()), before);
                refusals += 1;
                let again = set.add(&fx.heap, second).unwrap().unwrap();
                assert_eq!(again.first_new, before.0);
            }
            Ok(_) => break,
        }
    }
    assert!(refusals > 5, "{refusals}");
}
