//! Tests of the walk over a value's parts (`compare`, the module): the bounded form against the
//! recursion it replaced, on random graphs with sharing; its cost by the pairs it looks at; 200
//! shared levels and a million nested ones, on a thread with a small stack too; and working storage
//! that cannot be had.

use std::cell::Cell;
use std::collections::HashMap;

use mt_core::no_alloc::NoAllocZone;
use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, WorkerId};
use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, ImmediateClasses, RootSet, mix64};

use super::*;
use crate::equality::{Identical, Member, Repr, Semantic};
use crate::layout::value_descriptor as vd;
use crate::numeric::numeric_equal;
use crate::{
    Ctx, Declaration, DeclaredDomain, Integer, KnownClasses, Number, PrivilegedDomain, Values,
    representation_identical,
};

/// `==` as the releases to 0.9.1 computed it: one recursion for each path to a part.
fn old_identical(heap: &Heap, a: Oop, b: Oop) -> bool {
    if a == b {
        return true;
    }
    if !(a.is_reference() && b.is_reference()) {
        return false;
    }
    let is_value = |o: Oop| heap.branch(o) == Branch::Value && heap.is_completed(o);
    if !is_value(a) || !is_value(b) || heap.class_index(a) != heap.class_index(b) {
        return false;
    }
    let format = heap.format(a);
    if format != heap.format(b) {
        return false;
    }
    match format {
        Format::Bytes => heap.bytes(a) == heap.bytes(b),
        Format::Words => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
        }
        _ => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a)).all(|i| old_identical(heap, heap.slot(a, i), heap.slot(b, i)))
        }
    }
}

/// `=` as the releases to 0.9.1 computed it.
fn old_equal(ctx: &Ctx, heap: &Heap, a: Oop, b: Oop) -> bool {
    if a == b {
        return true;
    }
    let (ma, mb) = (ctx.classify(heap, a), ctx.classify(heap, b));
    if Ctx::is_number(ma) && Ctx::is_number(mb) {
        return match (ctx.number_of(heap, a), ctx.number_of(heap, b)) {
            (Some(x), Some(y)) => numeric_equal(&x, &y),
            _ => false,
        };
    }
    match (ma, mb) {
        (
            Member::Value {
                class: ca,
                repr: ra,
                completed: true,
            },
            Member::Value {
                class: cb,
                repr: rb,
                completed: true,
            },
        ) => match (ra, rb) {
            (Repr::String, Repr::String)
            | (Repr::Symbol, Repr::Symbol)
            | (Repr::ByteArray, Repr::ByteArray) => heap.bytes(a) == heap.bytes(b),
            (Repr::Nominal(da), Repr::Nominal(db)) if da == db && ca == cb => {
                match heap.format(a) {
                    Format::Bytes => heap.bytes(a) == heap.bytes(b),
                    Format::Words => {
                        heap.len(a) == heap.len(b)
                            && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
                    }
                    _ => old_key_fields_equal(ctx, heap, ca, a, b),
                }
            }
            _ => false,
        },
        _ => false,
    }
}

fn old_key_fields_equal(ctx: &Ctx, heap: &Heap, class: ClassIndex, a: Oop, b: Oop) -> bool {
    let Some(descriptor) = heap.classes().get(class).and_then(|r| r.descriptor) else {
        return false;
    };
    let n = heap.len(a);
    if n != heap.len(b) {
        return false;
    }
    ctx.descriptor_key(heap, descriptor)
        .into_iter()
        .all(|i| i < n && old_equal(ctx, heap, heap.slot(a, i), heap.slot(b, i)))
}

const W: WorkerId = WorkerId(0);

/// A heap that never collects (the tests keep plain references), with the privileged classes
/// and four declared ones.
struct Fx {
    heap: Heap,
    values: Values,
    roots: RootSet,
    known: KnownClasses,
    /// An identity class.
    object: ClassIndex,
    /// Two fields, both in the equality key.
    pair: ClassIndex,
    /// As `pair`, another class and so another domain.
    twin: ClassIndex,
    /// Three fields, of which the key names the third and the first, in this order.
    keyed: ClassIndex,
    /// No fields.
    empty: ClassIndex,
}

