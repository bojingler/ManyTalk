//! A changed class layout reaches the instances that exist (§28.3; slice WS-LY1; `crate::reshape`):
//! the copy that reshapes against what the plan says slot by slot and against the serial copy, at 1,
//! 4, 8 and 15 threads or those of `MT_COPY_COUNTS`, over seeded hierarchies and changes
//! (`mt_core::reshape::testing`); the walk; the room, to the word; the clean stop.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_core::reshape::testing::random_changes;
use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, To, Var};
use mt_core::{Branch, ClassIndex, Format, Header0, Oop, Tag, WorkerId, Xorshift64Star};

use crate::copy_tests::{
    DISCARDED, KEPT, ORACLE, assert_partition, assert_walkable, config, counts, delta,
};
use crate::{
    AllocRequest, ClassRecord, Compaction, Heap, HeapConfig, Limit, RootSet, Roots, Short, Trigger,
    Visit, WorldStop, open_plan,
};

fn record(format: Format, instance_size: u32) -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format,
        branch: Branch::Identity,
        instance_size,
        superclass: None,
        descriptor: None,
    }
}

/// A new object as `request` says, kept among `roots`.
fn keep(heap: &mut Heap, roots: &mut RootSet, request: AllocRequest) -> Oop {
    let object = heap.alloc(heap.worker(), roots, request).unwrap();
    roots.push(object);
    object
}

/// Classes of a heap and a change of their layouts.
struct Change {
    formats: Vec<Format>,
    maps: Vec<SlotMap>,
    plan: ReshapePlan,
}

/// A seeded hierarchy defined in the empty class table of `heap`, and a change of it. Some classes
/// are weak; some are ephemerons, where the change leaves the first variable the first.
fn define(heap: &Heap, rng: &mut Xorshift64Star, classes: usize) -> Change {
    let (mut formats, mut maps) = (Vec::new(), Vec::new());
    for change in random_changes(rng, classes) {
        let ephemeron = LayoutChange {
            ephemeron: true,
            ..change.clone()
        };
        let (format, map) = match (rng.next_below(6), SlotMap::of(ephemeron)) {
            (0, Ok(map)) if map.old_named() > 0 => (Format::Ephemeron, map),
            (1, _) => (Format::Weak, SlotMap::of(change).unwrap()),
            _ => (Format::Pointers, SlotMap::of(change).unwrap()),
        };
        let index = heap.classes_mut().define(record(format, map.old_named()));
        assert_eq!(index, Ok(map.class()));
        formats.push(format);
        maps.push(map);
    }
    let plan = ReshapePlan::new(maps.clone(), classes, 0).unwrap();
    Change {
        formats,
        maps,
        plan,
    }
}

/// The class records as the plan leaves them: what its asker stores before the collection.
fn store_records(heap: &Heap, plan: &ReshapePlan) {
    for map in plan.maps() {
        let mut record = heap.classes().get(map.class()).unwrap();
        record.instance_size = map.new_named();
        heap.classes_mut().set(map.class(), record).unwrap();
    }
}

/// One change as its asker makes it: what the walk found, and how the collection went.
fn carry_out(heap: &mut Heap, roots: &mut RootSet, plan: &ReshapePlan) -> Result<(), Short> {
    let mut stop = heap.stop_world_clean(&mut [&mut *roots]);
    let walked = stop.walk(plan, &|_, _| false);
    let room = stop.room_for(plan, &walked, BESIDE)?;
    store_records(&stop, plan);
    stop.collect_with(&mut [&mut *roots], plan, room);
    Ok(())
}

