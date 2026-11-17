//! **The heap verifier** (ADR-034 E.4; ADR-033 D.4, shared with zoning's prototype; slice WS-RC0;
//! spec §29): compiled for the tests and for the never-shipped feature `heap-verify` alone, and
//! run there after every collection — a copy's (`SharedHeap::collect_world`) and the layout
//! oracle's compaction (`crate::slide_oracle`) —, the world still stopped, so that every check of
//! the tests and of a GC-stress run of a `heap-verify` build (`manytalk --features heap-verify`)
//! meets a heap the collection left whole. A fault panics, naming it.
//!
//! [`SharedHeap::verify_heap`] checks the active semispace: the chunk table a sorted partition of
//! the carved words with no discarded chunk left; every header valid — an assigned format kind,
//! neither GC bit, the object within its chunk's top —; every reference slot of every object that
//! holds oops at an object's first word below the active semispace's top; the heap's own roots
//! (`nil`, the image root, the class table) so too; and the `IdTable` naming exactly the objects
//! whose header says they have an ID.
//!
//! **The check before a slide** (ADR-034 A.2: "every reference slot of every marked object refers to
//! a marked object"), which comes with the compaction's mark (WS-RC1), is
//! [`verify_marked`]: given the marked objects and the mark of a word, it walks their reference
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
                starts.set(at);
                objects.push((at, shape));
                with_id += usize::from(header.has_id());
                at = end;
            }
        }
        done.objects = objects.len();
        // Every reference slot at an object's first word below the top.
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
            if !Header0::from_raw(space.load(((oop.raw() - space.base) >> 3) as usize)).has_id() {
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
    }
}
