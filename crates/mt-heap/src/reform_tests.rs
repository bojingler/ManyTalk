//! The frozen code region's re-form under test (ADR-033 G.7, H.9; slice WS-FC3 and the review of
//! the batch of slices WS-FC3 and WS-FC4): an image of the copy's test heap ([`fixture`]) with
//! many methods in an array the holder names, two weak objects of two treatments naming late
//! ones, loaded with the region formed. Dropping the early methods from the array — and noting
//! each as an install's removal would (`SharedHeap::note_code_replaced`) — leaves them dead in the
//! region, so that a re-form reclaims them and slides every later region object down:
//!
//! - the re-form by the serial copy (`Copier`, `HeapConfig::copy_threads` 0) and by the parallel
//!   copy at 1, 4 and 8 threads: the same graph through the region's objects, the same region,
//!   every reference mapped — the holder's, the weak objects' (the weak pass), the IDs — (M1, m3);
//! - the mark at more than one thread where the copy threads take the job slot's seats (m1);
//! - the heap rule reading the copy's own pause, a re-form's phases left out (m2);
//! - under a ceiling, the trigger gated by the estimate of the region's garbage: no mark where the
//!   estimate cannot cover B.2's shortfall, and a re-form that passes where it does (m4).
//!
//! The heap verifier runs after every collection (the test builds), the region included (G.8).

use std::time::Duration;

use mt_core::layout::{special_objects, well_known_classes};
use mt_core::{Branch, Format, Oop, Tag};

use crate::copy_tests::{KEPT, classes, config};
use crate::frozen_tests::fingerprint;
use crate::slide_tests::fixture;
use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, ImageMeta, RootSet};

/// A method's slots (its `CLASS` slot 0 an outward reference).
const METHOD_SLOTS: usize = 12;
/// The persisted root after the fixture's five: the holder.
const HOLDER: usize = 5;
/// The holder's slots: the method array, an allocation-weak and an application-weak object.
const AT_METHODS: usize = 0;
const AT_WEAK_ALLOCATION: usize = 1;
const AT_WEAK_APPLICATION: usize = 2;

/// The image: the fixture, its own `nil`, `CompiledMethod`'s class object among the well-known
/// classes, `methods` methods in the holder's array, and two weak objects naming the last method
/// and the middle one. An ID on the last method.
fn image(methods: usize) -> Vec<u8> {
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
    let well_known = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::pointers(c.pointers, well_known_classes::COMPILED_BLOCK + 1),
    );
    let method_class = heap
        .classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: roots[method_class_object],
            format: Format::CompiledCode,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .unwrap();
    let first = roots.len();
    for _ in 0..methods {
        alloc(
            &mut heap,
            &mut roots,
            AllocRequest::new(method_class, Format::CompiledCode, METHOD_SLOTS),
        );
    }
    let array = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::pointers(c.pointers, methods),
    );
    let weak_allocation = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.weak, Format::Weak, 2).with_tag(Tag::RUNTIME),
    );
    let weak_application = alloc(
        &mut heap,
        &mut roots,
        AllocRequest::new(c.weak, Format::Weak, 2).with_tag(Tag(5)),
    );
    let holder = alloc(&mut heap, &mut roots, AllocRequest::pointers(c.pointers, 3));
    let o = |k: usize| roots[k];
    let nil = heap.nil();
    heap.set_slot(o(1), special_objects::WELL_KNOWN_CLASSES, o(well_known));
    for k in 0..heap.len(o(well_known)) {
        heap.set_slot(o(well_known), k, nil);
    }
    heap.set_slot(
        o(well_known),
        well_known_classes::COMPILED_METHOD,
        o(method_class_object),
    );
    for i in 0..methods {
        let m = o(first + i);
        for k in 0..METHOD_SLOTS {
            heap.set_slot(m, k, Oop::small_integer(k as i64).unwrap());
        }
        heap.set_slot(m, 0, o(method_class_object));
        heap.set_slot(o(array), i, m);
    }
    for weak in [weak_allocation, weak_application] {
        heap.set_slot(o(weak), 0, o(first + methods - 1));
        heap.set_slot(o(weak), 1, o(first + methods / 2 + 1));
    }
    let h = o(holder);
    heap.set_slot(h, AT_METHODS, o(array));
    heap.set_slot(h, AT_WEAK_ALLOCATION, o(weak_allocation));
    heap.set_slot(h, AT_WEAK_APPLICATION, o(weak_application));
    heap.object_id(w, o(first + methods - 1)).unwrap();
    roots.oops = vec![o(0), o(1), o(2), o(3), o(4), h];
    heap.commit_attempt(KEPT, None).unwrap();
    heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap()
}

