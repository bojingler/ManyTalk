//! The walk over the parts of two values, for both relations of §1.1 (`=` and `==`).
//!
//! A value's parts may be shared (`v -> v`, repeated) and may nest as deep as memory allows, so a
//! comparison that visits a part once for each path to it takes time exponential in the sharing,
//! and one that recurses to the depth of the nesting overflows the native stack, which ends the
//! whole program. [`compare`] does neither. It takes one of two ways, which answer alike:
//!
//! - **[`quick`]** recurses, as deep as [`QUICK_DEPTH`] and over as many pairs as [`QUICK_BUDGET`]
//!   allows: 1024 at most, a pair again for each path to it. The walk allocates nothing. Flat
//!   values and small ones end here.
//! - **[`bounded`]** takes over, from the start, when `quick` has spent either. It keeps the pairs
//!   still to be finished on a stack of its own in native memory, and it **merges** the two parts of
//!   each pair it has looked at: the parts known to be equal, and those that are equal if the rest
//!   of the comparison succeeds, form classes, and a pair whose parts are in one class already is
//!   not looked at again.
//!
//! **Why merging is right.** Both relations are equivalences on completed values (§1.2, §1.8.4),
//! and one look at a pair ([`Relation::look`]) is one too: of `x`, `y`, `z` with `x` alike to `y`
//! and `y` to `z`, `x` is alike to `z`, with the same parts to compare. If every pair the walk looks
//! at is alike, then the classes hold, with each pair, the pairs of its parts; by induction over
//! the nesting, which ends because the graph of values is acyclic (§1.4), all members of a class are
//! equal. The answer is `true` only then; the first pair that is not alike answers `false`.
//!
//! **What it costs.** `quick` costs a constant at most, beside one pass over the operands' own
//! fields and one comparison of a content, that over which it gives up. In `bounded`, each look
//! that finds a pair alike merges two classes into one, so there are fewer of them than the two
//! operands have parts, and each part's fields are read at most once for each such look: time (but
//! for the class lookups, whose number is that of the fields read) and working storage are linear
//! in the operands' stored size, the parts of each counted once however many paths reach them. The
//! entry of a class member and that of an unfinished pair are of constant size. The native stack
//! does not grow with the operands.
//!
//! **Working storage that cannot be had** is [`ComparisonExhausted`]: every growth of the walk's
//! own reserves before it writes, so none aborts the program. The interpreter makes the existing
//! out-of-memory of it. The look at two numbers is not the walk's: it makes integers of their
//! magnitudes ([`crate::Integer`]), which allocate without a check, in either way.
//!
//! A comparison is one step of its process: it holds plain references, so no collection runs
//! before it ends, as with every primitive that reads much.

use std::collections::{HashMap, TryReserveError};
use std::hash::{BuildHasherDefault, Hasher};

use mt_core::{AllocationClass, Oop};
use mt_heap::{Heap, mix64};

/// How deep [`quick`] recurses below the operands. A frame of it takes some 600 bytes for `=` and
/// 200 for `==` in a release build, so the recursion takes some 40 KiB of the native stack at most;
/// a worker thread has 2 MiB, the main thread 8 MiB.
const QUICK_DEPTH: u32 = 64;

/// What [`quick`] may spend: one for each pair of parts that are not the same word, and one more
/// for each [`QUICK_WORDS`] words of content compared or fields of the pair to go through, so that
/// a large part reached by many paths is not compared for each of them, nor a wide one gone through,
/// be its fields the same words on both sides. The operands' own fields are gone through once and
/// cost nothing, so that a flat comparison spends for its unlike words alone.
const QUICK_BUDGET: usize = 1024;

/// Words of content, or fields, that cost [`quick`] as much as a pair.
const QUICK_WORDS: usize = 64;

/// A comparison needed native working storage that could not be reserved (§1.1's relations are
/// total: the comparison has no answer, neither `true` nor `false`).
///
/// One byte, the binary logarithm of the request, so that an answer stays in registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparisonExhausted {
    log2_words: u8,
}

/// An answer is two bytes, returned in registers.
const _: () = assert!(size_of::<Result<bool, ComparisonExhausted>>() == 2);

impl ComparisonExhausted {
    #[cold]
    pub(crate) fn asking(words: usize) -> ComparisonExhausted {
        ComparisonExhausted {
            log2_words: words.max(1).ilog2() as u8,
        }
    }

    /// The words the request that failed asked for, rounded down to a power of two.
    pub fn requested_words(self) -> usize {
        1 << self.log2_words
    }
}

