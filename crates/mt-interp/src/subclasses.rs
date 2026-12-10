//! A class's `SUBCLASSES` Array at run time (slice WS-K81; the size audit's F20; ADR-021 L.12 as
//! the slice's notes amend it): grown by doubling, with spare room, where every publication used to
//! copy the whole Array with one entry more.
//!
//! **The form.** `class_object::SUBCLASSES` holds `nil` or an Array whose leading entries are the
//! direct subclasses in the order they were linked and whose other entries are `nil` — the
//! spare room. The count is the index of the first `nil` (`count`, a binary search): an entry
//! is a class object, never `nil`, and once written it never changes, since nothing unlinks a
//! class — `classBind` and `publish_new_class` append, and neither a removal (`globalRemove`
//! unbinds the name and leaves the class linked) nor a new version (the old class stays linked,
//! retired, §28.6.6) touches the Array. An exact Array — what the image builder writes
//! (`mt_boot`'s lowering), what `mt_boot::live` gives a new class (empty), what every saved image
//! holds (`mt_boot::save_heap` trims the spare room before the save) — is the form with no room.
//! The class object's slots, size and header are unchanged.
//!
//! **A publication** (under the world stop, ADR-015 H7): the new entry is stored in place at the
//! count when there is room (`Append::InPlace`); when the Array is full, the publisher has
//! allocated outside the stop an Array of twice the count (`growth`, at least
//! [`INITIAL_CAPACITY`]), and under the stop the entries are copied into it with the new one and
//! it is published (`Append::Into`): each class costs a constant number of words on average,
//! where loading N classes under one superclass copied O(N²). `plan` decides under the stop
//! before anything is stored, so a preparation another publication made stale is redone with
//! nothing changed. Every store is the heap's own `set_slot` — the store site of ADR-033 B.8 and,
//! in the test build `frozen-verify`, the region's write guard —, as the class table's in-place
//! entries are stored; an Array in the frozen region is never written (it counts as full), and
//! G.1's rule never selects one. The heap keeps no remembered set (ADR-033 G.10): a collection,
//! which runs at a safepoint, never inside the stop, traces the Array and its entries as any
//! other.
//!
//! **What Smalltalk sees: nothing new.** The Arrays are runtime-protected (`Tag::RUNTIME`),
//! unreachable from bytecodes and reflection; `Behavior >> subclasses` and `Behavior class >>
//! subclassesOf:` answer a fresh copy of the counted entries (`behavior_subclasses`), so the size,
//! the order, the printing and every walk (`allSubclasses`, `withAllSubclasses`, the class list
//! of `class_order`) are what they were. The copy is still one published version: the count is
//! read once, before the copy's allocation, and the entries below it never change afterwards,
//! whatever is appended or moved into a larger Array meanwhile.

use mt_core::layout::class_object;
use mt_core::{Format, Oop};
use mt_heap::Heap;

use crate::VmError;
use crate::runtime::rt_slot;

/// The room a first publication into an empty or exact Array gives: an Array of
/// `max(INITIAL_CAPACITY, 2 × count)` entries.
pub const INITIAL_CAPACITY: usize = 4;

/// The `SUBCLASSES` Array of `class`, or `None` when the slot holds `nil` (or anything but a
/// pointer object, which no runtime path writes there).
pub(crate) fn array_of(heap: &Heap, class: Oop) -> Result<Option<Oop>, VmError> {
    let array = rt_slot(heap, class, class_object::SUBCLASSES)?;
    Ok(
        (array.is_reference() && array != heap.nil() && heap.format(array) == Format::Pointers)
            .then_some(array),
    )
}

/// The direct subclasses `array` holds: the index of its first `nil` entry, found by binary search
/// over the entries — the subclasses, then the spare room (the module documentation) —, or its
/// length when it has no room (`class_object::subclass_count`, which the save's trim reads too).
pub(crate) fn count(heap: &Heap, array: Oop) -> usize {
    let nil = heap.nil();
    class_object::subclass_count(heap.len(array), |i| heap.slot(array, i) == nil)
}

/// Whether the entries `from..to` of `array` hold `entry` (plain loads; `to` at most the count).
pub(crate) fn holds(heap: &Heap, array: Oop, entry: Oop, from: usize, to: usize) -> bool {
    (from.min(to)..to).any(|i| heap.slot(array, i) == entry)
}

