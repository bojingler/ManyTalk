//! Roots and the stop-the-world semispace copying collector (Cheney) that keeps the chunk
//! partition, rebuilds the `IdTable` and clears weak and discarded references.

use std::time::{Duration, Instant};

use mt_core::{AttemptId, Format, Header0, ObjectId, Oop};

use crate::Heap;
use crate::ids::IdTable;
use crate::space::{Chunk, Space, chunk_of, copy_chunk_words_for, shape_at};

/// Something outside the heap that holds references: process stacks, ledgers, caches, and later
/// transaction logs, witnesses and checkpoints (ADR-006 hook 11). The collector calls
/// [`Roots::trace`] and rewrites every visited oop in place.
pub trait Roots {
    /// Visits every oop the holder owns; the visitor may replace it.
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop));
}

impl Roots for Oop {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(self);
    }
}

impl Roots for Vec<Oop> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.iter_mut().for_each(visitor);
    }
}

impl<T: Roots + ?Sized> Roots for &mut T {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        (**self).trace(visitor);
    }
}

/// A plain vector of roots for tests and simple holders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RootSet {
    /// The roots.
    pub oops: Vec<Oop>,
}

impl RootSet {
    /// An empty set.
    pub fn new() -> RootSet {
        RootSet::default()
    }
}

impl std::ops::Deref for RootSet {
    type Target = Vec<Oop>;

    fn deref(&self) -> &Vec<Oop> {
        &self.oops
    }
}

impl std::ops::DerefMut for RootSet {
    fn deref_mut(&mut self) -> &mut Vec<Oop> {
        &mut self.oops
    }
}

impl Roots for RootSet {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.oops.trace(visitor);
    }
}

/// Collection statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GcStats {
    /// Collections so far.
    pub collections: u64,
    /// Objects copied over all collections.
    pub objects_copied: u64,
    /// Words copied over all collections.
    pub words_copied: u64,
    /// Weak slots cleared to `nil` because their referent died.
    pub weak_refs_cleared: u64,
    /// Strong references into discarded chunks cleared to `nil` (zero when undo logs did their
    /// job).
    pub discarded_refs_cleared: u64,
    /// Wall-clock time of the last collection.
    pub last_pause: Duration,
    /// Wall-clock time of all collections.
    pub total_pause: Duration,
}

/// The copier: from-space and to-space are disjoint fields of the heap, so they borrow apart.
struct Copier<'a> {
    from: &'a mut Space,
    to: &'a mut Space,
    from_chunks: &'a [Chunk],
    has_attempts: bool,
    chunk_words: usize,
    chunks: Vec<Chunk>,
    scan: Vec<usize>,
    frames: Vec<(Option<AttemptId>, usize)>,
    weak: Vec<usize>,
    old_ids: &'a IdTable,
    new_ids: IdTable,
    nil: Oop,
    objects: u64,
    weak_cleared: u64,
    discarded_cleared: u64,
}

impl Copier<'_> {
    fn open(&mut self, attempt: Option<AttemptId>, words: usize) -> usize {
        let start = self
            .to
            .acquire(words, usize::MAX)
            .expect("to-space holds at most the live data plus chunk tails");
        self.chunks.push(Chunk {
            start,
            end: start + words,
            top: start,
            attempt,
            discarded: false,
        });
        self.scan.push(start);
        self.chunks.len() - 1
    }

    /// To-space words for an object of `attempt`: the attempt's current copy chunk, a fresh one,
    /// or a dedicated chunk for a large object.
    fn copy_target(&mut self, attempt: Option<AttemptId>, words: usize) -> usize {
        let fi = match self.frames.iter().position(|(a, _)| *a == attempt) {
            Some(fi) => fi,
            None => {
                let ci = self.open(attempt, words.max(self.chunk_words));
                self.frames.push((attempt, ci));
                self.frames.len() - 1
            }
        };
        let ci = self.frames[fi].1;
        let c = &mut self.chunks[ci];
        if c.top + words <= c.end {
            c.top += words;
            return c.top - words;
        }
        if words > self.chunk_words {
            let ci = self.open(attempt, words);
            let c = &mut self.chunks[ci];
            c.top = c.end;
            return c.start;
        }
        let ci = self.open(attempt, self.chunk_words);
        self.frames[fi].1 = ci;
        let c = &mut self.chunks[ci];
        c.top += words;
        c.start
    }

    /// The to-space word for `w`, copying the object on first visit.
    fn fwd(&mut self, w: Oop) -> Oop {
        if !w.is_reference() {
            return w;
        }
        let i = self.from.index(w);
        let h0 = Header0::from_raw(self.from.words[i]);
        if let Some(addr) = h0.forwarding_address() {
            if addr == 0 {
                self.discarded_cleared += 1;
                return self.nil;
            }
            return Oop::from_address(addr);
        }
        let shape =
            shape_at(&self.from.words, i).expect("heap invariant: every object has a valid header");
        let n = shape.total_words();
        let attempt = if self.has_attempts {
            self.from_chunks[chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
                .attempt
        } else {
            None
        };
        let dst = self.copy_target(attempt, n);
        self.to.words[dst..dst + n].copy_from_slice(&self.from.words[i..i + n]);
        self.to.words[dst] = h0.without_gc_bits().raw();
        let nref = self.to.address(dst);
        self.from.words[i] = Header0::forwarding(nref.raw()).raw();
        self.objects += 1;
        if h0.has_id() {
            self.new_ids
                .insert(nref, ObjectId::from_raw(self.old_ids.raw(w)));
        }
        if shape.format == Format::Weak {
            self.weak.push(dst);
        }
        nref
    }

    /// Cheney scan over every to-space chunk until no chunk has unscanned objects (copying into
    /// an attempt's chunk can add work to a chunk already passed).
    fn scan_all(&mut self) {
        loop {
            let mut progress = false;
            let mut ci = 0;
            while ci < self.chunks.len() {
                while self.scan[ci] < self.chunks[ci].top {
                    let at = self.scan[ci];
                    let shape =
                        shape_at(&self.to.words, at).expect("copied objects have valid headers");
                    if shape.format.holds_oops() && shape.format != Format::Weak {
                        for s in at + shape.body_offset..at + shape.total_words() {
                            let f = self.fwd(Oop::from_raw(self.to.words[s]));
                            self.to.words[s] = f.raw();
                        }
                    }
                    self.scan[ci] = at + shape.total_words();
                    progress = true;
                }
                ci += 1;
            }
            if !progress {
                break;
            }
        }
    }

    /// Weak slots: a forwarded referent is followed, anything else is cleared to `nil`.
    fn process_weak(&mut self) {
        for k in 0..self.weak.len() {
            let at = self.weak[k];
            let shape = shape_at(&self.to.words, at).expect("copied objects have valid headers");
            for s in at + shape.body_offset..at + shape.total_words() {
                let w = Oop::from_raw(self.to.words[s]);
                if !w.is_reference() {
                    continue;
                }
                let h0 = Header0::from_raw(self.from.words[self.from.index(w)]);
                match h0.forwarding_address() {
                    Some(addr) if addr != 0 => self.to.words[s] = addr,
                    _ => {
                        self.to.words[s] = self.nil.raw();
                        self.weak_cleared += 1;
                    }
                }
            }
        }
    }
}

