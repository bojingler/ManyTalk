//! **The frozen code region's rule** (ADR-033 stage C, the administrator's decisions D133, D135
//! and D136; slice WS-Z5's prototype, in the shipped build since slice WS-FC1, macOS and Linux):
//! which of a loaded image's objects are immutable by the runtime's rules and belong to the region,
//! decided over the words the load placed, the world not yet running.
//!
//! The rule (ADR-033 G.1):
//!
//! - **Seeds**: every `CompiledMethod` and `CompiledBlock`, every `Symbol`, `nil`, `true` and
//!   `false`; after the code's closure, every completed value of the image (§1.3: never written
//!   after completion).
//! - **A completed value** reached from a frozen object.
//! - **The code's inner objects**: from a code object's header slots `TEMPS`, `PRAGMAS`,
//!   `PRIMITIVE`, a block's `MANIFEST` and `SOURCE`, the target and recursively the `Array`s and
//!   `CaptureManifest`s of tag 0 or 1 it holds — objects the lowering writes before the method
//!   exists for anyone else, and which only code refers to.
//! - **A read-only literal**: from a code object's literal slots, an identity `Array` or
//!   `CapturePlan` of tag 1 that is no binding — the globals' bindings and every class's
//!   class-variable bindings are excluded, since code modification rebinds them in place
//!   (`globalAtPut`'s `rebind`).
//!
//! Everything else stays in the ordinary heap; a frozen object's slot that refers to it is an
//! **outward slot** (a method's class, a binding).
//!
//! The measuring build `frozen-census` (never shipped) runs the rule at every image load of a
//! session under `MANYTALK_FROZEN_CENSUS=<file>` and follows the selected objects through each
//! copying collection by their forwarding headers, so that the words a frozen region would keep as
//! floating garbage — the objects the base's collections found dead — are counted on any workload.

use mt_core::layout::{class_object, globals_table, special_objects, well_known_classes};
use mt_core::{Branch, ClassIndex, Format, Header0, Header1, Oop};

use crate::classes::ClassTable;
use crate::space::{Chunk, Space};

/// The compiled-code slots the rule reads: `mt_bytecode::layout`, bytecode version 2 (ADR-005),
/// repeated here so that `mt-heap` keeps its one dependency; the census example of `mt-boot`
/// (`examples/frozen_census.rs`) reads them from `mt_bytecode` and agrees with this rule's counts.
mod code {
    /// `method::PRIMITIVE`.
    pub(super) const PRIMITIVE: usize = 5;
    /// `method::TEMPS`, `block::TEMPS`.
    pub(super) const TEMPS: usize = 7;
    /// `method::PRAGMAS`; `block::MANIFEST`.
    pub(super) const PRAGMAS_OR_MANIFEST: usize = 8;
    /// `method::SOURCE`, `block::SOURCE`.
    pub(super) const SOURCE: usize = 9;
    /// `method::LITERALS_START`, `block::LITERALS_START`.
    pub(super) const LITERALS_START: usize = 11;
}

/// The classes the rule names, by class index.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RuleClasses {
    pub(crate) method: Option<ClassIndex>,
    pub(crate) block: Option<ClassIndex>,
    pub(crate) symbol: Option<ClassIndex>,
    pub(crate) array: Option<ClassIndex>,
    pub(crate) manifest: Option<ClassIndex>,
    pub(crate) plan: Option<ClassIndex>,
}

/// One bit a word of a space: the first words of the objects selected.
pub(crate) struct Selection {
    bits: Vec<u64>,
    /// The objects and words selected.
    pub(crate) objects: usize,
    pub(crate) words: usize,
    /// Of them the code objects (methods and blocks) and their words.
    pub(crate) code_objects: usize,
    pub(crate) code_words: usize,
}

impl Selection {
    fn new(n: usize) -> Selection {
        Selection {
            bits: vec![0; n.div_ceil(64)],
            objects: 0,
            words: 0,
            code_objects: 0,
            code_words: 0,
        }
    }

    /// Whether the object at word `i` is selected.
    pub(crate) fn get(&self, i: usize) -> bool {
        self.bits
            .get(i / 64)
            .is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    fn set(&mut self, i: usize) {
        self.bits[i / 64] |= 1 << (i % 64);
    }

    /// The selected objects' first words, ascending.
    pub(crate) fn starts(&self) -> impl Iterator<Item = usize> + '_ {
        self.bits.iter().enumerate().flat_map(|(k, &w)| {
            (0..64)
                .filter(move |b| w & (1u64 << b) != 0)
                .map(move |b| k * 64 + b)
        })
    }
}