/// The image loaded as `config` says, with the region formed.
fn load(image: &[u8], config: HeapConfig) -> Option<(Heap, RootSet)> {
    let loaded = Heap::load_configured(
        image,
        HeapConfig {
            frozen: true,
            ..config
        },
    )
    .ok()?;
    let mut roots = RootSet::new();
    roots.extend(loaded.roots.iter().copied());
    Some((loaded.heap, roots))
}

/// Method `i` of the holder's array.
fn method(heap: &Heap, roots: &RootSet, i: usize) -> Oop {
    heap.slot(heap.slot(roots[HOLDER], AT_METHODS), i)
}

/// Drops the methods `range` from the holder's array, each noted as an install's removal notes it.
fn drop_methods(heap: &mut Heap, roots: &RootSet, range: std::ops::Range<usize>) {
    let array = heap.slot(roots[HOLDER], AT_METHODS);
    let nil = heap.nil();
    for i in range {
        let m = heap.slot(array, i);
        heap.note_code_replaced(m);
        heap.set_slot(array, i, nil);
    }
}

const METHODS: usize = 4000;

/// M1, m3 (the batch review): a re-form after the early half of the methods died, by `Copier`
/// and by the parallel copy at 1, 4 and 8 threads — the dead methods reclaimed, the later ones slid
/// down and every reference to them mapped: the holder's array (the copy's `fwd`), both weak
/// objects' slots (the weak pass of either treatment), the last method's ID; the same graph and the
/// same region at every count, and a collection after it alike.
#[test]
fn a_re_form_maps_every_reference_by_the_serial_copy_and_the_parallel_one_alike() {
    let bytes = image(METHODS);
    let mut graphs = Vec::new();
    for threads in [0, 1, 4, 8] {
        let (mut heap, mut roots) = load(&bytes, config(threads)).unwrap();
        let code = heap.frozen_code();
        assert!(code.formed && code.objects > METHODS, "{code:?}");
        let last = method(&heap, &roots, METHODS - 1);
        let w = heap.worker();
        let id = heap.object_id(w, last).unwrap();
        drop_methods(&mut heap, &roots, 0..METHODS / 2);
        heap.collect_code_garbage(&mut [&mut roots]);
        let after = heap.frozen_code();
        assert_eq!(after.reforms.count, 1, "{threads}: {after:?}");
        assert!(
            after.reforms.reclaimed_words >= (METHODS / 2 * (METHOD_SLOTS + 2)) as u64,
            "{threads}: the dropped methods reclaimed: {after:?}"
        );
        assert!(after.words < code.words, "{threads}");
        let moved = method(&heap, &roots, METHODS - 1);
        assert_ne!(moved, last, "{threads}: the last method slid down");
        assert!(heap.shared.in_region(moved), "{threads}");
        for at in [AT_WEAK_ALLOCATION, AT_WEAK_APPLICATION] {
            let weak = heap.slot(roots[HOLDER], at);
            assert_eq!(
                heap.slot(weak, 0),
                moved,
                "{threads}: the weak pass maps a region referent"
            );
            assert_eq!(
                heap.slot(weak, 1),
                method(&heap, &roots, METHODS / 2 + 1),
                "{threads}"
            );
        }
        assert_eq!(heap.object_id(w, moved).unwrap(), id, "{threads}: the ID");
        let graph = fingerprint(&heap, &roots);
        heap.collect(&mut [&mut roots]);
        assert_eq!(
            fingerprint(&heap, &roots),
            graph,
            "{threads}: a collection after it"
        );
        graphs.push((threads, graph, after.words, after.objects));
    }
    for (threads, graph, words, objects) in &graphs[1..] {
        assert_eq!(
            (graph, words, objects),
            (&graphs[0].1, &graphs[0].2, &graphs[0].3),
            "the parallel copy at {threads} threads against Copier"
        );
    }
}

