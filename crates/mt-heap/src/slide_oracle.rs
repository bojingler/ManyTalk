//! **The layout oracle** (ADR-034 E.4; A.2 to A.7; slice WS-RC0; spec §28.4, §29): `slide_oracle`,
//! a serial sliding compaction written for the tests — compiled for the unit tests and the
//! never-shipped feature `heap-verify` alone, as `crate::copier::Copier` is for the copy — whose
//! heap the parallel compaction of WS-RC1 must equal word for word at every thread count, and which
//! exercises the roots' two visits and their records end to end on test heaps today.
//!
//! **One collection, in the copy's round** (`Heap::lead`, the world stopped): the active semispace
//! is compacted in place, no flip, its survivors laid out in address order from its base, chunk by
//! chunk with no gap (A.8: a function of the heap before it and of reachability). The leader alone
//! does every step:
//!
//! 1. **Mark** (A.2): discarded chunks' objects get a forwarding header with address 0, as the copy
//!    gives them; the symbol table's array is marked with its slots untraced; the roots' **first
//!    visit** ([`Visit::Mark`]) marks every oop it is handed and writes nothing back — a root into a
//!    discarded chunk is left for the rewrite visit to clear —, the weak policy's reports and the
//!    ephemeron roots' naming open on this thread; the scan marks into a bitmap of live words
//!    (claiming an object sets its first word's bit and settles its header: a deferred key's GC mark
//!    cleared and its true H1 written back in place, the review's B1; scanning it sets its other
//!    words' bits), a heap slot into a discarded chunk cleared to `nil`; then the ephemeron roots,
//!    the weak policy, the ephemerons' fixpoint, the symbol table settled in place and the weak
//!    pass, as the copy runs them, "copied" read as "marked" (A.6).
//! 2. The check before the slide (`crate::verify::verify_marked`): every reference of a marked
//!    object marked.
//! 3. **Summary** (A.3): per region of [`REGION_WORDS`] its live words below its start (an
//!    exclusive prefix sum), per block of [`BLOCK_WORDS`] — one bitmap word — the live words before
//!    it within its region, so that **new(A) = D(r) + offset(b) + popcount(bits of b below A)**, with
//!    no forwarding word.
//! 4. The roots' **second visit** ([`Visit::Rewrite`]) on the leader before anything moves, the
//!    contexts open and what they collect dropped: each oop mapped once — a discarded chunk's object
//!    to `nil` (counted), an oop of the semispace to new(oop), its bit asserted in every build (A.3's
//!    guard), anything else kept —; the two visits' records compared, a difference a panic naming it
//!    (A.5, A.9); the named ephemeron roots' oops mapped; the `IdTable` rekeyed (new(k) for every
//!    marked key, the others dropped); the chunk table rebuilt (each chunk's live words become
//!    [new(start), new(top)), empty chunks dropped, neighbours of one label merged; A.7).
//! 5. **Slide** (A.4): the marked objects in address order, each moved to new(A) — its destination
//!    never above it, so one thread in ascending order needs no waits —, each of its reference slots
//!    rewritten to new(target) from the tables alone; each destination is checked against the
//!    running sum of the sizes moved before it (A.3's tables against a plain count).
//! 6. **Install**: the top lowered to the live words, the chunk table and the `IdTable` installed,
//!    the named ephemeron roots settled with their rewritten oops, the census's hooks, the rule's
//!    threshold over the live words (no pages planned: WS-RC2's), the statistics; then the **third
//!    visit** ([`Visit::Read`]), whose oops must equal the rewrite's mapping of the first visit's,
//!    each a live object's first word, and the heap verifier.
//!
//! **How it runs**: [`Heap::collect_by_slide_oracle`] leads one such collection, whatever the
//! heap's setting (the tests' own ask); under [`set_slide_oracle_always`], oracle mode, every full
//! and requested collection of the process compacts so — an image's save and the count-up's copies
//! still copy (A.8) —, for `manytalk --features heap-verify` under `MANYTALK_SLIDE_ORACLE=1`. Oracle
//! mode replaces compactions and creates none the setting forbids: under `--gc-compact never` it
//! copies, as the shipped build does (the integrator's ruling, 2026-11-19; slice WS-K24). Serial
//! and in debug builds slow: a test's tool, as `Copier` is.
//!
//! **What it counts** (ADR-034 B.4, E.4; slice WS-K24, the WS-RC2d review's n3): a collection, and
//! a compaction as the compaction's are counted, so that `RuntimeDiagnostics compactions` reads
//! under `MANYTALK_SLIDE_ORACLE=1` what it reads of the compaction's: the count
//! ([`GcStats::compactions`](crate::GcStats::compactions)), every full and requested collection
//! compacting as under `--gc-compact always`; the live words; the words moved, those of the
//! objects whose destination is not their source, the dense prefix's never (new(A) is A below the
//! first dead word), so the compaction's count; the dense prefix, the regions below the first dead
//! word, as the compaction reads it (question 5) though the oracle uses none; the stop's pause, the
//! oracle's and the pages the rule step gave back in it, for the compaction's pauses and the
//! collections' alike — the serial oracle's time, not the compaction's —; 1 thread, the leader;
//! `auto`'s switches and returns, and the side tables' words, as the rule step after it placed
//! them (the oracle has no side tables of its own: its bitmap and summary are dropped at its end).
//! Left as they are: `mark_rescans` (the oracle's marking stack never overflows) and the setting,
//! which `RuntimeDiagnostics compactions` reads from the session's configuration — under
//! `MANYTALK_SLIDE_ORACLE=1` still `--gc-compact`'s, and since oracle mode copies under `never`
//! (above) the count agrees with it there. No `gc-log` record, as before.
//!
//! **The frozen code region** (ADR-033 stage C, G.2, G.3; slice WS-FC4, H.3, which closed WS-Z5's
//! departure 1): as the compaction, the oracle neither marks, moves nor traces the region — a
//! reference into it is left as it is wherever the oracle meets one (the address test,
//! `space::in_region_range`), a key, a weak referent and a Symbol there count as reached, `nil`
//! stays where it lies —, visits the region's outward list among the roots in each of its three
//! visits, after the class table (marked, then mapped and stored back, then read), and keeps the
//! region's `IdTable` entries where they lie.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use mt_core::layout::symbol_table;
use mt_core::{Branch, Format, Header0, Oop};

