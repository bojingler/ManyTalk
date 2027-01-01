//! Where in the active space the objects lie that somebody allocates one after the other, so that they can be
//! gone through without a walk from a root (ADR-011's amendment "what lies in the region first").
//!
//! An object is noted right after its allocation ([`Heap::note_in`]). One that lies close behind the one
//! before, in the same chunk, makes the last stretch longer, which takes a comparison and a store. What others
//! have allocated in between lies in the stretch too, and whoever walks it tells them apart by their tags.
//!
//! The stretches know everything or nothing. A collection moves the objects, so from then on they answer
//! nothing, and so they do once [`Stretches::give_up`] says that an object may have been missed.

use std::ops::Range;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use mt_core::{Oop, Tag};

use crate::{Heap, lock};

/// How many words of others may lie between two objects of one stretch. A stretch costs two words, so the
/// list stays small beside what it is about.
const GAP: usize = 128;

/// No collection has been counted: nothing has been noted.
const NOTHING: u64 = u64::MAX;

/// The stretches of one owner. One process at a time notes and reads, and hands them to the next with the
/// storage itself.
#[derive(Debug)]
pub struct Stretches {
    /// An object may be missing.
    lost: AtomicBool,
    /// How many collections there had been when the first object was noted.
    collections: AtomicU64,
    /// The last stretch, in words of the space, and the end of its chunk, by which the chunk is known.
    from: AtomicUsize,
    to: AtomicUsize,
    chunk: AtomicUsize,
    /// The stretches before it.
    before: Mutex<Vec<(usize, usize)>>,
    /// Something else of the owner's lies there too, which nobody gets to any more ([`Heap::note_all`]).
    left_behind: AtomicBool,
}

impl Default for Stretches {
    fn default() -> Stretches {
        Stretches {
            lost: AtomicBool::new(false),
            collections: AtomicU64::new(NOTHING),
            from: AtomicUsize::new(0),
            to: AtomicUsize::new(0),
            chunk: AtomicUsize::new(0),
            before: Mutex::new(Vec::new()),
            left_behind: AtomicBool::new(false),
        }
    }
}

impl Stretches {
    /// An object may lie elsewhere from now on, so there is no answer any more.
    pub fn give_up(&self) {
        if !self.lost.swap(true, Relaxed) {
            *lock(&self.before) = Vec::new();
        }
    }

    fn begin_anew(&self) {
        lock(&self.before).clear();
        for word in [&self.from, &self.to, &self.chunk] {
            word.store(0, Relaxed);
        }
        self.collections.store(NOTHING, Relaxed);
        self.lost.store(false, Relaxed);
        self.left_behind.store(false, Relaxed);
    }

    /// Whether the heap may have objects of the owner's that the stretches leave out, since nobody gets to them.
    pub fn leave_out(&self) -> bool {
        self.left_behind.load(Relaxed)
    }

    #[inline]
    fn note(&self, collections: u64, (from, to, chunk): (usize, usize, usize)) {
        if self.lost.load(Relaxed) {
            return;
        }
        if chunk == self.chunk.load(Relaxed) && collections == self.collections.load(Relaxed) {
            let end = self.to.load(Relaxed);
            if from >= end && from - end <= GAP {
                self.to.store(to, Relaxed);
                return;
            }
        }
        self.begin(collections, (from, to, chunk));
    }

    /// Begins a stretch.
    #[cold]
    #[inline(never)]
    fn begin(&self, collections: u64, (from, to, chunk): (usize, usize, usize)) {
        let seen = self.collections.load(Relaxed);
        if seen == NOTHING {
            self.collections.store(collections, Relaxed);
        } else if seen != collections {
            self.give_up();
            return;
        } else {
            let mut before = lock(&self.before);
            if before.try_reserve(1).is_err() {
                drop(before);
                self.give_up();
                return;
            }
            before.push((self.from.load(Relaxed), self.to.load(Relaxed)));
        }
        self.from.store(from, Relaxed);
        self.to.store(to, Relaxed);
        self.chunk.store(chunk, Relaxed);
    }

    /// A walk over everything that lies in the stretches, or `None` if something may be missing.
    pub fn walk(&self, heap: &Heap) -> Option<StretchWalk> {
        if self.lost.load(Relaxed) {
            return None;
        }
        let collections = heap.collections();
        let seen = self.collections.load(Relaxed);
        let mut rest = Vec::new();
        if seen != NOTHING {
            if seen != collections {
                return None;
            }
            let before = lock(&self.before);
            rest.try_reserve_exact(before.len() + 1).ok()?;
            rest.push(self.from.load(Relaxed)..self.to.load(Relaxed));
            rest.extend(before.iter().rev().map(|&(from, to)| from..to));
        }
        Some(StretchWalk { rest, collections })
    }
}

/// A walk over the stretches, which may pause at any object.
#[derive(Debug)]
pub struct StretchWalk {
    /// What is left, the first at the end.
    rest: Vec<Range<usize>>,
    collections: u64,
}

impl StretchWalk {
    /// Whether the objects are still where the walk looks for them: no collection has come.
    pub fn holds(&self, heap: &Heap) -> bool {
        heap.collections() == self.collections
    }