/// Objects of every class of `change`, with indexed slots or none, a few past a thread's chunk and
/// past the serial one; resized ones; weak ones and ephemerons of three treatments; stand-ins;
/// IDs; objects of a label kept and of one discarded; and garbage. Answers the instances by class
/// and the words of all objects.
fn build(
    heap: &mut Heap,
    change: &Change,
    rng: &mut Xorshift64Star,
    objects: usize,
) -> (RootSet, BTreeMap<u32, u64>) {
    let w = heap.worker();
    let mut roots = RootSet::new();
    let mut all: Vec<Oop> = Vec::new();
    let mut instances = BTreeMap::new();
    // A `nil` of its own, which moves: an added slot holds it.
    let class = heap.classes_mut().define(record(Format::Pointers, 0));
    let nil = AllocRequest::pointers(class.unwrap(), 0);
    let nil = heap.alloc(w, &mut roots, nil).unwrap();
    heap.set_nil(nil);
    for k in 0..objects {
        if k == objects / 3 {
            heap.begin_attempt(w, KEPT);
        }
        if k == objects / 2 {
            heap.end_attempt(w, KEPT).unwrap();
            heap.begin_attempt(w, DISCARDED);
        }
        if k == objects / 2 + objects / 20 {
            heap.end_attempt(w, DISCARDED).unwrap();
        }
        let of = rng.next_below(change.maps.len() as u64) as usize;
        let (class, format) = (change.maps[of].class(), change.formats[of]);
        if rng.next_below(40) == 0 {
            let size = mt_core::layout::stand_in::SIZE;
            let request = AllocRequest::bytes(class, size).with_tag(Tag::VALUE);
            let stand_in = heap.alloc(w, &mut roots, request).unwrap();
            (0..size).for_each(|i| heap.set_byte(stand_in, i, rng.next_u32() as u8));
            heap.seal_stand_in(stand_in, rng.next_u32());
            roots.push(stand_in);
            all.push(stand_in);
            continue;
        }
        let indexed = match rng.next_below(12) {
            0..=6 => 0,
            7..=10 => rng.next_below(20) as usize,
            _ if k % 997 == 0 => 70_000,
            _ if k % 101 == 0 => 5_000,
            _ => 300,
        };
        let len = change.maps[of].old_named() as usize + indexed;
        let tag = match format {
            Format::Pointers => Tag(5),
            _ => Tag([0, 5, 2][rng.next_below(3) as usize]),
        };
        let request = AllocRequest::new(class, format, len).with_tag(tag);
        let o = heap.alloc(w, &mut roots, request).unwrap();
        roots.push(o);
        all.push(o);
        *instances.entry(class.get()).or_insert(0) += 1;
    }
    // No allocation from here on: the oops stay where they are.
    for &o in &all {
        if !heap.format(o).holds_oops() {
            continue;
        }
        for i in 0..heap.len(o) {
            let v = match rng.next_below(8) {
                0 => Oop::small_integer(i64::from(rng.next_u32())).unwrap(),
                1 => heap.nil(),
                2 => all[rng.next_below(64.min(all.len() as u64)) as usize],
                _ => all[rng.next_below(all.len() as u64) as usize],
            };
            heap.set_slot(o, i, v);
        }
        let named = heap
            .classes()
            .get(heap.class_index(o))
            .unwrap()
            .instance_size as usize;
        if heap.format(o) == Format::Pointers && heap.len(o) > named && rng.next_below(3) == 0 {
            let room = (heap.len(o) - named) as u64;
            let len = named + rng.next_below(room) as usize;
            heap.set_logical_len(o, len, heap.nil());
        }
    }
    heap.discard_attempt(DISCARDED).unwrap();
    let kept: Vec<Oop> = all.iter().step_by(10).copied().collect();
    roots.clear();
    roots.extend(kept);
    for o in roots.iter().step_by(7) {
        // None for what the discarded label holds.
        let discarded = heap.chunks().iter().any(|c| {
            let at = ((o.raw() - heap.base()) >> 3) as usize;
            c.discarded && c.start <= at && at < c.end
        });
        if !discarded {
            heap.object_id(w, *o).unwrap();
        }
    }
    (roots, instances)
}

/// The reachable graph up to isomorphism, in the order of a walk over each object's slots as they
/// are **once `plan` is carried out**: under a plan what the change has to make of the heap, without
/// one what the heap is. Each object as its class, branch, H1 and ID, its logical length and its
/// slots below it, the slots of a dropped tail but the last, and how long that tail is.
fn graph(heap: &Heap, roots: &RootSet, plan: Option<&ReshapePlan>) -> Vec<u64> {
    let slots = |o: Oop| -> (usize, Vec<Oop>) {
        let old: Vec<Oop> = (0..heap.len(o)).map(|i| heap.slot(o, i)).collect();
        let logical = heap.logical_len(o);
        let Some(map) = plan.and_then(|plan| plan.map(heap.class_index(o))) else {
            return (logical, old);
        };
        // Slot by slot, by where the map says each went.
        let (was, is) = (map.old_named() as usize, map.new_named() as usize);
        let mut new = vec![heap.nil(); old.len() - was + is];
        for (i, v) in old.iter().enumerate() {
            if i >= was {
                new[i - was + is] = *v;
            } else if let To::At(to) = map.named(i as u32) {
                new[to as usize] = *v;
            }
        }
        (logical - was + is, new)
    };
    let mut number: HashMap<u64, u64> = HashMap::new();
    let mut order = Vec::new();
    let mut stack: Vec<Oop> = roots.iter().rev().copied().collect();
    while let Some(o) = stack.pop() {
        if !o.is_reference() || number.contains_key(&o.raw()) {
            continue;
        }
        number.insert(o.raw(), order.len() as u64);
        order.push(o);
        if heap.format(o).holds_oops() {
            stack.extend(slots(o).1.into_iter().rev());
        }
    }
    let mut out = Vec::new();
    for &o in &order {
        out.extend([
            heap.format(o) as u64,
            u64::from(heap.class_index(o).get()),
            heap.branch(o) as u64,
            heap.header1(o).raw(),
            u64::from(heap.has_id(o)),
            u64::from(heap.header0(o).remote()),
        ]);
        if !heap.format(o).holds_oops() {
            out.extend(heap.bytes(o).iter().map(|&b| u64::from(b)));
            continue;
        }
        let (logical, slots) = slots(o);
        out.extend([logical as u64, slots.len() as u64]);
        let told = if logical < slots.len() {
            slots.len() - 1
        } else {
            slots.len()
        };
        out.extend(slots[..told].iter().map(|v| {
            if v.is_reference() {
                u64::MAX - number[&v.raw()]
            } else {
                v.raw()
            }
        }));
    }
    out
}

/// The IDs of the roots that have one.
fn ids(heap: &mut Heap, roots: &RootSet) -> Vec<Option<mt_core::ObjectId>> {
    let w = heap.worker();
    roots
        .iter()
        .map(|&o| (o.is_reference() && heap.has_id(o)).then(|| heap.object_id(w, o).unwrap()))
        .collect()
}

fn heap_with(threads: u32, seed: u64, classes: usize, objects: usize) -> (Heap, Change, RootSet) {
    let mut heap = Heap::new(config(threads));
    let mut rng = Xorshift64Star::new(seed);
    let change = define(&heap, &mut rng, classes);
    let (roots, _) = build(&mut heap, &change, &mut rng, objects);
    (heap, change, roots)
}