impl Fx {
    fn new(words: usize) -> Fx {
        let heap = Heap::new(HeapConfig {
            initial_words: words,
            max_words: words,
            ..HeapConfig::default()
        });
        let define = |format, branch, instance_size| {
            let record = ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format,
                branch,
                instance_size,
                superclass: None,
                descriptor: None,
            };
            heap.classes_mut().define(record).unwrap()
        };
        let object = define(Format::Pointers, Branch::Identity, 1);
        let known = KnownClasses {
            value_descriptor: define(Format::Pointers, Branch::Identity, vd::SLOT_COUNT as u32),
            array: define(Format::Pointers, Branch::Identity, 0),
            symbol: define(Format::Bytes, Branch::Value, 0),
            string: define(Format::Bytes, Branch::Value, 0),
            byte_array: define(Format::Bytes, Branch::Value, 0),
            small_integer: define(Format::Pointers, Branch::Value, 0),
            large_integer: define(Format::Bytes, Branch::Value, 0),
            float: define(Format::Words, Branch::Value, 0),
            fraction: define(Format::Pointers, Branch::Value, 2),
            character: define(Format::Pointers, Branch::Value, 0),
            scaled_decimal: Some(define(Format::Pointers, Branch::Value, 3)),
        };
        let [pair, twin, keyed, empty] =
            [2, 2, 3, 0].map(|fields| define(Format::Pointers, Branch::Value, fields));
        heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer: Some(known.small_integer),
            character: Some(known.character),
            small_float: None,
        });
        let values = Values::new(&heap, known);
        let mut fx = Fx {
            heap,
            values,
            roots: RootSet::new(),
            known,
            object,
            pair,
            twin,
            keyed,
            empty,
        };
        let nil = fx.identity();
        fx.heap.set_nil(nil);
        let numeric = DeclaredDomain::Privileged(PrivilegedDomain::Numeric);
        let ratio = ["numerator", "denominator", "scale"];
        fx.declare(known.fraction, &ratio[..2], None, numeric);
        fx.declare(known.scaled_decimal.unwrap(), &ratio, None, numeric);
        fx.declare(pair, &["a", "b"], None, DeclaredDomain::Nominal);
        fx.declare(twin, &["a", "b"], None, DeclaredDomain::Nominal);
        let key = Some(&["c", "a"][..]);
        fx.declare(keyed, &["a", "b", "c"], key, DeclaredDomain::Nominal);
        fx.declare(empty, &[], None, DeclaredDomain::Nominal);
        fx
    }

    fn declare(
        &mut self,
        class: ClassIndex,
        fields: &[&str],
        key: Option<&[&str]>,
        domain: DeclaredDomain,
    ) {
        let mut symbols = |names: &[&str]| -> Vec<Oop> {
            let symbol = self.known.symbol;
            names.iter().map(|n| self.text(symbol, n)).collect()
        };
        let fields = symbols(fields);
        let key = key.map(&mut symbols);
        let declaration = Declaration {
            fields: &fields,
            equality_key: key.as_deref(),
            constraints: &[],
            domain,
        };
        self.values
            .declare_value_class(&mut self.heap, W, &mut self.roots, class, &declaration)
            .unwrap();
    }

    /// A String, Symbol or ByteArray.
    fn text(&mut self, class: ClassIndex, content: &str) -> Oop {
        self.values
            .alloc_byte_value(
                &mut self.heap,
                W,
                &mut self.roots,
                class,
                content.as_bytes(),
            )
            .unwrap()
    }

    fn number(&mut self, number: &Number) -> Oop {
        self.values
            .alloc_number(&mut self.heap, W, &mut self.roots, number)
            .unwrap()
    }

    fn identity(&mut self) -> Oop {
        let request = AllocRequest::pointers(self.object, 1);
        self.heap.alloc(W, &mut self.roots, request).unwrap()
    }

    /// A completed value of `class` with these fields.
    fn value(&mut self, class: ClassIndex, fields: &[Oop]) -> Oop {
        let request = AllocRequest::pointers(class, fields.len()).in_branch(Branch::Value);
        let value = self.heap.alloc(W, &mut self.roots, request).unwrap();
        for (i, &field) in fields.iter().enumerate() {
            self.heap.set_slot(value, i, field);
        }
        self.values.complete(&mut self.heap, value).unwrap();
        value
    }

    /// `v -> v`, `levels` times, from `leaf`.
    fn shared(&mut self, leaf: Oop, levels: usize) -> Oop {
        (0..levels).fold(leaf, |v, _| self.value(self.pair, &[v, v]))
    }

    /// `i -> v` (`last`) or `v -> i`, `levels` times, from `leaf`.
    fn nested(&mut self, leaf: Oop, levels: usize, last: bool) -> Oop {
        (0..levels).fold(leaf, |v, i| {
            let fields = if last {
                [int(i as i64), v]
            } else {
                [v, int(i as i64)]
            };
            self.value(self.pair, &fields)
        })
    }

    fn equal(&self, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted> {
        self.values.semantic_equal(&self.heap, a, b)
    }

    fn identical(&self, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted> {
        representation_identical(&self.heap, a, b)
    }

    /// `(a = b, a == b)`, asked both ways round.
    fn both(&self, a: Oop, b: Oop) -> (bool, bool) {
        let equal = self.equal(a, b).unwrap();
        assert_eq!(self.equal(b, a).unwrap(), equal, "= is symmetric");
        let identical = self.identical(a, b).unwrap();
        assert_eq!(self.identical(b, a).unwrap(), identical, "== is symmetric");
        (equal, identical)
    }

    /// The parts of `a` and `b` together, the operands included, each once: distinct words.
    fn parts(&self, a: Oop, b: Oop) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut open = vec![a, b];
        while let Some(o) = open.pop() {
            let value = |o: Oop| o.is_reference() && self.heap.branch(o) == Branch::Value;
            if seen.insert(o) && value(o) && self.heap.format(o).holds_oops() {
                open.extend((0..self.heap.len(o)).map(|i| self.heap.slot(o, i)));
            }
        }
        seen.len()
    }
}

