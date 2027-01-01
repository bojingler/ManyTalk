//! **The serial copy, the collector's oracle** (ADR-032 A.2; slices WS-R1P.1, WS-R1P.2): Cheney's
//! copy over the chunk partition, the collector of every build before slice WS-R1P.1. It is
//! compiled for the tests (`cfg(test)`) and for the never-shipped measuring feature
//! `copier-oracle` alone, where `HeapConfig::copy_threads` 0 selects it for every copy of a heap —
//! collections, the image's save and its load — as the oracle the collector's copy
//! (`crate::gc_par`) is checked against: the words copied, the survivors' graph up to isomorphism,
//! every ID, the weak referents and the ephemerons cleared (G.4). Windows' reservation arm,
//! `cfg(all(windows, not(feature = "zeroed-semispaces")))`, shipped it until slice WS-R1P.2 ported
//! the parallel copy there (ADR-032 F item 4); its code for the arm's views (ADR-027 B.1 (ii))
//! stays, for the oracle in Windows' tests.
//!
//! **An older limit, no longer shipped** (WS-R1P.1's review, m3): without a heap limit this copy
//! pays its chunks' tails from no budget, so many attempt labels open at a collection — about 300
//! kept labels in a small reservation, a full copy chunk each — can run its to-space out of words,
//! where the parallel copy pays every tail from the reservation's budget. Since slice WS-R1P.2 only
//! the tests and the oracle build meet it.
//!
//! It runs on the leader alone and counts the words it copies, exactly as the parallel copy does
//! (C.3), so the threshold, the TLAB size and the diagnostics read the same counts whichever copy
//! ran.
//!
//! **The frozen code region** (ADR-033 stage C, G.2, G.3; slice WS-FC4, H.3, which closed WS-Z5's
//! departure 1): as the parallel copy, it leaves a reference into the region as it is (the
//! address test, `space::in_region_range`), takes the region's outward list as roots after the
//! class table and stores each slot back, keeps a referent, a key and a Symbol in the region as
//! reached, and leaves the region's `IdTable` entries to the collection, which carries them over.
//! At an image's load it relocates the region's slots, the load's roots, as the parallel copy does.
//! In a re-form's copy (ADR-033 G.7, H.9; slice WS-FC3, the batch review's M1) it maps every
//! reference into the region through the slide — `fwd`, the symbol table, the weak pass — and
//! follows the folded objects' forwarding headers, as the parallel copy does, so that the oracle
//! compares across a re-form.

use std::sync::atomic::Ordering;

use mt_core::{AttemptId, Branch, Format, Header0, ObjectId, Oop};

use crate::SharedHeap;
use crate::census::TagCensus;
use crate::ephemeron::{self, EphemeronIndex, EphemeronRootTable, Waiter};
use crate::gc::{
    Collected, KeyState, Roots, SymbolTable, Visit, WeakPolicySource, key_state, process_weak,
    settle_symbols,
};
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::reshape::{NewShape, Reshaping};
use crate::space::{Chunk, HEADER_WORDS, Shape, Space, View, chunk_of, copy_chunk_words_for};
use crate::weak::{self, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment};

