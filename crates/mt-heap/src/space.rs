//! Semispaces, allocation chunks and the physical object layout.
//!
//! Since M2 slice 2 (ADR-011 A.2 step 1) a space is a fixed reservation of `max_words`
//! [`AtomicU64`] words at a virtual base: the words never move, so N workers may read and write
//! them through `&Space` while the collector is the only writer during a world stop. `Relaxed`
//! loads and stores compile to plain loads and stores (the spike `spikes/multi-worker-heap`
//! measured them), and the acquire/release edges of the handshake (`crate::handshake`) are the
//! only fences the protocol needs. The reservation is zeroed through the allocator, so the
//! operating system commits pages lazily; the GC threshold (`SharedHeap::capacity_words`) is a
//! separate word that grows after collections. On Windows, whose process heap commits a large
//! allocation when it makes it, the words are reserved address space committed ahead of use
//! instead (ADR-024 B.6; `Words`): `Space::acquire` commits before it carves, and a copy commits
//! its to-space before anything moves (`Space::commit_for_copy`). The measuring feature
//! `zeroed-semispaces` (ADR-025 V4, slice WS-P3.1; never shipped) gives Windows the zeroed
//! allocation of macOS and Linux instead, so that the platform study prices the committed prefix
//! read at every word access: for `manytalk` runs only, since one process bears the 4 GiB the
//! process heap then commits for its two semispaces at once (ADR-024 Context item 7), where a
//! `cargo test` binary holding a heap on every thread could exhaust the commit limit.

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use mt_core::{AttemptId, Format, Header0, Oop};

use crate::ids::MixHasher;

/// Words of the two header words.
pub const HEADER_WORDS: usize = 2;
/// Distance between the virtual bases of the two semispaces; a space never grows past it.
pub const SPACE_STRIDE: u64 = 1 << 36;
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
/// **Order.** No reader needs a list's order — the ownership test scans a record's ranges
/// (`mt_process::attempt::ChunkRanges`), a discard and a relabel visit each position once, and a
/// collection rebuilds the lists from the table — but sorted lists keep a label's ranges in
/// address order, as the scan answered them, at no cost beyond the relabel's merge
/// ([`ChunkTable::relabel`], slice WS-F4.3): a push appends the highest position, and a relabel
/// merges the child's run into the parent's list.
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

/// A zeroed reservation of `n` words as atomics. `vec![0u64; n]` goes through the allocator's
/// zeroed path, so the operating system backs the pages lazily; the words are then reinterpreted
/// as atomics, which share the integer's layout.
pub(crate) fn zeroed_words(n: usize) -> Box<[AtomicU64]> {
    let words: Box<[u64]> = vec![0u64; n].into_boxed_slice();
    let len = words.len();
    let raw: *mut u64 = Box::into_raw(words).cast::<u64>();
    // SAFETY: `AtomicU64` has the same size and alignment as `u64` (the standard library
    // documents the identical in-memory representation), `raw` came from a `Box<[u64]>` of
    // `len` elements allocated by the global allocator, and the box is reconstructed exactly
    // once with the same length, so ownership and deallocation stay with one `Box`.
    unsafe {
        Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            raw.cast::<AtomicU64>(),
            len,
        ))
    }
}

pub(crate) use words::Words;

/// A space's words off Windows (ADR-024 B.6), and in `zeroed-semispaces` (V4): `zeroed_words`'.
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
#[cfg(not(feature = "placement"))]
mod words {
    use std::sync::atomic::AtomicU64;

    /// A zeroed allocation, which the operating system maps lazily: pages are committed as they
    /// are touched.
    pub(crate) type Words = Box<[AtomicU64]>;

    /// `n` words reserved.
    pub(super) fn reserve(n: usize) -> Words {
        super::zeroed_words(n)
    }

    /// `n` words for the switch `HeapConfig::zeroed_semispaces` (ADR-027 B.2, D62) in the
    /// measuring build `zeroed-semispaces` on Windows: the zeroed allocation [`reserve`] makes.
    #[cfg(windows)]
    pub(super) fn zeroed(n: usize) -> Words {
        reserve(n)
    }

