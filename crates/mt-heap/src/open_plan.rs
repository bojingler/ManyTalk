//! **The open plan** (§28.3; slice WS-LY1): how a holder that keeps a slot number, or a frame that
//! keeps its code's bytecodes, beside an object learns what a change of a class's layout made of
//! them.
//!
//! A change visits every root once with its plan open on the leader's thread, the world stopped and
//! nothing moved yet. A holder translates in its [`Roots::trace`](crate::Roots::trace), where it
//! hands out the object: the one place that knows both. In every other visit no plan is open, and
//! [`slot`] answers [`Now::Same`], [`bytecodes`] `None`.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::sync::Arc;

use mt_core::Oop;
use mt_core::reshape::ReshapePlan;

use crate::SharedHeap;

/// The slot of a compiled method and of a compiled block that holds its bytecodes
/// (`mt_bytecode::layout`'s `method::BYTECODES` and `block::BYTECODES`, which this crate can't
/// name): all that the heap knows of a code object's slots.
const BYTECODES: usize = 6;

thread_local! {
    /// Apart from the plan, for the look that every other visit takes.
    static IS_OPEN: Cell<bool> = const { Cell::new(false) };
    static PLAN: RefCell<Option<(Arc<SharedHeap>, ReshapePlan)>> = const { RefCell::new(None) };
}

/// Where a slot is once the plan is carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// Where it was.
    Same,
    /// At this place, counted from 0 over the named slots and on over the indexed ones.
    At(usize),
    /// Nowhere: its variable is removed.
    Gone,
}

/// Whether a plan is open on this thread: what a holder of many entries asks once, before it asks
/// [`slot`] for each of them.
#[inline]
pub fn is_open() -> bool {
    IS_OPEN.get()
}

/// Where the slot `slot` of `object` is under the open plan; [`Now::Same`] where no plan is open,
/// and for an object whose class the plan leaves alone.
pub fn slot(object: Oop, slot: usize) -> Now {
    if !is_open() || !object.is_reference() {
        return Now::Same;
    }
    PLAN.with_borrow(|open| {
        let Some((heap, plan)) = open else {
            return Now::Same;
        };
        let h0 = heap.header0(object);
        // A stand-in carries its remote object's class and none of its slots.
        match plan.map(h0.class_index()).filter(|_| !h0.remote()) {
            None => Now::Same,
            Some(map) => match map.physical(slot) {
                Some(new) if new == slot => Now::Same,
                Some(new) => Now::At(new),
                None => Now::Gone,
            },
        }
    })
}

/// What the compiled method or block `code` holds as its bytecodes at this moment, while a plan is
/// open; `None` where none is, or `code` is no reference. A native frame names the method that its
/// primitive belongs to and runs no bytecodes of it: it doesn't ask.
pub fn bytecodes(code: Oop) -> Option<Oop> {
    if !is_open() || !code.is_reference() {
        return None;
    }
    PLAN.with_borrow(|open| open.as_ref().map(|(heap, _)| heap.slot(code, BYTECODES)))
}

/// The plan open on this thread, until this is dropped ([`open`]).
#[derive(Debug)]
#[must_use = "the plan is open as long as this lives"]
pub struct Open {
    /// The thread's own: it is not sent to another.
    _here: PhantomData<*const ()>,
}

/// Opens `plan` for objects of `heap` on this thread. For the visit of a change's roots, by the
/// leader of its stop, and for the tests of the holders.
///
/// # Panics
///
/// When a plan is open on this thread.
pub fn open(heap: &Arc<SharedHeap>, plan: &ReshapePlan) -> Open {
    assert!(!is_open(), "one open plan a thread");
    PLAN.set(Some((Arc::clone(heap), plan.clone())));
    IS_OPEN.set(true);
    Open { _here: PhantomData }
}

