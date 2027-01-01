//! ADR-037 C.3, F.3 (slices WS-Y2, WS-Y3): the forms of the post-write half and the predicate's
//! inline test (i); space 3's allocation, the escape walk, the local collection, the freezes, a
//! domain's end and a global stop's take. The out-of-line path's entries are a process-wide count,
//! so the tests run one at a time.

use std::sync::Mutex;

use mt_core::{Branch, ClassIndex, Format, Oop};

use super::*;
use crate::{AllocRequest, ClassRecord, HeapConfig, RootSet, SPACE_STRIDE};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn define(heap: &mut Heap, format: Format) -> ClassIndex {
    heap.classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .unwrap()
}

fn heap(low_latency: bool) -> (Heap, Oop) {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 16,
        max_words: 1 << 20,
        low_latency,
        ..HeapConfig::default()
    });
    let class = define(&mut heap, Format::Pointers);
    let w = heap.worker();
    let holder = heap
        .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 4))
        .unwrap();
    (heap, holder)
}

/// A heap with the local space engaged at the smallest budget, a pointers class and a global
/// holder of 8 slots; the local settings as given.
fn local_heap(local: LocalConfig) -> (Heap, ClassIndex, Oop) {
    let mut heap = crate::with_local_config(local, || {
        Heap::new(HeapConfig {
            initial_words: 1 << 18,
            max_words: 1 << 22,
            low_latency: true,
            ..HeapConfig::default()
        })
    });
    let class = define(&mut heap, Format::Pointers);
    let w = heap.worker();
    let holder = heap
        .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 8))
        .unwrap();
    (heap, class, holder)
}

fn small_budget() -> LocalConfig {
    LocalConfig {
        budget_words: GRANULE_WORDS,
        verify: true,
        ..LocalConfig::default()
    }
}

/// The SmallInteger whose bits lie at space 3's base plus one: an immediate (i) cannot tell
/// from a reference into space 3.
fn in_space_3(heap: &Heap) -> Oop {
    let raw = heap.spaces[0].base + LOCAL_SPACE as u64 * SPACE_STRIDE + 1;
    let value = Oop::small_integer((raw >> 1) as i64).unwrap();
    assert_eq!(value.raw(), raw);
    value
}

/// The out-of-line path's entries while `f` runs.
fn entries(f: impl FnOnce()) -> u64 {
    let before = local_slow_paths();
    f();
    local_slow_paths() - before
}

fn collect_from(heap: &mut Heap, roots: &[Oop], escape: Option<FreezeCause>) -> LocalCollection {
    heap.local_collect(
        &mut |visit: &mut dyn FnMut(Oop)| {
            for &o in roots {
                visit(o);
            }
        },
        escape,
    )
}

#[test]
fn each_form_tests_as_its_switch_says() {
    let _serial = serial();
    for engaged in [false, true] {
        let (heap, holder) = heap(engaged);
        assert_eq!(heap.low_latency(), engaged);
        let value = in_space_3(&heap);
        // Unengaged: never, whatever the switch says — the store without the space.
        assert_eq!(
            entries(|| heap.set_slot_as::<Unengaged>(holder, 0, value)),
            0
        );
        // Engaged: always, with no test of the switch — `Plain`'s on twin.
        assert_eq!(entries(|| heap.set_slot_as::<Engaged>(holder, 1, value)), 1);
        // ByFlag: as the switch says, for every physical store.
        let flag = u64::from(engaged);
        assert_eq!(
            entries(|| heap.set_slot_as::<ByFlag>(holder, 2, value)),
            flag
        );
        assert_eq!(entries(|| heap.set_slot(holder, 3, value)), flag);
        assert_eq!(entries(|| heap.set_slot_seqcst(holder, 3, value)), flag);
        let old = heap.slot(holder, 3);
        assert_eq!(
            entries(|| assert!(heap.compare_exchange_slot(holder, 3, old, value).is_ok())),
            flag
        );
        // Every store stored, whatever its form.
        for i in 0..4 {
            assert_eq!(heap.slot(holder, i), value);
        }
    }
}

/// C.3 (i): a reference — the semispace's, the holder itself —, `nil`'s null word and an
/// immediate outside space 3's stride pass inline; the stride's bounds are exact.
#[test]
fn the_inline_test_passes_everything_outside_space_3() {
    let _serial = serial();
    let (heap, holder) = heap(true);
    let base = heap.spaces[0].base + LOCAL_SPACE as u64 * SPACE_STRIDE;
    let small = |raw: u64| Oop::small_integer((raw >> 1) as i64).unwrap();
    for value in [
        holder,
        Oop::NULL,
        Oop::small_integer(42).unwrap(),
        small(base - 1),
        small(base + SPACE_STRIDE + 1),
    ] {
        assert_eq!(
            entries(|| heap.set_slot_as::<Engaged>(holder, 0, value)),
            0,
            "{value:?}"
        );
    }
    for value in [small(base + 1), small(base + SPACE_STRIDE - 1)] {
        assert_eq!(
            entries(|| heap.set_slot_as::<Engaged>(holder, 0, value)),
            1,
            "{value:?}"
        );
    }
    assert_eq!(heap.running_domain(), DomainId::NONE);
}

#[test]
fn a_domain_is_never_none_by_number() {
    assert_eq!(DomainId::new(0), None);
    assert_eq!(DomainId::new(7).map(DomainId::get), Some(7));
    assert_eq!(DomainId::default(), DomainId::NONE);
}