/// The copier: from-space and to-space are two spaces at disjoint virtual bases, each read through a
/// view (ADR-027 B.1 (ii); off the reservation's arm the space itself): the from-space's taken once,
/// since nothing is carved off it while the world is stopped, the to-space's again after each carve
/// ([`Copier::open`]), so that every to-space access reads the field as it stands.
pub(crate) struct Copier<'a> {
    from: View<'a>,
    to: View<'a>,
    /// The to-space itself on the reservation's arm, which the copy chunks are carved off.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    to_space: &'a Space,
    from_chunks: &'a [Chunk],
    /// A re-form's map through the region's slide (ADR-033 G.7; slices WS-FC3, the review of the
    /// batch WS-FC3 and WS-FC4, M1), `None` in every other copy: as the parallel copy's.
    region_map: Option<&'a crate::reform::RegionMap>,
    /// The plan of a copy that reshapes (§28.3; slice WS-LY1; `crate::reshape`), and `nil` as the
    /// from-space names it.
    reshaping: Option<Reshaping<'a>>,
    old_nil: u64,
    has_attempts: bool,
    chunk_words: usize,
    /// Under a heap limit (ADR-031 J.2) the words of chunk tails this copy may still leave, `None`
    /// without one ([`Copier::chunk_for`]).
    tail_budget: Option<usize>,
    chunks: Vec<Chunk>,
    scan: Vec<usize>,
    frames: Vec<(Option<AttemptId>, usize)>,
    /// Every weak object and every ephemeron copied, by its to-space index, in copy order: its
    /// slots are not scanned as it is copied, and the weak policy decides them once the roots are
    /// traced (ADR-023 B.2, D.1).
    weak: Vec<usize>,
    /// How many of `weak` the policy has decided ([`Copier::settle_weak`]).
    settled: usize,
    /// The weak objects the weak pass processes ([`Copier::process_weak`]): the allocation-weak and
    /// application-weak ones; a strong one's slots are forwarded when it is decided.
    weak_pass: Vec<usize>,
    /// The deferred ephemerons and ephemeron roots by their key's from-space index (ADR-023 D.1);
    /// a key with waiters carries the GC mark bit in its from-space header.
    deferred: EphemeronIndex,
    /// The deferred ones whose key `fwd` has copied, for the scan ([`Copier::scan_all`]).
    released: Vec<Waiter>,
    /// The runtime's ephemeron roots named while the roots were traced (D.4).
    roots: EphemeronRootTable,
    /// Every ephemeron strong, whatever its tag: an image's relocation (D.6).
    ephemerons_strong: bool,
    old_ids: &'a IdTable,
    new_ids: IdTable,
    nil: Oop,
    objects: u64,
    /// Of them those that got another shape, by the plan's maps.
    reshaped: Vec<u64>,
    /// The words of the copied objects, exactly (ADR-031 I.1; since slice WS-R1P.1 in every
    /// build: the live words the threshold, the TLAB size and the diagnostics read, ADR-032 C.3).
    live_words: u64,
    /// Every copied object's old and new address and, since slice WS-Z1, its words (measuring
    /// build `gc-census`, ADR-031 I.2, ADR-033 D.2): the census's records follow their objects.
    #[cfg(feature = "gc-census")]
    census_moves: Vec<(u64, u64, u64)>,
    weak_cleared: u64,
    weak_strong: u64,
    weak_values: u64,
    ephemerons_cleared: u64,
    ephemerons_deferred: u64,
    discarded_cleared: u64,
    /// The Symbols the symbol table's treatment dropped ([`Copier::settle_symbols`]).
    symbols_dropped: u64,
    /// The tag census the hooks asked for (ADR-022 J row 5): every copied object's H1 tag is
    /// noted; an empty census, covering nothing, when none was asked for or the copy is an image's
    /// relocation.
    census: &'a mut TagCensus,
}

/// The to-space words a copy from `from` carves by `Copier::open`'s expectation (ADR-024 B.6):
/// the from-space's carved words, which hold the live data, and a copy chunk for every label the
/// copier may keep open — committed state's and each label of a chunk not discarded. Not in the
/// measuring build `zeroed-semispaces` (ADR-025 V4), whose to-space is a zeroed allocation.
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
fn copy_bound(from: &Space, from_chunks: &[Chunk], chunk_words: usize) -> usize {
    let labels: std::collections::HashSet<Option<AttemptId>> = from_chunks
        .iter()
        .filter(|c| !c.discarded)
        .map(|c| c.attempt)
        .chain([None])
        .collect();
    from.top()
        .saturating_add(labels.len().saturating_mul(chunk_words))
}

