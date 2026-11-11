//! Roots and the stop-the-world semispace copying collector (Cheney) that keeps the chunk
//! partition, rebuilds the `IdTable` and clears weak and discarded references. Since M2 slice 2
//! it runs over the atomic words of `crate::space` while every other worker is parked
//! (`crate::handshake`) and traces, beside the leader's own roots, the roots every parked or idle
//! worker has lent. Since slice WS-A12.3 (ADR-022 J row 5) the copy takes the **tag census** its
//! hooks ask for — the bit of every copied object's H1 tag ([`crate::census`]) — and hands it to
//! them after the copy, the world still stopped. Since slice WS-W2.1 (ADR-023 B.2, C, D.6; runtime
//! layout version 10) it applies the **weak policy** ([`crate::weak`]): each weak object's
//! referents are cleared, kept or traced strongly as its own H1 tag decides, for that collection.
//! Since slice WS-W2.2 (ADR-023 D.1, D.4) it runs the **indexed fixpoint** over the ephemerons
//! ([`crate::ephemeron`]) — deferred by their key, released when the key is copied, the ones whose
//! key nothing else reached cleared — and over the ephemeron roots the runtime's holders name.
//!
//! Since slice WS-W2.3 (ADR-023 D.3) the **symbol table** is weak on allocations: the array of
//! special object 5 (`mt_core::layout::symbol_table::SYMBOLS`) is copied without its slots being
//! traced, and once the strong edges are closed — after the weak policy's settlement and the
//! ephemerons' fixpoint, before the weak pass — a Symbol nothing else reached is dropped and the
//! array compacted in the same round, the order kept and `SIZE` lowered, so that no reader ever
//! meets a hole. The array keeps its pointer format: the weakness is the collector's treatment of
//! one well-known object, found from the image root as `mt-boot` lays it out ([`SymbolTable`]).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{AttemptId, Branch, Format, Header0, ObjectId, Oop};

use crate::SharedHeap;
use crate::census::{CollectionHooks, TagCensus};
use crate::ephemeron::{self, EphemeronIndex, EphemeronRootTable, Waiter};
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::space::{Chunk, Shape, Space, View, chunk_of, copy_chunk_words_for};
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

/// Whether a collection is running (ADR-029 A.3, `level0-bound` only): the timed run's sampler
/// counts its time among `π`'s collections, apart from the primitives'.
#[cfg(feature = "level0-bound")]
pub static LEVEL0_BOUND_IN_GC: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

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
    /// Weak objects and, since slice WS-W2.2, ephemerons the collections' weak policy held strongly
    /// (ADR-023 B.2, C.2, C.3, D.1; slice WS-W2.1): those of tag 1, region 0, a shared region, a
    /// lent region and of an owner inside a transaction attempt, each counted once per collection
    /// that copied it.
    pub weak_held_strongly: u64,
    /// Value referents an application-weak object kept (ADR-023 B.2: "a value referent kept"; the
    /// collector's defence, which no store reaches since D47 refuses values at the store).
    pub weak_values_kept: u64,
    /// Ephemerons cleared — key and value part set to `nil` together — because nothing but
    /// ephemerons' value parts reached their key, or their key lay in a discarded chunk (ADR-023
    /// D.1, D.5: `RuntimeDiagnostics weakReferences`' `ephemeronsCleared`; slice WS-W2.2). The
    /// runtime's ephemeron roots are told apart, by their holders (D.4).
    pub ephemerons_cleared: u64,
    /// Ephemerons and ephemeron roots the fixpoint deferred by their key — each at most once per
    /// collection, and released at most once (ADR-023 D.1): the fixpoint's work beyond a scan,
    /// zero for a heap whose ephemerons' keys were all reached before they were decided.
    pub ephemerons_deferred: u64,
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
    /// Symbols dropped from the symbol table because nothing else reached them (ADR-023 D.3,
    /// D.5; slice WS-W2.3: `RuntimeDiagnostics weakReferences`' `symbolsDropped`).
    pub symbols_dropped: u64,
}

/// The image's symbol table as a copy finds it before anything moves (ADR-023 D.3): special
/// object 5 of the image root, `{ SYMBOLS. SIZE }` (`mt_core::layout::symbol_table`), whose
/// `SYMBOLS` array the collection treats as weak on allocations. Found by the layout `mt-boot`
/// gives an image — a special-objects array of exactly `special_objects::COUNT` slots whose slot
/// 5 is a pointer object of `symbol_table::SLOT_COUNT` slots holding a pointer array and a
/// `SIZE` within it —, so a heap without an image (a test's, the builder's before it installs the
/// root) has none and its collections treat nothing so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SymbolTable {
    /// The table object `{ SYMBOLS. SIZE }`, in from-space.
    table: Oop,
    /// Its `SYMBOLS` array, in from-space.
    array: Oop,
    /// Its `SIZE`: the entries in use, sorted by their bytes; the slots past it are `nil`.
    size: usize,
}

