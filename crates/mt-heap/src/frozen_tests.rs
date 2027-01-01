//! The frozen code region under the serial oracles (ADR-033 stage C, G.2, G.3; H.3's WS-FC4 row,
//! H.8's amendments of ADR-032 A.2 and ADR-034 E.4; slice WS-FC4, which closed WS-Z5's departure
//! 1): one image, built from the copy's test heap ([`fixture`]: sharing, cycles, wide objects,
//! weak objects of three treatments, ephemerons, a symbol table, IDs) with a `nil` of its own and
//! what the rule (G.1) freezes and what refers into and out of it, is loaded with the region formed
//! and collected three times by each method:
//!
//! - by the serial copy, `Copier` (`HeapConfig::copy_threads` 0, its load's relocation included),
//!   and by the parallel copy at 1, 4, 8 and 15 threads (or `MT_COPY_COUNTS`): the same objects
//!   and words copied, weak referents, ephemerons and Symbols cleared, roots visited (the outward
//!   list's slots among them), the graph equal up to isomorphism through the region's objects,
//!   every ID — the region's methods' among them — kept, and the same region (A.2's oracle);
//! - by the layout oracle (`crate::slide_oracle`) against `Copier`: the same survivors, counts and
//!   IDs (E.4's oracle);
//! - by the parallel compaction against the layout oracle: the active semispace word for word, the
//!   region's words (its outward slots mapped alike), the chunk table, the `IdTable`, the roots and
//!   the counts (E.4).
//!
//! Between the first and the second collection the test drops a method from its holder — a dead
//! region object, whose outward slot keeps an object only it names alive (G.6's m3) — and an
//! object that a weak slot of each treatment and an ephemeron's key name. The heap verifier runs
//! after every collection (the test builds), the region's references included (G.8).
//!
//! And the image grown until its slide is cut into shadows (ADR-034 A.4 as amended, D132): the
//! compaction against the layout oracle word for word at every thread count, the shadows' buffers
//! among the slid words (slice WS-FC4's finding: a buffer's rewrite took a reference into the
//! region for the semispace's).

use mt_core::layout::{special_objects, well_known_classes};
use mt_core::{Branch, Format, ObjectId, Oop, Tag};

use crate::compact::{
    Eager, REGION_WORDS, SHADOW_CAP, eager_here, last_slide, shadow_buffers_here, shadow_cap_here,
};
use crate::compact_tests::{Snapshot, compacting};
use crate::copy_tests::{Collection, KEPT, ORACLE, classes, config, counts, delta};
use crate::slide_tests::fixture;
use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, ImageMeta, RootSet};

/// The methods the image holds, each a `CompiledCode` object of the well-known `CompiledMethod`
/// class, so a seed of the rule.
const METHODS: usize = 48;
/// A method's slots: the header slots and three literals (`frozen::code::LITERALS_START` is 11).
const METHOD_SLOTS: usize = 14;
/// A method's header slot the rule follows to the code's inner objects (`TEMPS`).
const TEMPS: usize = 7;
/// The methods with an ID taken before the save.
const WITH_ID: std::ops::Range<usize> = 1..5;

/// The persisted roots after the fixture's five: the holder.
const HOLDER: usize = 5;
/// The holder's slots.
const AT_METHODS: usize = 0;
const AT_WEAK_ALLOCATION: usize = 1;
const AT_WEAK_APPLICATION: usize = 2;
const AT_KEPT_BY_KEY: usize = 3;
const AT_DOOMED_KEY: usize = 4;
const AT_VALUES: usize = 5;
const AT_DOOMED: usize = 6;
const HOLDER_SLOTS: usize = 7;

/// The image and what a test reads back of it: the IDs of the methods [`WITH_ID`] names.
struct Image {
    bytes: Vec<u8>,
    ids: Vec<ObjectId>,
}