/// A.4: a heap without the switch reserves no space 3 and allocates nothing local; with it, a
/// domain attached allocates in space 3, its first chunk a granule, and a store of a plain local
/// object into another of the domain's stays in place (C.3 (ii)), into a global holder escapes it
/// with its closure, its words counted in the heap rule (build notes 3).
#[test]
fn a_domain_allocates_in_space_3_and_a_global_store_escapes_the_closure() {
    let _serial = serial();
    let (mut off, _) = heap(false);
    assert_eq!(off.local_space().max_words(), 0);
    off.local_attach(7);
    assert_eq!(off.local_attached(), None);
    let class = define(&mut off, Format::Pointers);
    assert_eq!(
        off.alloc_local(AllocRequest::pointers(class, 2)),
        Err(LocalRefused::Global)
    );

    let (mut heap, class, holder) = local_heap(small_budget());
    assert!(heap.local_space().max_words() > 0);
    heap.local_attach(7);
    assert_eq!(heap.local_attached(), Some(7));
    let d = heap.running_domain();
    assert_ne!(d, DomainId::NONE);
    let a = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let b = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let c = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    for o in [a, b, c] {
        assert!(heap.in_local_space(o) && heap.is_plain_local(o));
        assert!(heap.is_attached_plain_local(o));
        assert_eq!(heap.slot(o, 0), heap.nil());
    }
    assert_eq!(heap.local_chunks(), vec![(0, GRANULE_WORDS)]);
    // (ii): a store into a plain object of the domain, no slow path.
    assert_eq!(entries(|| heap.set_slot_as::<Engaged>(a, 0, b)), 0);
    heap.set_slot_as::<Engaged>(b, 0, c);
    assert!(heap.is_plain_local(b) && heap.is_plain_local(c));
    let threshold = heap.threshold.load(Ordering::Acquire);
    // A store into a global holder: the walk escapes a, b and c in place.
    assert_eq!(entries(|| heap.set_slot_as::<Engaged>(holder, 0, a)), 1);
    for o in [a, b, c] {
        assert!(!heap.is_plain_local(o), "{o:?} escaped");
        assert!(heap.in_local_space(o));
    }
    assert_eq!(heap.slot(holder, 0), a);
    assert_eq!(heap.slot(a, 0), b);
    let counters = heap.local_counters();
    assert!(counters.engaged);
    assert_eq!(counters.walks, 1);
    assert_eq!(counters.escaped_objects, 3);
    assert_eq!(counters.escaped_words, 12);
    assert_eq!(threshold - heap.threshold.load(Ordering::Acquire), 12);
    // An escaped value stored again: no walk (out of line, the value escaped).
    heap.set_slot_as::<Engaged>(holder, 1, b);
    assert_eq!(heap.local_counters().walks, 1);
    // A ByFlag store (no running domain given) decides by the owners alike.
    let e = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.set_slot(holder, 2, e);
    assert!(!heap.is_plain_local(e));
    // A crossing (C.4) escapes too.
    let f = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.local_escape(f);
    assert!(!heap.is_plain_local(f));
    assert_eq!(heap.local_counters().crossings, 1);
    heap.local_detach();
    assert_eq!(heap.running_domain(), DomainId::NONE);
    assert_eq!(heap.local_attached(), None);
}

/// D.2: a local collection marks from its roots alone, recycles the lines no survivor or escaped
/// object touches, the allocator bumping through the holes next; nothing moves, survivors keep
/// their slots; the hole check finds nothing (it runs under `verify`).
#[test]
fn a_local_collection_recycles_the_dead_lines_and_moves_nothing() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(9);
    let mut kept = Vec::new();
    let mut all = Vec::new();
    for k in 0..200 {
        let o = heap.alloc_local(AllocRequest::pointers(class, 6)).unwrap();
        heap.set_slot_as::<Engaged>(o, 0, Oop::small_integer(k).unwrap());
        all.push(o);
        if k % 50 == 0 {
            kept.push(o);
        }
    }
    // One escaped object pins its lines.
    let escaped = all[101];
    heap.set_slot_as::<Engaged>(holder, 0, escaped);
    let collection = collect_from(&mut heap, &kept, None);
    assert!(collection.collected && !collection.escaped && !collection.froze);
    assert_eq!(collection.marked_objects, kept.len() as u64);
    assert!(collection.holes > 0 && collection.hole_words > 0);
    for (k, &o) in kept.iter().enumerate() {
        assert!(heap.is_plain_local(o));
        assert_eq!(heap.slot(o, 0), Oop::small_integer(50 * k as i64).unwrap());
    }
    assert_eq!(heap.slot(escaped, 0), Oop::small_integer(101).unwrap());
    // The next allocations fill the holes, never a survivor's or the escaped object's lines.
    let base = heap.spaces[LOCAL_SPACE].base;
    let lines = move |o: Oop| {
        let w = ((o.raw() - base) >> 3) as usize;
        (w / LINE_WORDS, (w + 8 - 1) / LINE_WORDS)
    };
    let taken: Vec<(usize, usize)> = kept.iter().chain([&escaped]).map(|&o| lines(o)).collect();
    for _ in 0..100 {
        let o = heap.alloc_local(AllocRequest::pointers(class, 6)).unwrap();
        let (first, last) = lines(o);
        for &(f, l) in &taken {
            assert!(last < f || first > l, "{o:?} overlaps a kept line");
        }
    }
    for (k, &o) in kept.iter().enumerate() {
        assert_eq!(heap.slot(o, 0), Oop::small_integer(50 * k as i64).unwrap());
    }
    assert_eq!(heap.local_counters().violations, 0);
    assert_eq!(heap.local_counters().collections, 1);
}

/// D.1: the budget makes a collection due; GC stress's count too.
#[test]
fn the_budget_and_the_stress_count_make_a_collection_due() {
    let _serial = serial();
    let (mut heap, class, _) = local_heap(small_budget());
    heap.local_attach(3);
    let mut words = 0;
    while !heap.local_due() {
        heap.alloc_local(AllocRequest::pointers(class, 14)).unwrap();
        words += 16;
    }
    assert!((GRANULE_WORDS..GRANULE_WORDS + 16).contains(&words));
    collect_from(&mut heap, &[], None);
    assert!(!heap.local_due());
    heap.local_detach();

    let (mut heap, class, _) = local_heap(LocalConfig {
        stress_every: 3,
        ..small_budget()
    });
    heap.local_attach(4);
    for _ in 0..3 {
        assert!(!heap.local_due());
        heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    }
    assert!(heap.local_due());
    collect_from(&mut heap, &[], None);
    assert!(!heap.local_due());
}

