//! The linked classes sorted by name, kept per code-modification epoch (slice WS-K76; the size
//! audit's F17): what `SystemDictionary >> allClasses` answers and `classNamed:` searches for a
//! name no global binds, where each call sorted every class by name in Smalltalk (2.4 s at
//! application size) and each absent name walked every class.
//!
//! **What it holds.** The linked classes — `Object` and every class its subclasses reach
//! through `SUBCLASSES`, depth first in `Behavior class >> withAllSubclassesOf:`'s order — as
//! class indices, stably sorted by the bytes of their names: byte order is the code-point order
//! of `String >> compare:` (UTF-8 keeps it), and the stable sort keeps classes of one name (a
//! retired version, a class declared at run time and never bound) in the walk's order, as
//! `sorted:` does. Class indices never move and are never reused, so the cache holds no oop and
//! needs no root: an answer reads each class object from the class table afresh.
//!
//! **When it is exact.** The list is computed for a key, the code-modification epoch and the
//! class table's length. Every change of what it lists advances the epoch under a world stop
//! (§28.3, ADR-015 H7): a class's publication (`classBind`, `valueClassDeclare`'s
//! `publish_new_class`, the only writers of `SUBCLASSES` after the build), a new version (a fresh
//! class published under the name), a global rebound (`Object` among them). A class's name is
//! written once, when its class object is made (`mt_boot::live`), and a fresh class takes a fresh
//! class index, which the length catches before it is published; a removal leaves the class
//! linked (ADR-021 C.6). The list is computed while no world stop can run — the walk allocates
//! nothing, so the computing worker reaches no safepoint, and every other worker's change waits
//! for it —, so it is the image's state at the epoch it was read at.
//!
//! **The lock** (the integrator's condition on WS-K76's plan). The mutex is held only to clone
//! the `Arc` out or to swap a computed list in: the walk and the sort run before the lock is
//! taken, and the answer's allocation, a GC point that may wait for a world stop, after it is
//! released, so no worker waits on it while its holder waits for a stop.
//!
//! **Attempts and Level 0.** The list is code metadata, read with trusted loads as
//! `globalKeys` reads the globals table: inside a transaction's attempt a code change is B.10's
//! epoch compare (ADR-019), and no class can be defined or bound inside an attempt (§28.3:
//! code modification is refused there), so the list read in an attempt — cached or computed — is
//! the image's at that epoch, as the Smalltalk walk's would be. Level 0's speculation reads it
//! the same way (ADR-022 E.3: a read is no barrier). Anything the walk does not expect — a
//! linked entry that is no recorded class, a name that is no byte object, `Object` unbound or
//! no class, an entry not runtime-protected (`Tag::RUNTIME`, checked before its slots are read)
//! — answers `None`, and the primitive fails into its Smalltalk body.

use std::sync::{Arc, Mutex};

use mt_core::layout::{class_object, well_known_classes};
use mt_core::{Branch, ClassIndex, Oop, Tag};
use mt_heap::Heap;

use crate::runtime::{rt_bytes, rt_slot};
use crate::{Interpreter, VmError};

/// The linked classes sorted by name for one key (the module's documentation).
#[derive(Clone)]
pub struct ClassOrder {
    /// The code-modification epoch the list was computed at.
    epoch: u64,
    /// The class table's length then.
    table: usize,
    /// The walk's root, `Object`: `classNamed:`'s walk leaves it out (`allSubclassesOf:`).
    pub root: ClassIndex,
    /// The linked classes, stably sorted by name.
    pub classes: Arc<[ClassIndex]>,
}

/// The world's cache of [`ClassOrder`] (`World::class_order`): one list, replaced when its key is
/// no longer the current one.
#[derive(Default)]
pub struct ClassOrderCache {
    current: Mutex<Option<ClassOrder>>,
}

impl ClassOrderCache {
    /// The cached list for the key, cloned out under the lock, which is released before the
    /// caller goes on.
    fn get(&self, epoch: u64, table: usize) -> Option<ClassOrder> {
        let guard = crate::lock(&self.current);
        guard
            .as_ref()
            .filter(|order| order.epoch == epoch && order.table == table)
            .cloned()
    }

    /// Swaps a computed list in.
    fn put(&self, order: ClassOrder) {
        *crate::lock(&self.current) = Some(order);
    }

    /// Touches the lock once, outside any settlement (`World::new`).
    pub(crate) fn touch(&self) {
        drop(crate::lock(&self.current));
    }
}

/// The name bytes of the class at `index`, or `None` when it has no class object or its name is
/// no byte object.
pub fn name_of(heap: &Heap, index: ClassIndex) -> Option<&[u8]> {
    let class = heap.classes().get(index)?.class_object;
    let name = rt_slot(heap, class, class_object::NAME).ok()?;
    if !name.is_reference() || heap.format(name) != mt_core::Format::Bytes {
        return None;
    }
    rt_bytes(heap, name).ok()
}