/// Whether `class` is linked into the `SUBCLASSES` of `superclass`.
pub(crate) fn links(heap: &Heap, superclass: Oop, class: Oop) -> Result<bool, VmError> {
    Ok(match array_of(heap, superclass)? {
        Some(array) => holds(heap, array, class, 0, count(heap, array)),
        None => false,
    })
}

/// What a publication under `owner` prepares outside the stop: the length of a larger Array
/// when the current one has no room — or is `nil`, or lies in the frozen region, never written —,
/// `None` when the entry fits in place.
pub(crate) fn growth(heap: &Heap, owner: Oop) -> Result<Option<usize>, VmError> {
    let Some(array) = array_of(heap, owner)? else {
        return Ok(Some(INITIAL_CAPACITY));
    };
    let n = count(heap, array);
    if n < heap.len(array) && !heap.in_frozen_region(array) {
        return Ok(None);
    }
    Ok(Some((2 * n).max(INITIAL_CAPACITY)))
}

/// How one entry is appended under `owner`, decided under the stop by [`plan`].
#[derive(Clone, Copy, Debug)]
pub(crate) enum Append {
    /// Stored at `at`, the count, in the current Array, which has room there.
    InPlace { array: Oop, at: usize },
    /// The current Array's `at` entries (none for `nil`) copied into `prepared`, the entry stored
    /// after them and `prepared` published in the slot.
    Into {
        current: Option<Oop>,
        at: usize,
        prepared: Oop,
    },
}

/// The append under `owner` as the image stands, with the world stopped: in place when the
/// current Array has room, into `prepared` when it is full and `prepared` is longer than the
/// count, `None` — nothing to store, the caller prepares again — otherwise.
pub(crate) fn plan(
    heap: &Heap,
    owner: Oop,
    prepared: Option<Oop>,
) -> Result<Option<Append>, VmError> {
    let current = array_of(heap, owner)?;
    let at = current.map_or(0, |array| count(heap, array));
    if let Some(array) = current
        && at < heap.len(array)
        && !heap.in_frozen_region(array)
    {
        return Ok(Some(Append::InPlace { array, at }));
    }
    Ok(prepared
        .filter(|prepared| heap.len(*prepared) > at)
        .map(|prepared| Append::Into {
            current,
            at,
            prepared,
        }))
}

