//! Immediate Floats in the heap (ADR-001's amendment on SmallFloats): their words hold 61 bits of any
//! kind, so many of them look like the address of an object but for the tag. Whoever walks references
//! passes them by: the copy and the compaction, serial and parallel, the collections of `--low-latency`,
//! a change of a layout, an image's save and load. And the verifier finds a Float with two forms.

use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag, WorkerId, Xorshift64Star};

use crate::local::LocalConfig;
use crate::{
    AllocRequest, ClassRecord, Compaction, Heap, HeapConfig, ImageMeta, ImmediateClasses, RootSet,
};

const W0: WorkerId = WorkerId(0);

fn define(heap: &Heap, format: Format, branch: Branch, instance_size: u32) -> ClassIndex {
    heap.classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format,
            branch,
            instance_size,
            superclass: None,
            descriptor: None,
        })
        .unwrap()
}

/// The Float whose word is `word` but for the tag.
fn float_at(word: u64) -> Oop {
    let oop = Oop::from_raw(word & !Oop::TAG_MASK | Oop::TAG_SMALL_FLOAT);
    assert_eq!(
        Oop::small_float(oop.small_float_value().unwrap()),
        Some(oop)
    );
    oop
}

/// A heap of `objects` objects of four slots, every second one garbage. A survivor's slots hold the next
/// one, a Float whose word is the address of a garbage object, one whose word is a survivor's and
/// one of random bits. Answers the survivors' Floats.
fn fill(heap: &mut Heap, class: ClassIndex, objects: usize, roots: &mut RootSet) -> Vec<[Oop; 3]> {
    let mut rng = Xorshift64Star::new(0x5F10_A7ED);
    let made: Vec<Oop> = (0..objects)
        .map(|_| {
            let o = heap
                .alloc(W0, roots, AllocRequest::pointers(class, 4))
                .unwrap();
            roots.push(o);
            o
        })
        .collect();
    let survivors: Vec<Oop> = made.iter().copied().step_by(2).collect();
    let floats: Vec<[Oop; 3]> = (0..survivors.len())
        .map(|k| {
            let dead = made[2 * k + 1].raw();
            let other = survivors[(k * 7 + 3) % survivors.len()].raw();
            [float_at(dead), float_at(other), float_at(rng.next_u64())]
        })
        .collect();
    for (k, &o) in survivors.iter().enumerate() {
        if let Some(&next) = survivors.get(k + 1) {
            heap.set_slot(o, 0, next);
        }
        for (slot, &float) in floats[k].iter().enumerate() {
            heap.set_slot(o, 1 + slot, float);
        }
    }
    *roots = RootSet::new();
    roots.push(survivors[0]);
    // And as roots themselves.
    floats[0].iter().for_each(|&float| roots.push(float));
    floats
}

/// The survivors from `first` on hold what [`fill`] gave them.
fn assert_floats(heap: &Heap, first: Oop, floats: &[[Oop; 3]], what: &str) {
    let mut o = first;
    for (k, given) in floats.iter().enumerate() {
        for (slot, &float) in given.iter().enumerate() {
            assert_eq!(
                heap.slot(o, 1 + slot),
                float,
                "{what}: object {k}, slot {slot}"
            );
        }
        o = heap.slot(o, 0);
    }
}

fn config(threads: u32, compaction: Compaction) -> HeapConfig {
    HeapConfig {
        initial_words: 1 << 18,
        max_words: 1 << 22,
        copy_threads: threads,
        copy_threads_at_live_words: 0,
        compaction,
        ..HeapConfig::default()
    }
}

#[test]
fn a_collection_and_an_image_leave_every_float_as_it_is() {
    for compaction in [Compaction::Never, Compaction::Always] {
        // 0 is the serial copy.
        for threads in [0, 1, 4] {
            let what = format!("{compaction:?} at {threads}");
            let mut heap = Heap::new(config(threads, compaction));
            let class = define(&heap, Format::Pointers, Branch::Identity, 0);
            let mut roots = RootSet::new();
            let nil = AllocRequest::pointers(class, 0);
            let nil = heap.alloc(W0, &mut roots, nil).unwrap();
            heap.set_nil(nil);
            let floats = fill(&mut heap, class, 4000, &mut roots);
            for round in 0..3 {
                heap.collect(&mut [&mut roots]);
                let whole = heap.shared().verify_heap().expect(&what);
                // The survivors and nil: a Float keeps nothing alive.
                assert_eq!(whole.objects, floats.len() + 1, "{what}, round {round}");
                assert_eq!(&roots.oops[1..4], &floats[0], "{what}: the roots");
                assert_floats(&heap, roots.oops[0], &floats, &what);
            }
            // Elsewhere, so that every reference is moved.
            let image = heap.save(&mut [&mut roots], &ImageMeta::default());
            let base = heap.shared().active_space().base ^ (1 << 45);
            let loaded = Heap::load_with(&image.unwrap(), base, 1 << 22).unwrap();
            loaded.heap.shared().verify_heap().expect(&what);
            assert_eq!(&loaded.roots[1..4], &floats[0], "{what}: the loaded roots");
            assert_floats(&loaded.heap, loaded.roots[0], &floats, &what);
        }
    }
}

