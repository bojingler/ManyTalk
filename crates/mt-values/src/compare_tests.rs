//! Tests of the walk over a value's parts (`compare`, the module): both forms, and the change from
//! the one to the other, against the recursion they replaced, on random graphs with sharing; their
//! cost by the pairs they look at and the fields they go through; 200 shared levels and a million
//! nested ones, on a thread with a small stack too; and working storage that cannot be had.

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

/// `=` and `==` as the releases to 0.9.1 computed them, by recursion, but for a memo of the pairs
/// answered, without which the larger graphs would not end.
struct Oracle<'h> {
    heap: &'h Heap,
    ctx: Ctx,
    equal: HashMap<(Oop, Oop), bool>,
    identical: HashMap<(Oop, Oop), bool>,
}

impl Oracle<'_> {
    fn identical(&mut self, a: Oop, b: Oop) -> bool {
        if a == b {
            return true;
        }
        if let Some(&answer) = self.identical.get(&(a, b)) {
            return answer;
        }
        let answer = self.identical_parts(a, b);
        self.identical.insert((a, b), answer);
        answer
    }

    fn identical_parts(&mut self, a: Oop, b: Oop) -> bool {
        let heap = self.heap;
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
            Format::Words => same_words(heap, a, b),
            _ => {
                heap.len(a) == heap.len(b)
                    && (0..heap.len(a)).all(|i| self.identical(heap.slot(a, i), heap.slot(b, i)))
            }
        }
    }

    fn equal(&mut self, a: Oop, b: Oop) -> bool {
        if a == b {
            return true;
        }
        if let Some(&answer) = self.equal.get(&(a, b)) {
            return answer;
        }
        let answer = self.equal_parts(a, b);
        self.equal.insert((a, b), answer);
        answer
    }

    fn equal_parts(&mut self, a: Oop, b: Oop) -> bool {
        let (heap, ctx) = (self.heap, self.ctx);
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
                        Format::Words => same_words(heap, a, b),
                        _ => self.equal_keys(ca, a, b),
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn equal_keys(&mut self, class: ClassIndex, a: Oop, b: Oop) -> bool {
        let heap = self.heap;
        let Some(descriptor) = heap.classes().get(class).and_then(|r| r.descriptor) else {
            return false;
        };
        let n = heap.len(a);
        if n != heap.len(b) {
            return false;
        }
        self.ctx
            .descriptor_key(heap, descriptor)
            .into_iter()
            .all(|i| i < n && self.equal(heap.slot(a, i), heap.slot(b, i)))
    }
}

fn same_words(heap: &Heap, a: Oop, b: Oop) -> bool {
    heap.len(a) == heap.len(b) && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
}

const W: WorkerId = WorkerId(0);

/// The fields of [`Fx::wide`].
const WIDE: usize = 37;

/// A heap that never collects (the tests keep plain references), with the privileged classes
/// and declared ones.
pub(crate) struct Fx {
    pub(crate) heap: Heap,
    values: Values,
    roots: RootSet,
    pub(crate) known: KnownClasses,
    /// An identity class.
    object: ClassIndex,
    /// Two fields, both in the equality key.
    pub(crate) pair: ClassIndex,
    /// As `pair`, another class and so another domain.
    twin: ClassIndex,
    /// Three fields, of which the key names the third and the first, in this order.
    pub(crate) keyed: ClassIndex,
    /// No fields.
    empty: ClassIndex,
    /// [`WIDE`] fields, of which the key names every second, from the last on.
    wide: ClassIndex,
    /// Bytes, and words.
    bytes: ClassIndex,
    words: ClassIndex,
    /// Two fields, and no declaration.
    undeclared: ClassIndex,
}