/// What becomes of the instances is what the plan says slot by slot, and everything else stays:
/// over a heap that a collection has just left, so that nothing weak is cleared on the way.
#[test]
fn the_instances_get_the_shape_that_the_plan_says() {
    let (mut reshaped, mut resized, mut long) = (0, 0, 0);
    for seed in 0..12 {
        for threads in std::iter::once(ORACLE).chain(counts()) {
            let what = format!("seed {seed}, {threads} threads");
            let (mut heap, change, mut roots) = heap_with(threads, seed, 40, 4_000);
            heap.collect(&mut [&mut roots]);
            let ids_before = ids(&mut heap, &roots);
            let expected = graph(&heap, &roots, Some(&change.plan));
            let before = heap.stats();
            carry_out(&mut heap, &mut roots, &change.plan).unwrap();
            assert!(graph(&heap, &roots, None) == expected, "{what}");
            assert_eq!(ids(&mut heap, &roots), ids_before, "{what}");
            assert_partition(&heap, &what);
            assert_walkable(&heap, &what);
            let after = heap.stats();
            assert_eq!(after.collections, before.collections + 1);
            assert_eq!(after.weak_refs_cleared, before.weak_refs_cleared);
            let by = heap.collection_counts().by_trigger;
            assert_eq!(by[Trigger::Reshape as usize], 1);
            assert_eq!(by.iter().sum::<u64>(), after.collections);
            // The heap goes on: another collection, by either method, keeps it as it is.
            heap.collect(&mut [&mut roots]);
            heap.collect_compacting(&mut [&mut roots]);
            assert!(graph(&heap, &roots, None) == expected, "{what}, afterwards");
            reshaped += change.plan.maps().iter().filter(|m| m.reshapes()).count();
            let kept = roots.iter().filter(|o| o.is_reference());
            for &o in kept.filter(|&&o| heap.format(o).holds_oops()) {
                resized += usize::from(heap.header0(o).resized());
                long += usize::from(heap.len(o) > 4_096);
            }
        }
    }
    // The heaps had what the test is about.
    assert!(
        reshaped > 300 && resized > 1_000 && long > 20,
        "{reshaped} {resized} {long}"
    );
}

/// The copy that reshapes clears what an ordinary one clears, and the parallel copy does what the
/// serial one does: over a heap with garbage, a kept and a discarded label, and referents that
/// nothing else names.
#[test]
fn the_reshaping_copy_copies_what_the_oracle_copies_at_every_thread_count() {
    for seed in 100..106 {
        let run = |threads: u32| {
            let (mut heap, change, mut roots) = heap_with(threads, seed, 30, 20_000);
            let before = heap.stats();
            carry_out(&mut heap, &mut roots, &change.plan).unwrap();
            let done = delta(&before, &heap.stats(), 0);
            let label: usize = (heap.chunks().iter())
                .filter(|c| c.attempt == Some(KEPT))
                .map(|c| c.top - c.start)
                .sum();
            assert_walkable(&heap, &format!("seed {seed}, {threads} threads"));
            (done, label, graph(&heap, &roots, None))
        };
        let (done, label, expected) = run(ORACLE);
        assert!(done.weak_cleared > 0 && done.ephemerons_cleared > 0 && done.discarded_cleared > 0);
        assert!(label > 0, "the kept label holds objects");
        for threads in counts() {
            let (mine, words, graph) = run(threads);
            assert_eq!((mine, words), (done.clone(), label), "{threads} threads");
            assert!(
                graph == expected,
                "seed {seed}: the graph at {threads} threads"
            );
        }
    }
}

/// Two changes one after the other, the second the first's reverse: what the first kept is where
/// it was, what it removed is `nil`.
#[test]
fn a_second_change_finds_the_instances_of_the_first() {
    for threads in counts() {
        let (mut heap, change, mut roots) = heap_with(threads, 7, 40, 5_000);
        heap.collect(&mut [&mut roots]);
        carry_out(&mut heap, &mut roots, &change.plan).unwrap();
        let back = change.plan.maps().iter().map(|map| {
            let pairs = (0..map.old_named()).filter_map(|old| match map.named(old) {
                To::At(new) => {
                    let (was, is) = (&map.old_vars()[old as usize], &map.new_vars()[new as usize]);
                    Some((is.clone(), was.clone()))
                }
                To::Gone => None,
            });
            SlotMap::of(LayoutChange {
                class: map.class(),
                superclass: map.superclass(),
                ephemeron: change.formats[map.class().get() as usize] == Format::Ephemeron,
                old: map.new_vars().to_vec(),
                new: map.old_vars().to_vec(),
                renamed: pairs.collect(),
            })
            .unwrap()
        });
        let back = ReshapePlan::new(back.collect(), 40, 0).unwrap();
        let expected = graph(&heap, &roots, Some(&back));
        carry_out(&mut heap, &mut roots, &back).unwrap();
        assert!(graph(&heap, &roots, None) == expected, "{threads} threads");
    }
}

/// A class of `old` variables whose instances get `new`, the first ones kept.
fn plan_of(heap: &Heap, old: usize, new: usize) -> (ClassIndex, ReshapePlan) {
    let class = heap
        .classes_mut()
        .define(record(Format::Pointers, old as u32))
        .unwrap();
    let layout = |n: usize| (0..n).map(|k| Var::new(class, format!("v{k}"))).collect();
    let map = SlotMap::of(LayoutChange {
        class,
        superclass: None,
        ephemeron: false,
        old: layout(old),
        new: layout(new),
        renamed: Vec::new(),
    });
    let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
    (class, plan)
}