impl Drop for Open {
    fn drop(&mut self) {
        IS_OPEN.set(false);
        PLAN.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
    use mt_core::reshape::{LayoutChange, SlotMap, Var};
    use mt_core::{Branch, ClassIndex, Format};

    /// A heap with a class of the slots a b and indexed ones, one that a plan leaves alone, and the
    /// plan that puts c first and takes a out: b stays at 1.
    fn changed() -> (Heap, [ClassIndex; 2], ReshapePlan) {
        let heap = Heap::new(HeapConfig::default());
        let [class, other] = [2, 0].map(|instance_size| {
            let record = ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size,
                superclass: None,
                descriptor: None,
            };
            heap.classes_mut().define(record).unwrap()
        });
        let layout = |names: &[&str]| names.iter().map(|&n| Var::new(class, n)).collect();
        let map = SlotMap::of(LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: layout(&["a", "b"]),
            new: layout(&["c", "b", "d"]),
            renamed: Vec::new(),
        });
        let classes = heap.classes().len();
        let plan = ReshapePlan::new(vec![map.unwrap()], classes, 0).unwrap();
        (heap, [class, other], plan)
    }

    #[test]
    fn a_slot_is_translated_while_the_plan_is_open() {
        let (mut heap, [class, other], plan) = changed();
        let (w, mut roots) = (heap.worker(), RootSet::new());
        let mut new = |class| {
            let request = AllocRequest::pointers(class, 4);
            let object = heap.alloc(w, &mut roots, request).unwrap();
            roots.push(object);
            object
        };
        let (object, apart) = (new(class), new(other));
        let all = |object| [0, 1, 2, 3].map(|k| slot(object, k));
        assert_eq!(all(object), [Now::Same; 4]);
        let open = open(heap.shared(), &plan);
        assert!(is_open());
        assert_eq!(all(object), [Now::Gone, Now::Same, Now::At(3), Now::At(4)]);
        assert_eq!(all(apart), [Now::Same; 4]);
        assert_eq!(all(Oop::small_integer(7).unwrap()), [Now::Same; 4]);
        // Another thread has no open plan.
        let elsewhere = std::thread::spawn(move || (is_open(), slot(object, 0)));
        assert_eq!(elsewhere.join().unwrap(), (false, Now::Same));
        drop(open);
        assert!(!is_open());
        assert_eq!(all(object), [Now::Same; 4]);
    }

    #[test]
    fn a_stand_in_keeps_what_it_has() {
        let (mut heap, [class, _], plan) = changed();
        let (w, mut roots) = (heap.worker(), RootSet::new());
        let request = AllocRequest::bytes(class, mt_core::layout::stand_in::SIZE);
        let stand_in = heap.alloc(w, &mut roots, request).unwrap();
        heap.seal_stand_in(stand_in, 1);
        let _open = open(heap.shared(), &plan);
        assert_eq!(slot(stand_in, 0), Now::Same);
    }

    #[test]
    fn a_frame_finds_what_its_code_holds_now() {
        let (mut heap, [_, other], plan) = changed();
        let (w, mut roots) = (heap.worker(), RootSet::new());
        let code = AllocRequest::new(other, Format::CompiledCode, 8);
        let code = heap.alloc(w, &mut roots, code).unwrap();
        let [old, new] = [1, 2].map(|k| Oop::small_integer(k).unwrap());
        heap.set_slot(code, BYTECODES, old);
        assert_eq!(bytecodes(code), None);
        let _open = open(heap.shared(), &plan);
        assert_eq!(bytecodes(code), Some(old));
        heap.set_slot(code, BYTECODES, new);
        assert_eq!(bytecodes(code), Some(new));
        assert_eq!(bytecodes(Oop::NULL), None);
    }

    #[test]
    fn a_panic_closes_the_plan() {
        let (heap, _, plan) = changed();
        let inside = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _open = open(heap.shared(), &plan);
            panic!("while it is open");
        }));
        assert!(inside.is_err() && !is_open());
        drop(open(heap.shared(), &plan));
    }

    #[test]
    #[should_panic(expected = "one open plan a thread")]
    fn a_second_plan_is_refused() {
        let (heap, _, plan) = changed();
        let _first = open(heap.shared(), &plan);
        let _second = open(heap.shared(), &plan);
    }
}
