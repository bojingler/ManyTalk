//! Semispaces, allocation chunks and the physical object layout.
//!
//! Since M2 slice 2 (ADR-011 A.2 step 1) a space is a fixed reservation of `max_words`
//! [`AtomicU64`] words at a virtual base: the words never move, so N workers may read and write
//! them through `&Space` while the collector is the only writer during a world stop. `Relaxed`
//! loads and stores compile to plain loads and stores (the spike `spikes/multi-worker-heap`
//! measured them), and the acquire/release edges of the handshake (`crate::handshake`) are the
//! only fences the protocol needs. On macOS and Linux the reservation is a fresh anonymous
//! mapping (`mt_platform::Mapping`: `mmap` and `munmap`, the administrator's decision D130; slice
//! WS-K30), so the operating system backs pages as they are touched and takes every page back
//! when the space is dropped; the GC threshold (`SharedHeap::capacity_words`) is a separate word
//! that grows after collections. Until D130 it was the allocator's zeroed allocation, which macOS's
//! allocator, once a page of a freed block was touched, handed to the next heap's semispace and
//! cleared whole: a heap made after another was dropped made its semispaces resident at once
//! (4.1 GiB for the default's two). The loader's from-space, which the image is decoded into and
//! copied from once, is such a mapping too (`loader_words`). On Windows, whose process heap
//! commits a large allocation when it makes it, the words are reserved address space committed
//! ahead of use instead (ADR-024 B.6; `Words`): `Space::acquire` commits before it carves, and a
//! copy commits its to-space before anything moves (`Space::commit_for_copy`). The measuring
//! feature `zeroed-semispaces` (ADR-025 V4, slice WS-P3.1; never shipped) gives Windows the zeroed
//! allocation macOS and Linux had instead (`Mapping`'s fallback there), so that the platform study
//! prices the committed prefix read at every word access: for `manytalk` runs only, since one
//! process bears the 4 GiB the process heap then commits for its two semispaces at once (ADR-024
//! Context item 7), where a `cargo test` binary holding a heap on every thread could exhaust the
//! commit limit.
//!
//! **The access path on Windows** (ADR-027 B.1 (ii); the reservation's arm, every build of Windows
//! but `zeroed-semispaces`): a reserved semispace's chunks are carved off the reservation's own
//! bump pointer, which commits before it moves (`Reservation::carve`), and every operation borrows
//! the words below that pointer once — a [`View`] — and indexes the borrow, so that its one load is
//! the bump pointer's and an index is checked once, against the borrow's length. The loader's
//! from-space and the switch's semispaces are plain words carved by the space's own pointer, viewed
//! alike. Whoever carves borrows again after the carve: the allocator's fill, and the copy — each
//! copying thread its own view, also when an index another thread carved reaches it (ADR-032 F
//! item 4; `gc_par`'s **Views**). Off the arm a `View` is `&Space`, every body the code the
//! platform compiled before (C.7's proof); an index past the borrow — a stale or forged oop, a
//! misread header — panics before anything is read on every arm.

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use mt_core::{AttemptId, Format, Header0, Oop};

use crate::ids::MixHasher;

/// Words of the two header words.
pub const HEADER_WORDS: usize = 2;
/// Distance between the virtual bases of the two semispaces; a space never grows past it: 2⁴²
/// bytes, 4 TiB, so that a heap's ceiling (`HeapConfig::ceiling_words`; ADR-032 E.8) may reach
/// about 4 TiB, past any machine in sight (E.9, the owner's decision D94 question 12; 2³⁶ before
/// it, which kept a heap below 32 GiB). It numbers oops and reserves nothing: a reference stays
/// `base + 8 · index` (ADR-006 hook 10), and an image stores its saved base and is relocated at
/// load, so the image format and the runtime layout are unchanged.
pub const SPACE_STRIDE: u64 = 1 << 42;
/// The shift that tells the two semispaces' references apart: `SPACE_STRIDE`'s, derived from the
/// constant so that the two never disagree (ADR-032 E.9; `SharedHeap::locate`).
pub const SPACE_SHIFT: u32 = SPACE_STRIDE.trailing_zeros();

/// Whether `addr` lies in the frozen code region of the heap whose semispace starts at
/// `space_base` (ADR-033 stage C, G.2; slice WS-FC1, macOS and Linux): the region is two strides
/// above the heap's base, which the semispaces' pair is aligned to. The address test the collector
/// applies before it treats a reference as a from-space object's: a precise range, so that a
/// corrupt reference elsewhere still fails the from-space's index assertion.
///
/// Sound only for a heap whose base makes it so (the review of slice WS-FC1, m1):
/// [`region_test_sound`], which `SharedHeap`'s constructor asserts, and for a heap that forms the
/// region a base aligned to `2·SPACE_STRIDE`, which the load asserts.
#[inline(always)]
pub(crate) fn in_region_range(space_base: u64, addr: u64) -> bool {
    let heap_base = space_base & !(2 * SPACE_STRIDE - 1);
    addr.wrapping_sub(heap_base) >> SPACE_SHIFT == 2
}

/// Whether no reference into either semispace of a heap at `base` reserving `max_words` words each
/// reads as the frozen region's to [`in_region_range`] (ADR-033 stage C, G.2; the review of slice
/// WS-FC1, m1): the test masks a semispace's base down to `2·SPACE_STRIDE`, so a semispace that
/// lies `d` bytes above that boundary must end at most `2·SPACE_STRIDE` above it. Always so for a
/// base aligned to `2·SPACE_STRIDE` — the default base and the count-up's scratch heap's —, and
/// for any base whose semispaces are short enough (the tests' second base, `0x7F00_0000_0000`,
/// below a TiB each).
pub(crate) fn region_test_sound(base: u64, max_words: usize) -> bool {
    let bytes = (max_words as u64).saturating_mul(8);
    let pair = 2 * SPACE_STRIDE;
    [Some(base), base.checked_add(SPACE_STRIDE)]
        .into_iter()
        .all(|semispace| semispace.is_some_and(|b| (b & (pair - 1)).saturating_add(bytes) <= pair))
}
/// Words in an ordinary allocation chunk (TLAB) and in a copy chunk of the collector.
pub const CHUNK_WORDS: usize = 1 << 16;
/// Words in the first chunk opened for a transaction attempt; doubled on every refill up to
/// [`CHUNK_WORDS`], so a short attempt wastes little space.
pub const ATTEMPT_CHUNK_WORDS: usize = 1 << 10;
/// Words in the first chunk opened for a closed child's label (ADR-020 A.5; slice M6.0): an
/// `atomicNested:` layer's or a member's report label's (F.2), opened with
/// `Heap::begin_nested_attempt`; doubled on every refill up to [`CHUNK_WORDS`] as an attempt's
/// is, so a label that allocates little — most layers — keeps little. A family member's own
/// label opens with [`MEMBER_CHUNK_WORDS`] since slice WS-A11.2.
pub const NESTED_CHUNK_WORDS: usize = 1 << 7;
/// Words in the first chunk opened for a family member's own label (ADR-021 E.4 d, slice
/// WS-A11.2; ADR-020 A.5 as amended), opened with `Heap::begin_member_attempt`: 32, the smaller of
/// the sizes E.4 (d) measured (32 and 64) that costs G.5's bodies no refill — they use 26 words,
/// where the 128 of [`NESTED_CHUNK_WORDS`] left 102 unused per member until the next collection
/// (WS-F4.3). Doubled on every refill up to [`CHUNK_WORDS`], as every label's is.
pub const MEMBER_CHUNK_WORDS: usize = 1 << 5;
/// Words in the first chunk opened for a Level 0 attempt's label (ADR-022 C.4; slice M8.0,
/// WS-L's one change in this crate, L.7), opened with `Heap::begin_level0_attempt`: 256, a stream
/// default P2.2 sizes by its numbers (open question 13) — a pure send allocates its result and
/// little else —; doubled on every refill up to [`CHUNK_WORDS`], as every label's is. Opened on
/// the helper worker that claims the attempt (slice WS-L1.1).
pub const LEVEL0_CHUNK_WORDS: usize = 1 << 8;

/// One contiguous allocation chunk of the active space (ADR-006 hook 11).
///
/// Every object lies in exactly one chunk; the chunk's `attempt` is the attempt that was current
/// when it was opened (`None` for committed state). The chunk table is sorted by `start`
/// because chunks are carved from a space by a monotone bump pointer, and a worker bumps it and
/// appends its chunk under the table's lock, so workers opening chunks at once append them in
/// address order. A worker's current chunk
/// is its TLAB: `top` is published at every safepoint and refill (the worker bumps a private
/// copy in between), so the table is exact whenever the world is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// First word index of the chunk.
    pub start: usize,
    /// One past the last word the chunk may use.
    pub end: usize,
    /// One past the last word in use; `start..top` holds objects back to back.
    pub top: usize,
    /// The attempt the chunk belongs to; `None` for committed storage.
    pub attempt: Option<AttemptId>,
    /// Set by `Heap::discard_attempt`: the next collection drops every object inside.
    pub discarded: bool,
}

impl Chunk {
    pub(crate) fn contains(&self, index: usize) -> bool {
        index >= self.start && index < self.top
    }
}

/// The index of a label's chunks: per attempt label, the positions in the chunk table of its
/// chunks not discarded.
type LabelIndex = HashMap<AttemptId, Vec<usize>, BuildHasherDefault<MixHasher>>;