/// An instance whose slots stop fitting the header's count, and one whose slots fit it again.
#[test]
fn a_length_moves_into_its_own_word_and_back() {
    let most = Header0::MAX_SIZE as usize;
    for (old, new, len) in [(0, 1, most), (1, 0, most + 1)] {
        for threads in [ORACLE, 1, 4] {
            let mut heap = Heap::new(HeapConfig {
                initial_words: 64 << 20,
                max_words: 64 << 20,
                ..config(threads)
            });
            let (class, plan) = plan_of(&heap, old, new);
            let (w, mut roots) = (heap.worker(), RootSet::new());
            let request = AllocRequest::pointers(class, len);
            let o = heap.alloc(w, &mut roots, request).unwrap();
            let (first, last) = (
                Oop::small_integer(1).unwrap(),
                Oop::small_integer(2).unwrap(),
            );
            heap.set_slot(o, old, first);
            heap.set_slot(o, len - 1, last);
            roots.push(o);
            carry_out(&mut heap, &mut roots, &plan).unwrap();
            let (o, now) = (roots[0], len - old + new);
            assert_eq!(heap.len(o), now);
            assert_eq!(heap.header0(o).overflow_length(), now > most);
            assert_eq!((heap.slot(o, new), heap.slot(o, now - 1)), (first, last));
            heap.collect(&mut [&mut roots]);
            assert_eq!(heap.slot(roots[0], now - 1), last);
        }
    }
}

/// `basicResize: 2`, the change, `basicResize: 5`: the dropped tail is still there.
#[test]
fn a_resized_instance_grows_back_after_the_change() {
    for threads in [ORACLE, 1, 4] {
        for (old, new) in [(1, 2), (2, 1), (1, 1), (0, 3)] {
            let mut heap = Heap::new(config(threads));
            let (class, plan) = plan_of(&heap, old, new);
            let (w, mut roots) = (heap.worker(), RootSet::new());
            let request = AllocRequest::pointers(class, old + 5);
            let o = heap.alloc(w, &mut roots, request).unwrap();
            for i in 0..old + 5 {
                heap.set_slot(o, i, Oop::small_integer(i as i64).unwrap());
            }
            heap.set_logical_len(o, old + 2, heap.nil());
            roots.push(o);
            carry_out(&mut heap, &mut roots, &plan).unwrap();
            let o = roots[0];
            assert_eq!((heap.logical_len(o), heap.len(o)), (new + 2, new + 5));
            heap.set_logical_len(o, new + 5, heap.nil());
            assert!(!heap.header0(o).resized());
            let indexed: Vec<Oop> = (new..new + 5).map(|i| heap.slot(o, i)).collect();
            let kept = [old, old + 1].map(|i| Oop::small_integer(i as i64).unwrap());
            assert_eq!(indexed[..2], kept);
            assert_eq!(indexed[2..], [heap.nil(); 3]);
        }
    }
}

/// The walk's count is the builder's, dead and discarded instances among them, and it finds every
/// object that it is asked for, at every thread count.
#[test]
fn the_walk_finds_every_object() {
    for threads in counts() {
        let mut heap = Heap::new(config(threads));
        let mut rng = Xorshift64Star::new(3);
        let change = define(&heap, &mut rng, 40);
        let (mut roots, mut expected) = build(&mut heap, &change, &mut rng, 30_000);
        expected.retain(|&class, _| change.plan.map(ClassIndex::new(class).unwrap()).is_some());
        let mut stop = heap.stop_world_clean(&mut [&mut roots]);
        let walked = stop.walk(&change.plan, &|heap, o| heap.header0(o).remote());
        let found: BTreeMap<u32, u64> = (walked.instances.iter())
            .map(|&(class, n)| (class.get(), n))
            .collect();
        assert_eq!(found, expected, "{threads} threads");
        assert!(walked.wanted.len() > 500, "{}", walked.wanted.len());
        assert!(walked.wanted.windows(2).all(|w| w[0].raw() < w[1].raw()));
        let all = stop.walk(&change.plan, &|_, _| true).wanted.len();
        assert_eq!(all, 30_001, "{threads} threads: the objects and nil");
        assert!(stop.walk_region(&|_, _| true).is_empty(), "no region");
    }
}

/// Small instances of a class that grows, `n` of them kept, in a heap made by `config`; nothing
/// else. And the plan.
fn growing(config: HeapConfig, n: usize) -> (Heap, RootSet, ReshapePlan) {
    let mut heap = Heap::new(config);
    let (class, plan) = plan_of(&heap, 2, 5);
    let (w, mut roots) = (heap.worker(), RootSet::new());
    for _ in 0..n {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(class, 2))
            .unwrap();
        roots.push(o);
    }
    (heap, roots, plan)
}

/// Every word of the heap that a refusal could have changed, and the counters.
fn digest(heap: &Heap, roots: &RootSet) -> (Vec<u64>, Vec<crate::Chunk>, u64, Vec<Oop>) {
    let space = heap.shared.active_space();
    let words = (0..space.top()).map(|i| space.load(i)).collect();
    (
        words,
        heap.chunks(),
        heap.stats().collections,
        roots.oops.clone(),
    )
}