/// The fast path (slice WS-Y7): refused until a slow allocation opens the frame for the attached
/// process, then bumping where the slow path would, with the same objects; refused for another
/// process, inside a blocked stretch, after a detach, a collection, a freeze or a stop, and at
/// the due point, so that every collection falls where the slow path alone puts it.
#[test]
fn the_fast_path_bumps_where_the_slow_path_would() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    let request = AllocRequest::pointers(class, 6);
    heap.local_attach(7);
    // No frame yet: the first request is the slow path's.
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    let a = heap.alloc_local(request).unwrap();
    let b = heap
        .alloc_local_fast(&request, 7)
        .expect("the frame is open");
    assert_eq!(
        b.raw() - a.raw(),
        8 * 8,
        "bumped right after the slow path's object"
    );
    assert!(heap.is_plain_local(b));
    assert_eq!(heap.len(b), 6);
    assert_eq!(heap.class_index(b), class);
    assert!((0..6).all(|i| heap.slot(b, i) == heap.nil()));
    // Another process, a blocked stretch: refused, nothing changed.
    assert!(heap.alloc_local_fast(&request, 8).is_none());
    heap.local_block();
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    heap.local_unblock();
    assert!(
        heap.alloc_local_fast(&request, 7).is_none(),
        "the slow path opens it again"
    );
    let c = heap.alloc_local(request).unwrap();
    assert_eq!(c.raw() - b.raw(), 8 * 8);
    assert!(heap.alloc_local_fast(&request, 7).is_some());
    // B.1's size cut counts the header words on both paths (review RV-Y7): 1 022 slots are 1 024
    // words; 1 023 and 1 024 slots, over the cut by their headers alone, are global with the
    // frame open and room in it, and the frame stays open.
    for len in [1023, 1024] {
        let big = AllocRequest::pointers(class, len);
        assert!(
            heap.alloc_local_fast(&big, 7).is_none(),
            "{len} slots: above the size cut"
        );
        assert!(matches!(heap.alloc_local(big), Err(LocalRefused::Global)));
    }
    let edge = heap
        .alloc_local_fast(&AllocRequest::pointers(class, 1022), 7)
        .expect("1 024 words: within the cut and the frame");
    assert_eq!(heap.len(edge), 1022);
    // A detach and an attach close it.
    heap.local_detach();
    heap.local_attach(7);
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    heap.alloc_local(request).unwrap();
    // A collection closes it.
    collect_from(&mut heap, &[], None);
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    heap.alloc_local(request).unwrap();
    // A freeze closes it.
    heap.local_freeze(FreezeCause::Bound);
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    let d = heap.alloc_local(request).unwrap();
    // A store escaping a local object keeps it (no frame changed) ...
    heap.set_slot_as::<Engaged>(holder, 0, d);
    assert!(heap.alloc_local_fast(&request, 7).is_some());
    // ... and a global stop closes it (its count).
    let mut roots = RootSet::new();
    roots.push(holder);
    heap.collect(&mut [&mut roots]);
    assert!(heap.alloc_local_fast(&request, 7).is_none());
    heap.local_detach();
}

/// The due point (slice WS-Y7; D.1): the fast path stops below it, so that a domain allocating
/// through it is due its collection after the very allocation the slow path alone makes it due,
/// and a stress setting keeps the frame shut (every collection the stress count's).
#[test]
fn the_fast_path_stops_at_the_due_point() {
    let _serial = serial();
    let due_after = |fast: bool| {
        let (mut heap, class, _) = local_heap(small_budget());
        let request = AllocRequest::pointers(class, 14);
        heap.local_attach(9);
        let mut n = 0;
        let mut fast_ones = 0;
        while !heap.local_due() {
            if fast && heap.alloc_local_fast(&request, 9).is_some() {
                fast_ones += 1;
            } else {
                heap.alloc_local(request).unwrap();
            }
            n += 1;
        }
        heap.local_detach();
        (n, fast_ones)
    };
    let (slow, none) = due_after(false);
    let (fast, fast_ones) = due_after(true);
    assert_eq!(none, 0);
    assert_eq!(slow, fast, "the collection falls after the same allocation");
    assert!(
        fast_ones > slow / 2,
        "most of them fast ({fast_ones} of {fast})"
    );

    let (mut heap, class, _) = local_heap(LocalConfig {
        stress_every: 3,
        ..small_budget()
    });
    heap.local_attach(10);
    let request = AllocRequest::pointers(class, 1);
    heap.alloc_local(request).unwrap();
    assert!(heap.alloc_local_fast(&request, 10).is_none());
    heap.local_detach();
}

/// D.3: a freeze by marking escapes every survivor in place, once per stretch of local allocation
/// (the quiet flag); the live bound escapes the survivors past four budgets and freezes whole
/// past it in escaped words; the footprint bound freezes whole, counted apart.
#[test]
fn the_freezes_escape_in_place_and_the_bounds_freeze_whole() {
    let _serial = serial();
    let (mut heap, class, _) = local_heap(small_budget());
    heap.local_attach(5);
    assert!(heap.local_quiet());
    let a = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    assert!(!heap.local_quiet());
    let froze = collect_from(&mut heap, &[a], Some(FreezeCause::Attempt));
    assert!(froze.escaped && !heap.is_plain_local(a) && heap.local_quiet());
    // Quiet: nothing to do.
    let again = collect_from(&mut heap, &[a], Some(FreezeCause::Attempt));
    assert!(!again.collected);
    assert_eq!(
        heap.local_counters().freezes[FreezeCause::Attempt as usize],
        1
    );
    // The live bound: survivors past four budgets escape; their words past it freeze whole.
    let mut live = Vec::new();
    for _ in 0..(5 * GRANULE_WORDS / 64) {
        live.push(heap.alloc_local(AllocRequest::pointers(class, 62)).unwrap());
    }
    let bound = collect_from(&mut heap, &live, None);
    assert!(bound.escaped && bound.froze);
    let counters = heap.local_counters();
    assert_eq!(counters.freezes[FreezeCause::Bound as usize], 2);
    assert!(live.iter().all(|&o| !heap.is_plain_local(o)));
    assert!(heap.local_chunks().is_empty());
    // One heap's domain on a thread at a time (F6): the first heap's handle goes first.
    drop(heap);
    // The footprint bound: sparse survivors keep more chunk words than eight budgets hold.
    let (mut heap, class, _) = local_heap(LocalConfig {
        footprint_budgets: 2,
        ..small_budget()
    });
    heap.local_attach(6);
    let mut sparse = Vec::new();
    for k in 0..(3 * GRANULE_WORDS / 64) {
        let o = heap.alloc_local(AllocRequest::pointers(class, 62)).unwrap();
        if k % 64 == 0 {
            sparse.push(o);
        }
    }
    let footprint = collect_from(&mut heap, &sparse, None);
    assert!(footprint.froze && !footprint.escaped);
    assert_eq!(
        heap.local_counters().freezes[FreezeCause::Footprint as usize],
        1
    );
    assert!(sparse.iter().all(|&o| !heap.is_plain_local(o)));
}

/// C.2: the walk's stack, reserved once, overflows into a whole freeze; the objects it had not
/// reached are global with their chunks.
#[test]
fn the_walks_overflow_freezes_the_domain_whole() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(LocalConfig {
        budget_words: 64 * GRANULE_WORDS,
        ..LocalConfig::default()
    });
    heap.local_attach(11);
    // A chain of rows of 1 000 slots, each but its last naming one leaf, its last the next row:
    // the walk pushes a row's slots, takes the next row first, and so stacks 999 slots a row.
    let leaf = heap.alloc_local(AllocRequest::pointers(class, 0)).unwrap();
    let mut objects = Vec::new();
    for _ in 0..(WALK_STACK / 999 + 2) {
        let row = heap
            .alloc_local(AllocRequest::pointers(class, 1000))
            .unwrap();
        for k in 0..999 {
            heap.set_slot_as::<Engaged>(row, k, leaf);
        }
        objects.push(row);
    }
    for k in 0..objects.len() - 1 {
        heap.set_slot_as::<Engaged>(objects[k], 999, objects[k + 1]);
    }
    let root = objects[0];
    heap.set_slot_as::<Engaged>(holder, 0, root);
    assert_eq!(
        heap.local_counters().freezes[FreezeCause::Overflow as usize],
        1
    );
    assert!(heap.local_chunks().is_empty());
    assert!(objects.iter().all(|&o| !heap.is_plain_local(o)));
    // The domain goes on in a fresh chunk.
    let fresh = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    assert!(heap.is_plain_local(fresh));
}