/// The copy's test heap with what the region takes and what refers into and out of it, saved:
///
/// - classes for `CompiledMethod` and `Array`, their class objects in the image root's
///   well-known classes, so that the rule names them;
/// - [`METHODS`] methods in an array the holder names: each one's `CLASS` slot an outward
///   reference to its class object, its `TEMPS` an inner `Array` of tag 0 (frozen with it) that
///   names an object of the heap, its literals a read-only `Array` of tag 1 (frozen) naming another
///   object of the heap, the next method and, for method 0, an object only it names (G.6's m3
///   once method 0 is dropped);
/// - completed values naming objects of the heap (frozen; their slots outward);
/// - an allocation-weak and an application-weak object naming a method, a completed value and a
///   doomed object; an ephemeron keyed by a method, its value an object nothing else names; and
///   an ephemeron keyed by the doomed object;
/// - IDs on four methods and on the holder;
/// - a `nil` of its own, installed before all of this, so that the rule freezes it (G.1) and the
///   empty slots of what follows refer into the region, as a kernel image's do.
///
/// The fixture's Symbols are completed values, so the region holds the symbol table's Symbols.
fn image() -> Image {
    let (mut heap, mut roots, _) = fixture(1);
    let w = heap.worker();
    let c = classes(&heap);
    let nil = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 0))
        .unwrap();
    heap.set_nil(nil);
    let alloc = |heap: &mut Heap, roots: &mut RootSet, request: AllocRequest| {
        let o = heap.alloc(w, roots, request).unwrap();
        roots.push(o);
        roots.len() - 1
    };
    let method_class_object = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 4));
    let array_class_object = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 4));
    let well_known = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::pointers(c.pointers, well_known_classes::COMPILED_BLOCK + 1),
    );
    let define = |heap: &Heap, class_object: Oop, format: Format| {
        heap.classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object,
                format,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap()
    };
    let method_class = define(&heap, roots[method_class_object], Format::CompiledCode);
    let array_class = define(&heap, roots[array_class_object], Format::Pointers);
    let mut methods = Vec::new();
    let mut inner = Vec::new();
    let mut literal = Vec::new();
    for _ in 0..METHODS {
        methods.push(alloc(
            &mut heap,
            &mut roots,
            AllocRequest::new(method_class, Format::CompiledCode, METHOD_SLOTS),
        ));
        inner.push(alloc(
            &mut heap,
            &mut roots,
            AllocRequest::pointers(array_class, 2),
        ));
        literal.push(alloc(
            &mut heap,
            &mut roots,
            AllocRequest::pointers(array_class, 2).with_tag(Tag(1)),
        ));
    }
    let named: Vec<usize> = (0..3 * METHODS)
        .map(|_| alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 1)))
        .collect();
    let m3_target = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 1));
    let values: Vec<usize> = (0..8)
        .map(|_| {
            alloc(
                &mut heap,
                &mut roots,
                AllocRequest::pointers(c.pointers, 2).in_branch(Branch::Value),
            )
        })
        .collect();
    let method_array = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::pointers(c.pointers, METHODS),
    );
    let value_array = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 8));
    let weak_allocation = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.weak, Format::Weak, 3).with_tag(Tag::RUNTIME),
    );
    let weak_application = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.weak, Format::Weak, 3).with_tag(Tag(5)),
    );
    let kept_by_key = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.ephemeron, Format::Ephemeron, 2).with_tag(Tag(5)),
    );
    let doomed_key = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.ephemeron, Format::Ephemeron, 2).with_tag(Tag(5)),
    );
    let only_by_key = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 1));
    let doomed = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 1));
    let holder = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::pointers(c.pointers, HOLDER_SLOTS),
    );
    // No allocation from here on: the oops stay where they are.
    let o = |k: usize| roots[k];
    let nil = heap.nil();
    assert!(nil.is_reference(), "the image's own nil");
    let special = o(1);
    heap.set_slot(special, special_objects::WELL_KNOWN_CLASSES, o(well_known));
    for k in 0..heap.len(o(well_known)) {
        heap.set_slot(o(well_known), k, nil);
    }
    heap.set_slot(
        o(well_known),
        well_known_classes::COMPILED_METHOD,
        o(method_class_object),
    );
    heap.set_slot(
        o(well_known),
        well_known_classes::ARRAY,
        o(array_class_object),
    );
    for i in 0..METHODS {
        let m = o(methods[i]);
        for k in 0..METHOD_SLOTS {
            heap.set_slot(m, k, Oop::small_integer(k as i64).unwrap());
        }
        heap.set_slot(m, 0, o(method_class_object));
        heap.set_slot(m, TEMPS, o(inner[i]));
        heap.set_slot(o(inner[i]), 0, o(named[3 * i]));
        heap.set_slot(o(inner[i]), 1, nil);
        heap.set_slot(m, 11, o(literal[i]));
        heap.set_slot(o(literal[i]), 0, o(named[3 * i + 1]));
        heap.set_slot(o(literal[i]), 1, o(methods[(i + 1) % METHODS]));
        heap.set_slot(
            m,
            12,
            if i == 0 {
                o(m3_target)
            } else {
                o(named[3 * i + 2])
            },
        );
        heap.set_slot(m, 13, o(methods[(i + 7) % METHODS]));
        heap.set_slot(o(method_array), i, m);
    }
    heap.set_slot(o(m3_target), 0, Oop::small_integer(3).unwrap());
    for (k, &v) in values.iter().enumerate() {
        heap.set_slot(o(v), 0, o(named[5 * k]));
        heap.set_slot(o(v), 1, Oop::small_integer(k as i64).unwrap());
        heap.complete_value(o(v), 7000 + k as u32).unwrap();
        heap.set_slot(o(value_array), k, o(v));
    }
    for weak in [weak_allocation, weak_application] {
        heap.set_slot(o(weak), 0, o(methods[2]));
        heap.set_slot(o(weak), 1, o(values[1]));
        heap.set_slot(o(weak), 2, o(doomed));
    }
    heap.set_slot(o(kept_by_key), 0, o(methods[3]));
    heap.set_slot(o(kept_by_key), 1, o(only_by_key));
    heap.set_slot(o(only_by_key), 0, Oop::small_integer(9).unwrap());
    heap.set_slot(o(doomed_key), 0, o(doomed));
    heap.set_slot(o(doomed_key), 1, o(values[2]));
    heap.set_slot(o(doomed), 0, nil);
    let h = o(holder);
    heap.set_slot(h, AT_METHODS, o(method_array));
    heap.set_slot(h, AT_WEAK_ALLOCATION, o(weak_allocation));
    heap.set_slot(h, AT_WEAK_APPLICATION, o(weak_application));
    heap.set_slot(h, AT_KEPT_BY_KEY, o(kept_by_key));
    heap.set_slot(h, AT_DOOMED_KEY, o(doomed_key));
    heap.set_slot(h, AT_VALUES, o(value_array));
    heap.set_slot(h, AT_DOOMED, o(doomed));
    let ids = WITH_ID
        .map(|i| heap.object_id(w, o(methods[i])).unwrap())
        .collect();
    heap.object_id(w, h).unwrap();
    // The persisted roots: the fixture's five and the holder. The kept label's chunks committed:
    // an image holds no undecided attempt.
    roots.oops = vec![o(0), o(1), o(2), o(3), o(4), h];
    heap.commit_attempt(KEPT, None).unwrap();
    let bytes = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
    Image { bytes, ids }
}