    /// The next object, whoever's it is. It may be one that nothing designates any more.
    #[inline]
    pub fn next(&mut self, heap: &Heap) -> Option<Oop> {
        debug_assert!(
            self.holds(heap),
            "a walk over stretches beyond a collection"
        );
        loop {
            let range = self.rest.last_mut()?;
            if range.start < range.end {
                let oop = heap.active_space().address(range.start);
                range.start += heap.object_words(oop);
                debug_assert!(range.start <= range.end, "a stretch ends with an object");
                return Some(oop);
            }
            self.rest.pop();
        }
    }
}

impl Heap {
    /// Notes `oop` in `stretches`: the object that this worker has just allocated, outside every attempt. It has
    /// `words` words with its header, or one more if its length doesn't fit there.
    #[inline]
    pub fn note_in(&self, stretches: &Stretches, oop: Oop, words: usize) {
        debug_assert_eq!(self.collections_seen, self.collections());
        let place = match self.chunk_ending_with(oop, words) {
            Some((to, chunk)) => (to - words, to, chunk),
            // A large object has a chunk of its own.
            None => {
                let from = self.index(oop);
                let to = from + self.object_words(oop);
                (from, to, to)
            }
        };
        stretches.note(self.collections_seen, place);
    }
}

/// A number that is no chunk's end, for the stretches of [`Heap::note_all`].
const ROW: usize = usize::MAX - 1;

impl Heap {
    /// Notes `objects` in `stretches`, and nothing else from before: nobody gets to what the owner has there besides. Each
    /// stretch is a row of neighbours, so that none of that gets in between. Nobody allocates for the owner in
    /// the meantime. Without an answer if an object lies in a process's own young space.
    pub fn note_all(&self, stretches: &Stretches, objects: &mut [Oop]) {
        objects.sort_unstable_by_key(|oop| oop.raw());
        stretches.begin_anew();
        stretches.left_behind.store(true, Relaxed);
        let (mut end, mut row) = (0, ROW);
        for &oop in &*objects {
            let from = self.index(oop);
            if self.shared.active_space().address(from) != oop {
                stretches.give_up();
                return;
            }
            if from != end {
                row = if row == ROW { ROW + 1 } else { ROW };
            }
            end = from + self.object_words(oop);
            stretches.note(self.collections(), (from, end, row));
        }
    }
}