impl Fx {
    pub(crate) fn new(words: usize) -> Fx {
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
            literal_array: define(Format::Pointers, Branch::Value, 0),
            undefined_object: define(Format::Pointers, Branch::Value, 0),
            true_class: define(Format::Pointers, Branch::Value, 0),
            false_class: define(Format::Pointers, Branch::Value, 0),
        };
        let [pair, twin, keyed, empty, wide, undeclared] = [2, 2, 3, 0, WIDE as u32, 2]
            .map(|fields| define(Format::Pointers, Branch::Value, fields));
        let [bytes, words] =
            [Format::Bytes, Format::Words].map(|format| define(format, Branch::Value, 0));
        heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer: Some(known.small_integer),
            character: Some(known.character),
            small_float: Some(known.float),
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
            wide,
            bytes,
            words,
            undeclared,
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
        let names: Vec<String> = (0..WIDE).map(|i| format!("f{i}")).collect();
        let fields: Vec<&str> = names.iter().map(String::as_str).collect();
        let key: Vec<&str> = fields.iter().rev().step_by(2).copied().collect();
        fx.declare(wide, &fields, Some(&key), DeclaredDomain::Nominal);
        for class in [empty, bytes, words] {
            fx.declare(class, &[], None, DeclaredDomain::Nominal);
        }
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
    pub(crate) fn text(&mut self, class: ClassIndex, content: &str) -> Oop {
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

    pub(crate) fn number(&mut self, number: &Number) -> Oop {
        self.values
            .alloc_number(&mut self.heap, W, &mut self.roots, number)
            .unwrap()
    }

    pub(crate) fn identity(&mut self) -> Oop {
        let request = AllocRequest::pointers(self.object, 1);
        self.heap.alloc(W, &mut self.roots, request).unwrap()
    }

    /// A stand-in of the remote object with this OID and timeline (ADR-T01 D.1).
    fn stand_in(&mut self, oid: u8, timeline: u8) -> Oop {
        use mt_core::layout::stand_in::{OID, SIZE};
        let mut body = [0; SIZE];
        (body[OID], body[SIZE - 1]) = (oid, timeline);
        let request = AllocRequest::bytes(self.object, SIZE);
        let stand_in = self.heap.alloc(W, &mut self.roots, request).unwrap();
        self.heap.set_bytes(stand_in, &body);
        self.heap.seal_stand_in(stand_in, 7);
        stand_in
    }

    /// Construction storage of `class` with these fields.
    fn storage(&mut self, class: ClassIndex, fields: &[Oop]) -> Oop {
        let request = AllocRequest::pointers(class, fields.len()).in_branch(Branch::Value);
        let storage = self.heap.alloc(W, &mut self.roots, request).unwrap();
        for (i, &field) in fields.iter().enumerate() {
            self.heap.set_slot(storage, i, field);
        }
        storage
    }

    /// A completed value of `class` with these fields.
    pub(crate) fn value(&mut self, class: ClassIndex, fields: &[Oop]) -> Oop {
        let value = self.storage(class, fields);
        self.values.complete(&mut self.heap, value).unwrap();
        value
    }

    /// As [`value`](Self::value), past the checks, as only a crafted image holds one.
    fn crafted(&mut self, class: ClassIndex, fields: &[Oop]) -> Oop {
        let value = self.storage(class, fields);
        self.heap.complete_value(value, 7).unwrap();
        value
    }

    /// A completed value of `words`, or of the Floats' class, past the checks.
    pub(crate) fn word_value(&mut self, class: ClassIndex, content: &[u64]) -> Oop {
        let request = AllocRequest::words(class, content.len()).in_branch(Branch::Value);
        let value = self.heap.alloc(W, &mut self.roots, request).unwrap();
        for (i, &word) in content.iter().enumerate() {
            self.heap.set_word(value, i, word);
        }
        self.heap.complete_value(value, 7).unwrap();
        value
    }

    /// A completed value of `bytes`.
    fn byte_value(&mut self, content: &str) -> Oop {
        let request = AllocRequest::bytes(self.bytes, content.len()).in_branch(Branch::Value);
        let value = self.heap.alloc(W, &mut self.roots, request).unwrap();
        self.heap.set_bytes(value, content.as_bytes());
        self.values.complete_bytes(&mut self.heap, value).unwrap();
        value
    }

    /// `v -> v`, `levels` times, from `leaf`.
    pub(crate) fn shared(&mut self, leaf: Oop, levels: usize) -> Oop {
        (0..levels).fold(leaf, |v, _| self.value(self.pair, &[v, v]))
    }

    /// `i -> v` (`last`) or `v -> i`, `levels` times, from `leaf`.
    pub(crate) fn nested(&mut self, leaf: Oop, levels: usize, last: bool) -> Oop {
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

pub(crate) fn int(i: i64) -> Oop {
    Oop::small_integer(i).unwrap()
}

/// What a comparison did: its looks, and the fields of the pairs of which a look gave the parts.
#[derive(Default)]
struct Tally {
    looks: Cell<usize>,
    fields: Cell<usize>,
}

/// A relation that counts.
#[derive(Clone, Copy)]
struct Counted<'c, R>(R, &'c Tally);

impl<R: Relation> Relation for Counted<'_, R> {
    fn look(self, heap: &Heap, a: Oop, b: Oop) -> Look {
        let Counted(relation, tally) = self;
        tally.looks.set(tally.looks.get() + 1);
        let look = relation.look(heap, a, b);
        if let Look::Parts(parts) = &look {
            tally.fields.set(tally.fields.get() + parts.count);
        }
        look
    }
}

/// The bounded form alone, whatever the operands' size, and the looks it took.
fn bounded_alone(relation: impl Relation, heap: &Heap, a: Oop, b: Oop) -> (bool, usize) {
    let tally = Tally::default();
    let counted = Counted(relation, &tally);
    let answer = match counted.look(heap, a, b) {
        Look::Different => false,
        Look::Same { .. } => true,
        Look::Parts(parts) => bounded(counted, heap, parts).unwrap(),
    };
    (answer, tally.looks.get())
}

/// [`compare`] with other limits: the answer, and whether the quick form gave up.
fn within(
    relation: impl Relation,
    heap: &Heap,
    (a, b): (Oop, Oop),
    depth: u32,
    mut budget: usize,
) -> (bool, bool) {
    match relation.look(heap, a, b) {
        Look::Different => (false, false),
        Look::Same { .. } => (true, false),
        Look::Parts(parts) => match quick(relation, heap, parts, depth, &mut budget) {
            Some(answer) => (answer, false),
            None => (bounded(relation, heap, parts).unwrap(), true),
        },
    }
}

/// splitmix64.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        (mix64(self.0) % n as u64) as usize
    }

    pub(crate) fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Parts that the graphs take as leaves: groups of which the members are `=`, some `==`, some
