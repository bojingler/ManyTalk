//! **The heap verifier** (ADR-034 E.4; ADR-033 D.4, shared with zoning's prototype; slice WS-RC0;
//! spec §29): compiled for the tests and for the never-shipped feature `heap-verify` alone, and
//! run there after every collection — a copy's (`SharedHeap::collect_world`) and the layout
//! oracle's compaction (`crate::slide_oracle`) —, the world still stopped, so that every check of
//! the tests and of a GC-stress run of a `heap-verify` build (`manytalk --features heap-verify`)
//! meets a heap the collection left whole. A fault panics, naming it.
//!
//! [`SharedHeap::verify_heap`] checks the active semispace: the chunk table a sorted partition of
//! the carved words with no discarded chunk left; every header valid — an assigned format kind,
//! neither GC bit, the object within its chunk's top, `REMOTE` (ADR-T01 D.1) on a stand-in's shape
//! alone —; every reference slot of every object that
//! holds oops at an object's first word below the active semispace's top; the heap's own roots
//! (`nil`, the image root, the class table) so too; and the `IdTable` naming exactly the objects
//! whose header says they have an ID.
//!
//! **The check before a slide** (ADR-034 A.2: "every reference slot of every marked object refers to
//! a marked object"), which comes with the compaction's mark (WS-RC1), is
//! `verify_marked`: given the marked objects and the mark of a word, it walks their reference
//! slots. The layout oracle calls it over its own marks before it slides.
//!
//! A zoned heap (ADR-033) adds the young zone's active semispace to what references may reach; a
//! single zone has none.

use std::collections::HashSet;

use mt_core::{Header0, Oop};

use crate::SharedHeap;
use crate::space::View;

/// What the heap verifier found wrong (ADR-034 E.4; ADR-033 D.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeapFault {
    /// The chunk table is no sorted partition of the carved words `0..top`: `what` says how.
    Chunks {
        /// The carved words.
        top: usize,
        /// What is wrong.
        what: String,
    },
    /// The object whose first word is `at` has no valid header: `what` says why.
    Header {
        /// The word index of the object's first word.
        at: usize,
        /// The raw H0.
        h0: u64,
        /// What is wrong.
        what: &'static str,
    },
    /// A reference slot — word `slot` of the object at `holder`, or a root of the heap's own when
    /// `holder` is `None` — refers to `target`, which is no object's first word below the active
    /// semispace's top: `what` says why.
    Reference {
        /// The holder's first word, `None` for a root of the heap's own.
        holder: Option<usize>,
        /// The slot's word index (a root's position among the heap's own roots).
        slot: usize,
        /// The reference.
        target: Oop,
        /// What is wrong.
        what: &'static str,
    },
    /// The `IdTable` and the headers' ID bits disagree: `what` says how.
    Ids {
        /// What is wrong.
        what: String,
    },
}

impl std::fmt::Display for HeapFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeapFault::Chunks { top, what } => {
                write!(f, "the chunk table over {top} carved words: {what}")
            }
            HeapFault::Header { at, h0, what } => {
                write!(f, "the object at word {at}: H0 {h0:#018x} {what}")
            }
            HeapFault::Reference {
                holder: Some(holder),
                slot,
                target,
                what,
            } => write!(
                f,
                "word {slot} of the object at word {holder} refers to {target:?}, {what}"
            ),
            HeapFault::Reference {
                holder: None,
                slot,
                target,
                what,
            } => write!(f, "the heap's own root {slot} refers to {target:?}, {what}"),
            HeapFault::Ids { what } => write!(f, "the IdTable: {what}"),
        }
    }
}

impl std::error::Error for HeapFault {}

/// What a verification walked (ADR-034 E.4): the tests read it to see that a check had work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapVerified {
    /// The objects walked.
    pub objects: usize,
    /// The reference slots checked.
    pub references: usize,
    /// The chunks of the table.
    pub chunks: usize,
}

/// One bit per word of `0..n`: the first words of the objects the walk found.
struct Starts(Vec<u64>);

impl Starts {
    fn new(n: usize) -> Starts {
        Starts(vec![0; n.div_ceil(64)])
    }

    fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }

    fn get(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
}

