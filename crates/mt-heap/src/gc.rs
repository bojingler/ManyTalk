//! Roots and the stop-the-world semispace copying collector (Cheney) that keeps the chunk
//! partition, rebuilds the `IdTable` and clears weak and discarded references. Since M2 slice 2
//! it runs over the atomic words of `crate::space` while every other worker is parked
//! (`crate::handshake`) and traces, beside the leader's own roots, the roots every parked or idle
//! worker has lent. Since slice WS-A12.3 (ADR-022 J row 5) the copy takes the **tag census** its
//! hooks ask for — the bit of every copied object's H1 tag ([`crate::census`]) — and hands it to
//! them after the copy, the world still stopped. Since slice WS-W2.1 (ADR-023 B.2, C, D.6; runtime
//! layout version 10) it applies the **weak policy** ([`crate::weak`]): each weak object's
//! referents are cleared, kept or traced strongly as its own H1 tag decides, for that collection.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_core::{AttemptId, Branch, Format, Header0, ObjectId, Oop};

use crate::SharedHeap;
use crate::census::{CollectionHooks, TagCensus};
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::space::{Chunk, Space, chunk_of, copy_chunk_words_for};
use crate::weak::{self, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment};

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

/// Why a collection runs. Only a space that filled up says anything about the allocation rate,
/// so only [`Cause::Full`] may grow the threshold by the time-based rule of
/// `SharedHeap::collect_world`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// An allocation found the active space above the threshold.
    Full,
    /// Requested: [`crate::Heap::collect`] (`RuntimeDiagnostics collectGarbage`), the stress
    /// mode, an image save.
    Requested,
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
    /// Weak slots cleared to `nil` because nothing else reached their referent — the runtime's
    /// tables' and the application's weak objects alike (ADR-023 B.2, D.5: `RuntimeDiagnostics
    /// weakReferences`' `cleared`).
    pub weak_refs_cleared: u64,
    /// Weak objects the collections' weak policy held strongly (ADR-023 B.2, C.2, C.3; slice
    /// WS-W2.1): those of tag 1, region 0, a shared region, a lent region and of an owner inside a
    /// transaction attempt, each counted once per collection that copied it.
    pub weak_held_strongly: u64,
    /// Value referents an application-weak object kept (ADR-023 B.2: "a value referent kept"; the
    /// collector's defence, which no store reaches since D47 refuses values at the store).
    pub weak_values_kept: u64,
    /// Strong references into discarded chunks cleared to `nil` (zero when undo logs did their
    /// job).
    pub discarded_refs_cleared: u64,
    /// Wall-clock time of the last collection.
    pub last_pause: Duration,
    /// Wall-clock time of all collections.
    pub total_pause: Duration,
    /// The longest pause of any collection (ADR-021 E.1, `RuntimeDiagnostics collections`'
    /// `maxMillis`; slice A11.1).
    pub max_pause: Duration,
    /// The words the survivors of the last collection occupy — the live heap after it (E.1's
    /// `lastLiveWords`; §29.1 measures pauses against it).
    pub last_live_words: u64,
    /// The root slots the last collection visited — the heap's own roots (`nil`, the image root,
    /// the class table), the leader's holders and the roots the other workers lent (E.1's
    /// `lastRootsVisited`; §29.1 measures pauses against the root set).
    pub last_roots: u64,
    /// The collections that took a tag census for their hooks (ADR-022 J row 5; slice WS-A12.3):
    /// those whose hooks had retired tags awaiting a proof.
    pub censuses: u64,
}

/// The copier: from-space and to-space are two spaces at disjoint virtual bases.
pub(crate) struct Copier<'a> {
    from: &'a Space,
    to: &'a Space,
    from_chunks: &'a [Chunk],
    has_attempts: bool,
    chunk_words: usize,
    chunks: Vec<Chunk>,
    scan: Vec<usize>,
    frames: Vec<(Option<AttemptId>, usize)>,
    /// Every weak object copied, by its to-space index, in copy order: its slots are not scanned
    /// as it is copied, and the weak policy decides them once the roots are traced (ADR-023 B.2).
    weak: Vec<usize>,
    /// How many of `weak` the policy has decided ([`Copier::settle_weak`]).
    settled: usize,
    /// The weak objects the weak pass processes ([`Copier::process_weak`]): the allocation-weak and
    /// application-weak ones; a strong one's slots are forwarded when it is decided.
    weak_pass: Vec<usize>,
    old_ids: &'a IdTable,
    new_ids: IdTable,
    nil: Oop,
    objects: u64,
    weak_cleared: u64,
    weak_strong: u64,
    weak_values: u64,
    discarded_cleared: u64,
    /// The tag census the hooks asked for (ADR-022 J row 5): every copied object's H1 tag is
    /// noted; an empty census, covering nothing, when none was asked for or the copy is an image's
    /// relocation.
    census: &'a mut TagCensus,
}