use crate::census::TagCensus;
use crate::ephemeron::{self, EphemeronIndex, EphemeronRootTable, Waiter};
use crate::gc::{Cause, KeyState, Roots, SymbolTable, Visit, WeakPolicySource};
use crate::handshake::WorkerSlot;
use crate::roots::RootRecord;
use crate::space::{Chunk, Shape, Space, View};
use crate::weak::{self, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment};
use crate::{Compaction, Heap, SharedHeap, lock};

/// A.3's region: 2 048 words, 16 KiB (a judgement E.2 reads at 512 and 8 192).
pub const REGION_WORDS: usize = 2048;
/// A.3's block: 64 words, one bitmap word.
pub const BLOCK_WORDS: usize = 64;

/// Every full and requested collection of the process compacts by the layout oracle, but under
/// `never` ([`set_slide_oracle_always`]).
static ALWAYS: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The next collection this thread leads compacts by the layout oracle
    /// ([`Heap::collect_by_slide_oracle`]).
    static NEXT: Cell<bool> = const { Cell::new(false) };
    /// Every full and requested collection this thread leads compacts by the layout oracle, but
    /// under `never` ([`compact_here`]; the tests: oracle mode on one thread).
    static HERE: Cell<bool> = const { Cell::new(false) };
}

/// Has every full and requested collection this thread leads compact by the layout oracle, but
/// under `never`, or none (the tests: oracle mode on a single worker's heap, whose collections its
/// own thread leads).
#[cfg(test)]
pub(crate) fn compact_here(on: bool) {
    HERE.with(|here| here.set(on));
}

/// Has every full and requested collection of the process compact by the layout oracle, or none
/// (the test builds; `manytalk --features heap-verify` under `MANYTALK_SLIDE_ORACLE=1`): an image's
/// save and the count-up's scratch copies still copy (ADR-034 A.8), and under `--gc-compact never`
/// every collection does (slice WS-K24).
pub fn set_slide_oracle_always(on: bool) {
    ALWAYS.store(on, Ordering::Release);
}

/// Whether the collection for `cause` that this thread leads, on a heap whose setting is
/// `setting`, compacts by the layout oracle: the next one after [`Heap::collect_by_slide_oracle`]
/// asked, whatever the setting; or, in oracle mode ([`set_slide_oracle_always`], [`compact_here`]),
/// every full and requested one but under `never`, where the shipped build copies (the
/// integrator's ruling, 2026-11-19; slice WS-K24); never a save's or the count-up's.
pub(crate) fn compacts(cause: Cause, setting: Compaction) -> bool {
    let asked = NEXT.with(|next| next.replace(false));
    let mode = HERE.with(Cell::get) || ALWAYS.load(Ordering::Acquire);
    matches!(cause, Cause::Full | Cause::Requested | Cause::Compacting)
        && (asked || (mode && setting != Compaction::Never))
}

/// A seeded defect of the oracle's own visitors and slide (ADR-034 E.4; the tests), each of which a
/// check must catch.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Defect {
    /// The mark visit's visitor clears a root into a discarded chunk to `nil`.
    MarkClearsDiscardedRoot,
    /// The rewrite visit's visitor leaves a root into a discarded chunk as it was.
    RewriteKeepsDiscardedRoot,
    /// The slide leaves the first reference slot whose target lay at or above the new top as it
    /// was.
    SlotNotRewritten,
}

#[cfg(test)]
thread_local! {
    /// The seeded defect of the next oracle compaction on this thread.
    static DEFECT: Cell<Option<Defect>> = const { Cell::new(None) };
}

/// Seeds `defect` into the oracle compactions this thread leads, or none (the tests).
#[cfg(test)]
pub(crate) fn seed_defect(defect: Option<Defect>) {
    DEFECT.with(|d| d.set(defect));
}

/// Whether `defect` is seeded on this thread.
#[cfg(test)]
fn seeded(defect: Defect) -> bool {
    DEFECT.with(|d| d.get()) == Some(defect)
}

/// The words of `space` one operation borrows (ADR-027 B.1 (ii)): nothing is carved during a
/// compaction, so one view serves its whole stop (ADR-034 A.9).
fn view(space: &Space) -> View<'_> {
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    {
        space
    }
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    {
        space.view()
    }
}

/// One bit per word of the carved range and one word more (A.2): an object's words are all set
/// once it is scanned, its first word's from its claim.
pub(crate) struct Bitmap {
    words: Vec<u64>,
}

impl Bitmap {
    /// A clear bitmap over the words `0..=top`.
    pub(crate) fn new(top: usize) -> Bitmap {
        Bitmap {
            words: vec![0; (top + 1).div_ceil(BLOCK_WORDS)],
        }
    }

    #[inline]
    pub(crate) fn get(&self, i: usize) -> bool {
        self.words[i / BLOCK_WORDS] & (1 << (i % BLOCK_WORDS)) != 0
    }