impl SymbolTable {
    /// The symbol table under `root`, the image root, in `space` (from-space before the copy:
    /// no header is a forwarding one yet but a discarded chunk's, which fails the check), or
    /// `None` when `root` is no special-objects array as `mt-boot` lays it out.
    pub(crate) fn find(space: View<'_>, root: Oop) -> Option<SymbolTable> {
        /// The index and shape of a pointer object of `space` referenced by `oop`.
        fn pointers(space: View<'_>, oop: Oop) -> Option<(usize, crate::space::Shape)> {
            if !oop.is_reference() || !space.covers(oop.raw()) {
                return None;
            }
            let i = ((oop.raw() - space.base) >> 3) as usize;
            if i >= space.top()
                || Header0::from_raw(space.load(i))
                    .forwarding_address()
                    .is_some()
            {
                return None;
            }
            let shape = space.shape_at(i)?;
            (shape.format == Format::Pointers).then_some((i, shape))
        }
        let slot = |at: usize, shape: crate::space::Shape, k: usize| {
            Oop::from_raw(space.load(at + shape.body_offset + k))
        };
        let (r, root_shape) = pointers(space, root)?;
        if root_shape.len != special_objects::COUNT {
            return None;
        }
        let table = slot(r, root_shape, special_objects::SYMBOL_TABLE);
        let (t, table_shape) = pointers(space, table)?;
        if table_shape.len != symbol_table::SLOT_COUNT {
            return None;
        }
        let array = slot(t, table_shape, symbol_table::SYMBOLS);
        let (_, array_shape) = pointers(space, array)?;
        let size = slot(t, table_shape, symbol_table::SIZE)
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n <= array_shape.len)?;
        Some(SymbolTable { table, array, size })
    }
}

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
    /// The words of the copied objects, exactly (measuring build `gc-log`, ADR-031 I.1).
    #[cfg(feature = "gc-log")]
    copied_words: u64,
    /// Every copied object's old and new address (measuring build `gc-census`, ADR-031 I.2): the
    /// census's records follow their objects.
    #[cfg(feature = "gc-census")]
    census_moves: Vec<(u64, u64)>,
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

