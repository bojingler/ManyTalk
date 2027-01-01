//! **The frozen code region's re-form** (ADR-033 G.7, H.9; the administrator's decision D136,
//! question 2; slice WS-FC3, macOS and Linux): in one stop the region's dead objects reclaimed and
//! the surviving new code folded in, then the semispace copied as every collection copies it.
//!
//! The phases, in the stop, on the leader (`SharedHeap::collect_world`):
//!
//! 1. **The mark** ([`SharedHeap::reform_mark`]): a full mark from the roots — `nil`, the image
//!    root, the class table, every root holder in a read-only visit ([`Visit::Read`]) and the
//!    workers' lent roots —, the region traced as any object and **the outward list no root**
//!    (G.7), so that a dead region object's outward slots keep nothing alive (the review's m3,
//!    H.5). Every object that holds oops is traced strongly — a weak object's and an ephemeron's
//!    slots too —, so that the mark is a superset of what the copy that follows reaches: a weak
//!    referent or an ephemeron's key in the region counts as reached, as G.3 keeps it at every
//!    collection. The symbol table's array alone is weak: a region Symbol nothing else reaches is
//!    dead, as a semispace Symbol is at every copy (ADR-023 D.3). A discarded chunk's object is
//!    dead (§28.4). Then ADR-034 B.2's test with the garbage counted, under a ceiling: where the
//!    copy would still not fit, the re-form is declined and the collection runs as it would have.
//! 2. **The selection** (`frozen::fold_select`, H.9): G.1's rule from the installed methods over
//!    the marked semispace, what fits the reservation above the slid region's top.
//! 3. **The slide** ([`RegionMap`]): ADR-034 A.3's formula over the region's range — the live
//!    words before each 64-word block and a popcount within it, so that `new(A) = prefix(b) +
//!    popcount(live bits of b below A)`, the region's dense prefix mapped to itself —, then A.4's
//!    one-thread order: the live objects in address order, each moved down and its references into
//!    the region mapped.
//! 4. **The fold**: each selected object copied above the slid top in address order, its
//!    references into the region mapped, its semispace header made a forwarding one to its region
//!    address, as the load lays the region out (G.3).
//! 5. **The copy** (`SharedHeap::copy`): the semispace's copy as every collection's, its roots the
//!    new region's slots that refer out of it (the outward list's place) and its `fwd` mapping a
//!    reference into the region through the slide (`Region::map`) and following a folded object's
//!    forwarding header, the symbol table rebuilt without tombstones (ADR-038 H (b); slice
//!    WS-S1); then the region's `IdTable` entries carried to their new keys, the outward
//!    list remade from the new region, its objects' first words, the heap rule's floor, the
//!    reservation's pages above the new top given back, and in the test build the region
//!    verifier's snapshot taken again.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use mt_core::Header0;
use mt_core::Oop;

use crate::gc::{Roots, SymbolTable, Visit};
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::space::{Chunk, Space};
use crate::{SharedHeap, lock};

/// One bit a word.
struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }

    #[inline]
    fn get(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    /// Sets bit `i` and answers whether it was clear.
    #[inline]
    fn set(&mut self, i: usize) -> bool {
        let w = &mut self.0[i / 64];
        let bit = 1u64 << (i % 64);
        let was = *w & bit == 0;
        *w |= bit;
        was
    }
}

/// **The region's map through a re-form's slide** (ADR-033 G.7; ADR-034 A.3's summary over the
/// region's range; slice WS-FC3): the new address of every live region object, by A.3's formula
/// with a block of 64 words — the live words before the block and a popcount of its live bits
/// below the address —, no forwarding word written. The words below the first dead object, the
/// dense prefix, map to themselves. Held in the region's state for the stop's copy
/// (`Region::map`), whose `fwd`, gather, weak pass and symbol table map every reference into the
/// region through it; compiled on every platform so that those signatures carry it, used only
/// where the region is (macOS and Linux).
pub(crate) struct RegionMap {
    /// The region's base.
    base: u64,
    /// The words before the first dead object: mapped to themselves.
    dense: usize,
    /// The region's top before the slide.
    old_top: usize,
    /// The live objects' first words (A.3's guard: a mapped reference reaches one).
    starts: Bits,
    /// Every word of a live object.
    live: Bits,
    /// The live words before each 64-word block.
    prefix: Vec<u32>,
    /// The test build's seeded defect `reform-map` (H.9's checks for the reclaim): references to
    /// the objects whose old words lie at or above this word are left unmapped; `usize::MAX`
    /// otherwise.
    unmapped_from: usize,
    /// The slots the stop's copy rebuilds the symbol table with (ADR-038 H (b); slice WS-S1):
    /// `None` for an image without one, and before the fold.
    pub(crate) symbol_slots: Option<usize>,
}

impl RegionMap {
    /// The word index of `oop`, a reference into the region below its old top.
    #[inline]
    fn index(&self, oop: Oop) -> usize {
        let i = ((oop.raw() - self.base) >> 3) as usize;
        assert!(
            i < self.old_top,
            "{oop:?} lies above the frozen region's top before the re-form"
        );
        i
    }

    /// The new word index of the live object at old word `i`.
    #[inline]
    fn new_index(&self, i: usize) -> usize {
        if i < self.dense {
            return i;
        }
        let b = i / 64;
        let below = self.live.0[b] & ((1u64 << (i % 64)) - 1);
        self.prefix[b] as usize + below.count_ones() as usize
    }