/// C.4 (as amended by slice WS-Y3b): a domain's end gives its L chunks to the pool and makes its
/// chunks with escaped objects orphans, F until the next domain that needs a chunk adopts one —
/// its free lines that domain's holes, its escaped objects pinned where they are —, then a pooled
/// chunk, before any fresh carve.
#[test]
fn a_domains_end_pools_its_plain_chunks_and_orphans_its_escaped_ones() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(21);
    let kept = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.set_slot_as::<Engaged>(holder, 0, kept);
    heap.set_slot_as::<Engaged>(kept, 0, Oop::small_integer(7).unwrap());
    // A second chunk with plain objects alone.
    while heap.local_chunks().len() < 2 {
        heap.alloc_local(AllocRequest::pointers(class, 30)).unwrap();
    }
    let chunks = heap.local_chunks();
    heap.local_detach();
    heap.local_end(21);
    assert!(!heap.is_plain_local(kept));
    assert_eq!(heap.local_counters().domains_ended, 1);
    // The next domain adopts the orphan: no carve, its objects outside the escaped one's lines.
    heap.local_attach(22);
    let carved = heap.local_counters().chunks_carved;
    let base = heap.spaces[LOCAL_SPACE].base;
    let line = move |o: Oop| ((o.raw() - base) >> 3) as usize / LINE_WORDS;
    let o = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    assert_eq!(heap.local_counters().chunks_carved, carved);
    assert_eq!(heap.local_chunks(), vec![chunks[0]]);
    assert!(heap.is_plain_local(o) && line(o) != line(kept));
    assert!(!heap.is_plain_local(kept));
    assert_eq!(heap.slot(holder, 0), kept);
    assert_eq!(heap.slot(kept, 0), Oop::small_integer(7).unwrap());
    // Once its holes are spent, the pooled chunk: still no carve.
    while heap.local_chunks().len() < 2 {
        let o = heap.alloc_local(AllocRequest::pointers(class, 30)).unwrap();
        assert_ne!(line(o), line(kept));
    }
    assert_eq!(heap.local_counters().chunks_carved, carved);
    assert_eq!(heap.local_counters().chunks_reused, 1);
    assert_eq!(heap.local_chunks(), vec![chunks[0], chunks[1]]);
    assert_eq!(heap.slot(kept, 0), Oop::small_integer(7).unwrap());
    heap.local_detach();
}

/// Slice WS-Y7 (item 3, an actor's turn): an ended domain's record is the thread's next new
/// domain's, its state [`Dom::new`]'s — no chunk, quiet, no stack mark, its own number — and a
/// domain's end counts its chunk's pinned lines by the bitmap's words as by its lines.
#[test]
fn an_ended_domains_record_starts_the_next_one_afresh() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(31);
    let kept = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    for _ in 0..40 {
        heap.alloc_local(AllocRequest::pointers(class, 6)).unwrap();
    }
    heap.set_slot_as::<Engaged>(holder, 0, kept);
    heap.local_set_stack_mark(5);
    let (s, e) = heap.local_chunks()[0];
    let by_line = (s / LINE_WORDS..e / LINE_WORDS)
        .filter(|&line| LocalSpace::bit(&heap.local.pins, line))
        .count();
    assert!(by_line > 0);
    assert_eq!(heap.local.pinned_lines(s, e), by_line);
    let first = heap.running_domain();
    heap.local_end(31);
    assert!(
        SLOT.with(|slot| slot.spare.borrow().is_some()),
        "kept as the spare"
    );
    heap.local_attach(32);
    assert!(SLOT.with(|slot| slot.spare.borrow().is_none()), "taken");
    assert!(heap.local_quiet());
    assert!(heap.local_chunks().is_empty());
    assert_eq!(heap.local_stack_mark(), StackMark::NONE);
    assert_eq!(heap.local_attached(), Some(32));
    assert_eq!(
        heap.running_domain(),
        first,
        "the ended domain's number, free again"
    );
    let o = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    assert!(heap.is_plain_local(o) && !heap.is_plain_local(kept));
    heap.local_detach();
}

/// E.3 (a): every global stop takes space 3 — a plain local object a root holds and an escaped
/// one a global holder holds copied into the semispace with their slots, the space emptied, the
/// domain going on in a fresh chunk after it.
#[test]
fn a_global_stop_takes_space_3() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(31);
    let plain = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let inner = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(plain, 0, inner);
    heap.set_slot_as::<Engaged>(inner, 0, Oop::small_integer(17).unwrap());
    let escaped = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(escaped, 0, Oop::small_integer(23).unwrap());
    heap.set_slot_as::<Engaged>(holder, 0, escaped);
    for _ in 0..50 {
        heap.alloc_local(AllocRequest::pointers(class, 8)).unwrap();
    }
    let mut roots = RootSet::new();
    roots.push(holder);
    roots.push(plain);
    heap.collect(&mut [&mut roots]);
    let (holder, plain) = (roots[0], roots[1]);
    assert!(!heap.in_local_space(plain) && heap.contains(plain));
    let inner = heap.slot(plain, 0);
    assert!(!heap.in_local_space(inner));
    assert_eq!(heap.slot(inner, 0), Oop::small_integer(17).unwrap());
    let escaped = heap.slot(holder, 0);
    assert!(!heap.in_local_space(escaped));
    assert_eq!(heap.slot(escaped, 0), Oop::small_integer(23).unwrap());
    assert_eq!(heap.local_space().top(), 0);
    let counters = heap.local_counters();
    assert_eq!(counters.stops, 1);
    assert!(counters.stop_chunk_words >= GRANULE_WORDS as u64);
    // The domain's frame was the stop's: the next allocation opens a fresh chunk.
    let fresh = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    assert!(heap.is_plain_local(fresh));
    assert_eq!(heap.local_chunks(), vec![(0, GRANULE_WORDS)]);
    heap.local_detach();
}

