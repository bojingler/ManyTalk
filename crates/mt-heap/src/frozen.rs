//! **The frozen code region's rule** (ADR-033 stage C, the administrator's decision D133; slice
//! WS-Z5; a prototype on a branch that never merges): which of a loaded image's objects are
//! immutable by the runtime's rules and belong to the region, decided over the words the load
//! placed, the world not yet running.
//!
//! The rule (ADR-033 C.1 of stage C):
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
        self.bits.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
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
pub(crate) fn rule_classes(space: &Space, top: usize, root: Oop, classes: &ClassTable) -> RuleClasses {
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
            let take = if th.value && th.completed {
                true
            } else if (header_inner || inner)
                && !th.value
                && th.tag <= 1
                && !is_binding(t)
                && (Some(th.class) == rc.array || Some(th.class) == rc.manifest)
            {
                true
            } else {
                literal
                    && !th.value
                    && th.tag == 1
                    && !is_binding(t)
                    && (Some(th.class) == rc.array || Some(th.class) == rc.plan)
            };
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
    pub(crate) fn loaded(
        space: &Space,
        base: u64,
        chunks: &[Chunk],
        nil: Oop,
        root: Oop,
        classes: &ClassTable,
    ) {
        let Some(path) = std::env::var_os("MANYTALK_FROZEN_CENSUS") else {
            return;
        };
        let mut state = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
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
        let mut guard = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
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
        let mut guard = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = guard.as_mut() {
            let _ = writeln!(state.out, "compacted\tthe census stops here");
        }
        *guard = None;
    }
}