    /// Words allocated already (the loader's from-space).
    pub(super) fn plain(words: Box<[AtomicU64]>) -> Words {
        words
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
    use std::alloc::{Layout, handle_alloc_error};
    use std::sync::atomic::AtomicU64;

    use mt_platform::Reservation;

    /// Words committed beyond a carve's end when the carve passes the committed part: 16 MiB, so
    /// that a system call commits 16 MiB of carves at a time.
    pub(crate) const COMMIT_STEP_WORDS: usize = (16 << 20) / 8;

    /// A semispace's reservation, committed ahead of its carves (`Space::acquire`), or the words
    /// the loader allocated already (`Space::over`). Either dereferences to the `[AtomicU64]`
    /// slice every access path indexes: a reservation's committed prefix, so that no word is
    /// reachable before its page is committed.
    pub(crate) enum Words {
        Reserved {
            reservation: Reservation,
            /// Words past which a commit is refused as the system refuses one at its commit
            /// limit: the reservation's words, fewer in the tests of a refused commit.
            commit_limit: usize,
        },
        Plain(Box<[AtomicU64]>),
    }

    impl std::ops::Deref for Words {
        type Target = [AtomicU64];

        #[inline]
        fn deref(&self) -> &[AtomicU64] {
            match self {
                Words::Reserved { reservation, .. } => reservation.committed_words(),
                Words::Plain(words) => words,
            }
        }
    }

    /// The layout of `n` words, for the process's out-of-memory report.
    pub(crate) fn layout(n: usize) -> Layout {
        Layout::array::<u64>(n).unwrap_or_else(|_| Layout::new::<u64>())
    }

    /// `n` words reserved, none committed. No address space left for them is the process's
    /// out-of-memory report, as a zeroed allocation's failure is.
    pub(super) fn reserve(n: usize) -> Words {
        reserve_with_commit_limit(n, n)
    }

    /// `n` words reserved whose commits past `commit_limit` words are refused.
    pub(super) fn reserve_with_commit_limit(n: usize, commit_limit: usize) -> Words {
        if n == 0 {
            return Words::Plain(Box::new([]));
        }
        match n.checked_mul(8).map(Reservation::new) {
            Some(Ok(reservation)) => Words::Reserved {
                reservation,
                commit_limit,
            },
            _ => handle_alloc_error(layout(n)),
        }
    }

    /// `n` words for the switch `HeapConfig::zeroed_semispaces` (ADR-027 B.2, the owner's
    /// decision D62): a zeroed allocation, which the process heap commits when it makes it, in the
    /// arm the loader's from-space takes — no commit ahead of a carve, the whole charge at once.
    pub(super) fn zeroed(n: usize) -> Words {
        Words::Plain(super::zeroed_words(n))
    }

    /// Words allocated already (the loader's from-space).
    pub(super) fn plain(words: Box<[AtomicU64]>) -> Words {
        Words::Plain(words)
    }

    /// Words reserved.
    #[inline]
    pub(super) fn reserved(words: &Words) -> usize {
        match words {
            Words::Reserved { reservation, .. } => reservation.len() / 8,
            Words::Plain(words) => words.len(),
        }
    }

    /// Commits the words below `end` ahead of a carve, and [`COMMIT_STEP_WORDS`] beyond within
    /// the reservation; false when the system refuses even the words below `end`.
    #[inline]
    pub(super) fn commit_below(words: &Words, end: usize) -> bool {
        end <= words.len() || commit(words, end, COMMIT_STEP_WORDS).is_ok()
    }

    /// Commits the words below `end` and up to `step` words beyond, within the reservation, unless
    /// they are committed; when the system refuses the step, the words below `end` alone. Answers
    /// the words asked of the system when it refuses those too.
    #[cold]
    pub(super) fn commit(words: &Words, end: usize, step: usize) -> Result<(), usize> {
        let Words::Reserved {
            reservation,
            commit_limit,
        } = words
        else {
            return Ok(());
        };
        let committed = reservation.committed() / 8;
        if end <= committed {
            return Ok(());
        }
        let commit_to = |to: usize| {
            if to > *commit_limit {
                return Err(to - committed);
            }
            reservation.commit_to(to * 8).map_err(|_| to - committed)
        };
        let stepped = end.saturating_add(step).min(reserved(words));
        commit_to(stepped).or_else(|refused| {
            if stepped > end {
                commit_to(end)
            } else {
                Err(refused)
            }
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
    pub(crate) fn new(base: u64, max_words: usize) -> Space {
        assert!(
            base != 0 && base & 7 == 0,
            "a space base is a non-zero multiple of 8"
        );
        Space {
            words: words::reserve(max_words),
            base,
            bump: AtomicUsize::new(0),
        }
    }

    /// A space whose words are a zeroed allocation: the switch `HeapConfig::zeroed_semispaces`
    /// (ADR-027 B.2, the owner's decision D62; Windows only). The process heap commits the
    /// allocation when it makes it, the arm the loader's from-space takes, whose carves commit
    /// nothing ahead.
    #[cfg(windows)]
    pub(crate) fn zeroed(base: u64, max_words: usize) -> Space {
        assert!(
            base != 0 && base & 7 == 0,
            "a space base is a non-zero multiple of 8"
        );
        Space {
            words: words::zeroed(max_words),
            base,
            bump: AtomicUsize::new(0),
        }
    }

    /// A space over words that already hold objects (the loader's from-space).
    pub(crate) fn over(base: u64, words: Vec<u64>) -> Space {
        assert!(base != 0 && base & 7 == 0);
        let used = words.len();
        let boxed: Box<[u64]> = words.into_boxed_slice();
        let len = boxed.len();
        let raw: *mut u64 = Box::into_raw(boxed).cast::<u64>();
        // SAFETY: as in `zeroed_words`: same layout, same allocation, reconstructed once.
        let words = unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                raw.cast::<AtomicU64>(),
                len,
            ))
        };
        Space {
            words: words::plain(words),
            base,
            bump: AtomicUsize::new(used),
        }
    }

    /// Words reserved (the bound of allocation).
    pub(crate) fn max_words(&self) -> usize {
        words::reserved(&self.words)
    }

    /// Commits the words below `end` (at most the reservation) before a copy carves its chunks off
    /// this space, its to-space (ADR-024 B.6): a refusal is the process's out-of-memory report,
    /// `std::alloc::handle_alloc_error` with the bytes asked of the system, before anything moves;
    /// a carve past `end` still commits on demand ([`Space::acquire`]).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn commit_for_copy(&self, end: usize) {
        let end = end.min(self.max_words());
        if let Err(asked) = words::commit(&self.words, end, 0) {
            std::alloc::handle_alloc_error(words::layout(asked));
        }
    }