    #[inline]
    fn set(&mut self, i: usize) {
        self.words[i / BLOCK_WORDS] |= 1 << (i % BLOCK_WORDS);
    }

    /// Sets the bits of the words `from..to`.
    pub(crate) fn set_range(&mut self, from: usize, to: usize) {
        for i in from..to {
            self.set(i);
        }
    }

    /// The first clear bit below `to`, or `to` where every word below it is set: A.4's first dead
    /// word, where the dense prefix ends (question 5).
    pub(crate) fn first_clear(&self, to: usize) -> usize {
        self.words
            .iter()
            .position(|&bits| bits != !0)
            .map_or(to, |w| {
                (w * BLOCK_WORDS + (!self.words[w]).trailing_zeros() as usize).min(to)
            })
    }

    /// The first set bit at or after `from`, below `to`.
    pub(crate) fn next_set(&self, from: usize, to: usize) -> Option<usize> {
        let mut w = from / BLOCK_WORDS;
        let mut bits = self.words.get(w)? & (!0u64 << (from % BLOCK_WORDS));
        loop {
            if bits != 0 {
                let i = w * BLOCK_WORDS + bits.trailing_zeros() as usize;
                return (i < to).then_some(i);
            }
            w += 1;
            if w * BLOCK_WORDS >= to {
                return None;
            }
            bits = self.words[w];
        }
    }
}

/// A.3's side tables: per region the live words below its start, per block the live words before it
/// within its region.
pub(crate) struct Summary {
    dest: Vec<usize>,
    offset: Vec<u16>,
    live: usize,
}

impl Summary {
    /// The summary of `bits` over the words `0..=top` (the regions' totals summed serially: the
    /// exclusive prefix sum one thread computes).
    pub(crate) fn new(bits: &Bitmap, top: usize) -> Summary {
        let blocks = bits.words.len();
        let per_region = REGION_WORDS / BLOCK_WORDS;
        let regions = blocks.div_ceil(per_region);
        let mut dest = Vec::with_capacity(regions);
        let mut offset = Vec::with_capacity(blocks);
        let mut live = 0;
        for r in 0..regions {
            dest.push(live);
            let mut within = 0u16;
            for word in &bits.words[r * per_region..((r + 1) * per_region).min(blocks)] {
                offset.push(within);
                let n = word.count_ones() as u16;
                within += n;
                live += usize::from(n);
            }
        }
        debug_assert!(live <= top, "no more live words than carved");
        Summary { dest, offset, live }
    }

    /// new(A) (A.3): the live words below word `a`, its new index when it is an object's first
    /// word; defined for every word up to the carved top.
    #[inline]
    pub(crate) fn new_index(&self, bits: &Bitmap, a: usize) -> usize {
        let b = a / BLOCK_WORDS;
        let below = bits.words[b] & ((1u64 << (a % BLOCK_WORDS)) - 1);
        self.dest[a / REGION_WORDS] + usize::from(self.offset[b]) + below.count_ones() as usize
    }

    /// The live words, the top after the slide.
    pub(crate) fn live(&self) -> usize {
        self.live
    }
}

/// What a compaction does to one root it is handed in its rewrite visit (A.5): a discarded chunk's
/// object becomes `new_nil` (counted), an oop of the semispace new(oop) — its bit asserted in every
/// build —, anything else stays.
struct Mapping<'a> {
    space: View<'a>,
    bits: &'a Bitmap,
    summary: &'a Summary,
    new_nil: Oop,
    discarded: u64,
}

impl Mapping<'_> {
    fn map(&mut self, o: Oop) -> Oop {
        if !o.is_reference() || !self.space.covers(o.raw()) {
            return o;
        }
        let i = self.space.index(o);
        if Header0::from_raw(self.space.load(i)).forwarding_address() == Some(0) {
            self.discarded += 1;
            return self.new_nil;
        }
        assert!(
            self.bits.get(i),
            "ADR-034 A.5: a root's target {o:?} is unmarked in the rewrite visit (new()'s guard, \
             A.3): a root rewritten twice, or one the mark visit was not handed"
        );
        self.space.address(self.summary.new_index(self.bits, i))
    }
}

/// The oracle's marking state (step 1).
struct Marker<'a> {
    space: View<'a>,
    bits: Bitmap,
    /// Claimed objects not yet scanned.
    stack: Vec<usize>,
    /// Every weak object and ephemeron marked, in marking order, for the weak policy.
    weak: Vec<usize>,
    settled: usize,
    weak_pass: Vec<usize>,
    deferred: EphemeronIndex,
    released: Vec<Waiter>,
    roots: EphemeronRootTable,
    ephemerons_strong: bool,
    /// The `nil` before the compaction: cleared slots hold it until the slide rewrites them.
    nil: Oop,
    census: &'a mut TagCensus,
    objects: u64,
    live_words: u64,
    weak_cleared: u64,
    weak_strong: u64,
    weak_values: u64,
    ephemerons_cleared: u64,
    ephemerons_deferred: u64,
    discarded_cleared: u64,
    symbols_dropped: u64,
}