/// Where the fixpoint stands with an ephemeron's key ([`Copier::key_state`]; ADR-023 D.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyState {
    /// An immediate, `nil`, a value or a key already copied: the ephemeron is scanned at once.
    Reached,
    /// In a discarded chunk (forwarding address 0): the ephemeron is cleared at once (§28.4).
    Discarded,
    /// An identity object not yet copied, at this from-space word index: the ephemeron waits.
    Pending(usize),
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
        let start = self
            .to_space
            .acquire(words, usize::MAX)
            .expect("to-space holds at most the live data plus chunk tails");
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
        self.to.store(dst, h0.without_gc_bits().raw());
        let nref = self.to.address(dst);
        self.from.store(i, Header0::forwarding(nref.raw()).raw());
        self.objects += 1;
        #[cfg(feature = "gc-log")]
        {
            self.copied_words += n as u64;
        }
        #[cfg(feature = "gc-census")]
        self.census_moves.push((w.raw(), nref.raw()));
        if h0.has_id() {
            self.new_ids
                .insert(nref, ObjectId::from_raw(self.old_ids.raw(w)));
        }
        if matches!(shape.format, Format::Weak | Format::Ephemeron) {
            self.weak.push(dst);
        }
        nref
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

    /// Where the fixpoint stands with an ephemeron's `key` (ADR-023 D.1), read from its from-space
    /// header: reached — an immediate, `nil` (copied first), a key already copied, or a value,
    /// which the scan copies (the collector's defence: no store places a value key since D47) —;
    /// in a discarded chunk; or an identity object not yet copied, at the from-space word index
    /// it answers.
    fn key_state(&self, key: Oop) -> KeyState {
        if !key.is_reference() {
            return KeyState::Reached;
        }
        let ki = self.from.index(key);
        let h0 = Header0::from_raw(self.from.load(ki));
        match h0.forwarding_address() {
            Some(0) => KeyState::Discarded,
            Some(_) => KeyState::Reached,
            None if h0.branch() == Branch::Value => KeyState::Reached,
            None => KeyState::Pending(ki),
        }
    }

    /// Defers `waiter` on the key at from-space word index `ki` (ADR-023 D.1): the index marks the
    /// key's H0 with the GC mark bit, which `fwd` tests, and threads the waiter through its H1.
    fn defer(&mut self, ki: usize, waiter: Waiter) {
        self.deferred.defer(self.from, ki, waiter);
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
        for waiter in self.deferred.drain(self.from) {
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

    /// The symbol table's treatment (ADR-023 D.3), once the strong edges are closed — after the
    /// weak policy's settlement and, with ephemerons, their fixpoint — and before the weak pass:
    /// each of the first `table.size` entries of the array copied at `at` is kept when something
    /// else copied its Symbol — a method's literal or selector, a binding's key, a class's name, a
    /// field of any object, a traced root such as the interpreter's `KnownSelectors` — and dropped
    /// otherwise; the survivors move down in their order (byte order, so the binary searches stay
    /// valid), every slot after them becomes `nil` and the table's `SIZE` their count. So no
    /// reader — `find_symbol`, `intern`, the live compiler, `inspect`, `verify`, a saved image —
    /// meets a hole. Copies nothing. A Symbol is a value with no lifetime of its own: interned
    /// again later, it is `==` to every Symbol of its spelling (§1.1) and hashes alike.
    fn settle_symbols(&mut self, table: SymbolTable, at: usize) {
        let shape = self
            .to
            .shape_at(at)
            .expect("copied objects have valid headers");
        let body = at + shape.body_offset;
        let mut kept = 0;
        for i in 0..table.size {
            let w = Oop::from_raw(self.to.load(body + i));
            let survivor = if w.is_reference() {
                // A Symbol something else reached is forwarded; one in a discarded chunk
                // (forwarding address 0) cannot be — the table's Symbols are allocated outside
                // every attempt (ADR-019 C.6) — and goes with the dead ones.
                match Header0::from_raw(self.from.load(self.from.index(w))).forwarding_address() {
                    Some(addr) if addr != 0 => Some(addr),
                    _ => None,
                }
            } else {
                Some(w.raw())
            };
            match survivor {
                Some(word) => {
                    self.to.store(body + kept, word);
                    kept += 1;
                }
                None => self.symbols_dropped += 1,
            }
        }
        // The slots past the survivors — the dropped entries' and those past the old `SIZE`,
        // which still hold from-space words — become the new `nil`.
        for i in kept..shape.len {
            self.to.store(body + i, self.nil.raw());
        }
        let h0 = Header0::from_raw(self.from.load(self.from.index(table.table)));
        if let Some(addr) = h0.forwarding_address().filter(|&addr| addr != 0) {
            let t = self.to.index(Oop::from_raw(addr));
            let t_shape = self
                .to
                .shape_at(t)
                .expect("copied objects have valid headers");
            let size = Oop::small_integer(kept as i64).expect("a table size fits a SmallInteger");
            self.to
                .store(t + t_shape.body_offset + symbol_table::SIZE, size.raw());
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
    /// The words of the copied objects, exactly (measuring build `gc-log`, ADR-031 I.1).
    #[cfg(feature = "gc-log")]
    pub(crate) copied_words: u64,
    /// Every copied object's old and new address (measuring build `gc-census`, ADR-031 I.2).
    #[cfg(feature = "gc-census")]
    pub(crate) census_moves: Vec<(u64, u64)>,
    pub(crate) weak_cleared: u64,
    /// The weak objects the policy held strongly (ADR-023 B.2; slice WS-W2.1).
    pub(crate) weak_strong: u64,
    /// The value referents application-weak objects kept (ADR-023 B.2).
    pub(crate) weak_values: u64,
    /// The ephemerons cleared and the ephemerons and ephemeron roots deferred (ADR-023 D.1).
    pub(crate) ephemerons_cleared: u64,
    pub(crate) ephemerons_deferred: u64,
    pub(crate) discarded_cleared: u64,
    /// The Symbols dropped from the symbol table (ADR-023 D.3; slice WS-W2.3).
    pub(crate) symbols_dropped: u64,
    /// The root slots visited (ADR-021 E.1).
    pub(crate) roots: u64,
    /// The runtime's ephemeron roots of the collection, relocated or unreached, for their holders
    /// once the new space is installed ([`EphemeronRootTable::settle`]; ADR-023 D.4).
    pub(crate) ephemeron_roots: EphemeronRootTable,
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
    /// object's tag; one that met none asks nothing. The ephemerons the copy meets are decided by
    /// the same policy and run the indexed fixpoint (ADR-023 D.1; [`crate::ephemeron`]), every one
    /// strong under [`WeakPolicySource::Load`] (D.6); the ephemeron roots the holders name while
    /// they are traced join it (D.4), and the answer carries them for their holders, whom the
    /// caller settles once the new space is installed ([`EphemeronRootTable::settle`]). The
    /// image's symbol table, when the image root has one ([`SymbolTable::find`]), is weak on
    /// allocations under every source — a collection's and the load's alike (D.3, D.6) —: its
    /// array is copied first with its slots untraced, and compacted after the fixpoint and before
    /// the weak pass ([`Copier::settle_symbols`]).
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
        // ADR-031 J.2: under a heap limit, the tails this copy may leave (`Copier::chunk_for`).
        let tail_budget = self
            .config
            .limit_words
            .map(|_| self.config.max_words.saturating_sub(from.top()));
        // ADR-024 B.6: on Windows the to-space is committed up to the bound `Copier::open`'s
        // expectation states before anything moves, a refusal being the process's out-of-memory
        // report; a copy past the bound still commits on demand.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        to.commit_for_copy(copy_bound(
            from,
            from_chunks,
            copy_chunk_words_for(self.config.max_words),
        ));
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
        let symbols = SymbolTable::find(from, self.image_root());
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
        let mut cp = Copier {
            from,
            to,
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
            #[cfg(feature = "gc-log")]
            copied_words: 0,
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
        let symbol_array = symbols.map(|table| cp.copy_unscanned(table.array));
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
        if let (Some(table), Some(at)) = (symbols, symbol_array) {
            cp.settle_symbols(table, at);
        }
        cp.process_weak();
        Collected {
            chunks: cp.chunks,
            ids: cp.new_ids,
            objects: cp.objects,
            #[cfg(feature = "gc-log")]
            copied_words: cp.copied_words,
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
        }
    }

    /// The GC threshold after a collection that left `used` words in a space whose threshold was
    /// `capacity`, `busy` when a full space forced it and the mutators ran for less than eight
    /// pauses since the previous one ([`collect_world`](Self::collect_world)'s rule). Capped by
    /// [`allocation_bound`](Self::allocation_bound): the reservation, or under a heap limit the
    /// limit, which is then also `capacity`, so every branch answers it (ADR-031 J.2).
    pub(crate) fn threshold_after(
        &self,
        capacity: usize,
        used: usize,
        busy: bool,
        workers: usize,
    ) -> usize {
        let target = if used > capacity / 2 {
            (capacity * 2).max(used * 2)
        } else if busy {
            (capacity * 2).min(self.config.initial_words.saturating_mul(workers))
        } else {
            capacity
        };
        target.min(self.allocation_bound()).max(capacity)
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
    /// **Under a heap limit** (ADR-031 J.2) the rule is inert ([`Self::threshold_after`]): the
    /// threshold starts at the limit and every branch leaves it there.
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
    ///
    /// **Ephemerons** (ADR-023 D.1, D.4; slice WS-W2.2): the same policy decides each ephemeron
    /// the copy meets, and the indexed fixpoint ([`crate::ephemeron`]) clears those whose key
    /// nothing but ephemerons' value parts reached ([`GcStats::ephemerons_cleared`]); the
    /// ephemeron roots the holders named while they were traced join the fixpoint, and once the
    /// new space is installed — the world still stopped, before the census's hooks — each holder
    /// is told its pairs' fates ([`crate::EphemeronRootHolder::settle`]).
    pub(crate) fn collect_world(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
    ) {
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(true, Ordering::Relaxed);
        // ADR-031 I.2 (measuring build `gc-census`): the collector's own work counts nothing.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_begins();
        let started = Instant::now();
        let from_i = self.active.load(Ordering::Acquire);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        // ADR-031 I.1 (measuring build `gc-log`): the words carved when the collection starts.
        #[cfg(feature = "gc-log")]
        let used_words_before = from.top();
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
        // ADR-023 D.4: the holders of ephemeron roots learn their pairs' fates, the world still
        // stopped and the new space installed, before the census's hooks.
        collected.ephemeron_roots.settle();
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
        let target = self.threshold_after(capacity, used, busy, workers);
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
        stats.ephemerons_cleared += collected.ephemerons_cleared;
        stats.ephemerons_deferred += collected.ephemerons_deferred;
        stats.discarded_refs_cleared += collected.discarded_cleared;
        stats.symbols_dropped += collected.symbols_dropped;
        stats.last_pause = pause;
        stats.total_pause += pause;
        stats.max_pause = stats.max_pause.max(pause);
        stats.last_live_words = used as u64;
        stats.last_roots = collected.roots;
        stats.censuses += u64::from(censused);
        drop(stats);
        #[cfg(feature = "gc-log")]
        crate::gc_log::record(crate::gc_log::GcRecord {
            // Slice WS-P8.0d: a requested collection under a `gc_log::Label` takes its cause.
            cause: crate::gc_log::cause(match cause {
                Cause::Full => "full",
                Cause::Requested => "requested",
            }),
            pause,
            used_words_before,
            copied_words: collected.copied_words,
            to_top_words: used,
            threshold_after_words: target,
            workers: workers as u32,
        });
        self.collections.fetch_add(1, Ordering::Release);
        // ADR-031 I.2 (measuring build `gc-census`): the census's records follow the copy.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_ends(&collected.census_moves);
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
    }
}