impl std::fmt::Display for ComparisonExhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the working storage of a comparison, {} words or more, could not be reserved",
            self.requested_words()
        )
    }
}

impl std::error::Error for ComparisonExhausted {}

/// What one look at a pair says, without a look at the parts of either.
pub(crate) enum Look {
    /// Not equal.
    Different,
    /// Equal, after `words` words of content were compared.
    Same {
        /// The words compared.
        words: usize,
    },
    /// Equal exactly when these parts are, pair by pair.
    Parts(Parts),
    /// No answer: the system has no memory to compare two long numbers with.
    Exhausted(ComparisonExhausted),
}

impl Look {
    /// The look at two contents of `words` words each that were compared whole.
    pub(crate) fn content(equal: bool, words: usize) -> Look {
        if equal {
            Look::Same { words }
        } else {
            Look::Different
        }
    }
}

/// One of the two relations: what it says of a pair apart from the pair's parts.
pub(crate) trait Relation: Copy {
    /// The look at `a` and `b`; the same word is always [`Look::Same`]. Inlined into each of its
    /// three callers, so that a flat comparison makes no call for it and no [`Look`] in memory.
    fn look(self, heap: &Heap, a: Oop, b: Oop) -> Look;
}

/// The parts that decide whether `a` equals `b`: two values of one class and length.
#[derive(Clone, Copy)]
pub(crate) struct Parts {
    a: Oop,
    b: Oop,
    /// The descriptor's array of key slots, or the null word for every field in order.
    key: Oop,
    /// How many parts each has.
    count: usize,
}

impl Parts {
    /// Every field of `a` and `b`, which are of one length.
    pub(crate) fn fields(heap: &Heap, a: Oop, b: Oop) -> Parts {
        Parts {
            a,
            b,
            key: Oop::NULL,
            count: heap.len(a),
        }
    }

    /// The fields of `a` and `b`, which are of one length, that `key` names.
    pub(crate) fn key(heap: &Heap, key: Oop, a: Oop, b: Oop) -> Parts {
        Parts {
            a,
            b,
            key,
            count: heap.len(key),
        }
    }

    /// The `i`-th pair; `None` for a key slot the values do not have, which only a crafted image
    /// holds.
    fn pair(&self, heap: &Heap, i: usize) -> Option<(Oop, Oop)> {
        let slot = if self.key.is_null() {
            i
        } else {
            let slot = heap.slot(self.key, i).small_integer_value().unwrap_or(0) as usize;
            if slot >= heap.len(self.a) {
                return None;
            }
            slot
        };
        Some((heap.slot(self.a, slot), heap.slot(self.b, slot)))
    }
}

/// Whether `relation` holds between `a` and `b`.
pub(crate) fn compare(
    relation: impl Relation,
    heap: &Heap,
    a: Oop,
    b: Oop,
) -> Result<bool, ComparisonExhausted> {
    match relation.look(heap, a, b) {
        Look::Different => Ok(false),
        Look::Same { .. } => Ok(true),
        Look::Exhausted(exhausted) => Err(exhausted),
        Look::Parts(parts) => {
            let mut budget = QUICK_BUDGET;
            match quick(relation, heap, parts, QUICK_DEPTH, &mut budget) {
                Some(answer) => Ok(answer),
                None => bounded(relation, heap, parts),
            }
        }
    }
}

/// Whether all of `parts` are equal, by recursion `depth` levels down at most; `None` when the
/// depth or `budget` does not suffice.
fn quick(
    relation: impl Relation,
    heap: &Heap,
    parts: Parts,
    depth: u32,
    budget: &mut usize,
) -> Option<bool> {
    for i in 0..parts.count {
        let Some((a, b)) = parts.pair(heap, i) else {
            return Some(false);
        };
        if a == b {
            continue;
        }
        match relation.look(heap, a, b) {
            Look::Different => return Some(false),
            // `bounded` looks again and answers it.
            Look::Exhausted(_) => return None,
            Look::Same { words } => *budget = budget.checked_sub(1 + words / QUICK_WORDS)?,
            Look::Parts(inner) => {
                *budget = budget.checked_sub(1 + inner.count / QUICK_WORDS)?;
                if !quick(relation, heap, inner, depth.checked_sub(1)?, budget)? {
                    return Some(false);
                }
            }
        }
    }
    Some(true)
}

