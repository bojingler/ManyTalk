//! The hashed method dictionaries (ADR-039 B option 2, C.1, D; ADR-005's image format 2; slice
//! WS-M1): the one module that finds, inserts, removes, walks and validates the entries of a
//! class's `mt_core::layout::method_dictionary`, shared by the interpreter, the boot's builder and
//! live compiler, the image's readers, the loader and the tests' image builder.
//!
//! # The layout
//!
//! `{ SELECTORS. METHODS. SIZE }`: `SELECTORS` and `METHODS` are parallel pointer Arrays of `2^k`
//! slots, `k ≥ 2` ([`MIN_CAPACITY`]), `SIZE` the count of the entries. A selector lies in the first
//! slot that was free for it from its **home** slot `h & (2^k − 1)` on, cyclically, `h` its identity
//! hash: for a Symbol the semantic hash its `H1` holds from its completion, the key the method
//! cache reads (ADR-026 B.5) — the same after every collection, compaction, re-form and load, so
//! nothing ever rehashes a dictionary for a move. A free slot holds `nil` in both Arrays. No
//! tombstone exists: a removal shifts the entries after it back ([`MethodDictionary::remove`]).
//!
//! **The invariant**, which every function here keeps and the loader checks
//! (`validate_loaded`): no free slot lies between a selector's home and its slot, a selector lies
//! in one slot only, `SIZE` counts the slots taken, and at most two thirds of the slots are taken
//! ([`has_room`]), so that every probe sequence ends.
//!
//! # The load factor and the sizes
//!
//! Two thirds at most ([`capacity_for`], [`has_room`]), and never fewer than a quarter after a
//! removal ([`shrunk_capacity`]): a growth leaves the arrays a third full and a shrinking half
//! full, so that between two rehashes of `n` entries at least `n / 4` installations or removals lie
//! (amortised O(1)), and a dictionary holds at most four slots an entry past the smallest.
//! ADR-039's notes of slice WS-M1 have the counts that chose it over one half.
//!
//! # Concurrency
//!
//! A dictionary is changed with the world stopped (§28.3, ADR-015 H7) or before any other worker
//! reaches it; what a change needs is allocated before the stop. A lookup holds no lock: no
//! safepoint lies inside one. A [`MethodDictionary`] is a view whose oops are stale after the next
//! allocation or safepoint, as any oop is.

use mt_core::layout::{class_object, method_dictionary};
use mt_core::{Branch, ClassIndex, Format, Header0, Header1, Oop};

use crate::SharedHeap;
use crate::classes::ClassTable;
use crate::space::{Shape, shape_at};

/// The slots of the smallest dictionary, `2^2` (ADR-039 B, option 2).
pub const MIN_CAPACITY: usize = 4;

/// Whether `size` entries lie within the load factor, two thirds, of `capacity` slots.
#[inline]
pub const fn has_room(size: usize, capacity: usize) -> bool {
    size.saturating_mul(3) <= capacity.saturating_mul(2)
}

/// The slots of a dictionary made or grown for `size` entries: the least power of two from
/// [`MIN_CAPACITY`] on that [`has_room`] for them, at most three an entry past the smallest.
pub const fn capacity_for(size: usize) -> usize {
    let slots = size.saturating_mul(3).div_ceil(2).next_power_of_two();
    if slots < MIN_CAPACITY {
        MIN_CAPACITY
    } else {
        slots
    }
}

/// The slots a dictionary of `capacity` slots shrinks to where a removal left it `size` entries;
/// `None` while it keeps its arrays: until fewer than a quarter of the slots are taken.
pub const fn shrunk_capacity(size: usize, capacity: usize) -> Option<usize> {
    if capacity > MIN_CAPACITY && size.saturating_mul(4) < capacity {
        Some(capacity_for(size))
    } else {
        None
    }
}

/// An object that is no method dictionary of the layout above: a slot missing, arrays of no equal
/// power of two, a `SIZE` that is no count, or no free slot where the load factor promises one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("malformed method dictionary")
    }
}

impl std::error::Error for Malformed {}