/// E.3 (a) with ADR-023's weak objects: a weak slot naming an escaped local object is cleared by
/// a stop that finds it unreached, kept (at the new address) when something else reaches it.
#[test]
fn a_weak_slot_naming_a_local_object_follows_it_through_a_stop() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    let weak_class = define(&mut heap, Format::Weak);
    let w = heap.worker();
    let weak = heap
        .alloc(
            w,
            &mut RootSet::new(),
            AllocRequest::new(weak_class, Format::Weak, 2),
        )
        .unwrap();
    heap.local_attach(41);
    let dead = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    let live = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(live, 0, Oop::small_integer(5).unwrap());
    heap.set_slot(weak, 0, dead);
    heap.set_slot(weak, 1, live);
    assert!(!heap.is_plain_local(dead) && !heap.is_plain_local(live));
    heap.set_slot_as::<Engaged>(holder, 0, live);
    let mut roots = RootSet::new();
    roots.push(holder);
    roots.push(weak);
    heap.collect(&mut [&mut roots]);
    let (holder, weak) = (roots[0], roots[1]);
    assert_eq!(heap.slot(weak, 0), heap.nil());
    let live = heap.slot(weak, 1);
    assert_eq!(live, heap.slot(holder, 0));
    assert!(!heap.in_local_space(live));
    assert_eq!(heap.slot(live, 0), Oop::small_integer(5).unwrap());
    heap.local_detach();
}

/// Build notes 1: a domain that finds space 3 carved out is refused locally (its caller asks a
/// global stop, which empties the space).
#[test]
fn a_carved_out_space_refuses_and_a_stop_empties_it() {
    let _serial = serial();
    let (mut heap, class, _) = local_heap(small_budget());
    heap.local_attach(51);
    let reserve = heap.local_space().max_words();
    let mut refused = None;
    for _ in 0..(reserve / 1024 + 2) {
        match heap.alloc_local(AllocRequest::pointers(class, 1000)) {
            Ok(_) => {}
            Err(e) => {
                refused = Some(e);
                break;
            }
        }
    }
    assert_eq!(refused, Some(LocalRefused::Full));
    assert_eq!(heap.local_counters().space_full, 1);
    heap.collect(&mut []);
    assert_eq!(heap.local_space().top(), 0);
    assert!(heap.alloc_local(AllocRequest::pointers(class, 1)).is_ok());
    heap.local_detach();
}

/// H's main clause under the checking setting (the review RV-Y3's F5 (a)): a plain local object
/// named by a global object, by an escaped object or by another domain's object — stores that
/// bypassed the post-write half (`Unengaged`) — is a violation at the next local collection.
#[cfg(not(feature = "heap-verify"))]
#[test]
fn the_check_reads_h_s_main_clause() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(21);
    let a = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.local_detach();
    heap.local_attach(22);
    let b = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    // A foreign object: domain 22's `b` names domain 21's plain `a`.
    heap.set_slot_as::<Unengaged>(b, 0, a);
    collect_from(&mut heap, &[b], None);
    assert_eq!(heap.local_counters().violations, 1, "the foreign object");
    heap.set_slot_as::<Unengaged>(b, 0, Oop::small_integer(0).unwrap());
    heap.local_detach();
    heap.local_attach(21);
    // A global object names `a`.
    heap.set_slot_as::<Unengaged>(holder, 0, a);
    collect_from(&mut heap, &[a], None);
    assert_eq!(heap.local_counters().violations, 2, "the global object");
    heap.set_slot_as::<Unengaged>(holder, 0, Oop::small_integer(0).unwrap());
    // An escaped object names a plain one of its domain.
    let c = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let d = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.set_slot_as::<Engaged>(holder, 1, c);
    heap.set_slot_as::<Unengaged>(c, 0, d);
    collect_from(&mut heap, &[d], None);
    assert!(
        heap.local_counters().violations >= 3,
        "the escaped object: {:?}",
        heap.local_counters()
    );
    heap.local_detach();
}

/// The checks ask for a global stop once their scans have read mostly what waits for one: the
/// garbage of the global heap, here. Not for as much that is alive, which a stop would leave.
#[test]
fn the_scans_ask_for_a_stop_where_garbage_grows_and_not_where_objects_live() {
    let _serial = serial();
    for alive in [false, true] {
        let (mut heap, class, _) = local_heap(small_budget());
        let mut roots = RootSet::new();
        let w = heap.worker();
        // Below the threshold of a collection of its own.
        for _ in 0..3 * SCAN_BASE_WORDS / 1000 {
            let request = AllocRequest::pointers(class, 998);
            let big = heap.alloc(w, &mut roots, request).unwrap();
            if alive {
                roots.push(big);
            }
        }
        if alive {
            heap.collect(&mut [&mut roots]);
        } else {
            // The world as the first scan after a stop reads it, small; then the garbage.
            heap.shared.note_scan(1);
        }
        heap.local_attach(61);
        let mut scans = 0;
        while !heap.local_scan_wants_stop() && scans < 100 {
            collect_from(&mut heap, &[], None);
            scans += 1;
        }
        if alive {
            assert_eq!(scans, 100, "a stop would leave as much");
        } else {
            assert!((8..12).contains(&scans), "{scans} scans");
            heap.collect(&mut [&mut roots]);
            assert!(!heap.local_scan_wants_stop(), "the stop was made");
        }
        assert_eq!(heap.local_counters().violations, 0);
        heap.local_detach();
    }
}