/// The chunk table of the active space and its chunk list per label (ADR-020 A.5; slice M6.0):
/// the chunks sorted by start, as before, and beside them, for every attempt label that owns
/// chunks not discarded, the positions of those chunks in the table, ascending. A relabel
/// (`Heap::commit_attempt`), a discard (`Heap::discard_attempt`) and a label's address ranges
/// (`Heap::attempt_chunk_ranges`) walk the label's own list instead of the whole table under its
/// lock — which M6 would otherwise do once per family member and once per `atomicNested:`.
///
/// **Invariant**: a position lies in the list of label `a` exactly when the chunk there is labelled
/// `a` and not discarded, and every list is sorted. Positions stay valid between collections —
/// chunks are only appended, a discarded chunk keeps its place until the next collection drops it —
/// and a collection, which rebuilds the table, rebuilds the lists from it ([`ChunkTable::replace`])
/// while the world is stopped. The lists change nothing any lookup answers: a label's ranges are
/// the ranges the whole-table scan found, in the same (address) order.
///
/// **Order** (load-bearing since slice WS-J3a; ADR-020 A.5 as amended). The ownership test halves
/// a record's ranges (`mt_process::attempt::ChunkRanges::contains`), which
/// [`Heap::attempt_chunk_ranges`](crate::Heap::attempt_chunk_ranges) answers in the label's list's
/// order, so every list must stay sorted: a list out of order would make the test miss an object
/// the attempt allocated. A push appends the highest position, a relabel merges the child's run
/// into the parent's list ([`ChunkTable::relabel`], slice WS-F4.3), and a collection rebuilds the
/// lists from the table in address order ([`ChunkTable::replace`]); debug builds check the order
/// where a relabel merges, where the heap answers a label's ranges and where a record reads them.
/// A discard and a relabel visit each position once, needing no order of their own.
///
/// **Allocation**: [`ChunkTable::push`] may allocate (the slow path of an allocation, never inside a
/// `NoAllocZone`); [`ChunkTable::discard`] and a relabel into committed state allocate nothing,
/// so the rollback and the commit of an attempt stay allocation-free (ADR-019 B.7, D.6); a relabel
/// into a parent label may grow the parent's list.
#[derive(Debug, Default)]
pub(crate) struct ChunkTable {
    /// Every chunk of the active space, sorted by `start`.
    pub(crate) chunks: Vec<Chunk>,
    /// Per label, the positions of its chunks not discarded, ascending.
    labels: LabelIndex,
}

impl ChunkTable {
    /// Appends `chunk` (its start above every chunk's in the table) and enters it into its label's
    /// list; answers its position. May allocate.
    pub(crate) fn push(&mut self, chunk: Chunk) -> usize {
        let index = self.chunks.len();
        if let Some(attempt) = chunk.attempt
            && !chunk.discarded
        {
            self.labels.entry(attempt).or_default().push(index);
        }
        self.chunks.push(chunk);
        index
    }

    /// The positions of `attempt`'s chunks not discarded, ascending.
    pub(crate) fn label(&self, attempt: AttemptId) -> &[usize] {
        self.labels.get(&attempt).map_or(&[], Vec::as_slice)
    }

    /// Whether any attempt label owns a chunk not discarded: an open attempt's objects may be in
    /// the space (the probe of the measuring build `count-up-knobs`, D108; slice WS-R1P.9).
    #[cfg(feature = "count-up-knobs")]
    pub(crate) fn has_labels(&self) -> bool {
        self.labels.values().any(|list| !list.is_empty())
    }

    /// The attempt labels that own a chunk not discarded: each a copy chunk's tail in a copy
    /// (ADR-032 A.4; ADR-034 B.2's test counts them).
    pub(crate) fn label_count(&self) -> usize {
        self.labels.values().filter(|list| !list.is_empty()).count()
    }

    /// Relabels every chunk of `attempt` as `into`'s (a parent label, or committed state for
    /// `None`) and answers how many there were. Into committed state allocates nothing; into a
    /// parent label the parent's list takes the positions by a merge of the two sorted lists
    /// ([`merge_sorted_run`]), so it stays sorted (it may grow).
    ///
    /// **Cost** (slice WS-F4.3): the moved chunks plus the parent's positions above the lowest of
    /// them, not the parent's whole list. A family's owner relabels each established member into
    /// the parent's label (ADR-020 D.4), and the parent's list grows with every establishment until
    /// the next collection compacts it, so the sort M6.0 did here made each establishment cost the
    /// parent's list, under the table's lock, which every worker's chunk refill, hand-in and
    /// publication takes. A member's chunks were opened while it ran, mostly after every chunk of
    /// its established predecessors, so the merge appends; a candidate's (M6b) may precede some of
    /// its predecessors' latest chunks, and the merge moves only those.
    pub(crate) fn relabel(&mut self, attempt: AttemptId, into: Option<AttemptId>) -> usize {
        let Some(moved) = self.labels.remove(&attempt) else {
            return 0;
        };
        for &position in &moved {
            self.chunks[position].attempt = into;
        }
        let n = moved.len();
        if let Some(parent) = into {
            let list = self.labels.entry(parent).or_default();
            if list.is_empty() {
                *list = moved;
            } else {
                merge_sorted_run(list, &moved);
            }
        }
        n
    }

    /// Marks every chunk of `attempt` discarded — the next collection drops their objects — and
    /// answers how many there were. Allocation-free: the label's list is freed.
    pub(crate) fn discard(&mut self, attempt: AttemptId) -> usize {
        let Some(discarded) = self.labels.remove(&attempt) else {
            return 0;
        };
        for &position in &discarded {
            self.chunks[position].discarded = true;
        }
        discarded.len()
    }

    /// Takes the chunks out for a collection, which rebuilds them; the lists go with them.
    pub(crate) fn take_chunks(&mut self) -> Vec<Chunk> {
        self.labels.clear();
        std::mem::take(&mut self.chunks)
    }

    /// Installs `chunks` — a collection's or a restored image's — and rebuilds every label's list
    /// from them (the world is stopped).
    pub(crate) fn replace(&mut self, chunks: Vec<Chunk>) {
        // The lists are built in position order, which must be address order: the ownership
        // test halves a label's ranges (slice WS-J3a).
        debug_assert!(
            chunks.windows(2).all(|w| w[0].end <= w[1].start),
            "a collection's chunk table is sorted by start, disjoint (ADR-020 A.5)"
        );
        self.labels.clear();
        for (position, chunk) in chunks.iter().enumerate() {
            if let Some(attempt) = chunk.attempt
                && !chunk.discarded
            {
                self.labels.entry(attempt).or_default().push(position);
            }
        }
        self.chunks = chunks;
    }

    /// Whether every label's list agrees with the table (the invariant above; tests).
    #[cfg(test)]
    pub(crate) fn lists_agree(&self) -> bool {
        let mut scanned = LabelIndex::default();
        for (position, chunk) in self.chunks.iter().enumerate() {
            if let Some(attempt) = chunk.attempt
                && !chunk.discarded
            {
                scanned.entry(attempt).or_default().push(position);
            }
        }
        let listed: usize = self.labels.values().map(Vec::len).sum();
        scanned.len() == self.labels.values().filter(|l| !l.is_empty()).count()
            && listed == scanned.values().map(Vec::len).sum::<usize>()
            && scanned.iter().all(|(a, l)| self.label(*a) == l.as_slice())
    }
}

/// Merges `run` — ascending, disjoint from `list` — into the ascending `list`, which stays
/// ascending (slice WS-F4.3; [`ChunkTable::relabel`]). A run whose first position lies above the
/// list's last is appended; otherwise the merge fills the grown list from its end, so it moves the
/// run and the list's positions above the run's first one, and leaves the rest of the list where
/// it is. May grow the list. Its debug checks cost what the merge costs: the run, and the merged
/// tail with the position below it.
pub(crate) fn merge_sorted_run(list: &mut Vec<usize>, run: &[usize]) {
    debug_assert!(run.windows(2).all(|w| w[0] < w[1]), "the run is ascending");
    let Some(&first) = run.first() else {
        return;
    };
    if list.last().is_none_or(|&last| last < first) {
        list.extend_from_slice(run);
        return;
    }
    // From the back: `i` list positions and `j` run positions are left to place, the slots from
    // `out` on are placed. Once the run is placed, `out == i` and the list's first `i` positions
    // — every one below `first` among them — are already where they belong.
    let (mut i, mut j) = (list.len(), run.len());
    list.resize(i + j, 0);
    let mut out = list.len();
    while j > 0 {
        out -= 1;
        if i > 0 && list[i - 1] > run[j - 1] {
            i -= 1;
            list[out] = list[i];
        } else {
            j -= 1;
            list[out] = run[j];
        }
    }
    debug_assert_eq!(out, i, "the list's lower positions stay in place");
    debug_assert!(
        list[i.saturating_sub(1)..].windows(2).all(|w| w[0] < w[1]),
        "the merged positions are ascending and disjoint"
    );
}

/// Mutator chunk size for a space whose GC threshold is `capacity` words under a `max_words`
/// bound, shared by `workers` allocating workers: a sixteenth of the threshold per worker and a
/// sixty-fourth of the bound, within `[64, CHUNK_WORDS]`, so that small heaps still hold several
/// chunks, chunk tails stay small against the bound, and N workers' open chunks do not fill the
/// space between them (which would collect N times as often as one worker does).
pub(crate) fn chunk_words_for(capacity: usize, max_words: usize, workers: usize) -> usize {
    (max_words / 64)
        .min(capacity / 16 / workers.max(1))
        .clamp(64, CHUNK_WORDS)
}