/// Where a probe sequence ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Probe {
    /// The selector's slot, or the first free one of its probe sequence.
    pub slot: usize,
    /// Whether [`slot`](Self::slot) holds the selector.
    pub found: bool,
    /// The slots read, `slot` included: the probes a lookup or an installation costs.
    pub reads: usize,
}

/// What [`MethodDictionary::insert`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inserted {
    /// A new entry.
    Added,
    /// The selector was installed: its method replaced, the old one answered.
    Replaced(Oop),
    /// The selector is new and the arrays have no room ([`has_room`]): nothing written. The caller
    /// prepares larger ones and moves the entries ([`MethodDictionary::move_into`]).
    Full,
}

/// Whether a slot of `SELECTORS` is free: `nil`, or no reference at all.
#[inline]
fn free(held: Oop, nil: Oop) -> bool {
    held == nil || !held.is_reference()
}

/// The one probe: `selector`, a reference other than `nil`, looked for from its home slot on in
/// `capacity` slots read by `load`. `None` where `capacity` is no power of two or the whole table
/// was read without the selector and without a free slot, which the load factor excludes.
#[inline]
fn probe(
    capacity: usize,
    hash: u32,
    selector: Oop,
    nil: Oop,
    load: impl Fn(usize) -> Oop,
) -> Option<Probe> {
    if !capacity.is_power_of_two() {
        return None;
    }
    let mask = capacity - 1;
    let home = hash as usize & mask;
    for n in 0..capacity {
        let slot = home.wrapping_add(n) & mask;
        let held = load(slot);
        let found = held == selector;
        if found || free(held, nil) {
            return Some(Probe {
                slot,
                found,
                reads: n + 1,
            });
        }
    }
    None
}

/// The method the dictionary object `dictionary` holds for `selector`, whose identity hash is
/// `hash`: one probe sequence and, where it finds the selector, one load of `METHODS` — a method
/// cache's miss asks it once a class of the superclass chain, the hash read once for the chain.
/// A selector that is `nil` or no reference, which a send can be handed, is in no dictionary.
#[inline]
pub fn lookup(
    heap: &SharedHeap,
    dictionary: Oop,
    selector: Oop,
    hash: u32,
) -> Result<Option<Oop>, Malformed> {
    let selectors = heap
        .slot_checked(dictionary, method_dictionary::SELECTORS)
        .ok_or(Malformed)?;
    if !selector.is_reference() || selector == heap.nil() {
        return Ok(None);
    }
    let found = heap.probe_selectors(selectors, selector, hash)?;
    if !found.found {
        return Ok(None);
    }
    let methods = heap
        .slot_checked(dictionary, method_dictionary::METHODS)
        .ok_or(Malformed)?;
    heap.slot_checked(methods, found.slot)
        .ok_or(Malformed)
        .map(Some)
}

impl SharedHeap {
    /// [`probe`] over the Array `selectors`: one locate and one header read for the sequence.
    #[inline]
    fn probe_selectors(
        &self,
        selectors: Oop,
        selector: Oop,
        hash: u32,
    ) -> Result<Probe, Malformed> {
        if !selectors.is_reference() {
            return Err(Malformed);
        }
        let (space, i, shape) = self.object(selectors);
        if shape.format != Format::Pointers {
            return Err(Malformed);
        }
        let body = i + shape.body_offset;
        probe(shape.len, hash, selector, self.nil(), |slot| {
            let held = Oop::from_raw(space.load(body + slot));
            // ADR-031 I.2 (measuring build `gc-census`): a load a barrier would see.
            #[cfg(feature = "gc-census")]
            crate::gc_census::load(self, selectors, held, crate::gc_census::Path::Plain);
            held
        })
        .ok_or(Malformed)
    }
}

/// A view of one method dictionary: its object, its two arrays, its count and its slots, read once
/// ([`read`](Self::read)). Its oops are stale after the next allocation or safepoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MethodDictionary {
    object: Oop,
    selectors: Oop,
    methods: Oop,
    size: usize,
    capacity: usize,
}