/// neither, among them each kind of number (with both zeros and two NaN objects), text, bytes and
/// words, identity objects. With `crafted` also what no completed value may hold, but a crafted
/// image can: construction storage, the null word, deferred references, a value of no declared
/// class, numbers that are none, not in lowest terms or with a NaN's payload.
fn leaves(fx: &mut Fx, crafted: bool) -> Vec<Vec<Oop>> {
    let ratio = |n: i64, d: i64| Number::rational(Integer::from_i64(n), Integer::from_i64(d));
    let scaled = |n: i64, d: i64, scale| {
        Number::scaled_decimal(Integer::from_i64(n), Integer::from_i64(d), scale).unwrap()
    };
    let huge = Integer::from_f64_trunc(1e30).unwrap();
    let two_to_64 = 18_446_744_073_709_551_616.0;
    let wide = Integer::from_f64_trunc(two_to_64).unwrap();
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
    let infinite = [Number::Float(f64::INFINITY), Number::Float(f64::INFINITY)];
    let two_words = [
        Number::Integer(wide.clone()),
        Number::Float(two_to_64),
        Number::scaled_decimal(wide.clone(), Integer::from_i64(1), 7).unwrap(),
        Number::Integer(wide),
    ];
    let numbers = [&one[..], &half, &large, &zero, &nan, &infinite, &two_words];
    let mut groups = vec![vec![]; numbers.len()];
    groups[0].push(int(1));
    groups[3].push(int(0));
    for (group, numbers) in groups.iter_mut().zip(numbers) {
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
    let long = "long".repeat(300);
    groups.push(vec![fx.text(string, &long), fx.text(string, &long)]);
    groups.push(vec![fx.byte_value("ab"), fx.byte_value("ab")]);
    groups.push(vec![fx.byte_value("abc")]);
    let words = fx.words;
    for content in [&[1, 2][..], &[1, 3], &[]] {
        groups.push(vec![
            fx.word_value(words, content),
            fx.word_value(words, content),
        ]);
    }
    if !crafted {
        return groups;
    }
    let (pair, undeclared, float) = (fx.pair, fx.undeclared, fx.known.float);
    let (fraction, scaled) = (fx.known.fraction, fx.known.scaled_decimal.unwrap());
    // Each of these is `=` to itself alone.
    for _ in 0..2 {
        groups.push(vec![fx.storage(pair, &[int(1), int(2)])]);
        groups.push(vec![fx.crafted(undeclared, &[int(1), int(2)])]);
        // A scale beyond the bound: no number.
        groups.push(vec![fx.crafted(scaled, &[int(3), int(2), int(5000)])]);
    }
    groups.push(vec![Oop::NULL]);
    groups.push(vec![
        fx.word_value(float, &[0x7FF8_0000_0000_0001]),
        fx.word_value(float, &[0x7FF8_0000_0000_0001]),
        fx.word_value(float, &[0xFFF8_0000_0000_0000]),
    ]);
    // A debug build stops at a deferred reference in a slot, and at a fraction not in lowest terms.
    if !cfg!(debug_assertions) {
        for deferred in [3, 4] {
            let word = (5 << 11) | (deferred << 3) | Oop::TAG_DEFERRED;
            groups.push(vec![Oop::from_raw(word)]);
        }
        groups.push(vec![
            fx.crafted(fraction, &[int(2), int(4)]),
            fx.crafted(fraction, &[int(2), int(4)]),
            fx.crafted(scaled, &[int(2), int(4), int(1)]),
        ]);
    }
    groups
}

/// Random graphs of containers over the leaves, and copies of them.
pub(crate) struct Graphs {
    pub(crate) fx: Fx,
    pub(crate) rng: Rng,
    leaves: Vec<Vec<Oop>>,
    /// The containers are completed past the checks, so that they hold the crafted leaves.
    crafted: bool,
}

impl Graphs {
    pub(crate) fn new(seed: u64, crafted: bool) -> Graphs {
        let mut fx = Fx::new(1 << 22);
        let leaves = leaves(&mut fx, crafted);
        Graphs {
            fx,
            rng: Rng(seed),
            leaves,
            crafted,
        }
    }

    pub(crate) fn value(&mut self, class: ClassIndex, fields: &[Oop]) -> Oop {
        if self.crafted {
            self.fx.crafted(class, fields)
        } else {
            self.fx.value(class, fields)
        }
    }

    fn is_container(&self, o: Oop) -> bool {
        let fx = &self.fx;
        o.is_reference()
            && [fx.pair, fx.twin, fx.keyed, fx.wide].contains(&fx.heap.class_index(o))
            && fx.heap.is_completed(o)
    }

    /// `size` containers, each over the leaves and the last few before it; the last holds, mostly,
    /// many of the others.
    pub(crate) fn graph(&mut self, size: usize) -> Vec<Oop> {
        let fx = &self.fx;
        let classes = [(fx.pair, 2), (fx.twin, 2), (fx.keyed, 3), (fx.wide, WIDE)];
        let reach = 1 + self.rng.below(8);
        let leafy = 2 + self.rng.below(6);
        let mut nodes: Vec<Oop> = Vec::new();
        for _ in 0..size {
            let (class, width) = classes[[0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 2, 3][self.rng.below(12)]];
            let fields: Vec<Oop> = (0..width)
                .map(|_| {
                    if nodes.is_empty() || self.rng.below(leafy) == 0 {
                        let group = self.rng.below(self.leaves.len());
                        self.rng.pick(&self.leaves[group])
                    } else {
                        let recent = nodes.len().saturating_sub(reach);
                        nodes[recent + self.rng.below(nodes.len() - recent)]
                    }
                })
                .collect();
            nodes.push(self.value(class, &fields));
        }
        nodes
    }

    /// The containers below `root` and itself, each after its parts.
    fn containers(&self, root: Oop) -> Vec<Oop> {
        let mut seen = std::collections::HashSet::new();
        let mut order = Vec::new();
        let mut open = vec![(root, false)];
        while let Some((o, parts_done)) = open.pop() {
            if parts_done {
                order.push(o);
            } else if self.is_container(o) && seen.insert(o) {
                open.push((o, true));
                let heap = &self.fx.heap;
                open.extend((0..heap.len(o)).map(|i| (heap.slot(o, i), false)));
            }
        }
        order
    }

    /// A copy of `root` that shares its parts anew: of each container one to three copies, and one
    /// time in `keep` the container itself, of which each reference takes any; one leaf in `swap`
    /// exchanged for another of its group, often `=` and not `==` (0 for never, both); and, if
    /// `plant`, one field of one copy of one container exchanged for any leaf.
    pub(crate) fn copy(&mut self, root: Oop, keep: usize, swap: usize, plant: bool) -> Oop {
        let order = self.containers(root);
        let planted = plant.then(|| self.rng.below(order.len()));
        let mut copies: HashMap<Oop, Vec<Oop>> = HashMap::new();
        for (at, &of) in order.iter().enumerate() {
            let class = self.fx.heap.class_index(of);
            let width = self.fx.heap.len(of);
            let mut made = Vec::new();
            if keep != 0 && self.rng.below(keep) == 0 {
                made.push(of);
            }
            for copy in 0..1 + self.rng.below(3) {
                let mut fields: Vec<Oop> = Vec::with_capacity(width);
                for i in 0..width {
                    let field = self.fx.heap.slot(of, i);
                    fields.push(if let Some(copies) = copies.get(&field) {
                        self.rng.pick(copies)
                    } else if swap != 0 && self.rng.below(swap) == 0 {
                        let group = self.leaves.iter().find(|group| group.contains(&field));
                        self.rng.pick(group.unwrap())
                    } else {
                        field
                    });
                }
                if planted == Some(at) && copy == 0 {
                    let group = self.rng.below(self.leaves.len());
                    fields[self.rng.below(width)] = self.rng.pick(&self.leaves[group]);
                }
                made.push(self.value(class, &fields));
            }
            copies.insert(of, made);
        }
        self.rng.pick(&copies[&root])
    }

    /// Checks every way to compare `a` and `b` against the recursion, and counts the answers.
    fn check(&mut self, a: Oop, b: Oop, met: &mut Met, what: &str) {
        let (fx, rng) = (&self.fx, &mut self.rng);
        let (heap, ctx) = (&fx.heap, fx.values.ctx());
        let mut oracle = Oracle {
            heap,
            ctx,
            equal: HashMap::new(),
            identical: HashMap::new(),
        };
        let old = (oracle.equal(a, b), oracle.identical(a, b));
        *met.answers.entry(old).or_default() += 1;
        // Values of no declared class are alone in being `==` and not `=`.
        assert!(self.crafted || old != (false, true), "{what}");
        assert_eq!(fx.both(a, b), old, "{what}");
        let parts = fx.parts(a, b);
        for (a, b) in [(a, b), (b, a)] {
            let (equal, looks) = bounded_alone(Semantic(ctx), heap, a, b);
            assert_eq!(equal, old.0, "{what}: =, bounded");
            assert!(looks <= parts, "{what}: {looks} looks at {parts} parts");
            let (identical, looks) = bounded_alone(Identical, heap, a, b);
            assert_eq!(identical, old.1, "{what}: ==, bounded");
            assert!(looks <= parts, "{what}: {looks} looks at {parts} parts");
            // The limits as they are, and smaller ones.
            let smaller = (rng.below(20) as u32, rng.below(200));
            for (which, (depth, budget)) in [(QUICK_DEPTH, QUICK_BUDGET), smaller]
                .into_iter()
                .enumerate()
            {
                let limits = format!("{what}: depth {depth}, budget {budget}");
                let (equal, gave_up) = within(Semantic(ctx), heap, (a, b), depth, budget);
                assert_eq!(equal, old.0, "{limits}: =");
                *met.changes.entry((which == 0, equal, gave_up)).or_default() += 1;
                let (identical, gave_up) = within(Identical, heap, (a, b), depth, budget);
                assert_eq!(identical, old.1, "{limits}: ==");
                *met.changes
                    .entry((which == 0, identical, gave_up))
                    .or_default() += 1;
            }
            // A growth refused is an error, or falls on none, and is never another answer.
            let refused = |after: usize| {
                heap.inject_allocation_failure(AllocationClass::Application, after as u64);
            };
            refused(rng.below(8));
            assert!(
                fx.equal(a, b).unwrap_or(old.0) == old.0,
                "{what}: =, refused"
            );
            refused(rng.below(8));
            assert!(
                fx.identical(a, b).unwrap_or(old.1) == old.1,
                "{what}: ==, refused"
            );
            heap.inject_allocation_failure(AllocationClass::Settlement, u64::MAX);
        }
    }
}

/// How often the random graphs met what.
#[derive(Default)]
struct Met {
    /// By the answers of `=` and `==`.
    answers: HashMap<(bool, bool), usize>,
    /// By whether the limits were the module's own, the answer, and whether the quick form gave up.
    changes: HashMap<(bool, bool, bool), usize>,
}

#[test]
fn both_forms_answer_as_the_recursion_did_on_random_graphs() {
    let mut met = Met::default();
    for seed in 0..30 {
        let mut graphs = Graphs::new(seed, seed % 3 == 2);
        for round in 0..12 {
            let size = 1 + graphs.rng.below([6, 30, 100, 250][round % 4]);
            let nodes = graphs.graph(size);
            let root = *nodes.last().unwrap();
            for variant in 0..6 {
                let what = format!("seed {seed}, round {round}, variant {variant}");
                let keep = graphs.rng.pick(&[0, 0, 3, 10]);
                let swap = graphs.rng.pick(&[0, 2, 5]);
                let other = graphs.copy(root, keep, swap, variant % 2 == 1);
                graphs.check(root, other, &mut met, &what);
                if variant % 3 == 0 {
                    // Two copies, and two parts of one graph.
                    let third = graphs.copy(other, keep, swap, false);
                    graphs.check(other, third, &mut met, &what);
                    let (a, b) = (graphs.rng.pick(&nodes), graphs.rng.pick(&nodes));
                    graphs.check(a, b, &mut met, &what);
                }
            }
        }
    }
    // The graphs reach every answer there is, and each answer both ways, under the module's own
    // limits and under smaller ones.
    for answer in [(true, true), (true, false), (false, false)] {
        let times = met.answers.get(&answer).copied().unwrap_or(0);
        assert!(times > 400, "{answer:?}: {:?}", met.answers);
    }
    for case in 0..8 {
        let case = (case & 4 == 0, case & 2 == 0, case & 1 == 0);
        let times = met.changes.get(&case).copied().unwrap_or(0);
        assert!(times > 200, "{case:?}: {:?}", met.changes);
    }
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
    let tally = Tally::default();
    let Look::Parts(parts) = Identical.look(&fx.heap, a, b) else {
        panic!("two pairs");
    };
    let mut budget = QUICK_BUDGET;
    let counted = Counted(Identical, &tally);
    let answer = quick(counted, &fx.heap, parts, QUICK_DEPTH, &mut budget);
    assert_eq!(answer, None);
    assert_eq!(
        tally.looks.get(),
        1,
        "one comparison of the content spends the budget"
    );
}

/// Fields that are the same word in both operands need no look, but the quick form pays for going
/// through them: a wide value that many paths reach is not gone through for each.
#[test]
fn a_wide_value_is_not_gone_through_for_each_path() {
    const FIELDS: usize = 5000;
    let mut fx = Fx::new(1 << 20);
    let names: Vec<String> = (0..FIELDS).map(|i| format!("f{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let record = ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format: Format::Pointers,
        branch: Branch::Value,
        instance_size: FIELDS as u32,
        superclass: None,
        descriptor: None,
    };
    let class = fx.heap.classes_mut().define(record).unwrap();
    fx.declare(class, &names, None, DeclaredDomain::Nominal);
    let integers: Vec<Oop> = (0..FIELDS).map(|i| int(i as i64)).collect();
    let [wide, copy] = [(); 2].map(|()| fx.value(class, &integers));
    // The quick form alone: the answer, what it spent, and the fields it was given beside those of
    // the operands.
    let quick_alone = |fx: &Fx, a: Oop, b: Oop| {
        let tally = Tally::default();
        let Look::Parts(parts) = Identical.look(&fx.heap, a, b) else {
            panic!("two values with parts");
        };
        let mut budget = QUICK_BUDGET;
        let counted = Counted(Identical, &tally);
        let answer = quick(counted, &fx.heap, parts, QUICK_DEPTH, &mut budget);
        (answer, QUICK_BUDGET - budget, tally.fields.get())
    };
    let (a, b) = (fx.shared(wide, 12), fx.shared(copy, 12));
    let (answer, _, fields) = quick_alone(&fx, a, b);
    assert_eq!(answer, None);
    // The last pair given is the one it gives up over, without going through its fields.
    let most = QUICK_BUDGET * QUICK_WORDS + FIELDS;
    assert!(fields <= most, "{fields} fields, {most} at most");
    assert_eq!(fx.both(a, b), (true, true));
    let (answer, looks) = bounded_alone(Identical, &fx.heap, a, b);
    assert_eq!((answer, looks), (true, 13));
    // Flat values spend nothing for their width, and small ones one for each pair, as ever.
    assert_eq!(quick_alone(&fx, wide, copy), (Some(true), 0, 0));
    let (a, b) = (fx.nested(int(0), 10, true), fx.nested(int(0), 10, true));
    assert_eq!(quick_alone(&fx, a, b), (Some(true), 9, 18));
}

/// A comparison looks at some 1024 pairs, or 64 levels down, before it changes its form, and from
/// there on at no more pairs than there are parts.
#[test]
fn a_comparison_changes_its_form_after_1024_pairs_or_64_levels() {
    let mut fx = Fx::new(1 << 20);
    let mut looks = |levels: usize| {
        let (a, b) = (fx.shared(int(1), levels), fx.shared(int(1), levels));
        let tally = Tally::default();
        let answer = compare(Counted(Identical, &tally), &fx.heap, a, b);
        assert_eq!(answer, Ok(true));
        tally.looks.get()
    };
    // Up to ten levels each path to a pair costs a look.
    assert_eq!([1, 5, 10].map(&mut looks), [1, 31, 1023]);
    // The operands' look, 1024 paid for and the one that is not; then one for each level below.
    assert_eq!(looks(11), 1026 + 10);
    // The operands' look, 64 levels and the one below them; then the same.
    assert_eq!(looks(200), 66 + 199);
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

#[test]
fn stand_ins_are_alike_by_their_bodies_in_either_walk() {
    // ADR-T01 D.4: two stand-ins of one remote object are identical and equal, as operands and as
    // parts of values, whichever walk meets them; another OID, another timeline and a resident
    // identity object are not. The quick form takes a pair of them, the bounded one 200 shared
    // levels and a nesting past the recursion's depth.
    let mut fx = Fx::new(1 << 16);
    let one = fx.stand_in(1, 0);
    let cases = [
        (fx.stand_in(1, 0), true),
        (fx.stand_in(2, 0), false),
        (fx.stand_in(1, 1), false),
        (fx.identity(), false),
        (fx.text(fx.known.byte_array, "ab"), false),
        (int(1), false),
    ];
    for (other, alike) in cases {
        assert_eq!(fx.both(one, other), (alike, alike), "as operands");
        let (a, b) = (fx.shared(one, 1), fx.shared(other, 1));
        assert_eq!(fx.both(a, b), (alike, alike), "in a flat value");
        let (a, b) = (fx.shared(one, 200), fx.shared(other, 200));
        assert_eq!(fx.both(a, b), (alike, alike), "below shared levels");
        assert_eq!(bounded_alone(Identical, &fx.heap, a, b).0, alike);
        assert_eq!(
            bounded_alone(Semantic(fx.values.ctx()), &fx.heap, a, b).0,
            alike
        );
        for last in [false, true] {
            let levels = 2 * QUICK_DEPTH as usize;
            let (a, b) = (fx.nested(one, levels, last), fx.nested(other, levels, last));
            assert_eq!(fx.both(a, b), (alike, alike), "at the end of a nesting");
        }
    }
}