/// The share of the budget B (the logical threshold less the live words) that N workers' open
/// chunks may hold between them (ADR-032 E.11.7's F2; slice WS-LS0): a quarter. With it the chunk
/// tails a collection drops when one worker's refill finds no room are at most a quarter of the
/// room, so that the words allocated between two collections are at least three quarters of it.
pub(crate) const ROOM_SHARE: usize = 4;

/// [`chunk_words_for`]'s size `today` bounded by the room (ADR-032 E.11.7's F2; slice WS-LS0): at
/// most `budget` ÷ [`ROOM_SHARE`] ÷ `workers`, within `[64, CHUNK_WORDS]`, never above `today`.
/// The bound binds only where the budget is below a third of the live words (a fixed heap or a
/// ceiling near them, E.11.2's x past 3/4): above that the cap lies over `today`, a sixteenth of
/// the threshold per worker, and the size is unchanged.
pub(crate) fn room_chunk_words(today: usize, budget: usize, workers: usize) -> usize {
    today.min((budget / ROOM_SHARE / workers.max(1)).clamp(64, CHUNK_WORDS))
}

/// Copy chunk size of the collector: depends on the bound only, never on the current threshold,
/// so that a heap and its restored image lay their objects out identically.
pub(crate) fn copy_chunk_words_for(max_words: usize) -> usize {
    (max_words / 64).clamp(64, CHUNK_WORDS)
}

/// Finds the chunk holding word `index` in a table sorted by `start`.
pub(crate) fn chunk_of(chunks: &[Chunk], index: usize) -> Option<usize> {
    let i = chunks.partition_point(|c| c.start <= index);
    (i > 0 && chunks[i - 1].contains(index)).then(|| i - 1)
}

/// A zeroed allocation of `n` words as atomics, or `None` when the system refuses it (ADR-032
/// E.9, the review's minor finding 9): the allocator's zeroed path (`std::alloc::alloc_zeroed`),
/// which answers null on a refusal where `vec![0; n]` aborts the process. Since slice WS-K30
/// (D130) the semispaces off Windows are mappings instead ([`Words`]); this path makes the heap's
/// other blocks (the class table, `barrier-verify`'s log) and, on Windows' reservation arm, the
/// loader's words and the switch's semispaces. Off Windows a block it makes after a like one was
/// freed may be the freed block, cleared whole by macOS's allocator (the class table's 40 MiB at
/// every heap after the first: ADR-032 D.8's amendment of 2026-11-21 names it a departure).
pub(crate) fn try_zeroed_words(n: usize) -> Option<Box<[AtomicU64]>> {
    if n == 0 {
        return Some(Box::new([]));
    }
    let layout = std::alloc::Layout::array::<AtomicU64>(n).ok()?;
    // SAFETY: the layout's size is not zero (`n > 0`, a word of 8 bytes).
    let raw = unsafe { std::alloc::alloc_zeroed(layout) }.cast::<AtomicU64>();
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is a fresh allocation of the global allocator for `Layout::array` of `n`
    // atomics, zeroed — every bit pattern, zero among them, is a valid `AtomicU64` —, and the box
    // takes it once with that length, so that its drop frees it with the same layout.
    Some(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(raw, n)) })
}

/// [`try_zeroed_words`], a refusal being the process's out-of-memory report (`handle_alloc_error`),
/// as `vec![0; n]`'s was: the blocks that cannot be refused for a reason the user chose (the class
/// table, `barrier-verify`'s log; the loader's words take [`loader_words`] since slice WS-K30).
pub(crate) fn zeroed_words(n: usize) -> Box<[AtomicU64]> {
    try_zeroed_words(n).unwrap_or_else(|| {
        std::alloc::handle_alloc_error(
            std::alloc::Layout::array::<AtomicU64>(n)
                .unwrap_or_else(|_| std::alloc::Layout::new::<AtomicU64>()),
        )
    })
}

pub(crate) use words::Words;

/// `n` zeroed words for the loader's from-space (`Heap::load_configured`), which it decodes the
/// image into ([`words_mut`]) and copies from once (`Space::loaded`): off Windows a fresh mapping
/// as the semispaces' (D130; slice WS-K30), returned when the load is done; on Windows' reservation
/// arm a plain allocation. A refusal is the process's out-of-memory report, as the loader's
/// `vec![0; n]` was: the words are the image's own size.
pub(crate) fn loader_words(n: usize) -> Words {
    words::loader(n).unwrap_or_else(|| {
        std::alloc::handle_alloc_error(
            std::alloc::Layout::array::<u64>(n)
                .unwrap_or_else(|_| std::alloc::Layout::new::<u64>()),
        )
    })
}

/// [`loader_words`]' words as plain integers, for the loader's decode and validation, before any
/// thread sees them.
pub(crate) fn words_mut(words: &mut Words) -> &mut [u64] {
    words::plain_mut(words)
}
// The words a carve commits beyond its end (ADR-024 B.6), within its limit (ADR-034 C.6).
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
pub(crate) use words::COMMIT_STEP_WORDS;