/// The words that the changes of these tests leave free beside what stays.
const BESIDE: usize = 4 << 10;

/// What the room's test says.
fn ask(heap: &mut Heap, roots: &mut RootSet, plan: &ReshapePlan) -> Result<(), Short> {
    let mut stop = heap.stop_world_clean(&mut [&mut *roots]);
    let walked = stop.walk(plan, &|_, _| false);
    stop.room_for(plan, &walked, BESIDE).map(|_| ())
}

/// A fixed heap takes what fits it to the word, what the asker needs afterwards among it, and refuses
/// one word more before anything changed.
#[test]
fn a_fixed_heap_refuses_the_first_word_that_is_too_many() {
    const N: usize = 1_000;
    for threads in counts() {
        let fixed = |words: usize| HeapConfig {
            copy_threads: threads,
            copy_threads_at_live_words: 0,
            ..HeapConfig::fixed(words)
        };
        let (mut heap, mut roots, plan) = growing(fixed(7 * N + BESIDE), N);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        assert_eq!(heap.stats().last_live_words, 7 * N as u64);
        let (mut heap, mut roots, plan) = growing(fixed(7 * N + BESIDE - 1), N);
        let before = digest(&heap, &roots);
        let short = ask(&mut heap, &mut roots, &plan).unwrap_err();
        assert_eq!(
            short,
            Short {
                limit: Limit::Heap,
                needed_words: 7 * N + BESIDE,
                limit_words: 7 * N + BESIDE - 1
            }
        );
        assert_eq!(short.missing_words(), 1);
        assert!(
            short
                .to_string()
                .ends_with("--heap-limit, or --heap-fixed where that is set"),
            "{short}"
        );
        assert_eq!(digest(&heap, &roots), before);
        // What the refusal left works on, and a smaller heap has the room after a collection.
        roots.truncate(N / 2);
        assert!(
            ask(&mut heap, &mut roots, &plan).is_err(),
            "the walk counts the dead"
        );
        heap.collect(&mut [&mut roots]);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        assert!(roots.iter().all(|&o| heap.len(o) == 5));
    }
}

/// A limit that the user gave holds during the stop, over both semispaces; the program's own
/// default may be passed for its length, and the heap is within it again after the stop.
#[test]
fn a_given_ceiling_holds_and_a_default_one_gives_way_for_the_stop() {
    const N: usize = 60_000;
    for compaction in [Compaction::Auto, Compaction::Always, Compaction::Never] {
        let at = |ceiling: usize, is_default: bool| {
            let config = HeapConfig {
                copy_threads: 4,
                copy_threads_at_live_words: 0,
                ceiling_is_default: is_default,
                compaction,
                ..HeapConfig::with_ceiling(ceiling)
            };
            growing(config, N)
        };
        // 4 words each before and 7 after: 11 N and the chunks of the copy.
        let (mut heap, mut roots, plan) = at(20 * N, false);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        // Enough for what stays, not for both semispaces.
        let ceiling = if compaction == Compaction::Never {
            14 * N + 2 * BESIDE + 64
        } else {
            10 * N
        };
        let (mut heap, mut roots, plan) = at(ceiling, false);
        let before = digest(&heap, &roots);
        match ask(&mut heap, &mut roots, &plan) {
            Ok(()) => assert_eq!(compaction, Compaction::Never, "{compaction:?}"),
            Err(short) => {
                assert_eq!(short.limit, Limit::Ceiling, "{compaction:?}");
                assert_eq!(short.limit_words, ceiling);
                let text = short.to_string();
                assert!(
                    text.ends_with("a larger --heap-limit, or with none"),
                    "{text}"
                );
                assert!((11 * N..13 * N).contains(&short.needed_words), "{short:?}");
            }
        }
        assert!(
            digest(&heap, &roots) == before,
            "{compaction:?}: a refusal changed something"
        );
        let (mut heap, mut roots, plan) = at(ceiling, true);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        assert!(roots.iter().all(|&o| heap.len(o) == 5));
        assert!(
            heap.shared().touched_words() <= ceiling,
            "{compaction:?}: {} words touched under {ceiling}",
            heap.shared().touched_words()
        );
        heap.collect(&mut [&mut roots]);
        assert!(roots.iter().all(|&o| heap.len(o) == 5));
    }
}

/// The reservation to the word: with one word less than the objects and the copy's chunks need, a
/// refusal; with just that many the copy, its interleaving whatever it is, stays within it.
#[test]
fn the_reservation_holds_every_word_the_copy_carves() {
    const N: usize = 40_000;
    for threads in counts() {
        let of = |max_words: usize| HeapConfig {
            initial_words: max_words,
            max_words,
            ..config(threads)
        };
        // A chunk's size follows the reservation, and with it what is needed: the first that fits.
        let mut max_words = 7 * N;
        let needed = loop {
            let (mut heap, mut roots, plan) = growing(of(max_words), N);
            match ask(&mut heap, &mut roots, &plan) {
                Ok(()) => break max_words,
                Err(short) => {
                    assert_eq!(short.limit, Limit::Reservation);
                    assert_eq!(short.limit_words, max_words);
                    max_words += short.missing_words();
                }
            }
        };
        let (mut heap, mut roots, plan) = growing(of(needed - 1), N);
        let short = ask(&mut heap, &mut roots, &plan).unwrap_err();
        assert_eq!(short.limit, Limit::Reservation, "{threads} threads");
        for _ in 0..8 {
            let (mut heap, mut roots, plan) = growing(of(needed), N);
            carry_out(&mut heap, &mut roots, &plan).unwrap();
            assert!(heap.used_words() <= needed);
            // Chunks, not one for each object: the budget is given back as chunks fill.
            let chunks = heap.chunks().len();
            assert!(chunks < N / 20, "{threads} threads: {chunks} chunks");
        }
    }
}