/// Where a copy takes its weak policy from (ADR-023 B.2, D.6; slice WS-W2.1): `copy`'s policy
/// parameter.
pub(crate) enum WeakPolicySource<'h> {
    /// A collection: the hooks' policy ([`CollectionHooks::weak_policy`]), given the owners the
    /// traced processes reported inside attempts, or B.2's table without the tables
    /// ([`DefaultWeakPolicy`]) when the runtime registered no hooks.
    Collection(Option<&'h dyn CollectionHooks>),
    /// An image's relocation (`Heap::load`): [`LoadPolicy`], every weak object strong but the
    /// runtime's tables (D.6).
    Load,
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

    /// The to-space word for `w`, copying the object on first visit — and noting its H1 tag in the
    /// census (ADR-022 J row 5: every live object is copied exactly once, so the census sees
    /// every tag a live object carries).
    fn fwd(&mut self, w: Oop) -> Oop {
        if !w.is_reference() {
            return w;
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
        let n = shape.total_words();
        let attempt = if self.has_attempts {
            self.from_chunks[chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
                .attempt
        } else {
            None
        };
        let dst = self.copy_target(attempt, n);
        // H1 (every object has both header words): its tag goes into the census.
        let h1 = self.from.load(i + 1);
        self.to.store(dst + 1, h1);
        self.census.note((h1 >> 32) as u32);
        for k in 2..n {
            self.to.store(dst + k, self.from.load(i + k));
        }
        self.to.store(dst, h0.without_gc_bits().raw());
        let nref = self.to.address(dst);
        self.from.store(i, Header0::forwarding(nref.raw()).raw());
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
    /// an attempt's chunk can add work to a chunk already passed). A weak object's slots are left
    /// for the weak policy ([`settle_weak`](Self::settle_weak)).
    fn scan_all(&mut self) {
        loop {
            let mut progress = false;
            let mut ci = 0;
            while ci < self.chunks.len() {
                while self.scan[ci] < self.chunks[ci].top {
                    let at = self.scan[ci];
                    let shape = self
                        .to
                        .shape_at(at)
                        .expect("copied objects have valid headers");
                    if shape.format.holds_oops() && shape.format != Format::Weak {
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

    /// The weak pass (ADR-023 B.2) over the allocation-weak and application-weak objects: a
    /// forwarded referent is followed — something else reached it, or it is a value an
    /// application-weak object kept —, anything else is cleared to `nil`: dead, or in a discarded
    /// chunk (§28.4: a discarded allocation is never exposed). A strong weak object's slots were
    /// forwarded when it was decided.
    fn process_weak(&mut self) {
        for k in 0..self.weak_pass.len() {
            let at = self.weak_pass[k];
            let shape = self
                .to
                .shape_at(at)
                .expect("copied objects have valid headers");
            for s in at + shape.body_offset..at + shape.total_words() {
                let w = Oop::from_raw(self.to.load(s));
                if !w.is_reference() {
                    continue;
                }
                let h0 = Header0::from_raw(self.from.load(self.from.index(w)));
                match h0.forwarding_address() {
                    Some(addr) if addr != 0 => self.to.store(s, addr),
                    _ => {
                        self.to.store(s, self.nil.raw());
                        self.weak_cleared += 1;
                    }
                }
            }
        }
    }
}

/// What one collection produced, for the caller to install.
pub(crate) struct Collected {
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) ids: IdTable,
    pub(crate) objects: u64,
    pub(crate) weak_cleared: u64,
    /// The weak objects the policy held strongly (ADR-023 B.2; slice WS-W2.1).
    pub(crate) weak_strong: u64,
    /// The value referents application-weak objects kept (ADR-023 B.2).
    pub(crate) weak_values: u64,
    pub(crate) discarded_cleared: u64,
    /// The root slots visited (ADR-021 E.1).
    pub(crate) roots: u64,
}

impl SharedHeap {
    /// Copies everything reachable from the heap's own roots (`nil`, the image root, the class
    /// table), from `roots` and from the roots lent by `lent` out of `from` into `to`;
    /// `from_chunks` is the chunk partition of `from` (discarded chunks are dropped, attempt
    /// labels preserved), `old_ids` the `IdTable` to rebuild. The caller has stopped the world.
    /// Every root location must be visited once: a second visit finds a to-space reference and
    /// fails the from-space check of the copier (a holder traced twice is a bug). `census` takes
    /// the H1 tag of every object copied (ADR-022 J row 5), within the range its
    /// [`TagCensus::begin`] opened — none for an empty census. `weak_policy` says where the weak
    /// policy comes from (ADR-023 B.2, D.6): the processes the roots hold report the owners inside
    /// transaction attempts while they are traced (`crate::weak`), and once the roots are traced
    /// and the scan has drained, a copy that met a weak object asks its policy for each weak
    /// object's tag; one that met none asks nothing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn copy(
        &self,
        from: &Space,
        to: &Space,
        from_chunks: &[Chunk],
        old_ids: &IdTable,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        census: &mut TagCensus,
        weak_policy: WeakPolicySource<'_>,
    ) -> Collected {
        to.reset();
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
        let mut new_ids =
            std::mem::take(&mut *self.spare_ids.lock().unwrap_or_else(|e| e.into_inner()));
        new_ids.clear_for(old_ids.len());
        let mut cp = Copier {
            from,
            to,
            has_attempts: from_chunks
                .iter()
                .any(|c| c.attempt.is_some() && !c.discarded),
            from_chunks,
            chunk_words: copy_chunk_words_for(self.config.max_words),
            chunks: Vec::new(),
            scan: Vec::new(),
            frames: Vec::new(),
            weak: Vec::new(),
            settled: 0,
            weak_pass: Vec::new(),
            old_ids,
            new_ids,
            nil: Oop::NULL,
            objects: 0,
            weak_cleared: 0,
            weak_strong: 0,
            weak_values: 0,
            discarded_cleared: 0,
            census,
        };
        // ADR-023 C.3: every process traced from here on that is inside a transaction attempt
        // reports itself, on this thread, where every root set — the leader's and the lent ones —
        // is traced.
        weak::begin_reports();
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
        for r in roots.iter_mut() {
            r.trace(&mut |o| {
                visited += 1;
                *o = cp.fwd(*o);
            });
        }
        for slot in lent {
            slot.trace_lent(&mut |o| {
                visited += 1;
                *o = cp.fwd(*o);
            });
        }
        let inside_attempts = weak::end_reports();
        cp.scan_all();
        if !cp.weak.is_empty() {
            // ADR-023 B.2: the policy is asked only when the copy met a weak object, and dropped
            // before the census's hooks run (it may hold the tables' read lock).
            match weak_policy {
                WeakPolicySource::Collection(Some(hooks)) => {
                    let mut policy = hooks.weak_policy(&inside_attempts);
                    cp.settle_weak(&mut *policy);
                }
                WeakPolicySource::Collection(None) => cp.settle_weak(&mut DefaultWeakPolicy),
                WeakPolicySource::Load => cp.settle_weak(&mut LoadPolicy),
            }
        }
        cp.process_weak();
        Collected {
            chunks: cp.chunks,
            ids: cp.new_ids,
            objects: cp.objects,
            weak_cleared: cp.weak_cleared,
            weak_strong: cp.weak_strong,
            weak_values: cp.weak_values,
            discarded_cleared: cp.discarded_cleared,
            roots: visited,
        }
    }

    /// One stop-the-world collection of the active space into the other one. The leader has
    /// stopped the world (every other worker is parked or held with its roots lent in `lent`);
    /// `roots` are the leader's own holders. Rebuilds the chunk table and the `IdTable`, flips
    /// the active space, and grows the GC threshold when the survivors fill more than half of
    /// it. With several workers attached, a collection that a full space forced (`cause`
    /// [`Cause::Full`]) also doubles the threshold when the mutators ran for less than eight
    /// pauses since the previous collection — but never beyond the initial threshold times the
    /// number of workers, one worker's budget each: the copy is single-threaded and stops every
    /// worker, so under N allocating workers a fixed threshold makes collection N times as
    /// frequent for the same pause (ADR-011 A.2, the M2 exit measurements). A requested
    /// collection never grows it by time (`RuntimeDiagnostics collectGarbage` in a loop would
    /// otherwise read as pressure), and one worker keeps the space-based rule alone, so
    /// reference mode collects where it always did.
    ///
    /// **The tag census** (ADR-022 J row 5; slice WS-A12.3): when the heap has hooks
    /// ([`SharedHeap::set_collection_hooks`]) and they ask for a census before the copy
    /// ([`CollectionHooks::census_limit`](crate::CollectionHooks::census_limit)), the copy notes
    /// every survivor's H1 tag in the heap's [`TagCensus`], and once the new space is installed —
    /// the world still stopped, nothing moved since the copy — the hooks are told what it found
    /// ([`CollectionHooks::census_taken`](crate::CollectionHooks::census_taken)): the authority
    /// tables reissue the retired tags it proves absent. Both calls are part of the pause.
    ///
    /// **The weak policy** (ADR-023 B.2, C; slice WS-W2.1): when the copy meets a weak object, the
    /// hooks answer the collection's policy once the roots are traced
    /// ([`CollectionHooks::weak_policy`](crate::CollectionHooks::weak_policy), given the owners
    /// the traced processes reported inside transaction attempts), and each weak object's
    /// referents are cleared, kept or traced strongly as its tag's treatment says; without hooks,
    /// B.2's table without the tables ([`crate::weak::DefaultWeakPolicy`]). Part of the pause too.
    pub(crate) fn collect_world(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
    ) {
        let started = Instant::now();
        let from_i = self.active.load(Ordering::Acquire);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        let from_chunks = self
            .chunks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take_chunks();
        let old_ids = std::mem::take(&mut *self.ids.lock().unwrap_or_else(|e| e.into_inner()));
        // The census the hooks ask for: the heap's bitmap, lent to the copy for the round; an
        // empty one, which covers nothing, otherwise.
        let hooks = self.hooks.get();
        let limit = hooks.and_then(|hooks| hooks.census_limit());
        let mut census_bits = limit.map(|_| self.census.lock().unwrap_or_else(|e| e.into_inner()));
        let mut empty = TagCensus::new();
        let census: &mut TagCensus = match census_bits.as_deref_mut() {
            Some(bits) => bits,
            None => &mut empty,
        };
        if let Some(limit) = limit {
            census.begin(limit);
        }
        // ADR-023 B.2: the hooks also answer the weak policy, inside the copy once the roots are
        // traced.
        let policy = WeakPolicySource::Collection(hooks.map(|hooks| &**hooks));
        let collected = self.copy(
            from,
            to,
            &from_chunks,
            &old_ids,
            roots,
            lent,
            census,
            policy,
        );
        // The chunk lists per label are rebuilt from the new table (ADR-020 A.5).
        self.chunks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(collected.chunks);
        *self.ids.lock().unwrap_or_else(|e| e.into_inner()) = collected.ids;
        *self.spare_ids.lock().unwrap_or_else(|e| e.into_inner()) = old_ids;
        self.active.store(1 - from_i, Ordering::Release);
        from.reset();
        let censused = census.is_taken();
        if censused && let Some(hooks) = hooks {
            hooks.census_taken(census);
        }
        census.end();
        drop(census_bits);
        let used = to.top();
        let capacity = self.capacity_words();
        let pause = started.elapsed();
        let workers = self.worker_count() as usize;
        let busy = {
            let mut last_end = self
                .last_collection_end
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let mutators = last_end.map(|end| started.saturating_duration_since(end));
            *last_end = Some(Instant::now());
            cause == Cause::Full && workers > 1 && mutators.is_some_and(|ran| ran < pause * 8)
        };
        let target = if used > capacity / 2 {
            (capacity * 2).max(used * 2)
        } else if busy {
            (capacity * 2).min(self.config.initial_words.saturating_mul(workers))
        } else {
            capacity
        };
        let target = target.min(self.config.max_words).max(capacity);
        if target != capacity {
            self.threshold.store(target, Ordering::Release);
        }
        let mut stats = self.stats.lock().unwrap_or_else(|e| e.into_inner());
        stats.collections += 1;
        stats.objects_copied += collected.objects;
        stats.words_copied += used as u64;
        stats.weak_refs_cleared += collected.weak_cleared;
        stats.weak_held_strongly += collected.weak_strong;
        stats.weak_values_kept += collected.weak_values;
        stats.discarded_refs_cleared += collected.discarded_cleared;
        stats.last_pause = pause;
        stats.total_pause += pause;
        stats.max_pause = stats.max_pause.max(pause);
        stats.last_live_words = used as u64;
        stats.last_roots = collected.roots;
        stats.censuses += u64::from(censused);
        drop(stats);
        self.collections.fetch_add(1, Ordering::Release);
    }
}