    /// Words handed out to chunks so far.
    #[inline]
    pub(crate) fn top(&self) -> usize {
        self.bump.load(Ordering::Relaxed)
    }

    /// Whether `addr` lies in this space's address range.
    #[inline]
    pub(crate) fn covers(&self, addr: u64) -> bool {
        addr >= self.base && addr - self.base < SPACE_STRIDE
    }

    /// Word index of a reference into this space.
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

    #[inline]
    pub(crate) fn load(&self, i: usize) -> u64 {
        self.words[i].load(Ordering::Relaxed)
    }

    #[inline]
    pub(crate) fn store(&self, i: usize, w: u64) {
        self.words[i].store(w, Ordering::Relaxed);
    }

    /// Carves `words` fresh words off the top below `limit` (the GC threshold, or the reservation
    /// after a collection); `None` when they do not fit. On Windows the words are committed before
    /// they are carved (ADR-024 B.6), and a commit the system refuses answers `None` before
    /// anything is carved, as a carve beyond the reservation does.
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

    /// Empties the space (the to-space before a collection).
    pub(crate) fn reset(&self) {
        self.bump.store(0, Ordering::Release);
    }

    /// Reads the shape of the object whose H0 is at `index` (inlined across crates: every slot
    /// accessor of `SharedHeap` that another crate inlines calls it; ADR-021 E.4 c). The format
    /// is the runtime's decode of a header the heap holds, `Header0::live_format` — the ASCII
    /// kind of ADR-021 E.4 b at no cost to the decode of the others —; the image loader
    /// validates every header with the exact `Header0::format` ([`shape_at`]).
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

    /// ADR-024 B.6: a commit the system refuses answers `None` before anything is carved, as a
    /// carve beyond the reservation does, and a refused step leaves the carve its own words.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[test]
    fn a_refused_commit_carves_nothing() {
        let s = Space {
            words: words::reserve_with_commit_limit(1 << 20, 5000),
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
            words::commit(&s.words, 6000, 0),
            Err(1000),
            "the words asked of the system, for the out-of-memory report"
        );
    }
}