#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
thread_local! {
    /// The base of the space this thread's tests make with a commit limit, and the limit in words
    /// ([`limit_commits_here`]).
    static COMMIT_LIMIT: std::cell::Cell<Option<(u64, usize)>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
thread_local! {
    /// The words the last copy's to-space held committed right after its commit ahead on this
    /// thread ([`committed_ahead_here`]).
    static COMMITTED_AHEAD: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The words the last copy led on this thread held committed in its to-space right after its
/// commit ahead, before anything moved (ADR-034 C.6; WS-RC4's review, m2): the tests of the commit
/// ahead within the room.
#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
pub(crate) fn committed_ahead_here() -> Option<usize> {
    COMMITTED_AHEAD.with(std::cell::Cell::get)
}

/// Has the spaces this thread makes at `base` refuse every commit past `words` words, as the
/// system refuses one at its commit limit, or none (`None`): the tests of a refused commit on the
/// reservation's arm (ADR-034 B.2: a copy whose commit ahead is refused compacts; slice WS-RC3).
#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
pub(crate) fn limit_commits_here(limit: Option<(u64, usize)>) {
    COMMIT_LIMIT.with(|l| l.set(limit));
}

/// A space's words off Windows (ADR-024 B.6), and in `zeroed-semispaces` (V4): a
/// [`mt_platform::Mapping`] (the administrator's decision D130; slice WS-K30).
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
#[cfg(not(feature = "placement"))]
mod words {
    /// Fresh anonymous memory on macOS and Linux (`mmap`, returned with `munmap` when the space is
    /// dropped), which the system backs as its pages are touched, so that a heap made after
    /// another was dropped pays the first touch of what it touches alone; in the measuring build
    /// `zeroed-semispaces` on Windows the global allocator's zeroed allocation, which the process
    /// heap commits whole (`Mapping`'s fallback, ADR-025 V4's meaning kept). One wide pointer, as
    /// the `Box<[AtomicU64]>` it replaces (ADR-032 A.1), dereferenced as it was.
    pub(crate) type Words = mt_platform::Mapping;

    /// `n` words reserved; `None` when the system refuses them (ADR-032 E.9: a refused mapping is a
    /// refused reservation, D130).
    pub(super) fn reserve(n: usize) -> Option<Words> {
        Words::new(n).ok()
    }

    /// `n` words for the switch `HeapConfig::zeroed_semispaces` (ADR-027 B.2, D62) in the
    /// measuring build `zeroed-semispaces` on Windows: the zeroed allocation [`reserve`] makes.
    #[cfg(windows)]
    pub(super) fn zeroed(n: usize) -> Option<Words> {
        reserve(n)
    }

    /// `n` zeroed words for the loader's from-space ([`super::loader_words`]), the words it decodes
    /// the image into: fresh too, and returned when the load's copy is done.
    pub(super) fn loader(n: usize) -> Option<Words> {
        reserve(n)
    }

    /// The words as plain integers, before any thread sees them (the loader's decode).
    pub(super) fn plain_mut(words: &mut Words) -> &mut [u64] {
        words.words_mut()
    }

    /// Words reserved.
    #[inline]
    pub(super) fn reserved(words: &Words) -> usize {
        words.len()
    }

    /// Nothing to commit ahead of a carve: pages are committed as they are touched.
    #[inline]
    pub(super) fn commit_below(_words: &Words, _end: usize) -> bool {
        true
    }
}

/// A space's words on Windows (ADR-024 B.6), where the process heap commits a large allocation
/// when it makes it, so a zeroed allocation would charge a heap's whole reservation against the
/// system's commit limit at once; every build but the measuring one `zeroed-semispaces`.
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
mod words {
    use std::alloc::Layout;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use mt_platform::Reservation;

    /// Words committed beyond a carve's end when the carve passes the committed part: 16 MiB, so
    /// that a system call commits 16 MiB of carves at a time.
    pub(crate) const COMMIT_STEP_WORDS: usize = (16 << 20) / 8;

    /// A semispace's reservation, which carves its chunks off its own bump pointer and commits
    /// ahead of them (`Reservation::carve`; ADR-027 B.1 (ii), ADR-026 B.1 (d)), or the words the
    /// loader — or the switch `zeroed_semispaces` — allocated whole (`Space::loaded` over
    /// [`loader`], `Space::over` for the tests; `Space::zeroed`), carved by the space's bump
    /// pointer. Operations borrow the words below
    /// either bump pointer ([`carved`]), so no word is reachable before its page is committed; the
    /// dereference is the committed prefix, or the allocation, for the tests and the measuring
    /// build `placement`'s report.
    pub(crate) enum Words {
        Reserved(Reservation),
        Plain(Box<[AtomicU64]>),
    }

    impl std::ops::Deref for Words {
        type Target = [AtomicU64];

        #[inline]
        fn deref(&self) -> &[AtomicU64] {
            match self {
                Words::Reserved(reservation) => reservation.committed_words(),
                Words::Plain(words) => words,
            }
        }
    }

    /// The layout of `n` words, for the process's out-of-memory report.
    pub(crate) fn layout(n: usize) -> Layout {
        Layout::array::<u64>(n).unwrap_or_else(|_| Layout::new::<u64>())
    }

    /// `n` words reserved, none committed; `None` when no address space is left for them
    /// (ADR-032 E.9: the caller reports it, a usage error under `--heap-limit`).
    pub(super) fn reserve(n: usize) -> Option<Words> {
        reserve_with_commit_limit(n, n)
    }

    /// `n` words reserved whose commits past `commit_limit` words are refused, as the system
    /// refuses one at its commit limit (`Reservation::with_commit_limit`); `None` as above.
    pub(super) fn reserve_with_commit_limit(n: usize, commit_limit: usize) -> Option<Words> {
        if n == 0 {
            return Some(Words::Plain(Box::new([])));
        }
        match n
            .checked_mul(8)
            .map(|bytes| Reservation::with_commit_limit(bytes, commit_limit.saturating_mul(8)))
        {
            Some(Ok(reservation)) => Some(Words::Reserved(reservation)),
            _ => None,
        }
    }

    /// `n` words for the switch `HeapConfig::zeroed_semispaces` (ADR-027 B.2, the owner's
    /// decision D62): a zeroed allocation, which the process heap commits when it makes it, in the
    /// arm the loader's from-space takes — no commit ahead of a carve, the whole charge at once;
    /// `None` when the system refuses it.
    pub(super) fn zeroed(n: usize) -> Option<Words> {
        super::try_zeroed_words(n).map(Words::Plain)
    }

    /// `n` zeroed words for the loader's from-space ([`super::loader_words`]): a plain
    /// allocation, as the loader's `Vec` was, carved by the space's bump pointer.
    pub(super) fn loader(n: usize) -> Option<Words> {
        super::try_zeroed_words(n).map(Words::Plain)
    }

    /// The loader's words as plain integers, before any thread sees them (the loader's decode);
    /// a reservation, which the loader never takes, lends none.
    pub(super) fn plain_mut(words: &mut Words) -> &mut [u64] {
        let words: &mut [AtomicU64] = match words {
            Words::Plain(words) => words,
            Words::Reserved(_) => &mut [],
        };
        // SAFETY: `&mut` is the only borrow of the words for the returned lifetime, so no atomic
        // access races; `AtomicU64` has the size and bit validity of `u64` and an alignment no
        // smaller, so the words are valid `u64`s at their place.
        unsafe { &mut *(std::ptr::from_mut::<[AtomicU64]>(words) as *mut [u64]) }
    }

    /// Words reserved.
    #[inline]
    pub(super) fn reserved(words: &Words) -> usize {
        match words {
            Words::Reserved(reservation) => reservation.len() / 8,
            Words::Plain(words) => words.len(),
        }
    }

    /// The words below the bump pointer — the reservation's carved part, lent by it (ADR-027 B.1
    /// (ii)), or the plain words below the space's own —: what an operation borrows.
    #[inline(always)]
    pub(super) fn carved<'w>(words: &'w Words, bump: &AtomicUsize) -> &'w [AtomicU64] {
        match words {
            Words::Reserved(reservation) => reservation.carved_words(),
            Words::Plain(words) => &words[..bump.load(Ordering::Relaxed)],
        }
    }

    /// The addresses the JIT's compiled code reads (ADR-036 B.7 on Windows; slice WS-J2a): the
    /// first word's and the bump pointer's — the reservation's own, or the space's for plain
    /// words —, as [`carved`] borrows them.
    pub(super) fn jit_addresses(words: &Words, bump: &AtomicUsize) -> [usize; 2] {
        match words {
            Words::Reserved(reservation) => [
                reservation.carved_words().as_ptr() as usize,
                reservation.carved_address(),
            ],
            Words::Plain(words) => [words.as_ptr() as usize, std::ptr::from_ref(bump) as usize],
        }
    }

    /// The bump pointer: the reservation's own, or the space's for plain words.
    #[inline]
    pub(super) fn top(words: &Words, bump: &AtomicUsize) -> usize {
        match words {
            Words::Reserved(reservation) => reservation.carved(),
            Words::Plain(_) => bump.load(Ordering::Relaxed),
        }
    }

    /// Carves `n` words below `limit`: the reservation's carve, which commits up to the carve's
    /// end and [`COMMIT_STEP_WORDS`] beyond before it moves its bump pointer (the carve's own
    /// words alone when the system refuses the step) and answers `None`, carving nothing, when the
    /// system refuses those; plain words are carved by the space's bump pointer ([`carve_bump`]).
    #[inline]
    pub(super) fn carve(
        words: &Words,
        bump: &AtomicUsize,
        n: usize,
        limit: usize,
    ) -> Option<usize> {
        match words {
            Words::Reserved(reservation) => reservation.carve(n, limit, COMMIT_STEP_WORDS),
            Words::Plain(_) => carve_bump(bump, n, limit),
        }
    }

    /// Carves `n` words off `bump` below `limit`: plain words' carve, which needs no commit — one
    /// compare-and-swap of the space's bump pointer, retried while another carve moved it (ADR-024
    /// D.4 point 5), as `Space::acquire` carves off the arm.
    #[inline]
    fn carve_bump(bump: &AtomicUsize, n: usize, limit: usize) -> Option<usize> {
        let mut start = bump.load(Ordering::Relaxed);
        loop {
            let end = start.checked_add(n)?;
            if end > limit {
                return None;
            }
            match bump.compare_exchange_weak(start, end, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => return Some(start),
                Err(seen) => start = seen,
            }
        }
    }

    /// Empties the space; a reservation keeps its pages committed.
    pub(super) fn reset(words: &Words, bump: &AtomicUsize) {
        match words {
            Words::Reserved(reservation) => reservation.reset(),
            Words::Plain(_) => bump.store(0, Ordering::Release),
        }
    }

    /// Decommits every committed page from word `from` on and answers the words decommitted
    /// (ADR-032 E.3; `Space::give_back`); plain words — the loader's, the switch's — give nothing
    /// back.
    ///
    /// # Safety
    ///
    /// `Reservation::decommit_from`'s contract: no slice lent over the words above `from` is
    /// used, and no other thread commits or carves, until they are committed again.
    pub(super) unsafe fn decommit(words: &Words, from: usize) -> usize {
        match words {
            // SAFETY: the caller keeps `decommit_from`'s contract.
            Words::Reserved(reservation) => {
                unsafe { reservation.decommit_from(from * 8) }.map_or(0, |bytes| bytes / 8)
            }
            Words::Plain(_) => 0,
        }
    }

    /// The words committed (ADR-034 C.6; slice WS-RC4): a reservation's committed prefix, one
    /// acquire load; plain words — the loader's, the switch's — their length, committed whole.
    #[inline]
    pub(super) fn committed(words: &Words) -> usize {
        match words {
            Words::Reserved(reservation) => reservation.committed() / 8,
            Words::Plain(words) => words.len(),
        }
    }

    /// Commits the words below `end` ahead of a copy (`Space::commit_for_copy`) unless they are
    /// committed; answers the words asked of the system when it refuses them.
    #[cold]
    pub(super) fn commit(words: &Words, end: usize) -> Result<(), usize> {
        let Words::Reserved(reservation) = words else {
            return Ok(());
        };
        let committed = reservation.committed() / 8;
        if end <= committed {
            return Ok(());
        }
        reservation.commit_to(end * 8).map_err(|_| end - committed)
    }
}

/// The words of a space an operation borrows once (ADR-027 B.1 (ii)): off the reservation's arm
/// the space itself, so that every body reads its words as the platform compiled it before (C.7).
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
pub(crate) type View<'a> = &'a Space;

/// The words of a space an operation borrows once on the reservation's arm (ADR-027 B.1 (ii)):
/// the words below the bump pointer — the reservation's carved part, every word of it committed,
/// or the plain words below the space's own — and the space's base, with the methods the
/// operations call on `&Space` elsewhere, so that one text of every accessor serves both arms
/// (`space.words[b + index]`, `space.load(i)`, `space.shape_at(i)`). A view covers what was
/// carved when it was made: whoever carves takes a new one ([`Space::view`]).
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
#[derive(Clone, Copy)]
pub(crate) struct View<'a> {
    /// The words below the bump pointer when the view was made.
    pub(crate) words: &'a [AtomicU64],
    /// The space's virtual base.
    pub(crate) base: u64,
}

