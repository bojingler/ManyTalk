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
//! alone, an instance with at least the named slots that its class's record tells (§28.3; slice
//! WS-LY1: what a change of a class's layout that misses an instance breaks), no Float that an
//! immediate holds (ADR-001's amendment on SmallFloats: each Float has one form) —; every reference slot of every object that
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
//!
//! **What they cost** (slice WS-K87; ADR-033's and ADR-034's notes of the slice): the heap
//! verifier walks the objects twice, the headers, then the slots, keeping no list of shapes; the
//! region verifier keeps its bitmaps with its snapshot (`RegionBits`) and compares 64 words at a
//! time; and both verifiers' scans of the words run in parts spread over the collection's threads
//! through the heap's job slot (`SharedHeap::in_parts`), the fault reported the one a scan in order
//! finds first.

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
    /// The instance at `at`, in the frozen region or not, has fewer slots than its class's record
    /// names.
    Slots {
        /// The word index of the object's first word.
        at: usize,
        /// Whether it lies in the frozen region.
        region: bool,
        /// Its class.
        class: mt_core::ClassIndex,
        /// Its slots.
        slots: usize,
        /// The named slots by the record.
        named: usize,
    },
    /// The object at `at`, in the frozen region or not, is the Float `value`, which an immediate
    /// holds: the two would be one value and not `==`.
    Float {
        /// The word index of the object's first word.
        at: usize,
        /// Whether it lies in the frozen region.
        region: bool,
        /// Its bits.
        bits: u64,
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
            HeapFault::Slots {
                at,
                region,
                class,
                slots,
                named,
            } => {
                let place = if *region { " in the frozen region" } else { "" };
                write!(
                    f,
                    "the object at word {at}{place}, of class {}, has {slots} slots, fewer slots \
                     than its class's record names: {named}",
                    class.get()
                )
            }
            HeapFault::Float { at, region, bits } => {
                let place = if *region { " in the frozen region" } else { "" };
                let value = f64::from_bits(*bits);
                write!(
                    f,
                    "the object at word {at}{place} is the Float {value:?}, which is an immediate"
                )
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

    /// The words in `from..to` whose bit is set, in order.
    fn ones(&self, from: usize, to: usize) -> impl Iterator<Item = usize> + '_ {
        let first = from / 64;
        let last = to.div_ceil(64).min(self.0.len());
        (first..last)
            .flat_map(move |c| {
                let mut bits = self.0[c];
                std::iter::from_fn(move || {
                    (bits != 0).then(|| {
                        let i = c * 64 + bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        i
                    })
                })
            })
            .filter(move |&i| i >= from && i < to)
    }

    /// The bits of the words `64 * c .. 64 * c + 64`, word `64 * c + i` at bit `i` (0 past `n`).
    #[cfg(any(test, feature = "frozen-verify"))]
    fn chunk(&self, c: usize) -> u64 {
        self.0.get(c).copied().unwrap_or(0)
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

/// The words of one part of a verification spread over the collection's threads (slice WS-K87):
/// about 0.2 ms of a check's work.
pub(crate) const PART_WORDS: usize = 1 << 15;

/// A verification's parts, offered to the collection's other threads through the heap's job slot
/// (ADR-032 B.1, A.3: the stopped workers' and the woken copy threads' look, the seats, the
/// retraction that waits until no helper is inside): each part scanned once, by whichever thread
/// claims it, its answer kept in its place.
struct Parts<'a, T> {
    /// The next part to claim.
    next: std::sync::atomic::AtomicUsize,
    /// The scan of a part.
    scan: &'a (dyn Fn(usize) -> T + Sync),
    /// The parts' answers, by part.
    answers: Box<[std::sync::OnceLock<T>]>,
}

impl<T: Send + Sync> crate::gc_par::Helpable for Parts<'_, T> {
    fn participate(&self) -> bool {
        let mut took = false;
        loop {
            let part = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(answer) = self.answers.get(part) else {
                return took;
            };
            let _ = answer.set((self.scan)(part));
            took = true;
        }
    }

    fn what(&self) -> &'static str {
        "a verifier's scan in parts"
    }
}

impl<T> Parts<'_, T> {
    /// The answers in part order, once every part was claimed and scanned: a part's answer missing
    /// is a panic, never a part skipped.
    fn into_answers(self) -> Vec<T> {
        self.answers
            .into_iter()
            .map(|answer| answer.into_inner().expect("every part was scanned"))
            .collect()
    }
}

/// The first fault of a check whose scan ran in parts (slice WS-K87): `answers` in part order, each
/// its part's first fault in address order, so that the answer of the first part that found one is
/// the fault a scan of every word in order meets first.
#[cfg(any(test, feature = "frozen-verify"))]
fn first_in_order<F>(answers: Vec<Option<F>>) -> Option<F> {
    answers.into_iter().flatten().next()
}

/// The heap verifier's slot walk in parts (slice WS-K87): the reference slots the parts counted, or
/// the fault of the first part in part order that found one, the one the walk in order meets first.
fn counted_in_order(answers: Vec<Result<usize, HeapFault>>) -> Result<usize, HeapFault> {
    let mut references = 0;
    for answer in answers {
        references += answer?;
    }
    Ok(references)
}

impl SharedHeap {
    /// `scan` over the parts `0..count`, spread over the threads of the collection's round (slice
    /// WS-K87; ADR-032 B.1): the job is published to the heap's job slot, where the stopped
    /// workers and the copy threads woken for the round take a seat as they take one of the copy's,
    /// the caller scanning beside them; outside a stop, or with no thread to help, the caller
    /// scans every part. The answers in part order, every part scanned once whoever scanned it, so
    /// that a check's first fault is the one a scan in order finds.
    fn in_parts<T: Send + Sync>(&self, count: usize, scan: impl Fn(usize) -> T + Sync) -> Vec<T> {
        use crate::gc_par::Helpable;
        let job = Parts {
            next: std::sync::atomic::AtomicUsize::new(0),
            scan: &scan,
            answers: (0..count).map(|_| std::sync::OnceLock::new()).collect(),
        };
        if count > 1 {
            /// Withdraws the job when the caller is done, or unwinds: `retract` waits until no
            /// helper is inside it.
            struct Retract<'a>(&'a crate::gc_par::JobSlot);
            impl Drop for Retract<'_> {
                fn drop(&mut self) {
                    self.0.retract();
                }
            }
            let slot = self.copiers.slot();
            // SAFETY: the job, once published to the heap's job slot, is withdrawn by `retract`
            // (`Retract`'s drop) below, which waits until no helper is inside it, before `job`
            // goes out of scope — the copy's own pattern (`gc_par`'s `copy_parallel`). A slot
            // another heap's job holds leaves every part to the caller (`JobSlot::publish`).
            let published = unsafe { slot.publish(&job, count - 1) };
            let _retract = published.then(|| Retract(slot));
            // The held idle workers look at the job slot when woken, as the compaction wakes them
            // (ADR-032 B.1; `compact.rs`), so that they join from the start.
            if published {
                for worker in self.slots() {
                    worker.wake_for_seats();
                }
            }
            job.participate();
        } else {
            job.participate();
        }
        job.into_answers()
    }
}