/// The image loaded as `config` says, with the region formed.
fn load(image: &Image, config: HeapConfig) -> (Heap, RootSet) {
    let loaded = Heap::load_configured(
        &image.bytes,
        HeapConfig {
            frozen: true,
            ..config
        },
    )
    .unwrap();
    let mut roots = RootSet::new();
    roots.extend(loaded.roots.iter().copied());
    (loaded.heap, roots)
}

/// The reachable graph up to isomorphism, through the region's objects and their slots — a
/// method's among them, which `copy_tests::fingerprint` does not follow: the objects numbered by
/// their first visit in a depth-first walk from the roots, each as its format, class, branch,
/// length, H1, ID bit, contents and its slots' targets by number.
pub(crate) fn fingerprint(heap: &Heap, roots: &RootSet) -> Vec<u64> {
    let mut number = std::collections::HashMap::new();
    let mut order = Vec::new();
    let mut stack: Vec<Oop> = roots.iter().rev().copied().collect();
    while let Some(o) = stack.pop() {
        if !o.is_reference() || number.contains_key(&o.raw()) {
            continue;
        }
        number.insert(o.raw(), order.len() as u64);
        order.push(o);
        if heap.format(o).holds_oops() {
            stack.extend((0..heap.len(o)).rev().map(|i| heap.slot(o, i)));
        }
    }
    let mut out = Vec::new();
    for &o in &order {
        let format = heap.format(o);
        out.extend([
            format as u64,
            u64::from(heap.class_index(o).get()),
            heap.branch(o) as u64,
            heap.len(o) as u64,
            heap.header1(o).raw(),
            u64::from(heap.has_id(o)),
            u64::from(heap.shared.in_region(o)),
        ]);
        match format {
            f if f.holds_oops() => {
                for i in 0..heap.len(o) {
                    let v = heap.slot(o, i);
                    out.push(if v.is_reference() {
                        u64::MAX - number[&v.raw()]
                    } else {
                        v.raw()
                    });
                }
            }
            Format::Bytes => out.extend(heap.bytes(o).iter().map(|&b| u64::from(b))),
            Format::Words => out.extend((0..heap.len(o)).map(|i| heap.word(o, i))),
            _ => {}
        }
    }
    out
}