#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
impl View<'_> {
    /// The words carved when the view was made: the length of its borrow.
    #[inline(always)]
    pub(crate) fn top(&self) -> usize {
        self.words.len()
    }

    /// Whether `addr` lies in the space's address range.
    #[inline]
    pub(crate) fn covers(&self, addr: u64) -> bool {
        addr >= self.base && addr - self.base < SPACE_STRIDE
    }

    /// Word index of a reference into the space, checked once against the borrow (the copier's
    /// from-space index: the bump pointer does not move during a collection).
    #[inline]
    pub(crate) fn index(&self, oop: Oop) -> usize {
        let addr = oop.raw();
        assert!(
            oop.is_reference() && addr >= self.base,
            "{oop:?} is not a reference into the space at {:#x}",
            self.base
        );
        let i = ((addr - self.base) >> 3) as usize;
        assert!(
            i < self.words.len(),
            "{oop:?} lies above the allocated part of the space"
        );
        i
    }

    #[inline]
    pub(crate) fn address(&self, index: usize) -> Oop {
        Oop::from_address(self.base + (index as u64) * 8)
    }

    #[inline(always)]
    pub(crate) fn load(&self, i: usize) -> u64 {
        self.words[i].load(Ordering::Relaxed)
    }

    #[inline(always)]
    pub(crate) fn store(&self, i: usize, w: u64) {
        self.words[i].store(w, Ordering::Relaxed);
    }

    /// Sets `bits` in word `i` by one atomic read-modify-write, so that a header bit written
    /// outside a stop never loses another's (HAS_ID, RESIZED; slice WS-PF6).
    #[inline]
    pub(crate) fn or_bits(&self, i: usize, bits: u64) {
        self.words[i].fetch_or(bits, Ordering::Relaxed);
    }

    /// Clears `bits` in word `i`, as [`View::or_bits`] sets them.
    #[inline]
    pub(crate) fn clear_bits(&self, i: usize, bits: u64) {
        self.words[i].fetch_and(!bits, Ordering::Relaxed);
    }

    /// [`Space::shape_at`] over the borrow (inlined across crates: every slot accessor of
    /// `SharedHeap` that another crate inlines calls it; ADR-021 E.4 c), always: out of line its
    /// answer would go through memory (WS-N4.1's finding 6). `None` past the borrow.
    #[inline(always)]
    pub(crate) fn shape_at(&self, index: usize) -> Option<Shape> {
        let header = Header0::from_raw(self.words.get(index)?.load(Ordering::Relaxed));
        let format = header.live_format()?;
        let (body_offset, len) = if header.overflow_length() {
            (
                HEADER_WORDS + 1,
                usize::try_from(
                    self.words
                        .get(index + HEADER_WORDS)?
                        .load(Ordering::Relaxed),
                )
                .ok()?,
            )
        } else {
            (HEADER_WORDS, header.size() as usize)
        };
        Some(Shape {
            header,
            format,
            body_offset,
            len,
            body_words: body_words(format, len),
        })
    }
}

/// One semispace: `max_words` atomic words at a virtual base. A reference is
/// `base + 8 * word_index`; the vector never moves, and chunks are carved off `bump` by one
/// `fetch_add` per TLAB refill (never per object). On Windows the words are a reservation
/// committed ahead of the carves ([`Words`]; ADR-024 B.6).
pub struct Space {
    pub(crate) words: Words,
    pub(crate) base: u64,
    /// Bump pointer for chunk acquisition; everything above it is free.
    pub(crate) bump: AtomicUsize,
}

impl Space {
    /// A semispace of `max_words` words at `base`; a reservation the system refuses is the
    /// process's out-of-memory report (the tests' spaces; the heap's go through
    /// [`Space::try_new`]).
    #[cfg(test)]
    pub(crate) fn new(base: u64, max_words: usize) -> Space {
        Space::try_new(base, max_words).unwrap_or_else(|| {
            std::alloc::handle_alloc_error(
                std::alloc::Layout::array::<u64>(max_words)
                    .unwrap_or_else(|_| std::alloc::Layout::new::<u64>()),
            )
        })
    }

    /// A semispace of `max_words` words at `base`, or `None` when the system refuses the
    /// reservation (ADR-032 E.9, the review's minor finding 9: `SharedHeap::try_new` reports it,
    /// never an abort).
    pub(crate) fn try_new(base: u64, max_words: usize) -> Option<Space> {
        assert!(
            base != 0 && base & 7 == 0,
            "a space base is a non-zero multiple of 8"
        );
        // The tests of a refused commit on the reservation's arm (ADR-034 B.2; slice WS-RC3): a
        // space at the base this thread named refuses commits past its words, as the system
        // refuses one at its commit limit ([`limit_commits_here`]).
        #[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
        if let Some((at, limit)) = COMMIT_LIMIT.with(std::cell::Cell::get)
            && at == base
        {
            return Some(Space {
                words: words::reserve_with_commit_limit(max_words, limit)?,
                base,
                bump: AtomicUsize::new(0),
            });
        }
        Some(Space {
            words: words::reserve(max_words)?,
            base,
            bump: AtomicUsize::new(0),
        })
    }

    /// A space whose words are a zeroed allocation: the switch `HeapConfig::zeroed_semispaces`
    /// (ADR-027 B.2, the owner's decision D62; Windows only). The process heap commits the
    /// allocation when it makes it, the arm the loader's from-space takes, whose carves commit
    /// nothing ahead. `None` when the system refuses it.
    #[cfg(windows)]
    pub(crate) fn try_zeroed(base: u64, max_words: usize) -> Option<Space> {
        assert!(
            base != 0 && base & 7 == 0,
            "a space base is a non-zero multiple of 8"
        );
        Some(Space {
            words: words::zeroed(max_words)?,
            base,
            bump: AtomicUsize::new(0),
        })
    }

    /// [`Space::try_zeroed`] for the tests.
    #[cfg(all(test, windows))]
    pub(crate) fn zeroed(base: u64, max_words: usize) -> Space {
        Space::try_zeroed(base, max_words).expect("the test's zeroed space")
    }

    /// The loader's from-space: `words` ([`loader_words`]), whose first `used` hold the image's
    /// objects as the loader decoded them (`Heap::load_configured`).
    pub(crate) fn loaded(base: u64, words: Words, used: usize) -> Space {
        assert!(base != 0 && base & 7 == 0);
        assert!(
            used <= words::reserved(&words),
            "the loaded words lie in the space"
        );
        Space {
            words,
            base,
            bump: AtomicUsize::new(used),
        }
    }