/// Slice WS-LY2 (G.4's amendment): what the one writer besides the collector stores into the region
/// is there after every kind of collection and after a re-form that moved the objects it stored
/// into, and the value follows wherever the collection puts it. The heap verifier and, in the build
/// `frozen-verify`, the region's, look at each.
#[test]
fn what_is_patched_into_the_region_follows_every_collection() {
    /// The slot of a method's bytecodes.
    const SLOT: usize = 6;
    type Collect = fn(&mut Heap, &mut RootSet);
    let copy: Collect = |heap, roots| heap.collect(&mut [roots]);
    let slide: Collect = |heap, roots| heap.collect_by_slide_oracle(&mut [roots]);
    let reform: Collect = |heap, roots| heap.collect_code_garbage(&mut [roots]);
    let bytes = image(METHODS);
    let patched = [METHODS / 2 + 1, METHODS - 1, METHODS - 2];
    for (threads, compact) in [(0, false), (1, false), (4, false), (1, true), (4, true)] {
        let config = if compact {
            crate::compact_tests::compacting(threads)
        } else {
            config(threads)
        };
        let (mut heap, mut roots) = load(&bytes, config).unwrap();
        let (w, class) = (heap.worker(), classes(&heap).bytes);
        let outward = heap.frozen_code().outward_slots;
        let replaced = heap.code_replaced_words();
        for round in 0..3u8 {
            // Each object gets another value each time, the slot listed once.
            let values: Vec<usize> = (patched.iter().zip(0u8..))
                .map(|(_, k)| {
                    let value = heap.alloc(w, &mut roots, AllocRequest::bytes(class, 3));
                    let value = value.unwrap();
                    heap.set_bytes(value, &[round, k, 7]);
                    roots.push(value);
                    roots.len() - 1
                })
                .collect();
            let patches: Vec<(Oop, usize, Oop)> = (patched.iter().zip(&values))
                .map(|(&i, &value)| (method(&heap, &roots, i), SLOT, roots[value]))
                .collect();
            let mut stop = heap.stop_world(&mut [&mut roots]);
            stop.patch_region(&patches);
            drop(stop);
            // From here on the region's slots alone hold them.
            roots.oops.truncate(HOLDER + 1);
            for collect in [copy, slide, reform, copy] {
                if round == 1 {
                    drop_methods(&mut heap, &roots, 0..METHODS / 4);
                }
                collect(&mut heap, &mut roots);
                for (&i, k) in patched.iter().zip(0u8..) {
                    let m = method(&heap, &roots, i);
                    assert!(heap.shared.in_region(m));
                    let value = heap.slot(m, SLOT);
                    assert!(!heap.shared.in_region(value), "it stays outside");
                    assert_eq!(heap.bytes(value), [round, k, 7], "{threads} {compact}");
                }
                let dropped = if round == 0 { 0 } else { METHODS / 4 };
                let listed = heap.frozen_code().outward_slots;
                let expected = outward + patched.len() - dropped;
                // A dropped method's slots go with the re-form that reclaims it.
                assert!(
                    listed == expected || (round == 1 && listed == expected + dropped),
                    "{listed}, not {expected}"
                );
            }
        }
        assert_eq!(
            heap.code_replaced_words(),
            replaced,
            "no value was in the region"
        );
    }
}

/// What [`crate::WorldStop::patch_region`] refuses: an object outside the region, and a value in it.
#[test]
fn a_patch_from_or_to_the_wrong_side_is_refused() {
    let bytes = image(METHODS);
    for (inside, expected) in [
        (false, "is not in the region"),
        (true, "is not in the active semispace"),
    ] {
        let (mut heap, mut roots) = load(&bytes, config(1)).unwrap();
        let holder = roots[HOLDER];
        let m = method(&heap, &roots, 0);
        let patch = if inside {
            (m, 6, m)
        } else {
            (holder, 0, holder)
        };
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut stop = heap.stop_world(&mut [&mut roots]);
            stop.patch_region(&[patch]);
        }));
        let text = refused.unwrap_err();
        let text = text.downcast_ref::<String>().expect("a formatted text");
        assert!(text.contains(expected), "{text}");
    }
}