impl MethodDictionary {
    /// The dictionary `object`, its shape checked: its three slots, two pointer Arrays of one
    /// power of two from [`MIN_CAPACITY`] on, a `SIZE` within the load factor.
    pub fn read(heap: &SharedHeap, object: Oop) -> Result<MethodDictionary, Malformed> {
        let slot = |k: usize| heap.slot_checked(object, k).ok_or(Malformed);
        let selectors = slot(method_dictionary::SELECTORS)?;
        let methods = slot(method_dictionary::METHODS)?;
        let size = slot(method_dictionary::SIZE)?
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(Malformed)?;
        let capacity = pair_capacity(heap, selectors, methods)?;
        if !has_room(size, capacity) {
            return Err(Malformed);
        }
        Ok(MethodDictionary {
            object,
            selectors,
            methods,
            size,
            capacity,
        })
    }

    /// The dictionary of the class or metaclass object `class`; `None` for one without
    /// (`METHOD_DICTIONARY` `nil`).
    pub fn of_class(heap: &SharedHeap, class: Oop) -> Result<Option<MethodDictionary>, Malformed> {
        let object = heap
            .slot_checked(class, class_object::METHOD_DICTIONARY)
            .ok_or(Malformed)?;
        if object.is_null() || object == heap.nil() {
            return Ok(None);
        }
        MethodDictionary::read(heap, object).map(Some)
    }

    /// The dictionary object, `SELECTORS` and `METHODS`: what a caller roots across an allocation.
    pub fn oops(&self) -> [Oop; 3] {
        [self.object, self.selectors, self.methods]
    }

    /// The entries (`SIZE`).
    pub fn size(&self) -> usize {
        self.size
    }

    /// The slots of each array.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Where `selector`'s probe sequence ends.
    pub fn probe(&self, heap: &SharedHeap, selector: Oop) -> Result<Probe, Malformed> {
        if !selector.is_reference() || selector == heap.nil() {
            return Err(Malformed);
        }
        heap.probe_selectors(self.selectors, selector, heap.ident_hash(selector))
    }

