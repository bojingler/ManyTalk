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

use mt_core::layout::{
    class_object, globals_table, method_dictionary, special_objects, well_known_classes,
};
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
    /// The rule's classes as the walk read them (a re-form's fold-in takes them again: class
    /// indices are never reused).
    pub(crate) rc: Option<RuleClasses>,
}

impl Selection {
    fn new(n: usize) -> Selection {
        Selection {
            bits: vec![0; n.div_ceil(64)],
            objects: 0,
            words: 0,
            code_objects: 0,
            code_words: 0,
            rc: None,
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

    /// The selected objects' first words, ascending: each word's set bits by their trailing zeros,
    /// so that a re-form's selection over a large semispace skips its empty words at once (slice
    /// WS-FC3).
    pub(crate) fn starts(&self) -> impl Iterator<Item = usize> + '_ {
        self.bits.iter().enumerate().flat_map(|(k, &w)| {
            let mut rest = w;
            std::iter::from_fn(move || {
                (rest != 0).then(|| {
                    let b = rest.trailing_zeros() as usize;
                    rest &= rest - 1;
                    k * 64 + b
                })
            })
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

/// The word index of `oop` in `space` when it is a reference below `top` to an object whose header
/// is no forwarding one (a discarded chunk's object at the load, a copied one; the fold-in excludes
/// the discarded chunks by their ranges).
fn index_of(space: &Space, top: usize, oop: Oop) -> Option<usize> {
    if !oop.is_reference() || !space.covers(oop.raw()) {
        return None;
    }
    let i = ((oop.raw() - space.base) >> 3) as usize;
    (i < top
        && Header0::from_raw(space.load(i))
            .forwarding_address()
            .is_none())
    .then_some(i)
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

/// G.1's step from one slot (ADR-033 G.1; the load's walk and since slice WS-FC3 the re-form's
/// fold-in, H.9, take it alike): whether the object `th` that slot `k` of a holder refers to is
/// taken — a completed value; a code object's inner identity object, an `Array` or a
/// `CaptureManifest` of tag 0 or 1 that is no binding, reached from a code object's header slots
/// (`TEMPS`, `PRAGMAS`, `PRIMITIVE`, a block's `MANIFEST`, `SOURCE`) or below such an object; a
/// read-only literal, an `Array` or a `CapturePlan` of tag 1 that is no binding, from a code
/// object's literal slots — and, where it is, whether the walk below it is the code's inner one.
/// `code` says whether the holder is a method or a block, `inner` whether the walk reached the
/// holder on an inner path, `binding` whether `th` is one of the bindings code modification
/// rebinds in place. A code object as `th` is the caller's: a seed at the load, a block folded with
/// its method at a re-form.
fn rule_step(
    rc: &RuleClasses,
    code: bool,
    inner: bool,
    k: usize,
    th: &Head,
    binding: bool,
) -> Option<bool> {
    // A block's MANIFEST shares the method's PRAGMAS index.
    let header_inner = code
        && matches!(
            k,
            code::TEMPS | code::PRAGMAS_OR_MANIFEST | code::PRIMITIVE | code::SOURCE
        );
    let literal = code && k >= code::LITERALS_START;
    // A completed value; a code object's inner identity object; a read-only literal that is no
    // binding.
    let completed_value = th.value && th.completed;
    let inner_object = (header_inner || inner)
        && !th.value
        && th.tag <= 1
        && !binding
        && (Some(th.class) == rc.array || Some(th.class) == rc.manifest);
    let read_only_literal = literal
        && !th.value
        && th.tag == 1
        && !binding
        && (Some(th.class) == rc.array || Some(th.class) == rc.plan);
    (completed_value || inner_object || read_only_literal)
        .then_some(header_inner || inner || literal)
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
            // A code object reached through a slot (a block literal, a home method) is a seed.
            if let Some(inner_below) = rule_step(&rc, code, inner, k, &th, is_binding(t))
                && !is_code(&th)
            {
                sel.set(t);
                stack.push((t, inner_below));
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
    sel.rc = Some(rc);
    sel
}

/// What a re-form folds into the region (ADR-033 H.9; slice WS-FC3): the semispace objects G.1's
/// rule takes from the installed code, those that fit the region's reservation in address order.
#[derive(Debug, Default)]
pub(crate) struct Fold {
    /// The first words of the objects folded, ascending, in the semispace.
    pub(crate) starts: Vec<usize>,
    /// Their words, and of them the code objects' (methods and blocks).
    pub(crate) words: usize,
    pub(crate) code_objects: usize,
    /// What the rule took but the reservation could not hold (H.9: "folds what fits, in address
    /// order, and counts the rest"), left in the semispace behind outward slots.
    pub(crate) cut_objects: usize,
    pub(crate) cut_words: usize,
}

/// **The fold-in's selection** (ADR-033 H.9; the administrator's decision D136; slice WS-FC3):
/// G.1's rule run after the re-form's mark, in its stop, from the **installed** code — every
/// method of the method dictionaries of the classes in the class table that lies in the semispace
/// `from` (`top` its carved words), a region method skipped by its address — over the marked
/// semispace objects (`marked`, the re-form's mark by first words). Each such method qualifies; so
/// do the `CompiledBlock`s, the code's inner objects and the read-only literals that are no binding
/// reached from it through code and immutable literals only ([`rule_step`]), and the Symbols and
/// the completed values those name. **Never folded**: a method no dictionary holds (a doit's, one
/// replaced and still running, one the lowering is still building) — reached through a slot, it is
/// left where it is —; any binding, the globals' and the class variables' (G.1's exclusion by
/// name); an object whose tag is not 0 or 1; one in an open attempt's chunk (`chunks`' labels, as
/// `Heap::attempt_of` reads them); one in a discarded chunk (§28.4).
/// What the walk takes is folded in address order while it fits `room`, the words the region's
/// reservation leaves above the slid region's top; the rest is counted and stays.
///
/// `rc` are the rule's classes as the load read them (class indices are never reused). The test
/// build's seeded defect `any_tag` (`MANYTALK_FROZEN_DEFECT=fold-tag`, H.9) also folds the bindings
/// a folded code object's literal slots name, whatever their tag, which the write guard catches at
/// their next store.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fold_select(
    from: &Space,
    top: usize,
    chunks: &[Chunk],
    marked: &dyn Fn(usize) -> bool,
    root: Oop,
    classes: &ClassTable,
    rc: &RuleClasses,
    room: usize,
    any_tag: bool,
) -> Fold {
    let excluded = bindings(from, top, root, classes);
    let is_binding = |i: usize| excluded.binary_search(&i).is_ok();
    // The chunks whose objects never fold: an open attempt's, and a discarded one's.
    let closed: Vec<(usize, usize)> = chunks
        .iter()
        .filter(|c| c.attempt.is_some() || c.discarded)
        .map(|c| (c.start, c.top))
        .collect();
    let in_closed = |i: usize| {
        let k = closed.partition_point(|&(start, _)| start <= i);
        k > 0 && i < closed[k - 1].1
    };
    // Whether the object at `i` may fold at all: a live object's first word (never a discarded
    // one's forwarded header), outside the closed chunks, of tag 0 or 1.
    let eligible = |i: usize, binding_ok: bool| -> bool {
        if Header0::from_raw(from.load(i))
            .forwarding_address()
            .is_some()
            || in_closed(i)
        {
            return false;
        }
        if !marked(i) {
            return false;
        }
        binding_ok || Header1::from_raw(from.load(i + 1)).tag().0 <= 1
    };
    let is_code = |h: &Head| Some(h.class) == rc.method || Some(h.class) == rc.block;
    let mut sel = Selection::new(top);
    let mut stack: Vec<(usize, bool)> = Vec::new();
    let live_head = |i: usize| Some(head(from, i));
    // The seeds: the installed methods in the semispace.
    for (_, record) in classes.iter() {
        let Some(ch) = index_of(from, top, record.class_object).and_then(live_head) else {
            continue;
        };
        let Some(mh) = slot(from, &ch, class_object::METHOD_DICTIONARY)
            .and_then(|o| index_of(from, top, o))
            .and_then(live_head)
        else {
            continue;
        };
        let Some(ah) = slot(from, &mh, method_dictionary::METHODS)
            .and_then(|o| index_of(from, top, o))
            .and_then(live_head)
        else {
            continue;
        };
        for k in 0..if ah.format.holds_oops() { ah.len } else { 0 } {
            let Some(m) = slot(from, &ah, k).and_then(|o| index_of(from, top, o)) else {
                continue;
            };
            if sel.get(m) || !eligible(m, false) {
                continue;
            }
            if Some(head(from, m).class) == rc.method {
                sel.set(m);
                stack.push((m, false));
            }
        }
    }
    while let Some((i, inner)) = stack.pop() {
        let h = head(from, i);
        let code = is_code(&h);
        let n = if h.format.holds_oops() { h.len } else { 0 };
        for k in 0..n {
            let Some(t) = slot(from, &h, k).and_then(|o| index_of(from, top, o)) else {
                continue;
            };
            let binding = is_binding(t);
            // The seeded defect: a binding a literal slot names, whatever its tag.
            let defect = any_tag && code && k >= code::LITERALS_START && binding;
            if sel.get(t) || !eligible(t, defect) {
                continue;
            }
            let th = head(from, t);
            let take = if defect {
                Some(false)
            } else if is_code(&th) {
                // A block goes with the code that names it; a method only from its dictionary.
                (Some(th.class) == rc.block).then_some(false)
            } else if Some(th.class) == rc.symbol {
                Some(false)
            } else {
                rule_step(rc, code, inner, k, &th, binding)
            };
            if let Some(inner_below) = take {
                sel.set(t);
                stack.push((t, inner_below));
            }
        }
    }
    let mut fold = Fold::default();
    let mut cut = false;
    for i in sel.starts() {
        let h = head(from, i);
        if !cut && fold.words + h.words <= room {
            fold.starts.push(i);
            fold.words += h.words;
            fold.code_objects += usize::from(is_code(&h));
        } else {
            cut = true;
            fold.cut_objects += 1;
            fold.cut_words += h.words;
        }
    }
    fold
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
/// WS-FC1 on macOS and Linux and since WS-FC2 on Windows, formed where `HeapConfig::frozen` asks;
/// on Windows' reservation arm committed as the load and each re-form's fold fill it, ADR-024 B.6
/// as amended): a space of its own at `base + 2·SPACE_STRIDE`, made at the session's load from
/// the rule's selection and never copied, traced, carved or given back; its slots that refer out
/// of it, the **outward list**, are roots of every collection, the copy forwarding them and the
/// compaction marking and rewriting them; every other reference into it is left as it is by the
/// address test. The report, its counters and the floor's alternative read are the measuring
/// build `frozen-knobs`'s (H.2), the verifier and its seeded defects the test build
/// `frozen-verify`'s.
pub(crate) mod region {
    use std::cell::RefCell;
    use std::sync::atomic::AtomicU64;
    #[cfg(feature = "frozen-knobs")]
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, OnceLock};

    use mt_core::{Header0, Oop};

    use crate::classes::ClassTable;
    use crate::gc::{Roots, Visit};
    use crate::space::{Chunk, SPACE_STRIDE, Space};

    /// The region's base above a heap's.
    pub(crate) const fn base_of(heap_base: u64) -> u64 {
        heap_base + 2 * SPACE_STRIDE
    }

    /// What a heap knows of its region, beside its space (`SharedHeap::spaces[REGION]`).
    ///
    /// The lists change only at a re-form (ADR-033 G.7, H.9; slice WS-FC3), inside its stop; each
    /// sits behind a lock of its own, which a collection's leader takes once (the outward list's
    /// trace) and `RuntimeDiagnostics frozenCode` once for its count.
    #[derive(Default)]
    pub(crate) struct Region {
        /// The outward list (G.3): the region's word indices whose oop refers out of it, set after
        /// the load's copy and remade by every re-form; empty for a heap the load gave no region.
        pub(crate) outward: Mutex<Box<[u32]>>,
        /// The region's objects' first words, ascending (the record, the report, the verifier and
        /// the re-form's slide).
        pub(crate) starts: Mutex<Box<[u32]>>,
        /// The rule's classes as the load read them (G.1), which the re-form's fold-in takes again
        /// (H.9): class indices are never reused.
        pub(crate) rule: OnceLock<super::RuleClasses>,
        /// The region's words as the load or the last re-form left them (the region verifier's
        /// snapshot, G.8; taken again after each re-form, H.9), with the verifier's bitmaps derived
        /// from them since slice WS-K87 (`crate::verify::Snapshot`).
        #[cfg(feature = "frozen-verify")]
        pub(crate) snapshot: Mutex<Option<crate::verify::Snapshot>>,
        /// The nanoseconds the region itself cost the load (`RuntimeDiagnostics frozenCode`'s
        /// `formMillis`, H.1; the review of slice WS-FC1, m2): the rule's walk and the layout
        /// before the heap's relocation copy, the `IdTable`'s region entries and the outward list
        /// after it; 0 where the load formed no region.
        pub(crate) form_ns: AtomicU64,
        /// The nanoseconds the whole load took (`Heap::load_configured`: decoding, validation, the
        /// reservation, the class table, the relocation copy and the region's cost, if any;
        /// `frozenCode`'s `loadMillis`), at either setting; 0 for a heap no load made.
        pub(crate) load_ns: AtomicU64,
        /// The re-forms' record (G.7, H.9; slice WS-FC3): `RuntimeDiagnostics frozenCode`'s and
        /// the report's.
        pub(crate) reforms: Mutex<Reforms>,
        /// A re-form's map through its slide, held for the stop's copy alone (G.7; slice WS-FC3;
        /// `crate::reform`): `None` at every other time, so that every other copy leaves a
        /// reference into the region as it is (the address test).
        pub(crate) map: Mutex<Option<crate::reform::RegionMap>>,
        /// Whether a method of the region was ever taken out of its dictionary
        /// (`SharedHeap::region_code_was_replaced`; slice WS-LY1).
        pub(crate) was_replaced: std::sync::atomic::AtomicBool,
        /// The ceiling's trigger's back-off (H.9; slice WS-FC3's judgement): after a declined
        /// attempt the collection count before which the next is not made.
        pub(crate) retry_at: std::sync::atomic::AtomicU64,
        /// The words of the region's methods replaced or removed at an install since the load or
        /// the last re-form (`SharedHeap::note_code_replaced`): the ceiling's trigger's estimate
        /// of the region's garbage (the integrator's ruling on the batch review's m4).
        pub(crate) replaced_words: AtomicU64,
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
        /// The region's Symbols in the symbol table after the load or the last re-form (the
        /// region verifier's count).
        #[cfg(feature = "frozen-verify")]
        pub(crate) table_symbols: AtomicU64,
    }

    /// The re-forms of a heap's region so far (ADR-033 G.7, H.9; slice WS-FC3).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Reforms {
        /// The re-forms done.
        pub(crate) count: u64,
        /// The re-forms a ceiling's pressure began and B.2's test, the region's garbage counted,
        /// declined: the collection compacted as it would have (H.9's trigger under a ceiling).
        pub(crate) declined: u64,
        /// The words and objects the re-forms reclaimed (dead region objects) and folded (new code
        /// moved in), and those the rule took but the reservation could not hold.
        pub(crate) reclaimed_words: u64,
        pub(crate) reclaimed_objects: u64,
        pub(crate) folded_words: u64,
        pub(crate) folded_objects: u64,
        pub(crate) cut_words: u64,
        /// The last re-form's: its words reclaimed and folded, and its pause by phase in
        /// nanoseconds — the mark, the selection, the slide, the fold, the copy (H.9's `gc-log`
        /// phases) — and the whole stop.
        pub(crate) last_reclaimed_words: u64,
        pub(crate) last_folded_words: u64,
        pub(crate) last_phases_ns: [u64; 5],
        pub(crate) last_pause_ns: u64,
        /// The threads that scanned an object in the last re-form's mark, and the most in one.
        pub(crate) last_mark_threads: u64,
        pub(crate) most_mark_threads: u64,
    }

    impl Region {
        /// The outward list's length.
        pub(crate) fn outward_len(&self) -> usize {
            crate::lock(&self.outward).len()
        }

        /// The region's objects.
        pub(crate) fn objects(&self) -> usize {
            crate::lock(&self.starts).len()
        }
    }

    /// The region's reservation for a load that selected `words` words (ADR-033 H.9; slice
    /// WS-FC3's judgement): four times them and at least 8 Mi words (64 MiB), address space whose
    /// pages a re-form touches as it fills them, so that a session may fold in new code up to
    /// about three times the image's code before a fold-in is cut; references are virtual,
    /// `base + 8 × index`, so the reservation's size moves no oop.
    pub(crate) fn reservation_words(words: usize) -> usize {
        words.saturating_mul(4).max(RESERVE_AT_LEAST_WORDS)
    }

    /// [`reservation_words`]' floor: 64 MiB.
    pub(crate) const RESERVE_AT_LEAST_WORDS: usize = 8 << 20;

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
        // H.9 (slice WS-FC3): reserved beyond the selected words, for the re-forms' fold-in; on
        // Windows' reservation arm committed up to them alone (slice WS-FC2; ADR-024 B.6).
        let space = Space::region(region_base, reservation_words(sel.words), sel.words);
        let mut slots = Vec::new();
        let mut starts = Vec::with_capacity(sel.objects);
        {
            let region = space.view();
            let mut r = 0usize;
            for i in sel.starts() {
                let h = super::head(from, i);
                for k in 0..h.words {
                    region.store(r + k, from.load(i + k));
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
            space,
            slots: LoadSlots { slots },
            starts,
            rule: sel.rc,
        }
    }

    /// A load's formed region, before the heap holds it.
    pub(crate) struct Formed {
        pub(crate) space: Space,
        pub(crate) slots: LoadSlots,
        pub(crate) starts: Vec<u32>,
        /// The rule's classes the selection read (the re-form's fold-in takes them again).
        pub(crate) rule: Option<super::RuleClasses>,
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
        let r = *crate::lock(&state.reforms);
        let [mark, select, slide, fold, copy] = r.last_phases_ns;
        format!(
            "frozen: region_words={} objects={} outward_slots={} form_ns={} load_ns={} traces={} \
             trace_ns={} garbage_marks={} garbage_objects={} garbage_words={} kept_objects={} \
             kept_words={} reserved_words={} reforms={} reforms_declined={} reclaimed_words={} \
             reclaimed_objects={} folded_words={} folded_objects={} cut_words={} \
             last_reclaimed_words={} last_folded_words={} last_mark_ns={mark} \
             last_select_ns={select} last_slide_ns={slide} last_fold_ns={fold} \
             last_copy_ns={copy} last_reform_ns={} last_mark_threads={} most_mark_threads={}",
            region.top(),
            state.objects(),
            state.outward_len(),
            state.form_ns.load(Ordering::Relaxed),
            state.load_ns.load(Ordering::Relaxed),
            state.traces.load(Ordering::Relaxed),
            state.trace_ns.load(Ordering::Relaxed),
            state.garbage_marks.load(Ordering::Relaxed),
            state.garbage_objects.load(Ordering::Relaxed),
            state.garbage_words.load(Ordering::Relaxed),
            state.kept_objects.load(Ordering::Relaxed),
            state.kept_words.load(Ordering::Relaxed),
            region.max_words(),
            r.count,
            r.declined,
            r.reclaimed_words,
            r.reclaimed_objects,
            r.folded_words,
            r.folded_objects,
            r.cut_words,
            r.last_reclaimed_words,
            r.last_folded_words,
            r.last_pause_ns,
            r.last_mark_threads,
            r.most_mark_threads,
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
    /// `frozen-knobs`' alternative read on the semispace's own L, `MANYTALK_FROZEN_FLOOR=own`, is
    /// retired (H.2; the administrator's decision D138; slice WS-FC6).
    pub(crate) fn floor_extra(region_words: usize) -> usize {
        region_words
    }

    /// Drops a region the loader left pending when the heap it was for was refused (G.1).
    pub(crate) fn drop_pending() {
        PENDING.with(|p| drop(p.borrow_mut().take()));
    }

    impl crate::WorldStop<'_> {
        /// Stores into the frozen region (ADR-033 G.4 as amended by slice WS-LY2): each of `patches`
        /// is an object there, one of its slots and what the slot holds from now on. The one
        /// writer besides the collector, for the new bytecodes of code whose class has changed its
        /// layout (§28.3), and for nothing else. With the world stopped nobody reads the slot
        /// meanwhile, and every other worker sees the store from its next step on.
        ///
        /// Each value lies outside the region, so its slot joins the **outward list**: every
        /// collection takes it as a root and rewrites it. A re-form keeps the value where it is, for
        /// it folds only what code outside the region reaches. The list stays ascending and names a
        /// slot once. What the slot referred to, where it lies in the region, is garbage there now
        /// and is counted so (H.9).
        ///
        /// # Panics
        ///
        /// Where an object doesn't lie in the region or has no such slot, and where a value is no
        /// reference into the active semispace: one in the region needs no outward slot, and one in
        /// a process's local space would die with it.
        pub fn patch_region(&mut self, patches: &[(Oop, usize, Oop)]) {
            if patches.is_empty() {
                return;
            }
            let heap = &**self;
            let region = heap.region_space();
            let mut slots = Vec::with_capacity(patches.len());
            for &(object, slot, value) in patches {
                assert!(heap.in_region(object), "{object:?} is not in the region");
                assert!(
                    value.is_reference() && heap.active_space().covers(value.raw()),
                    "{value:?} is not in the active semispace"
                );
                let old = heap.slot(object, slot);
                let at = heap.oop_body(object, slot).1 + slot;
                region.store(at, value.raw());
                slots.push(at as u32);
                if old.is_reference() && heap.in_region(old) {
                    // Not as a method taken out of its dictionary (`note_code_replaced`): the region
                    // holds no code more that no dictionary leads to.
                    let words = heap.object_words(old) as u64;
                    let replaced = &heap.region_state().replaced_words;
                    replaced.fetch_add(words, std::sync::atomic::Ordering::Relaxed);
                }
            }
            let mut outward = crate::lock(&heap.region_state().outward);
            let mut list = std::mem::take(&mut *outward).into_vec();
            list.extend(slots);
            list.sort_unstable();
            list.dedup();
            *outward = list.into();
        }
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
        /// The re-form's fold-in (H.9; slice WS-FC3) takes the bindings a folded code object's
        /// literal slots name, whatever their tag (`fold-tag`; the write guard at their next
        /// store).
        FoldTag,
        /// A forwarding header of a folded object not followed: one of the new region's slots
        /// that name a folded object left out of the copy's roots (`fold-forward`; the heap
        /// verifier: a reference outside the active semispace after the copy).
        FoldForward,
        /// An outward slot kept after its target was folded (`fold-outward`; the region verifier:
        /// the outward list names a slot that refers into the region).
        FoldOutward,
        /// A folded Symbol dropped from the symbol table (`fold-symbols`; the region verifier's
        /// count: every region Symbol in the table after a re-form).
        FoldSymbols,
        /// The reclaim's half: one semispace slot's region reference left at its address before
        /// the slide (`reform-map`; the heap verifier: no object's first word in the region).
        ReformMap,
        /// The reclaim's half: the region's `IdTable` entries carried at their keys before the
        /// slide (`reform-ids`; the heap verifier's `IdTable` check).
        ReformIds,
        /// The reclaim's half: one moved reference in a region slot left at its old address by
        /// the slide (`reform-slide`; the slide's layout oracle).
        ReformSlide,
        /// Slice WS-K87's three, of the region verifier's bitmaps kept from one check to the
        /// next, each made once at the first check that finds them built, before it and past the
        /// write guard; the region verifier catches each. A region word no list names changed
        /// (`cached-word`: the comparison with the snapshot).
        CachedWord,
        /// An object's header changed, its size one less, a shape the kept oop-slot bits no
        /// longer match (`cached-header`: the comparison, at the header's word).
        CachedHeader,
        /// An outward slot dropped from the list without a re-take (`cached-outward`: the bits
        /// built again from the list, then the comparison or the list's exactness).
        CachedOutward,
        /// The review of slice WS-K87, made as the three above: a word changed in the region's
        /// first part of the comparison and one in its last (`cached-two-parts`: the comparison
        /// spread over the collection's threads names the lower word), the two words written to
        /// the standard error.
        CachedTwoParts,
        /// An object's header put into the outward list without a re-take (`cached-header-outward`:
        /// the bits built again from the list name the entry, no oop slot).
        CachedHeaderOutward,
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
                Some("fold-tag") => Some(Defect::FoldTag),
                Some("fold-forward") => Some(Defect::FoldForward),
                Some("fold-outward") => Some(Defect::FoldOutward),
                Some("fold-symbols") => Some(Defect::FoldSymbols),
                Some("reform-map") => Some(Defect::ReformMap),
                Some("reform-ids") => Some(Defect::ReformIds),
                Some("reform-slide") => Some(Defect::ReformSlide),
                Some("cached-word") => Some(Defect::CachedWord),
                Some("cached-header") => Some(Defect::CachedHeader),
                Some("cached-outward") => Some(Defect::CachedOutward),
                Some("cached-two-parts") => Some(Defect::CachedTwoParts),
                Some("cached-header-outward") => Some(Defect::CachedHeaderOutward),
                _ => None,
            },
        )
    }

    /// Whether the defect `d` is seeded (`MANYTALK_FROZEN_DEFECT`; the test build `frozen-verify`,
    /// never elsewhere).
    #[inline]
    #[cfg_attr(not(feature = "frozen-verify"), allow(unused_variables))]
    pub(crate) fn seeded(d: &str) -> bool {
        #[cfg(feature = "frozen-verify")]
        {
            let name = match defect() {
                Some(Defect::FoldTag) => "fold-tag",
                Some(Defect::FoldForward) => "fold-forward",
                Some(Defect::FoldOutward) => "fold-outward",
                Some(Defect::FoldSymbols) => "fold-symbols",
                Some(Defect::ReformMap) => "reform-map",
                Some(Defect::ReformIds) => "reform-ids",
                Some(Defect::ReformSlide) => "reform-slide",
                _ => "",
            };
            name == d
        }
        #[cfg(not(feature = "frozen-verify"))]
        false
    }

    /// The words a re-form's fold may take at most in the measuring build `frozen-knobs` (and the
    /// test build `frozen-verify`): `MANYTALK_FROZEN_ROOM=<words>`, read once, so that a test
    /// meets H.9's cut — a fold-in that would pass the reservation folds what fits and counts the
    /// rest — without filling 64 MiB (the batch review's n3); the reservation's room elsewhere.
    pub(crate) fn room_cap() -> usize {
        #[cfg(feature = "frozen-knobs")]
        {
            static ROOM: OnceLock<usize> = OnceLock::new();
            *ROOM.get_or_init(|| {
                std::env::var("MANYTALK_FROZEN_ROOM")
                    .ok()
                    .map_or(usize::MAX, |text| {
                        text.trim().parse::<usize>().unwrap_or_else(|_| {
                            panic!("MANYTALK_FROZEN_ROOM is a whole number of words, not {text:?}")
                        })
                    })
            })
        }
        #[cfg(not(feature = "frozen-knobs"))]
        usize::MAX
    }

    /// Every how many collections a re-form runs in the measuring build `frozen-knobs` (and the
    /// test build `frozen-verify`, which has it): `MANYTALK_FROZEN_REFORM=<n>`, read once, so that
    /// GC stress and C.4's determinism meet re-forms under the image suite (ADR-033 H.9's checks;
    /// slice WS-FC3); none elsewhere, nor without it.
    pub(crate) fn reform_every() -> Option<u64> {
        #[cfg(feature = "frozen-knobs")]
        {
            static EVERY: OnceLock<Option<u64>> = OnceLock::new();
            *EVERY.get_or_init(|| {
                let text = std::env::var("MANYTALK_FROZEN_REFORM").ok()?;
                let n = text.trim().parse::<u64>().unwrap_or_else(|_| {
                    panic!("MANYTALK_FROZEN_REFORM is a whole number of collections, not {text:?}")
                });
                (n > 0).then_some(n)
            })
        }
        #[cfg(not(feature = "frozen-knobs"))]
        None
    }
}