/// m1 (the batch review): with copy threads made, the re-form's mark is shared — the leader is
/// counted before the job is offered, so that a helper that finds no work yet waits for it — and
/// more than one thread scans an object in it, also where the leader comes to its own job after
/// its helpers (5 ms late here: before the fix the first helper in, finding no work, ended the
/// mark and the leader marked alone).
#[test]
fn the_re_forms_mark_runs_at_more_than_one_thread() {
    let bytes = image(40_000);
    let (mut heap, mut roots) = load(&bytes, config(4)).unwrap();
    heap.collect(&mut [&mut roots]);
    assert!(heap.copy_threads_created() > 0, "the copy threads are made");
    crate::reform::delay_reforms_here(Some(Duration::from_millis(5)));
    let mut most = 0;
    for _ in 0..10 {
        heap.collect_code_garbage(&mut [&mut roots]);
        most = most.max(heap.frozen_code().reforms.last_mark_threads);
    }
    crate::reform::delay_reforms_here(None);
    assert!(most > 1, "the mark ran on the leader alone in ten re-forms");
}

/// m2 (the batch review): the heap rule reads the copy's own pause — the re-form's selection,
/// slide, fold and its bookkeeping after the copy are the stop's —, so that a re-form moves no
/// budget: a re-form with 60 ms spent in the fold and 60 after the copy has a stop of at least
/// 120 ms, and the rule's reading leaves both delays out of it.
#[test]
fn a_re_form_moves_no_budget() {
    let bytes = image(METHODS);
    let reform = |delay: Option<Duration>| {
        let (mut heap, mut roots) = load(&bytes, config(1)).unwrap();
        drop_methods(&mut heap, &roots, 0..METHODS / 2);
        crate::reform::delay_reforms_here(delay);
        heap.collect_code_garbage(&mut [&mut roots]);
        crate::reform::delay_reforms_here(None);
        assert_eq!(heap.frozen_code().reforms.count, 1);
        let rule = crate::gc::rule_pause_here().expect("the rule read a pause");
        (rule, heap.stats().last_pause)
    };
    let (rule0, stop0) = reform(None);
    let delay = Duration::from_millis(60);
    let (rule1, stop1) = reform(Some(delay));
    // Each bound within one run (the batch review's n5): two runs' pauses compared moved apart by
    // more than the delays on a loaded machine (194.65 ms without them, 245.33 ms with).
    assert!(
        stop1 >= 2 * delay,
        "the stop's pause holds the re-form's phases: {stop1:?} with two delays of {delay:?}"
    );
    assert!(
        rule1 + 2 * delay <= stop1 + Duration::from_millis(5),
        "the rule read {rule1:?} of a {stop1:?} stop with two delays of {delay:?}: the re-form's \
         phases among it ({rule0:?} and {stop0:?} without the delays)"
    );
}

/// m4 (the integrator's ruling on the batch review): under a ceiling and `auto` the ceiling's
/// trigger marks only where the estimate of the region's garbage — the dropped methods' words —
/// covers B.2's shortfall, and there the re-form's copy passes B.2's test with the garbage counted
/// and runs: the region smaller, nothing declined. The ceilings are scanned down from where the
/// copy fits; above the window no re-form is tried, inside it one runs.
#[test]
fn under_a_ceiling_a_re_form_runs_where_the_estimate_covers_the_shortfall() {
    let bytes = image(20_000);
    let (free, _) = load(&bytes, config(1)).unwrap();
    let region = free.frozen_code().words;
    let image_words = free.used_words() + region;
    drop(free);
    let step = 16_384;
    let mut ceiling = 3 * image_words;
    let (mut gated, mut passed) = (0, 0);
    while ceiling > image_words && (passed == 0 || gated == 0) {
        ceiling -= step;
        let Some((mut heap, mut roots)) = load(
            &bytes,
            HeapConfig {
                copy_threads: 1,
                copy_threads_at_live_words: usize::MAX,
                ..HeapConfig::with_ceiling(ceiling)
            },
        ) else {
            continue;
        };
        drop_methods(&mut heap, &roots, 0..10_000);
        let r = heap.frozen_code().words;
        let estimate = heap.replaced_region_words();
        assert!(
            estimate >= 10_000 * METHOD_SLOTS,
            "the removals are estimated: {estimate}"
        );
        let short = !heap.copy_fits_with_region(1, r);
        let covered =
            heap.copy_fits_with_region(1, (r + heap.reform_table_words()).saturating_sub(estimate));
        if !short {
            continue;
        }
        heap.collect(&mut [&mut roots]);
        let after = heap.frozen_code();
        if covered {
            assert_eq!(after.reforms.count, 1, "{ceiling}: {after:?}");
            assert_eq!(after.reforms.declined, 0, "{ceiling}: {after:?}");
            assert!(after.words < r, "{ceiling}: the region reclaimed");
            assert_eq!(heap.replaced_region_words(), 0, "the estimate starts again");
            passed += 1;
        } else {
            assert_eq!(
                (after.reforms.count, after.reforms.declined),
                (0, 0),
                "{ceiling}: no mark where the estimate cannot cover the shortfall"
            );
            gated += 1;
        }
    }
    assert!(passed > 0, "a ceiling where the re-form passes");
    assert!(
        gated > 0,
        "a ceiling where the estimate keeps the trigger from marking"
    );
}