/// Before a stop that the checks asked for, every domain is read at once: what its own next local
/// collection would have found, which comes too late after the stop. Each kind by itself, in a parked
/// domain, in one that has ended, and in the attached one's objects.
#[cfg(not(feature = "heap-verify"))]
#[test]
fn every_domain_is_read_before_the_stop_that_the_checks_ask_for() {
    let _serial = serial();
    for kind in 0..12 {
        let (mut heap, class, holder) = local_heap(small_budget());
        let weak = define(&mut heap, Format::Weak);
        let worker = heap.worker();
        let request = AllocRequest::new(weak, Format::Weak, 2);
        let weak = heap.alloc(worker, &mut RootSet::new(), request).unwrap();
        let of_words = |heap: &mut Heap, n| {
            let request = AllocRequest::pointers(class, n);
            heap.alloc_local(request).unwrap()
        };
        let local = |heap: &mut Heap| of_words(heap, 2);
        let lose_the_pin = |heap: &Heap, oop: Oop| {
            let line = heap.shared.local_index(oop) / LINE_WORDS;
            let pins = &heap.shared.local.pins;
            pins.store(line / 64, pins.load(line / 64) & !(1 << (line % 64)));
        };
        // A domain that ends below, its escaped objects several lines apart.
        heap.local_attach(70);
        let orphaned = local(&mut heap);
        of_words(&mut heap, 200);
        let other = local(&mut heap);
        heap.set_slot_as::<Engaged>(holder, 3, orphaned);
        heap.set_slot_as::<Engaged>(holder, 4, other);
        heap.local_detach();
        heap.local_attach(71);
        let (a, escaped) = (local(&mut heap), local(&mut heap));
        // Held by the worker, not by a process.
        let scratch = local(&mut heap);
        of_words(&mut heap, 200);
        let far = local(&mut heap);
        heap.set_slot_as::<Engaged>(holder, 1, escaped);
        heap.set_slot_as::<Engaged>(holder, 5, far);
        heap.local_detach();
        heap.local_attach(72);
        let b = local(&mut heap);
        let reached = local(&mut heap);
        heap.set_slot_as::<Unengaged>(b, 1, reached);
        heap.local_detach();
        heap.local_attach(73);
        let (c, own) = (local(&mut heap), local(&mut heap));
        heap.set_slot_as::<Engaged>(holder, 2, own);
        // Last, so that no domain takes its chunk.
        heap.local_end(70);
        assert_eq!(lock(&heap.shared.local.pool).orphans.len(), 1);
        let mut roots = vec![(71, a), (72, b), (73, c), (72, holder), (73, escaped)];
        match kind {
            0 => {}
            1 => heap.set_slot_as::<Unengaged>(holder, 0, a),
            2 => heap.set_slot_as::<Unengaged>(escaped, 0, a),
            3 => heap.set_slot_as::<Unengaged>(own, 0, a),
            // Reached through another object of its domain.
            4 => heap.set_slot_as::<Unengaged>(reached, 0, a),
            5 => roots.push((73, a)),
            6 => heap.set_slot_as::<Unengaged>(orphaned, 0, a),
            7 => heap.set_slot_as::<Unengaged>(weak, 0, a),
            8 => lose_the_pin(&heap, far),
            9 => lose_the_pin(&heap, orphaned),
            10 => heap.set_slot_as::<Unengaged>(scratch, 0, b),
            _ => heap.set_slot_as::<Unengaged>(c, 0, a),
        }
        let (before, marks) = (heap.local_counters(), heap.shared.local.mark.load(0));
        assert!(heap.local_verify_every_domain(&mut |visit| {
            for &(pid, oop) in &roots {
                visit(Some(pid), oop);
            }
            visit(None, scratch);
        }));
        let after = heap.local_counters();
        // The attached domain's own objects are its collection's to read.
        let found = u64::from((1..11).contains(&kind));
        assert_eq!(after.violations, found, "kind {kind}");
        // It reads, and recycles nothing.
        assert_eq!(after.collections, before.collections);
        assert_eq!(heap.shared.local.mark.load(0), marks);
        collect_from(&mut heap, &[c], None);
        let found = heap.local_counters().violations;
        assert_eq!(found, u64::from(kind > 0), "kind {kind}, its own");
        heap.local_detach();
    }
}

/// A pin that a parked domain has lost: its own next collection finds that an escaped object would lie
/// in a hole, and after a stop that the checks asked for no collection can. So they find it before.
#[cfg(not(feature = "heap-verify"))]
#[test]
fn a_lost_pin_is_found_with_the_stop_as_without_it() {
    let _serial = serial();
    for stop_first in [false, true] {
        let (mut heap, class, holder) = local_heap(small_budget());
        heap.local_attach(82);
        let escaped = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
        heap.alloc_local(AllocRequest::pointers(class, 200))
            .unwrap();
        heap.set_slot_as::<Engaged>(holder, 1, escaped);
        let keep = heap
            .alloc_local(AllocRequest::pointers(class, 200))
            .unwrap();
        let line = heap.shared.local_index(escaped) / LINE_WORDS;
        let pins = &heap.shared.local.pins;
        pins.store(line / 64, pins.load(line / 64) & !(1 << (line % 64)));
        heap.local_detach();
        heap.local_attach(83);
        let own = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
        let mut roots = RootSet::new();
        roots.push(holder);
        roots.push(keep);
        roots.push(own);
        if stop_first {
            let mut stop = heap.stop_for_the_checks(&mut [&mut roots]);
            collect_from(&mut stop, &[own], None);
            assert!(stop.local_verify_every_domain(&mut |visit| {
                visit(Some(82), keep);
                visit(Some(83), own);
            }));
            stop.collect_local_space(&mut [&mut roots]);
            drop(stop);
            assert_eq!(heap.local_counters().stops, 1);
            assert!(!heap.in_local_space(roots[1]), "nothing is local any more");
        } else {
            collect_from(&mut heap, &[own], None);
        }
        heap.local_detach();
        heap.local_attach(82);
        let kept = if stop_first { vec![] } else { vec![keep] };
        collect_from(&mut heap, &kept, None);
        assert_eq!(
            heap.local_counters().violations,
            1,
            "stop first: {stop_first}"
        );
        heap.local_detach();
    }
}

/// A stop that was wanted while one worker was attached isn't made with two: the scan doesn't read the
/// active space then, and nobody the other worker's domain.
#[cfg(not(feature = "heap-verify"))]
#[test]
fn a_second_worker_keeps_the_stop_of_the_checks_away() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(91);
    let a = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.set_slot_as::<Unengaged>(holder, 0, a);
    heap.local_detach();
    heap.shared.note_scan(1);
    heap.shared.note_scan(40 * SCAN_BASE_WORDS);
    assert!(heap.local_scan_wants_stop());
    let id = heap.add_worker();
    let other = heap.shared.clone().attach(id);
    assert!(!heap.local_scan_wants_stop(), "another worker is attached");
    assert!(!heap.local_verify_every_domain(&mut |_| {}));
    assert_eq!(heap.local_counters().violations, 0);
    drop(other);
    assert!(heap.local_scan_wants_stop());
    assert!(heap.local_verify_every_domain(&mut |_| {}));
    assert_eq!(heap.local_counters().violations, 1);
}

/// A heap with the local space engaged at the smallest budget under `--gc-compact always`, a
/// pointers class and a global holder of 8 slots (ADR-037 H; slice WS-Y4).
fn compacting_heap() -> (Heap, ClassIndex, Oop) {
    let mut heap = crate::with_local_config(small_budget(), || {
        Heap::new(HeapConfig {
            initial_words: 1 << 18,
            max_words: 1 << 22,
            low_latency: true,
            compaction: crate::Compaction::Always,
            ..HeapConfig::default()
        })
    });
    let class = define(&mut heap, Format::Pointers);
    let w = heap.worker();
    let holder = heap
        .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 8))
        .unwrap();
    (heap, class, holder)
}