    /// The frozen code region's space (ADR-033 stage C, G.2, H.9; slices WS-FC1, WS-FC3, WS-FC2):
    /// `reserve` words of address space at `base`, the first `used` carved for the load's
    /// selection, which the load then writes. Off Windows' reservation arm a fresh mapping
    /// ([`loader_words`]; D130), whose pages the system backs as the load and the re-forms touch
    /// them. On the arm (ADR-024 B.6 as amended by slice WS-FC2) a reservation committed up to
    /// `used` alone — the carve's step stops at its limit, `used` —, so that the region's part of
    /// the commit charge is its words, rounded up to a page; a re-form commits what its fold adds
    /// ([`Space::commit_region`]) and gives back what its reclaim frees. A refusal — of the
    /// address space or of the commit — is the process's out-of-memory report, as the loader's
    /// words' is: the words are the image's own code.
    pub(crate) fn region(base: u64, reserve: usize, used: usize) -> Space {
        let reserve = reserve.max(used);
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
            Space::loaded(base, loader_words(reserve), used)
        }
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            assert!(base != 0 && base & 7 == 0);
            let words = words::reserve(reserve)
                .unwrap_or_else(|| std::alloc::handle_alloc_error(words::layout(reserve)));
            let space = Space {
                words,
                base,
                bump: AtomicUsize::new(0),
            };
            if used > 0 && space.acquire(used, used).is_none() {
                std::alloc::handle_alloc_error(words::layout(used));
            }
            space
        }
    }

    /// Commits the frozen region's words below `end` before a re-form's fold writes them
    /// (ADR-033 H.9; ADR-024 B.6 as amended by slice WS-FC2), and answers whether the system
    /// granted them: on Windows' reservation arm the reservation's commit up to `end` exactly
    /// (at most the reservation), which stays within the room the ceiling counts because the
    /// words folded leave the semispace's copy; off the arm nothing to commit, the pages backed as
    /// they are touched. A refusal leaves the region as it was.
    pub(crate) fn commit_region(&self, end: usize) -> bool {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
            let _ = end;
            true
        }
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            words::commit(&self.words, end.min(self.max_words())).is_ok()
        }
    }

    /// A space over words that already hold objects: a copy of `words` in [`loader_words`]' words
    /// (the tests' spaces, and the empty ones a heap's teardown puts in place).
    pub(crate) fn over(base: u64, words: Vec<u64>) -> Space {
        let mut space = loader_words(words.len());
        words_mut(&mut space).copy_from_slice(&words);
        Space::loaded(base, space, words.len())
    }

    /// Words reserved (the bound of allocation).
    pub(crate) fn max_words(&self) -> usize {
        words::reserved(&self.words)
    }

    /// The space itself off the reservation's arm, where a [`View`] is `&Space` (ADR-027 B.1
    /// (ii)): so that a caller borrows a view on every arm alike (the frozen region's code, slice
    /// WS-FC2).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline(always)]
    pub(crate) fn view(&self) -> View<'_> {
        self
    }

    /// The words below the bump pointer and the base, borrowed once by an operation that indexes
    /// the borrow (ADR-027 B.1 (ii); the reservation's arm): the reservation's carved part — every
    /// word of it committed, since its carve commits before it moves the pointer — or the plain
    /// words below the space's own pointer. A view covers what was carved when it was made.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[inline(always)]
    pub(crate) fn view(&self) -> View<'_> {
        View {
            words: words::carved(&self.words, &self.bump),
            base: self.base,
        }
    }

    /// Commits the words below `end` (at most the reservation) before a copy carves its chunks off
    /// this space, its to-space (ADR-024 B.6): a refusal is the process's out-of-memory report,
    /// `std::alloc::handle_alloc_error` with the bytes asked of the system, before anything moves;
    /// a carve past `end` still commits on demand ([`Space::acquire`]).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn commit_for_copy(&self, end: usize) {
        let end = end.min(self.max_words());
        if let Err(asked) = words::commit(&self.words, end) {
            std::alloc::handle_alloc_error(words::layout(asked));
        }
        // The tests of the commit ahead within the room (ADR-034 C.6; WS-RC4's review, m2).
        #[cfg(test)]
        COMMITTED_AHEAD.with(|c| c.set(Some(words::committed(&self.words))));
    }

    /// The words this space holds committed (ADR-034 C.6; the administrator's decision D124,
    /// slice WS-RC4): its part of the heap's commit charge on the reservation's arm, the
    /// reservation's committed prefix — one acquire load, no system call —, or a plain
    /// allocation's length, committed whole.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[inline]
    pub(crate) fn committed_words(&self) -> usize {
        words::committed(&self.words)
    }

    /// Carves `words` words for a copy's chunk off this space, its to-space, below its
    /// reservation; past it the copy's broken bound, a panic.
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline]
    pub(crate) fn carve_for_copy(&self, words: usize) -> usize {
        self.acquire(words, usize::MAX)
            .expect("to-space holds at most the live data plus chunk tails")
    }

    /// Carves `words` words for a copy's chunk off this space, its to-space, below its
    /// reservation (ADR-024 B.6, ADR-034 C.6 as amended by the administrator's decision D125;
    /// slice WS-RC4): the copy commits ahead only within the room the ceiling leaves, so a carve
    /// past it commits on demand, and **a commit the system refuses there ends the process
    /// inside the copy** with the out-of-memory report the commit ahead gives before anything
    /// moves (`std::alloc::handle_alloc_error` with the words asked). The copy's tails' budget —
    /// the reservation less the from-space's carved words — keeps its carves within the
    /// reservation, so a refusal is the system's; the report names it so whatever another copying
    /// thread carved meanwhile (WS-RC4's review, n2: a check of the top after the refusal could
    /// race with their carves and panic instead).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn carve_for_copy(&self, words: usize) -> usize {
        if let Some(start) = self.acquire(words, usize::MAX) {
            return start;
        }
        std::alloc::handle_alloc_error(words::layout(words))
    }

    /// Commits the words below `end` (at most the reservation) ahead of a copy into this space, as
    /// [`commit_for_copy`](Self::commit_for_copy) does, and answers whether the system granted
    /// them, a refusal reported to the caller instead (ADR-034 B.2's test on the reservation's arm,
    /// its "commit ahead granted"; slice WS-RC3): a collection whose copy's commit is refused
    /// compacts. Plain words — the switch `zeroed_semispaces`' — need none.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn try_commit_for_copy(&self, end: usize) -> bool {
        words::commit(&self.words, end.min(self.max_words())).is_ok()
    }

    /// Touches the pages of the words `from..to` (at most the reservation) for writing without
    /// changing a value (ADR-032 F item 3; `crate::background`): a compare-and-swap of one word a
    /// 4 KiB with its own value, which an x86-64 build cannot lower to a load as it lowers an
    /// idempotent add. On Windows' reservation arm the words are committed first; `false` when the
    /// system refuses that commit, nothing touched.
    pub(crate) fn touch(&self, from: usize, to: usize) -> bool {
        const PAGE_WORDS: usize = 4096 / 8;
        let to = to.min(self.max_words());
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        if words::commit(&self.words, to).is_err() {
            return false;
        }
        let words: &[AtomicU64] = &self.words;
        for word in words[from.min(to)..to].iter().step_by(PAGE_WORDS) {
            let value = word.load(Ordering::Relaxed);
            let _ = word.compare_exchange(value, value, Ordering::Relaxed, Ordering::Relaxed);
        }
        true
    }

    /// Gives the pages wholly inside the words `from..to` back to the system (ADR-032 E.3;
    /// `crate::background`) and answers the words given back: `mt_platform::give_back` off
    /// Windows' reservation arm (`madvise`; nothing where no function answers, D.8's fallback),
    /// on the arm the reservation's decommit of every page from `from` on
    /// (`Reservation::decommit_from`), which lowers the committed prefix first.
    ///
    /// # Safety
    ///
    /// The words `from..` are the idle semispace's, above its bump pointer: until a carve or a
    /// commit takes them again, no view of them is used, no other thread stores into them, carves
    /// or commits this space (a store racing the call may be lost to zero off the arm; on the arm
    /// a slice over decommitted pages would fault), and the space is not freed.
    pub(crate) unsafe fn give_back(&self, from: usize, to: usize) -> usize {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
            let words: &[AtomicU64] = &self.words;
            let to = to.min(words.len());
            mt_platform::give_back(&words[from.min(to)..to]).map_or(0, |bytes| bytes / 8)
        }
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            let _ = to;
            // SAFETY: the caller's contract is `decommit_from`'s: no slice over the words above
            // `from` is used and nothing commits or carves this space until they are committed
            // again.
            unsafe { words::decommit(&self.words, from) }
        }
    }

    /// Asks for huge pages over the space's words (`mt_platform::advise_huge_pages`, Linux's
    /// `madvise(MADV_HUGEPAGE)`; ADR-032 D.4, D.8; the owner's decision D97) and answers the
    /// bytes advised: for the count-up's scratch heap alone, before anything touches its words,
    /// never the session's heap. A refusal is ignored, the pages staying small (D.8's fallback);
    /// nothing is advised on other systems nor on Windows' reservation arm.
    pub(crate) fn advise_huge_pages(&self) -> usize {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
            let words: &[AtomicU64] = &self.words;
            mt_platform::advise_huge_pages(words).unwrap_or(0)
        }
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        0
    }

    /// Takes back the given-back words `from..to` before they are used again
    /// (`mt_platform::take_back`: macOS counts them in the footprint again; ADR-032 E.3). Values
    /// do not change.
    pub(crate) fn take_back(&self, from: usize, to: usize) {
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
            let words: &[AtomicU64] = &self.words;
            let to = to.min(words.len());
            let _ = mt_platform::take_back(&words[from.min(to)..to]);
        }
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let _ = (from, to);
    }

    /// Words handed out to chunks so far.
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline]
    pub(crate) fn top(&self) -> usize {
        self.bump.load(Ordering::Relaxed)
    }

    /// Words handed out to chunks so far: the bump pointer, a reserved space's the reservation's
    /// own (ADR-027 B.1 (ii)).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[inline]
    pub(crate) fn top(&self) -> usize {
        words::top(&self.words, &self.bump)
    }

    /// The JIT's view of the space on the reservation's arm (ADR-036 B.7 on Windows; slice
    /// WS-J2a): its first word's address and its bump pointer's, below which every word is
    /// committed ([`crate::JitView`]).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn jit_addresses(&self) -> [usize; 2] {
        words::jit_addresses(&self.words, &self.bump)
    }

    /// Whether `addr` lies in this space's address range.
    #[inline]
    pub(crate) fn covers(&self, addr: u64) -> bool {
        addr >= self.base && addr - self.base < SPACE_STRIDE
    }

    /// Word index of a reference into this space. On the reservation's arm the collector's walks
    /// inside a stop and the load's call it — the frozen region's rule, its re-form, the verifiers
    /// (ADR-033 stage C; slice WS-FC2) — and the tests; the operations index a [`View`].
    #[inline]
    pub(crate) fn index(&self, oop: Oop) -> usize {
        let addr = oop.raw();
        assert!(
            oop.is_reference() && addr >= self.base,
            "{oop:?} is not a reference into the space at {:#x}",
            self.base
        );
        let i = ((addr - self.base) >> 3) as usize;
        assert!(
            i < self.top(),
            "{oop:?} lies above the allocated part of the space"
        );
        i
    }

    #[inline]
    pub(crate) fn address(&self, index: usize) -> Oop {
        Oop::from_address(self.base + (index as u64) * 8)
    }

    /// Word `i`. On the reservation's arm through the committed prefix, an acquire load an access
    /// (`Reservation::committed_words`, inlined): the collector's walks inside a stop and the
    /// load's — the frozen region's rule, its re-form, its outward list, the verifiers (ADR-033
    /// stage C; slice WS-FC2) — and the tests; the operations read a [`View`] (ADR-027 B.1 (ii)).
    #[inline]
    pub(crate) fn load(&self, i: usize) -> u64 {
        self.words[i].load(Ordering::Relaxed)
    }

    /// Stores `w` at word `i`; on the reservation's arm as [`Space::load`] reads.
    #[inline]
    pub(crate) fn store(&self, i: usize, w: u64) {
        self.words[i].store(w, Ordering::Relaxed);
    }

    /// Sets `bits` in word `i` by one atomic read-modify-write ([`View::or_bits`]); the heap's
    /// operations take the view instead on the reservation's arm.
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline]
    pub(crate) fn or_bits(&self, i: usize, bits: u64) {
        self.words[i].fetch_or(bits, Ordering::Relaxed);
    }

    /// Clears `bits` in word `i` ([`View::clear_bits`]).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline]
    pub(crate) fn clear_bits(&self, i: usize, bits: u64) {
        self.words[i].fetch_and(!bits, Ordering::Relaxed);
    }

    /// Carves `words` fresh words off the top below `limit` (the GC threshold, or the reservation
    /// after a collection); `None` when they do not fit. On Windows the words are committed before
    /// they are carved (ADR-024 B.6), and a commit the system refuses answers `None` before
    /// anything is carved, as a carve beyond the reservation does.
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    pub(crate) fn acquire(&self, words: usize, limit: usize) -> Option<usize> {
        let limit = limit.min(self.max_words());
        let mut start = self.bump.load(Ordering::Relaxed);
        loop {
            let end = start.checked_add(words)?;
            if end > limit || !words::commit_below(&self.words, end) {
                return None;
            }
            match self
                .bump
                .compare_exchange_weak(start, end, Ordering::AcqRel, Ordering::Relaxed)
            {
                Ok(_) => return Some(start),
                Err(seen) => start = seen,
            }
        }
    }

    /// Carves on the reservation's arm (ADR-027 B.1 (ii)): a reserved space's chunks off the
    /// reservation's own bump pointer, which commits up to the carve's end and 16 MiB beyond
    /// before its compare-and-swap (`Reservation::carve`), plain words off the space's own; `None`
    /// as above.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn acquire(&self, words: usize, limit: usize) -> Option<usize> {
        words::carve(&self.words, &self.bump, words, limit.min(self.max_words()))
    }

    /// Empties the space (the to-space before a collection).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    pub(crate) fn reset(&self) {
        self.bump.store(0, Ordering::Release);
    }

    /// Empties the space (the to-space before a collection); a reservation keeps its pages
    /// committed, so a view made before stays one of committed words (ADR-027 B.1 (ii)).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn reset(&self) {
        words::reset(&self.words, &self.bump);
    }

    /// Lowers the bump pointer to `top`, at most the words carved: a compaction's install, whose
    /// survivors lie below `top` in place (ADR-034 A.1; `crate::compact`, and the layout oracle of
    /// the test builds). The words below it stay committed on the reservation's arm, which a reset
    /// keeps.
    pub(crate) fn lower_top(&self, top: usize) {
        assert!(top <= self.top(), "a compaction never raises the top");
        self.reset();
        if top > 0 {
            self.acquire(top, usize::MAX)
                .expect("the words below the old top are carved and committed");
        }
    }

    /// Reads the shape of the object whose H0 is at `index` (inlined across crates: every slot
    /// accessor of `SharedHeap` that another crate inlines calls it; ADR-021 E.4 c). The format
    /// is the runtime's decode of a header the heap holds, `Header0::live_format` — the ASCII
    /// kind of ADR-021 E.4 b at no cost to the decode of the others —; the image loader
    /// validates every header with the exact `Header0::format` ([`shape_at`]). On the
    /// reservation's arm as [`Space::load`] reads; the operations read a [`View`]'s.
    #[inline]
    pub(crate) fn shape_at(&self, index: usize) -> Option<Shape> {
        let header = Header0::from_raw(self.words.get(index)?.load(Ordering::Relaxed));
        let format = header.live_format()?;
        let (body_offset, len) = if header.overflow_length() {
            (
                HEADER_WORDS + 1,
                usize::try_from(
                    self.words
                        .get(index + HEADER_WORDS)?
                        .load(Ordering::Relaxed),
                )
                .ok()?,
            )
        } else {
            (HEADER_WORDS, header.size() as usize)
        };
        Some(Shape {
            header,
            format,
            body_offset,
            len,
            body_words: body_words(format, len),
        })
    }
}