/// Instances of more than half a chunk, each of which leaves the rest of its chunk empty, some of a
/// label, whose chunks the threads share; then small ones. And the plan, and how many of each.
fn wasteful(config: HeapConfig) -> (Heap, RootSet, ReshapePlan, [usize; 2]) {
    const WORDS: usize = 1 << 19;
    let mut heap = Heap::new(config);
    let (class, plan) = plan_of(&heap, 2, 5);
    let (w, mut roots) = (heap.worker(), RootSet::new());
    let chunk = crate::space::copy_chunk_words_for(config.max_words);
    let mine = crate::gc_par::lane_chunk_words(chunk, config.copy_threads.max(1) as usize, 0);
    let (mut words, mut large, mut small) = (0, 0, 0);
    for (share, chunk) in [(WORDS / 5 * 2, mine), (WORDS / 5 * 4, chunk)] {
        if large > 0 {
            heap.begin_attempt(w, KEPT);
        }
        while words < share {
            let slots = chunk * 6 / 10;
            keep(&mut heap, &mut roots, AllocRequest::pointers(class, slots));
            words += slots + 5;
            large += 1;
        }
    }
    heap.end_attempt(w, KEPT).unwrap();
    while words < WORDS {
        keep(&mut heap, &mut roots, AllocRequest::pointers(class, 2));
        words += 7;
        small += 1;
    }
    (heap, roots, plan, [large, small])
}

/// A copy whose chunks stay half empty: with room enough it opens no chunk for each small object, and
/// under the smallest ceiling that takes the change it stays within what was tested, which the
/// collection itself asserts.
#[test]
fn a_copy_that_wastes_its_chunks_stays_within_its_room() {
    for (threads, labelled_first) in counts().into_iter().flat_map(|n| [(n, false), (n, true)]) {
        let roomy = HeapConfig {
            initial_words: 1 << 20,
            max_words: 1 << 20,
            ..config(threads)
        };
        let (mut heap, mut roots, plan, [large, small]) = wasteful(roomy);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        let chunks = heap.chunks().len();
        assert!(
            chunks < large + small / 10,
            "{threads} threads: {chunks} chunks for {large} large and {small} small objects"
        );
        let mut ceiling = 1 << 20;
        let (mut heap, mut roots, plan) = loop {
            let held = HeapConfig {
                ceiling_words: Some(ceiling),
                max_words: ceiling,
                initial_words: ceiling,
                ..config(threads)
            };
            let (mut heap, mut roots, plan, _) = wasteful(held);
            match ask(&mut heap, &mut roots, &plan) {
                Ok(()) => break (heap, roots, plan),
                Err(short) => {
                    assert_eq!(short.limit, Limit::Ceiling, "{threads} threads");
                    ceiling += short.missing_words();
                }
            }
        };
        if labelled_first {
            roots.reverse();
        }
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        assert!(roots.iter().all(|&o| heap.slot(o, 4) == heap.nil()));
    }
}

/// An ephemeron that waits for its key, and the key an instance that another ephemeron's value
/// reaches: the key gets its shape and its own header, and the waiting value stays.
#[test]
fn a_reshaped_key_releases_the_ephemerons_that_wait_for_it() {
    for threads in std::iter::once(ORACLE).chain(counts()) {
        for first in [0, 1] {
            let mut heap = Heap::new(config(threads));
            let (class, plan) = plan_of(&heap, 1, 2);
            let ephemeron = heap.classes_mut().define(record(Format::Ephemeron, 0));
            let mut roots = RootSet::new();
            let mut new = |request| keep(&mut heap, &mut roots, request);
            let pair = AllocRequest::new(ephemeron.unwrap(), Format::Ephemeron, 2);
            new(pair.with_tag(Tag(5)));
            new(pair.with_tag(Tag(5)));
            for _ in 0..3 {
                new(AllocRequest::pointers(class, 1).with_tag(Tag(5)));
            }
            let [waits, leads, held, key, value] = roots[..] else {
                unreachable!()
            };
            let (waits, leads) = [(waits, leads), (leads, waits)][first];
            heap.set_slot(waits, 0, key);
            heap.set_slot(waits, 1, value);
            heap.set_slot(leads, 0, held);
            heap.set_slot(leads, 1, key);
            heap.set_slot(value, 0, Oop::small_integer(9).unwrap());
            let headers = [key, value].map(|o| heap.header1(o));
            roots.oops = vec![waits, leads, held];
            carry_out(&mut heap, &mut roots, &plan).unwrap();
            let (key, value) = (heap.slot(roots[0], 0), heap.slot(roots[0], 1));
            assert_eq!(heap.slot(roots[1], 1), key);
            assert_eq!([key, value].map(|o| heap.header1(o)), headers);
            assert_eq!([key, value].map(|o| heap.len(o)), [2, 2]);
            assert_eq!(heap.slot(value, 0), Oop::small_integer(9).unwrap());
        }
    }
}