fn int(i: i64) -> Oop {
    Oop::small_integer(i).unwrap()
}

/// A relation that counts the looks it takes.
#[derive(Clone, Copy)]
struct Counted<'c, R>(R, &'c Cell<usize>);

impl<R: Relation> Relation for Counted<'_, R> {
    fn look(self, heap: &Heap, a: Oop, b: Oop) -> Look {
        self.1.set(self.1.get() + 1);
        self.0.look(heap, a, b)
    }
}

/// The bounded form alone, whatever the operands' size, and the looks it took.
fn bounded_alone(relation: impl Relation, heap: &Heap, a: Oop, b: Oop) -> (bool, usize) {
    let looks = Cell::new(0);
    let counted = Counted(relation, &looks);
    let answer = match counted.look(heap, a, b) {
        Look::Different => false,
        Look::Same { .. } => true,
        Look::Parts(parts) => bounded(counted, heap, parts).unwrap(),
    };
    (answer, looks.get())
}

/// splitmix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        (mix64(self.0) % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Parts without parts: groups of which the members are `=`, some `==`, some neither, among them
/// each kind of number (with both zeros and two NaN objects), text, identity objects.
fn leaves(fx: &mut Fx) -> Vec<Vec<Oop>> {
    let ratio = |n: i64, d: i64| Number::rational(Integer::from_i64(n), Integer::from_i64(d));
    let scaled = |n: i64, d: i64, scale| {
        Number::scaled_decimal(Integer::from_i64(n), Integer::from_i64(d), scale).unwrap()
    };
    let huge = Integer::from_f64_trunc(1e30).unwrap();
    let one = [Number::Float(1.0), ratio(1, 1).unwrap(), scaled(1, 1, 2)];
    let half = [
        Number::Float(0.5),
        ratio(1, 2).unwrap(),
        scaled(1, 2, 1),
        scaled(1, 2, 3),
    ];
    let large = [Number::Integer(huge), Number::Float(1e30)];
    let zero = [Number::Float(0.0), Number::Float(-0.0), Number::Float(0.0)];
    let nan = [Number::Float(f64::NAN), Number::Float(f64::NAN)];
    let mut groups = vec![vec![int(1)], vec![], vec![], vec![int(0)], vec![]];
    for (group, numbers) in groups
        .iter_mut()
        .zip([&one[..], &half, &large, &zero, &nan])
    {
        for number in numbers {
            group.push(fx.number(number));
        }
    }
    let (string, symbol, bytes) = (fx.known.string, fx.known.symbol, fx.known.byte_array);
    for class in [string, symbol, bytes] {
        groups.push(vec![fx.text(class, "ab"), fx.text(class, "ab")]);
        groups.push(vec![fx.text(class, "")]);
    }
    groups.push(vec![Oop::character('a' as u32).unwrap()]);
    groups.push(vec![fx.identity()]);
    groups.push(vec![fx.identity()]);
    let empty = fx.empty;
    groups.push(vec![fx.value(empty, &[]), fx.value(empty, &[])]);
    groups
}