impl crate::WorldStop<'_> {
    /// Hands `see` every object of the active space, whether anybody designates it or not, with the word behind it
    /// and the end of its chunk. Those of discarded attempts are left out.
    fn each_placed(&self, mut see: impl FnMut(Oop, (usize, usize, usize))) {
        for chunk in self.chunks().iter().filter(|chunk| !chunk.discarded) {
            let mut at = chunk.start;
            while at < chunk.top {
                let oop = self.active_space().address(at);
                let behind = at + self.object_words(oop);
                see(oop, (at, behind, chunk.end));
                at = behind;
            }
        }
    }

    /// Hands `see` every object of the active space, whether anybody designates it or not, but for those of
    /// discarded attempts.
    pub fn each_object(&self, mut see: impl FnMut(Oop)) {
        self.each_placed(|oop, _| see(oop));
    }

    /// Goes through the heap once and notes where every object lies whose tag `whose` has stretches for, also
    /// after a collection or [`Stretches::give_up`]. Nobody allocates for these owners in the meantime, and
    /// `all` are all the stretches that `whose` answers. Not for a heap with a young space of each process's own,
    /// which it doesn't go through.
    pub fn find_again<'s>(
        &self,
        all: &[&'s Stretches],
        mut whose: impl FnMut(Tag) -> Option<&'s Stretches>,
    ) {
        assert!(!self.low_latency(), "the young spaces are not gone through");
        for stretches in all {
            stretches.begin_anew();
        }
        let collections = self.collections();
        self.each_placed(|oop, place| {
            if let Some(stretches) = whose(self.tag(oop)) {
                stretches.note(collections, place);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{ClassIndex, WorkerId};

    use super::*;
    use crate::space::CHUNK_WORDS;
    use crate::{AllocRequest, HeapConfig, RootSet};

    fn heap() -> Heap {
        Heap::new(HeapConfig::default())
    }

    fn allocate(heap: &mut Heap, len: usize, tag: u32) -> Oop {
        let request = AllocRequest::pointers(ClassIndex::new(1).unwrap(), len).with_tag(Tag(tag));
        heap.alloc(WorkerId(0), &mut RootSet::new(), request)
            .unwrap()
    }

    fn note(heap: &Heap, stretches: &Stretches, oop: Oop) {
        heap.note_in(stretches, oop, heap.object_words(oop));
    }

    fn found(heap: &Heap, stretches: &Stretches, tag: u32) -> Option<Vec<Oop>> {
        let mut walk = stretches.walk(heap)?;
        let all = std::iter::from_fn(|| walk.next(heap));
        Some(all.filter(|&oop| heap.tag(oop) == Tag(tag)).collect())
    }

    #[test]
    fn the_stretches_lead_to_every_object_and_to_no_other_of_its_tag() {
        let (mut heap, stretches) = (heap(), Stretches::default());
        assert_eq!(found(&heap, &stretches, 20), Some(vec![]), "nothing noted");
        let mut mine = Vec::new();
        // Small ones side by side, ones with others between them, near and far, large ones with a chunk of their
        // own, and enough of all to fill several chunks.
        for i in 0..4_000 {
            let len = if i % 500 == 499 {
                CHUNK_WORDS + i
            } else {
                i % 70
            };
            let oop = allocate(&mut heap, len, 20);
            note(&heap, &stretches, oop);
            mine.push(oop);
            for _ in 0..[0, 1, 3, 40][i % 4] {
                allocate(&mut heap, 5, 21);
            }
        }
        if heap.gc_stress_every() > 0 {
            return;
        }
        let mut all = found(&heap, &stretches, 20).expect("no collection has come");
        all.sort_unstable_by_key(|oop| oop.raw());
        mine.sort_unstable_by_key(|oop| oop.raw());
        assert_eq!(all, mine);
        let stretches = stretches.before.lock().unwrap().len() + 1;
        assert!(
            stretches < mine.len() / 2,
            "what lies close together is one stretch: {stretches}"
        );
    }

    #[test]
    fn a_stretch_ends_with_its_chunk() {
        // No object lies in the rest of a chunk, so no walk may go on from there into the next one.
        let stretches = Stretches::default();
        for place in [(10, 20, 100), (30, 40, 100), (110, 120, 200)] {
            stretches.note(0, place);
        }
        assert_eq!(*stretches.before.lock().unwrap(), [(10, 40)]);
        assert_eq!(stretches.from.load(Relaxed), 110);
    }

    #[test]
    fn after_a_collection_the_stretches_know_nothing() {
        let (mut heap, stretches) = (heap(), Stretches::default());
        // One before the first object is of no account.
        heap.collect(&mut [&mut RootSet::new()]);
        let first = allocate(&mut heap, 3, 20);
        note(&heap, &stretches, first);
        if heap.gc_stress_every() == 0 {
            assert_eq!(found(&heap, &stretches, 20), Some(vec![first]));
        }
        heap.collect(&mut [&mut RootSet::new()]);
        assert_eq!(found(&heap, &stretches, 20), None);
        let second = allocate(&mut heap, 3, 20);
        note(&heap, &stretches, second);
        assert_eq!(found(&heap, &stretches, 20), None, "the first is missing");
    }

    #[test]
    fn what_was_lost_is_found_again_in_one_walk_through_the_heap() {
        let (mut heap, one, other) = (heap(), Stretches::default(), Stretches::default());
        let mut roots = RootSet::new();
        for i in 0..3_000 {
            let request = AllocRequest::pointers(ClassIndex::new(1).unwrap(), i % 90)
                .with_tag(Tag(20 + i as u32 % 3));
            let oop = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
            roots.push(oop);
        }
        heap.collect(&mut [&mut roots]);
        one.give_up();
        {
            let stop = heap.stop_world(&mut [&mut roots]);
            stop.find_again(&[&one, &other], |tag| match tag.0 {
                20 => Some(&one),
                21 => Some(&other),
                _ => None,
            });
        }
        for (stretches, tag) in [(&one, 20), (&other, 21)] {
            let mine = roots.iter().filter(|&&oop| heap.tag(oop) == Tag(tag));
            let mut mine: Vec<Oop> = mine.copied().collect();
            mine.sort_unstable_by_key(|oop| oop.raw());
            let mut all = found(&heap, stretches, tag).expect("no collection has come since");
            all.sort_unstable_by_key(|oop| oop.raw());
            assert_eq!(all, mine);
        }
    }

    #[test]
    fn what_is_left_behind_lies_in_no_stretch() {
        let (mut heap, stretches) = (heap(), Stretches::default());
        // In one chunk side by side, so that a gap between two that stay is smaller than what one stretch allows.
        let mut all: Vec<Oop> = (0..60).map(|i| allocate(&mut heap, i % 5, 20)).collect();
        if heap.gc_stress_every() > 0 {
            return;
        }
        let mut stay: Vec<Oop> = (0..60).filter(|i| i % 7 > 2).map(|i| all[i]).collect();
        stay.reverse();
        heap.note_all(&stretches, &mut stay);
        assert_eq!(found(&heap, &stretches, 20), Some(stay.clone()));
        assert!(stretches.leave_out());
        // The next owner goes on there.
        all = vec![allocate(&mut heap, 3, 20)];
        note(&heap, &stretches, all[0]);
        stay.extend(all);
        assert_eq!(found(&heap, &stretches, 20), Some(stay));
        // None at all is an answer too.
        heap.note_all(&stretches, &mut []);
        assert_eq!(found(&heap, &stretches, 20), Some(vec![]));
    }

    #[test]
    fn stretches_that_were_given_up_stay_so() {
        let (mut heap, stretches) = (heap(), Stretches::default());
        stretches.give_up();
        let oop = allocate(&mut heap, 3, 20);
        note(&heap, &stretches, oop);
        assert!(stretches.walk(&heap).is_none());
    }
}