/// The region's words, every one (its outward slots hold semispace addresses).
fn region_words(heap: &Heap) -> Vec<u64> {
    let region = heap.shared.region_space();
    (0..region.top()).map(|k| region.load(k)).collect()
}

/// What one round read: the collection's counts, the roots it visited, the graph after it.
#[derive(Debug, PartialEq, Eq)]
struct Round {
    done: Collection,
    roots_visited: u64,
    graph: Vec<u64>,
}

/// Drops method 0 from its array — a dead region object, whose outward slots stay roots — and the
/// doomed object from the holder.
fn drop_method_and_doomed(heap: &mut Heap, roots: &RootSet) -> Oop {
    let holder = roots[HOLDER];
    let methods = heap.slot(holder, AT_METHODS);
    let method = heap.slot(methods, 0);
    let nil = heap.nil();
    heap.set_slot(methods, 0, nil);
    heap.set_slot(holder, AT_DOOMED, nil);
    method
}

/// Three collections of the image loaded as `config` says by `collect` (the first one before the
/// drops, [`drop_method_and_doomed`] after it), with the checks every method shares: the region
/// formed and left in place, its methods' IDs kept, the weak slots and the ephemerons as G.3 says.
fn rounds(image: &Image, config: HeapConfig, collect: fn(&mut Heap, &mut RootSet)) -> Vec<Round> {
    let (mut heap, mut roots) = load(image, config);
    let code = heap.frozen_code();
    assert!(code.formed, "the region is formed");
    assert!(heap.shared.in_region(heap.nil()), "nil is frozen (G.1)");
    // The methods, their inner objects and literals, the eight values and the Symbols the save
    // kept; the outward slots: each method's class, inner object's and literal's object and
    // literal 12, each value's slot 0.
    assert!(code.objects > 3 * METHODS + 8, "{code:?}");
    assert_eq!(code.outward_slots, 4 * METHODS + 8, "{code:?}");
    for i in 0..METHODS {
        assert!(
            heap.shared.in_region(method(&heap, &roots, i)),
            "method {i} frozen"
        );
    }
    assert!(
        !heap.shared.in_region(roots[HOLDER]),
        "the holder stays in the semispace"
    );
    let mut out = Vec::new();
    let mut dropped = None;
    for round in 0..3 {
        if round == 1 {
            dropped = Some(drop_method_and_doomed(&mut heap, &roots));
        }
        let before = heap.stats();
        collect(&mut heap, &mut roots);
        let after = heap.stats();
        let what = format!("round {}", round + 1);
        assert_eq!(
            heap.frozen_code(),
            code,
            "{what}: the region stays as the load formed it"
        );
        let w = heap.worker();
        for (i, &id) in WITH_ID.zip(&image.ids) {
            let m = method(&heap, &roots, i);
            assert!(
                heap.shared.in_region(m),
                "{what}: method {i} stays in the region"
            );
            assert_eq!(heap.object_id(w, m).unwrap(), id, "{what}: method {i}'s ID");
        }
        let nil = heap.nil();
        for at in [AT_WEAK_ALLOCATION, AT_WEAK_APPLICATION] {
            let weak = heap.slot(roots[HOLDER], at);
            assert_eq!(
                heap.slot(weak, 0),
                method(&heap, &roots, 2),
                "{what}: a frozen referent kept"
            );
            assert!(
                heap.shared.in_region(heap.slot(weak, 1)),
                "{what}: a frozen value kept"
            );
            assert_eq!(
                heap.slot(weak, 2) == nil,
                round > 0,
                "{what}: the doomed referent cleared once dropped"
            );
        }
        let kept = heap.slot(roots[HOLDER], AT_KEPT_BY_KEY);
        assert_eq!(
            heap.slot(kept, 0),
            method(&heap, &roots, 3),
            "{what}: a frozen key reached"
        );
        assert_eq!(
            heap.slot(heap.slot(kept, 1), 0),
            Oop::small_integer(9).unwrap(),
            "{what}: a frozen key's value kept"
        );
        let doomed_key = heap.slot(roots[HOLDER], AT_DOOMED_KEY);
        assert_eq!(
            heap.slot(doomed_key, 0) == nil,
            round > 0,
            "{what}: the doomed key's ephemeron cleared once dropped"
        );
        if let Some(m) = dropped {
            // G.6's m3: the dead method's outward slot still names its object, alive.
            let target = heap.slot(m, 12);
            assert!(!heap.shared.in_region(target), "{what}");
            assert_eq!(
                heap.slot(target, 0),
                Oop::small_integer(3).unwrap(),
                "{what}"
            );
        }
        out.push(Round {
            done: delta(&before, &after, heap.capacity_words()),
            roots_visited: after.last_roots,
            graph: fingerprint(&heap, &roots),
        });
    }
    out
}