/// A copy of the value `of` that shares its parts anew: a part met again is, by chance, the copy
/// made of it before or another one. A leaf is now and then exchanged — for another of its group,
/// often `=` and not `==`, or, once in `strangeness` leaves, for any other.
fn reshared(
    fx: &mut Fx,
    rng: &mut Rng,
    leaves: &[Vec<Oop>],
    of: Oop,
    made: &mut HashMap<Oop, Oop>,
    strangeness: usize,
) -> Oop {
    let container =
        of.is_reference() && [fx.pair, fx.twin, fx.keyed].contains(&fx.heap.class_index(of));
    if !container {
        if rng.below(strangeness) == 0 {
            let group = rng.below(leaves.len());
            return rng.pick(&leaves[group]);
        }
        let group = leaves.iter().find(|group| group.contains(&of)).unwrap();
        return if rng.below(4) == 0 {
            rng.pick(group)
        } else {
            of
        };
    }
    if let Some(&copy) = made.get(&of)
        && rng.below(4) != 0
    {
        return copy;
    }
    let class = fx.heap.class_index(of);
    let fields: Vec<Oop> = (0..fx.heap.len(of))
        .map(|i| {
            let field = fx.heap.slot(of, i);
            reshared(fx, rng, leaves, field, made, strangeness)
        })
        .collect();
    let copy = fx.value(class, &fields);
    made.insert(of, copy);
    copy
}

#[test]
fn the_bounded_form_answers_as_the_recursion_did_on_random_graphs() {
    // The answers met: (=, ==).
    let mut met: HashMap<(bool, bool), usize> = HashMap::new();
    for seed in 0..40 {
        let mut rng = Rng(seed);
        let mut fx = Fx::new(1 << 22);
        let leaves = leaves(&mut fx);
        let flat: Vec<Oop> = leaves.iter().flatten().copied().collect();
        for round in 0..60 {
            // A graph of up to twelve containers, each over the leaves and those before it.
            let mut nodes: Vec<Oop> = Vec::new();
            for _ in 0..1 + rng.below(12) {
                let (class, fields) =
                    rng.pick(&[(fx.pair, 2), (fx.pair, 2), (fx.twin, 2), (fx.keyed, 3)]);
                let fields: Vec<Oop> = (0..fields)
                    .map(|_| {
                        if nodes.is_empty() || rng.below(3) == 0 {
                            rng.pick(&flat)
                        } else {
                            let recent = nodes.len().saturating_sub(3);
                            nodes[recent + rng.below(nodes.len() - recent)]
                        }
                    })
                    .collect();
                nodes.push(fx.value(class, &fields));
            }
            let root = *nodes.last().unwrap();
            let mut others = vec![rng.pick(&nodes), rng.pick(&flat)];
            for strangeness in [1000, 1000, 12] {
                let mut made = HashMap::new();
                let copy = reshared(&mut fx, &mut rng, &leaves, root, &mut made, strangeness);
                others.push(copy);
            }
            // Construction storage equals only itself.
            let request = AllocRequest::pointers(fx.pair, 2).in_branch(Branch::Value);
            others.push(fx.heap.alloc(W, &mut fx.roots, request).unwrap());
            for (which, other) in others.into_iter().enumerate() {
                let what = format!("seed {seed}, round {round}, operand {which}");
                let ctx = fx.values.ctx();
                let heap = &fx.heap;
                let old = (
                    old_equal(&ctx, heap, root, other),
                    old_identical(heap, root, other),
                );
                assert_eq!(fx.both(root, other), old, "{what}");
                assert_eq!(fx.both(other, other), (true, true), "{what}");
                let parts = fx.parts(root, other);
                for (a, b) in [(root, other), (other, root)] {
                    let (equal, looks) = bounded_alone(Semantic(ctx), heap, a, b);
                    assert_eq!(equal, old.0, "{what}: =");
                    assert!(looks <= parts, "{what}: {looks} looks at {parts} parts");
                    let (identical, looks) = bounded_alone(Identical, heap, a, b);
                    assert_eq!(identical, old.1, "{what}: ==");
                    assert!(looks <= parts, "{what}: {looks} looks at {parts} parts");
                }
                *met.entry(old).or_default() += 1;
            }
        }
    }
    // The graphs reach every answer there is, `==` without `=` being none.
    for answer in [(true, true), (true, false), (false, false)] {
        assert!(
            met.get(&answer).is_some_and(|&n| n > 300),
            "{answer:?}: {met:?}"
        );
    }
    assert!(!met.contains_key(&(false, true)), "{met:?}");
}