    /// The entries as `(selector, method)`, in slot order: a function of the selectors' hashes and
    /// of the order they came in, never of an address.
    pub fn entries<'h>(&self, heap: &'h SharedHeap) -> impl Iterator<Item = (Oop, Oop)> + use<'h> {
        let view = *self;
        let nil = heap.nil();
        (0..view.capacity).filter_map(move |slot| {
            let selector = heap.slot(view.selectors, slot);
            (!free(selector, nil)).then(|| (selector, heap.slot(view.methods, slot)))
        })
    }

    /// Installs `method` under `selector`: the method of its slot replaced, or a new entry in the
    /// first free slot of its probe sequence, `SIZE` one more. `selector` is a completed Symbol: a
    /// hash that changed afterwards would lose the entry. The world is stopped, or no other
    /// worker reaches the dictionary.
    pub fn insert(
        &mut self,
        heap: &SharedHeap,
        selector: Oop,
        method: Oop,
    ) -> Result<Inserted, Malformed> {
        let at = self.probe(heap, selector)?;
        if at.found {
            let replaced = heap.slot(self.methods, at.slot);
            heap.set_slot(self.methods, at.slot, method);
            return Ok(Inserted::Replaced(replaced));
        }
        if !has_room(self.size + 1, self.capacity) {
            return Ok(Inserted::Full);
        }
        heap.set_slot(self.selectors, at.slot, selector);
        heap.set_slot(self.methods, at.slot, method);
        self.set_size(heap, self.size + 1);
        Ok(Inserted::Added)
    }

    /// Removes `selector`'s entry and answers its method, `None` where it has none (as for
    /// anything that is no selector, an immediate or `nil`): a **backward
    /// shift**, each later entry of the cluster moved into the hole where the hole lies on its
    /// probe sequence, so that no tombstone is left and no reader meets a gap. The arrays keep
    /// their size: [`shrunk_capacity`] says when the caller moves the entries into smaller ones.
    /// The world is stopped, as for [`insert`](Self::insert).
    pub fn remove(&mut self, heap: &SharedHeap, selector: Oop) -> Result<Option<Oop>, Malformed> {
        let nil = heap.nil();
        if !selector.is_reference() || selector == nil {
            return Ok(None);
        }
        let at = self.probe(heap, selector)?;
        if !at.found {
            return Ok(None);
        }
        let mask = self.capacity - 1;
        let removed = heap.slot(self.methods, at.slot);
        let mut hole = at.slot;
        for n in 1..self.capacity {
            let slot = (at.slot + n) & mask;
            let held = heap.slot(self.selectors, slot);
            if free(held, nil) {
                break;
            }
            let home = heap.ident_hash(held) as usize & mask;
            // `held` may take the hole where the hole lies from its home on, cyclically: its
            // distance from home is no less than its distance from the hole.
            if slot.wrapping_sub(home) & mask >= slot.wrapping_sub(hole) & mask {
                let method = heap.slot(self.methods, slot);
                heap.set_slot(self.selectors, hole, held);
                heap.set_slot(self.methods, hole, method);
                hole = slot;
            }
        }
        heap.set_slot(self.selectors, hole, nil);
        heap.set_slot(self.methods, hole, nil);
        self.set_size(heap, self.size.saturating_sub(1));
        Ok(Some(removed))
    }

    /// Moves the entries into the fresh, empty arrays `selectors` and `methods` — one power of two
    /// of slots with room for them, larger or smaller — and makes them the dictionary's. Refused
    /// before any store where they are not such a pair. The world is stopped, as for
    /// [`insert`](Self::insert), or the dictionary is not published yet.
    pub fn move_into(
        &mut self,
        heap: &SharedHeap,
        selectors: Oop,
        methods: Oop,
    ) -> Result<(), Malformed> {
        let capacity = pair_capacity(heap, selectors, methods)?;
        if !has_room(self.size, capacity) {
            return Err(Malformed);
        }
        for (selector, method) in self.entries(heap) {
            let at = heap.probe_selectors(selectors, selector, heap.ident_hash(selector))?;
            heap.set_slot(selectors, at.slot, selector);
            heap.set_slot(methods, at.slot, method);
        }
        heap.set_slot(self.object, method_dictionary::SELECTORS, selectors);
        heap.set_slot(self.object, method_dictionary::METHODS, methods);
        (self.selectors, self.methods, self.capacity) = (selectors, methods, capacity);
        Ok(())
    }

    fn set_size(&mut self, heap: &SharedHeap, size: usize) {
        let count = Oop::small_integer(size as i64).expect("a dictionary's count");
        heap.set_slot(self.object, method_dictionary::SIZE, count);
        self.size = size;
    }
}

/// The slots of each of the arrays `selectors` and `methods`, where they are a dictionary's pair:
/// two pointer objects of one power of two from [`MIN_CAPACITY`] on.
fn pair_capacity(heap: &SharedHeap, selectors: Oop, methods: Oop) -> Result<usize, Malformed> {
    let slots = |array: Oop| -> Option<usize> {
        if !array.is_reference() {
            return None;
        }
        let shape: Shape = heap.object(array).2;
        (shape.format == Format::Pointers).then_some(shape.len)
    };
    slots(selectors)
        .filter(|n| slots(methods) == Some(*n) && *n >= MIN_CAPACITY && n.is_power_of_two())
        .ok_or(Malformed)
}