/// Method `i` of the holder's array (method 0 is `nil` once dropped).
fn method(heap: &Heap, roots: &RootSet, i: usize) -> Oop {
    heap.slot(heap.slot(roots[HOLDER], AT_METHODS), i)
}

fn copy(heap: &mut Heap, roots: &mut RootSet) {
    heap.collect(&mut [roots]);
}

fn slide(heap: &mut Heap, roots: &mut RootSet) {
    heap.collect_by_slide_oracle(&mut [roots]);
}

/// ADR-032 A.2 with the region (H.3; WS-Z5's departure 1 closed): the serial copy, `Copier`, from
/// the load's relocation on, against the parallel copy at every thread count, on a heap whose load
/// formed the region — the same counts, the same roots visited (the outward list's slots
/// counted), the same graph through the region, the region left as the load formed it.
#[test]
fn the_serial_copy_copies_what_the_parallel_copy_copies_with_the_region_formed() {
    let image = image();
    let oracle = rounds(&image, config(ORACLE), copy);
    assert!(
        oracle[1].done.weak_cleared > 0,
        "the doomed referents are cleared"
    );
    assert!(
        oracle[1].done.ephemerons_cleared > 0,
        "the doomed key's ephemeron is cleared"
    );
    for threads in counts() {
        let parallel = rounds(&image, config(threads), copy);
        assert_eq!(
            parallel, oracle,
            "{threads} threads against the serial copy"
        );
    }
}

/// ADR-034 E.4 with the region (H.3): the layout oracle against `Copier` on the same image — the
/// same survivors through the region, counts and IDs, the region's objects neither marked nor
/// moved, their outward slots among the roots of the oracle's three visits.
#[test]
fn the_layout_oracle_keeps_what_the_serial_copy_keeps_with_the_region_formed() {
    let image = image();
    let copied = rounds(&image, config(ORACLE), copy);
    let slid = rounds(&image, config(1), slide);
    for (round, (s, c)) in slid.iter().zip(&copied).enumerate() {
        assert_eq!(
            s.done,
            c.done,
            "round {}: what the collections did",
            round + 1
        );
        assert!(s.graph == c.graph, "round {}: the graph differs", round + 1);
    }
}

/// ADR-034 E.4 with the region (H.3): the parallel compaction at every thread count equals the
/// layout oracle word for word on a heap whose load formed the region — the active semispace, the
/// region's words with its outward slots mapped, the chunk table, the `IdTable` (the region's
/// entries where they lie), the roots and the counts.
#[test]
fn the_compaction_equals_the_layout_oracle_word_for_word_with_the_region_formed() {
    let image = image();
    let run = |config: HeapConfig, by_oracle: bool| -> Vec<(Snapshot, Vec<u64>, u64)> {
        let (mut heap, mut roots) = load(&image, config);
        (0..3)
            .map(|round| {
                if round == 1 {
                    drop_method_and_doomed(&mut heap, &roots);
                }
                let before = heap.stats();
                if by_oracle {
                    heap.collect_by_slide_oracle(&mut [&mut roots]);
                } else {
                    heap.collect(&mut [&mut roots]);
                    assert_eq!(
                        heap.stats().compactions,
                        before.compactions + 1,
                        "it compacted"
                    );
                }
                (
                    Snapshot::of(&heap, &roots, &before),
                    region_words(&heap),
                    heap.stats().last_roots,
                )
            })
            .collect()
    };
    let oracle = run(config(1), true);
    for threads in counts() {
        let compacted = run(compacting(threads), false);
        for (round, ((snapshot, region, visited), (expected, expected_region, expected_visited))) in
            compacted.iter().zip(&oracle).enumerate()
        {
            let what = format!("{threads} threads, round {}", round + 1);
            if let Some(d) = snapshot.difference(expected) {
                panic!("{what}: {d}");
            }
            assert!(
                region == expected_region,
                "{what}: the region's words differ"
            );
            assert_eq!(visited, expected_visited, "{what}: the roots visited");
        }
    }
}