#[test]
fn two_hundred_shared_levels_are_looked_at_once_each() {
    let mut fx = Fx::new(1 << 20);
    let [one, float] = [int(1), fx.number(&Number::Float(1.0))];
    let a = fx.shared(one, 200);
    let b = fx.shared(one, 200);
    let equal_only = fx.shared(float, 200);
    let other = fx.shared(int(2), 200);
    assert_eq!(fx.both(a, b), (true, true));
    assert_eq!(fx.both(a, equal_only), (true, false));
    assert_eq!(fx.both(a, other), (false, false));
    let shorter = fx.shared(one, 199);
    assert_eq!(fx.both(a, shorter), (false, false));
    let (answer, looks) = bounded_alone(Identical, &fx.heap, a, b);
    assert_eq!((answer, looks), (true, 200));
    let (answer, looks) = bounded_alone(Semantic(fx.values.ctx()), &fx.heap, a, equal_only);
    assert_eq!((answer, looks), (true, 201), "the leaves, 1 and 1.0, once");
}

/// A pair that reaches one part of the other operand by two copies of it costs a look for each
/// copy, not one for each pair of copies: `copies` of a chain on either side, each beside each.
#[test]
fn copies_on_both_sides_cost_their_sum_not_their_product() {
    let mut fx = Fx::new(1 << 22);
    const COPIES: usize = 30;
    const LEVELS: usize = 100;
    let chains = |fx: &mut Fx| -> Vec<Oop> {
        (0..COPIES)
            .map(|_| fx.nested(int(0), LEVELS, true))
            .collect()
    };
    let (left, right) = (chains(&mut fx), chains(&mut fx));
    let (mut a, mut b) = (int(0), int(0));
    for &from_left in &left {
        for &from_right in &right {
            a = fx.value(fx.pair, &[from_left, a]);
            b = fx.value(fx.pair, &[from_right, b]);
        }
    }
    assert_eq!(fx.both(a, b), (true, true));
    let (answer, looks) = bounded_alone(Identical, &fx.heap, a, b);
    assert!(answer);
    let expected = COPIES * COPIES + (2 * COPIES - 1) * LEVELS;
    assert_eq!(
        looks,
        expected,
        "the product would be {}",
        COPIES * COPIES * LEVELS
    );
}

/// A large content that many paths reach is compared once by the bounded form, and the quick one
/// gives up over it.
#[test]
fn a_large_content_is_not_compared_for_each_path() {
    let mut fx = Fx::new(1 << 22);
    let text = "x".repeat(1 << 20);
    let string = fx.known.string;
    let operand = |fx: &mut Fx| {
        let content = fx.text(string, &text);
        (0..300).fold(int(0), |v, _| fx.value(fx.pair, &[content, v]))
    };
    let (a, b) = (operand(&mut fx), operand(&mut fx));
    assert_eq!(fx.both(a, b), (true, true));
    let (answer, looks) = bounded_alone(Identical, &fx.heap, a, b);
    assert_eq!((answer, looks), (true, 301));
    let looks = Cell::new(0);
    let Look::Parts(parts) = Identical.look(&fx.heap, a, b) else {
        panic!("two pairs");
    };
    let mut budget = QUICK_BUDGET;
    let counted = Counted(Identical, &looks);
    assert_eq!(
        quick(counted, &fx.heap, parts, QUICK_DEPTH, &mut budget),
        None
    );
    assert_eq!(
        looks.get(),
        1,
        "one comparison of the content spends the budget"
    );
}