/// The loader's check of every method dictionary of a saved heap, before anything is relocated
/// (ADR-039 E.1; ADR-005: "`load` validates everything"): `words` the saved words at `base`, every
/// reference in them already known to name an object's start. For every class and metaclass of the
/// class table with a dictionary a lookup would read ([`MethodDictionary::of_class`]'s slot, whatever
/// the class object's length): its shape as [`MethodDictionary::read`] checks it, its two arrays its
/// own — not each other, nor another dictionary's, whose installations would write into both —,
/// `SIZE` the count of the slots taken, the two arrays free in the same slots, every method a
/// `CompiledMethod` — a send runs what it finds, its slots as a method's —, and every selector a
/// completed Symbol, so that its hash is final, found by the probe from its home slot at its own
/// slot: reachable, and in one slot only. `symbol_class` and `method_class` are the image's
/// well-known classes; an image whose root names none (a test heap's) has a completed byte value
/// for a Symbol and compiled code for a method.
pub(crate) fn validate_loaded(
    words: &[u64],
    base: u64,
    nil: Oop,
    classes: &ClassTable,
    symbol_class: Option<ClassIndex>,
    method_class: Option<ClassIndex>,
) -> Result<(), &'static str> {
    let index_of = |o: Oop| ((o.raw() - base) >> 3) as usize;
    let pointers = |o: Oop| -> Option<(usize, usize)> {
        if !o.is_reference() || o == nil {
            return None;
        }
        let i = index_of(o);
        let shape = shape_at(words, i)?;
        (shape.format == Format::Pointers).then_some((i + shape.body_offset, shape.len))
    };
    let slot = |body: usize, k: usize| Oop::from_raw(words[body + k]);
    let is_symbol = |h: Header0| match symbol_class {
        Some(class) => h.class_index() == class,
        None => h.format() == Some(Format::Bytes) && h.branch() == Branch::Value,
    };
    let is_method = |h: Header0| match method_class {
        Some(class) => h.class_index() == class,
        None => h.format() == Some(Format::CompiledCode),
    };
    // Every dictionary's arrays, by the index of their bodies.
    let mut arrays = Vec::new();
    for (_, record) in classes.iter() {
        let Some((class, slots)) = pointers(record.class_object) else {
            continue;
        };
        if slots <= class_object::METHOD_DICTIONARY {
            continue;
        }
        let object = slot(class, class_object::METHOD_DICTIONARY);
        if object.is_null() || object == nil {
            continue;
        }
        let (dictionary, _) = pointers(object)
            .filter(|(_, slots)| *slots >= method_dictionary::SLOT_COUNT)
            .ok_or("a method dictionary's shape")?;
        let (selectors, capacity) = pointers(slot(dictionary, method_dictionary::SELECTORS))
            .filter(|(_, n)| *n >= MIN_CAPACITY && n.is_power_of_two())
            .ok_or("a method dictionary's selectors are no array of 2^k slots, k at least 2")?;
        let (methods, _) = pointers(slot(dictionary, method_dictionary::METHODS))
            .filter(|(_, n)| *n == capacity)
            .ok_or("a method dictionary's arrays differ in length")?;
        if methods == selectors {
            return Err("a method dictionary's selectors and methods are one array");
        }
        arrays.extend([selectors, methods]);
        let size = slot(dictionary, method_dictionary::SIZE)
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| has_room(*n, capacity))
            .ok_or("a method dictionary's size is no count within its load factor")?;
        let mut taken = 0;
        for k in 0..capacity {
            let (selector, method) = (slot(selectors, k), slot(methods, k));
            if free(selector, nil) != free(method, nil) {
                return Err("a method dictionary's selector without a method, or the reverse");
            }
            if free(selector, nil) {
                continue;
            }
            taken += 1;
            let i = index_of(selector);
            let header = Header0::from_raw(words[i]);
            if !is_symbol(header) {
                return Err("a method dictionary's selector is no Symbol");
            }
            if !header.completed() {
                return Err("a method dictionary's selector is not completed");
            }
            if !is_method(Header0::from_raw(words[index_of(method)])) {
                return Err("a method dictionary's method is no CompiledMethod");
            }
            let hash = Header1::from_raw(words[i + 1]).ident_hash();
            let at = probe(capacity, hash, selector, nil, |k| slot(selectors, k));
            if at.is_none_or(|at| at.slot != k) {
                return Err("a method dictionary's selector is not reachable from its home slot");
            }
        }
        if taken != size {
            return Err("a method dictionary's size is not the count of its selectors");
        }
    }
    arrays.sort_unstable();
    if arrays.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("two method dictionaries share an array");
    }
    Ok(())
}