/// Under `--low-latency`: a domain's own collection, which moves nothing, the escape of what a global
/// store reaches, and the stop that empties space 3, by a copy and by a compaction.
#[test]
fn a_local_collection_and_its_stop_leave_every_float_as_it_is() {
    for compaction in [Compaction::Never, Compaction::Always] {
        let local = LocalConfig {
            verify: true,
            ..LocalConfig::default()
        };
        let mut heap = crate::with_local_config(local, || {
            Heap::new(HeapConfig {
                low_latency: true,
                ..config(1, compaction)
            })
        });
        let class = define(&heap, Format::Pointers, Branch::Identity, 0);
        let mut roots = RootSet::new();
        let holder = AllocRequest::pointers(class, 1);
        let holder = heap.alloc(W0, &mut roots, holder).unwrap();
        roots.push(holder);
        heap.local_attach(9);
        let made: Vec<Oop> = (0..400)
            .map(|_| heap.alloc_local(AllocRequest::pointers(class, 4)).unwrap())
            .collect();
        let survivors: Vec<Oop> = made.iter().copied().step_by(2).collect();
        let mut floats = Vec::new();
        for (k, &o) in survivors.iter().enumerate() {
            let words = [
                made[2 * k + 1].raw(),
                survivors[0].raw(),
                0x5EED << (k % 40),
            ];
            floats.push(words.map(float_at));
            for (slot, &float) in floats[k].iter().enumerate() {
                heap.set_slot_as::<crate::Engaged>(o, 1 + slot, float);
            }
            if let Some(&next) = survivors.get(k + 1) {
                heap.set_slot_as::<crate::Engaged>(o, 0, next);
            }
        }
        let collection = heap.local_collect(
            &mut |visit: &mut dyn FnMut(Oop)| {
                visit(survivors[0]);
                floats[0].iter().for_each(|&float| visit(float));
            },
            None,
        );
        assert_eq!(collection.marked_objects, survivors.len() as u64);
        assert_floats(&heap, survivors[0], &floats, "a local collection");
        // A Float that has the bits of an object made since.
        let single = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
        floats[0][1] = float_at(single.raw());
        heap.set_slot_as::<crate::Engaged>(survivors[0], 2, floats[0][1]);
        heap.set_slot_as::<crate::Engaged>(holder, 0, survivors[0]);
        let escaped = heap.local_counters().escaped_objects;
        assert_eq!(escaped, survivors.len() as u64);
        assert_eq!(heap.local_counters().violations, 0);
        heap.collect(&mut [&mut roots]);
        let whole = heap.shared().verify_heap().unwrap();
        assert_eq!(whole.objects, survivors.len() + 1, "{compaction:?}");
        let first = heap.slot(roots.oops[0], 0);
        assert_floats(&heap, first, &floats, "the stop's collection");
        heap.local_detach();
    }
}

/// §28.3: an instance gets a variable before its others.
#[test]
fn a_changed_layout_moves_every_float_as_it_is() {
    for threads in [0, 1, 4] {
        let mut heap = Heap::new(config(threads, Compaction::Never));
        let class = define(&heap, Format::Pointers, Branch::Identity, 4);
        let other = define(&heap, Format::Pointers, Branch::Identity, 0);
        let mut roots = RootSet::new();
        let nil = heap.alloc(W0, &mut roots, AllocRequest::pointers(other, 0));
        heap.set_nil(nil.unwrap());
        let floats = fill(&mut heap, class, 4000, &mut roots);
        let var = |name: &str| Var {
            declarer: class,
            name: name.into(),
        };
        let change = LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: ["a", "b", "c", "d"].map(var).to_vec(),
            new: ["first", "a", "b", "c", "d"].map(var).to_vec(),
            renamed: Vec::new(),
        };
        let plan = ReshapePlan::new(vec![SlotMap::of(change).unwrap()], 2, 0).unwrap();
        let mut stop = heap.stop_world_clean(&mut [&mut roots]);
        let walked = stop.walk(&plan, &|_, _| false);
        let room = stop.room_for(&plan, &walked, 4 << 10).unwrap();
        let mut record = stop.classes().get(class).unwrap();
        record.instance_size = 5;
        stop.classes_mut().set(class, record).unwrap();
        stop.collect_with(&mut [&mut roots], &plan, room);
        drop(stop);
        heap.shared().verify_heap().unwrap();
        let mut o = roots.oops[0];
        for (k, given) in floats.iter().enumerate() {
            let now: Vec<Oop> = (2..5).map(|slot| heap.slot(o, slot)).collect();
            assert_eq!(
                (heap.slot(o, 0), &now[..]),
                (heap.nil(), &given[..]),
                "object {k}"
            );
            o = heap.slot(o, 1);
        }
    }
}

#[test]
fn the_verifier_refuses_the_object_of_a_float_that_an_immediate_holds() {
    let mut heap = Heap::new(config(1, Compaction::Never));
    let float = define(&heap, Format::Words, Branch::Value, 0);
    let other = define(&heap, Format::Words, Branch::Value, 0);
    heap.classes_mut().set_immediates(ImmediateClasses {
        small_float: Some(float),
        ..ImmediateClasses::default()
    });
    let mut roots = RootSet::new();
    for (class, value) in [(float, f64::MAX), (float, f64::NAN), (other, 1.5)] {
        let request = AllocRequest::words(class, 1)
            .in_branch(Branch::Value)
            .with_tag(Tag(5));
        let o = heap.alloc(W0, &mut roots, request).unwrap();
        heap.set_word(o, 0, value.to_bits());
        heap.complete_value(o, 1).unwrap();
        roots.push(o);
    }
    heap.collect(&mut [&mut roots]);
    let whole = heap.shared().verify_heap().expect("one form each");
    assert_eq!(whole.objects, 3);
    let shared = std::sync::Arc::clone(heap.shared());
    let at = shared.index(roots.oops[0]) + 2;
    for (value, fits) in [(1.5, true), (-0.0, true), (5e-324, false)] {
        shared.active_space().store(at, f64::to_bits(value));
        let fault = shared.verify_heap().err().map(|fault| fault.to_string());
        assert_eq!(
            fault.is_some_and(
                |what| what.ends_with(&format!("the Float {value:?}, which is an immediate"))
            ),
            fits,
            "{value:?}"
        );
    }
}