/// ADR-037 H, ADR-034's amendment (slice WS-Y4): a compaction takes space 3 as a copy does — its
/// reached objects, plain and escaped, evacuated to the semispace's tail in address order and
/// slid with the rest, every reference to them (a root, a global slot, a local slot) rewritten,
/// an ID kept, the dead ones dropped — and empties it.
#[test]
fn a_compaction_evacuates_space_3_and_empties_it() {
    let _serial = serial();
    let (mut heap, class, holder) = compacting_heap();
    // Global garbage below the holder's survivors, so that the slide moves.
    let w = heap.worker();
    for _ in 0..200 {
        heap.alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 30))
            .unwrap();
    }
    let global = heap
        .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 1))
        .unwrap();
    heap.set_slot(global, 0, Oop::small_integer(41).unwrap());
    heap.local_attach(61);
    let plain = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let inner = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(plain, 0, inner);
    heap.set_slot_as::<Engaged>(plain, 1, global);
    heap.set_slot_as::<Engaged>(inner, 0, Oop::small_integer(17).unwrap());
    let escaped = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(escaped, 0, Oop::small_integer(23).unwrap());
    heap.set_slot_as::<Engaged>(holder, 0, escaped);
    let w = heap.worker();
    let id = heap.object_id(w, escaped).unwrap();
    for _ in 0..50 {
        heap.alloc_local(AllocRequest::pointers(class, 8)).unwrap();
    }
    let before = heap.stats().compactions;
    let mut roots = RootSet::new();
    roots.push(holder);
    roots.push(plain);
    heap.collect(&mut [&mut roots]);
    assert_eq!(
        heap.stats().compactions,
        before + 1,
        "the collection compacted"
    );
    let (holder, plain) = (roots[0], roots[1]);
    assert!(!heap.in_local_space(plain) && heap.contains(plain));
    let inner = heap.slot(plain, 0);
    assert!(!heap.in_local_space(inner));
    assert_eq!(heap.slot(inner, 0), Oop::small_integer(17).unwrap());
    assert_eq!(
        heap.slot(heap.slot(plain, 1), 0),
        Oop::small_integer(41).unwrap()
    );
    let escaped = heap.slot(holder, 0);
    assert!(!heap.in_local_space(escaped));
    assert_eq!(heap.slot(escaped, 0), Oop::small_integer(23).unwrap());
    let w = heap.worker();
    assert_eq!(heap.object_id(w, escaped).unwrap(), id, "the ID kept");
    assert_eq!(heap.local_space().top(), 0, "space 3 emptied");
    let counters = heap.local_counters();
    assert_eq!(counters.stops, 1);
    // The three reached objects' words: 4 + 3 + 3 (two header words each).
    assert_eq!(counters.stop_words, 10, "{counters:?}");
    // The domain goes on in a fresh chunk.
    let fresh = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    assert!(heap.is_plain_local(fresh));
    heap.local_detach();
}

/// ADR-023's weak objects and ephemerons over space 3 in a compaction (slice WS-Y4): a weak slot
/// naming an unreached escaped object cleared, a reached one followed to its copy; an ephemeron
/// whose key is an unreached escaped object cleared, one whose key something else reaches kept.
#[test]
fn a_compaction_clears_and_follows_weak_referents_and_keys_in_space_3() {
    let _serial = serial();
    let (mut heap, class, holder) = compacting_heap();
    let weak_class = define(&mut heap, Format::Weak);
    let eph_class = define(&mut heap, Format::Ephemeron);
    let w = heap.worker();
    let weak = heap
        .alloc(
            w,
            &mut RootSet::new(),
            AllocRequest::new(weak_class, Format::Weak, 2),
        )
        .unwrap();
    let mut ephemerons = Vec::new();
    for _ in 0..2 {
        ephemerons.push(
            heap.alloc(
                w,
                &mut RootSet::new(),
                AllocRequest::new(eph_class, Format::Ephemeron, 2),
            )
            .unwrap(),
        );
    }
    heap.local_attach(71);
    let dead = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    let live = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(live, 0, Oop::small_integer(5).unwrap());
    let dead_key = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    let live_key = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    let value = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    heap.set_slot_as::<Engaged>(value, 0, Oop::small_integer(9).unwrap());
    heap.set_slot(weak, 0, dead);
    heap.set_slot(weak, 1, live);
    heap.set_slot(ephemerons[0], 0, dead_key);
    heap.set_slot(ephemerons[0], 1, value);
    heap.set_slot(ephemerons[1], 0, live_key);
    heap.set_slot(ephemerons[1], 1, value);
    heap.set_slot_as::<Engaged>(holder, 0, live);
    heap.set_slot_as::<Engaged>(holder, 1, live_key);
    let mut roots = RootSet::new();
    roots.push(holder);
    roots.push(weak);
    roots.push(ephemerons[0]);
    roots.push(ephemerons[1]);
    let before = heap.stats().compactions;
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, before + 1);
    let (holder, weak, cleared, kept) = (roots[0], roots[1], roots[2], roots[3]);
    assert_eq!(heap.slot(weak, 0), heap.nil());
    let live = heap.slot(weak, 1);
    assert_eq!(live, heap.slot(holder, 0));
    assert!(!heap.in_local_space(live));
    assert_eq!(heap.slot(live, 0), Oop::small_integer(5).unwrap());
    assert_eq!(
        heap.slot(cleared, 0),
        heap.nil(),
        "the unreached key's ephemeron"
    );
    assert_eq!(heap.slot(cleared, 1), heap.nil());
    assert_eq!(
        heap.slot(kept, 0),
        heap.slot(holder, 1),
        "the reached key followed"
    );
    let value = heap.slot(kept, 1);
    assert!(!heap.in_local_space(value));
    assert_eq!(heap.slot(value, 0), Oop::small_integer(9).unwrap());
    assert_eq!(heap.local_space().top(), 0);
    heap.local_detach();
}

/// The compaction's evacuation keeps A.8's one layout at any thread count (slice WS-Y4): the
/// tail holds space 3's reached objects in its address order, so that the heap after a
/// compaction at four threads is the heap after one at one thread, word for word.
#[test]
fn a_compaction_with_space_3_lays_out_alike_at_any_thread_count() {
    let _serial = serial();
    let layout = |threads: u32| {
        let mut heap = crate::with_local_config(small_budget(), || {
            Heap::new(HeapConfig {
                initial_words: 1 << 18,
                max_words: 1 << 22,
                low_latency: true,
                compaction: crate::Compaction::Always,
                copy_threads: threads,
                ..HeapConfig::default()
            })
        });
        let class = define(&mut heap, Format::Pointers);
        let w = heap.worker();
        let holder = heap
            .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 64))
            .unwrap();
        heap.local_attach(81);
        let mut previous = holder;
        for k in 0..64 {
            let a = heap.alloc_local(AllocRequest::pointers(class, 3)).unwrap();
            heap.set_slot_as::<Engaged>(a, 0, Oop::small_integer(k).unwrap());
            if k % 3 == 0 {
                heap.set_slot_as::<Engaged>(holder, k as usize, a);
            } else {
                heap.set_slot_as::<Engaged>(previous, 1, a);
            }
            previous = a;
            heap.alloc_local(AllocRequest::pointers(class, 5)).unwrap();
        }
        let mut roots = RootSet::new();
        roots.push(holder);
        heap.collect(&mut [&mut roots]);
        heap.local_detach();
        let space = heap.active_space();
        (0..space.top())
            .map(|i| space.load(i))
            .collect::<Vec<u64>>()
    };
    assert_eq!(layout(1), layout(4));
}