/// Resets this thread's shadow switches when a test ends, passed or not (as `shadow_tests`').
struct ShadowSwitches;

impl ShadowSwitches {
    fn set(cap: usize, buffers: usize, eager: Eager) -> ShadowSwitches {
        shadow_cap_here(cap);
        shadow_buffers_here(Some(buffers));
        eager_here(eager);
        ShadowSwitches
    }
}

impl Drop for ShadowSwitches {
    fn drop(&mut self) {
        shadow_cap_here(SHADOW_CAP);
        shadow_buffers_here(None);
        eager_here(Eager::Off);
    }
}

/// The image loaded as `config` says with the region formed, grown by a chain of objects over
/// `regions` compaction regions above a garbage object: each object's slots `nil` — a region
/// object — but its count and its link, and one in eight naming a method, so that a slide of the
/// chain moves references into the region. Answers the garbage's root index too.
fn grown(image: &Image, config: HeapConfig, regions: usize) -> (Heap, RootSet, usize) {
    let (mut heap, mut roots) = load(image, config);
    let c = classes(&heap);
    let w = heap.worker();
    let garbage = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 98))
        .unwrap();
    let at = roots.len();
    roots.push(garbage);
    let mut words = 0;
    let mut k = 0usize;
    let mut before: Option<Oop> = None;
    while words < regions * REGION_WORDS {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 30))
            .unwrap();
        heap.set_slot(o, 1, Oop::small_integer(k as i64).unwrap());
        if k.is_multiple_of(8) {
            let m = method(&heap, &roots, 1 + k % (METHODS - 1));
            heap.set_slot(o, 2, m);
        }
        if let Some(b) = before {
            heap.set_slot(b, 0, o);
        }
        before = Some(o);
        roots.push(o);
        words += 32;
        k += 1;
    }
    (heap, roots, at)
}

/// ADR-034 A.4 as amended (D132) with the region (H.3; slice WS-FC4's finding): a heap whose load
/// formed the region slides nearly whole once its garbage is dropped, cut into shadows (a cap of
/// 4, a pool of 3 buffers), and equals the layout oracle word for word — the active semispace,
/// the region's words, the chunk table, the `IdTable`, the roots, the counts — at every thread
/// count, the shadows taken in the job's order and first (so that one thread too slides shadows
/// into buffers): a shadow's buffer leaves its references into the region, `nil` among them, as
/// they are. Before the fix the rewrite of a buffer's words took them for the semispace's.
#[test]
fn a_slide_cut_into_shadows_leaves_the_references_into_the_region_as_they_are() {
    let image = image();
    let regions = 40;
    let run = |config: HeapConfig, by_oracle: bool| -> Vec<(Snapshot, Vec<u64>)> {
        let (mut heap, mut roots, garbage) = grown(&image, config, regions);
        (0..2)
            .map(|round| {
                if round == 1 {
                    roots.oops.remove(garbage);
                }
                let before = heap.stats();
                if by_oracle {
                    heap.collect_by_slide_oracle(&mut [&mut roots]);
                } else {
                    heap.collect(&mut [&mut roots]);
                }
                (Snapshot::of(&heap, &roots, &before), region_words(&heap))
            })
            .collect()
    };
    let oracle = run(config(1), true);
    let mut runs: Vec<(u32, Eager)> = counts().into_iter().map(|t| (t, Eager::Off)).collect();
    runs.extend(counts().into_iter().map(|t| (t, Eager::First)));
    for (threads, eager) in runs {
        let _switches = ShadowSwitches::set(4, 3, eager);
        let compacted = run(compacting(threads), false);
        let what = format!("{threads} threads, {eager:?}");
        let slide = last_slide().expect("a compaction ran");
        assert!(
            slide.plan.shadows > 0,
            "{what}: the slide is cut into shadows: {slide:?}"
        );
        if eager == Eager::First {
            assert!(
                slide.buffered > 0,
                "{what}: a shadow slid into a buffer: {slide:?}"
            );
        }
        for (round, ((snapshot, region), (expected, expected_region))) in
            compacted.iter().zip(&oracle).enumerate()
        {
            if let Some(d) = snapshot.difference(expected) {
                panic!("{what}, round {}: {d}", round + 1);
            }
            assert!(
                region == expected_region,
                "{what}, round {}: the region's words differ",
                round + 1
            );
        }
    }
}