/// The physical shape of one object: `[H0][H1][LEN?][body…]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shape {
    pub(crate) header: Header0,
    pub(crate) format: Format,
    /// Words before the body: 2, or 3 with an overflow length word.
    pub(crate) body_offset: usize,
    /// Element count in the unit of the format.
    pub(crate) len: usize,
    /// Body words.
    pub(crate) body_words: usize,
}

impl Shape {
    /// Total words occupied by the object.
    #[inline]
    pub(crate) fn total_words(&self) -> usize {
        self.body_offset.saturating_add(self.body_words)
    }
}

/// Body words needed for `len` elements of `format`.
#[inline]
pub(crate) fn body_words(format: Format, len: usize) -> usize {
    match format {
        Format::Bytes => len.div_ceil(8),
        _ => len,
    }
}

/// Header words needed for `len` elements: 3 when the count does not fit the SIZE field.
pub(crate) fn header_words(len: usize) -> usize {
    if len > Header0::MAX_SIZE as usize {
        HEADER_WORDS + 1
    } else {
        HEADER_WORDS
    }
}

/// Reads the shape of the object whose H0 is at `index` of plain words (the image validator).
/// Returns `None` on an unassigned format value (only possible in a corrupt image, which the
/// loader rejects before relocating).
pub(crate) fn shape_at(words: &[u64], index: usize) -> Option<Shape> {
    let header = Header0::from_raw(*words.get(index)?);
    let format = header.format()?;
    let (body_offset, len) = if header.overflow_length() {
        (
            HEADER_WORDS + 1,
            usize::try_from(*words.get(index + HEADER_WORDS)?).ok()?,
        )
    } else {
        (HEADER_WORDS, header.size() as usize)
    };
    Some(Shape {
        header,
        format,
        body_offset,
        len,
        body_words: body_words(format, len),
    })
}