impl Marker<'_> {
    /// Whether `w` refers to a discarded chunk's object (a forwarding header with address 0; the
    /// seeded defects).
    #[cfg(test)]
    fn discarded(&self, w: Oop) -> bool {
        w.is_reference()
            && !self.frozen(w)
            && Header0::from_raw(self.space.load(self.space.index(w))).forwarding_address()
                == Some(0)
    }

    /// Whether the reference `w` lies in the frozen code region, which no collection marks, moves
    /// or traces (ADR-033 stage C, G.2's address test; slice WS-FC4, H.3): always reached, left as
    /// it is (on Windows too since slice WS-FC2).
    #[inline]
    fn frozen(&self, w: Oop) -> bool {
        crate::space::in_region_range(self.space.base, w.raw())
    }

    /// A reference's visit (A.2): its target's bit set, nothing more; clear, the target's H0 read —
    /// a discarded chunk's object answers `true`, for the caller to clear its slot —, any other
    /// claimed.
    fn visit(&mut self, w: Oop) -> bool {
        if !w.is_reference() {
            return false;
        }
        // ADR-033 stage C (G.3; slice WS-FC4, H.3): the frozen region is neither marked nor
        // traced.
        if self.frozen(w) {
            return false;
        }
        let i = self.space.index(w);
        if self.bits.get(i) {
            return false;
        }
        let h0 = Header0::from_raw(self.space.load(i));
        match h0.forwarding_address() {
            Some(0) => true,
            Some(_) => panic!("a forwarding header in a compaction's semispace at word {i}"),
            None => {
                self.claim(i, h0);
                false
            }
        }
    }

    /// Claims the object at `i` (A.2): its first word's bit, its header settled — a deferred key's
    /// GC mark cleared and its true H1 written back, its waiters released (the review's B1) —, and
    /// pushed for its scan.
    fn claim(&mut self, i: usize, h0: Header0) {
        self.bits.set(i);
        if h0.gc_mark() {
            let h1 = self
                .deferred
                .release(self.space.load(i + 1), &mut self.released);
            self.space.store(i + 1, h1);
            self.space.store(i, h0.with_gc_mark(false).raw());
        }
        self.stack.push(i);
    }

    /// Scans the claimed object at `i`: its other words' bits, its tag into the census (settled at
    /// its claim), its slots visited — a weak object's and an ephemeron's left to the policy.
    fn scan(&mut self, i: usize) {
        let shape = self.shape(i);
        let n = shape.total_words();
        self.bits.set_range(i + 1, i + n);
        self.objects += 1;
        self.live_words += n as u64;
        self.census.note((self.space.load(i + 1) >> 32) as u32);
        match shape.format {
            Format::Pointers | Format::CompiledCode => self.visit_slots(i, &shape),
            Format::Weak | Format::Ephemeron => self.weak.push(i),
            Format::Bytes | Format::Words => {}
        }
    }

    fn shape(&self, i: usize) -> Shape {
        self.space
            .shape_at(i)
            .expect("marked objects have valid headers")
    }

    /// Visits every slot of the object at `at` as a pointer object's, a slot into a discarded chunk
    /// cleared to `nil` (§28.4).
    fn visit_slots(&mut self, at: usize, shape: &Shape) {
        for s in at + shape.body_offset..at + shape.total_words() {
            if self.visit(Oop::from_raw(self.space.load(s))) {
                self.space.store(s, self.nil.raw());
                self.discarded_cleared += 1;
            }
        }
    }

    fn visit_all_slots(&mut self, at: usize) {
        let shape = self.shape(at);
        self.visit_slots(at, &shape);
    }

    /// Marks the symbol table's array (ADR-023 D.3) as the first object, its slots never traced.
    fn mark_unscanned(&mut self, w: Oop) {
        let i = self.space.index(w);
        let h0 = Header0::from_raw(self.space.load(i));
        self.claim(i, h0);
        let claimed = self.stack.pop();
        debug_assert_eq!(
            claimed,
            Some(i),
            "the symbol array is the first object marked"
        );
        let n = self.shape(i).total_words();
        self.bits.set_range(i + 1, i + n);
        self.objects += 1;
        self.live_words += n as u64;
        self.census.note((self.space.load(i + 1) >> 32) as u32);
    }

    /// Scans until no claimed object and no released waiter is left.
    fn scan_all(&mut self) {
        loop {
            let mut progress = false;
            while let Some(waiter) = self.released.pop() {
                match waiter {
                    Waiter::Heap(at) => self.visit_all_slots(at),
                    Waiter::Root(k) => self.reach_root(k as usize),
                }
                progress = true;
            }
            while let Some(i) = self.stack.pop() {
                self.scan(i);
                progress = true;
            }
            if !progress {
                break;
            }
        }
    }

    /// Where the fixpoint stands with an ephemeron's key (ADR-023 D.1), its state read from its bit
    /// (A.2): reached when set or a value, discarded, pending.
    fn key_state(&self, key: Oop) -> KeyState {
        if !key.is_reference() {
            return KeyState::Reached;
        }
        // ADR-033 stage C (G.3): a key in the frozen region is always reached.
        if self.frozen(key) {
            return KeyState::Reached;
        }
        let ki = self.space.index(key);
        if self.bits.get(ki) {
            return KeyState::Reached;
        }
        let h0 = Header0::from_raw(self.space.load(ki));
        match h0.forwarding_address() {
            Some(0) => KeyState::Discarded,
            Some(_) => panic!("a forwarding header in a compaction's semispace at word {ki}"),
            None if h0.branch() == Branch::Value => KeyState::Reached,
            None => KeyState::Pending(ki),
        }
    }

    fn defer(&mut self, ki: usize, waiter: Waiter) {
        self.deferred.defer(self.space, None, ki, waiter);
        self.ephemerons_deferred += 1;
    }

    fn decide_ephemeron(&mut self, at: usize, shape: &Shape) {
        if shape.len == 0 {
            return;
        }
        let key = Oop::from_raw(self.space.load(at + shape.body_offset));
        match self.key_state(key) {
            KeyState::Reached => self.visit_slots(at, shape),
            KeyState::Discarded => self.clear_ephemeron(at, shape),
            KeyState::Pending(ki) => self.defer(ki, Waiter::Heap(at)),
        }
    }

    fn clear_ephemeron(&mut self, at: usize, shape: &Shape) {
        for s in at + shape.body_offset..at + shape.total_words() {
            self.space.store(s, self.nil.raw());
        }
        self.ephemerons_cleared += 1;
    }

    /// The ephemeron roots the holders named in the first visit (ADR-023 D.4): reached, discarded or
    /// deferred by their key, as the copy takes them.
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

    /// Ephemeron root `k`'s key is reached: its key and value part are marked; their oops are mapped
    /// after the summary (a value in a discarded chunk to `nil` there).
    fn reach_root(&mut self, k: usize) {
        self.roots.reached[k] = true;
        let key = self.roots.keys[k];
        self.visit(key);
        for v in self.roots.value_range(k) {
            let value = self.roots.values[v];
            self.visit(value);
        }
    }

    /// The weak policy's decisions (ADR-023 B.2), as the copy's `settle_weak`, "copied" read as
    /// "marked".
    fn settle_weak(&mut self, policy: &mut dyn WeakPolicy) {
        let mut last: Option<(u32, WeakTreatment)> = None;
        while self.settled < self.weak.len() {
            while self.settled < self.weak.len() {
                let at = self.weak[self.settled];
                self.settled += 1;
                let tag = (self.space.load(at + 1) >> 32) as u32;
                let treatment = match last {
                    Some((seen, treatment)) if seen == tag => treatment,
                    _ => {
                        let treatment = policy.treatment(tag);
                        last = Some((tag, treatment));
                        treatment
                    }
                };
                let shape = self.shape(at);
                if shape.format == Format::Ephemeron {
                    if self.ephemerons_strong || treatment == WeakTreatment::Strong {
                        self.weak_strong += 1;
                        self.visit_slots(at, &shape);
                    } else {
                        self.decide_ephemeron(at, &shape);
                    }
                    continue;
                }
                match treatment {
                    WeakTreatment::Strong => {
                        self.weak_strong += 1;
                        self.visit_slots(at, &shape);
                    }
                    WeakTreatment::Application => {
                        for s in at + shape.body_offset..at + shape.total_words() {
                            let w = Oop::from_raw(self.space.load(s));
                            // ADR-033 stage C (G.3): a referent in the frozen region is always
                            // reached; the weak pass keeps it.
                            if !w.is_reference() || self.frozen(w) {
                                continue;
                            }
                            // A referent marked already, or in a discarded chunk, is the weak
                            // pass's; an unmarked value is kept here.
                            let i = self.space.index(w);
                            let h0 = Header0::from_raw(self.space.load(i));
                            if !self.bits.get(i)
                                && h0.forwarding_address().is_none()
                                && h0.branch() == Branch::Value
                            {
                                self.weak_values += 1;
                                self.visit(w);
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

    /// The end of the fixpoint (ADR-023 D.1): the ephemerons still deferred are cleared, the roots
    /// still deferred stay unreached. A key the marking reached had its GC mark cleared at its claim,
    /// so the index's leftovers are exactly the keys whose bit is clear (A.2).
    fn finish_ephemerons(&mut self) {
        if self.deferred.is_empty() {
            return;
        }
        for waiter in self.deferred.drain(self.space, None) {
            if let Waiter::Heap(at) = waiter {
                let shape = self.shape(at);
                self.clear_ephemeron(at, &shape);
            }
        }
    }

    /// The symbol table settled in place (A.6; ADR-023 D.3; ADR-038 B): an unmarked Symbol's slot
    /// becomes the tombstone, every other slot keeps its word — the old addresses, for the slide —,
    /// `SIZE` and `TOMBSTONES` the counts of the array's slots.
    fn settle_symbols(&mut self, table: SymbolTable) {
        let at = self.space.index(table.array);
        let shape = self.shape(at);
        let tombstone = Oop::small_integer(symbol_table::TOMBSTONE).expect("an immediate");
        let (mut kept, mut tombstones) = (0i64, 0i64);
        for s in at + shape.body_offset..at + shape.total_words() {
            let w = Oop::from_raw(self.space.load(s));
            if w == tombstone {
                tombstones += 1;
            } else if w.is_reference() && w != self.nil {
                // ADR-033 stage C (G.3): a Symbol in the frozen region is always kept.
                if self.frozen(w) || self.bits.get(self.space.index(w)) {
                    kept += 1;
                } else {
                    self.space.store(s, tombstone.raw());
                    tombstones += 1;
                    self.symbols_dropped += 1;
                }
            }
        }
        let t = self.space.index(table.table);
        if self.bits.get(t) {
            let body = t + self.shape(t).body_offset;
            for (slot, n) in [
                (symbol_table::SIZE, kept),
                (symbol_table::TOMBSTONES, tombstones),
            ] {
                let n = Oop::small_integer(n).expect("a table's count fits a SmallInteger");
                self.space.store(body + slot, n.raw());
            }
        }
    }

    /// The weak pass in place (ADR-023 B.2): an unmarked referent — dead, or in a discarded chunk —
    /// cleared to `nil`.
    fn process_weak(&mut self) {
        for k in 0..self.weak_pass.len() {
            let at = self.weak_pass[k];
            let shape = self.shape(at);
            for s in at + shape.body_offset..at + shape.total_words() {
                let w = Oop::from_raw(self.space.load(s));
                // ADR-033 stage C (G.3): a referent in the frozen region is always reached.
                if w.is_reference() && !self.frozen(w) && !self.bits.get(self.space.index(w)) {
                    self.space.store(s, self.nil.raw());
                    self.weak_cleared += 1;
                }
            }
        }
    }

    /// The marked objects' first words, in address order.
    fn objects(&self, top: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(at) = self.bits.next_set(i, top) {
            out.push(at);
            i = at + self.shape(at).total_words();
        }
        out
    }
}

/// The roots of a collection's stop visited once as `visit` (ADR-034 A.5), in the copy's order —
/// `nil`, the image root, the class table, the leader's holders `roots`, the lent roots —, the
/// weak policy's reports and the ephemeron roots' naming open on this thread; answers what they
/// collected.
fn visit_roots(
    heap: &SharedHeap,
    roots: &mut [&mut dyn Roots],
    lent: &[&WorkerSlot],
    visit: Visit,
    visitor: &mut dyn FnMut(&mut Oop),
) -> (Vec<weak::AttemptOwner>, Vec<ephemeron::NamedGroup>) {
    weak::begin_reports();
    ephemeron::begin_naming();
    let mut nil = heap.nil();
    visitor(&mut nil);
    let mut root = heap.image_root();
    visitor(&mut root);
    if visit.rewrites() {
        heap.nil.store(nil.raw(), Ordering::Relaxed);
        heap.image_root.store(root.raw(), Ordering::Relaxed);
    }
    heap.classes.trace(visitor);
    // ADR-033 stage C (G.3; slice WS-FC4, H.3): the frozen region's outward list, marked in the
    // first visit, mapped and stored back in the second, read in the third, as the compaction
    // visits it.
    heap.trace_outward(visit, visitor);
    for r in roots.iter_mut() {
        r.trace(visit, visitor);
    }
    for slot in lent {
        slot.trace_lent(visit, visitor);
    }
    (weak::end_reports(), ephemeron::end_naming())
}

impl SharedHeap {
    /// One collection by the layout oracle (see the module documentation), in place of
    /// [`SharedHeap::copy`] inside `collect_world`'s round: `roots` the leader's holders, `lent` the
    /// stopped workers' slots, `request` the words of the allocation that led the round, which the
    /// rule step reads for `auto`'s switch by the request (ADR-034 B.2) as after the copy and the
    /// compaction (slice WS-K24: before it the oracle's rule step read none, so such a round made
    /// no switch — before D116 its request was out of memory under `MANYTALK_SLIDE_ORACLE=1`).
    pub(crate) fn collect_world_by_slide_oracle(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
        request: usize,
    ) {
        // ADR-033 stage C (slice WS-FC4, H.3; WS-Z5's departure 1 closed): the oracle knows the
        // frozen region — the address test, the outward list among the roots' three visits, the
        // region's `IdTable` entries kept where they lie —, as the compaction does.
        let started = Instant::now();
        let active = &self.spaces[self.active.load(Ordering::Acquire)];
        let space = view(active);
        let top = space.top();
        let from_chunks = lock(&self.chunks).take_chunks();
        let old_ids = std::mem::take(&mut *lock(&self.ids));
        let hooks = self.hooks.get();
        let limit = hooks.and_then(|hooks| hooks.census_limit());
        let mut census_bits = limit.map(|_| lock(&self.census));
        let mut empty = TagCensus::new();
        let census: &mut TagCensus = match census_bits.as_deref_mut() {
            Some(bits) => bits,
            None => &mut empty,
        };
        if let Some(limit) = limit {
            census.begin(limit);
        }
        let policy = WeakPolicySource::Collection(hooks.map(|hooks| &**hooks));
        // Step 1, the mark (A.2): discarded chunks' objects forwarded to address 0 first, as the copy
        // does, so that every visit reads them as discarded.
        for c in from_chunks.iter().filter(|c| c.discarded) {
            let mut i = c.start;
            while i < c.top {
                let n = space
                    .shape_at(i)
                    .expect("heap invariant: valid header")
                    .total_words();
                space.store(i, Header0::FORWARDED);
                i += n;
            }
        }
        let symbols = SymbolTable::find(space, self.image_root(), self.nil());
        let mut marker = Marker {
            space,
            bits: Bitmap::new(top),
            stack: Vec::new(),
            weak: Vec::new(),
            settled: 0,
            weak_pass: Vec::new(),
            deferred: EphemeronIndex::default(),
            released: Vec::new(),
            roots: EphemeronRootTable::default(),
            ephemerons_strong: matches!(policy, WeakPolicySource::Load),
            nil: self.nil(),
            census,
            objects: 0,
            live_words: 0,
            weak_cleared: 0,
            weak_strong: 0,
            weak_values: 0,
            ephemerons_cleared: 0,
            ephemerons_deferred: 0,
            discarded_cleared: 0,
            symbols_dropped: 0,
        };
        if let Some(table) = symbols {
            marker.mark_unscanned(table.array);
        }
        // The roots' first visit: marks, writes nothing back (A.5).
        let mut mark_record = RootRecord::new(true);
        let (inside_attempts, named) = visit_roots(self, roots, lent, Visit::Mark, &mut |o| {
            mark_record.note(*o);
            #[cfg(test)]
            if seeded(Defect::MarkClearsDiscardedRoot) && marker.discarded(*o) {
                *o = marker.nil;
                return;
            }
            marker.visit(*o);
        });
        marker.scan_all();
        if !named.is_empty() {
            marker.take_roots(EphemeronRootTable::from_groups(named));
            marker.scan_all();
        }
        if !marker.weak.is_empty() {
            match policy {
                WeakPolicySource::Collection(Some(hooks)) => {
                    let mut policy = hooks.weak_policy(&inside_attempts);
                    marker.settle_weak(&mut *policy);
                }
                WeakPolicySource::Collection(None) => marker.settle_weak(&mut DefaultWeakPolicy),
                WeakPolicySource::Load => marker.settle_weak(&mut LoadPolicy),
            }
        }
        marker.finish_ephemerons();
        if let Some(table) = symbols {
            marker.settle_symbols(table);
        }
        marker.process_weak();
        // Step 2: ADR-034 A.2's check before the slide.
        let objects = marker.objects(top);
        let bits = &marker.bits;
        if let Err(fault) = crate::verify::verify_marked(
            space,
            top,
            objects.iter().copied(),
            &|i| bits.get(i),
            &|o| o,
        ) {
            panic!("heap-verify (ADR-034 A.2, E.4) before the slide: {fault}");
        }
        // Step 3, the summary (A.3).
        let summary = Summary::new(&marker.bits, top);
        let live = summary.live();
        debug_assert_eq!(
            live as u64, marker.live_words,
            "the bitmap counts the live words"
        );
        let old_nil = marker.nil;
        // ADR-033 stage C: `nil` lies in the frozen region and stays there.
        let new_nil = if old_nil.is_reference() && !marker.frozen(old_nil) {
            space.address(summary.new_index(&marker.bits, space.index(old_nil)))
        } else {
            old_nil
        };
        // Step 4, the roots' second visit (A.5), before anything moves: each oop mapped once.
        let mut mapping = Mapping {
            space,
            bits: &marker.bits,
            summary: &summary,
            new_nil,
            discarded: 0,
        };
        let mut rewrite_record = RootRecord::new(true);
        let mut mapped_record = RootRecord::new(true);
        let _ = visit_roots(self, roots, lent, Visit::Rewrite, &mut |o| {
            rewrite_record.note(*o);
            #[cfg(test)]
            if seeded(Defect::RewriteKeepsDiscardedRoot)
                && o.is_reference()
                && space.covers(o.raw())
                && Header0::from_raw(space.load(space.index(*o))).forwarding_address() == Some(0)
            {
                mapped_record.note(*o);
                return;
            }
            *o = mapping.map(*o);
            mapped_record.note(*o);
        });
        if let Some(d) = mark_record.compare(&rewrite_record) {
            panic!(
                "ADR-034 A.5, A.9: the roots' records differ between the mark and the rewrite \
                 visit: {d}"
            );
        }
        // The named ephemeron roots' oops, mapped for their holders.
        let table = &mut marker.roots;
        for k in 0..table.len() {
            if table.reached[k] {
                table.keys[k] = mapping.map(table.keys[k]);
                for v in table.value_range(k) {
                    table.values[v] = mapping.map(table.values[v]);
                }
            }
        }
        let discarded_roots = mapping.discarded;
        // The `IdTable` rekeyed (A.6): new(k) for every marked key.
        let mut new_ids = std::mem::take(&mut *lock(&self.spare_ids));
        new_ids.clear_for(old_ids.len());
        for (oop, id) in old_ids.iter() {
            // ADR-033 stage C (G.3): the frozen region's objects keep their IDs where they lie.
            if marker.frozen(oop) {
                new_ids.insert(oop, id);
                continue;
            }
            let i = space.index(oop);
            if marker.bits.get(i) {
                new_ids.insert(space.address(summary.new_index(&marker.bits, i)), id);
            }
        }
        // The chunk table rebuilt (A.6, A.7): [new(start), new(top)), empty ones dropped,
        // neighbours of one label merged.
        let mut chunks: Vec<Chunk> = Vec::new();
        for c in from_chunks.iter().filter(|c| !c.discarded) {
            let (start, end) = (
                summary.new_index(&marker.bits, c.start),
                summary.new_index(&marker.bits, c.top),
            );
            if end == start {
                continue;
            }
            match chunks.last_mut() {
                Some(last) if last.attempt == c.attempt && last.end == start => {
                    last.end = end;
                    last.top = end;
                }
                _ => chunks.push(Chunk {
                    start,
                    end,
                    top: end,
                    attempt: c.attempt,
                    discarded: false,
                }),
            }
        }
        // Step 5, the slide (A.4): in address order, each object moved down, its references
        // rewritten from the tables alone.
        let mut expected = 0;
        let mut starts = Bitmap::new(live);
        // The words moved, as the compaction counts them (`GcStats::words_moved`; slice WS-K24):
        // an object whose destination is not its source. The dense prefix's are not, new(A)
        // being A below the first dead word, so the oracle's count is the compaction's.
        let mut moved = 0u64;
        #[cfg(test)]
        let mut skipped_slot = !seeded(Defect::SlotNotRewritten);
        for &at in &objects {
            let shape = marker.shape(at);
            let n = shape.total_words();
            let dst = summary.new_index(&marker.bits, at);
            assert_eq!(
                dst, expected,
                "A.3's address of the object at word {at} against the sizes moved before it"
            );
            starts.set(dst);
            expected += n;
            debug_assert!(dst <= at, "a destination never above its source (A.4)");
            if dst != at {
                for k in 0..n {
                    space.store(dst + k, space.load(at + k));
                }
                moved += n as u64;
            }
            if shape.format.holds_oops() {
                for s in dst + shape.body_offset..dst + n {
                    let w = Oop::from_raw(space.load(s));
                    // ADR-033 stage C: a reference into the frozen region stays as it is.
                    if !w.is_reference() || marker.frozen(w) {
                        continue;
                    }
                    let j = space.index(w);
                    #[cfg(test)]
                    if !skipped_slot && j >= live {
                        skipped_slot = true;
                        continue;
                    }
                    assert!(
                        marker.bits.get(j),
                        "ADR-034 A.2: a marked object's reference {w:?} to an unmarked word"
                    );
                    space.store(s, space.address(summary.new_index(&marker.bits, j)).raw());
                }
            }
        }
        assert_eq!(expected, live, "the slide moved the live words");
        // A.4's dense prefix as the compaction reads it (question 5; slice WS-K24): its regions
        // (the measuring build `compact-regions` may size them) below the first dead word, whose
        // objects did not move here either.
        let regions = crate::compact::REGION_WORDS;
        let dense_prefix_words =
            (marker.bits.first_clear(top) / regions * regions).min(live) as u64;
        // Step 6, the install: no flip; the top lowered to the live words.
        active.lower_top(live);
        lock(&self.chunks).replace(chunks);
        *lock(&self.ids) = new_ids;
        *lock(&self.spare_ids) = old_ids;
        marker.roots.settle();
        let census = marker.census;
        let censused = census.is_taken();
        if censused && let Some(hooks) = hooks {
            hooks.census_taken(census);
        }
        census.end();
        let pause = started.elapsed();
        let placed = self.rule_after(crate::gc::Readings {
            cause,
            method: crate::rule::Method::Compact,
            request,
            from_i: self.active.load(Ordering::Acquire),
            carved_to: top,
            live,
            top: live,
            started,
            pause,
            #[cfg(any(feature = "gc-log", feature = "gc-census"))]
            labelled: 0,
            side: None,
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            side_committed: self.side_committed_words(),
        });
        let target = placed.capacity;
        self.place_threshold(target, 0, placed.bound);
        // As a compaction's and a copy's (slice WS-LS1; RV-LS's note 5).
        self.note_low_space_bound(placed.bound);
        self.live.store(live, Ordering::Release);
        // ADR-034 C.5, B.4 (the review's n6): the compactor's side tables given back where the
        // rule step says so, as after a compaction's.
        let mut given_back_ns = placed.given_back.1;
        if placed.drop_side {
            given_back_ns += self.give_back_side_tables().1;
        }
        // The stop's pause, as the copy's and the compaction's: the oracle's and the pages given
        // back in it; the rule read the oracle's alone (slice WS-K24).
        let stop = pause + std::time::Duration::from_nanos(given_back_ns);
        {
            let mut stats = lock(&self.stats);
            stats.collections += 1;
            stats.objects_copied += marker.objects;
            stats.words_copied += marker.live_words;
            stats.weak_refs_cleared += marker.weak_cleared;
            stats.weak_held_strongly += marker.weak_strong;
            stats.weak_values_kept += marker.weak_values;
            stats.ephemerons_cleared += marker.ephemerons_cleared;
            stats.ephemerons_deferred += marker.ephemerons_deferred;
            stats.discarded_refs_cleared += marker.discarded_cleared + discarded_roots;
            stats.symbols_dropped += marker.symbols_dropped;
            stats.last_pause = stop;
            stats.total_pause += stop;
            stats.max_pause = stats.max_pause.max(stop);
            stats.last_live_words = marker.live_words;
            stats.last_roots = mark_record.count();
            stats.last_copy_threads = 1;
            stats.last_planned_threads = 1;
            stats.censuses += u64::from(censused);
            // ADR-034 B.4, E.4 (slice WS-K24; the WS-RC2d review's n3): a compaction counted as
            // the compaction's are, `RuntimeDiagnostics compactions`' readings among them (see
            // the module documentation's "What it counts"). `mark_rescans` stays: the oracle's
            // marking stack is unbounded and never overflows.
            stats.compactions += 1;
            stats.note_charge(&placed);
            stats.words_moved += moved;
            stats.last_dense_prefix_words = dense_prefix_words;
            stats.last_compaction_pause = stop;
            stats.max_compaction_pause = stats.max_compaction_pause.max(stop);
            stats.last_compaction_live_words = marker.live_words;
            stats.last_words_moved = moved;
            stats.last_compaction_threads = 1;
            stats.compaction_switches += u64::from(placed.switched);
            stats.compaction_returns += u64::from(placed.returned);
            stats.side_table_words = placed.side_words as u64;
        }
        self.collections.fetch_add(1, Ordering::Release);
        // The test builds' third visit (A.5): read-only, the rewrite's mapping of the first visit's
        // oops, element by element, each reference a live object's first word.
        let mut read_record = RootRecord::new(true);
        let mut stray = None;
        let space = view(active);
        let _ = visit_roots(self, roots, lent, Visit::Read, &mut |o| {
            read_record.note(*o);
            let live_start = |o: Oop| {
                let i = ((o.raw() - space.base) >> 3) as usize;
                i < live && starts.get(i)
            };
            if stray.is_none() && o.is_reference() && space.covers(o.raw()) && !live_start(*o) {
                stray = Some(*o);
            }
        });
        if let Some(d) = mapped_record.compare(&read_record) {
            panic!(
                "ADR-034 A.5: the third visit differs from the rewrite's mapping of the first: {d}"
            );
        }
        if let Some(o) = stray {
            panic!("ADR-034 A.5: the third visit is handed {o:?}, no live object's first word");
        }
        // ADR-033 stage C: the region's report line after the compaction, as the compaction's.
        crate::frozen::region::note(self.region_space(), self.region_state());
    }
}

impl Heap {
    /// A compacting collection by the layout oracle, led by this worker (ADR-034 E.4; the test
    /// builds): as [`Heap::collect`], the next collection this thread leads compacting the active
    /// semispace in place instead of copying it (see the module documentation).
    pub fn collect_by_slide_oracle(&mut self, roots: &mut [&mut dyn Roots]) {
        NEXT.with(|next| next.set(true));
        self.collect(roots);
        NEXT.with(|next| next.set(false));
    }
}