/// The word index of `target` in `space` when it lies below `top`, else why not.
fn index_below(space: View<'_>, top: usize, target: Oop) -> Result<usize, &'static str> {
    if !space.covers(target.raw()) {
        return Err("outside the active semispace");
    }
    let i = ((target.raw() - space.base) >> 3) as usize;
    if i >= top {
        return Err("above the active semispace's top");
    }
    Ok(i)
}

/// ADR-034 A.2's check before a slide (E.4; the hook WS-RC1's mark calls): every reference slot of
/// every object in `objects` — the marked objects, by their first words, in `space` below `top` —
/// refers to a word below `top` that `marked` says is marked. Answers the reference slots checked.
pub(crate) fn verify_marked(
    space: View<'_>,
    top: usize,
    objects: impl IntoIterator<Item = usize>,
    marked: &dyn Fn(usize) -> bool,
) -> Result<usize, HeapFault> {
    let mut references = 0;
    for at in objects {
        let shape = space.shape_at(at).ok_or(HeapFault::Header {
            at,
            h0: space.load(at),
            what: "has no valid header before the slide",
        })?;
        if !shape.format.holds_oops() {
            continue;
        }
        for slot in at + shape.body_offset..at + shape.total_words() {
            let target = Oop::from_raw(space.load(slot));
            if !target.is_reference() {
                continue;
            }
            references += 1;
            // ADR-033 stage C: a reference into the frozen region, which no compaction marks, is
            // no fault (its base two strides above the heap's, the semispaces' pair aligned).
            #[cfg(not(windows))]
            if crate::space::in_region_range(space.base, target.raw()) {
                continue;
            }
            let i = index_below(space, top, target).map_err(|what| HeapFault::Reference {
                holder: Some(at),
                slot,
                target,
                what,
            })?;
            if !marked(i) {
                return Err(HeapFault::Reference {
                    holder: Some(at),
                    slot,
                    target,
                    what: "a marked object's reference to an unmarked word before the slide",
                });
            }
        }
    }
    Ok(references)
}

impl SharedHeap {
    /// The heap verifier (ADR-034 E.4; ADR-033 D.4; see the module documentation) over the active
    /// semispace, with the world stopped or no other handle running: the first fault it finds, or
    /// what it walked.
    pub fn verify_heap(&self) -> Result<HeapVerified, HeapFault> {
        let space = self.active_space();
        // ADR-027 B.1 (ii): on the reservation's arm one view of the carved words for the walk.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        let top = space.top();
        let chunks = crate::lock(&self.chunks).chunks.clone();
        let mut done = HeapVerified {
            chunks: chunks.len(),
            ..HeapVerified::default()
        };
        // The chunk table: a sorted partition of the carved words, no discarded chunk left.
        let mut next = 0;
        for (k, c) in chunks.iter().enumerate() {
            let fault = |what: String| HeapFault::Chunks { top, what };
            if c.start != next {
                return Err(fault(format!(
                    "chunk {k} {c:?} starts at {}, the words before end at {next}",
                    c.start
                )));
            }
            if !(c.start <= c.top && c.top <= c.end) {
                return Err(fault(format!("chunk {k} {c:?}: its top outside it")));
            }
            if c.discarded {
                return Err(fault(format!(
                    "chunk {k} {c:?} is discarded after a collection"
                )));
            }
            next = c.end;
        }
        if next != top {
            return Err(HeapFault::Chunks {
                top,
                what: format!("the chunks end at {next}"),
            });
        }
        // Every header valid, every object within its chunk's top; the first words noted.
        let mut starts = Starts::new(top);
        let mut objects = Vec::new();
        let mut with_id = 0;
        for c in &chunks {
            let mut at = c.start;
            while at < c.top {
                let h0 = space.load(at);
                let header = Header0::from_raw(h0);
                let fault = |what| HeapFault::Header { at, h0, what };
                if header.format().is_none() {
                    return Err(fault("has an unassigned format kind"));
                }
                if header.raw() & Header0::GC_BITS != 0 {
                    return Err(fault("carries a GC bit after the collection"));
                }
                let shape = space
                    .shape_at(at)
                    .ok_or(fault("has no shape within the carved words"))?;
                let end = at.saturating_add(shape.total_words());
                if end > c.top {
                    return Err(fault("ends past its chunk's top"));
                }
                // ADR-T01 D.1 (slice tessera-hood-standin): a stand-in's mark on its shape only,
                // an identity byte object of the stand-in's size and tag 1, as the loader checks.
                if header.remote()
                    && !(header.branch() == mt_core::Branch::Identity
                        && shape.format == mt_core::Format::Bytes
                        && shape.len == mt_core::layout::stand_in::SIZE
                        && mt_core::Header1::from_raw(space.load(at + 1)).tag()
                            == mt_core::Tag::VALUE)
                {
                    return Err(fault("carries REMOTE on an object that is not a stand-in"));
                }
                starts.set(at);
                objects.push((at, shape));
                with_id += usize::from(header.has_id());
                at = end;
            }
        }
        done.objects = objects.len();
        // ADR-033 stage C (G.8): the frozen region's objects, walked from its base, every header
        // valid, none forwarded or marked; their first words noted apart.
        #[cfg(not(windows))]
        let region = self.region_space();
        #[cfg(not(windows))]
        let mut region_starts = Starts::new(region.top());
        #[cfg(not(windows))]
        let mut region_objects = Vec::new();
        #[cfg(not(windows))]
        {
            let mut at = 0;
            while at < region.top() {
                let h0 = region.load(at);
                let header = Header0::from_raw(h0);
                let fault = |what| HeapFault::Header { at, h0, what };
                if header.format().is_none() {
                    return Err(fault("in the frozen region has an unassigned format kind"));
                }
                if header.raw() & Header0::GC_BITS != 0 {
                    return Err(fault("in the frozen region carries a GC bit"));
                }
                let shape = region
                    .shape_at(at)
                    .ok_or(fault("in the frozen region has no shape"))?;
                region_starts.set(at);
                region_objects.push((at, shape));
                with_id += usize::from(header.has_id());
                at += shape.total_words();
            }
        }
        // Every reference slot at an object's first word below the top.
        #[cfg(windows)]
        let check = |holder: Option<usize>, slot: usize, target: Oop| {
            let i = index_below(space, top, target).map_err(|what| HeapFault::Reference {
                holder,
                slot,
                target,
                what,
            })?;
            if starts.get(i) {
                Ok(())
            } else {
                Err(HeapFault::Reference {
                    holder,
                    slot,
                    target,
                    what: "not an object's first word",
                })
            }
        };
        // ADR-033 stage C: a reference may reach an object's first word in the frozen region too.
        #[cfg(not(windows))]
        let check = |holder: Option<usize>, slot: usize, target: Oop| {
            if region.covers(target.raw()) {
                let i = ((target.raw() - region.base) >> 3) as usize;
                return if i < region.top() && region_starts.get(i) {
                    Ok(())
                } else {
                    Err(HeapFault::Reference {
                        holder,
                        slot,
                        target,
                        what: "not an object's first word in the frozen region",
                    })
                };
            }
            let i = index_below(space, top, target).map_err(|what| HeapFault::Reference {
                holder,
                slot,
                target,
                what,
            })?;
            if starts.get(i) {
                Ok(())
            } else {
                Err(HeapFault::Reference {
                    holder,
                    slot,
                    target,
                    what: "not an object's first word",
                })
            }
        };
        // The frozen region's slots: each an immediate, a region object's or an active one's.
        #[cfg(not(windows))]
        for &(at, shape) in &region_objects {
            if !shape.format.holds_oops() {
                continue;
            }
            for slot in at + shape.body_offset..at + shape.total_words() {
                let target = Oop::from_raw(region.load(slot));
                if target.is_reference() {
                    done.references += 1;
                    check(None, slot, target).map_err(|f| HeapFault::Reference {
                        holder: Some(at),
                        slot,
                        target,
                        what: match f {
                            HeapFault::Reference { what, .. } => what,
                            _ => "a frozen region's slot",
                        },
                    })?;
                }
            }
        }
        for &(at, shape) in &objects {
            if !shape.format.holds_oops() {
                continue;
            }
            for slot in at + shape.body_offset..at + shape.total_words() {
                let target = Oop::from_raw(space.load(slot));
                if target.is_reference() {
                    done.references += 1;
                    check(Some(at), slot, target)?;
                }
            }
        }
        // The heap's own roots: `nil`, the image root, the class table.
        let mut own = vec![self.nil(), self.image_root()];
        self.classes.trace(&mut |o| own.push(*o));
        for (k, &root) in own.iter().enumerate() {
            if root.is_reference() {
                check(None, k, root)?;
            }
        }
        // The IdTable: exactly the objects whose header says they have an ID.
        let ids = crate::lock(&self.ids);
        let mut keys = HashSet::with_capacity(ids.len());
        for (oop, _) in ids.iter() {
            check(None, usize::MAX, oop).map_err(|f| HeapFault::Ids {
                what: format!("a key: {f}"),
            })?;
            #[cfg(not(windows))]
            let word = if region.covers(oop.raw()) {
                region.load(((oop.raw() - region.base) >> 3) as usize)
            } else {
                space.load(((oop.raw() - space.base) >> 3) as usize)
            };
            #[cfg(windows)]
            let word = space.load(((oop.raw() - space.base) >> 3) as usize);
            if !Header0::from_raw(word).has_id() {
                return Err(HeapFault::Ids {
                    what: format!("{oop:?} has an entry and no ID bit"),
                });
            }
            keys.insert(oop.raw());
        }
        if keys.len() != with_id {
            return Err(HeapFault::Ids {
                what: format!("{} entries, {with_id} objects with the ID bit", keys.len()),
            });
        }
        Ok(done)
    }

    /// [`SharedHeap::verify_heap`] after a collection, a fault a panic that names it (the tests
    /// and the `heap-verify` build; ADR-034 E.4).
    pub(crate) fn verify_after_collection(&self, what: &str) {
        if let Err(fault) = self.verify_heap() {
            panic!("heap-verify (ADR-034 E.4) after {what}: {fault}");
        }
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier with it.
        #[cfg(all(feature = "frozen-verify", not(windows)))]
        self.verify_region(what);
    }
}

/// What the region verifier checked in this process (WS-FC4's review, m1): its exit line.
#[cfg(all(feature = "frozen-verify", not(windows)))]
struct RegionTotals {
    /// The collections after which the region was checked, and those of heaps with none.
    verified: std::sync::atomic::AtomicU64,
    unformed: std::sync::atomic::AtomicU64,
    /// The region's words compared with their snapshot, and the outward slots checked.
    words: std::sync::atomic::AtomicU64,
    outward: std::sync::atomic::AtomicU64,
    /// The table's region Symbols at the last check.
    symbols: std::sync::atomic::AtomicU64,
}

#[cfg(all(feature = "frozen-verify", not(windows)))]
static REGION_TOTALS: RegionTotals = RegionTotals {
    verified: std::sync::atomic::AtomicU64::new(0),
    unformed: std::sync::atomic::AtomicU64::new(0),
    words: std::sync::atomic::AtomicU64::new(0),
    outward: std::sync::atomic::AtomicU64::new(0),
    symbols: std::sync::atomic::AtomicU64::new(0),
};

#[cfg(all(feature = "frozen-verify", not(windows)))]
use std::sync::atomic::Ordering as AtomicOrdering;

/// The region verifier's exit line (the test build `frozen-verify`; WS-FC4's review, m1): the
/// collections after which it checked the region, the words and outward slots it compared and the
/// table's region Symbols at the last check — or that it checked nothing, no heap of the process
/// having formed the region (`--gc-frozen-code off`).
#[cfg(all(feature = "frozen-verify", not(windows)))]
pub fn region_report() -> String {
    let t = &REGION_TOTALS;
    let get = |a: &std::sync::atomic::AtomicU64| a.load(AtomicOrdering::Relaxed);
    if get(&t.verified) == 0 {
        return format!(
            "frozen-verify: nothing checked: no heap formed the frozen region ({} collections \
             without one; --gc-frozen-code off?)",
            get(&t.unformed)
        );
    }
    format!(
        "frozen-verify: the region checked after {} collections ({} of heaps without one), {} \
         region words compared with their snapshot, {} outward slots, {} region Symbols in the \
         table at the last check; no store into the region, every outward slot listed",
        get(&t.verified),
        get(&t.unformed),
        get(&t.words),
        get(&t.outward),
        get(&t.symbols),
    )
}

/// **The region verifier** (ADR-033 stage C, G.8; the test build `frozen-verify`): after every
/// collection the frozen region against its load's snapshot — every word the same but the outward
/// slots and a header's HAS_ID bit —, the outward list exactly the region's slots that refer out
/// of it, and the symbol table still holding every region Symbol it held at the load; and before a
/// requested collection, under `MANYTALK_FROZEN_REPORT`, a mark of the whole heap from the roots
/// with the region traced as any object, the outward list no root, which counts the region's
/// garbage (G.6's second reading).
#[cfg(all(feature = "frozen-verify", not(windows)))]
impl SharedHeap {
    /// The region's Symbols the symbol table holds.
    pub(crate) fn region_table_symbols(&self) -> u64 {
        let space = self.active_space();
        let Some(table) = crate::gc::SymbolTable::find(space, self.image_root()) else {
            return 0;
        };
        let array = ((table.array.raw() - space.base) >> 3) as usize;
        let shape = space
            .shape_at(array)
            .expect("the symbol array has a header");
        (0..table.size)
            .filter(|&k| self.in_region(Oop::from_raw(space.load(array + shape.body_offset + k))))
            .count() as u64
    }

    /// The region verifier's checks after a collection, a fault a panic that names it.
    pub(crate) fn verify_region(&self, what: &str) {
        let region = self.region_space();
        let state = self.region_state();
        let snapshot = crate::lock(&state.snapshot);
        let Some(snapshot) = snapshot.as_deref() else {
            REGION_TOTALS.unformed.fetch_add(1, AtomicOrdering::Relaxed);
            return;
        };
        let fault = |text: String| -> ! {
            panic!("frozen-verify (ADR-033 stage C, G.8) after {what}: {text}");
        };
        // The outward slots and the objects' first words as bits over the region's words, read
        // once for each of its 1.7 million words in the kernel image after every collection
        // (slice WS-FC4: two hash sets made this check about ten times dearer than the heap
        // verifier's, a parallel test past its 10 s limit under GC stress), sized at each call:
        // a re-form changes the region's words (slice WS-FC3).
        let words = region.top().max(snapshot.len());
        let start_list: Box<[u32]> = crate::lock(&state.starts).clone();
        let mut outward = Starts::new(words);
        for &k in crate::lock(&state.outward).iter() {
            outward.set(k as usize);
        }
        let mut starts = Starts::new(words);
        for &k in start_list.iter() {
            starts.set(k as usize);
        }
        if region.top() != snapshot.len() {
            fault(format!(
                "{} words, {} at the load",
                region.top(),
                snapshot.len()
            ));
        }
        // The region's oop slots, by its objects' shapes.
        let mut oop_slots = Starts::new(region.top());
        for &k in start_list.iter() {
            let k = k as usize;
            if let Some(shape) = region.shape_at(k)
                && shape.format.holds_oops()
            {
                for slot in k + shape.body_offset..k + shape.total_words() {
                    oop_slots.set(slot);
                }
            }
        }
        for (k, &was) in snapshot.iter().enumerate() {
            let now = region.load(k);
            if outward.get(k) {
                let o = Oop::from_raw(now);
                if o.is_reference() && region.covers(now) {
                    fault(format!("outward slot {k} refers into the region: {o:?}"));
                }
                continue;
            }
            let same = if starts.get(k) {
                (now ^ was) & !Header0::HAS_ID == 0
            } else {
                now == was
            };
            if !same {
                fault(format!("word {k} is {now:#018x}, {was:#018x} at the load"));
            }
            let o = Oop::from_raw(now);
            if oop_slots.get(k) && o.is_reference() && !region.covers(now) {
                // A reference out of the region in a slot the list does not name (the exactness
                // check: a slot that was outward at the load is in the list).
                fault(format!(
                    "word {k} refers out of the region and is no outward slot"
                ));
            }
        }
        let symbols = self.region_table_symbols();
        let at_load = state
            .table_symbols
            .load(std::sync::atomic::Ordering::Relaxed);
        if symbols < at_load {
            fault(format!(
                "the symbol table holds {symbols} region Symbols, {at_load} at the load or the \
                 last re-form"
            ));
        }
        let t = &REGION_TOTALS;
        t.verified.fetch_add(1, AtomicOrdering::Relaxed);
        t.words
            .fetch_add(snapshot.len() as u64, AtomicOrdering::Relaxed);
        t.outward.fetch_add(
            crate::lock(&state.outward).len() as u64,
            AtomicOrdering::Relaxed,
        );
        t.symbols.store(symbols, AtomicOrdering::Relaxed);
    }

    /// The region verifier's mark before a requested collection (G.6, G.8): the region's objects
    /// no root reaches, counted into the region's state.
    pub(crate) fn count_region_garbage(
        &self,
        roots: &mut [&mut dyn crate::Roots],
        lent: &[&crate::WorkerSlot],
    ) {
        use std::sync::atomic::Ordering;
        let space = self.active_space();
        let region = self.region_space();
        let starts: Box<[u32]> = crate::lock(&self.region_state().starts).clone();
        if starts.is_empty() {
            return;
        }
        let symbol_array = crate::gc::SymbolTable::find(space, self.image_root()).map(|t| t.array);
        let mut active = Starts::new(space.top());
        let mut frozen = Starts::new(region.top());
        let mut work: Vec<Oop> = Vec::new();
        let mut push = |o: &mut Oop| work.push(*o);
        let mut nil = self.nil();
        push(&mut nil);
        let mut root = self.image_root();
        push(&mut root);
        self.classes.trace(&mut push);
        for r in roots.iter_mut() {
            r.trace(crate::Visit::Read, &mut push);
        }
        for slot in lent {
            slot.trace_lent(crate::Visit::Read, &mut push);
        }
        // The mark: `kept` counts the semispace's words it marks in its second phase.
        let mark = |work: &mut Vec<Oop>,
                    active: &mut Starts,
                    frozen: &mut Starts,
                    kept: &mut (u64, u64)| {
            while let Some(o) = work.pop() {
                if !o.is_reference() {
                    continue;
                }
                let (view, i): (&crate::space::Space, usize) = if region.covers(o.raw()) {
                    let i = ((o.raw() - region.base) >> 3) as usize;
                    if frozen.get(i) {
                        continue;
                    }
                    frozen.set(i);
                    (region, i)
                } else if space.covers(o.raw()) {
                    let i = ((o.raw() - space.base) >> 3) as usize;
                    if i >= space.top() || active.get(i) {
                        continue;
                    }
                    active.set(i);
                    (space, i)
                } else {
                    continue;
                };
                let Some(shape) = view.shape_at(i) else {
                    continue;
                };
                if std::ptr::eq(view, space) {
                    kept.0 += 1;
                    kept.1 += shape.total_words() as u64;
                }
                let strong = matches!(
                    shape.format,
                    mt_core::Format::Pointers
                        | mt_core::Format::CompiledCode
                        | mt_core::Format::Ephemeron
                ) && Some(o) != symbol_array;
                if strong {
                    for s in i + shape.body_offset..i + shape.total_words() {
                        work.push(Oop::from_raw(view.load(s)));
                    }
                }
            }
        };
        let mut first = (0u64, 0u64);
        mark(&mut work, &mut active, &mut frozen, &mut first);
        let (mut objects, mut words) = (0u64, 0u64);
        let mut dead = Vec::new();
        for &k in starts.iter() {
            let k = k as usize;
            if !frozen.get(k) {
                objects += 1;
                words += region.shape_at(k).map_or(0, |s| s.total_words()) as u64;
                dead.push(k);
            }
        }
        // The review's m3 (G.6): what the dead region objects' outward slots keep alive in the
        // semispace beyond what the roots reach — copied at every collection though garbage.
        for k in dead {
            if let Some(shape) = region.shape_at(k)
                && shape.format.holds_oops()
            {
                for s in k + shape.body_offset..k + shape.total_words() {
                    let o = Oop::from_raw(region.load(s));
                    if o.is_reference() && !region.covers(o.raw()) {
                        work.push(o);
                    }
                }
            }
        }
        let mut kept = (0u64, 0u64);
        mark(&mut work, &mut active, &mut frozen, &mut kept);
        let state = self.region_state();
        state.garbage_marks.fetch_add(1, Ordering::Relaxed);
        state.garbage_objects.store(objects, Ordering::Relaxed);
        state.garbage_words.store(words, Ordering::Relaxed);
        state.kept_objects.store(kept.0, Ordering::Relaxed);
        state.kept_words.store(kept.1, Ordering::Relaxed);
    }
}