/// Windows refuses the commit: the change is refused, and nothing has changed.
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
#[test]
fn a_refused_commit_refuses_the_change() {
    const N: usize = 60_000;
    for is_default in [false, true] {
        let config = HeapConfig {
            ceiling_is_default: is_default,
            ..HeapConfig::with_ceiling(1 << 24)
        };
        let to_space = config.base + crate::SPACE_STRIDE;
        crate::space::limit_commits_here(Some((to_space, 4096)));
        let (mut heap, mut roots, plan) = growing(config, N);
        crate::space::limit_commits_here(None);
        let before = digest(&heap, &roots);
        let short = ask(&mut heap, &mut roots, &plan).unwrap_err();
        assert_eq!(short.limit, Limit::Commit);
        assert!(short.needed_words > 7 * N);
        assert!(
            digest(&heap, &roots) == before,
            "a refusal changed something"
        );
        let (mut heap, mut roots, plan) = growing(config, N);
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        assert!(roots.iter().all(|&o| heap.len(o) == 5));
    }
}

/// Under `--low-latency` the instances of the young space, which no walk sees, are reshaped with the
/// others, and the room counts them as if all grew.
#[test]
fn the_instances_of_the_young_space_are_reshaped_too() {
    for threads in counts() {
        let mut heap = Heap::new(HeapConfig {
            low_latency: true,
            ..config(threads)
        });
        let (class, plan) = plan_of(&heap, 2, 5);
        let (w, mut roots) = (heap.worker(), RootSet::new());
        heap.local_attach(1);
        for k in 0..2_000 {
            let request = AllocRequest::pointers(class, 2);
            let o = match heap.alloc_local(request) {
                Ok(o) => o,
                Err(_) => heap.alloc(w, &mut roots, request).unwrap(),
            };
            heap.set_slot(o, 1, Oop::small_integer(k).unwrap());
            roots.push(o);
        }
        let local = (roots.iter())
            .filter(|&&o| heap.shared.in_local_space(o))
            .count();
        assert!(local > 0, "instances of the young space");
        let mut stop = heap.stop_world_clean(&mut [&mut roots]);
        let walked = stop.walk(&plan, &|_, _| false);
        let seen: u64 = walked.instances.iter().map(|&(_, n)| n).sum();
        assert_eq!(
            seen as usize,
            2_000 - local,
            "the walk sees the semispace alone"
        );
        let room = stop.room_for(&plan, &walked, BESIDE).unwrap();
        store_records(&stop, &plan);
        stop.collect_with(&mut [&mut roots], &plan, room);
        drop(stop);
        // The next ones in a heap that has room for them as they are, not for what they become.
        let fixed = HeapConfig {
            low_latency: true,
            ..HeapConfig::fixed(6 * local + BESIDE)
        };
        heap.local_detach();
        let mut small = Heap::new(fixed);
        let (class, grows) = plan_of(&small, 2, 5);
        small.local_attach(2);
        let mut kept = RootSet::new();
        while kept.len() < local {
            kept.push(small.alloc_local(AllocRequest::pointers(class, 2)).unwrap());
        }
        let short = ask(&mut small, &mut kept, &grows).unwrap_err();
        assert_eq!(short.limit, Limit::Heap);
        assert!(short.needed_words >= 7 * local + BESIDE, "{short:?}");
        small.local_detach();
        for (k, &o) in roots.iter().enumerate() {
            assert!(!heap.shared.in_local_space(o));
            assert_eq!(heap.len(o), 5);
            assert_eq!(heap.slot(o, 1), Oop::small_integer(k as i64).unwrap());
            assert_eq!(heap.slot(o, 4), heap.nil());
        }
    }
}

/// No mixture of instances takes more words after a change than the room counts for the young space,
/// whose objects it can't see.
#[test]
fn the_worst_case_is_no_better_than_any_mixture() {
    let mut rng = Xorshift64Star::new(5);
    for _ in 0..2_000 {
        let maps = random_changes(&mut rng, 6).into_iter();
        let maps: Vec<SlotMap> = maps.map(|change| SlotMap::of(change).unwrap()).collect();
        let plan = ReshapePlan::new(maps.clone(), 6, 0).unwrap();
        let (mut before, mut after) = (0, 0);
        for _ in 0..rng.next_below(40) {
            let map = &maps[rng.next_below(6) as usize];
            let indexed = rng.next_below(4) as usize;
            before += 2 + map.old_named() as usize + indexed;
            after += 2 + map.new_named() as usize + indexed;
        }
        let worst = crate::reshape::worst(&plan, before);
        assert!(after <= worst, "{after} words of {before}, {worst} counted");
    }
    // To the word where the class that grows most is the only one.
    let heap = Heap::new(config(1));
    let (_, plan) = plan_of(&heap, 2, 5);
    assert_eq!(crate::reshape::worst(&plan, 4 * 100), 7 * 100);
}

/// What a holder of a slot number beside an object does in its trace.
struct Noted {
    object: Oop,
    slot: usize,
    gone: bool,
    visits: u32,
}

impl Roots for Noted {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        if open_plan::is_open() {
            assert_eq!(visit, Visit::Read);
            self.visits += 1;
            match open_plan::slot(self.object, self.slot) {
                open_plan::Now::Same => {}
                open_plan::Now::At(slot) => self.slot = slot,
                open_plan::Now::Gone => self.gone = true,
            }
        }
        visitor(&mut self.object);
    }
}