#[test]
fn a_million_nested_levels_need_no_native_stack() {
    const LEVELS: usize = 1_000_000;
    let mut fx = Fx::new(1 << 25);
    let mut cases = Vec::new();
    for last in [true, false] {
        let a = fx.nested(int(0), LEVELS, last);
        let same = fx.nested(int(0), LEVELS, last);
        let other = fx.nested(int(1), LEVELS, last);
        cases.push((a, same, (true, true)));
        cases.push((a, other, (false, false)));
    }
    // On a thread whose whole stack is 128 KiB: a sixteenth of a worker's, a sixty-fourth of the
    // main thread's.
    let small = std::thread::Builder::new().stack_size(128 << 10);
    let compared = small.spawn(move || {
        for (a, b, answer) in cases {
            assert_eq!(fx.both(a, b), answer);
        }
    });
    compared.unwrap().join().unwrap();
}

#[test]
fn a_key_slot_the_values_lack_makes_them_different() {
    let mut fx = Fx::new(1 << 20);
    let a = fx.value(fx.pair, &[int(1), int(2)]);
    let b = fx.value(fx.pair, &[int(1), int(2)]);
    let (c, d) = (fx.shared(a, 100), fx.shared(b, 100));
    assert_eq!(fx.both(a, b), (true, true));
    // Only a crafted image holds such a key.
    let descriptor = fx.values.descriptor_of(&fx.heap, fx.pair).unwrap();
    let key = fx.heap.slot(descriptor, vd::EQUALITY_KEY);
    fx.heap.set_slot(key, 1, int(2));
    assert_eq!(fx.both(a, b), (false, true));
    let ctx = fx.values.ctx();
    assert!(!bounded_alone(Semantic(ctx), &fx.heap, c, d).0);
}

#[test]
fn small_values_need_no_working_storage() {
    let mut fx = Fx::new(1 << 20);
    let string = fx.known.string;
    let (text, copy) = (fx.text(string, "abc"), fx.text(string, "abc"));
    let mut operand = |leaf: Oop| {
        let keyed = fx.value(fx.keyed, &[leaf, int(3), leaf]);
        let nested = fx.nested(keyed, QUICK_DEPTH as usize - 1, true);
        // Seven shared levels of it: 2^7 paths to the leaf's pair, within the budget.
        (nested, fx.shared(keyed, 7))
    };
    let ((a, c), (b, d)) = (operand(text), operand(copy));
    // The debug allocator panics on any allocation inside the zone; and a failure of the first
    // request for working storage would answer an error.
    fx.heap
        .inject_allocation_failure(AllocationClass::Application, 0);
    {
        let _zone = NoAllocZone::enter();
        assert_eq!(fx.both(text, copy), (true, true));
        assert_eq!(fx.both(a, b), (true, true));
        assert_eq!(fx.both(c, d), (true, true));
        assert_eq!(fx.both(a, c), (false, false));
    }
    assert!(
        fx.heap.working_storage_fault(AllocationClass::Application),
        "no comparison asked for working storage"
    );
}

#[test]
fn working_storage_that_cannot_be_had_is_an_error_wherever_it_grows() {
    let mut fx = Fx::new(1 << 22);
    let a = fx.nested(int(0), 3000, false);
    let b = fx.nested(int(0), 3000, false);
    for relation in [Fx::equal, Fx::identical] {
        let mut failures = 0;
        loop {
            fx.heap
                .inject_allocation_failure(AllocationClass::Application, failures);
            match relation(&fx, a, b) {
                Ok(answer) => {
                    assert!(answer);
                    break;
                }
                Err(exhausted) => {
                    assert!(exhausted.requested_words() >= 2, "{exhausted}");
                    failures += 1;
                }
            }
        }
        assert!(failures > 10, "every growth fails in turn: {failures}");
        // The injection left over.
        assert!((0..100).any(|_| fx.heap.working_storage_fault(AllocationClass::Application)));
        assert_eq!(relation(&fx, a, b), Ok(true));
    }
    assert_eq!(
        ComparisonExhausted::asking(5000).to_string(),
        "the working storage of a comparison, 4096 words or more, could not be reserved"
    );
}