    /// The new reference of the region object at `oop`, `None` when the mark left it dead.
    #[inline]
    pub(crate) fn get(&self, oop: Oop) -> Option<Oop> {
        let i = self.index(oop);
        if i >= self.unmapped_from {
            return Some(oop);
        }
        self.starts
            .get(i)
            .then(|| Oop::from_address(self.base + 8 * self.new_index(i) as u64))
    }

    /// The new reference of the region object at `oop`, which the stop's copy reached: the mark,
    /// a superset of what the copy reaches, marked it, which is asserted in every build (A.3's
    /// guard).
    #[inline]
    pub(crate) fn map(&self, oop: Oop) -> Oop {
        self.get(oop).unwrap_or_else(|| {
            panic!(
                "a re-form's copy reached {oop:?}, a region object its mark left dead (ADR-033 \
                 G.7)"
            )
        })
    }

    /// The summary over a region of `old_top` words at `base` (ADR-034 A.3 over the region's
    /// range): `objects` its objects' first words and words in address order, `starts` the mark's
    /// bits, which say the live ones.
    fn summary(
        base: u64,
        old_top: usize,
        starts: Bits,
        objects: impl Iterator<Item = (usize, usize)>,
    ) -> RegionMap {
        let mut live = Bits::new(old_top);
        let mut dense = old_top;
        for (k, words) in objects {
            if starts.get(k) {
                for w in k..k + words {
                    live.set(w);
                }
            } else if dense == old_top {
                dense = k;
            }
        }
        let mut prefix = Vec::with_capacity(live.0.len() + 1);
        let mut sum = 0u32;
        for &w in &live.0 {
            prefix.push(sum);
            sum += w.count_ones();
        }
        prefix.push(sum);
        RegionMap {
            base,
            dense,
            old_top,
            starts,
            live,
            prefix,
            unmapped_from: usize::MAX,
            symbol_slots: None,
        }
    }

    /// The words the slide keeps: the slid region's top.
    pub(crate) fn live_words(&self) -> usize {
        self.prefix.last().map_or(0, |&p| p as usize)
    }
}

/// What a re-form's mark found (phase 1), carried to the phases inside the copy's branch.
pub(crate) struct Marked {
    /// The region's live objects' first words (by old word).
    region: Bits,
    /// The semispace's marked objects' first words.
    semi: Bits,
    /// The region's live words and objects, and its dead ones.
    pub(crate) live_words: usize,
    live_objects: usize,
    pub(crate) dead_words: usize,
    dead_objects: usize,
    /// The mark's nanoseconds, the threads that scanned an object, and its start.
    mark_ns: u64,
    mark_threads: usize,
    pub(crate) started: Instant,
}

/// A re-form between its fold and the end of the stop's copy (phases 2 to 5).
pub(crate) struct Reform {
    marked: Marked,
    /// The region's top before the re-form.
    old_top: usize,
    /// The new region's top: the slid top and the words folded.
    new_top: usize,
    /// The folded objects' semispace words and their region words, ascending (the `IdTable`'s
    /// carry).
    folded: Vec<(usize, usize)>,
    folded_words: usize,
    cut_words: usize,
    /// The new region's objects' first words.
    starts: Box<[u32]>,
    /// The region's Symbols the symbol table is to hold after the copy: its region entries the
    /// mark left live and its semispace entries folded (the region verifier's count, H.9).
    #[cfg(feature = "frozen-verify")]
    table_symbols: u64,
    /// The phases' nanoseconds: the mark, the selection, the slide, the fold (the copy's is
    /// read at the end).
    phases: [u64; 4],
}

/// The nanoseconds since `t`.
fn ns_since(t: Instant) -> u64 {
    u64::try_from(t.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// The sorted `(start, top)` ranges of the chunks that `keep` picks.
fn ranges(chunks: &[Chunk], keep: impl Fn(&Chunk) -> bool) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = chunks
        .iter()
        .filter(|c| keep(c))
        .map(|c| (c.start, c.top))
        .collect();
    out.sort_unstable();
    out
}

/// Whether word `i` lies in one of the sorted `ranges`.
fn within(ranges: &[(usize, usize)], i: usize) -> bool {
    let k = ranges.partition_point(|&(start, _)| start <= i);
    k > 0 && i < ranges[k - 1].1
}

/// A region object's or a semispace object's oop slots, `from..to` in its space.
fn oop_slots(space: &Space, i: usize) -> std::ops::Range<usize> {
    let shape = space.shape_at(i).expect("heap invariant: a valid header");
    if shape.format.holds_oops() {
        i + shape.body_offset..i + shape.total_words()
    } else {
        0..0
    }
}

#[cfg(test)]
thread_local! {
    /// A delay this thread's re-forms spend in their fold and in their bookkeeping after the copy
    /// (the batch review's m2: the rule must not read them).
    static DELAY: std::cell::Cell<Option<std::time::Duration>> =
        const { std::cell::Cell::new(None) };
}

/// Has this thread's re-forms sleep `delay` in their fold and after their copy (the tests).
#[cfg(test)]
pub(crate) fn delay_reforms_here(delay: Option<std::time::Duration>) {
    DELAY.with(|d| d.set(delay));
}

#[cfg(test)]
fn delay_here() {
    if let Some(d) = DELAY.with(std::cell::Cell::get) {
        std::thread::sleep(d);
    }
}

/// A word index of the mark's work, the region's with the top bit.
const IN_REGION: usize = 1 << (usize::BITS - 1);

/// A word index of the mark's work, space 3's with the next bit (ADR-037 H; slice WS-Y4).
const IN_LOCAL: usize = 1 << (usize::BITS - 2);

/// The work a thread hands to the pool at a time.
const BATCH: usize = 256;

/// **The re-form's mark at several threads** (phase 1; ADR-033 G.7): the leader and the helpers
/// that take the seats of the heap's job slot — the stopped workers and the woken copy threads, as
/// a copy's (ADR-032 B) — claim objects by an atomic or of their first word's bit in a bitmap of
/// each space, scan what they claim from a stack of their own, and hand batches of it to a shared
/// pool when it grows while the pool is short; a thread whose stack and the pool are empty is
/// idle, and the mark ends when every thread that joined is idle with the pool empty — no thread
/// then holds work, and one that joins later brings none. Which objects it marks is the reachable
/// set whatever the interleaving, so that the re-form's layout is the same at any thread count
/// (ADR-034 A.8's property; the test build checks it against one thread).
struct MarkJob<'a> {
    from: &'a Space,
    region: &'a Space,
    rtop: usize,
    /// Space 3 under `--low-latency` (ADR-037 H; slice WS-Y4): traced as any object, so that a
    /// region object only a local object names is reached; its own bitmap, a bit a word.
    local: Option<&'a Space>,
    local_bits: Box<[AtomicU64]>,
    discarded: &'a [(usize, usize)],
    symbol_array: Option<Oop>,
    semi: Box<[AtomicU64]>,
    frozen: Box<[AtomicU64]>,
    pool: std::sync::Mutex<Vec<Vec<usize>>>,
    /// The pool's batches, read without its lock.
    pooled: AtomicUsize,
    /// The threads that joined — the leader counted before the job is offered (the batch review's
    /// m1: a helper that found no work and the pool empty ended the mark before the leader had
    /// joined, which then marked alone) —, and of them those idle.
    joined: AtomicUsize,
    /// The threads that scanned an object (the record's `mark_threads`).
    marked_by: AtomicUsize,
    idle: AtomicUsize,
    finished: AtomicBool,
}