/// An object's header as the rule reads it.
#[derive(Clone, Copy)]
struct Head {
    class: ClassIndex,
    format: Format,
    body: usize,
    len: usize,
    words: usize,
    tag: u32,
    value: bool,
    completed: bool,
}

fn head(space: &Space, i: usize) -> Head {
    let h0 = Header0::from_raw(space.load(i));
    let h1 = Header1::from_raw(space.load(i + 1));
    let shape = space.shape_at(i).expect("a valid header");
    Head {
        class: h0.class_index(),
        format: shape.format,
        body: i + shape.body_offset,
        len: shape.len,
        words: shape.total_words(),
        tag: h1.tag().0,
        value: h0.branch() == Branch::Value,
        completed: h0.completed(),
    }
}

/// The word index of `oop` in `space` when it is a reference below `top`.
fn index_of(space: &Space, top: usize, oop: Oop) -> Option<usize> {
    if !oop.is_reference() || !space.covers(oop.raw()) {
        return None;
    }
    let i = ((oop.raw() - space.base) >> 3) as usize;
    (i < top).then_some(i)
}

/// The slot `k` of the pointer object at `i`, when it has one.
fn slot(space: &Space, h: &Head, k: usize) -> Option<Oop> {
    (h.format.holds_oops() && k < h.len).then(|| Oop::from_raw(space.load(h.body + k)))
}

/// The class index of the class object `class`, found in the table.
fn index_of_class(classes: &ClassTable, class: Oop) -> Option<ClassIndex> {
    classes
        .iter()
        .find(|(_, r)| r.class_object == class && !class.is_null())
        .map(|(i, _)| i)
}

/// The classes the rule names, read from the image root's well-known classes and, for
/// `CapturePlan` (no well-known class), the class table's names.
pub(crate) fn rule_classes(
    space: &Space,
    top: usize,
    root: Oop,
    classes: &ClassTable,
) -> RuleClasses {
    let well_known = |k: usize| -> Option<ClassIndex> {
        let r = index_of(space, top, root)?;
        let rh = head(space, r);
        let array = slot(space, &rh, special_objects::WELL_KNOWN_CLASSES)?;
        let a = index_of(space, top, array)?;
        let ah = head(space, a);
        index_of_class(classes, slot(space, &ah, k)?)
    };
    let named = |name: &[u8]| -> Option<ClassIndex> {
        classes.iter().find_map(|(i, r)| {
            let s = index_of(space, top, r.name_symbol)?;
            let sh = head(space, s);
            (sh.format == Format::Bytes && sh.len == name.len() && {
                let bytes: Vec<u8> = (0..sh.len)
                    .map(|b| (space.load(sh.body + b / 8) >> (8 * (b % 8))) as u8)
                    .collect();
                bytes == name
            })
            .then_some(i)
        })
    };
    RuleClasses {
        method: well_known(well_known_classes::COMPILED_METHOD),
        block: well_known(well_known_classes::COMPILED_BLOCK),
        symbol: well_known(well_known_classes::SYMBOL),
        array: well_known(well_known_classes::ARRAY),
        manifest: well_known(well_known_classes::CAPTURE_MANIFEST),
        plan: named(b"CapturePlan"),
    }
}