/// The linked classes sorted by name at the current epoch: the cached list when its key is
/// current, otherwise computed by a walk and kept. `None` when the image is not what the walk
/// expects (the module's documentation), and the primitive fails into its Smalltalk body.
pub fn sorted_linked_classes(
    interp: &Interpreter,
    heap: &Heap,
) -> Result<Option<ClassOrder>, VmError> {
    let epoch = interp.code_epoch();
    let table = heap.classes().len();
    if let Some(order) = interp.world.class_order.get(epoch, table) {
        return Ok(Some(order));
    }
    let Some(order) = compute(interp, heap, epoch, table)? else {
        return Ok(None);
    };
    interp.world.class_order.put(order.clone());
    Ok(Some(order))
}

/// The walk and the sort, without the lock and without allocating from the heap.
fn compute(
    interp: &Interpreter,
    heap: &Heap,
    epoch: u64,
    table: usize,
) -> Result<Option<ClassOrder>, VmError> {
    let Some(object) = interp.global(heap, "Object") else {
        return Ok(None);
    };
    if !object.is_reference() || heap.tag(object) != Tag::RUNTIME {
        return Ok(None);
    }
    let Some(root) = interp.recorded_behavior_index(heap, object) else {
        return Ok(None);
    };
    // Depth first, each class before its subclasses, the subclasses in `SUBCLASSES`' order: an
    // explicit stack, the children pushed last to first. A class reached more often than the
    // table has entries is a cycle no image has; the walk gives up rather than loop.
    let mut walked: Vec<(&[u8], ClassIndex)> = Vec::new();
    let mut stack: Vec<Oop> = vec![object];
    while let Some(class) = stack.pop() {
        if walked.len() > table {
            return Ok(None);
        }
        // A class is runtime-protected: checked before any of its slots is read by trusted
        // access (`primitives::speculative`), `Object` rebound to a look-alike among them.
        if !class.is_reference() || heap.tag(class) != Tag::RUNTIME {
            return Ok(None);
        }
        let Some(index) = interp.recorded_behavior_index(heap, class) else {
            return Ok(None);
        };
        let Some(name) = name_of(heap, index) else {
            return Ok(None);
        };
        walked.push((name, index));
        // The counted entries, the spare room after them left out (slice WS-K81).
        let Some(subclasses) = crate::subclasses::array_of(heap, class)? else {
            continue;
        };
        for k in (0..crate::subclasses::count(heap, subclasses)).rev() {
            stack.push(rt_slot(heap, subclasses, k)?);
        }
    }
    // `sort_by` is stable: classes of one name keep the walk's order.
    walked.sort_by(|a, b| a.0.cmp(b.0));
    let classes: Arc<[ClassIndex]> = walked.iter().map(|&(_, index)| index).collect();
    Ok(Some(ClassOrder {
        epoch,
        table,
        root,
        classes,
    }))
}

/// The first class of `order` other than its root whose name is `== name`, a completed Symbol,
/// in the walk's order among classes of that name — `(Behavior allSubclassesOf: Object) detect:
/// [ :each | (Behavior nameOf: each) == name ]` —: a binary search for the first class of those
/// bytes, then the run of them. A completed Symbol is `==` to every completed Symbol of its
/// spelling (§1.1; slice WS-K76's review: a copy made by `Symbol basicNew:` and completed, no
/// interned Symbol, finds the class as the walk does), so within the run a class matches by its
/// name's bytes when its name is a completed Symbol, as every class's is, or is `name` itself.
/// `None` when there is none.
pub fn first_named(
    interp: &Interpreter,
    heap: &Heap,
    order: &ClassOrder,
    name: Oop,
) -> Result<Option<Oop>, VmError> {
    let bytes = rt_bytes(heap, name)?;
    let classes = &order.classes;
    let start = classes.partition_point(|&index| name_of(heap, index).is_some_and(|n| n < bytes));
    for &index in &classes[start..] {
        if name_of(heap, index) != Some(bytes) {
            break;
        }
        if index == order.root {
            continue;
        }
        let Some(record) = heap.classes().get(index) else {
            continue;
        };
        let own = rt_slot(heap, record.class_object, class_object::NAME)?;
        let completed_symbol =
            interp.is_instance_of_well_known(heap, own, well_known_classes::SYMBOL)
                && heap.branch(own) == Branch::Value
                && heap.is_completed(own);
        if own == name || completed_symbol {
            return Ok(Some(record.class_object));
        }
    }
    Ok(None)
}