/// C.3 (ii) with the escaped bit (slice WS-Y4): a store into a plain holder of the running
/// domain whose granule's entry is LX — it holds an escaped object, an adopted orphan's or the
/// domain's own — is answered inline, the holder's escaped bit clear; into the escaped object of
/// that granule it takes the out-of-line path, which escapes the value.
#[test]
fn an_lx_granule_s_plain_holder_answers_inline() {
    let _serial = serial();
    let (mut heap, class, holder) = local_heap(small_budget());
    heap.local_attach(91);
    let escaped = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let plain = heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.set_slot_as::<Engaged>(holder, 0, escaped);
    assert!(!heap.is_plain_local(escaped) && heap.is_plain_local(plain));
    let w = heap.local_index(plain);
    let own = u64::from(heap.running_domain().get());
    assert_eq!(heap.local.owner_of(w), own | OWNER_LX, "the granule is LX");
    let value = heap.alloc_local(AllocRequest::pointers(class, 1)).unwrap();
    assert_eq!(
        entries(|| heap.set_slot_as::<Engaged>(plain, 0, value)),
        0,
        "a plain holder in an LX granule: inline"
    );
    assert!(heap.is_plain_local(value));
    assert_eq!(
        entries(|| heap.set_slot_as::<Engaged>(escaped, 0, value)),
        1,
        "the escaped holder: out of line"
    );
    assert!(!heap.is_plain_local(value), "the value escaped");
    heap.local_detach();
}

/// The per-allocation counts are the worker's (the review RV-Y4's S2): a local allocation and a
/// route's global allocation write no shared counter; the handle's read adds them, as its refills,
/// collections, detach, parks and waits do.
#[test]
fn the_allocation_counts_are_the_worker_s_until_a_slow_point() {
    let _serial = serial();
    let (mut heap, class, _holder) = local_heap(small_budget());
    heap.local_attach(92);
    // The first allocation refills the domain's chunk, a slow point.
    heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    let before = SharedHeap::local_counters(&heap);
    heap.alloc_local(AllocRequest::pointers(class, 2)).unwrap();
    heap.alloc_local(AllocRequest::pointers(class, 3)).unwrap();
    heap.local_note_global(3, &AllocRequest::pointers(class, 4));
    let shared = SharedHeap::local_counters(&heap);
    assert_eq!(
        (shared.objects, shared.words, shared.global_words[3]),
        (before.objects, before.words, before.global_words[3]),
        "no shared counter written per allocation"
    );
    let read = heap.local_counters();
    assert_eq!(read.objects, before.objects + 2);
    assert_eq!(read.words, before.words + 4 + 5);
    assert_eq!(read.global_words[3], before.global_words[3] + 6);
    heap.local_detach();
}

/// ADR-032 E.11.7's F3 (a) (slice WS-LS0; the forcing test of E.11.8): four domains on four
/// workers refused at once — space 3 carved out — ask the global stop together, and one stop is
/// led: the others park through it and carve again, which succeeds. On main c52e00f6 each call
/// led a stop of its own, four in all, the last three freeing nothing.
#[test]
fn four_domains_refused_at_once_lead_one_stop() {
    let _serial = serial();
    const WORKERS: u32 = 4;
    let mut h0 = crate::with_local_config(small_budget(), || {
        Heap::new(HeapConfig {
            workers: WORKERS,
            low_latency: true,
            ..HeapConfig::fixed(1 << 16)
        })
    });
    let class = define(&mut h0, Format::Pointers);
    let shared = std::sync::Arc::clone(h0.shared());
    let before = shared.collections();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(WORKERS as usize));
    let mut handles = vec![h0];
    for k in 1..WORKERS {
        handles.push(std::sync::Arc::clone(&shared).attach(crate::WorkerId(k)));
    }
    let threads: Vec<_> = handles
        .into_iter()
        .enumerate()
        .map(|(k, mut h)| {
            let barrier = std::sync::Arc::clone(&barrier);
            std::thread::spawn(move || {
                h.register_idle_thread();
                h.local_attach(60 + k as u64);
                // Worker 0's domain carves space 3 out to the allocation bound; then every domain
                // is refused.
                if k == 0 {
                    while h.alloc_local(AllocRequest::pointers(class, 1000)).is_ok() {}
                }
                barrier.wait();
                let refused = h.alloc_local(AllocRequest::pointers(class, 1000));
                assert_eq!(refused.err(), Some(LocalRefused::Full), "domain {k}");
                barrier.wait();
                let mut roots = RootSet::new();
                let led = h.collect_for_local_space(&mut [&mut roots]);
                let fresh = h.alloc_local(AllocRequest::pointers(class, 1000));
                assert!(fresh.is_ok(), "domain {k} carves after the stop");
                h.local_detach();
                led
            })
        })
        .collect();
    let led: Vec<bool> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(shared.collections() - before, 1, "one stop, not four");
    assert_eq!(led.iter().filter(|&&l| l).count(), 1, "{led:?}");
}

/// ADR-032 E.11.7's F3 (b) (slice WS-LS0; the forcing test of E.11.8): a domain whose chunk, its
/// size doubled towards the budget, is larger than the room left below the allocation bound takes
/// the room's whole granules before it is refused, as the TLAB's last chunk does. On main c52e00f6
/// the carve was refused with room left: at this heap, about 22 granules of room, chunks of 1, 2,
/// 4 and 8 granules carved and the 16-granule one refused, nearly 7 granules left.
#[test]
fn a_domain_fills_the_room_before_it_stops() {
    let _serial = serial();
    let mut heap = Heap::new(HeapConfig {
        low_latency: true,
        ..HeapConfig::fixed(90_000)
    });
    let class = define(&mut heap, Format::Pointers);
    heap.local_attach(70);
    let mut refused = None;
    for _ in 0..1_000 {
        if let Err(e) = heap.alloc_local(AllocRequest::pointers(class, 1000)) {
            refused = Some(e);
            break;
        }
    }
    assert_eq!(refused, Some(LocalRefused::Full));
    let room = heap
        .allocation_bound()
        .saturating_sub(heap.active_space().top());
    let left = room.saturating_sub(heap.local_space().top());
    assert!(
        left < GRANULE_WORDS,
        "{left} words left of a room of {room} when the domain stopped"
    );
    heap.local_detach();
}