// The measuring build `placement` (ADR-025 H.4): `space/words.rs`, `space/placement.rs`.
#[cfg(feature = "placement")]
mod placement;
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
#[cfg(feature = "placement")]
mod words;

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;

    #[test]
    fn a_sorted_run_merges_into_a_sorted_list_wherever_its_positions_fall() {
        // Slice WS-F4.3 (ADR-020 A.5): every way of dealing the positions 0..10 to a list, a run
        // or neither (3^10 cases) merges into the sorted union — runs above, below and inside
        // the list, interleaved, empty and alone.
        for code in 0..3u32.pow(10) {
            let (mut list, mut run) = (Vec::new(), Vec::new());
            let mut c = code;
            for position in 0..10usize {
                match c % 3 {
                    0 => list.push(position),
                    1 => run.push(position),
                    _ => {}
                }
                c /= 3;
            }
            let mut union = [list.as_slice(), run.as_slice()].concat();
            union.sort_unstable();
            merge_sorted_run(&mut list, &run);
            assert_eq!(list, union, "case {code}");
        }
    }

    #[test]
    fn a_relabel_merges_a_childs_interleaved_chunks_into_its_parents_list() {
        // Slice WS-F4.3 (ADR-020 A.5, D.4): a child's chunks lie below, between and above its
        // parent's; the relabel moves them into the parent's list, which stays sorted and agrees
        // with the table, and a grandchild's relabel into the child before it is carried along.
        let (parent, child, grandchild) = (AttemptId(1), AttemptId(2), AttemptId(3));
        let labels = [
            Some(child),
            Some(parent),
            None,
            Some(grandchild),
            Some(child),
            Some(parent),
            Some(child),
            Some(grandchild),
            Some(parent),
            Some(child),
        ];
        let mut table = ChunkTable::default();
        for (k, &attempt) in labels.iter().enumerate() {
            table.push(Chunk {
                start: 10 * k,
                end: 10 * k + 10,
                top: 10 * k + 5,
                attempt,
                discarded: false,
            });
        }
        assert!(table.lists_agree());
        assert_eq!(table.label(child), &[0, 4, 6, 9]);
        assert_eq!(table.relabel(grandchild, Some(child)), 2);
        assert_eq!(table.label(child), &[0, 3, 4, 6, 7, 9]);
        assert!(table.lists_agree(), "after the grandchild's relabel");
        assert_eq!(table.relabel(child, Some(parent)), 6);
        assert_eq!(table.label(parent), &[0, 1, 3, 4, 5, 6, 7, 8, 9]);
        assert!(table.label(child).is_empty() && table.label(grandchild).is_empty());
        assert!(table.lists_agree(), "after the child's relabel");
        assert_eq!(table.relabel(parent, None), 9);
        assert!(table.lists_agree(), "after the commit");
        assert!(table.chunks.iter().all(|c| c.attempt.is_none()));
    }

    #[test]
    fn chunk_lookup_is_by_binary_search() {
        let mk = |start, top| Chunk {
            start,
            end: top + 10,
            top,
            attempt: None,
            discarded: false,
        };
        let chunks = [mk(0, 10), mk(20, 25), mk(25, 30)];
        assert_eq!(chunk_of(&chunks, 0), Some(0));
        assert_eq!(chunk_of(&chunks, 9), Some(0));
        assert_eq!(chunk_of(&chunks, 10), None, "between top and end");
        assert_eq!(chunk_of(&chunks, 19), None);
        assert_eq!(chunk_of(&chunks, 24), Some(1));
        assert_eq!(chunk_of(&chunks, 25), Some(2));
        assert_eq!(chunk_of(&chunks, 30), None);
        assert_eq!(chunk_of(&[], 3), None);
    }

    #[test]
    fn shapes_cover_bytes_and_overflow_lengths() {
        assert_eq!(
            (
                body_words(Format::Bytes, 0),
                body_words(Format::Bytes, 1),
                body_words(Format::Bytes, 17)
            ),
            (0, 1, 3)
        );
        assert_eq!(body_words(Format::Pointers, 5), 5);
        assert_eq!(
            (
                header_words(Header0::MAX_SIZE as usize),
                header_words(Header0::MAX_SIZE as usize + 1)
            ),
            (2, 3)
        );
        let class = mt_core::ClassIndex::new(3).unwrap();
        let plain = Header0::new(class, Format::Bytes, mt_core::Branch::Identity, 9).raw();
        let s = shape_at(&[plain, 0, 0, 0], 0).unwrap();
        assert_eq!(
            (s.body_offset, s.len, s.body_words, s.total_words()),
            (2, 9, 2, 4)
        );
        let big = Header0::new(class, Format::Words, mt_core::Branch::Identity, 0)
            .with_overflow_length()
            .raw();
        let s = shape_at(&[big, 0, 1 << 30], 0).unwrap();
        assert_eq!((s.body_offset, s.len, s.body_words), (3, 1 << 30, 1 << 30));
        assert_eq!(shape_at(&[0x7F << 8, 0], 0), None, "unassigned format");
        assert_eq!(shape_at(&[big, 0], 0), None, "missing length word");
        let space = Space::over(0x1000, vec![plain, 0, 0, 0]);
        assert_eq!(space.shape_at(0).map(|s| s.len), Some(9));
        assert_eq!(space.shape_at(7), None);
    }

    #[test]
    fn spaces_hand_out_chunks_below_the_limit() {
        let s = Space::new(0x1000, 16);
        assert_eq!(s.acquire(3, 8), Some(0));
        assert_eq!(s.acquire(3, 8), Some(3));
        assert_eq!(s.acquire(3, 8), None, "above the threshold");
        assert_eq!(s.acquire(10, 16), Some(6));
        assert_eq!(s.acquire(1, 64), None, "the reservation bounds everything");
        assert_eq!(s.index(s.address(5)), 5);
        assert!(s.covers(0x1000) && !s.covers(0x1000 + SPACE_STRIDE) && !s.covers(0x800));
        s.store(2, 42);
        assert_eq!(s.load(2), 42);
        s.reset();
        assert_eq!(s.top(), 0);
        assert_eq!(zeroed_words(5).len(), 5);
        // ADR-032 E.9 (the review's minor finding 9): a reservation the system refuses answers
        // `None` where `vec![0; n]` aborted — 2⁵⁸ bytes, past every address space —, and a
        // layout past `isize` too. Each answer passes through `black_box` (slice WS-K21): a
        // reservation whose words nothing reads is one the optimiser may remove with its free,
        // the allocation then taken as granted, so under `--release` `is_none()` read `false`
        // without asking the system; the heap's own reservations are kept and used.
        assert!(black_box(try_zeroed_words(1 << 55)).is_none());
        assert!(black_box(try_zeroed_words(usize::MAX / 4)).is_none());
        assert!(black_box(Space::try_new(0x1000, 1 << 55)).is_none());
        assert_eq!(black_box(try_zeroed_words(0)).map(|w| w.len()), Some(0));
    }

    /// ADR-027 B.1 (ii), ADR-026 B.1 (d) (Windows only): the carve exists twice — the space's own
    /// over its bump pointer (`carve_bump`: on Windows the loader's from-space and the switch
    /// `zeroed_semispaces`, `Words::Plain`) and the reservation's (`Reservation::carve`, a reserved
    /// semispace) —, so the same requests to a space of each kind must get the same answers: the
    /// same starts, the same refusals past the limit and past the space, the same top and the same
    /// views, before and after a reset. In the measuring build `zeroed-semispaces` both spaces take
    /// the zeroed arm.
    #[cfg(windows)]
    #[test]
    fn the_two_carves_answer_alike() {
        let n = 1 << 16;
        let (reserved, zeroed) = (Space::new(0x1000, n), Space::zeroed(0x1000, n));
        let requests = [
            (3, 8),
            (3, 8),
            (3, 8),
            (10, 16),
            (100, 64),
            (1000, usize::MAX),
            (n, usize::MAX),
            (n - 1017, n),
            (1, usize::MAX),
        ];
        let len = |space: &Space| -> usize {
            #[cfg(not(feature = "zeroed-semispaces"))]
            let len = space.view().words.len();
            #[cfg(feature = "zeroed-semispaces")]
            let len = space.top();
            len
        };
        for round in 0..2 {
            for (k, &(words, limit)) in requests.iter().enumerate() {
                let (a, b) = (reserved.acquire(words, limit), zeroed.acquire(words, limit));
                assert_eq!(
                    a, b,
                    "round {round}, request {k}: {words} words below {limit}"
                );
                assert_eq!(reserved.top(), zeroed.top(), "round {round}, request {k}");
                assert_eq!(len(&reserved), len(&zeroed));
                assert_eq!(
                    len(&reserved),
                    reserved.top(),
                    "a view ends at the bump pointer"
                );
            }
            assert_eq!(reserved.top(), n, "the requests fill both spaces");
            reserved.store(n - 1, round);
            assert_eq!(reserved.load(n - 1), round);
            reserved.reset();
            zeroed.reset();
            assert_eq!((reserved.top(), zeroed.top()), (0, 0));
            assert_eq!((len(&reserved), len(&zeroed)), (0, 0));
        }
    }

    /// ADR-024 B.6: on Windows a semispace reserves its words and commits them ahead of its
    /// carves, a step at a time; the words are reached through the committed prefix.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[test]
    fn a_semispace_commits_ahead_of_its_carves() {
        use words::COMMIT_STEP_WORDS as STEP;
        let max = crate::HeapConfig::default().max_words;
        let s = Space::new(0x1000, max);
        assert_eq!(s.max_words(), max, "the reservation bounds allocation");
        assert!(
            s.words.is_empty(),
            "nothing committed before the first carve"
        );
        assert_eq!(s.acquire(100, max), Some(0));
        assert_eq!(s.words.len(), 100 + STEP, "the carve and a step beyond");
        assert_eq!(s.load(99), 0, "committed words start zeroed");
        s.store(99, 7);
        assert_eq!(s.load(99), 7);
        assert_eq!(s.acquire(1000, max), Some(100));
        assert_eq!(
            s.words.len(),
            100 + STEP,
            "a carve inside the prefix commits nothing"
        );
        assert_eq!(s.acquire(STEP, max), Some(1100));
        assert_eq!(
            s.words.len(),
            1100 + 2 * STEP,
            "a carve past it commits a step beyond"
        );
        assert_eq!(s.load(99), 7, "a commit keeps the words");
        s.reset();
        assert_eq!(
            s.words.len(),
            1100 + 2 * STEP,
            "an emptied space stays committed"
        );
        let small = Space::new(0x1000, 1000);
        assert_eq!(small.acquire(10, usize::MAX), Some(0));
        assert_eq!(small.words.len(), 1000, "the step stops at the reservation");
        assert_eq!(small.acquire(991, usize::MAX), None, "past the reservation");
        // A copy's to-space is committed up to its bound before anything moves.
        let to = Space::new(0x1000 + SPACE_STRIDE, 1 << 20);
        to.commit_for_copy(5000);
        assert_eq!(to.words.len(), 5000);
        to.commit_for_copy(usize::MAX);
        assert_eq!(to.words.len(), 1 << 20, "at most the reservation");
        let plain = Space::over(0x1000, vec![0; 16]);
        assert_eq!((plain.max_words(), plain.words.len()), (16, 16));
        assert!(Space::new(0x1000, 0).words.is_empty());
    }

    /// ADR-027 B.1 (ii), ADR-026 B.1 (c), (d): a view of a semispace's words covers what was
    /// carved when it was made — the reservation lends the words below its bump pointer, all
    /// committed. A fresh chunk lies within a view made after its carve; a view made before a carve
    /// does not cover the chunk — why the allocator views after its carve and the copy views its
    /// to-space again after each (`Job::cover` per copying thread, ADR-032 F item 4; the oracle's
    /// `Copier::open`). The words stored through an earlier view are a later one's.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[test]
    fn a_borrow_covers_what_was_committed_when_it_was_made() {
        use words::COMMIT_STEP_WORDS as STEP;
        let s = Space::new(0x1000, 4 * STEP);
        let before = s.view();
        assert!(
            before.words.is_empty(),
            "nothing carved before the first carve"
        );
        let first = s.acquire(100, usize::MAX).unwrap();
        assert!(
            before.words.get(first).is_none(),
            "a view made before a carve does not cover its chunk"
        );
        let after = s.view();
        assert!(
            after.words.len() >= first + 100,
            "a fresh chunk lies within a view made after its carve"
        );
        after.store(first + 99, 7);
        let second = s.acquire(STEP + 1, usize::MAX).unwrap();
        assert!(
            after.words.get(second + STEP).is_none(),
            "a carve past the committed prefix passes the earlier view"
        );
        let again = s.view();
        assert!(
            again.words.len() > second + STEP,
            "and lies within the next one"
        );
        again.store(second + STEP, 9);
        assert_eq!(again.load(first + 99), 7);
        assert_eq!(after.load(first + 99), 7);
        assert_eq!(s.load(second + STEP), 9);
        assert_eq!(
            again.shape_at(again.words.len()),
            None,
            "no shape past the view"
        );
        assert_eq!(
            again.shape_at(first).map(|shape| shape.total_words()),
            Some(HEADER_WORDS),
            "a zeroed header word reads as an empty object, within the view"
        );
        assert_eq!(again.index(again.address(second)), second);
        assert!(again.covers(0x1000) && !again.covers(0x800));
    }

    /// ADR-024 B.6: a commit the system refuses answers `None` before anything is carved, as a
    /// carve beyond the reservation does, and a refused step leaves the carve its own words.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[test]
    fn a_refused_commit_carves_nothing() {
        let s = Space {
            words: words::reserve_with_commit_limit(1 << 20, 5000).unwrap(),
            base: 0x1000,
            bump: AtomicUsize::new(0),
        };
        assert_eq!(s.max_words(), 1 << 20);
        assert_eq!(s.acquire(1000, usize::MAX), Some(0));
        assert_eq!(
            s.words.len(),
            1000,
            "the step refused, the carve's words committed"
        );
        assert_eq!(s.acquire(4000, usize::MAX), Some(1000));
        assert_eq!(s.words.len(), 5000);
        assert_eq!(s.acquire(1, usize::MAX), None, "the commit refused");
        assert_eq!((s.top(), s.words.len()), (5000, 5000), "nothing carved");
        assert_eq!(
            words::commit(&s.words, 6000),
            Err(1000),
            "the words asked of the system, for the out-of-memory report"
        );
    }
}