/// Each holder is asked once with the plan open, this worker's, a parked one's and an idle one's;
/// afterwards its number and its object fit again.
#[test]
fn every_root_is_visited_once_with_the_plan_open() {
    let mut heap = Heap::new(HeapConfig {
        workers: 3,
        ..config(1)
    });
    let class = heap
        .classes_mut()
        .define(record(Format::Pointers, 2))
        .unwrap();
    let layout = |names: &[&str]| names.iter().map(|&n| Var::new(class, n)).collect();
    let map = SlotMap::of(LayoutChange {
        class,
        superclass: None,
        ephemeron: false,
        old: layout(&["a", "b"]),
        new: layout(&["c", "b", "d"]),
        renamed: Vec::new(),
    });
    let plan = ReshapePlan::new(vec![map.unwrap()], 1, 0).unwrap();
    let (w, mut roots) = (heap.worker(), RootSet::new());
    let mut noted = |slot: usize| {
        let request = AllocRequest::pointers(class, 4);
        let object = heap.alloc(w, &mut roots, request).unwrap();
        heap.set_slot(object, slot, Oop::small_integer(slot as i64).unwrap());
        Noted {
            object,
            slot,
            gone: false,
            visits: 0,
        }
    };
    let (mut mine, parked, idle) = (noted(3), noted(1), noted(0));
    let done = Arc::new(AtomicBool::new(false));
    let others = [(1, parked), (2, idle)].map(|(n, mut noted)| {
        let mut other = heap.shared().attach(WorkerId(n));
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            while !done.load(Ordering::Acquire) {
                if n == 1 {
                    other.safepoint_between(&mut [&mut noted]);
                } else {
                    other.idle(&mut [&mut noted], std::thread::yield_now);
                }
            }
            noted
        })
    });
    let mut stop = heap.stop_world_clean(&mut [&mut mine]);
    let walked = stop.walk(&plan, &|_, _| false);
    let room = stop.room_for(&plan, &walked, BESIDE).unwrap();
    store_records(&stop, &plan);
    stop.visit_with(&mut [&mut mine], &plan);
    stop.collect_with(&mut [&mut mine], &plan, room);
    drop(stop);
    done.store(true, Ordering::Release);
    let [parked, idle] = others.map(|other| other.join().unwrap());
    for (noted, slot, value) in [(&mine, 4, 3), (&parked, 1, 1)] {
        assert_eq!((noted.slot, noted.gone, noted.visits), (slot, false, 1));
        let value = Oop::small_integer(value).unwrap();
        assert_eq!(heap.slot(noted.object, slot), value);
    }
    assert!(idle.gone && idle.visits == 1);
    assert_eq!(heap.slot(idle.object, 0), heap.nil());
}

fn with_stop(clean: bool, f: impl FnOnce(&mut WorldStop<'_>, &ReshapePlan)) {
    let (mut heap, mut roots, plan) = growing(config(1), 10);
    let roots: &mut [&mut dyn Roots] = &mut [&mut roots];
    let mut stop = if clean {
        heap.stop_world_clean(roots)
    } else {
        heap.stop_world(roots)
    };
    f(&mut stop, &plan);
}

#[test]
#[should_panic(expected = "in a clean stop alone")]
fn an_ordinary_stop_changes_no_shape() {
    with_stop(false, |stop, plan| {
        let walked = stop.walk(plan, &|_, _| false);
        let _ = stop.room_for(plan, &walked, BESIDE);
    });
}

#[test]
#[should_panic(expected = "names another layout than the plan")]
fn a_record_that_was_not_stored_stops_the_change() {
    with_stop(true, |stop, plan| {
        let walked = stop.walk(plan, &|_, _| false);
        let room = stop.room_for(plan, &walked, BESIDE).unwrap();
        stop.collect_with(&mut [], plan, room);
    });
}

/// The heap verifier's other rule: an instance that the copy missed is found in the same stop, also
/// where its class loses variables or keeps their number.
#[test]
fn the_verifier_counts_the_instances_that_got_their_shape() {
    for [old, new] in [["abcde", "ab"], ["ab", "ba"], ["ab", "abcde"]] {
        let mut heap = Heap::new(config(1));
        let class = record(Format::Pointers, old.len() as u32);
        let class = heap.classes_mut().define(class).unwrap();
        let layout = |names: &str| {
            let names = names.chars();
            names
                .map(|name| Var::new(class, name.to_string()))
                .collect()
        };
        let map = SlotMap::of(LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: layout(old),
            new: layout(new),
            renamed: Vec::new(),
        });
        let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
        let (w, mut roots) = (heap.worker(), RootSet::new());
        for _ in 0..10 {
            let request = AllocRequest::pointers(class, old.len());
            let o = heap.alloc(w, &mut roots, request).unwrap();
            roots.push(o);
        }
        carry_out(&mut heap, &mut roots, &plan).unwrap();
        let passes = |given: u64| {
            let reshaping = crate::reshape::Reshaping::of_plan(&plan);
            let verify = || heap.shared.verify_reshaped(&reshaping, &[given]);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(verify)).is_ok()
        };
        assert!(passes(10));
        assert!(!passes(9), "{old} to {new}, one missed");
    }
}

/// The heap verifier's rule (the test builds): an instance that a change missed is found by the next
/// collection.
#[test]
#[should_panic(expected = "fewer slots than its class's record names")]
fn the_verifier_finds_an_instance_that_a_change_missed() {
    let (mut heap, mut roots, plan) = growing(config(1), 10);
    store_records(&heap, &plan);
    heap.collect(&mut [&mut roots]);
}