impl Copier<'_> {
    /// The words of the chunk opened for an object of `words` words, which it will hold first:
    /// `words` when the object fills a copy chunk or more, otherwise a copy chunk, whose tail
    /// beyond the object is at worst left empty.
    ///
    /// Under a heap limit (ADR-031 J.2, slice WS-K15) that tail is paid for first: a chunk the
    /// budget cannot pay is exactly the object's size. The budget starts as the reservation less
    /// the from-space's carved words, so a copy carves at most what its first objects need — at
    /// most the from-space's words, those objects being distinct objects of it — plus the budget:
    /// the reservation. `Copier::open`'s `expect` therefore cannot fail at any limit, however many
    /// attempt labels the heap holds; each costs a chunk's tail, which no fixed margin could
    /// bound. An `OutOfMemory` could not take its place, since a copy cannot stop half way. Without
    /// a limit the chunk is today's.
    fn chunk_for(&mut self, words: usize) -> usize {
        if words >= self.chunk_words {
            return words;
        }
        let Some(budget) = &mut self.tail_budget else {
            return self.chunk_words;
        };
        match budget.checked_sub(self.chunk_words - words) {
            Some(left) => {
                *budget = left;
                self.chunk_words
            }
            None => words,
        }
    }

    fn open(&mut self, attempt: Option<AttemptId>, words: usize) -> usize {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        let start = self
            .to
            .acquire(words, usize::MAX)
            .expect("to-space holds at most the live data plus chunk tails");
        // ADR-027 B.1 (ii): on the reservation's arm the carve commits its words before it moves
        // the bump pointer (should a copy pass the bound `commit_for_copy` committed, on demand),
        // and the to-space is viewed again to cover them.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let start = self.to_space.carve_for_copy(words);
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            self.to = self.to_space.view();
        }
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
                let chunk = self.chunk_for(words);
                let ci = self.open(attempt, chunk);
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
        let chunk = self.chunk_for(words);
        let ci = self.open(attempt, chunk);
        self.frames[fi].1 = ci;
        let c = &mut self.chunks[ci];
        c.top += words;
        c.start
    }

    /// The to-space word for `w`, copying the object on first visit — and noting its H1 tag in the
    /// census (ADR-022 J row 5: every live object is copied exactly once, so the census sees
    /// every tag a live object carries). An object whose from-space H0 carries the GC mark is a key
    /// deferred ephemerons wait on, its from-space H1 threading their list: they are released to
    /// the scan and the key's true H1 is copied (ADR-023 D.1; [`EphemeronIndex`]) — the one test a
    /// heap without deferred ephemerons pays per copied object.
    fn fwd(&mut self, w: Oop) -> Oop {
        if !w.is_reference() {
            return w;
        }
        // ADR-033 stage C (G.2; slice WS-FC4, H.3): a reference into the frozen region, which no
        // collection copies, is left as it is — the address test, as the parallel copy's —, and
        // mapped through the region's slide in a re-form's copy (G.7).
        if crate::space::in_region_range(self.from.base, w.raw()) {
            return self.region_map.map_or(w, |m| m.map(w));
        }
        let i = self.from.index(w);
        let h0 = Header0::from_raw(self.from.load(i));
        if let Some(addr) = h0.forwarding_address() {
            if addr == 0 {
                self.discarded_cleared += 1;
                return self.nil;
            }
            return Oop::from_address(addr);
        }
        let shape = self
            .from
            .shape_at(i)
            .expect("heap invariant: every object has a valid header");
        let map = self.reshaping.and_then(|reshaping| {
            let (at, map) = reshaping.map(h0)?;
            reshaping.count(&mut self.reshaped, at);
            Some(map)
        });
        let new = map.map(|map| (map, NewShape::of(h0, shape.len, map)));
        let n = new
            .as_ref()
            .map_or(shape.total_words(), |(_, new)| new.total_words());
        let attempt = if self.has_attempts {
            self.from_chunks[chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
                .attempt
        } else {
            None
        };
        let dst = self.copy_target(attempt, n);
        // H1 (every object has both header words): its tag goes into the census. A key deferred
        // ephemerons wait on holds their list there, its true H1 saved by the index.
        let h1 = if h0.gc_mark() {
            self.deferred
                .release(self.from.load(i + 1), &mut self.released)
        } else {
            self.from.load(i + 1)
        };
        self.to.store(dst + 1, h1);
        self.census.note((h1 >> 32) as u32);
        let header = match &new {
            Some((map, new)) => {
                if new.body_offset > HEADER_WORDS {
                    self.to.store(dst + HEADER_WORDS, new.len as u64);
                }
                let (from, to) = (i + shape.body_offset, dst + new.body_offset);
                crate::reshape::fill(
                    map,
                    shape.len,
                    h0.resized(),
                    self.old_nil,
                    |k| self.from.load(from + k),
                    |k, word| self.to.store(to + k, word),
                );
                new.header
            }
            None => {
                self.copy_words(dst, i, n);
                h0.without_gc_bits()
            }
        };
        self.to.store(dst, header.raw());
        let nref = self.to.address(dst);
        self.from.store(i, Header0::forwarding(nref.raw()).raw());
        self.objects += 1;
        self.live_words += n as u64;
        #[cfg(feature = "gc-census")]
        self.census_moves.push((w.raw(), nref.raw(), n as u64));
        if h0.has_id() {
            self.new_ids
                .insert(nref, ObjectId::from_raw(self.old_ids.raw(w)));
        }
        if matches!(shape.format, Format::Weak | Format::Ephemeron) {
            self.weak.push(dst);
        }
        nref
    }

    /// The words after the two headers of the object of `n` words at from-space index `i`, copied
    /// to `dst`.
    fn copy_words(&self, dst: usize, i: usize, n: usize) {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        for k in 2..n {
            self.to.store(dst + k, self.from.load(i + k));
        }
        // ADR-027 B.1 (ii): on the reservation's arm the object's words one subslice of each view,
        // checked once, so that the copy indexes nothing.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        for (to, from) in self.to.words[dst + 2..dst + n]
            .iter()
            .zip(&self.from.words[i + 2..i + n])
        {
            to.store(from.load(Ordering::Relaxed), Ordering::Relaxed);
        }
    }

    /// Cheney scan over every to-space chunk until no chunk has unscanned objects (copying into
    /// an attempt's chunk can add work to a chunk already passed), and over the deferred
    /// ephemerons and ephemeron roots whose key the copy has reached ([`Copier::released`]). A
    /// weak object's slots are left for the weak policy and an ephemeron's for the fixpoint
    /// ([`settle_weak`](Self::settle_weak)).
    fn scan_all(&mut self) {
        loop {
            let mut progress = false;
            while let Some(waiter) = self.released.pop() {
                match waiter {
                    Waiter::Heap(at) => self.forward_slots(at),
                    Waiter::Root(k) => self.reach_root(k as usize),
                }
                progress = true;
            }
            let mut ci = 0;
            while ci < self.chunks.len() {
                while self.scan[ci] < self.chunks[ci].top {
                    let at = self.scan[ci];
                    let shape = self
                        .to
                        .shape_at(at)
                        .expect("copied objects have valid headers");
                    if matches!(shape.format, Format::Pointers | Format::CompiledCode) {
                        for s in at + shape.body_offset..at + shape.total_words() {
                            let f = self.fwd(Oop::from_raw(self.to.load(s)));
                            self.to.store(s, f.raw());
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

    /// Forwards every slot of the copied object at `at` as a pointer object's: a strong weak object
    /// or ephemeron, an ephemeron whose key is reached, or a deferred one released.
    fn forward_slots(&mut self, at: usize) {
        let shape = self
            .to
            .shape_at(at)
            .expect("copied objects have valid headers");
        for s in at + shape.body_offset..at + shape.total_words() {
            let f = self.fwd(Oop::from_raw(self.to.load(s)));
            self.to.store(s, f.raw());
        }
    }

    /// Where the fixpoint stands with an ephemeron's `key` ([`key_state`]; ADR-023 D.1).
    fn key_state(&self, key: Oop) -> KeyState {
        key_state(self.from, None, key)
    }

    /// Defers `waiter` on the key at from-space word index `ki` (ADR-023 D.1): the index marks the
    /// key's H0 with the GC mark bit, which `fwd` tests, and threads the waiter through its H1.
    fn defer(&mut self, ki: usize, waiter: Waiter) {
        self.deferred.defer(self.from, None, ki, waiter);
        self.ephemerons_deferred += 1;
    }

    /// An application- or allocation-weak ephemeron, copied to `at` (ADR-023 D.1): scanned at once
    /// when its key is reached, cleared at once when its key lies in a discarded chunk, deferred by
    /// its key otherwise. An ephemeron without slots has no key and nothing to keep.
    fn decide_ephemeron(&mut self, at: usize, shape: &Shape) {
        if shape.len == 0 {
            return;
        }
        let key = Oop::from_raw(self.to.load(at + shape.body_offset));
        match self.key_state(key) {
            KeyState::Reached => self.forward_slots(at),
            KeyState::Discarded => self.clear_ephemeron(at, shape),
            KeyState::Pending(ki) => self.defer(ki, Waiter::Heap(at)),
        }
    }

    /// Clears the ephemeron at `at`: key and value part to `nil` together (ADR-023 D.1, C.7: no
    /// message, no mourning).
    fn clear_ephemeron(&mut self, at: usize, shape: &Shape) {
        for s in at + shape.body_offset..at + shape.total_words() {
            self.to.store(s, self.nil.raw());
        }
        self.ephemerons_cleared += 1;
    }

    /// Takes the ephemeron roots the holders named while the roots were traced (ADR-023 D.4): each
    /// pair whose key is reached already has its key and value part forwarded, one whose key lies
    /// in a discarded chunk stays unreached, every other is deferred by its key — the runtime's
    /// own, decided by no tag.
    fn take_roots(&mut self, roots: EphemeronRootTable) {
        self.roots = roots;
        for k in 0..self.roots.len() {
            match self.key_state(self.roots.keys[k]) {
                KeyState::Reached => self.reach_root(k),
                KeyState::Discarded => {}
                KeyState::Pending(ki) => self.defer(ki, Waiter::Root(k as u32)),
            }
        }
    }

    /// Ephemeron root `k`'s key is reached: its key and value part are forwarded in place in the
    /// collection's table, for its holder to write back.
    fn reach_root(&mut self, k: usize) {
        self.roots.reached[k] = true;
        self.roots.keys[k] = self.fwd(self.roots.keys[k]);
        for v in self.roots.value_range(k) {
            self.roots.values[v] = self.fwd(self.roots.values[v]);
        }
    }

    /// The end of the fixpoint (ADR-023 D.1, D.4): the scan has drained and every weak object is
    /// decided, so the ephemerons still deferred are those whose key nothing but ephemerons' value
    /// parts reached — cleared and counted —, and the ephemeron roots still deferred stay
    /// unreached for their holders. The weak pass comes after.
    fn finish_ephemerons(&mut self) {
        if self.deferred.is_empty() {
            return;
        }
        for waiter in self.deferred.drain(self.from, None) {
            if let Waiter::Heap(at) = waiter {
                let shape = self
                    .to
                    .shape_at(at)
                    .expect("copied objects have valid headers");
                self.clear_ephemeron(at, &shape);
            }
        }
    }

    /// The weak policy's decisions (ADR-023 B.2), once the roots are traced and the scan has
    /// drained: each weak object copied and not yet decided gets the treatment of its H1 tag —
    /// asked once for each run of objects of one tag, since an object's neighbours mostly share its
    /// subdivision —; a **strong** one's slots are forwarded as a pointer object's, an
    /// **application-weak** one's value referents are copied (§1.2: a value has no lifetime to end;
    /// its slot follows the copy in the weak pass) and its identity referents left to the weak
    /// pass, an **allocation-weak** one left whole to the weak pass. What the forwarding copied is
    /// scanned, which may copy weak objects of its own, decided in turn, until none is left: the
    /// survivors are the closure of the strong edges whatever the order, so a strong weak object's
    /// referents live exactly as a pointer object's would.
    ///
    /// An **ephemeron** (ADR-023 D.1; slice WS-W2.2) is decided by the same treatment of its tag —
    /// every one strong when an image is relocated (D.6): a **strong** one's slots are forwarded at
    /// once; any other is scanned at once when its key is reached, cleared when its key lies in a
    /// discarded chunk, and deferred by its key otherwise ([`Copier::decide_ephemeron`]), released
    /// by `fwd` when the key is copied and scanned with what the forwarding copied.
    fn settle_weak(&mut self, policy: &mut dyn WeakPolicy) {
        let mut last: Option<(u32, WeakTreatment)> = None;
        while self.settled < self.weak.len() {
            while self.settled < self.weak.len() {
                let at = self.weak[self.settled];
                self.settled += 1;
                let tag = (self.to.load(at + 1) >> 32) as u32;
                let treatment = match last {
                    Some((seen, treatment)) if seen == tag => treatment,
                    _ => {
                        let treatment = policy.treatment(tag);
                        last = Some((tag, treatment));
                        treatment
                    }
                };
                let shape = self
                    .to
                    .shape_at(at)
                    .expect("copied objects have valid headers");
                if shape.format == Format::Ephemeron {
                    if self.ephemerons_strong || treatment == WeakTreatment::Strong {
                        self.weak_strong += 1;
                        self.forward_slots(at);
                    } else {
                        self.decide_ephemeron(at, &shape);
                    }
                    continue;
                }
                let slots = at + shape.body_offset..at + shape.total_words();
                match treatment {
                    WeakTreatment::Strong => {
                        self.weak_strong += 1;
                        for s in slots {
                            let f = self.fwd(Oop::from_raw(self.to.load(s)));
                            self.to.store(s, f.raw());
                        }
                    }
                    WeakTreatment::Application => {
                        for s in slots {
                            let w = Oop::from_raw(self.to.load(s));
                            if !w.is_reference() {
                                continue;
                            }
                            // ADR-033 stage C (G.3; slice WS-FC4): a referent in the frozen
                            // region is always reached; the weak pass keeps it.
                            if crate::space::in_region_range(self.from.base, w.raw()) {
                                continue;
                            }
                            // A referent already copied, or in a discarded chunk (forwarding
                            // address 0), is the weak pass's; an uncopied value is kept here.
                            let h0 = Header0::from_raw(self.from.load(self.from.index(w)));
                            if h0.forwarding_address().is_none() && h0.branch() == Branch::Value {
                                self.weak_values += 1;
                                self.fwd(w);
                            }
                        }
                        self.weak_pass.push(at);
                    }
                    WeakTreatment::Allocation => self.weak_pass.push(at),
                }
            }
            self.scan_all();
        }
    }

    /// Copies `w` — the symbol table's array (ADR-023 D.3) — as the first object of the copy, so
    /// that it opens its chunk, and moves that chunk's scan past it: its slots are never traced,
    /// whatever reaches the array (the table, a grower's root), and
    /// [`settle_symbols`](Self::settle_symbols) decides them. Answers the copy's to-space index.
    /// Nothing else may have been copied before it.
    fn copy_unscanned(&mut self, w: Oop) -> usize {
        let copied = self.fwd(w);
        let at = self.to.index(copied);
        let ci = self
            .chunks
            .iter()
            .rposition(|c| c.start <= at && at < c.end)
            .expect("the copy lies in a to-space chunk");
        debug_assert_eq!(
            self.scan[ci], at,
            "the symbol array is its chunk's first object"
        );
        self.scan[ci] = at
            + self
                .to
                .shape_at(at)
                .expect("copied objects have valid headers")
                .total_words();
        at
    }

    /// The symbol table's treatment (ADR-023 D.3; ADR-038 B), once the strong edges are closed —
    /// after the weak policy's settlement and, with ephemerons, their fixpoint — and before the
    /// weak pass: the free function [`settle_symbols`], `region` the frozen region for a
    /// re-form's copy.
    fn settle_symbols(&mut self, table: &SymbolTable, at: usize, region: View<'_>) {
        let reform = self.region_map.map(|map| (map, region));
        self.symbols_dropped +=
            settle_symbols(self.from, self.to, self.nil, table, at, reform).dropped;
    }

    /// The weak pass (ADR-023 B.2) over the allocation-weak and application-weak objects: a
    /// forwarded referent is followed — something else reached it, or it is a value an
    /// application-weak object kept —, anything else is cleared to `nil`: dead, or in a discarded
    /// chunk (§28.4: a discarded allocation is never exposed). A strong weak object's slots were
    /// forwarded when it was decided.
    fn process_weak(&mut self) {
        self.weak_cleared += process_weak(
            self.from,
            None,
            self.to,
            self.nil,
            &self.weak_pass,
            self.region_map,
        );
    }
}

impl SharedHeap {
    /// [`SharedHeap::copy`]'s contract by the serial copy: the oracle in the tests and the
    /// measuring feature `copier-oracle` (`HeapConfig::copy_threads` 0; ADR-032 A.2).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn copy_serial(
        &self,
        from: &Space,
        to: &Space,
        from_chunks: &[Chunk],
        old_ids: &IdTable,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        census: &mut TagCensus,
        weak_policy: WeakPolicySource<'_>,
        reshaping: Option<Reshaping<'_>>,
    ) -> Collected {
        to.reset();
        // ADR-031 J.2, ADR-032 E.8: under a fixed heap or a ceiling, the tails this copy may leave
        // (`Copier::chunk_for`).
        let tail_budget = self
            .config
            .held()
            .then(|| self.config.max_words.saturating_sub(from.top()));
        let tail_budget = reshaping.map(|r| r.tails).or(tail_budget);
        // ADR-024 B.6: on Windows the to-space is committed up to the bound `Copier::open`'s
        // expectation states before anything moves, a refusal being the process's out-of-memory
        // report; a copy past the bound still commits on demand.
        // ADR-034 C.6 (D125; slice WS-RC4): within the room under the ceiling, as the parallel
        // copy's.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        to.commit_for_copy(
            copy_bound(
                from,
                from_chunks,
                copy_chunk_words_for(self.config.max_words),
            )
            .min(self.rule.copy_cap()),
        );
        // ADR-027 B.1 (ii): on the reservation's arm the from-space viewed once for the collection,
        // the to-space after the commit (empty, since it was reset) and again after each carve.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let (from, to_space) = (from.view(), to);
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let to = to_space.view();
        for c in from_chunks.iter().filter(|c| c.discarded) {
            let mut i = c.start;
            while i < c.top {
                let n = from
                    .shape_at(i)
                    .expect("heap invariant: valid header")
                    .total_words();
                from.store(i, Header0::FORWARDED);
                i += n;
            }
        }
        // ADR-023 D.3: the symbol table, read before anything moves (a discarded chunk's objects,
        // marked above, fail the check). The world is stopped and every interning path holds the
        // symbol lock only around reads and in-place writes, never across a safepoint, so the
        // lock is free and the table consistent here.
        let symbols = SymbolTable::find(from, self.image_root(), self.nil());
        debug_assert!(
            symbols.is_none()
                || !matches!(
                    self.symbols.try_lock(),
                    Err(std::sync::TryLockError::WouldBlock)
                ),
            "the symbol lock is never held across a safepoint (ADR-023 D.3)"
        );
        let mut new_ids =
            std::mem::take(&mut *self.spare_ids.lock().unwrap_or_else(|e| e.into_inner()));
        new_ids.clear_for(old_ids.len());
        // ADR-033 G.7 (the batch review's M1): a re-form's map, held for this copy alone.
        let region_map = crate::lock(&self.region_state().map);
        // ADR-038 H (b) (slice WS-S1): a re-form's table laid out at the rehash rule's length.
        if let (Some(table), Some(map)) = (&symbols, region_map.as_ref()) {
            table.shorten(from, map.symbol_slots.unwrap_or(table.slots));
        }
        let mut cp = Copier {
            from,
            to,
            region_map: region_map.as_ref(),
            reshaping,
            old_nil: self.nil().raw(),
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            to_space,
            has_attempts: from_chunks
                .iter()
                .any(|c| c.attempt.is_some() && !c.discarded),
            from_chunks,
            chunk_words: copy_chunk_words_for(self.config.max_words),
            tail_budget,
            chunks: Vec::new(),
            scan: Vec::new(),
            frames: Vec::new(),
            weak: Vec::new(),
            settled: 0,
            weak_pass: Vec::new(),
            deferred: EphemeronIndex::default(),
            released: Vec::new(),
            roots: EphemeronRootTable::default(),
            ephemerons_strong: matches!(weak_policy, WeakPolicySource::Load),
            old_ids,
            new_ids,
            nil: Oop::NULL,
            objects: 0,
            reshaped: Vec::new(),
            live_words: 0,
            #[cfg(feature = "gc-census")]
            census_moves: Vec::new(),
            weak_cleared: 0,
            weak_strong: 0,
            weak_values: 0,
            ephemerons_cleared: 0,
            ephemerons_deferred: 0,
            discarded_cleared: 0,
            symbols_dropped: 0,
            census,
        };
        // ADR-023 D.3: the symbol table's array first, its slots never traced — whatever else
        // reaches the array —, so that only what reaches a Symbol from elsewhere keeps it.
        let symbol_array = symbols.as_ref().map(|table| cp.copy_unscanned(table.array));
        // ADR-023 C.3: every process traced from here on that is inside a transaction attempt
        // reports itself, on this thread, where every root set — the leader's and the lent ones —
        // is traced; and every holder of ephemeron roots names its pairs there (D.4).
        weak::begin_reports();
        ephemeron::begin_naming();
        let mut nil = self.nil();
        nil = cp.fwd(nil);
        self.nil.store(nil.raw(), Ordering::Relaxed);
        cp.nil = nil;
        let root = cp.fwd(self.image_root());
        self.image_root.store(root.raw(), Ordering::Relaxed);
        // The root slots are counted as they are visited (ADR-021 E.1: a pause against the
        // root set), the two fixed roots above included.
        let mut visited: u64 = 2;
        self.classes.trace(&mut |o| {
            visited += 1;
            *o = cp.fwd(*o);
        });
        // ADR-033 stage C (G.3; slice WS-FC4, H.3): the frozen region's outward list, the
        // remembered set's place, forwarded and stored back into the region — after the class
        // table, as the parallel copy visits it, and counted with the roots.
        self.trace_outward(Visit::Copy, &mut |o| {
            visited += 1;
            *o = cp.fwd(*o);
        });
        for r in roots.iter_mut() {
            r.trace(Visit::Copy, &mut |o| {
                visited += 1;
                *o = cp.fwd(*o);
            });
        }
        for slot in lent {
            slot.trace_lent(Visit::Copy, &mut |o| {
                visited += 1;
                *o = cp.fwd(*o);
            });
        }
        let inside_attempts = weak::end_reports();
        let named = ephemeron::end_naming();
        cp.scan_all();
        if !named.is_empty() {
            // ADR-023 D.4: the ephemeron roots named while the roots were traced join the
            // fixpoint once the strong roots' closure is copied, so that a pair whose key it
            // reaches is not deferred at all.
            cp.take_roots(EphemeronRootTable::from_groups(named));
            cp.scan_all();
        }
        if !cp.weak.is_empty() {
            // ADR-023 B.2: the policy is asked only when the copy met a weak object or an
            // ephemeron, and dropped before the census's hooks run (it may hold the tables' read
            // lock).
            match weak_policy {
                WeakPolicySource::Collection(Some(hooks)) => {
                    let mut policy = hooks.weak_policy(&inside_attempts);
                    cp.settle_weak(&mut *policy);
                }
                WeakPolicySource::Collection(None) => cp.settle_weak(&mut DefaultWeakPolicy),
                WeakPolicySource::Load => cp.settle_weak(&mut LoadPolicy),
            }
        }
        // ADR-023 D.1: the ephemerons whose key nothing else reached are cleared before the weak
        // pass, so that a weak slot keeps what a surviving ephemeron's value part keeps.
        cp.finish_ephemerons();
        // ADR-023 D.3: the strong edges are closed and the fixpoint done — nothing copies a Symbol
        // from here on —, so the symbol table keeps exactly the Symbols something else reached.
        if let (Some(table), Some(at)) = (&symbols, symbol_array) {
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            let region = self.region_space();
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            let region = self.region_space().view();
            cp.settle_symbols(table, at, region);
        }
        cp.process_weak();
        Collected {
            chunks: cp.chunks,
            ids: cp.new_ids,
            objects: cp.objects,
            reshaped: cp.reshaped,
            live_words: cp.live_words,
            threads: 1,
            #[cfg(feature = "gc-census")]
            census_moves: cp.census_moves,
            weak_cleared: cp.weak_cleared,
            weak_strong: cp.weak_strong,
            weak_values: cp.weak_values,
            ephemerons_cleared: cp.ephemerons_cleared,
            ephemerons_deferred: cp.ephemerons_deferred,
            discarded_cleared: cp.discarded_cleared,
            symbols_dropped: cp.symbols_dropped,
            roots: visited,
            ephemeron_roots: cp.roots,
            #[cfg(feature = "gc-log")]
            par: None,
        }
    }
}