/// The bindings code modification rebinds in place: the globals table's and every class's
/// class-variable bindings (a metaclass's slot of the same index, its class side's declarations
/// record, is excluded with them: no code refers to it).
fn bindings(space: &Space, top: usize, root: Oop, classes: &ClassTable) -> Vec<usize> {
    let mut out = Vec::new();
    let mut add_slots = |holder: Oop| {
        if let Some(h) = index_of(space, top, holder) {
            let hh = head(space, h);
            for k in 0..if hh.format.holds_oops() { hh.len } else { 0 } {
                if let Some(b) = slot(space, &hh, k).and_then(|o| index_of(space, top, o)) {
                    out.push(b);
                }
            }
        }
    };
    if let Some(r) = index_of(space, top, root) {
        let rh = head(space, r);
        if let Some(globals) = slot(space, &rh, special_objects::GLOBALS)
            && let Some(g) = index_of(space, top, globals)
        {
            let gh = head(space, g);
            if let Some(array) = slot(space, &gh, globals_table::BINDINGS) {
                add_slots(array);
            }
        }
    }
    for (_, record) in classes.iter() {
        if let Some(c) = index_of(space, top, record.class_object) {
            let ch = head(space, c);
            if let Some(vars) = slot(space, &ch, class_object::CLASS_VARIABLES) {
                add_slots(vars);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The rule over the objects of `chunks` in `space` (every word below `top` an object's), the
/// image root `root`, `nil`, the class table `classes`: the selection, its seeds first.
pub(crate) fn select(
    space: &Space,
    top: usize,
    chunks: &[Chunk],
    nil: Oop,
    root: Oop,
    classes: &ClassTable,
) -> Selection {
    let rc = rule_classes(space, top, root, classes);
    let excluded = bindings(space, top, root, classes);
    let is_binding = |i: usize| excluded.binary_search(&i).is_ok();
    let special = |k: usize| -> Option<usize> {
        let r = index_of(space, top, root)?;
        let rh = head(space, r);
        index_of(space, top, slot(space, &rh, k)?)
    };
    let constants: Vec<usize> = [
        index_of(space, top, nil),
        special(special_objects::TRUE),
        special(special_objects::FALSE),
    ]
    .into_iter()
    .flatten()
    .collect();
    let is_code = |h: &Head| Some(h.class) == rc.method || Some(h.class) == rc.block;
    let mut sel = Selection::new(top);
    let mut stack: Vec<(usize, bool)> = Vec::new();
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let h = head(space, i);
            if is_code(&h) || Some(h.class) == rc.symbol || constants.contains(&i) {
                sel.set(i);
                stack.push((i, false));
            }
            i += h.words;
        }
    }
    // Every completed value of the image is frozen too (G.1), seeded after the code's closure so
    // that the arms a code object's paths decide do not depend on the order of the walk.
    let mut values_seeded = false;
    loop {
        let Some((i, inner)) = stack.pop() else {
            if values_seeded {
                break;
            }
            values_seeded = true;
            for c in chunks {
                let mut i = c.start;
                while i < c.top {
                    let h = head(space, i);
                    if h.value && h.completed && !sel.get(i) {
                        sel.set(i);
                        stack.push((i, false));
                    }
                    i += h.words;
                }
            }
            continue;
        };
        let h = head(space, i);
        let code = is_code(&h);
        let n = if h.format.holds_oops() { h.len } else { 0 };
        for k in 0..n {
            let Some(t) = slot(space, &h, k).and_then(|o| index_of(space, top, o)) else {
                continue;
            };
            if sel.get(t) {
                continue;
            }
            let th = head(space, t);
            // A block's MANIFEST shares the method's PRAGMAS index.
            let header_inner = code
                && matches!(
                    k,
                    code::TEMPS | code::PRAGMAS_OR_MANIFEST | code::PRIMITIVE | code::SOURCE
                );
            let literal = code && k >= code::LITERALS_START;
            // A completed value; a code object's inner identity object; a read-only literal that
            // is no binding.
            let completed_value = th.value && th.completed;
            let inner_object = (header_inner || inner)
                && !th.value
                && th.tag <= 1
                && !is_binding(t)
                && (Some(th.class) == rc.array || Some(th.class) == rc.manifest);
            let read_only_literal = literal
                && !th.value
                && th.tag == 1
                && !is_binding(t)
                && (Some(th.class) == rc.array || Some(th.class) == rc.plan);
            let take = completed_value || inner_object || read_only_literal;
            // A code object reached through a slot (a block literal, a home method) is a seed.
            if take && !is_code(&th) {
                sel.set(t);
                stack.push((t, header_inner || inner || literal));
            }
        }
    }
    for i in sel.starts().collect::<Vec<_>>() {
        let h = head(space, i);
        sel.objects += 1;
        sel.words += h.words;
        if is_code(&h) {
            sel.code_objects += 1;
            sel.code_words += h.words;
        }
    }
    sel
}

/// The census of the measuring build `frozen-census` (never shipped): the selection made at the
/// session's load, followed through every copying collection.
#[cfg(feature = "frozen-census")]
pub(crate) mod census {
    use std::io::Write;
    use std::sync::Mutex;

    use mt_core::{Header0, Oop};

    use crate::classes::ClassTable;
    use crate::space::{Chunk, SPACE_STRIDE, Space};

    struct State {
        /// The tracked heap's base (its first semispace's).
        base: u64,
        /// Each selected object still followed: its oop and words, whether it is code.
        live: Vec<(u64, u32, bool)>,
        dead_words: u64,
        dead_objects: u64,
        dead_code_words: u64,
        dead_code_objects: u64,
        collections: u64,
        out: std::fs::File,
    }

    static STATE: Mutex<Option<State>> = Mutex::new(None);

    /// At a load: the rule's selection over the relocated image, followed from now on (the
    /// first loaded heap of the process alone).
    ///
    /// # Panics
    ///
    /// Under `MANYTALK_FROZEN_CENSUS` with a heap whose load formed the region (`region_words`
    /// above 0; `--gc-frozen-code on`): the census follows the selection through the base's
    /// collections, which copy the image's code, and would count nothing there (the review of
    /// slice WS-FC1, n2) — a measuring build's knob refused as a malformed one is.
    pub(crate) fn loaded(
        space: &Space,
        base: u64,
        chunks: &[Chunk],
        nil: Oop,
        root: Oop,
        classes: &ClassTable,
        region_words: usize,
    ) {
        let Some(path) = std::env::var_os("MANYTALK_FROZEN_CENSUS") else {
            return;
        };
        assert!(
            region_words == 0,
            "MANYTALK_FROZEN_CENSUS follows the rule's selection through the base's collections \
             (ADR-033 G.6): run it at --gc-frozen-code off, not with the region formed"
        );
        let mut state = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.is_some() {
            return;
        }
        let top = space.top();
        let sel = super::select(space, top, chunks, nil, root, classes);
        let live: Vec<(u64, u32, bool)> = sel
            .starts()
            .map(|i| {
                let h = super::head(space, i);
                let code = h.format == mt_core::Format::CompiledCode;
                (space.address(i).raw(), h.words as u32, code)
            })
            .collect();
        let Ok(mut out) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        else {
            return;
        };
        let _ = writeln!(
            out,
            "load\timage_words={top}\tfrozen_objects={}\tfrozen_words={}\tcode_objects={}\tcode_words={}",
            sel.objects, sel.words, sel.code_objects, sel.code_words
        );
        *state = Some(State {
            base,
            live,
            dead_words: 0,
            dead_objects: 0,
            dead_code_words: 0,
            dead_code_objects: 0,
            collections: 0,
            out,
        });
    }

    /// After a copying collection of the tracked heap, its from-space still intact: each followed
    /// object forwarded is followed at its new address, each other one is dead.
    pub(crate) fn copied(from: &Space, cause: &str) {
        let mut guard = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(state) = guard.as_mut() else {
            return;
        };
        if from.base != state.base && from.base != state.base + SPACE_STRIDE {
            return;
        }
        state.collections += 1;
        let mut kept = Vec::with_capacity(state.live.len());
        for &(oop, words, code) in &state.live {
            let i = ((oop - from.base) >> 3) as usize;
            match Header0::from_raw(from.load(i)).forwarding_address() {
                Some(addr) if addr != 0 => kept.push((addr, words, code)),
                _ => {
                    state.dead_words += u64::from(words);
                    state.dead_objects += 1;
                    if code {
                        state.dead_code_words += u64::from(words);
                        state.dead_code_objects += 1;
                    }
                }
            }
        }
        state.live = kept;
        let live_words: u64 = state.live.iter().map(|&(_, w, _)| u64::from(w)).sum();
        let _ = writeln!(
            state.out,
            "collection\t{}\tcause={cause}\tlive_objects={}\tlive_words={live_words}\tdead_objects={}\tdead_words={}\tdead_code_objects={}\tdead_code_words={}",
            state.collections,
            state.live.len(),
            state.dead_objects,
            state.dead_words,
            state.dead_code_objects,
            state.dead_code_words
        );
    }

    /// A compacting collection of the tracked heap: the followed objects can no longer be mapped
    /// by forwarding headers; the census stops, saying so.
    pub(crate) fn compacted() {
        let mut guard = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = guard.as_mut() {
            let _ = writeln!(state.out, "compacted\tthe census stops here");
        }
        *guard = None;
    }
}

/// **The frozen code region** (ADR-033 stage C, G.2 to G.8; in the shipped build since slice
/// WS-FC1, macOS and Linux, formed where `HeapConfig::frozen` asks; Windows compiles it off until
/// slice WS-FC2): a space of its own at `base + 2·SPACE_STRIDE`, made at the session's load from
/// the rule's selection and never copied, traced, carved or given back; its slots that refer out
/// of it, the **outward list**, are roots of every collection, the copy forwarding them and the
/// compaction marking and rewriting them; every other reference into it is left as it is by the
/// address test. The report, its counters and the floor's alternative read are the measuring
/// build `frozen-knobs`'s (H.2), the verifier and its seeded defects the test build
/// `frozen-verify`'s.
pub(crate) mod region {
    use std::cell::RefCell;
    use std::sync::OnceLock;
    use std::sync::atomic::AtomicU64;
    #[cfg(feature = "frozen-knobs")]
    use std::sync::atomic::Ordering;

    use mt_core::{Header0, Oop};

    use crate::classes::ClassTable;
    use crate::gc::{Roots, Visit};
    use crate::space::{Chunk, SPACE_STRIDE, Space, loader_words, words_mut};

    /// The region's base above a heap's.
    pub(crate) const fn base_of(heap_base: u64) -> u64 {
        heap_base + 2 * SPACE_STRIDE
    }

    /// What a heap knows of its region, beside its space (`SharedHeap::spaces[REGION]`).
    #[derive(Default)]
    pub(crate) struct Region {
        /// The outward list (G.3): the region's word indices whose oop refers out of it, set once
        /// after the load's copy; empty for a heap the load gave no region.
        pub(crate) outward: OnceLock<Box<[u32]>>,
        /// The region's objects' first words, ascending (the report and the verifier).
        pub(crate) starts: OnceLock<Box<[u32]>>,
        /// The region's words as the load left them (the region verifier's snapshot, G.8).
        #[cfg(feature = "frozen-verify")]
        pub(crate) snapshot: OnceLock<Box<[u64]>>,
        /// The nanoseconds the region itself cost the load (`RuntimeDiagnostics frozenCode`'s
        /// `formMillis`, H.1; the review of slice WS-FC1, m2): the rule's walk and the layout
        /// before the heap's relocation copy, the `IdTable`'s region entries and the outward list
        /// after it; 0 where the load formed no region.
        pub(crate) form_ns: AtomicU64,
        /// The nanoseconds the whole load took (`Heap::load_configured`: decoding, validation, the
        /// reservation, the class table, the relocation copy and the region's cost, if any;
        /// `frozenCode`'s `loadMillis`), at either setting; 0 for a heap no load made.
        pub(crate) load_ns: AtomicU64,
        /// The collections that traced the outward list, and the nanoseconds it took them (the
        /// measuring build `frozen-knobs`).
        #[cfg(feature = "frozen-knobs")]
        pub(crate) traces: AtomicU64,
        #[cfg(feature = "frozen-knobs")]
        pub(crate) trace_ns: AtomicU64,
        /// The region verifier's marks (G.8) and the region's garbage the last one found.
        #[cfg(feature = "frozen-knobs")]
        pub(crate) garbage_marks: AtomicU64,
        #[cfg(feature = "frozen-knobs")]
        pub(crate) garbage_objects: AtomicU64,
        #[cfg(feature = "frozen-knobs")]
        pub(crate) garbage_words: AtomicU64,
        /// The semispace's objects and words only the dead region objects' outward slots kept
        /// alive at the last mark (the review's m3, G.6).
        #[cfg(feature = "frozen-knobs")]
        pub(crate) kept_objects: AtomicU64,
        #[cfg(feature = "frozen-knobs")]
        pub(crate) kept_words: AtomicU64,
        /// The region's Symbols in the symbol table after the load (the region verifier's count).
        #[cfg(feature = "frozen-verify")]
        pub(crate) table_symbols: AtomicU64,
    }

    impl Region {
        /// The outward list, empty before the load set it.
        pub(crate) fn outward(&self) -> &[u32] {
            self.outward.get().map_or(&[], |b| b)
        }
    }

    thread_local! {
        /// The region the loader formed, for the heap it is about to make on this thread
        /// (`SharedHeap::try_with_copiers` takes it).
        static PENDING: RefCell<Option<Space>> = const { RefCell::new(None) };
    }

    /// Hands `region` to the next heap this thread makes.
    pub(crate) fn set_pending(region: Space) {
        PENDING.with(|p| *p.borrow_mut() = Some(region));
    }

    /// The region pending for a heap at `heap_base`, or an empty one there.
    pub(crate) fn take_pending(heap_base: u64) -> Space {
        PENDING
            .with(|p| p.borrow_mut().take())
            .filter(|r| r.base == base_of(heap_base))
            .unwrap_or_else(|| Space::over(base_of(heap_base), Vec::new()))
    }

    /// The region a load forms (G.1, G.3) over the saved words `from` (every word below `used`
    /// an object's, in `chunks`): the rule's selection laid out in address order in a mapping of
    /// its own at `region_base`, each selected object's from-space header made a forwarding one to
    /// its region address, so that the load's copy answers it there; and every oop slot of the
    /// region, the load's roots, which the copy relocates in place.
    pub(crate) fn form(
        from: &Space,
        used: usize,
        chunks: &[Chunk],
        nil: Oop,
        root: Oop,
        classes: &ClassTable,
        region_base: u64,
    ) -> Formed {
        let sel = super::select(from, used, chunks, nil, root, classes);
        let mut words = loader_words(sel.words);
        let mut slots = Vec::new();
        let mut starts = Vec::with_capacity(sel.objects);
        {
            let region = words_mut(&mut words);
            let mut r = 0usize;
            for i in sel.starts() {
                let h = super::head(from, i);
                for k in 0..h.words {
                    region[r + k] = from.load(i + k);
                }
                if h.format.holds_oops() {
                    let body = r + (h.body - i);
                    slots.extend((body..body + h.len).map(|s| s as u32));
                }
                starts.push(r as u32);
                from.store(i, Header0::forwarding(region_base + 8 * r as u64).raw());
                r += h.words;
            }
            debug_assert_eq!(r, sel.words);
        }
        Formed {
            space: Space::loaded(region_base, words, sel.words),
            slots: LoadSlots { slots },
            starts,
        }
    }

    /// A load's formed region, before the heap holds it.
    pub(crate) struct Formed {
        pub(crate) space: Space,
        pub(crate) slots: LoadSlots,
        pub(crate) starts: Vec<u32>,
    }

    /// Every oop slot of a forming region, a root of the load's copy (and of that copy alone).
    pub(crate) struct LoadSlots {
        pub(crate) slots: Vec<u32>,
    }

    impl LoadSlots {
        /// The slots of the region's space at `region` that refer out of it after the copy: the
        /// outward list.
        pub(crate) fn outward(&self, region: &Space) -> Box<[u32]> {
            self.slots
                .iter()
                .copied()
                .filter(|&k| {
                    let o = Oop::from_raw(region.load(k as usize));
                    o.is_reference() && !region.covers(o.raw())
                })
                .collect()
        }

        /// The load's visit of the region's slots, through the region's space.
        pub(crate) fn roots<'a>(&'a self, region: &'a Space) -> SlotRoots<'a> {
            SlotRoots {
                region,
                slots: &self.slots,
            }
        }
    }

    /// Region slots as roots: each visited once and, where the visit rewrites, stored back by the
    /// collector (its own store, inside the stop; never a mutator's).
    pub(crate) struct SlotRoots<'a> {
        pub(crate) region: &'a Space,
        pub(crate) slots: &'a [u32],
    }

    impl Roots for SlotRoots<'_> {
        fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            for &k in self.slots {
                let mut o = Oop::from_raw(self.region.load(k as usize));
                visitor(&mut o);
                if visit.rewrites() {
                    self.region.store(k as usize, o.raw());
                }
            }
        }
    }

    /// The region's line of the report (`MANYTALK_FROZEN_REPORT`; the measuring build
    /// `frozen-knobs`).
    #[cfg(feature = "frozen-knobs")]
    pub(crate) fn report_line(region: &Space, state: &Region) -> String {
        format!(
            "frozen: region_words={} objects={} outward_slots={} form_ns={} load_ns={} traces={} \
             trace_ns={} garbage_marks={} garbage_objects={} garbage_words={} kept_objects={} \
             kept_words={}",
            region.top(),
            state.starts.get().map_or(0, |s| s.len()),
            state.outward().len(),
            state.form_ns.load(Ordering::Relaxed),
            state.load_ns.load(Ordering::Relaxed),
            state.traces.load(Ordering::Relaxed),
            state.trace_ns.load(Ordering::Relaxed),
            state.garbage_marks.load(Ordering::Relaxed),
            state.garbage_objects.load(Ordering::Relaxed),
            state.garbage_words.load(Ordering::Relaxed),
            state.kept_objects.load(Ordering::Relaxed),
            state.kept_words.load(Ordering::Relaxed),
        )
    }

    /// Whether the report is asked for (`MANYTALK_FROZEN_REPORT`, read once; `frozen-knobs`).
    #[cfg(feature = "frozen-knobs")]
    pub(crate) fn report_wanted() -> bool {
        static WANTED: OnceLock<bool> = OnceLock::new();
        *WANTED.get_or_init(|| std::env::var_os("MANYTALK_FROZEN_REPORT").is_some())
    }

    /// The last report line of the session's heap, kept for the report at the command's return.
    #[cfg(feature = "frozen-knobs")]
    static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

    /// Notes the heap's line, when the report is asked for (the measuring build `frozen-knobs`;
    /// nothing elsewhere).
    #[cfg_attr(not(feature = "frozen-knobs"), allow(unused_variables))]
    #[inline]
    pub(crate) fn note(region: &Space, state: &Region) {
        #[cfg(feature = "frozen-knobs")]
        if report_wanted() && region.top() > 0 {
            *LAST
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(report_line(region, state));
        }
    }

    /// Writes the report as the command returns (`MANYTALK_FROZEN_REPORT`: `1` or `stderr` for
    /// standard error, else a file appended to), as the other measuring builds report.
    #[cfg(feature = "frozen-knobs")]
    pub fn report_from_env(label: &str) {
        let Some(target) = std::env::var_os("MANYTALK_FROZEN_REPORT") else {
            return;
        };
        let line = LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| "frozen: no region".to_owned());
        let text = format!("frozen: command {label}\n{line}\n");
        if target == "1" || target == "stderr" {
            eprint!("{text}");
        } else if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
        {
            use std::io::Write;
            let _ = f.write_all(text.as_bytes());
        }
    }

    /// The words the heap rule's floor counts beyond the semispace's live ones for a heap whose
    /// region holds `region_words` (G.2): the region's (the integrator's word of 2026-11-21:
    /// collections fall where the base's do), none for a heap no load gave a region
    /// (`region_words` 0). Each heap keeps its own (`Rule::floor_extra`). The measuring build
    /// `frozen-knobs` (H.2, kept for slice WS-FC5's look) counts none under
    /// `MANYTALK_FROZEN_FLOOR=own` (the semispace's own L, the alternative read, read once for the
    /// process).
    pub(crate) fn floor_extra(region_words: usize) -> usize {
        #[cfg(feature = "frozen-knobs")]
        {
            static OWN: OnceLock<bool> = OnceLock::new();
            let own = *OWN.get_or_init(|| {
                std::env::var_os("MANYTALK_FROZEN_FLOOR").is_some_and(|v| v == "own")
            });
            if own {
                return 0;
            }
        }
        region_words
    }

    /// Drops a region the loader left pending when the heap it was for was refused (G.1).
    pub(crate) fn drop_pending() {
        PENDING.with(|p| drop(p.borrow_mut().take()));
    }

    /// The seeded defects of the test build (`MANYTALK_FROZEN_DEFECT`; G.8), each one a verifier
    /// must catch.
    #[cfg(feature = "frozen-verify")]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Defect {
        /// A store into a region slot at the first collection (the write guard).
        Store,
        /// An outward slot left out of the list (the heap verifier: a stale reference).
        Outward,
        /// The region's `IdTable` entries dropped at a collection (the heap verifier's `IdTable`).
        Ids,
        /// A region Symbol dropped from the symbol table (the region verifier's count).
        Symbols,
    }

    /// The defect seeded, read once.
    #[cfg(feature = "frozen-verify")]
    pub(crate) fn defect() -> Option<Defect> {
        static SEEDED: OnceLock<Option<Defect>> = OnceLock::new();
        *SEEDED.get_or_init(
            || match std::env::var("MANYTALK_FROZEN_DEFECT").ok().as_deref() {
                Some("store") => Some(Defect::Store),
                Some("outward") => Some(Defect::Outward),
                Some("ids") => Some(Defect::Ids),
                Some("symbols") => Some(Defect::Symbols),
                _ => None,
            },
        )
    }
}