/// ADR-034 A.2's check before a slide (E.4; the hook WS-RC1's mark calls): every reference slot of
/// every object in `objects` — the marked objects, by their first words, in `space` below `top` —
/// refers to a word below `top` that `marked` says is marked — a reference into space 3 by what
/// `forward` maps it to, its object's copy in the tail (ADR-037 H; slice WS-Y4). Answers the
/// reference slots checked.
pub(crate) fn verify_marked(
    space: View<'_>,
    top: usize,
    objects: impl IntoIterator<Item = usize>,
    marked: &dyn Fn(usize) -> bool,
    forward: &dyn Fn(Oop) -> Oop,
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
            // ADR-037 H (slice WS-Y4): a reference into space 3 by its object's copy in the tail.
            let target = forward(target);
            // ADR-033 stage C: a reference into the frozen region, which no compaction marks, is
            // no fault (its base two strides above the heap's, the semispaces' pair aligned).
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
    /// Whether the instance of shape `shape` at `at` has fewer slots than its class's record names.
    /// More are no fault: a class has an indexed part or none, and no record tells which. A stand-in
    /// carries the class of its remote object, a compiled method or block has slots of its own.
    fn named_slots(
        &self,
        at: usize,
        region: bool,
        shape: &crate::space::Shape,
    ) -> Result<(), HeapFault> {
        use mt_core::Format::{Ephemeron, Pointers, Weak};
        let class = shape.header.class_index();
        let named = match self.classes.get(class) {
            Some(record) if matches!(shape.format, Pointers | Weak | Ephemeron) => {
                record.instance_size as usize
            }
            _ => 0,
        };
        if shape.header.remote() || shape.len >= named {
            return Ok(());
        }
        Err(HeapFault::Slots {
            at,
            region,
            class,
            slots: shape.len,
            named,
        })
    }

    /// Whether the object of shape `shape` at `at`, whose first slot is `word`, is a Float that has to be
    /// an immediate.
    fn float_form(
        &self,
        at: usize,
        region: bool,
        shape: &crate::space::Shape,
        word: impl FnOnce() -> u64,
    ) -> Result<(), HeapFault> {
        if shape.format != mt_core::Format::Words
            || shape.len != 1
            || !shape.header.completed()
            || self.classes.immediates().small_float != Some(shape.header.class_index())
        {
            return Ok(());
        }
        let bits = word();
        match Oop::small_float(f64::from_bits(bits)) {
            None => Ok(()),
            Some(_) => Err(HeapFault::Float { at, region, bits }),
        }
    }

    /// Whether every object of the semispace's chunks has the named slots that its class's record
    /// names, at any moment of a stop: a collection need not have gone before.
    pub(crate) fn verify_slots(&self) -> Result<(), HeapFault> {
        let space = self.active_space();
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        for c in &crate::lock(&self.chunks).chunks {
            let mut at = c.start;
            while at < c.top {
                let shape = space.shape_at(at).expect("the objects lie back to back");
                self.named_slots(at, false, &shape)?;
                at += shape.total_words();
            }
        }
        Ok(())
    }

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
        // The objects are walked twice, the slots in the second walk, where a list of every
        // object's shape cost the verifier about a tenth of its time (slice WS-K87): the walks
        // read the same words, nothing moving in between.
        let mut starts = Starts::new(top);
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
                // an identity byte object of the stand-in's size and tag 1, never RESIZED (D205),
                // as the loader checks.
                if header.remote()
                    && !(header.branch() == mt_core::Branch::Identity
                        && !header.resized()
                        && shape.format == mt_core::Format::Bytes
                        && shape.len == mt_core::layout::stand_in::SIZE
                        && mt_core::Header1::from_raw(space.load(at + 1)).tag()
                            == mt_core::Tag::VALUE)
                {
                    return Err(fault("carries REMOTE on an object that is not a stand-in"));
                }
                self.named_slots(at, false, &shape)?;
                self.float_form(at, false, &shape, || space.load(at + shape.body_offset))?;
                starts.set(at);
                done.objects += 1;
                with_id += usize::from(header.has_id());
                at = end;
            }
        }
        // ADR-033 stage C (G.8): the frozen region's objects, walked from its base, every header
        // valid, none forwarded or marked; their first words noted apart.
        let region = self.region_space();
        // The region's top read once (slice WS-K87: an atomic load at every reference into it).
        let region_top = region.top();
        let mut region_starts = Starts::new(region_top);
        {
            let mut at = 0;
            while at < region_top {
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
                // Slice WS-K87: within the region's top, so that the slots' walk, spread over the
                // collection's threads, reads no word past it.
                if at.saturating_add(shape.total_words()) > region_top {
                    return Err(fault("in the frozen region ends past its top"));
                }
                self.named_slots(at, true, &shape)?;
                self.float_form(at, true, &shape, || region.load(at + shape.body_offset))?;
                region_starts.set(at);
                with_id += usize::from(header.has_id());
                at += shape.total_words();
            }
        }
        // Every reference slot at an object's first word below the top.
        // ADR-033 stage C: a reference may reach an object's first word in the frozen region too.
        let check = |holder: Option<usize>, slot: usize, target: Oop| {
            if region.covers(target.raw()) {
                let i = ((target.raw() - region.base) >> 3) as usize;
                return if i < region_top && region_starts.get(i) {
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
        // Since slice WS-K87 in parts of the words, each the objects whose first words lie in it
        // (the bits the walk noted), spread over the collection's threads; the first fault of the
        // first part that has one is the first a walk in order meets.
        let region_slots = |at: usize, references: &mut usize| -> Result<(), HeapFault> {
            let shape = region
                .shape_at(at)
                .expect("the first walk found a shape here");
            if !shape.format.holds_oops() {
                return Ok(());
            }
            for slot in at + shape.body_offset..at + shape.total_words() {
                let target = Oop::from_raw(region.load(slot));
                if target.is_reference() {
                    *references += 1;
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
            Ok(())
        };
        let active_slots = |at: usize, references: &mut usize| -> Result<(), HeapFault> {
            let shape = space
                .shape_at(at)
                .expect("the first walk found a shape here");
            if !shape.format.holds_oops() {
                return Ok(());
            }
            for slot in at + shape.body_offset..at + shape.total_words() {
                let target = Oop::from_raw(space.load(slot));
                if target.is_reference() {
                    *references += 1;
                    check(Some(at), slot, target)?;
                }
            }
            Ok(())
        };
        for (starts, words, slots) in [
            (
                &region_starts,
                region_top,
                &region_slots as &(dyn Fn(usize, &mut usize) -> _ + Sync),
            ),
            (&starts, top, &active_slots),
        ] {
            let answers = self.in_parts(words.div_ceil(PART_WORDS), |part| {
                let mut references = 0;
                let from = part * PART_WORDS;
                for at in starts.ones(from, (from + PART_WORDS).min(words)) {
                    slots(at, &mut references)?;
                }
                Ok::<_, HeapFault>(references)
            });
            done.references += counted_in_order(answers)?;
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
            let word = if region.covers(oop.raw()) {
                region.load(((oop.raw() - region.base) >> 3) as usize)
            } else {
                space.load(((oop.raw() - space.base) >> 3) as usize)
            };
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

    /// After a copy that reshapes (§28.3): every instance of a class that got another shape is one
    /// that the copy gave it to. An instance that it missed has the right header and, where its class
    /// shrank or keeps its size, slots enough: the count alone tells. None lies in the frozen region,
    /// which no copy reaches.
    #[cfg(any(test, feature = "heap-verify"))]
    pub(crate) fn verify_reshaped(&self, reshaping: &crate::reshape::Reshaping<'_>, given: &[u64]) {
        let space = self.active_space();
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        let region = self.region_space();
        let is_one = |shape: &crate::space::Shape| reshaping.map(shape.header).is_some();
        let mut found = Vec::new();
        for chunk in &crate::lock(&self.chunks).chunks {
            let mut at = chunk.start;
            while at < chunk.top {
                let shape = space.shape_at(at).expect("the heap was verified");
                if let Some((class, _)) = reshaping.map(shape.header) {
                    reshaping.count(&mut found, class);
                }
                at += shape.total_words();
            }
        }
        assert_eq!(
            found, given,
            "heap-verify: the instances of reshaped classes, and those that the copy gave their new \
             shape (§28.3)"
        );
        let mut at = 0;
        while at < region.top() {
            let shape = region.shape_at(at).expect("the heap was verified");
            assert!(
                !is_one(&shape),
                "heap-verify: an instance of a reshaped class in the frozen region (§28.3)"
            );
            at += shape.total_words();
        }
    }

    /// [`SharedHeap::verify_heap`] after a collection, a fault a panic that names it (the tests
    /// and the `heap-verify` build; ADR-034 E.4).
    pub(crate) fn verify_after_collection(&self, what: &str) {
        if let Err(fault) = self.verify_heap() {
            panic!("heap-verify (ADR-034 E.4) after {what}: {fault}");
        }
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier with it.
        #[cfg(feature = "frozen-verify")]
        self.verify_region(what);
    }
}

/// The region verifier's snapshot (ADR-033 G.8): the region's words as the load or the last
/// re-form left them, and since slice WS-K87 the verifier's bitmaps derived from them, kept with
/// them, so that a re-take — the load's, each re-form's — drops the bitmaps together with the words
/// they were derived from (see [`RegionBits`]).
#[cfg(feature = "frozen-verify")]
pub(crate) struct Snapshot {
    /// The region's words when it was taken.
    words: Box<[u64]>,
    /// The bitmaps, built at the first check after the snapshot was taken (`None` before).
    bits: Option<RegionBits>,
}

#[cfg(feature = "frozen-verify")]
impl Snapshot {
    /// The region's carved words now, the bitmaps not yet built.
    pub(crate) fn of(region: &crate::space::Space) -> Snapshot {
        Snapshot {
            words: (0..region.top()).map(|k| region.load(k)).collect(),
            bits: None,
        }
    }
}

/// **The region verifier's bitmaps** over the region's words (ADR-033 G.8; slice WS-K87, which
/// keeps them from one collection to the next where WS-FC4's verifier built them at every one):
/// the outward slots, the objects' first words, the oop slots of those objects by their shapes in
/// the snapshot, and two that let the comparison skip the reference tests of the words that did
/// not change (see [`first_region_fault`]).
///
/// **What they rest on.** [`RegionBits::build`] reads the snapshot's words, the outward list, the
/// list of first words and the region's base, and nothing else, so the bits are valid exactly while
/// those are what they were built from: the snapshot by its identity (the bits live in it, and
/// every re-take makes a new snapshot without them), the two lists and the base by equality,
/// compared at every check, so that a list changed without a re-take rebuilds them. The bits never
/// stand in for a check of the region's words: every word is compared with the snapshot at every
/// check, whichever thread compares its part (`SharedHeap::in_parts`). A header changed since the
/// snapshot, whose shape the oop-slot bits would now misread, is caught by that comparison at the
/// header's own word, which comes before every slot of its object, so the first fault named is the
/// one bits derived afresh would name.
#[cfg(any(test, feature = "frozen-verify"))]
struct RegionBits {
    /// The outward list and the list of first words the bits were built from.
    outward_list: Box<[u32]>,
    starts_list: Box<[u32]>,
    /// The region's base.
    base: u64,
    /// The outward slots.
    outward: Starts,
    /// The objects' first words.
    starts: Starts,
    /// The slots of the objects that hold oops, by their shapes in the snapshot.
    oop_slots: Starts,
    /// The oop slots outside the outward list whose word in the snapshot refers out of the region:
    /// the list's exactness fails at each of them wherever its word is still the snapshot's (none
    /// in a region the load or a re-form left whole).
    unlisted: Starts,
    /// The first words outside the outward list that are also oop slots (objects overlapping by the
    /// list of first words; none in a whole region): checked word by word, since HAS_ID may differ
    /// at them and change whether they hold a reference.
    odd: Starts,
}

#[cfg(any(test, feature = "frozen-verify"))]
impl RegionBits {
    /// The bits over the snapshot's words from them, the two lists and the region's base; a list
    /// that names a word past them, or an object whose slots reach past them, is a fault (where
    /// WS-FC4's bitmaps panicked out of bounds or passed by their slack to the next 64 words), and
    /// so is an outward entry that is no oop slot (the slice's review: the comparison lets an
    /// outward slot change), its text the answer: only a corrupted list makes one.
    fn build(
        snapshot: &[u64],
        outward_list: &[u32],
        starts_list: &[u32],
        base: u64,
    ) -> Result<Self, String> {
        let words = snapshot.len();
        let listed = |list: &[u32], what: &str| {
            let mut bits = Starts::new(words);
            for &k in list {
                if k as usize >= words {
                    return Err(format!(
                        "{what} names word {k}, past the region's {words} words"
                    ));
                }
                bits.set(k as usize);
            }
            Ok(bits)
        };
        let outward = listed(outward_list, "the outward list")?;
        let starts = listed(starts_list, "the list of first words")?;
        let mut oop_slots = Starts::new(words);
        for &k in starts_list {
            let k = k as usize;
            if let Some((body, end)) = oop_body(snapshot, k) {
                if end > words {
                    return Err(format!(
                        "the object at word {k} reaches word {end}, past the region's {words} words"
                    ));
                }
                for slot in body..end {
                    oop_slots.set(slot);
                }
            }
        }
        // Every outward slot an oop slot (the review of slice WS-K87): a header, a length word or
        // a byte object's word in the list would be left out of the comparison, which lets an
        // outward slot change.
        if let Some(&k) = outward_list.iter().find(|&&k| !oop_slots.get(k as usize)) {
            return Err(format!(
                "the outward list names word {k}, no oop slot of the region's objects"
            ));
        }
        let mut bits = RegionBits {
            outward_list: outward_list.into(),
            starts_list: starts_list.into(),
            base,
            outward,
            starts,
            unlisted: Starts::new(words),
            odd: Starts::new(words),
            oop_slots,
        };
        for (k, &was) in snapshot.iter().enumerate() {
            if bits.oop_slots.get(k) && !bits.outward.get(k) {
                if bits.starts.get(k) {
                    bits.odd.set(k);
                } else if Oop::from_raw(was).is_reference() && !bits.inside(was) {
                    bits.unlisted.set(k);
                }
            }
        }
        Ok(bits)
    }

    /// Whether `w` lies in the region's address range (`Space::covers`).
    #[inline]
    fn inside(&self, w: u64) -> bool {
        w >= self.base && w - self.base < crate::space::SPACE_STRIDE
    }

    /// Whether the bits were built for the region at `base` (the lists and the snapshot's identity
    /// checked apart: the bits live in the snapshot).
    fn fits(&self, base: u64) -> bool {
        self.base == base
    }

    /// Whether the bits were built from this outward list.
    fn fits_outward(&self, outward_list: &[u32]) -> bool {
        *self.outward_list == *outward_list
    }

    /// Whether the bits were built from this list of first words.
    fn fits_starts(&self, starts_list: &[u32]) -> bool {
        *self.starts_list == *starts_list
    }
}

/// The oop slots `body..end` of the object whose first word is `k` in plain `words`, `None` when it
/// holds none or has no shape there: the decode of `Space::shape_at` (the format by
/// `Header0::live_format`, as the heap reads its own headers).
#[cfg(any(test, feature = "frozen-verify"))]
fn oop_body(words: &[u64], k: usize) -> Option<(usize, usize)> {
    let header = Header0::from_raw(*words.get(k)?);
    let format = header.live_format()?;
    let (body_offset, len) = if header.overflow_length() {
        (
            crate::space::HEADER_WORDS + 1,
            usize::try_from(*words.get(k + crate::space::HEADER_WORDS)?).ok()?,
        )
    } else {
        (crate::space::HEADER_WORDS, header.size() as usize)
    };
    format.holds_oops().then(|| {
        let end = k
            .saturating_add(body_offset)
            .saturating_add(crate::space::body_words(format, len));
        (k + body_offset, end)
    })
}

/// What the region verifier finds wrong at one word of the region (ADR-033 G.8), in the order it
/// checks a word.
#[cfg(any(test, feature = "frozen-verify"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegionFault {
    /// An outward slot refers into the region.
    Inward(u64),
    /// The word differs from the snapshot's (at a first word beyond HAS_ID).
    Changed {
        /// The word now and in the snapshot.
        now: u64,
        was: u64,
    },
    /// A slot of an object that holds oops refers out of the region and is no outward slot (the
    /// outward list's exactness).
    Unlisted,
}

#[cfg(any(test, feature = "frozen-verify"))]
impl RegionFault {
    /// The fault's text, word `k`'s, as the verifier has named it since slice WS-FC4.
    fn text(self, k: usize) -> String {
        match self {
            RegionFault::Inward(now) => {
                format!(
                    "outward slot {k} refers into the region: {:?}",
                    Oop::from_raw(now)
                )
            }
            RegionFault::Changed { now, was } => {
                format!("word {k} is {now:#018x}, {was:#018x} at the load")
            }
            RegionFault::Unlisted => {
                format!("word {k} refers out of the region and is no outward slot")
            }
        }
    }
}

/// The region verifier's checks of one word, `now` against the snapshot's `was` (WS-FC4's loop
/// body): an outward slot may hold anything but a reference into the region; every other word is
/// the snapshot's, a first word but for HAS_ID; and a slot of an object that holds oops refers out
/// of the region only as an outward slot.
#[cfg(any(test, feature = "frozen-verify"))]
fn region_word_fault(bits: &RegionBits, k: usize, now: u64, was: u64) -> Option<RegionFault> {
    let o = Oop::from_raw(now);
    if bits.outward.get(k) {
        return (o.is_reference() && bits.inside(now)).then_some(RegionFault::Inward(now));
    }
    let same = if bits.starts.get(k) {
        (now ^ was) & !Header0::HAS_ID == 0
    } else {
        now == was
    };
    if !same {
        return Some(RegionFault::Changed { now, was });
    }
    (bits.oop_slots.get(k) && o.is_reference() && !bits.inside(now))
        .then_some(RegionFault::Unlisted)
}

/// The region's first word with a fault and the fault, comparing `now` (the region's words) with
/// `was` (the snapshot's) 64 words at a time (slice WS-K87). For each chunk a mask of the words
/// that may have a fault, without a branch per word: the words changed beyond what may change (no
/// outward slot; HAS_ID at a first word), the outward slots that hold a reference into the region
/// (read at the outward slots alone), and the words the bits mark — an unchanged oop slot refers
/// out of the region exactly where its word in the snapshot does (`RegionBits::unlisted`), and the
/// odd first words. The mask holds every word with a fault; its words are checked in order by
/// [`region_word_fault`], so that the fault and the word named are the ones WS-FC4's loop over
/// every word named. `now` and `was` are the words from `offset` on, a multiple of 64 (a part of
/// the region: [`SharedHeap::in_parts`]); the words past the shorter of the two are not compared
/// (the caller checks the lengths first).
#[cfg(any(test, feature = "frozen-verify"))]
fn first_region_fault(
    now: &[std::sync::atomic::AtomicU64],
    was: &[u64],
    bits: &RegionBits,
    offset: usize,
) -> Option<(usize, RegionFault)> {
    use std::sync::atomic::Ordering::Relaxed;
    debug_assert!(offset.is_multiple_of(64), "a part starts at a chunk");
    let first = offset / 64;
    for (c, (now_chunk, was_chunk)) in now.chunks(64).zip(was.chunks(64)).enumerate() {
        let c = first + c;
        let lanes = now_chunk.len().min(was_chunk.len());
        let in_chunk = if lanes == 64 { !0 } else { (1u64 << lanes) - 1 };
        let starts = bits.starts.chunk(c);
        let mut changed = 0u64;
        for (i, (n, &w)) in now_chunk.iter().zip(was_chunk).enumerate() {
            // HAS_ID may differ at a first word alone.
            let free = ((starts >> i) & 1).wrapping_neg() & Header0::HAS_ID;
            changed |= u64::from((n.load(Relaxed) ^ w) & !free != 0) << i;
        }
        let outward = bits.outward.chunk(c) & in_chunk;
        let mut inward = 0u64;
        let mut slots = outward;
        while slots != 0 {
            let i = slots.trailing_zeros() as usize;
            let n = now_chunk[i].load(Relaxed);
            inward |= u64::from(Oop::from_raw(n).is_reference() && bits.inside(n)) << i;
            slots &= slots - 1;
        }
        let marked = bits.unlisted.chunk(c) | bits.odd.chunk(c);
        let mut candidates = inward | (!outward & (changed | marked) & in_chunk);
        while candidates != 0 {
            let i = candidates.trailing_zeros() as usize;
            let k = c * 64 + i;
            if let Some(fault) =
                region_word_fault(bits, k, now_chunk[i].load(Relaxed), was_chunk[i])
            {
                return Some((k, fault));
            }
            candidates &= candidates - 1;
        }
    }
    None
}

/// Part `part` of the region verifier's comparison (`SharedHeap::in_parts`): the words
/// `part * PART_WORDS` up to the next part's or the region's end, its first fault in address order.
#[cfg(any(test, feature = "frozen-verify"))]
fn region_part(
    now: &[std::sync::atomic::AtomicU64],
    was: &[u64],
    bits: &RegionBits,
    part: usize,
) -> Option<(usize, RegionFault)> {
    let from = part * PART_WORDS;
    let to = (from + PART_WORDS).min(was.len());
    first_region_fault(&now[from..to], &was[from..to], bits, from)
}

/// The carved words of `space` as one borrow, on every arm (the region verifier's comparison).
#[cfg(any(test, feature = "frozen-verify"))]
fn carved_words(space: &crate::space::Space) -> &[std::sync::atomic::AtomicU64] {
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    {
        space.view().words
    }
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    {
        &space.words[..space.top()]
    }
}

/// What the region verifier checked in this process (WS-FC4's review, m1): its exit line.
#[cfg(feature = "frozen-verify")]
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

#[cfg(feature = "frozen-verify")]
static REGION_TOTALS: RegionTotals = RegionTotals {
    verified: std::sync::atomic::AtomicU64::new(0),
    unformed: std::sync::atomic::AtomicU64::new(0),
    words: std::sync::atomic::AtomicU64::new(0),
    outward: std::sync::atomic::AtomicU64::new(0),
    symbols: std::sync::atomic::AtomicU64::new(0),
};

#[cfg(feature = "frozen-verify")]
use std::sync::atomic::Ordering as AtomicOrdering;

/// The region verifier's exit line (the test build `frozen-verify`; WS-FC4's review, m1): the
/// collections after which it checked the region, the words and outward slots it compared and the
/// table's region Symbols at the last check — or that it checked nothing, no heap of the process
/// having formed the region (`--gc-frozen-code off`).
#[cfg(feature = "frozen-verify")]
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
#[cfg(feature = "frozen-verify")]
impl SharedHeap {
    /// The region's Symbols the symbol table holds.
    pub(crate) fn region_table_symbols(&self) -> u64 {
        let space = self.active_space();
        let root = self.image_root();
        let Some(table) = crate::gc::SymbolTable::find(space.view(), root, self.nil()) else {
            return 0;
        };
        (table.body..table.body + table.slots)
            .filter_map(|s| table.symbol(space.load(s)))
            .filter(|&symbol| self.in_region(symbol))
            .count() as u64
    }

    /// The region verifier's checks after a collection, a fault a panic that names it.
    pub(crate) fn verify_region(&self, what: &str) {
        let region = self.region_space();
        let state = self.region_state();
        let mut snapshot = crate::lock(&state.snapshot);
        let Some(snapshot) = snapshot.as_mut() else {
            REGION_TOTALS.unformed.fetch_add(1, AtomicOrdering::Relaxed);
            return;
        };
        let fault = |text: String| -> ! {
            panic!("frozen-verify (ADR-033 stage C, G.8) after {what}: {text}");
        };
        // The test build's seeded defects of the bitmaps' cache (slice WS-K87): a corruption made
        // after the bitmaps were built, before they are next used.
        if snapshot.bits.is_some() {
            self.seed_after_caching(&snapshot.words);
        }
        if region.top() != snapshot.words.len() {
            fault(format!(
                "{} words, {} at the load",
                region.top(),
                snapshot.words.len()
            ));
        }
        // The outward slots, the objects' first words and the oop slots as bits over the region's
        // words (slice WS-FC4: two hash sets made this check about ten times dearer than the heap
        // verifier's), built at every check until slice WS-K87, which keeps them in the snapshot
        // while the lists are the ones they were built from and builds them again otherwise
        // (`RegionBits`: what they rest on).
        let fits = snapshot.bits.as_ref().is_some_and(|b| {
            b.fits(region.base)
                && b.fits_outward(&crate::lock(&state.outward))
                && b.fits_starts(&crate::lock(&state.starts))
        });
        if !fits {
            let outward: Box<[u32]> = crate::lock(&state.outward).clone();
            let starts: Box<[u32]> = crate::lock(&state.starts).clone();
            match RegionBits::build(&snapshot.words, &outward, &starts, region.base) {
                Ok(bits) => snapshot.bits = Some(bits),
                Err(text) => fault(text),
            }
        }
        let Snapshot {
            words: snapshot,
            bits: Some(bits),
        } = &*snapshot
        else {
            unreachable!("the bits are built above");
        };
        // Every word against the snapshot: an outward slot no reference into the region, every
        // other word the snapshot's (a first word but for HAS_ID), and a reference out of the
        // region in an oop slot only where the list names the slot (the exactness check: a slot
        // that was outward at the load is in the list); 64 words at a time (slice WS-K87).
        let (now, was) = (carved_words(region), &snapshot[..]);
        let found = self.in_parts(was.len().div_ceil(PART_WORDS), |part| {
            region_part(now, was, bits, part)
        });
        if let Some((k, found)) = first_in_order(found) {
            fault(found.text(k));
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
        t.outward
            .fetch_add(bits.outward_list.len() as u64, AtomicOrdering::Relaxed);
        t.symbols.store(symbols, AtomicOrdering::Relaxed);
    }

    /// The test build's seeded defects of the bitmaps' cache (slice WS-K87;
    /// `MANYTALK_FROZEN_DEFECT` `cached-word`, `cached-header`, `cached-outward`, and after the
    /// slice's review `cached-two-parts` and `cached-header-outward`), made once, at the first check
    /// that finds the bitmaps built, through the space's own store (past the write guard, which
    /// would catch them first).
    fn seed_after_caching(&self, snapshot: &[u64]) {
        use crate::frozen::region::{Defect, defect};
        static SEEDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let Some(
            seeded @ (Defect::CachedWord
            | Defect::CachedHeader
            | Defect::CachedOutward
            | Defect::CachedTwoParts
            | Defect::CachedHeaderOutward),
        ) = defect()
        else {
            return;
        };
        if SEEDED.swap(true, AtomicOrdering::Relaxed) {
            return;
        }
        let region = self.region_space();
        let state = self.region_state();
        let listed = |list: &[u32]| {
            let mut bits = Starts::new(snapshot.len());
            for &k in list {
                bits.set(k as usize);
            }
            bits
        };
        match seeded {
            Defect::CachedWord => {
                // The region's last word that is neither a first word nor an outward slot.
                let outward = listed(&crate::lock(&state.outward));
                let starts = listed(&crate::lock(&state.starts));
                let k = (0..snapshot.len())
                    .rev()
                    .find(|&k| !outward.get(k) && !starts.get(k))
                    .expect("the region has a word no list names");
                region.store(k, region.load(k) ^ (1 << 8));
            }
            Defect::CachedHeader => {
                // The first object with an oop slot and its size in its header: one slot less.
                let starts: Box<[u32]> = crate::lock(&state.starts).clone();
                let k = starts
                    .iter()
                    .map(|&k| k as usize)
                    .find(|&k| {
                        let h = Header0::from_raw(snapshot[k]);
                        !h.overflow_length()
                            && h.size() > 0
                            && oop_body(snapshot, k).is_some_and(|(body, end)| end > body)
                    })
                    .expect("the region has an object with an oop slot");
                let h = Header0::from_raw(region.load(k));
                region.store(k, h.with_size(h.size() - 1).raw());
            }
            Defect::CachedOutward => {
                // An outward slot whose word is still the snapshot's (the list's exactness then
                // names it), else the first; dropped from the list, the snapshot not taken again.
                let mut outward = crate::lock(&state.outward);
                let at = outward
                    .iter()
                    .position(|&s| region.load(s as usize) == snapshot[s as usize])
                    .unwrap_or(0);
                let mut list = outward.to_vec();
                list.remove(at);
                *outward = list.into_boxed_slice();
            }
            Defect::CachedTwoParts => {
                // The first word of the first part and the last word of the last part that no
                // list names, a bit of each changed.
                let n = snapshot.len();
                assert!(
                    n > PART_WORDS,
                    "cached-two-parts needs a region of two parts or more: {n} words"
                );
                let outward = listed(&crate::lock(&state.outward));
                let starts = listed(&crate::lock(&state.starts));
                let free = |k: &usize| !outward.get(*k) && !starts.get(*k);
                let low = (0..PART_WORDS.min(n))
                    .find(free)
                    .expect("a free word in part 0");
                let last = (n - 1) / PART_WORDS * PART_WORDS;
                let high = (last..n)
                    .rev()
                    .find(free)
                    .expect("a free word in the last part");
                region.store(high, region.load(high) ^ (1 << 8));
                region.store(low, region.load(low) ^ (1 << 8));
                eprintln!("frozen-verify: cached-two-parts changed words {low} and {high}");
            }
            Defect::CachedHeaderOutward => {
                // The first object's header the list does not name, put into it in order.
                let starts: Box<[u32]> = crate::lock(&state.starts).clone();
                let mut outward = crate::lock(&state.outward);
                let mut list = outward.to_vec();
                let k = starts
                    .iter()
                    .copied()
                    .find(|k| list.binary_search(k).is_err())
                    .expect("a header the outward list does not name");
                let at = list.binary_search(&k).unwrap_err();
                list.insert(at, k);
                *outward = list.into_boxed_slice();
                eprintln!("frozen-verify: cached-header-outward listed word {k}");
            }
            _ => {}
        }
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
        let symbol_array =
            crate::gc::SymbolTable::find(space.view(), self.image_root(), self.nil())
                .map(|t| t.array);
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

#[cfg(test)]
mod tests {
    //! The region verifier's comparison by chunks and its kept bitmaps (slice WS-K87): against a
    //! transcription of WS-FC4's loop over every word, whose bits were built at every check from
    //! the region's shapes, on a region of objects of every kind, clean and with corruptions of
    //! each kind made after the bits were built.

    use mt_core::{Branch, ClassIndex, Format, Header0, Oop};

    use super::{
        HeapFault, PART_WORDS, RegionBits, RegionFault, Starts, carved_words, counted_in_order,
        first_in_order, first_region_fault, region_part,
    };
    use crate::space::{SPACE_STRIDE, Space};

    /// The region's base, and where its references out of it go (a semispace's range).
    const BASE: u64 = 3 * SPACE_STRIDE;
    const OUT: u64 = SPACE_STRIDE;

    /// A small deterministic generator (xorshift).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// A region: its words, its objects' first words and its outward list.
    struct Region {
        words: Vec<u64>,
        starts: Vec<u32>,
        outward: Vec<u32>,
        /// The oop slots, by their objects' shapes.
        oop_slots: Vec<usize>,
    }

    fn header(format: Format, size: u32) -> u64 {
        Header0::new(ClassIndex::new(7).unwrap(), format, Branch::Identity, size).raw()
    }

    /// About `objects` objects: pointers objects (some with an overflow length word), byte objects
    /// and word objects, the pointers' slots small integers, references to the region's objects
    /// and references out of it (the outward list: exactly those).
    fn region(rng: &mut Rng, objects: usize) -> Region {
        let mut words = Vec::new();
        let mut starts = Vec::new();
        let mut oop_slots = Vec::new();
        for _ in 0..objects {
            let k = words.len();
            starts.push(k as u32);
            match rng.below(5) {
                0 | 1 => {
                    let size = rng.below(7);
                    words.push(header(Format::Pointers, size as u32));
                    words.push(rng.next());
                    oop_slots.extend(words.len()..words.len() + size);
                    words.extend(std::iter::repeat_n(0, size));
                }
                2 => {
                    let size = 2 + rng.below(4);
                    words.push(
                        Header0::from_raw(header(Format::Pointers, 0))
                            .with_overflow_length()
                            .raw(),
                    );
                    words.push(rng.next());
                    words.push(size as u64);
                    oop_slots.extend(words.len()..words.len() + size);
                    words.extend(std::iter::repeat_n(0, size));
                }
                3 => {
                    let len = rng.below(40);
                    words.push(header(Format::Bytes, len as u32));
                    words.push(rng.next());
                    for _ in 0..len.div_ceil(8) {
                        words.push(rng.next());
                    }
                }
                _ => {
                    let len = rng.below(5);
                    words.push(header(Format::Words, len as u32));
                    words.push(rng.next());
                    for _ in 0..len {
                        words.push(rng.next());
                    }
                }
            }
        }
        let mut outward = Vec::new();
        for &slot in &oop_slots {
            words[slot] = match rng.below(4) {
                0 => Oop::small_integer(rng.below(1000) as i64).unwrap().raw(),
                1 => {
                    outward.push(slot as u32);
                    OUT + 8 * rng.below(1 << 20) as u64
                }
                _ => BASE + 8 * u64::from(starts[rng.below(starts.len())]),
            };
        }
        Region {
            words,
            starts,
            outward,
            oop_slots,
        }
    }

    /// What a check answered: nothing wrong, a fault's text, or (WS-FC4's bits) a panic out of
    /// bounds, or (the kept bits) a fault found while building them.
    #[derive(Debug, PartialEq, Eq)]
    enum Found {
        Nothing,
        Fault(String),
        OutOfBounds,
        Building(String),
    }

    /// WS-FC4's check, transcribed: the bits built from the lists and from the region's shapes now,
    /// then every word in order; where its bits' `set` panicked out of bounds, `OutOfBounds`.
    fn word_by_word(
        region: &Space,
        snapshot: &[u64],
        outward_list: &[u32],
        start_list: &[u32],
    ) -> Found {
        let words = region.top().max(snapshot.len());
        let past = |n: usize, k: usize| k / 64 >= n.div_ceil(64);
        if outward_list
            .iter()
            .chain(start_list)
            .any(|&k| past(words, k as usize))
        {
            return Found::OutOfBounds;
        }
        let mut outward = Starts::new(words);
        for &k in outward_list {
            outward.set(k as usize);
        }
        let mut starts = Starts::new(words);
        for &k in start_list {
            starts.set(k as usize);
        }
        if region.top() != snapshot.len() {
            return Found::Fault(format!(
                "{} words, {} at the load",
                region.top(),
                snapshot.len()
            ));
        }
        let mut oop_slots = Starts::new(region.top());
        for &k in start_list {
            let k = k as usize;
            if let Some(shape) = region.shape_at(k)
                && shape.format.holds_oops()
            {
                for slot in k + shape.body_offset..k + shape.total_words() {
                    if past(region.top(), slot) {
                        return Found::OutOfBounds;
                    }
                    oop_slots.set(slot);
                }
            }
        }
        for (k, &was) in snapshot.iter().enumerate() {
            let now = region.load(k);
            if outward.get(k) {
                let o = Oop::from_raw(now);
                if o.is_reference() && region.covers(now) {
                    return Found::Fault(format!("outward slot {k} refers into the region: {o:?}"));
                }
                continue;
            }
            let same = if starts.get(k) {
                (now ^ was) & !Header0::HAS_ID == 0
            } else {
                now == was
            };
            if !same {
                return Found::Fault(format!("word {k} is {now:#018x}, {was:#018x} at the load"));
            }
            let o = Oop::from_raw(now);
            if oop_slots.get(k) && o.is_reference() && !region.covers(now) {
                return Found::Fault(format!(
                    "word {k} refers out of the region and is no outward slot"
                ));
            }
        }
        Found::Nothing
    }

    /// The check by chunks: with the bits `kept` while the lists are the ones they were built
    /// from, else with bits built again (as `SharedHeap::verify_region`).
    fn by_chunks(
        region: &Space,
        snapshot: &[u64],
        outward: &[u32],
        starts: &[u32],
        kept: &RegionBits,
    ) -> Found {
        let built;
        let bits = if kept.fits_outward(outward) && kept.fits_starts(starts) {
            kept
        } else {
            match RegionBits::build(snapshot, outward, starts, BASE) {
                Ok(bits) => {
                    built = bits;
                    &built
                }
                Err(text) => return Found::Building(text),
            }
        };
        match first_region_fault(carved_words(region), snapshot, bits, 0) {
            Some((k, fault)) => Found::Fault(fault.text(k)),
            None => Found::Nothing,
        }
    }

    #[test]
    fn a_clean_region_passes_and_the_bits_name_its_slots() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let r = region(&mut rng, 2000);
        let space = Space::over(BASE, r.words.clone());
        let bits = RegionBits::build(&r.words, &r.outward, &r.starts, BASE).expect("whole");
        assert!(bits.fits(BASE) && !bits.fits(BASE + 8));
        assert_eq!(
            by_chunks(&space, &r.words, &r.outward, &r.starts, &bits),
            Found::Nothing
        );
        assert_eq!(
            word_by_word(&space, &r.words, &r.outward, &r.starts),
            Found::Nothing
        );
        let oop_slots: Vec<usize> = (0..r.words.len())
            .filter(|&k| bits.oop_slots.get(k))
            .collect();
        assert_eq!(oop_slots, r.oop_slots);
        assert!(
            r.outward.len() > 100 && !r.words.len().is_multiple_of(64),
            "{}",
            r.words.len()
        );
        assert!(bits.fits_outward(&r.outward) && bits.fits_starts(&r.starts));
        assert!(!bits.fits_outward(&r.outward[1..]) && !bits.fits_starts(&r.starts[1..]));
    }

    /// Every kind of corruption, made after the bits were built from the snapshot, one to three at
    /// once: the check by chunks with the kept bits names the fault WS-FC4's loop names with bits
    /// built afresh from the region as it is — a header changed among them, whose shape the kept
    /// bits no longer match —, and passes where it passes. A list changed after the bits were built
    /// (an outward slot dropped, a slot added, a first word dropped) is checked with bits built
    /// again from it, as `SharedHeap::verify_region` builds them when the kept ones no longer fit.
    #[test]
    fn bits_kept_from_an_earlier_check_catch_what_bits_built_afresh_catch() {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let r = region(&mut rng, 600);
        let n = r.words.len();
        let kept = RegionBits::build(&r.words, &r.outward, &r.starts, BASE).expect("whole");
        let (mut faults, mut kinds) = (0, [0usize; 10]);
        let (mut out_of_bounds, mut building, mut unslotted) = (0, 0, 0);
        for trial in 0..8000 {
            let space = Space::over(BASE, r.words.clone());
            let (mut outward, mut starts) = (r.outward.clone(), r.starts.clone());
            for _ in 0..1 + rng.below(3) {
                let kind = rng.below(10);
                kinds[kind] += 1;
                match kind {
                    // A bit of any word.
                    0 => {
                        let k = rng.below(n);
                        space.store(k, space.load(k) ^ (1 << rng.below(64)));
                    }
                    // HAS_ID set at a first word (no fault) or at any word.
                    1 => {
                        let k = if rng.below(2) == 0 {
                            r.starts[rng.below(r.starts.len())] as usize
                        } else {
                            rng.below(n)
                        };
                        space.store(k, space.load(k) | Header0::HAS_ID);
                    }
                    // An outward slot to a region object (a fault) or elsewhere out (none).
                    2 => {
                        let k = r.outward[rng.below(r.outward.len())] as usize;
                        let to = if rng.below(2) == 0 { BASE } else { OUT + 8 };
                        space.store(k, to + 8 * u64::from(r.starts[rng.below(r.starts.len())]));
                    }
                    // Another oop slot to an object out of the region.
                    3 => {
                        let k = r.oop_slots[rng.below(r.oop_slots.len())];
                        space.store(k, OUT + 8 * rng.below(1000) as u64);
                    }
                    // A header's size one more or one less.
                    4 => {
                        let k = r.starts[rng.below(r.starts.len())] as usize;
                        let h = Header0::from_raw(space.load(k));
                        let size = if rng.below(2) == 0 {
                            h.size() + 1
                        } else {
                            h.size().saturating_sub(1)
                        };
                        space.store(k, h.with_size(size).raw());
                    }
                    // A header's format: pointers and bytes swapped.
                    5 => {
                        let k = r.starts[rng.below(r.starts.len())] as usize;
                        let h = Header0::from_raw(space.load(k));
                        let format = if h.format() == Some(Format::Pointers) {
                            Format::Bytes
                        } else {
                            Format::Pointers
                        };
                        space.store(
                            k,
                            header(format, h.size()) | (h.raw() & Header0::OVERFLOW_LENGTH),
                        );
                    }
                    // An outward slot dropped from the list.
                    6 => {
                        outward.remove(rng.below(outward.len()));
                    }
                    // An oop slot added to the list.
                    7 => {
                        let k = r.oop_slots[rng.below(r.oop_slots.len())] as u32;
                        if let Err(at) = outward.binary_search(&k) {
                            outward.insert(at, k);
                        }
                    }
                    // A first word dropped from its list.
                    8 => {
                        starts.remove(rng.below(starts.len()));
                    }
                    // An oop slot added to the list of first words, its word with HAS_ID or not
                    // (an odd first word: a slot that was 0 now reads as a reference).
                    _ => {
                        let k = r.oop_slots[rng.below(r.oop_slots.len())];
                        if let Err(at) = starts.binary_search(&(k as u32)) {
                            starts.insert(at, k as u32);
                        }
                        if rng.below(2) == 0 {
                            space.store(k, space.load(k) ^ Header0::HAS_ID);
                        }
                    }
                }
            }
            let lists_changed = outward != r.outward || starts != r.starts;
            let old = word_by_word(&space, &r.words, &outward, &starts);
            let new = by_chunks(&space, &r.words, &outward, &starts, &kept);
            match (&old, &new) {
                // The same fault or none, as WS-FC4's loop named it.
                (Found::Nothing, Found::Nothing) | (Found::Fault(_), Found::Fault(_)) => {
                    assert_eq!(new, old, "trial {trial}");
                }
                // Where WS-FC4's bits panicked, a fault named.
                (Found::OutOfBounds, Found::Fault(_) | Found::Building(_)) => out_of_bounds += 1,
                // Named when the bits are built again from a corrupted list, earlier than and as
                // strict as WS-FC4's loop or stricter, which passed or named a later word: an
                // object reaching past the region, where WS-FC4's bits had slack to the next 64
                // words, or an outward entry that is no oop slot (the slice's review), which
                // WS-FC4's comparison let change.
                (Found::Nothing | Found::Fault(_), Found::Building(text)) => {
                    assert!(lists_changed, "trial {trial}: {text}");
                    if text.contains("no oop slot") {
                        unslotted += 1;
                    } else {
                        building += 1;
                    }
                }
                _ => panic!("trial {trial}: WS-FC4's loop {old:?}, the chunks {new:?}"),
            }
            faults += usize::from(old != Found::Nothing);
        }
        // Most trials have a fault, some none; every kind was made.
        assert!(faults > 4000 && faults < 8000, "{faults}");
        assert!(kinds.iter().all(|&k| k > 500), "{kinds:?}");
        assert!(out_of_bounds + building < 400, "{out_of_bounds} {building}");
        assert!(unslotted > 0 && unslotted < 1000, "{unslotted}");
    }

    /// An outward entry that is no oop slot of the region's objects — a header, a byte object's
    /// word — is a fault when the bits are built (the review of slice WS-K87): the comparison lets
    /// an outward slot change, so such an entry would leave its word unchecked.
    #[test]
    fn an_outward_entry_that_is_no_oop_slot_is_a_fault_when_the_bits_are_built() {
        let mut rng = Rng(0x1234_5678_9abc_def1);
        let r = region(&mut rng, 300);
        let oop: Vec<bool> = {
            let bits = RegionBits::build(&r.words, &r.outward, &r.starts, BASE).expect("whole");
            (0..r.words.len()).map(|k| bits.oop_slots.get(k)).collect()
        };
        let header = r.starts[1];
        // A header's second word, a length word or a byte or word object's word.
        let other = (0..r.words.len())
            .find(|&k| !oop[k] && !r.starts.contains(&(k as u32)))
            .expect("a word that is no oop slot and no first word") as u32;
        for k in [header, other] {
            let mut outward = r.outward.clone();
            let at = outward.binary_search(&k).unwrap_err();
            outward.insert(at, k);
            let text = RegionBits::build(&r.words, &outward, &r.starts, BASE)
                .err()
                .expect("a fault");
            assert_eq!(
                text,
                format!("the outward list names word {k}, no oop slot of the region's objects")
            );
            // Unchecked, the word could change: WS-FC4's loop passes it.
            if k == other {
                let space = Space::over(BASE, r.words.clone());
                space.store(k as usize, space.load(k as usize) ^ (1 << 3));
                assert_eq!(
                    word_by_word(&space, &r.words, &outward, &r.starts),
                    Found::Nothing
                );
            }
        }
    }

    /// The comparison of a part from a word other than the region's first (`offset`, a multiple of
    /// 64; slice WS-K87's parts): the words named by their place in the region, the bits read at
    /// it, and nothing before `offset` seen.
    #[test]
    fn a_part_from_an_offset_names_its_words_by_their_place_in_the_region() {
        let mut rng = Rng(0x0ddb_a11c_afef_00d1);
        let r = region(&mut rng, 2000);
        let n = r.words.len();
        let bits = RegionBits::build(&r.words, &r.outward, &r.starts, BASE).expect("whole");
        let listed = |k: usize| r.outward.contains(&(k as u32));
        for offset in [64, 640, 64 * (n / 128), 64 * ((n - 1) / 64)] {
            let space = Space::over(BASE, r.words.clone());
            // A word changed before the part and one in it, past its first chunk where it can be,
            // neither an outward slot.
            let before = (offset - 64..offset).rev().find(|&k| !listed(k)).unwrap();
            let inside = ((offset + 64).min(n - 1)..n)
                .chain(offset..n)
                .find(|&k| !listed(k))
                .unwrap();
            for k in [before, inside] {
                space.store(k, space.load(k) ^ (1 << 40));
            }
            let now = carved_words(&space);
            let found = first_region_fault(&now[offset..], &r.words[offset..], &bits, offset);
            assert_eq!(
                found,
                Some((
                    inside,
                    RegionFault::Changed {
                        now: r.words[inside] ^ (1 << 40),
                        was: r.words[inside]
                    }
                )),
                "offset {offset}"
            );
            // From 0, the word before the part.
            let found = first_region_fault(now, &r.words, &bits, 0);
            assert_eq!(found.map(|(k, _)| k), Some(before), "offset {offset}");
            // An outward slot in the part to the region, an oop slot in it out of the region:
            // named at their places, the outward slot's bit read at its own word.
            let space = Space::over(BASE, r.words.clone());
            let slot = r.outward.iter().map(|&k| k as usize).find(|&k| k >= offset);
            if let Some(slot) = slot {
                space.store(slot, BASE + 8 * u64::from(r.starts[0]));
                let now = carved_words(&space);
                let found = first_region_fault(&now[offset..], &r.words[offset..], &bits, offset);
                assert_eq!(
                    found,
                    Some((slot, RegionFault::Inward(BASE + 8 * u64::from(r.starts[0])))),
                    "offset {offset}"
                );
            }
        }
    }

    /// The review of slice WS-K87 (D187: the same first fault): a region of several parts with a
    /// fault in its first part and one in its last, the parts taken by several threads at once as
    /// the job slot's helpers take them: the fault named is the lower word's, the one WS-FC4's loop
    /// over every word in order names — and the last part found its own.
    #[test]
    fn of_two_faulting_parts_the_lower_fault_is_named_whoever_scanned_them() {
        use crate::gc_par::Helpable;
        use std::sync::atomic::AtomicUsize;
        let mut rng = Rng(0x5eed_0f7a_275e_ed01);
        let r = region(&mut rng, 20_000);
        let n = r.words.len();
        let count = n.div_ceil(PART_WORDS);
        assert!(count >= 3, "{n} words");
        let bits = RegionBits::build(&r.words, &r.outward, &r.starts, BASE).expect("whole");
        // Oop slots no list names: a bit changed there changes no shape.
        let free = |k: &usize| bits.oop_slots.get(*k) && !bits.outward.get(*k);
        let low = (10..PART_WORDS).find(free).unwrap();
        let high = ((count - 1) * PART_WORDS..n).rev().find(free).unwrap();
        for round in 0..20 {
            let space = Space::over(BASE, r.words.clone());
            for k in [high, low] {
                space.store(k, space.load(k) ^ (1 << (8 + round)));
            }
            let now = carved_words(&space);
            let scan = |part: usize| region_part(now, &r.words, &bits, part);
            let job = super::Parts {
                next: AtomicUsize::new(0),
                scan: &scan,
                answers: (0..count).map(|_| std::sync::OnceLock::new()).collect(),
            };
            std::thread::scope(|threads| {
                for _ in 0..4 {
                    threads.spawn(|| job.participate());
                }
                job.participate();
            });
            let answers = job.into_answers();
            assert_eq!(answers[count - 1].map(|(k, _)| k), Some(high));
            assert!(answers[1..count - 1].iter().all(Option::is_none));
            let named = first_in_order(answers).map(|(k, fault)| fault.text(k));
            assert_eq!(
                named.as_deref(),
                Some(&*format!(
                    "word {low} is {:#018x}, {:#018x} at the load",
                    r.words[low] ^ (1 << (8 + round)),
                    r.words[low]
                ))
            );
            assert_eq!(
                word_by_word(&space, &r.words, &r.outward, &r.starts),
                Found::Fault(named.unwrap())
            );
        }
    }

    /// The heap verifier's slot walks in parts (slice WS-K87): the slots counted over every part,
    /// or of two parts with a fault the first's in part order.
    #[test]
    fn the_slot_walks_count_every_part_or_name_the_first_faulting_one() {
        let fault = |at: usize| HeapFault::Header {
            at,
            h0: 0,
            what: "a fault",
        };
        assert_eq!(counted_in_order(vec![Ok(3), Ok(0), Ok(4)]), Ok(7));
        assert_eq!(
            counted_in_order(vec![Ok(3), Err(fault(1)), Ok(4), Err(fault(2)), Ok(5)]),
            Err(fault(1))
        );
        assert_eq!(counted_in_order(Vec::new()), Ok(0));
        assert_eq!(first_in_order(vec![None, Some(5), None, Some(2)]), Some(5));
        assert_eq!(first_in_order::<usize>(vec![None, None]), None);
    }

    /// A verification's parts (slice WS-K87; `SharedHeap::in_parts`), taken by several threads at
    /// once as the job slot's helpers take them beside the leader: every part scanned once, its
    /// answer in its place.
    #[test]
    fn parts_taken_by_several_threads_are_each_scanned_once_and_answer_in_order() {
        use crate::gc_par::Helpable;
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let count = 4096;
        let scanned: Vec<AtomicUsize> = (0..count).map(|_| AtomicUsize::new(0)).collect();
        let scan = |part: usize| {
            scanned[part].fetch_add(1, Relaxed);
            (part % 7 == 3).then_some(part)
        };
        let job = super::Parts {
            next: AtomicUsize::new(0),
            scan: &scan,
            answers: (0..count).map(|_| std::sync::OnceLock::new()).collect(),
        };
        std::thread::scope(|threads| {
            for _ in 0..4 {
                threads.spawn(|| job.participate());
            }
            job.participate();
        });
        assert!(!job.participate(), "a finished job offers no part");
        assert!(scanned.iter().all(|n| n.load(Relaxed) == 1));
        let answers: Vec<_> = job.answers.into_iter().map(|a| a.into_inner()).collect();
        for (part, answer) in answers.iter().enumerate() {
            assert_eq!(
                *answer,
                Some((part % 7 == 3).then_some(part)),
                "part {part}"
            );
        }
        assert_eq!(answers.into_iter().flatten().flatten().next(), Some(3));
    }
}