impl MarkJob<'_> {
    /// Sets bit `i` of `bits` and answers whether this thread set it: a load first, so that the
    /// bits every object's slots name — `nil`'s, a Symbol's — stay shared among the threads'
    /// caches instead of passing from one to the next at each claim.
    #[inline]
    fn claim(bits: &[AtomicU64], i: usize) -> bool {
        let bit = 1u64 << (i % 64);
        let word = &bits[i / 64];
        word.load(Ordering::Relaxed) & bit == 0 && word.fetch_or(bit, Ordering::Relaxed) & bit == 0
    }

    /// Marks the object `o` refers to, its first word onto `work` when this thread claimed it.
    #[inline]
    fn reach(&self, o: Oop, work: &mut Vec<usize>) {
        if !o.is_reference() {
            return;
        }
        let raw = o.raw();
        if crate::space::in_region_range(self.from.base, raw) {
            let i = ((raw - self.region.base) >> 3) as usize;
            assert!(i < self.rtop, "{o:?} lies above the frozen region's top");
            if Self::claim(&self.frozen, i) {
                work.push(i | IN_REGION);
            }
        } else if let Some(local) = self.local
            && raw.wrapping_sub(local.base) < crate::space::SPACE_STRIDE
        {
            let i = local.index(o);
            if Self::claim(&self.local_bits, i) {
                work.push(i | IN_LOCAL);
            }
        } else {
            let i = self.from.index(o);
            if !within(self.discarded, i) && Self::claim(&self.semi, i) {
                work.push(i);
            }
        }
    }

    /// Takes a batch from the pool into `work`.
    fn take(&self, work: &mut Vec<usize>) -> bool {
        let mut pool = lock(&self.pool);
        let batch = pool.pop();
        self.pooled.store(pool.len(), Ordering::Release);
        match batch {
            Some(batch) => {
                *work = batch;
                true
            }
            None => false,
        }
    }

    /// One thread's part, from `work`, until the mark ends; a helper joins here, the leader is
    /// counted before the job is offered.
    fn run(&self, mut work: Vec<usize>, helper: bool) {
        if helper {
            self.joined.fetch_add(1, Ordering::AcqRel);
        }
        let mut backoff = crate::handshake::Backoff::new();
        let mut scanned = false;
        loop {
            while let Some(w) = work.pop() {
                if !scanned {
                    scanned = true;
                    self.marked_by.fetch_add(1, Ordering::Relaxed);
                }
                let (space, i) = if w & IN_REGION != 0 {
                    (self.region, w & !IN_REGION)
                } else if w & IN_LOCAL != 0 {
                    (
                        self.local.expect("space 3's work with space 3"),
                        w & !IN_LOCAL,
                    )
                } else {
                    (self.from, w)
                };
                if w & (IN_REGION | IN_LOCAL) != 0
                    || Some(self.from.address(i)) != self.symbol_array
                {
                    for s in oop_slots(space, i) {
                        self.reach(Oop::from_raw(space.load(s)), &mut work);
                    }
                }
                if work.len() >= 2 * BATCH && self.pooled.load(Ordering::Relaxed) < 64 {
                    let batch: Vec<usize> = work.drain(..BATCH).collect();
                    let mut pool = lock(&self.pool);
                    pool.push(batch);
                    self.pooled.store(pool.len(), Ordering::Release);
                }
            }
            if self.take(&mut work) {
                continue;
            }
            // Idle only once the pool was seen empty under its lock: a thread that hands work out
            // is not idle, so that every joined thread idle means no work is left.
            self.idle.fetch_add(1, Ordering::AcqRel);
            loop {
                if self.pooled.load(Ordering::Acquire) > 0 {
                    self.idle.fetch_sub(1, Ordering::AcqRel);
                    break;
                }
                if self.idle.load(Ordering::Acquire) == self.joined.load(Ordering::Acquire) {
                    self.finished.store(true, Ordering::Release);
                    return;
                }
                backoff.snooze();
            }
            backoff.reset();
        }
    }
}