/// Whether all of `parts` are equal, whatever their sharing and nesting (the module's text).
#[cold]
#[inline(never)]
fn bounded(
    relation: impl Relation,
    heap: &Heap,
    parts: Parts,
) -> Result<bool, ComparisonExhausted> {
    let mut merged = Merged::default();
    let mut unfinished = Unfinished::default();
    merged.link(heap, parts.a, parts.b)?;
    unfinished.push(heap, parts)?;
    while let Some((parts, i)) = unfinished.next() {
        let Some((a, b)) = parts.pair(heap, i) else {
            return Ok(false);
        };
        if a == b {
            continue;
        }
        let (class_a, class_b) = (merged.class(a), merged.class(b));
        if class_a == class_b {
            continue;
        }
        match relation.look(heap, a, b) {
            Look::Different => return Ok(false),
            Look::Exhausted(exhausted) => return Err(exhausted),
            Look::Same { .. } => merged.link(heap, class_a, class_b)?,
            Look::Parts(inner) => {
                merged.link(heap, class_a, class_b)?;
                unfinished.push(heap, inner)?;
            }
        }
    }
    Ok(true)
}

/// The pairs whose parts are not all looked at yet, the innermost last, each with the number of
/// its next part. A pair leaves when its last part is taken, before that part's own parts enter, so
/// a chain nested in its last field keeps one entry.
#[derive(Default)]
struct Unfinished {
    pairs: Vec<(Parts, usize)>,
}

impl Unfinished {
    /// The next part to look at: the pair it belongs to and its number.
    fn next(&mut self) -> Option<(Parts, usize)> {
        let (parts, next) = self.pairs.last_mut()?;
        let taken = (*parts, *next);
        *next += 1;
        if *next == parts.count {
            self.pairs.pop();
        }
        Some(taken)
    }

    fn push(&mut self, heap: &Heap, parts: Parts) -> Result<(), ComparisonExhausted> {
        if parts.count == 0 {
            return Ok(());
        }
        room::<(Parts, usize)>(heap, self.pairs.len(), self.pairs.capacity(), || {
            self.pairs.try_reserve(1)
        })?;
        self.pairs.push((parts, 0));
        Ok(())
    }
}

/// The classes of parts that are equal if the comparison succeeds, as a forest: each part that
/// was linked names another of its class, and the class is named by the one part at the root, which
/// has no entry; so there is one entry for each link.
#[derive(Default)]
struct Merged {
    toward_root: HashMap<Oop, Oop, BuildHasherDefault<OopHasher>>,
}

impl Merged {
    /// The part that names `part`'s class. Halves the path it follows, which writes to entries that
    /// exist and so allocates nothing.
    fn class(&mut self, mut part: Oop) -> Oop {
        while let Some(&above) = self.toward_root.get(&part) {
            let Some(&top) = self.toward_root.get(&above) else {
                return above;
            };
            *self.toward_root.get_mut(&part).expect("found above") = top;
            part = top;
        }
        part
    }

    /// Makes one class of the two that `a` and `b`, different parts, name.
    fn link(&mut self, heap: &Heap, a: Oop, b: Oop) -> Result<(), ComparisonExhausted> {
        let entries = &mut self.toward_root;
        room::<(Oop, Oop)>(heap, entries.len(), entries.capacity(), || {
            entries.try_reserve(1)
        })?;
        self.toward_root.insert(a, b);
        Ok(())
    }
}

/// Room for one more entry of type `T` beside the `len` of `capacity`, got by `reserve` where there
/// is none. A failure injected for the application's allocations
/// ([`mt_heap::SharedHeap::inject_allocation_failure`]) falls on such a request too.
fn room<T>(
    heap: &Heap,
    len: usize,
    capacity: usize,
    reserve: impl FnOnce() -> Result<(), TryReserveError>,
) -> Result<(), ComparisonExhausted> {
    if len < capacity {
        return Ok(());
    }
    if heap.working_storage_fault(AllocationClass::Application) || reserve().is_err() {
        // Both collections double.
        let words = (2 * (capacity + 1)).saturating_mul(size_of::<T>() / 8);
        return Err(ComparisonExhausted::asking(words));
    }
    Ok(())
}

/// The hash of a word for [`Merged`] and [`crate::Representations`]: addresses and immediates,
/// mixed.
#[derive(Default)]
pub(crate) struct OopHasher(u64);

impl Hasher for OopHasher {
    fn write_u64(&mut self, word: u64) {
        self.0 = mix64(self.0 ^ word);
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
#[path = "compare_tests.rs"]
pub(crate) mod tests;