/// ADR-024 B.6 as amended by slice WS-FC2 (Windows' reservation arm; ADR-033 H.9, D124, D125):
/// the region is a reservation beyond its load's words — [`reservation_words`] of them — committed
/// up to those words alone, its carve's step stopped there; it is counted once in the commit
/// charge, which a heap under a ceiling keeps within it after every collection and records with
/// the region (`last_charge_words`); a re-form that reclaims gives the pages above its new top
/// back, and the commit a fold asks for above the top is granted.
///
/// [`reservation_words`]: crate::frozen::region::reservation_words
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
#[test]
fn on_the_reservation_arm_the_region_is_committed_as_it_fills_and_charged_once() {
    const PAGE: usize = 4096 / 8;
    let bytes = image(METHODS);
    let (free, _) = load(&bytes, config(1)).unwrap();
    let image_words = free.used_words() + free.frozen_code().words;
    drop(free);
    let ceiling = 4 * image_words + (16 << 20) / 8;
    let (mut heap, mut roots) = load(
        &bytes,
        HeapConfig {
            copy_threads: 1,
            copy_threads_at_live_words: usize::MAX,
            ..HeapConfig::with_ceiling(ceiling)
        },
    )
    .unwrap();
    let words = heap.frozen_code().words;
    let region = heap.shared.region_space();
    assert!(words > METHODS, "{words}");
    assert_eq!(
        region.max_words(),
        crate::frozen::region::reservation_words(words),
        "reserved beyond the load's words"
    );
    assert_eq!(region.top(), words);
    assert_eq!(
        region.committed_words(),
        words,
        "committed up to the load's words alone"
    );
    assert_eq!(heap.shared.region_committed_words(), words);
    for round in 0..4 {
        heap.collect(&mut [&mut roots]);
        let st = heap.stats();
        let charge = heap.shared.charge_words();
        assert!(charge <= ceiling, "round {round}: {charge}: {st:?}");
        assert!(charge >= words, "round {round}: the region in the charge");
        assert_eq!(st.last_charge_words as usize, charge, "round {round}");
        assert_eq!(heap.shared.region_committed_words(), words, "round {round}");
    }
    drop_methods(&mut heap, &roots, 0..METHODS / 2);
    heap.collect_code_garbage(&mut [&mut roots]);
    let after = heap.frozen_code();
    assert_eq!(after.reforms.count, 1, "{after:?}");
    assert!(after.words < words, "{after:?}");
    let region = heap.shared.region_space();
    let committed = region.committed_words();
    assert!(
        committed >= after.words && committed <= after.words.next_multiple_of(PAGE),
        "the pages above the new top given back: {committed} for {} words",
        after.words
    );
    let st = heap.stats();
    assert_eq!(st.last_charge_words as usize, heap.shared.charge_words());
    // The fold's commit above the top: granted up to the reservation, the top unchanged.
    assert!(region.commit_region(after.words + 4 * PAGE));
    assert_eq!(region.committed_words(), after.words + 4 * PAGE);
    assert_eq!(region.top(), after.words);
    heap.collect(&mut [&mut roots]);
}