impl crate::gc_par::Helpable for MarkJob<'_> {
    fn participate(&self) -> bool {
        if self.finished.load(Ordering::Acquire) {
            return false;
        }
        self.run(Vec::new(), true);
        true
    }

    fn what(&self) -> &'static str {
        "a re-form's mark"
    }
}

impl SharedHeap {
    /// The mark from the roots `handed` at `threads` threads (see [`MarkJob`]): each space's
    /// marked first words.
    fn mark_from(
        &self,
        handed: &[Oop],
        discarded: &[(usize, usize)],
        symbol_array: Option<Oop>,
        lent: &[&WorkerSlot],
        threads: usize,
    ) -> (Bits, Bits, usize) {
        let from = self.active_space();
        let region = self.region_space();
        let zeroed = |n: usize| (0..n.div_ceil(64)).map(|_| AtomicU64::new(0)).collect();
        let local = self.low_latency().then(|| self.local_space());
        let job = MarkJob {
            from,
            region,
            rtop: region.top(),
            local,
            local_bits: zeroed(local.map_or(0, Space::top)),
            discarded,
            symbol_array,
            semi: zeroed(from.top()),
            frozen: zeroed(region.top()),
            pool: std::sync::Mutex::new(Vec::new()),
            pooled: AtomicUsize::new(0),
            joined: AtomicUsize::new(1),
            marked_by: AtomicUsize::new(0),
            idle: AtomicUsize::new(0),
            finished: AtomicBool::new(false),
        };
        let mut work = Vec::new();
        for &o in handed {
            job.reach(o, &mut work);
        }
        if threads > 1 {
            let slot = self.copiers.slot();
            /// Withdraws the job however the leader leaves.
            struct Retract<'s>(&'s crate::gc_par::JobSlot);
            impl Drop for Retract<'_> {
                fn drop(&mut self) {
                    self.0.retract();
                }
            }
            // SAFETY: the job, once published to the heap's job slot, is withdrawn by `retract`
            // below (on an unwinding too, by the guard), which waits until no helper is inside it,
            // before `job` goes out of scope. A slot another heap's job holds leaves the mark to
            // the leader (`JobSlot::publish`).
            let published = unsafe { slot.publish(&job, threads - 1) };
            let _retract = published.then(|| Retract(slot));
            if published {
                for slot in lent {
                    slot.wake_for_seats();
                }
            }
            // The tests: a leader late to its own job, its helpers in first (m1's case).
            #[cfg(test)]
            delay_here();
            crate::gc_par::or_abort("re-form mark", || job.run(work, false));
        } else {
            job.run(work, false);
        }
        let plain = |bits: Box<[AtomicU64]>| {
            Bits(
                bits.into_vec()
                    .into_iter()
                    .map(AtomicU64::into_inner)
                    .collect(),
            )
        };
        let marked_by = job.marked_by.load(Ordering::Relaxed);
        (plain(job.semi), plain(job.frozen), marked_by)
    }
    /// **The re-form's mark** (phase 1; see the module documentation), the world stopped and
    /// nothing moved, over the active semispace and the region, the chunk table as it stands.
    pub(crate) fn reform_mark(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        threads: usize,
    ) -> Marked {
        let started = Instant::now();
        let from = self.active_space();
        let region = self.region_space();
        let discarded = ranges(&lock(&self.chunks).chunks, |c| c.discarded);
        let symbol_array =
            SymbolTable::find(from.view(), self.image_root(), self.nil()).map(|t| t.array);
        // The roots, handed on the leader alone: a holder need not be shareable.
        let mut handed: Vec<Oop> = vec![self.nil(), self.image_root()];
        self.classes.trace(&mut |o| handed.push(*o));
        for r in roots.iter_mut() {
            r.trace(Visit::Read, &mut |o| handed.push(*o));
        }
        for slot in lent {
            slot.trace_lent(Visit::Read, &mut |o| handed.push(*o));
        }
        let threads = threads.clamp(1, crate::MAX_COPY_THREADS as usize);
        let (semi, frozen, mark_threads) =
            self.mark_from(&handed, &discarded, symbol_array, lent, threads);
        // The test build `frozen-verify`: the mark at several threads is the mark at one.
        #[cfg(feature = "frozen-verify")]
        if threads > 1 {
            let (semi1, frozen1, _) = self.mark_from(&handed, &discarded, symbol_array, lent, 1);
            assert!(
                semi1.0 == semi.0 && frozen1.0 == frozen.0,
                "frozen-verify (ADR-033 H.9): the re-form's mark at {threads} threads differs from \
                 its mark at one"
            );
        }
        let mut marked = Marked {
            region: frozen,
            semi,
            live_words: 0,
            live_objects: 0,
            dead_words: 0,
            dead_objects: 0,
            mark_ns: 0,
            mark_threads,
            started,
        };
        for &k in lock(&self.frozen.starts).iter() {
            let k = k as usize;
            let words = region
                .shape_at(k)
                .expect("a region object has a valid header")
                .total_words();
            if marked.region.get(k) {
                marked.live_words += words;
                marked.live_objects += 1;
            } else {
                marked.dead_words += words;
                marked.dead_objects += 1;
            }
        }
        marked.mark_ns = ns_since(started);
        marked
    }

    /// **The selection, the slide and the fold** (phases 2 to 4), after the mark, inside the
    /// copy's branch of the stop, `from_chunks` the chunk table the copy takes: answers the
    /// re-form for [`SharedHeap::reform_after_copy`], the region slid and the folded objects in it,
    /// the outward list holding the new region's slots that refer out of it — the copy's roots in
    /// the outward list's place — and the slide's map in the region's state for the copy.
    pub(crate) fn reform_before_copy(&self, marked: Marked, from_chunks: &[Chunk]) -> Reform {
        let from = self.active_space();
        let region = self.region_space();
        let state = self.region_state();
        let old_top = region.top();
        let old_starts: Box<[u32]> = lock(&state.starts).clone();
        // Phase 2, the selection (H.9): G.1's rule from the installed methods over the marked
        // semispace, what fits the reservation above the slid top.
        let t = Instant::now();
        let room = region
            .max_words()
            .saturating_sub(marked.live_words)
            .min(crate::frozen::region::room_cap());
        let mut fold = match state.rule.get() {
            Some(rc) => crate::frozen::fold_select(
                from,
                from.top(),
                from_chunks,
                &|i| marked.semi.get(i),
                self.image_root(),
                &self.classes,
                rc,
                room,
                crate::frozen::region::seeded("fold-tag"),
            ),
            None => crate::frozen::Fold::default(),
        };
        let select_ns = ns_since(t);
        // Phase 3, the summary and the slide (ADR-034 A.3, A.4 over the region's range).
        let t = Instant::now();
        let mut map = RegionMap::summary(
            region.base,
            old_top,
            Bits(marked.region.0.clone()),
            old_starts.iter().map(|&k| {
                let k = k as usize;
                (k, region.shape_at(k).expect("a valid header").total_words())
            }),
        );
        let slid_top = map.live_words();
        debug_assert_eq!(slid_top, marked.live_words);
        // The test build `frozen-verify`: the slide's layout oracle (H.9's checks; ADR-034 E.4's
        // for the region) — the region before the slide, each live object's place by a running sum
        // instead of A.3's formula, compared word by word after it.
        #[cfg(feature = "frozen-verify")]
        let oracle: Vec<(usize, usize, Vec<u64>)> = {
            let mut at = 0;
            old_starts
                .iter()
                .map(|&k| k as usize)
                .filter(|&k| marked.region.get(k))
                .map(|k| {
                    let words = region.shape_at(k).expect("a valid header").total_words();
                    let place = (k, at, (k..k + words).map(|w| region.load(w)).collect());
                    at += words;
                    place
                })
                .collect()
        };
        let mut starts: Vec<u32> = Vec::with_capacity(marked.live_objects + fold.starts.len());
        let mut skip_one = crate::frozen::region::seeded("reform-slide");
        for &k in old_starts.iter() {
            let k = k as usize;
            if !marked.region.get(k) {
                continue;
            }
            let words = region.shape_at(k).expect("a valid header").total_words();
            let new = map.new_index(k);
            if new != k {
                // Down in address order: the words below `k` are a dead object's or already
                // moved, and a move never overlaps its destination's later reads.
                for w in 0..words {
                    region.store(new + w, region.load(k + w));
                }
            }
            starts.push(new as u32);
            for s in oop_slots(region, new) {
                let o = Oop::from_raw(region.load(s));
                if o.is_reference() && region.covers(o.raw()) {
                    // The test build's seeded defect `reform-slide`: one moved reference left at
                    // its old address by the slide (the slide's layout oracle).
                    if skip_one && map.get(o) != Some(o) {
                        skip_one = false;
                        continue;
                    }
                    region.store(s, map.map(o).raw());
                }
            }
        }
        #[cfg(feature = "frozen-verify")]
        {
            let new_of = |o: Oop| -> u64 {
                let i = ((o.raw() - region.base) >> 3) as usize;
                let p = oracle.partition_point(|&(k, _, _)| k < i);
                assert!(
                    p < oracle.len() && oracle[p].0 == i,
                    "frozen-verify (ADR-033 H.9): a slid object refers to {o:?}, no live object"
                );
                region.base + 8 * oracle[p].1 as u64
            };
            for (k, at, words) in &oracle {
                let shape = region
                    .shape_at(*at)
                    .expect("a slid object has a valid header");
                let body = shape.body_offset..shape.total_words();
                for (w, &was) in words.iter().enumerate() {
                    let o = Oop::from_raw(was);
                    let holds = shape.format.holds_oops() && body.contains(&w);
                    let want = if holds && o.is_reference() && region.covers(was) {
                        new_of(o)
                    } else {
                        was
                    };
                    assert_eq!(
                        region.load(at + w),
                        want,
                        "frozen-verify (ADR-033 H.9): the slide's layout oracle: word {w} of the \
                         object at {k}, slid to {at}"
                    );
                }
            }
        }
        let slide_ns = ns_since(t);
        // Phase 4, the fold (H.9): the selection copied above the slid top in address order, its
        // references into the region mapped, its semispace headers forwarding ones.
        let t = Instant::now();
        #[cfg(test)]
        delay_here();
        // On Windows' reservation arm the words the fold adds are committed first (slice WS-FC2;
        // ADR-024 B.6 as amended): a commit the system refuses folds nothing, every selected
        // object counted as cut and left in the semispace behind outward slots — a fold never
        // fails a re-form (H.9). Off the arm nothing to commit.
        if fold.words > 0 && !region.commit_region(slid_top + fold.words) {
            fold.cut_words += fold.words;
            fold.cut_objects += fold.starts.len();
            fold.words = 0;
            fold.code_objects = 0;
            fold.starts.clear();
        }
        let new_top = slid_top + fold.words;
        if new_top > old_top {
            region.take_back(old_top, new_top);
        }
        let mut folded = Vec::with_capacity(fold.starts.len());
        let mut at = slid_top;
        for &i in &fold.starts {
            let words = from.shape_at(i).expect("a valid header").total_words();
            for w in 0..words {
                region.store(at + w, from.load(i + w));
            }
            for s in oop_slots(region, at) {
                let o = Oop::from_raw(region.load(s));
                if o.is_reference() && region.covers(o.raw()) {
                    region.store(s, map.map(o).raw());
                }
            }
            from.store(i, Header0::forwarding(region.address(at).raw()).raw());
            starts.push(at as u32);
            folded.push((i, at));
            at += words;
        }
        debug_assert_eq!(at, new_top);
        region.reset();
        // The carve's limit its own end, so that on the reservation's arm it commits no step
        // beyond the region's words (slice WS-FC2).
        if new_top > 0 {
            region
                .acquire(new_top, new_top)
                .expect("the re-form's region lies within its reservation");
        }
        // The pages the region no longer holds go back to the system (H.3's row), its reservation
        // kept for the next re-form's fold.
        if new_top < old_top {
            // SAFETY: inside the stop nothing else reads, stores into or carves the region above
            // its new top; a later fold takes the pages back before it writes them.
            unsafe {
                region.give_back(new_top, old_top);
            }
        }
        // The copy's roots in the outward list's place: the new region's slots that refer out of
        // it — the live objects' outward slots and the folded objects' references to the
        // semispace, a folded target's still its from-space address, which the copy follows.
        let mut candidates: Vec<u32> = Vec::new();
        for &k in &starts {
            for s in oop_slots(region, k as usize) {
                let o = Oop::from_raw(region.load(s));
                if o.is_reference() && !region.covers(o.raw()) {
                    candidates.push(s as u32);
                }
            }
        }
        // The test build's seeded defect `fold-forward` (H.9): a slot naming a folded object left
        // out of the copy's roots, its from-space address kept.
        if crate::frozen::region::seeded("fold-forward")
            && let Some(p) = candidates.iter().position(|&s| {
                let o = Oop::from_raw(region.load(s as usize));
                from.covers(o.raw())
                    && Header0::from_raw(from.load(from.index(o)))
                        .forwarding_address()
                        .is_some_and(|a| region.covers(a))
            })
        {
            candidates.remove(p);
        }
        *lock(&state.outward) = candidates.into_boxed_slice();
        let symbols = SymbolTable::find(from.view(), self.image_root(), self.nil());
        // ADR-038 H (b) (slice WS-S1): the copy rebuilds the symbol table without tombstones at
        // the rehash rule's length for the Symbols the mark found live — all the copy can keep,
        // the mark being a superset of what it reaches. At most the length it has: a stop takes no
        // more words than the heap it was given, and the table as it is holds its live entries
        // in half its slots; where the rule asks for more, the next insertion's rehash allocates
        // it.
        map.symbol_slots = symbols.as_ref().map(|table| {
            let live = (table.body..table.body + table.slots)
                .filter_map(|s| table.symbol(from.load(s)))
                .filter(|&o| {
                    if region.covers(o.raw()) {
                        map.get(o).is_some()
                    } else {
                        marked.semi.get(from.index(o))
                    }
                })
                .count();
            crate::symbols::slots_for(live).min(table.slots)
        });
        // The region verifier's expected count (H.9): the symbol table's region entries the mark
        // left live and its semispace entries folded.
        #[cfg(feature = "frozen-verify")]
        let table_symbols = symbols.map_or(0, |table| {
            (table.body..table.body + table.slots)
                .filter_map(|s| table.symbol(from.load(s)))
                .filter(|&o| {
                    if region.covers(o.raw()) {
                        map.get(o).is_some()
                    } else {
                        Header0::from_raw(from.load(from.index(o)))
                            .forwarding_address()
                            .is_some_and(|a| region.covers(a))
                    }
                })
                .count() as u64
        });
        // The test build's seeded defect `reform-map` (the reclaim's half): the copy's references
        // to the objects the slide moved left at their old addresses.
        if crate::frozen::region::seeded("reform-map") {
            map.unmapped_from = map.dense;
        }
        *lock(&state.map) = Some(map);
        let fold_ns = ns_since(t);
        Reform {
            phases: [marked.mark_ns, select_ns, slide_ns, fold_ns],
            marked,
            old_top,
            new_top,
            folded,
            folded_words: fold.words,
            cut_words: fold.cut_words,
            starts: starts.into_boxed_slice(),
            #[cfg(feature = "frozen-verify")]
            table_symbols,
        }
    }

    /// **The re-form's end** (phase 5's bookkeeping), after the stop's copy and before the
    /// from-space is reset: the region's `IdTable` entries — the live region objects' at their
    /// new keys, the folded objects' at their region addresses — put into `ids`, the copy's new
    /// table; the outward list remade from the new region (its slots that refer out of it, a
    /// folded target's slot no longer among them); the region's first words; the heap rule's
    /// floor over the region's new words; the region verifier's snapshot; the re-forms' record.
    pub(crate) fn reform_after_copy(
        &self,
        reform: Reform,
        old_ids: &IdTable,
        ids: &mut IdTable,
        copy_started: Instant,
    ) {
        #[cfg(test)]
        delay_here();
        let from = self.active_space();
        let region = self.region_space();
        let state = self.region_state();
        let map = lock(&state.map)
            .take()
            .expect("the re-form's map is held for its copy");
        let carry_at_old_keys = crate::frozen::region::seeded("reform-ids");
        for (o, id) in old_ids.iter() {
            if crate::space::in_region_range(from.base, o.raw()) {
                if carry_at_old_keys {
                    ids.insert(o, id);
                } else if let Some(new) = map.get(o) {
                    ids.insert(new, id);
                }
            } else if from.covers(o.raw())
                && let Some(addr) = Header0::from_raw(from.load(from.index(o))).forwarding_address()
                && region.covers(addr)
            {
                ids.insert(Oop::from_address(addr), id);
            }
        }
        drop(map);
        let refers_out = |s: u32| {
            let o = Oop::from_raw(region.load(s as usize));
            o.is_reference() && !region.covers(o.raw())
        };
        let roots: Box<[u32]> = lock(&state.outward).clone();
        let mut outward: Vec<u32> = roots.iter().copied().filter(|&s| refers_out(s)).collect();
        // The test build's seeded defect `fold-outward` (H.9): a slot kept in the list after its
        // target was folded.
        if crate::frozen::region::seeded("fold-outward")
            && let Some(&s) = roots.iter().find(|&&s| !refers_out(s))
        {
            outward.push(s);
            outward.sort_unstable();
        }
        *lock(&state.outward) = outward.into_boxed_slice();
        *lock(&state.starts) = reform.starts;
        // The estimate of the region's garbage starts again (m4): the re-form reclaimed it.
        state
            .replaced_words
            .store(0, std::sync::atomic::Ordering::Relaxed);
        self.rule
            .set_floor_extra(crate::frozen::region::floor_extra(reform.new_top));
        #[cfg(feature = "frozen-verify")]
        {
            *lock(&state.snapshot) = Some(crate::verify::Snapshot::of(region));
            state
                .table_symbols
                .store(reform.table_symbols, std::sync::atomic::Ordering::Relaxed);
        }
        let copy_ns = ns_since(copy_started);
        let mut record = lock(&state.reforms);
        record.count += 1;
        record.reclaimed_words += reform.marked.dead_words as u64;
        record.reclaimed_objects += reform.marked.dead_objects as u64;
        record.folded_words += reform.folded_words as u64;
        record.folded_objects += reform.folded.len() as u64;
        record.cut_words += reform.cut_words as u64;
        record.last_reclaimed_words = reform.marked.dead_words as u64;
        record.last_folded_words = reform.folded_words as u64;
        let [mark, select, slide, fold] = reform.phases;
        record.last_phases_ns = [mark, select, slide, fold, copy_ns];
        record.last_pause_ns = ns_since(reform.marked.started);
        record.last_mark_threads = reform.marked.mark_threads as u64;
        record.most_mark_threads = record.most_mark_threads.max(record.last_mark_threads);
        debug_assert_eq!(region.top(), reform.new_top);
        let _ = reform.old_top;
    }

    /// The words of the re-form's own tables (the batch review's n2), counted against a ceiling as
    /// the compaction's side tables are: the mark's bitmap and the selection's over the
    /// semispace's carved words, the mark's and the map's two over the region's (with its
    /// prefix, half a word a block).
    pub(crate) fn reform_table_words(&self) -> usize {
        let semi = self.active_space().top().div_ceil(64);
        let region = self.region_space().top().div_ceil(64);
        2 * semi + 3 * region + region.div_ceil(2) + 2
    }

    /// The estimate of the region's garbage (the integrator's ruling on the batch review's m4):
    /// the words of the region's methods an install replaced or a removal took out of a method
    /// dictionary since the load or the last re-form ([`SharedHeap::note_code_replaced`]) — a
    /// lower bound, their blocks, inner objects and literals dying with them.
    pub(crate) fn replaced_region_words(&self) -> usize {
        usize::try_from(self.region_state().replaced_words.load(Ordering::Relaxed))
            .unwrap_or(usize::MAX)
    }

    /// The last re-form's record for its collection's `gc-log` line (the measuring build).
    #[cfg(feature = "gc-log")]
    pub(crate) fn reform_log(&self) -> crate::gc_log::ReformLog {
        let r = *lock(&self.region_state().reforms);
        let [mark_ns, select_ns, slide_ns, fold_ns, copy_ns] = r.last_phases_ns;
        crate::gc_log::ReformLog {
            mark_ns,
            select_ns,
            slide_ns,
            fold_ns,
            copy_ns,
            reclaimed_words: r.last_reclaimed_words,
            folded_words: r.last_folded_words,
            region_words: self.region_words() as u64,
            mark_threads: r.last_mark_threads,
        }
    }

    /// **The triggers** (ADR-033 G.7, H.9; slice WS-FC3), at a collection's start for `cause`
    /// copied by `threads` threads, and the re-form's mark where one fires: answers the mark, or
    /// `None` where none fires, the load formed no region, or the re-form is declined.
    ///
    /// - *A request*, `RuntimeDiagnostics collectCodeGarbage` ([`crate::gc::Cause::CodeGarbage`]).
    /// - *A ceiling's pressure*: a full or requested collection under a ceiling and `auto`, where
    ///   ADR-034 B.2's test fails with the region counted as it stands and would pass were the
    ///   region all garbage — the region's garbage would make the heap compact, or report out of
    ///   memory where the compaction cannot hold it either. After a declined attempt the next is
    ///   not made before the collections have doubled since the session's start (a back-off on the
    ///   attempts, the slice's judgement, so that a heap the garbage cannot rescue does not mark
    ///   at every compaction; no threshold on a volume, D102).
    /// - *The test builds' knob* `MANYTALK_FROZEN_REFORM=<n>`: every n-th collection.
    ///
    /// The image's build and save are the free triggers: the next load forms the region from the
    /// whole image's code (G.7). Under a ceiling and `auto` or `always` the re-form's copy must
    /// fit: B.2's test with the region counted less the garbage the mark found (the words the fold
    /// moves stay counted in the semispace's carved words); where it fails the re-form is declined
    /// and counted, and the collection runs as it would have.
    pub(crate) fn reform_marked(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: crate::gc::Cause,
        threads: usize,
    ) -> Option<Marked> {
        use crate::gc::Cause;
        use std::sync::atomic::Ordering;
        let words = self.region_words();
        // ADR-037 H (slice WS-Y4): under `--low-latency` too — the mark traces space 3 (a region
        // object a local object names is reached), and the copy that follows takes space 3,
        // mapping its references into the region as every other's.
        if words == 0 {
            return None;
        }
        let n = self.collections() + 1;
        let pressed = match cause {
            Cause::CodeGarbage => false,
            Cause::Full | Cause::Requested => {
                let knob = crate::frozen::region::reform_every()
                    .is_some_and(|every| n.is_multiple_of(every));
                if knob {
                    false
                } else if self.config.ceiling_words.is_some()
                    && self.compaction() == crate::Compaction::Auto
                    && n >= self.region_state().retry_at.load(Ordering::Relaxed)
                    && !self.copy_fits_with_region(threads, words)
                    && self.copy_fits_with_region(
                        threads,
                        (words + self.reform_table_words())
                            .saturating_sub(self.replaced_region_words()),
                    )
                {
                    true
                } else {
                    return None;
                }
            }
            Cause::Save | Cause::CountUp(_) | Cause::Compacting | Cause::Reshape => return None,
        };
        let marked = self.reform_mark(roots, lent, threads);
        let tested =
            self.config.ceiling_words.is_some() && self.compaction() != crate::Compaction::Never;
        // The re-form's own tables — the mark's and the selection's bitmaps, the map's —
        // counted against the ceiling as the compaction's side tables are (the batch review's n2).
        let counted = (words + self.reform_table_words()).saturating_sub(marked.dead_words);
        if tested && !self.copy_fits_with_region(threads, counted) {
            lock(&self.region_state().reforms).declined += 1;
            if pressed {
                self.region_state()
                    .retry_at
                    .store(n.saturating_mul(2), Ordering::Relaxed);
            }
            return None;
        }
        Some(marked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-034 A.3's formula over a region (slice WS-FC3): objects of 3, 70, 2, 64, 5 and 1 words,
    /// the first, the third and the fifth dead — every live object's new address is the live words
    /// before it, across 64-word blocks; the words before the first dead object, none here, map to
    /// themselves; a dead object maps to none; the slid top is the live words.
    #[test]
    fn the_region_map_sends_each_live_object_to_the_live_words_before_it() {
        let base = 0x0000_3000_0000_0000;
        let sizes = [3usize, 70, 2, 64, 5, 1];
        let live = [false, true, false, true, false, true];
        let mut objects = Vec::new();
        let mut at = 0;
        for &n in &sizes {
            objects.push((at, n));
            at += n;
        }
        let mut starts = Bits::new(at);
        for (&(k, _), &l) in objects.iter().zip(&live) {
            if l {
                starts.set(k);
            }
        }
        let map = RegionMap::summary(base, at, starts, objects.iter().copied());
        assert_eq!(map.dense, 0, "the first object is dead");
        let mut kept = 0;
        for (&(k, n), &l) in objects.iter().zip(&live) {
            let oop = Oop::from_address(base + 8 * k as u64);
            if l {
                assert_eq!(
                    map.get(oop),
                    Some(Oop::from_address(base + 8 * kept as u64))
                );
                assert_eq!(map.map(oop), Oop::from_address(base + 8 * kept as u64));
                kept += n;
            } else {
                assert_eq!(map.get(oop), None);
            }
        }
        assert_eq!(map.live_words(), kept);
        assert_eq!(kept, 70 + 64 + 1);
    }

    /// The dense prefix — the words before the first dead object — maps to itself, and an
    /// all-live region keeps every address.
    #[test]
    fn the_dense_prefix_and_an_all_live_region_keep_their_addresses() {
        let base = 0x0000_3000_0000_0000;
        let objects = [(0usize, 10usize), (10, 100), (110, 7), (117, 9)];
        let mut starts = Bits::new(126);
        for &(k, _) in &objects[..3] {
            starts.set(k);
        }
        let map = RegionMap::summary(base, 126, starts, objects.iter().copied());
        assert_eq!(map.dense, 117);
        for &(k, _) in &objects[..3] {
            let oop = Oop::from_address(base + 8 * k as u64);
            assert_eq!(map.map(oop), oop);
        }
        assert_eq!(map.get(Oop::from_address(base + 8 * 117)), None);
        assert_eq!(map.live_words(), 117);
    }

    /// A.3's guard: a reference the copy reaches into a dead object of the region stops the stop.
    #[test]
    #[should_panic(expected = "a region object its mark left dead")]
    fn a_reference_to_a_dead_region_object_is_refused() {
        let base = 0x0000_3000_0000_0000;
        let objects = [(0usize, 4usize), (4, 4)];
        let mut starts = Bits::new(8);
        starts.set(4);
        let map = RegionMap::summary(base, 8, starts, objects.iter().copied());
        let _ = map.map(Oop::from_address(base));
    }
}