impl Heap {
    /// Stop-the-world semispace collection. Every oop reachable from `roots`, from the heap's
    /// own roots (`nil`, the image root, the class table) is copied to the other semispace;
    /// `IdTable` is rebuilt for the survivors with HAS_ID; weak slots and references into
    /// discarded chunks are cleared to `nil`; every worker starts a fresh chunk afterwards.
    ///
    /// Opens a safepoint epoch first. In M1 the caller is the only worker and is at a safepoint
    /// by calling, so the heap acknowledges on behalf of every worker; in M2 the scheduler's
    /// quiescence handshake runs before this is called.
    pub fn collect(&mut self, roots: &mut [&mut dyn Roots]) {
        let started = Instant::now();
        let epoch = self.safepoint.request();
        for _ in 0..self.workers.len() {
            self.safepoint.acknowledge();
        }
        assert!(
            self.safepoint.all_acknowledged(),
            "every worker acknowledged epoch {epoch}"
        );

        let chunk_words = copy_chunk_words_for(self.config.max_words);
        std::mem::swap(&mut self.space, &mut self.spare);
        self.space.reset();
        if self.space.capacity() < self.spare.top {
            self.space.words.resize(self.spare.top, 0);
        }
        let from_chunks = std::mem::take(&mut self.chunks);
        for c in from_chunks.iter().filter(|c| c.discarded) {
            let mut i = c.start;
            while i < c.top {
                let n = shape_at(&self.spare.words, i)
                    .expect("heap invariant: valid header")
                    .total_words();
                self.spare.words[i] = Header0::FORWARDED;
                i += n;
            }
        }
        let old_ids = std::mem::take(&mut self.ids);
        let mut new_ids = std::mem::take(&mut self.spare_ids);
        new_ids.clear_for(old_ids.len());
        let mut cp = Copier {
            from: &mut self.spare,
            to: &mut self.space,
            has_attempts: from_chunks
                .iter()
                .any(|c| c.attempt.is_some() && !c.discarded),
            from_chunks: &from_chunks,
            chunk_words,
            chunks: Vec::new(),
            scan: Vec::new(),
            frames: Vec::new(),
            weak: Vec::new(),
            old_ids: &old_ids,
            new_ids,
            nil: Oop::NULL,
            objects: 0,
            weak_cleared: 0,
            discarded_cleared: 0,
        };
        self.nil = cp.fwd(self.nil);
        cp.nil = self.nil;
        self.image_root = cp.fwd(self.image_root);
        self.classes.trace(&mut |o| *o = cp.fwd(*o));
        for r in roots.iter_mut() {
            r.trace(&mut |o| *o = cp.fwd(*o));
        }
        cp.scan_all();
        cp.process_weak();
        let Copier {
            chunks,
            new_ids,
            objects,
            weak_cleared,
            discarded_cleared,
            ..
        } = cp;
        self.chunks = chunks;
        self.ids = new_ids;
        self.spare_ids = old_ids;
        self.workers
            .iter_mut()
            .for_each(crate::alloc::WorkerState::forget_chunks);
        let (used, capacity) = (self.space.top, self.space.capacity());
        if used > capacity / 2 {
            let target = (capacity * 2)
                .max(used * 2)
                .min(self.config.max_words)
                .max(capacity);
            self.space.words.resize(target, 0);
        }
        let pause = started.elapsed();
        self.stats.collections += 1;
        self.stats.objects_copied += objects;
        self.stats.words_copied += used as u64;
        self.stats.weak_refs_cleared += weak_cleared;
        self.stats.discarded_refs_cleared += discarded_cleared;
        self.stats.last_pause = pause;
        self.stats.total_pause += pause;
        self.safepoint.release();
        debug_assert!(self.safepoint.released(epoch));
    }
}