/// §28.3 (slice WS-LY1): instances of a changed class that only the region's outward slots name are
/// reshaped, and those slots follow them; the region's own objects stay, and the walk finds them.
#[cfg(not(feature = "frozen-verify"))]
#[test]
fn a_changed_layout_reaches_the_instances_that_the_region_names() {
    use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
    let image = image();
    for threads in std::iter::once(ORACLE).chain(counts()) {
        let (mut heap, mut roots) = load(&image, config(threads));
        let record = ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 1,
            superclass: None,
            descriptor: None,
        };
        let class = heap.classes_mut().define(record).unwrap();
        let (a, b) = (Var::new(class, "a"), Var::new(class, "b"));
        let map = SlotMap::of(LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: vec![a.clone()],
            new: vec![b, a],
            renamed: Vec::new(),
        });
        let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
        let method = |heap: &Heap, roots: &RootSet, i: usize| {
            heap.slot(heap.slot(roots[HOLDER], AT_METHODS), i)
        };
        for i in 1..METHODS {
            let request = AllocRequest::pointers(class, 1);
            let instance = heap.alloc(heap.worker(), &mut roots, request).unwrap();
            heap.set_slot(instance, 0, Oop::small_integer(i as i64).unwrap());
            // An outward slot already (`image`), so the list has it.
            heap.set_slot(method(&heap, &roots, i), 12, instance);
        }
        let code = heap.class_index(method(&heap, &roots, 1));
        let before = region_words(&heap);
        let mut stop = heap.stop_world_clean(&mut [&mut roots]);
        let of_code = |heap: &crate::SharedHeap, o: Oop| heap.class_index(o) == code;
        let found = stop.walk_region(&of_code);
        assert_eq!(found.len(), METHODS, "the region's methods");
        assert!(found.iter().all(|&o| stop.in_region(o)));
        let walked = stop.walk(&plan, &|_, _| false);
        assert_eq!(walked.instances, [(class, METHODS as u64 - 1)]);
        let room = stop.room_for(&plan, &walked, 0).unwrap();
        let record = ClassRecord {
            instance_size: 2,
            ..record
        };
        stop.classes_mut().set(class, record).unwrap();
        stop.collect_with(&mut [&mut roots], &plan, room);
        drop(stop);
        for i in 1..METHODS {
            let instance = heap.slot(method(&heap, &roots, i), 12);
            let value = Oop::small_integer(i as i64).unwrap();
            assert_eq!(
                [heap.slot(instance, 0), heap.slot(instance, 1)],
                [heap.nil(), value]
            );
        }
        // Nothing of the region changed but the slots that name what moved.
        let after = region_words(&heap);
        let changed = before.iter().zip(&after).filter(|(b, a)| b != a);
        assert!(after.len() == before.len() && changed.count() >= METHODS - 1);
        assert!(!heap.region_code_was_replaced());
        heap.note_code_replaced(roots[HOLDER]);
        assert!(!heap.region_code_was_replaced(), "no object of the region");
        heap.note_code_replaced(method(&heap, &roots, 1));
        assert!(heap.region_code_was_replaced());
        heap.collect_code_garbage(&mut [&mut roots]);
        assert!(heap.region_code_was_replaced(), "a re-form keeps it");
        let mut stop = heap.stop_world_clean(&mut [&mut roots]);
        assert_eq!(stop.walk_region(&of_code).len(), METHODS, "after a re-form");
    }
}