/// Stores `entry` as [`plan`] decided, with the world stopped (the heap's `set_slot`: the store
/// site, and the region's write guard in the test build `frozen-verify`).
pub(crate) fn apply(stop: &mut Heap, owner: Oop, entry: Oop, append: Append) {
    match append {
        Append::InPlace { array, at } => stop.set_slot(array, at, entry),
        Append::Into {
            current,
            at,
            prepared,
        } => {
            if let Some(current) = current {
                for i in 0..at {
                    let value = stop.slot(current, i);
                    stop.set_slot(prepared, i, value);
                }
            }
            stop.set_slot(prepared, at, entry);
            stop.set_slot(owner, class_object::SUBCLASSES, prepared);
        }
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{Branch, WorkerId};
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    use super::*;

    /// A heap with one pointer class, `owner` (a class object's sixteen slots) and `entries`
    /// stand-ins for subclasses, every object held in `roots` in that order.
    fn heap_with(entries: usize) -> (Heap, RootSet, mt_core::ClassIndex) {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        for size in std::iter::once(16).chain(std::iter::repeat_n(1, entries)) {
            let oop = heap
                .alloc(WorkerId(0), &mut roots, AllocRequest::pointers(class, size))
                .unwrap();
            roots.push(oop);
        }
        (heap, roots, class)
    }

    fn alloc(heap: &mut Heap, roots: &mut RootSet, class: mt_core::ClassIndex, n: usize) -> Oop {
        let oop = heap
            .alloc(WorkerId(0), roots, AllocRequest::pointers(class, n))
            .unwrap();
        roots.push(oop);
        oop
    }

    /// One publication as `classBind` makes it, with the preparation given: planned, then
    /// applied; `None` when the plan answers that the caller must prepare again.
    fn publish(heap: &mut Heap, owner: Oop, entry: Oop, prepared: Option<Oop>) -> Option<()> {
        let append = plan(heap, owner, prepared).unwrap()?;
        apply(heap, owner, entry, append);
        Some(())
    }

    fn entries(heap: &Heap, owner: Oop) -> (usize, Vec<Oop>) {
        let array = array_of(heap, owner).unwrap().unwrap();
        let n = count(heap, array);
        (
            heap.len(array),
            (0..n).map(|i| heap.slot(array, i)).collect(),
        )
    }

    /// Slice WS-K81: the stale preparation, forced. A writer prepares an Array for a full one
    /// (`growth`), other writers' appends fill the Array that replaced it up to the preparation's
    /// length meanwhile, and the plan answers `None` — nothing stored — so the writer prepares
    /// again, with a collection between, and its append lands after theirs. A full Array with
    /// nothing prepared is planned `None` too; room left is planned in place whatever was
    /// prepared.
    #[test]
    fn a_preparation_other_appends_outgrew_is_planned_again() {
        let (mut heap, mut roots, class) = heap_with(10);
        let at = |roots: &RootSet, i: usize| roots.as_slice()[i];
        let owner = at(&roots, 0);
        assert_eq!(growth(&heap, owner).unwrap(), Some(INITIAL_CAPACITY));
        // Four appends into an empty slot: one growth to four, three in place.
        for i in 1..=4 {
            let owner = at(&roots, 0);
            let prepared = growth(&heap, owner)
                .unwrap()
                .map(|n| alloc(&mut heap, &mut roots, class, n));
            let (owner, entry) = (at(&roots, 0), at(&roots, i));
            publish(&mut heap, owner, entry, prepared).unwrap();
        }
        let owner = at(&roots, 0);
        assert_eq!(entries(&heap, owner).0, 4);
        assert!(
            plan(&heap, owner, None).unwrap().is_none(),
            "full, nothing prepared"
        );
        // The slow writer prepares eight slots for its entry, the tenth stand-in.
        assert_eq!(growth(&heap, owner).unwrap(), Some(8));
        alloc(&mut heap, &mut roots, class, 8);
        let stale_index = roots.as_slice().len() - 1;
        // Meanwhile four others append: one growth to eight, three in place; eight entries.
        for i in 5..=8 {
            let owner = at(&roots, 0);
            let prepared = growth(&heap, owner)
                .unwrap()
                .map(|n| alloc(&mut heap, &mut roots, class, n));
            let (owner, entry) = (at(&roots, 0), at(&roots, i));
            publish(&mut heap, owner, entry, prepared).unwrap();
        }
        let (owner, stale) = (at(&roots, 0), at(&roots, stale_index));
        assert_ne!(heap.slot(owner, class_object::SUBCLASSES), stale);
        let entry = at(&roots, 10);
        assert!(
            publish(&mut heap, owner, entry, Some(stale)).is_none(),
            "eight entries do not leave room for a ninth in the eight slots prepared"
        );
        assert_eq!(entries(&heap, owner).1.len(), 8, "nothing stored");
        // Prepared again, a collection between the preparation and the plan.
        let fresh = match growth(&heap, owner).unwrap() {
            Some(n) => alloc(&mut heap, &mut roots, class, n),
            None => panic!("full"),
        };
        assert_eq!(heap.len(fresh), 16);
        heap.collect(&mut [&mut roots]);
        let fresh = at(&roots, roots.as_slice().len() - 1);
        let (owner, entry) = (at(&roots, 0), at(&roots, 10));
        publish(&mut heap, owner, entry, Some(fresh)).unwrap();
        let expected: Vec<Oop> = [1, 2, 3, 4, 5, 6, 7, 8, 10]
            .iter()
            .map(|&i| at(&roots, i))
            .collect();
        assert_eq!(entries(&heap, at(&roots, 0)), (16, expected));
        // Room left: in place, the stale preparation ignored.
        let (owner, entry, stale) = (at(&roots, 0), at(&roots, 9), at(&roots, stale_index));
        assert!(matches!(
            plan(&heap, owner, Some(stale)).unwrap(),
            Some(Append::InPlace { at: 9, .. })
        ));
        publish(&mut heap, owner, entry, Some(stale)).unwrap();
        assert_eq!(entries(&heap, at(&roots, 0)).1.len(), 10);
    }
}
