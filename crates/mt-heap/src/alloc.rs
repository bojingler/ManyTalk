//! Per-worker allocation (bump allocation in a thread-local chunk, TLAB style) and per-attempt
//! allocation chunks (ADR-006 hook 11), over the shared heap of ADR-011 A.2 step 3.
//!
//! **Labels** (ADR-020 A.5; slice M6.0, none of it observable by M5): every attempt label keeps
//! the list of its chunks beside the chunk table (`space::ChunkTable`), so that
//! [`Heap::commit_attempt`], [`Heap::discard_attempt`] and [`Heap::attempt_chunk_ranges`] walk the
//! label's own chunks rather than the whole table; a relabel advances the calling worker's
//! [`AttemptStamp`], so a record whose label received chunks reads its ranges again; a closed
//! child's label opens with [`Heap::begin_nested_attempt`], whose first chunk has
//! [`crate::NESTED_CHUNK_WORDS`] words; and debug builds assert that a label is open on one
//! worker at a time, which the map of open labels and its [`AttemptError::StillOpen`] guards
//! assume.
//!
//! **A label's TLAB across its detach** (ADR-019 B.8 as amended by slice WS-J3a): a worker keeps
//! the allocation frames of the last [`DETACHED_TLABS`] live labels it detached, and a label
//! attached again on that worker before a collection continues in the chunk it left, its next
//! chunk's size doubling on, instead of opening a fresh first chunk at every quantum; a label
//! committed or discarded gives its kept frame up. So an attempt holds few chunks, and its record
//! few ranges (`mt_process::attempt::ChunkRanges`), while at most three other live labels are
//! detached on its worker between two of its runs — any number of short attempts committed or
//! discarded in between included. Beyond that the oldest kept frame falls out, and its label, as
//! one that runs on another worker or after a collection, opens a fresh chunk at its next attach,
//! the rest of the chunk it left unused: as every attach did before the slice.
//!
//! The fast path of [`Heap::alloc_with`] is a compare against the TLAB end, two header stores and
//! the fill: no atomic beyond the plain stores into the reserved words. The slow path takes a
//! fresh chunk off the active space's bump pointer (one `fetch_add`-style CAS per chunk) and
//! records it in the shared chunk table; when the space is above the GC threshold the worker
//! leads a collection — or, when another requester already leads, parks like every other worker
//! and retries afterwards (`crate::handshake`).

use std::sync::atomic::Ordering;

use mt_core::{
    AllocationClass, AttemptId, Branch, ClassIndex, Format, Header0, Header1, Oop, Tag, WorkerId,
};

use crate::gc::Cause;
use crate::gc::Visit;
use crate::handshake::RoundKind;
use crate::ids::{IdExhausted, IdGenerator, mix64};
use crate::space::{
    ATTEMPT_CHUNK_WORDS, CHUNK_WORDS, Chunk, ChunkTable, HEADER_WORDS, LEVEL0_CHUNK_WORDS,
    MEMBER_CHUNK_WORDS, NESTED_CHUNK_WORDS, body_words, chunk_words_for, header_words,
    room_chunk_words,
};
use crate::{Heap, Held, Reached, Roots};

/// Largest element count a single allocation may request.
pub const MAX_LEN: usize = 1 << 40;

/// What to allocate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocRequest {
    /// Class index written into H0.
    pub class: ClassIndex,
    /// Object format.
    pub format: Format,
    /// Identity or value branch (§1).
    pub branch: Branch,
    /// Ownership tag written into H1 (the allocating context's subdivision, ADR-002).
    pub tag: Tag,
    /// Element count in the unit of the format.
    pub len: usize,
    /// Resource class of the allocation (§27.6).
    pub alloc_class: AllocationClass,
    /// Whether the runtime creates the object for the execution itself rather than the program
    /// (a closure, an exception, a completed value; ADR-018 C.2, A9.1): the heap ignores it; the
    /// interpreter never charges such an allocation to an allocation lease's quota.
    pub runtime: bool,
    /// Whether the object must outlive the attempt the worker allocates for (ADR-019 C.6): it is
    /// allocated in the worker's committed frame — the bottom of its attempt stack, a chunk
    /// labelled with no attempt — so neither a discard nor a commit of the open attempt touches
    /// it. What the runtime allocates inside an attempt for later than it: an interned Symbol,
    /// the `Context` of a frame older than the attempt (C.3), the reserved `TransactionFailure`
    /// (L.7), the export's description and the reconstruction (L.3–L.4). Outside an attempt the
    /// committed frame is the current one and the flag changes nothing.
    pub outside_attempt: bool,
}

impl AllocRequest {
    /// An identity object of `format` with `len` elements, runtime tag, application class.
    pub fn new(class: ClassIndex, format: Format, len: usize) -> AllocRequest {
        AllocRequest {
            class,
            format,
            branch: Branch::Identity,
            tag: Tag::RUNTIME,
            len,
            alloc_class: AllocationClass::Application,
            runtime: false,
            outside_attempt: false,
        }
    }

    /// A pointer object with `len` oop slots.
    pub fn pointers(class: ClassIndex, len: usize) -> AllocRequest {
        AllocRequest::new(class, Format::Pointers, len)
    }

    /// A byte object with `len` bytes.
    pub fn bytes(class: ClassIndex, len: usize) -> AllocRequest {
        AllocRequest::new(class, Format::Bytes, len)
    }

    /// A word object with `len` 64-bit words.
    pub fn words(class: ClassIndex, len: usize) -> AllocRequest {
        AllocRequest::new(class, Format::Words, len)
    }

    /// Same request in the given branch.
    pub fn in_branch(self, branch: Branch) -> AllocRequest {
        AllocRequest { branch, ..self }
    }

    /// Same request with the given ownership tag.
    pub fn with_tag(self, tag: Tag) -> AllocRequest {
        AllocRequest { tag, ..self }
    }

    /// Same request in the given allocation class.
    pub fn in_class(self, alloc_class: AllocationClass) -> AllocRequest {
        AllocRequest {
            alloc_class,
            ..self
        }
    }

    /// Same request for an object the runtime creates for the execution itself (see
    /// [`AllocRequest::runtime`]).
    pub fn for_runtime(self) -> AllocRequest {
        AllocRequest {
            runtime: true,
            ..self
        }
    }

    /// Same request in the worker's committed frame, outside any open attempt (see
    /// [`AllocRequest::outside_attempt`]; ADR-019 C.6).
    pub fn outside_attempt(self) -> AllocRequest {
        AllocRequest {
            outside_attempt: true,
            ..self
        }
    }
}

/// Why an allocation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocError {
    /// Even after a collection the request does not fit the reserved semispace, or the heap limit
    /// when there is one (ADR-031 J.2).
    OutOfMemory {
        /// Words the request needed, headers included.
        requested_words: usize,
        /// Capacity (the GC threshold) of the semispace at the time.
        capacity_words: usize,
    },
    /// The element count exceeds [`MAX_LEN`].
    LengthTooLarge(usize),
    /// [`Allocator::instantiate`] met an undefined class index.
    NoSuchClass(ClassIndex),
    /// The request would take the run past the limit on what it may allocate
    /// ([`Heap::limit_allocation`]). Nothing was allocated, and no collection was led for it.
    RunLimit,
    /// The failure requested through `Heap::inject_allocation_failure`.
    InjectedFault(AllocationClass),
}

impl AllocError {
    /// Whether the request is refused for its size: there is no room for it, or no object may be as long.
    /// Both are a resource failure of the program that asked (D199), and no fault of the runtime.
    pub fn is_for_want_of_room(&self) -> bool {
        matches!(
            self,
            AllocError::OutOfMemory { .. } | AllocError::LengthTooLarge(_)
        )
    }
}

impl std::fmt::Display for AllocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AllocError::OutOfMemory {
                requested_words,
                capacity_words,
            } => write!(
                f,
                "out of memory: {requested_words} words requested, semispace capacity {capacity_words} words"
            ),
            AllocError::LengthTooLarge(n) => {
                write!(f, "element count {n} exceeds the allocation limit")
            }
            AllocError::NoSuchClass(c) => write!(f, "class index {} is not defined", c.get()),
            AllocError::RunLimit => f.write_str("the run has allocated all that its limit allows"),
            AllocError::InjectedFault(c) => write!(f, "injected allocation failure ({c:?})"),
        }
    }
}

impl std::error::Error for AllocError {}

/// Allocation counts and words per [`AllocationClass`], indexed by [`AllocationClass::index`].
/// Kept per worker (the spike: no shared per-allocation counter on the production path).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocStats {
    /// Successful allocations per class.
    pub count: [u64; 4],
    /// Words allocated per class, headers included.
    pub words: [u64; 4],
}

/// Attempt bookkeeping failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttemptError {
    /// `end_attempt` named an attempt that is not the worker's current one.
    NotCurrent(WorkerId),
    /// `commit_attempt`/`discard_attempt` named an attempt still current on this worker; the
    /// affected execution has not parked (§29).
    StillOpen(WorkerId),
}

impl std::fmt::Display for AttemptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttemptError::NotCurrent(w) => {
                write!(f, "the attempt is not current on worker {}", w.0)
            }
            AttemptError::StillOpen(w) => write!(f, "the attempt is still open on worker {}", w.0),
        }
    }
}

impl std::error::Error for AttemptError {}

/// One level of a worker's attempt stack: the chunk it bump-allocates in (its TLAB).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) attempt: Option<AttemptId>,
    /// Index of the chunk in the shared table, while one is open.
    chunk: Option<usize>,
    /// Private bump pointer and end of the current chunk.
    top: usize,
    end: usize,
    next_chunk_words: usize,
}

impl Frame {
    fn fresh(attempt: Option<AttemptId>, next_chunk_words: usize) -> Frame {
        Frame {
            attempt,
            chunk: None,
            top: 0,
            end: 0,
            next_chunk_words,
        }
    }
}

/// How many detached labels' allocation frames a worker keeps (ADR-019 B.8 as amended by slice
/// WS-J3a; [`WorkerState::detached`]): an attempt's label and up to three open `atomicNested:`
/// layers' labels, which a run's end detaches together and the process's next run attaches again;
/// or four attempts taking turns on the worker. A fifth live label detached there pushes the
/// oldest kept frame out.
pub(crate) const DETACHED_TLABS: usize = 4;

/// A label's allocation frame as its detach left it (slice WS-J3a), and the collection count its
/// chunk was opened under.
#[derive(Clone, Copy, Debug)]
struct Detached {
    frame: Frame,
    collections: u64,
}

/// Per-worker state: identity-hash stream, ID block and attempt stack (bottom = committed).
pub(crate) struct WorkerState {
    hash_state: u64,
    block_next: u64,
    block_end: u64,
    pub(crate) frames: Vec<Frame>,
    /// How many times this worker changed what an attempt's chunks are: a chunk opened for an
    /// attempt's frame, an attempt attached or detached ([`Heap::attempt_stamp`], ADR-019 C.2).
    attempt_changes: u64,
    /// The allocation frames of the labels this worker detached last, most recent first (ADR-019
    /// B.8 as amended by slice WS-J3a): [`Heap::end_attempt`] keeps a frame that holds a chunk,
    /// and the label's next attach on this worker resumes it ([`Heap::resume_tlab`]). A fixed
    /// array, so the detach stays allocation-free; emptied with the TLABs after a collection; a
    /// label's entry dropped at its commit or discard on this worker
    /// ([`WorkerState::drop_detached`]), or at this worker's next detach when the label finished
    /// elsewhere ([`WorkerState::drop_finished`]).
    detached: [Option<Detached>; DETACHED_TLABS],
}

/// When the chunks of the attempts a worker allocates for last changed (ADR-019 C.2, B.8): the
/// worker, the heap's collection count — a collection moves every chunk — and the worker's own
/// count of chunks opened for an attempt and of attaches and detaches. An attempt's record keeps
/// its chunks' address ranges with the stamp it read them under (`mt_process::attempt::
/// ChunkRanges`) and reads them again only once the stamp of the worker it runs on differs: after
/// a collection, a new chunk or a migration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AttemptStamp {
    /// The worker whose handle answered the stamp.
    pub worker: WorkerId,
    /// The heap's collections so far.
    pub collections: u64,
    /// The worker's changes to attempt chunks so far.
    pub changes: u64,
}

impl WorkerState {
    pub(crate) fn new(seed: u64) -> WorkerState {
        WorkerState::restore(mix64(seed) | 1)
    }

    pub(crate) fn restore(hash_state: u64) -> WorkerState {
        WorkerState {
            hash_state,
            block_next: 0,
            block_end: 0,
            frames: vec![Frame::fresh(None, usize::MAX)],
            attempt_changes: 0,
            detached: [None; DETACHED_TLABS],
        }
    }

    pub(crate) fn hash_state(&self) -> u64 {
        self.hash_state
    }

    /// xorshift64* step; depends on the stream state only, never on an address (§2.2).
    pub(crate) fn next_hash(&mut self) -> u32 {
        let mut x = self.hash_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.hash_state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    /// The next counter value of this worker's block, taking a new block when needed.
    pub(crate) fn next_counter(&mut self, generator: &mut IdGenerator) -> Result<u64, IdExhausted> {
        if self.block_next == self.block_end {
            (self.block_next, self.block_end) = generator.take_block()?;
        }
        self.block_next += 1;
        Ok(self.block_next - 1)
    }

    /// Every TLAB is gone (after a collection): the next allocation opens a fresh chunk, and no
    /// detached label's frame is resumed.
    pub(crate) fn forget_chunks(&mut self) {
        for f in &mut self.frames {
            f.chunk = None;
            f.top = 0;
            f.end = 0;
        }
        self.detached = [None; DETACHED_TLABS];
    }

    /// Keeps `frame`, just detached, as the most recent of [`WorkerState::detached`], in a free
    /// entry if there is one; else the oldest kept falls out. Allocation-free.
    fn keep_detached(&mut self, frame: Frame, collections: u64) {
        let free = self
            .detached
            .iter()
            .position(Option::is_none)
            .unwrap_or(DETACHED_TLABS - 1);
        self.detached[..=free].rotate_right(1);
        self.detached[0] = Some(Detached { frame, collections });
    }

    /// Drops the frame kept for `label`, committed or discarded: a finished label is never
    /// attached again, and its entry would push a live label's out (the review of slice WS-J3a).
    /// Allocation-free (a rollback discards inside a `NoAllocZone`, ADR-019 B.7).
    fn drop_detached(&mut self, label: AttemptId) {
        let _ = self.take_detached(label);
    }

    /// Drops every kept frame whose chunk `table` no longer shows labelled with the frame's
    /// label and undiscarded — a label committed or discarded on another worker, whose own
    /// [`WorkerState::drop_detached`] could not reach this worker's entries. Read under the table's
    /// lock, which the detach holds. Allocation-free.
    fn drop_finished(&mut self, table: &ChunkTable) {
        for entry in &mut self.detached {
            let live = entry.is_some_and(|d| {
                d.frame
                    .chunk
                    .and_then(|ci| table.chunks.get(ci))
                    .is_some_and(|c| c.attempt == d.frame.attempt && !c.discarded)
            });
            if !live {
                *entry = None;
            }
        }
    }

    /// Takes the frame kept for `label`, if any.
    fn take_detached(&mut self, label: AttemptId) -> Option<Detached> {
        let k = self
            .detached
            .iter()
            .position(|d| d.is_some_and(|d| d.frame.attempt == Some(label)))?;
        let kept = self.detached[k].take();
        self.detached[k..].rotate_left(1);
        kept
    }

    pub(crate) fn current(&self) -> &Frame {
        self.frames.last().expect("the base frame always exists")
    }
}

/// Several root holders traced as one (what a worker lends at a safepoint).
pub(crate) struct Several<'a, 'b>(pub(crate) &'a mut [&'b mut dyn Roots]);

impl Roots for Several<'_, '_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visit, visitor);
        }
    }

    fn held(&mut self, see: &mut dyn FnMut(Held)) {
        self.0.iter_mut().for_each(|r| r.held(see));
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
        self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
    }
}

// ADR-029 A.2 (`level0-bound`; slice WS-P7.1): the census's allocation mark.
#[cfg(feature = "level0-bound")]
impl Heap {
    /// The census's allocation mark (ADR-029 A.2): the word index below which every object this
    /// worker has allocated so far lies — the current frame's bump pointer —, or, with an open
    /// attempt, the lowest bump pointer of the worker's allocation frames (an allocation outside
    /// the attempt goes to the committed frame, below the attempt's chunk, and an object allocated
    /// there must not read older than an activation entered in the attempt). Under a frame with
    /// no chunk, or a collection that took the TLAB away, the active space's bump pointer, where
    /// the next chunk will open. An older object can read fresh only by this over-admission: never
    /// the reverse, which keeps the census a ceiling.
    pub fn level0_bound_mark(&self) -> usize {
        if self.collections_seen != self.shared.collections() {
            return self.shared.active_space().top();
        }
        self.state
            .frames
            .iter()
            .filter(|f| f.chunk.is_some())
            .map(|f| f.top)
            .min()
            .unwrap_or_else(|| self.shared.active_space().top())
    }

    /// The word index of the object `oop` in the active space (ADR-029 A.2).
    pub fn level0_bound_index(&self, oop: Oop) -> usize {
        self.shared.index(oop)
    }
}

/// The M1 allocation handle, kept as a thin view over the worker's [`Heap`] handle: bump
/// allocation with the roots it was given traced by any collection it leads.
pub struct Allocator<'h> {
    heap: &'h mut Heap,
    roots: &'h mut [&'h mut dyn Roots],
}

impl Heap {
    /// An allocation handle whose collections trace `roots`. `worker` must be this handle's
    /// worker (one handle per worker since M2 slice 2; the argument is kept for the M1 callers).
    pub fn allocator<'h>(
        &'h mut self,
        worker: WorkerId,
        roots: &'h mut [&'h mut dyn Roots],
    ) -> Allocator<'h> {
        debug_assert_eq!(
            worker, self.worker,
            "a heap handle allocates for its own worker"
        );
        Allocator { heap: self, roots }
    }

    /// One allocation with a single root holder (`worker` as in [`Heap::allocator`]).
    pub fn alloc(
        &mut self,
        worker: WorkerId,
        roots: &mut dyn Roots,
        request: AllocRequest,
    ) -> Result<Oop, AllocError> {
        debug_assert_eq!(
            worker, self.worker,
            "a heap handle allocates for its own worker"
        );
        self.alloc_with(&mut [roots], request)
    }

    /// Ordinary chunk size for the active space (see [`chunk_words_for`]): since slice WS-R1P.1
    /// from the logical threshold, the live words and the budget above them, not the index the
    /// copy's chunk tails move (ADR-032 C.3), so a TLAB's size is the same at any copy thread count.
    ///
    /// Since slice WS-LS0 (ADR-032 E.11.7's F2 and F3 (c)) bounded by the room as well
    /// ([`room_chunk_words`]): a quarter of the budget the last collection left between the
    /// workers, so that under a fixed heap or a ceiling near the live words the first refills of a
    /// few workers no longer take the whole room while the others' chunks are dropped nearly empty
    /// at the next collection. One worker's chunk is bounded only under `--low-latency`, where it
    /// would starve the domains' carves of space 3; alone it takes the room's last words as before
    /// (`reserve`'s `min(room)`). Answers the size and whether the bound took it below today's
    /// size, where a request above half of it gets a chunk of its own ([`Heap::reserve`]).
    fn chunk_words(&self) -> (usize, bool) {
        let workers = self.shared.worker_count() as usize;
        let capacity = self.shared.capacity_words();
        let today = chunk_words_for(capacity, self.shared.config.max_words, workers);
        if workers <= 1 && !self.shared.low_latency() {
            return (today, false);
        }
        let budget = capacity.saturating_sub(self.shared.live.load(Ordering::Acquire));
        let bounded = room_chunk_words(today, budget, workers);
        (bounded, bounded < today)
    }

    /// Writes the private top of every open chunk of this worker into the shared chunk table,
    /// so that the table is exact at a safepoint (the collector and `attempt_of` read it). A
    /// worker with one allocation frame whose chunk and top are what it published last skips
    /// the table's lock: an idle worker publishes at every wait, and the table is shared by
    /// every worker (ADR-011 A.2, M2 exit measurements).
    pub(crate) fn publish_tlab(&self) {
        let signature = match self.state.frames.as_slice() {
            [only] => Some((
                self.collections_seen,
                only.chunk.unwrap_or(usize::MAX),
                only.top,
            )),
            _ => None,
        };
        if signature.is_some() && signature == self.published.get() {
            return;
        }
        let mut table = mt_core::sync::lock(&self.shared.chunks);
        for f in &self.state.frames {
            if let Some(ci) = f.chunk
                && let Some(c) = table.chunks.get_mut(ci)
            {
                c.top = f.top;
            }
        }
        self.published.set(signature);
    }

    /// The index of the allocation frame a request draws from: the current one, or the committed
    /// base frame for a request [`AllocRequest::outside_attempt`] (ADR-019 C.6). Without an open
    /// attempt both are frame 0.
    #[inline]
    fn frame_for(&self, outside_attempt: bool) -> usize {
        if outside_attempt {
            0
        } else {
            self.state.frames.len() - 1
        }
    }

    /// If `oop`, of `words` words, is the last object in the chunk that the running process allocates from: the word
    /// behind it, and the end of the chunk ([`Heap::note_in`](crate::Stretches)).
    #[inline]
    pub(crate) fn chunk_ending_with(&self, oop: Oop, words: usize) -> Option<(usize, usize)> {
        let frame = self.state.current();
        let last = frame.chunk.is_some()
            && frame.top >= words
            && self.shared.active_space().address(frame.top - words) == oop;
        last.then_some((frame.top, frame.end))
    }

    /// Opens a chunk of `words` words below `limit` for frame `fi`; `None` when the space is
    /// full up to `limit`.
    fn open_chunk(
        &mut self,
        words: usize,
        limit: usize,
        dedicated: bool,
        fi: usize,
    ) -> Option<usize> {
        let space = self.shared.active_space();
        // The bump and the append are one step under the table's lock, so the table stays
        // sorted by `start` while workers open chunks at once (`Chunk`; the collector finds an
        // object's chunk by halves).
        let mut table = mt_core::sync::lock(&self.shared.chunks);
        // ADR-037 A.3 (the review RV-Y3's F1): under `--low-latency` space 3's carved words count
        // against the allocation bound with the active space's — read under this lock, which
        // space 3's carve takes too (`SharedHeap::local_chunk`) —, so that a global stop's copy,
        // which takes both, stays within the to-space's reservation and the ceiling holds.
        let limit = if self.shared.low_latency() {
            limit.min(
                self.shared
                    .allocation_bound()
                    .saturating_sub(self.shared.local_space().top()),
            )
        } else {
            limit
        };
        let start = space.acquire(words, limit)?;
        debug_assert!(
            table.chunks.last().is_none_or(|c| c.end <= start),
            "the chunk table stays sorted by start"
        );
        let frame = &mut self.state.frames[fi];
        // The chunk the frame leaves behind keeps its exact top.
        if let Some(ci) = frame.chunk
            && let Some(c) = table.chunks.get_mut(ci)
        {
            c.top = frame.top;
        }
        // Entered into its label's chunk list too (ADR-020 A.5).
        let index = table.push(Chunk {
            start,
            end: start + words,
            top: if dedicated { start + words } else { start },
            attempt: frame.attempt,
            discarded: false,
        });
        drop(table);
        if frame.attempt.is_some() {
            // An attempt's record reads its ranges again (ADR-019 C.2; `Heap::attempt_stamp`).
            self.state.attempt_changes += 1;
        }
        let frame = &mut self.state.frames[fi];
        if !dedicated {
            frame.chunk = Some(index);
            frame.top = start;
            frame.end = start + words;
            frame.next_chunk_words = (words * 2).min(CHUNK_WORDS);
        }
        Some(start)
    }

    /// Reserves `total` words for frame `fi` ([`Heap::frame_for`]): the TLAB, a fresh chunk, or a
    /// dedicated chunk for a large object. `None` when the space is full up to `limit`.
    fn reserve(&mut self, total: usize, limit: usize, fi: usize) -> Option<usize> {
        let frame = &mut self.state.frames[fi];
        if frame.chunk.is_some() && frame.top + total <= frame.end {
            let start = frame.top;
            frame.top += total;
            return Some(start);
        }
        // The slow path: a new chunk (no shared state is read on the fast path above). Whatever a
        // limited run may not have gets none (`run_limit`).
        if self.run_limit.in_force() && self.past_run_limit(total) {
            return None;
        }
        let (chunk_words, bounded) = self.chunk_words();
        let frame = &self.state.frames[fi];
        // A request above today's size gets a chunk of its own size; where the room bounds the
        // size (F2), one above half of it too, so that a chunk near the object's size does not
        // leave most of itself as a tail (ADR-032 E.11.7: at 24M and four workers a 274-word chunk
        // held one 202-word Array).
        if total > chunk_words || (bounded && total > chunk_words / 2) {
            return self.open_chunk(total, limit, true, fi);
        }
        // A chunk never asks for more than the room left below `limit` (a smaller last chunk
        // instead of an early collection).
        let room = limit.saturating_sub(self.shared.active_space().top());
        let size = frame.next_chunk_words.min(chunk_words).max(total).min(room);
        if size < total {
            return None;
        }
        let start = self.open_chunk(size, limit, false, fi)?;
        let frame = &mut self.state.frames[fi];
        frame.top = start + total;
        Some(start)
    }

    /// Allocates one object with `roots` (the caller's holders) traced by any collection this
    /// allocation leads. Pointer slots are filled with `nil`, bytes and words with zero;
    /// IDENT_HASH comes from the worker's stream, never from the address (§2.2).
    ///
    /// Allocation sites are GC points (ADR-003): every oop the caller still needs must be
    /// reachable from `roots`, and the collection may be led by this worker or by another one
    /// (this worker then parks at the safepoint the full space is, lending `roots`).
    pub fn alloc_with(
        &mut self,
        roots: &mut [&mut dyn Roots],
        request: AllocRequest,
    ) -> Result<Oop, AllocError> {
        debug_assert!(
            !mt_core::no_alloc::is_active(),
            "settlement must never allocate (§27.6.8): a {:?} heap allocation inside a NoAllocZone",
            request.alloc_class
        );
        debug_assert!(
            !self.stopping,
            "a heap allocation while this worker holds the world stopped (Heap::stop_world)"
        );
        self.may_stop();
        if request.len > MAX_LEN {
            return Err(self.too_long(request.len));
        }
        let header = header_words(request.len);
        let total = header + body_words(request.format, request.len);
        if self.shared.fault_armed.load(Ordering::Relaxed) {
            self.shared.consume_fault(request.alloc_class)?;
        }
        let every = self.shared.gc_stress_every();
        if every > 0 {
            self.stress_count += 1;
            if self.stress_count >= every {
                self.stress_count = 0;
                crate::count_gc_stress_collection();
                self.collect(roots);
            }
        }
        // The frame is chosen once: a collection keeps every frame of the attempt stack.
        let fi = self.frame_for(request.outside_attempt);
        let start = match self.reserve(total, self.shared.threshold_words(), fi) {
            Some(s) => s,
            None => self.reserve_after_collecting(roots, total, fi)?,
        };
        let hash = self.state.next_hash();
        let h0 = if header > HEADER_WORDS {
            Header0::new(request.class, request.format, request.branch, 0).with_overflow_length()
        } else {
            Header0::new(
                request.class,
                request.format,
                request.branch,
                request.len as u32,
            )
        };
        let space = self.shared.active_space();
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        space.store(start, h0.raw());
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        space.store(start + 1, Header1::new(hash, request.tag).raw());
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        if header > HEADER_WORDS {
            space.store(start + 2, request.len as u64);
        }
        let fill = if request.format.holds_oops() {
            self.shared.nil().raw()
        } else {
            0
        };
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        for k in start + header..start + total {
            space.store(k, fill);
        }
        // ADR-027 B.1 (ii) (N3.1's departure 3): on the reservation's arm the space's words viewed
        // once, after the carve — which committed them before it moved the bump pointer —, and the
        // object's words one subslice of the view, checked once, so that the fill indexes nothing.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            let object = &space.view().words[start..start + total];
            object[0].store(h0.raw(), Ordering::Relaxed);
            object[1].store(Header1::new(hash, request.tag).raw(), Ordering::Relaxed);
            if header > HEADER_WORDS {
                object[2].store(request.len as u64, Ordering::Relaxed);
            }
            for word in &object[header..] {
                word.store(fill, Ordering::Relaxed);
            }
        }
        let k = request.alloc_class.index();
        self.alloc_stats.count[k] += 1;
        self.alloc_stats.words[k] += total as u64;
        // ADR-031 I.2 (measuring build `gc-census`): the object's birth, for the kinds and the
        // allocation counts.
        #[cfg(feature = "gc-census")]
        crate::gc_census::allocated(&self.shared, space.address(start), total, request.class);
        // The measuring build `interp-stats` (slice WS-J0A): the object and its words.
        #[cfg(feature = "interp-stats")]
        {
            crate::interp_stats::count(crate::interp_stats::Counter::Allocations);
            crate::interp_stats::add(crate::interp_stats::Counter::AllocatedWords, total as u64);
        }
        let object = space.address(start);
        self.note_admitted(object, true);
        #[cfg(debug_assertions)]
        crate::issued_again::made(object);
        Ok(object)
    }

    /// The slow path of a full space: lead a collection (then the request may use the whole
    /// reservation, or under a heap limit everything up to the limit, ADR-031 J.2) or park through
    /// the round another requester leads and retry; out of memory only when a collection led here
    /// leaves no room.
    ///
    /// **The request is carved inside the round it led** (ADR-032 C.3, E.8 as amended; ADR-034
    /// B.2; slice WS-RC2, the review's re-check): after the collection and before the other
    /// workers are released, so that their TLAB refills cannot take the room the collection left
    /// it — before the fix a request that fitted after the collection its worker led could be out
    /// of memory, `ResourceExhausted` under a lease, whenever the workers' refills came first, the
    /// room being the bound less the live words. At one worker nothing changes.
    #[cold]
    fn reserve_after_collecting(
        &mut self,
        roots: &mut [&mut dyn Roots],
        total: usize,
        fi: usize,
    ) -> Result<usize, AllocError> {
        // No collection makes room under the limit of a run: what it has allocated counts, alive or not.
        if self.past_run_limit(total) {
            return Err(self.refuse_by_run_limit());
        }
        loop {
            // ADR-034 B.2: the request carried into the round, for `auto`'s switch; and carved in
            // it, the world still stopped, its TLABs forgotten first (`refresh`), so that the round's
            // own `refresh` keeps the chunk it opens.
            let mut carved = None;
            if self.lead(roots, RoundKind::Collect, Cause::Full, total, |heap, _| {
                heap.refresh();
                let limit = heap.shared.allocation_bound();
                carved = heap.reserve(total, limit, fi);
            }) {
                return carved.ok_or(AllocError::OutOfMemory {
                    requested_words: total,
                    capacity_words: self.shared.capacity_words(),
                });
            }
            // Another requester led a round meanwhile (this worker parked through it).
            if let Some(start) = self.reserve(total, self.shared.threshold_words(), fi) {
                self.needs_no_round();
                return Ok(start);
            }
        }
    }

    /// Opens attempt `attempt` on this worker: from now on its allocations go to chunks labelled
    /// with the attempt. Attempts nest (closed children, §20). `worker` is this handle's worker.
    ///
    /// An attempt is attached to the worker that runs its process, never to a worker: the
    /// interpreter attaches it when its process enters it and whenever the executor takes the
    /// process, and detaches it whenever the run ends — a yield, a park, a settlement — and
    /// before it commits or discards (ADR-019 B.8). So another process on the worker never
    /// allocates into the attempt's chunks. A label attached again on the worker that detached it
    /// last, before a collection, continues in the chunk it left, its next chunk's size doubling
    /// on ([`Heap::end_attempt`], slice WS-J3a); on another worker, or after a collection, it
    /// opens a fresh chunk with its label. Its first chunk has [`ATTEMPT_CHUNK_WORDS`] words, a
    /// closed child's label's [`NESTED_CHUNK_WORDS`] ([`Heap::begin_nested_attempt`]).
    ///
    /// A label is open on one worker at a time (ADR-020 A.5): debug builds assert that it is
    /// open nowhere yet — on another worker, or on this one beneath another label — since the
    /// map of open labels, which [`Heap::commit_attempt`] and [`Heap::discard_attempt`] consult
    /// for [`AttemptError::StillOpen`], keeps one worker per label.
    pub fn begin_attempt(&mut self, worker: WorkerId, attempt: AttemptId) {
        self.open_label(worker, attempt, ATTEMPT_CHUNK_WORDS);
    }

    /// Opens the label `label` of a closed child on this worker (ADR-020 A.5, B.2, B.4, F.2): an
    /// `atomicNested:` layer's, pushed above the enclosing attempt's label on the worker's
    /// attempt stack, a family member's, or a member's report label for its failure's encoding.
    /// As [`Heap::begin_attempt`], but the label's first chunk has [`NESTED_CHUNK_WORDS`] (128)
    /// words, doubling at every refill as an attempt's does, so a label that allocates little —
    /// most layers and members — keeps little. Declared by slice M6.0, which opens no closed
    /// child; WS-T3.1 and WS-F4.1 open them.
    pub fn begin_nested_attempt(&mut self, worker: WorkerId, label: AttemptId) {
        self.open_label(worker, label, NESTED_CHUNK_WORDS);
    }

    /// Opens a family member's own label `label` on this worker (ADR-020 A.5, B.3–B.4, as
    /// amended by ADR-021 E.4 d, slice WS-A11.2): as [`Heap::begin_nested_attempt`], but its
    /// first chunk has [`MEMBER_CHUNK_WORDS`] (32) words — G.5's bodies allocate 26, where the
    /// nested first chunk's 128 left 102 unused per member until the next collection —, doubling
    /// at every refill as every label's does. A member's layers and its report label keep
    /// [`NESTED_CHUNK_WORDS`].
    pub fn begin_member_attempt(&mut self, worker: WorkerId, label: AttemptId) {
        self.open_label(worker, label, MEMBER_CHUNK_WORDS);
    }

    /// Opens the label `id` of a Level 0 attempt on this worker (ADR-022 C.4; §22.1, §23.7.3; slice
    /// M8.0, WS-L's one change in this crate, L.7): as [`Heap::begin_attempt`], but the label's
    /// first chunk has [`LEVEL0_CHUNK_WORDS`] (256) words, doubling at every refill as every
    /// label's does. A helper worker that claims a speculative attempt's shell attaches its label
    /// here before it runs the shell in the `Speculative` mode, detaches it (`end_attempt`) at a
    /// quantum's end, a hold and the attempt's end, and the continuation relabels its chunks into
    /// committed state at acceptance (`commit_attempt(id, None)`) or discards them at a drop
    /// (`discard_attempt`), never while the label is open on a worker (ADR-020 A.5). Declared by
    /// slice M8.0; called by the executor's helper run since WS-L1.1.
    pub fn begin_level0_attempt(&mut self, worker: WorkerId, id: AttemptId) {
        self.open_label(worker, id, LEVEL0_CHUNK_WORDS);
    }

    /// Pushes `label`'s allocation frame — the one its last detach on this worker left
    /// ([`Heap::resume_tlab`]), or a fresh one whose first chunk takes `first_chunk_words` — and
    /// records the label open on this worker (debug builds: open nowhere else, ADR-020 A.5).
    fn open_label(&mut self, worker: WorkerId, label: AttemptId, first_chunk_words: usize) {
        debug_assert_eq!(worker, self.worker);
        let frame = self
            .resume_tlab(label)
            .unwrap_or_else(|| Frame::fresh(Some(label), first_chunk_words));
        self.state.frames.push(frame);
        self.state.attempt_changes += 1;
        let previous = mt_core::sync::lock(&self.shared.open_attempts).insert(label, self.worker);
        debug_assert!(
            previous.is_none(),
            "attempt label {} opened on worker {} while it is open on worker {} already: a label is open on one worker at a time (ADR-020 A.5)",
            label.0,
            self.worker.0,
            previous.map_or(0, |w| w.0)
        );
    }

    /// The allocation frame `label` left on this worker at its last detach, if the label may
    /// continue in it (ADR-019 B.8 as amended by slice WS-J3a): no collection since — a
    /// collection rebuilds the chunk table, and [`WorkerState::forget_chunks`] empties the kept
    /// frames —, and its chunk, read under the table's lock, still the label's, not discarded,
    /// with the top and end the detach left. No other allocator can have used the chunk's rest
    /// meanwhile: a chunk is the TLAB of one frame, a label is open on one worker at a time
    /// (ADR-020 A.5), and a detached frame is kept by the one worker that detached it. A relabel
    /// or a discard of the label in between fails the check (a label is never opened again after
    /// either, but a test may reuse an id); so does an id reused after a collection's rebuild.
    /// The lock is taken only when a frame was kept for the label: a label's first attach takes
    /// none.
    fn resume_tlab(&mut self, label: AttemptId) -> Option<Frame> {
        let kept = self.state.take_detached(label)?;
        let ci = kept.frame.chunk?;
        if kept.collections != self.shared.collections() {
            return None;
        }
        let table = mt_core::sync::lock(&self.shared.chunks);
        let c = table.chunks.get(ci)?;
        (c.attempt == Some(label)
            && !c.discarded
            && c.top == kept.frame.top
            && c.end == kept.frame.end)
            .then_some(kept.frame)
    }

    /// Closes the worker's current attempt, which must be `attempt`; its chunks keep their label
    /// until [`Heap::commit_attempt`] or [`Heap::discard_attempt`] decides their fate. Its frame,
    /// when it holds a chunk, is kept for the label's next attach on this worker (ADR-019 B.8 as
    /// amended by slice WS-J3a; [`Heap::begin_attempt`]), and the frames kept for labels finished
    /// meanwhile on other workers are dropped, under the chunk table's lock the detach takes
    /// anyway. Allocation-free (a rollback detaches inside a `NoAllocZone`, ADR-019 B.7).
    pub fn end_attempt(
        &mut self,
        worker: WorkerId,
        attempt: AttemptId,
    ) -> Result<(), AttemptError> {
        debug_assert_eq!(worker, self.worker);
        let frames = &mut self.state.frames;
        if frames.len() > 1 && frames.last().is_some_and(|f| f.attempt == Some(attempt)) {
            let frame = frames.pop().expect("checked");
            self.state.attempt_changes += 1;
            if let Some(ci) = frame.chunk {
                let mut table = mt_core::sync::lock(&self.shared.chunks);
                if let Some(c) = table.chunks.get_mut(ci) {
                    c.top = frame.top;
                }
                self.state.drop_finished(&table);
                drop(table);
                self.state.keep_detached(frame, self.collections_seen);
            }
            mt_core::sync::lock(&self.shared.open_attempts).remove(&attempt);
            Ok(())
        } else {
            Err(AttemptError::NotCurrent(worker))
        }
    }

    /// The attempt the worker currently allocates for, `None` in committed state.
    pub fn current_attempt(&self, worker: WorkerId) -> Option<AttemptId> {
        debug_assert_eq!(worker, self.worker);
        self.state.current().attempt
    }

    /// When the chunks of the attempts this worker allocates for last changed (ADR-019 C.2):
    /// see [`AttemptStamp`]. Two loads.
    #[inline]
    pub fn attempt_stamp(&self) -> AttemptStamp {
        AttemptStamp {
            worker: self.worker,
            collections: self.shared.collections(),
            changes: self.state.attempt_changes,
        }
    }

    /// The virtual address ranges `[start, end)` of every chunk of `attempt` not discarded, on any
    /// worker, appended to `out` in address order (ADR-019 C.2, J.7): an object lies in one of
    /// them exactly when the attempt allocated it, outside [`AllocRequest::outside_attempt`] — or
    /// a closed child whose chunks were relabelled into it did (ADR-020 B.2, D.4). A chunk's
    /// range runs to its end, not its top, so the TLAB filling it changes nothing; a new chunk, a
    /// relabel into the label or a collection does ([`Heap::attempt_stamp`]). This worker's chunk
    /// tops are published first; one walk over the label's own chunk list under the table's lock
    /// (ADR-020 A.5).
    pub fn attempt_chunk_ranges(&self, attempt: AttemptId, out: &mut Vec<(u64, u64)>) {
        self.publish_tlab();
        let space = self.shared.active_space();
        let table = mt_core::sync::lock(&self.shared.chunks);
        let from = out.len();
        out.extend(table.label(attempt).iter().map(|&position| {
            let c = &table.chunks[position];
            (space.address(c.start).raw(), space.address(c.end).raw())
        }));
        // Load-bearing since slice WS-J3a: the ownership test halves these ranges (ADR-020 A.5's
        // sorted lists, as amended).
        debug_assert!(
            out[from..].windows(2).all(|w| w[0].1 <= w[1].0),
            "a label's ranges come in address order, disjoint (ADR-020 A.5)"
        );
    }

    /// Relabels every chunk of `attempt` as belonging to `into` (the parent attempt — a closed
    /// child's merge or establishment, ADR-020 B.2, D.4 — or `None` for committed state). Returns
    /// the number of chunks relabelled. Walks the label's own chunk list (ADR-020 A.5); when it
    /// relabelled any chunk it advances this worker's [`AttemptStamp`] (the relabel stamp), so a
    /// record of `into` reads its ranges again before its next test (ADR-020 C.6). Into
    /// committed state it allocates nothing; into a parent label it merges the label's list into
    /// the parent's, at a cost of the moved chunks and the parent's chunks above the lowest of
    /// them, never the parent's whole list (slice WS-F4.3), and may grow the parent's list. The
    /// chunk table's lock is taken once: a relabel reads no chunk's top, so this worker's tops are
    /// not published first (slice WS-A11.2, one of the lock acquisitions WS-F4.3 found on the
    /// establishment's path; [`Heap::attempt_chunk_ranges`] publishes them for a reader of ranges).
    /// The frame this worker kept for `attempt` at its detach, if any, is dropped (ADR-019 B.8 as
    /// amended by slice WS-J3a).
    pub fn commit_attempt(
        &mut self,
        attempt: AttemptId,
        into: Option<AttemptId>,
    ) -> Result<usize, AttemptError> {
        if let Some(w) = self.shared.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        self.state.drop_detached(attempt);
        let n = mt_core::sync::lock(&self.shared.chunks).relabel(attempt, into);
        if n > 0 {
            self.state.attempt_changes += 1;
        }
        Ok(n)
    }

    /// Marks every chunk of `attempt` discarded: the next collection drops their objects and
    /// clears any reference to them to `nil`. Legal only once the attempt is closed on every
    /// worker (affected execution has parked, §29). Returns the number of chunks discarded.
    /// Walks the label's own chunk list (ADR-020 A.5) and allocates nothing (a rollback discards
    /// inside a `NoAllocZone`, ADR-019 B.7). The frame this worker kept for `attempt` at its
    /// detach, if any, is dropped (ADR-019 B.8 as amended by slice WS-J3a).
    pub fn discard_attempt(&mut self, attempt: AttemptId) -> Result<usize, AttemptError> {
        if let Some(w) = self.shared.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        self.state.drop_detached(attempt);
        self.publish_tlab();
        Ok(mt_core::sync::lock(&self.shared.chunks).discard(attempt))
    }

    /// The attempt that allocated `oop` (`None`: committed state). A chunk-table lookup; this
    /// worker's own chunk tops are published first.
    pub fn attempt_of(&self, oop: Oop) -> Option<AttemptId> {
        // ADR-033 stage C: an object of the frozen region is the image's committed state, in no
        // chunk.
        if self.shared.in_region(oop) {
            return None;
        }
        // ADR-037 B.1 (slice WS-Y3): a local object is never an attempt's (no attempt allocates
        // locally), and lies in no chunk of the active space's table.
        if self.shared.in_space3(oop) {
            return None;
        }
        self.publish_tlab();
        let i = self.shared.index(oop);
        let table = mt_core::sync::lock(&self.shared.chunks);
        let chunks = &table.chunks;
        let ci = chunks.partition_point(|c| c.start <= i);
        assert!(
            ci > 0 && i < chunks[ci - 1].end,
            "every object lies in a chunk"
        );
        chunks[ci - 1].attempt
    }

    /// An attempt that is open on some worker or still owns undecided chunks, if any. An image
    /// may only be saved when this is `None` (assumption A7).
    pub fn open_attempt(&self) -> Option<AttemptId> {
        mt_core::sync::lock(&self.shared.open_attempts)
            .keys()
            .next()
            .copied()
            .or_else(|| {
                mt_core::sync::lock(&self.shared.chunks)
                    .chunks
                    .iter()
                    .filter(|c| !c.discarded)
                    .find_map(|c| c.attempt)
            })
    }
}

impl Allocator<'_> {
    /// The worker this handle allocates for.
    pub fn worker(&self) -> WorkerId {
        self.heap.worker
    }

    /// The heap, for stores into freshly allocated objects.
    pub fn heap(&mut self) -> &mut Heap {
        self.heap
    }

    /// Allocates one object ([`Heap::alloc_with`] with the handle's roots).
    pub fn alloc(&mut self, request: AllocRequest) -> Result<Oop, AllocError> {
        self.heap.alloc_with(self.roots, request)
    }

    /// Allocates a byte object holding a copy of `data`.
    pub fn alloc_bytes(
        &mut self,
        class: ClassIndex,
        data: &[u8],
        tag: Tag,
        alloc_class: AllocationClass,
    ) -> Result<Oop, AllocError> {
        let oop = self.alloc(
            AllocRequest::bytes(class, data.len())
                .with_tag(tag)
                .in_class(alloc_class),
        )?;
        self.heap.set_bytes(oop, data);
        Ok(oop)
    }

    /// Allocates an instance of `class` from its class record: the record's format and branch,
    /// `instance_size` fixed slots plus `indexed` further elements.
    pub fn instantiate(
        &mut self,
        class: ClassIndex,
        indexed: usize,
        tag: Tag,
        alloc_class: AllocationClass,
    ) -> Result<Oop, AllocError> {
        let record = self
            .heap
            .classes()
            .get(class)
            .ok_or(AllocError::NoSuchClass(class))?;
        let len = record.instance_size as usize + indexed;
        self.alloc(AllocRequest {
            class,
            format: record.format,
            branch: record.branch,
            tag,
            len,
            alloc_class,
            runtime: false,
            outside_attempt: false,
        })
    }
}

#[cfg(test)]
mod tests {
    //! ADR-020 A.5 (slice M6.0): the chunk list per label, the relabel stamp, the nested first
    //! chunk and the one-worker assertion. Every test holds its objects in a root set and reads
    //! them back through it, so it also runs under `MANYTALK_GC_STRESS=N` (a collection at every
    //! N-th allocation of each worker), which the slice's verification sets.

    use super::*;
    use crate::{HeapConfig, RootSet};
    use mt_core::ClassIndex;

    const W0: WorkerId = WorkerId(0);
    const W1: WorkerId = WorkerId(1);

    /// A heap of `workers` slots; `MANYTALK_GC_STRESS=N` in the environment collects at every
    /// N-th allocation of each worker, as `manytalk` does (docs/maintain/development.md).
    fn heap(workers: u32) -> Heap {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 16,
            max_words: 1 << 24,
            workers,
            ..HeapConfig::default()
        });
        if let Some(every) = std::env::var("MANYTALK_GC_STRESS")
            .ok()
            .and_then(|n| n.parse::<u32>().ok())
        {
            heap.set_gc_stress_every(every);
        }
        heap
    }

    /// Allocates a pointer object of `len` slots on `heap`'s worker and roots it; answers its
    /// index in `roots`.
    fn alloc(heap: &mut Heap, roots: &mut RootSet, len: usize) -> usize {
        let worker = heap.worker;
        let oop = heap
            .alloc(
                worker,
                roots,
                AllocRequest::pointers(ClassIndex::new(2).unwrap(), len),
            )
            .unwrap();
        roots.push(oop);
        roots.len() - 1
    }

    /// `attempt`'s ranges as the whole-table scan of M5 found them, in address order.
    fn scanned(heap: &Heap, attempt: AttemptId) -> Vec<(u64, u64)> {
        let space = heap.shared.active_space();
        heap.chunks()
            .iter()
            .filter(|c| c.attempt == Some(attempt) && !c.discarded)
            .map(|c| (space.address(c.start).raw(), space.address(c.end).raw()))
            .collect()
    }

    fn ranges(heap: &Heap, attempt: AttemptId) -> Vec<(u64, u64)> {
        let mut out = Vec::new();
        heap.attempt_chunk_ranges(attempt, &mut out);
        out
    }

    /// The table's lists agree with it, and every label's ranges are the scan's.
    fn check(heap: &Heap, labels: &[AttemptId], what: &str) {
        assert!(
            heap.shared.chunks.lock().unwrap().lists_agree(),
            "{what}: the chunk lists agree with the table"
        );
        for &label in labels {
            assert_eq!(
                ranges(heap, label),
                scanned(heap, label),
                "{what}: label {}",
                label.0
            );
        }
    }

    #[test]
    fn a_labels_chunk_list_holds_exactly_its_chunks() {
        // ADR-020 A.5: relabel, discard and ranges walk the label's own chunks; the lists agree
        // with the table after every opening, relabel, discard and collection, and answer what
        // the whole-table scan answered — in address order, merged lists included.
        let (a, b, c) = (AttemptId(11), AttemptId(12), AttemptId(13));
        let labels = [a, b, c];
        let mut h0 = heap(2);
        let mut roots = RootSet::new();
        alloc(&mut h0, &mut roots, 3);
        // Two labels on worker 0 one after the other, interleaved with committed allocations,
        // and a third on worker 1: each opens chunks of its own.
        for round in 0..3 {
            for &label in &[a, b] {
                h0.begin_attempt(W0, label);
                for _ in 0..(40 + 30 * round) {
                    alloc(&mut h0, &mut roots, 14);
                }
                h0.end_attempt(W0, label).unwrap();
                alloc(&mut h0, &mut roots, 1);
            }
        }
        // Worker 0 waits idle meanwhile, lending its roots, so that a collection worker 1 leads
        // (collector stress) can hold it.
        let mut h1 = h0.shared().clone().attach(W1);
        let mut roots1 = RootSet::new();
        h0.idle(&mut [&mut roots], || {
            h1.begin_nested_attempt(W1, c);
            for _ in 0..200 {
                alloc(&mut h1, &mut roots1, 6);
            }
            h1.end_attempt(W1, c).unwrap();
        });
        drop(h1);
        check(&h0, &labels, "after the openings");
        // Several chunks each without collections; a collection compacts a label's objects into
        // its copy chunks (collector stress).
        assert!(!ranges(&h0, a).is_empty() && !ranges(&h0, b).is_empty());
        // A relabel into a parent label merges the lists, sorted.
        let moved = scanned(&h0, b).len();
        assert_eq!(h0.commit_attempt(b, Some(a)), Ok(moved));
        assert!(ranges(&h0, b).is_empty(), "b's chunks are a's now");
        check(&h0, &labels, "after the relabel into a");
        let a_ranges = ranges(&h0, a);
        assert!(
            a_ranges.windows(2).all(|w| w[0].0 < w[1].0),
            "address order"
        );
        // A discard takes the label's chunks from the ranges and the list.
        assert!(h0.discard_attempt(c).unwrap() >= 1);
        assert!(ranges(&h0, c).is_empty());
        check(&h0, &labels, "after the discard");
        // A collection rebuilds the table and the lists with it: the labels keep their objects.
        h0.collect(&mut [&mut roots]);
        check(&h0, &labels, "after a collection");
        assert!(
            !ranges(&h0, a).is_empty(),
            "a's objects survive with their label"
        );
        // Into committed state: the list goes, and nothing is labelled any more.
        let left = ranges(&h0, a).len();
        assert_eq!(h0.commit_attempt(a, None), Ok(left));
        check(&h0, &labels, "after the commit");
        assert_eq!(h0.open_attempt(), None);
        // A label without chunks relabels and discards nothing.
        assert_eq!(h0.commit_attempt(AttemptId(99), Some(a)), Ok(0));
        assert_eq!(h0.discard_attempt(AttemptId(98)), Ok(0));
    }

    #[test]
    fn a_relabel_whose_chunks_interleave_with_the_parents_merges_them_in_order() {
        // Slice WS-F4.3 (ADR-020 A.5, D.4): a family's candidates open chunks while their
        // predecessors still run, so a member's chunks can lie below, between and above the
        // chunks its parent's label received from earlier establishments. Here a parent and two
        // children take turns on one worker, each opening its next chunk in its turns once the
        // last is full (a label attached again continues in the chunk it left, slice WS-J3a), so
        // their positions interleave; each child is relabelled into the parent, the second one
        // first. The parent's list stays sorted and agrees with the table, its ranges are the
        // scan's in address order, and every object of either child lies in them.
        let (parent, c1, c2) = (AttemptId(31), AttemptId(32), AttemptId(33));
        let labels = [parent, c1, c2];
        let mut h = heap(1);
        let mut roots = RootSet::new();
        let mut children = Vec::new();
        for turn in 0..30 {
            let label = labels[(turn * 7 + turn / 3) % 3];
            h.begin_nested_attempt(W0, label);
            for _ in 0..(1 + turn % 4) {
                let k = alloc(&mut h, &mut roots, 20 + turn);
                if label != parent {
                    children.push(k);
                }
            }
            h.end_attempt(W0, label).unwrap();
            alloc(&mut h, &mut roots, 1);
        }
        check(&h, &labels, "after the turns");
        // Under collector stress a collection may gather a label's chunks into one: no order to
        // check then.
        if h.collections() == 0 {
            let table = h.shared.chunks.lock().unwrap();
            let (p, c1s, c2s) = (table.label(parent), table.label(c1), table.label(c2));
            let between = |c: &[usize]| c.iter().any(|&x| x > p[0] && x < p[p.len() - 1]);
            assert!(
                between(c1s) && between(c2s),
                "the turns interleave the positions: {p:?} {c1s:?} {c2s:?}"
            );
        }
        let before = (scanned(&h, parent).len(), scanned(&h, c2).len());
        assert_eq!(h.commit_attempt(c2, Some(parent)), Ok(before.1));
        check(&h, &labels, "after the second child's relabel");
        assert_eq!(ranges(&h, parent).len(), before.0 + before.1);
        let moved = scanned(&h, c1).len();
        assert_eq!(h.commit_attempt(c1, Some(parent)), Ok(moved));
        check(&h, &labels, "after the first child's relabel");
        let parents = ranges(&h, parent);
        assert!(
            parents.windows(2).all(|w| w[0].1 <= w[1].0),
            "address order"
        );
        let inside = |oop: Oop| parents.iter().any(|&(s, e)| (s..e).contains(&oop.raw()));
        assert!(
            children.iter().all(|&k| inside(roots[k])),
            "the children's objects are the parent's"
        );
        h.collect(&mut [&mut roots]);
        check(&h, &labels, "after a collection");
        assert_eq!(h.commit_attempt(parent, None).map(|n| n > 0), Ok(true));
        check(&h, &labels, "after the commit");
        assert_eq!(h.open_attempt(), None);
    }

    /// The chunk holding the object `roots[k]`, as the table says.
    fn chunk_of_object(heap: &Heap, roots: &RootSet, k: usize) -> Chunk {
        let i = heap.shared.index(roots[k]);
        heap.chunks()
            .into_iter()
            .find(|c| c.contains(i))
            .expect("every object lies in a chunk")
    }

    /// A heap of `workers` slots without collector stress, for the tests of a kept frame's
    /// resumption (ADR-019 B.8 as amended by slice WS-J3a): a collection empties every kept frame
    /// by design, so under `MANYTALK_GC_STRESS` no resumption would be seen and the assertions
    /// would have nothing to check. These tests assert that no collection came unasked, and
    /// collect themselves where a collection is the case under test.
    fn heap_unstressed(workers: u32) -> Heap {
        let heap = heap(workers);
        heap.set_gc_stress_every(0);
        heap
    }

    /// The labels whose frames `heap`'s worker keeps, most recent first.
    fn kept(heap: &Heap) -> Vec<AttemptId> {
        heap.state
            .detached
            .iter()
            .flatten()
            .filter_map(|d| d.frame.attempt)
            .collect()
    }

    /// The chunks labelled `label`, not discarded.
    fn label_chunks(heap: &Heap, label: AttemptId) -> usize {
        heap.chunks()
            .iter()
            .filter(|c| c.attempt == Some(label) && !c.discarded)
            .count()
    }

    #[test]
    fn a_label_attached_again_continues_in_the_chunk_it_left() {
        // ADR-019 B.8 as amended by slice WS-J3a: a run's end detaches the attempt and the next
        // run attaches it again, but on the same worker and before a collection the label
        // continues in the chunk its detach left — another process's committed allocations in
        // between change nothing —, so 60 runs of one small object each fill one first chunk
        // (they opened 60 before), and runs that fill chunks open them at the doubling sizes a
        // single run would. (A collection's case: `a_kept_frame_is_resumed_only_where_it_may_be`.)
        let label = AttemptId(51);
        let mut h = heap_unstressed(1);
        let mut roots = RootSet::new();
        h.begin_attempt(W0, label);
        let mut last = alloc(&mut h, &mut roots, 4);
        h.end_attempt(W0, label).unwrap();
        for _ in 0..60 {
            alloc(&mut h, &mut roots, 3);
            let left = chunk_of_object(&h, &roots, last);
            h.begin_attempt(W0, label);
            let k = alloc(&mut h, &mut roots, 4);
            h.end_attempt(W0, label).unwrap();
            let c = chunk_of_object(&h, &roots, k);
            assert_eq!(
                (c.start, c.end, c.attempt),
                (left.start, left.end, Some(label)),
                "the run continued in the chunk the last one left"
            );
            assert_eq!(
                h.shared.index(roots[k]),
                left.top,
                "right after the last run's object"
            );
            last = k;
        }
        assert_eq!(label_chunks(&h, label), 1, "60 runs, one first chunk");
        // Runs of 300 words each: the chunks they open double as one long run's would.
        let mut seen: Vec<(usize, usize)> = Vec::new();
        for _ in 0..40 {
            h.begin_attempt(W0, label);
            for _ in 0..30 {
                let k = alloc(&mut h, &mut roots, 8);
                let c = chunk_of_object(&h, &roots, k);
                if !seen.contains(&(c.start, c.end)) {
                    seen.push((c.start, c.end));
                }
            }
            h.end_attempt(W0, label).unwrap();
            alloc(&mut h, &mut roots, 2);
        }
        assert_eq!(h.collections(), 0, "no collection came unasked");
        let sizes: Vec<usize> = seen.iter().map(|&(s, e)| e - s).collect();
        let cap = h.chunk_words().0;
        assert!(
            sizes.windows(2).all(|w| w[1] == (w[0] * 2).min(cap)),
            "doubling across the runs: {sizes:?}"
        );
        assert!(sizes.len() <= 6, "12 000 words in a few chunks: {sizes:?}");
        check(&h, &[label], "after the runs");
        h.discard_attempt(label).unwrap();
        check(&h, &[label], "after the discard");
    }

    #[test]
    fn a_kept_frame_is_resumed_only_where_it_may_be() {
        // ADR-019 B.8 as amended by slice WS-J3a: the frame a detach kept is resumed only on the
        // worker that kept it, before a collection, while its chunk is still the label's and
        // undiscarded; the kept frames are a fixed few, the oldest falling out; an attempt's
        // label and its layers' labels, detached innermost first and attached outermost first,
        // all continue.
        let mut h = heap_unstressed(1);
        let mut roots = RootSet::new();
        let run = |h: &mut Heap, roots: &mut RootSet, labels: &[AttemptId]| {
            for &label in labels {
                h.begin_nested_attempt(W0, label);
            }
            let k = alloc(h, roots, 2);
            for &label in labels.iter().rev() {
                h.end_attempt(W0, label).unwrap();
            }
            k
        };
        // A collection between two runs: the second opens a fresh chunk.
        let a = AttemptId(61);
        let first = run(&mut h, &mut roots, &[a]);
        h.collect(&mut [&mut roots]);
        let survived = chunk_of_object(&h, &roots, first);
        let next = run(&mut h, &mut roots, &[a]);
        assert_ne!(
            chunk_of_object(&h, &roots, next).start,
            survived.start,
            "after a collection a fresh chunk"
        );
        assert_eq!(h.attempt_of(roots[next]), Some(a));
        // A relabel or a discard in between: a run under the same id (only a test reuses one)
        // opens a fresh chunk of its own, never the one now committed or discarded; the commit
        // and the discard drop the label's kept frame.
        let b = AttemptId(62);
        let committed = run(&mut h, &mut roots, &[b]);
        assert_eq!(kept(&h)[0], b);
        h.commit_attempt(b, None).unwrap();
        assert!(!kept(&h).contains(&b), "the commit dropped the kept frame");
        let again = run(&mut h, &mut roots, &[b]);
        assert_eq!(h.attempt_of(roots[committed]), None);
        assert_eq!(h.attempt_of(roots[again]), Some(b), "a chunk of its own");
        h.discard_attempt(b).unwrap();
        assert!(!kept(&h).contains(&b), "the discard dropped the kept frame");
        let reused = run(&mut h, &mut roots, &[b]);
        assert_eq!(h.attempt_of(roots[reused]), Some(b));
        assert!(
            !h.chunks()
                .iter()
                .any(|c| c.discarded && c.contains(h.shared.index(roots[reused]))),
            "never in a discarded chunk"
        );
        h.discard_attempt(b).unwrap();
        // The kept frames: five labels in turn, the first falls out; layers continue.
        let labels: Vec<AttemptId> = (71..=75).map(AttemptId).collect();
        let firsts: Vec<usize> = labels
            .iter()
            .map(|&l| run(&mut h, &mut roots, &[l]))
            .collect();
        let latest = run(&mut h, &mut roots, &[labels[4]]);
        let oldest = run(&mut h, &mut roots, &[labels[0]]);
        assert_eq!(
            chunk_of_object(&h, &roots, latest).start,
            chunk_of_object(&h, &roots, firsts[4]).start,
            "the most recently detached label continues"
        );
        assert_ne!(
            chunk_of_object(&h, &roots, oldest).start,
            chunk_of_object(&h, &roots, firsts[0]).start,
            "the oldest kept frame fell out: a fresh chunk"
        );
        let nest = [AttemptId(81), AttemptId(82), AttemptId(83)];
        let before: Vec<usize> = nest
            .iter()
            .map(|&l| {
                h.begin_nested_attempt(W0, l);
                alloc(&mut h, &mut roots, 2)
            })
            .collect();
        for &l in nest.iter().rev() {
            h.end_attempt(W0, l).unwrap();
        }
        let after: Vec<usize> = nest
            .iter()
            .map(|&l| {
                h.begin_nested_attempt(W0, l);
                alloc(&mut h, &mut roots, 2)
            })
            .collect();
        for &l in nest.iter().rev() {
            h.end_attempt(W0, l).unwrap();
        }
        for (&b, &a) in before.iter().zip(&after) {
            assert_eq!(
                chunk_of_object(&h, &roots, a).start,
                chunk_of_object(&h, &roots, b).start,
                "every label of the nest continues"
            );
        }
        assert_eq!(h.collections(), 1, "the test's own collection only");
        let mut all = vec![a];
        all.extend(&labels);
        all.extend(nest);
        check(&h, &all, "after the runs");
        for label in all {
            h.discard_attempt(label).unwrap();
        }
        check(&h, &[], "after the discards");
    }

    #[test]
    fn a_label_resumes_its_frame_only_on_the_worker_that_kept_it() {
        // ADR-019 B.8 as amended by slice WS-J3a, ADR-020 A.5: worker 0 keeps the frame its
        // detach left; the label's run on worker 1 opens a fresh chunk there; back on worker 0 it
        // continues in worker 0's chunk, whose rest nobody used meanwhile.
        let label = AttemptId(91);
        let mut h0 = heap_unstressed(2);
        let mut roots = RootSet::new();
        h0.begin_attempt(W0, label);
        let first = alloc(&mut h0, &mut roots, 2);
        h0.end_attempt(W0, label).unwrap();
        let mut h1 = h0.shared().clone().attach(W1);
        let mut roots1 = RootSet::new();
        let elsewhere = h0.idle(&mut [&mut roots], || {
            h1.begin_attempt(W1, label);
            let k = alloc(&mut h1, &mut roots1, 2);
            h1.end_attempt(W1, label).unwrap();
            k
        });
        drop(h1);
        h0.begin_attempt(W0, label);
        let back = alloc(&mut h0, &mut roots, 2);
        h0.end_attempt(W0, label).unwrap();
        assert_eq!(h0.collections(), 0, "no collection came unasked");
        let w0 = chunk_of_object(&h0, &roots, first);
        assert_eq!(chunk_of_object(&h0, &roots, back).start, w0.start);
        assert_ne!(
            chunk_of_object(&h0, &roots1, elsewhere).start,
            w0.start,
            "worker 1 opened its own"
        );
        check(&h0, &[label], "after the runs");
        h0.discard_attempt(label).unwrap();
    }

    #[test]
    fn finished_labels_give_their_kept_frames_up() {
        // The review of slice WS-J3a: a long attempt L takes turns on one worker with four short
        // attempts a quantum, committed or discarded; their kept frames must not push L's out.
        // The commit and the discard on the worker drop the label's frame (`drop_detached`); a
        // label finished on another worker is dropped at this worker's next detach
        // (`drop_finished`). L continues one chunk throughout; five live labels taking turns
        // still push the oldest out (`a_kept_frame_is_resumed_only_where_it_may_be`).
        let long = AttemptId(101);
        let mut h0 = heap_unstressed(2);
        let mut roots = RootSet::new();
        let run = |h: &mut Heap, roots: &mut RootSet, label: AttemptId| {
            h.begin_attempt(h.worker, label);
            let k = alloc(h, roots, 2);
            h.end_attempt(h.worker, label).unwrap();
            k
        };
        let first = run(&mut h0, &mut roots, long);
        let mut short = 200;
        for quantum in 0..11 {
            for n in 0..4 {
                short += 1;
                let label = AttemptId(short);
                run(&mut h0, &mut roots, label);
                if n % 2 == 0 {
                    h0.commit_attempt(label, None).unwrap();
                } else {
                    h0.discard_attempt(label).unwrap();
                }
                assert_eq!(kept(&h0), [long], "quantum {quantum}: only L's frame kept");
            }
            let k = run(&mut h0, &mut roots, long);
            assert_eq!(
                chunk_of_object(&h0, &roots, k).start,
                chunk_of_object(&h0, &roots, first).start,
                "quantum {quantum}: L continues its chunk"
            );
        }
        assert_eq!(label_chunks(&h0, long), 1, "11 quanta, one chunk for L");
        // Four short attempts run on worker 0 and committed through worker 1: worker 0's next
        // detach drops each finished one, so L's frame stays.
        let mut h1 = h0.shared().clone().attach(W1);
        let mut finished = Vec::new();
        for _ in 0..4 {
            short += 1;
            let label = AttemptId(short);
            run(&mut h0, &mut roots, label);
            h0.idle(&mut [&mut roots], || {
                h1.commit_attempt(label, None).unwrap()
            });
            finished.push(label);
        }
        assert_eq!(
            kept(&h0),
            [finished[3], long],
            "the earlier ones dropped at the next detach"
        );
        // A finished label's frame not yet dropped is never resumed: its id reused (only a test
        // does) opens a fresh chunk, and the committed one stays committed.
        let reused = run(&mut h0, &mut roots, finished[3]);
        assert_eq!(h0.attempt_of(roots[reused]), Some(finished[3]));
        assert_eq!(label_chunks(&h0, finished[3]), 1, "a chunk of its own");
        h0.discard_attempt(finished[3]).unwrap();
        let k = run(&mut h0, &mut roots, long);
        assert_eq!(
            chunk_of_object(&h0, &roots, k).start,
            chunk_of_object(&h0, &roots, first).start,
            "L still continues its chunk"
        );
        drop(h1);
        assert_eq!(h0.collections(), 0, "no collection came unasked");
        check(&h0, &[long], "after the runs");
        h0.discard_attempt(long).unwrap();
        assert!(kept(&h0).is_empty());
    }

    #[test]
    fn a_label_relabelled_into_while_its_frame_is_kept_resumes_it() {
        // ADR-020 D.4, A.5 with ADR-019 B.8 as amended by slice WS-J3a: a parent's frame is kept
        // while a child's chunks are relabelled into the parent (a merge or an establishment);
        // the parent's next attach continues in its own chunk — the relabel moved the child's
        // chunks into its list and left its own where it was —, and its next chunk lies above
        // the child's, so that its list interleaves and stays sorted, its ranges the scan's.
        let (parent, child) = (AttemptId(111), AttemptId(112));
        let mut h = heap_unstressed(1);
        let mut roots = RootSet::new();
        h.begin_attempt(W0, parent);
        let p0 = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, parent).unwrap();
        h.begin_nested_attempt(W0, child);
        let c0 = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, child).unwrap();
        h.commit_attempt(child, Some(parent)).unwrap();
        assert_eq!(h.attempt_of(roots[c0]), Some(parent));
        assert_eq!(
            kept(&h),
            [parent],
            "the parent's frame kept through the relabel"
        );
        let left = chunk_of_object(&h, &roots, p0);
        h.begin_attempt(W0, parent);
        let p1 = alloc(&mut h, &mut roots, 2);
        assert_eq!(chunk_of_object(&h, &roots, p1).start, left.start);
        assert_eq!(
            h.shared.index(roots[p1]),
            left.top,
            "right after its last object"
        );
        // Fill the parent's first chunk: its next chunk opens above the child's.
        let mut last = p1;
        while chunk_of_object(&h, &roots, last).start == left.start {
            last = alloc(&mut h, &mut roots, 30);
        }
        h.end_attempt(W0, parent).unwrap();
        let (c, l) = (
            chunk_of_object(&h, &roots, c0),
            chunk_of_object(&h, &roots, last),
        );
        assert!(left.start < c.start && c.start < l.start, "interleaved");
        assert_eq!(label_chunks(&h, parent), 3);
        check(&h, &[parent, child], "after the resumption");
        assert_eq!(h.collections(), 0, "no collection came unasked");
        h.discard_attempt(parent).unwrap();
    }

    #[test]
    fn a_kept_frame_whose_chunk_moved_on_is_not_resumed() {
        // `Heap::resume_tlab`'s last test (slice WS-J3a): a kept frame whose chunk's top or end
        // the table no longer shows as the detach left them is not resumed — the label opens a
        // fresh chunk. No allocator can move them on while A.5 holds; the test moves them in the
        // table by hand and puts them back after the attach.
        let label = AttemptId(121);
        let mut h = heap_unstressed(1);
        let mut roots = RootSet::new();
        let kept_chunk = |h: &mut Heap, roots: &mut RootSet| {
            h.begin_attempt(W0, label);
            let k = alloc(h, roots, 2);
            h.end_attempt(W0, label).unwrap();
            let ci = h.state.detached[0]
                .and_then(|d| d.frame.chunk)
                .expect("a frame kept");
            (k, ci)
        };
        // The top moved on.
        let (k, ci) = kept_chunk(&mut h, &mut roots);
        h.shared.chunks.lock().unwrap().chunks[ci].top += 2;
        h.begin_attempt(W0, label);
        h.shared.chunks.lock().unwrap().chunks[ci].top -= 2;
        let fresh = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, label).unwrap();
        let (old, new) = (
            chunk_of_object(&h, &roots, k),
            chunk_of_object(&h, &roots, fresh),
        );
        assert_ne!(new.start, old.start, "a moved top: a fresh chunk");
        assert_eq!(
            new.end - new.start,
            ATTEMPT_CHUNK_WORDS,
            "of the first size"
        );
        // The end moved.
        let (k, ci) = kept_chunk(&mut h, &mut roots);
        h.shared.chunks.lock().unwrap().chunks[ci].end -= 2;
        h.begin_attempt(W0, label);
        h.shared.chunks.lock().unwrap().chunks[ci].end += 2;
        let fresh = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, label).unwrap();
        assert_ne!(
            chunk_of_object(&h, &roots, fresh).start,
            chunk_of_object(&h, &roots, k).start,
            "a moved end: a fresh chunk"
        );
        // Unmoved, it resumes.
        let (k, _) = kept_chunk(&mut h, &mut roots);
        h.begin_attempt(W0, label);
        let next = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, label).unwrap();
        assert_eq!(
            chunk_of_object(&h, &roots, next).start,
            chunk_of_object(&h, &roots, k).start
        );
        assert_eq!(h.collections(), 0, "no collection came unasked");
        check(&h, &[label], "after the runs");
        h.discard_attempt(label).unwrap();
    }

    #[test]
    fn a_relabel_advances_the_workers_stamp() {
        // ADR-020 A.5, C.6: `commit_attempt` that relabels chunks advances the calling worker's
        // stamp, so a record of the receiving label reads its ranges again at its next test and
        // finds the child's chunks; a relabel of a label without chunks changes nothing.
        let (parent, child) = (AttemptId(21), AttemptId(22));
        let mut h = heap(1);
        let mut roots = RootSet::new();
        h.begin_attempt(W0, parent);
        let p = alloc(&mut h, &mut roots, 2);
        h.begin_nested_attempt(W0, child);
        let k = alloc(&mut h, &mut roots, 2);
        h.end_attempt(W0, child).unwrap();
        let read = h.attempt_stamp();
        let before = ranges(&h, parent);
        let inside = |ranges: &[(u64, u64)], oop: Oop| {
            ranges.iter().any(|&(s, e)| (s..e).contains(&oop.raw()))
        };
        assert!(inside(&before, roots[p]) && !inside(&before, roots[k]));
        assert!(h.commit_attempt(child, Some(parent)).unwrap() >= 1);
        assert_ne!(h.attempt_stamp(), read, "the relabel stamp");
        let after = ranges(&h, parent);
        assert!(inside(&after, roots[p]) && inside(&after, roots[k]));
        let stamp = h.attempt_stamp();
        assert_eq!(h.commit_attempt(AttemptId(23), Some(parent)), Ok(0));
        assert_eq!(
            h.attempt_stamp(),
            stamp,
            "nothing relabelled, nothing changed"
        );
        h.end_attempt(W0, parent).unwrap();
        h.discard_attempt(parent).unwrap();
        check(&h, &[parent, child], "after the discard");
    }

    #[test]
    fn a_nested_label_opens_with_a_small_first_chunk_doubling() {
        // ADR-020 A.5: a closed child's label's first chunk has NESTED_CHUNK_WORDS (128) words
        // and each next one twice the last, up to the space's chunk size; a family member's own
        // label's MEMBER_CHUNK_WORDS (32; ADR-021 E.4 d, slice WS-A11.2); a Level 0 attempt's
        // label's LEVEL0_CHUNK_WORDS (256; ADR-022 C.4, slice M8.0); an attempt's starts at
        // ATTEMPT_CHUNK_WORDS (1 024). The newest object lies in the chunk its allocation opened
        // when it opened one, collector stress or not, so the sizes are read from those chunks,
        // each with the space's chunk size at its opening: that cap rises with the threshold at
        // every collection, so under `MANYTALK_GC_STRESS` a chunk opened before one may hold less
        // than the cap read at the end (slice WS-K65, a test defect: the test compared every
        // chunk with that last cap).
        let mut h = heap(1);
        let mut roots = RootSet::new();
        let sizes = |h: &mut Heap, roots: &mut RootSet, label, first: usize| {
            match first {
                NESTED_CHUNK_WORDS => h.begin_nested_attempt(W0, label),
                MEMBER_CHUNK_WORDS => h.begin_member_attempt(W0, label),
                LEVEL0_CHUNK_WORDS => h.begin_level0_attempt(W0, label),
                _ => h.begin_attempt(W0, label),
            }
            // (start, end, the cap at its opening): no collection falls between an allocation
            // that opens a chunk and the read after it (a stress collection comes before it).
            let mut seen: Vec<(usize, usize, usize)> = Vec::new();
            for _ in 0..600 {
                let k = alloc(h, roots, 6);
                let i = h.shared.index(roots[k]);
                let chunks = h.chunks();
                let c = chunks
                    .iter()
                    .find(|c| c.contains(i))
                    .expect("the newest object's chunk");
                assert_eq!(c.attempt, Some(label));
                if !seen.iter().any(|&(s, e, _)| (s, e) == (c.start, c.end)) {
                    seen.push((c.start, c.end, h.chunk_words().0));
                }
            }
            h.end_attempt(W0, label).unwrap();
            h.discard_attempt(label).unwrap();
            seen.into_iter()
                .map(|(s, e, cap)| (e - s, cap))
                .collect::<Vec<_>>()
        };
        let words = |chunks: &[(usize, usize)]| chunks.iter().map(|&(w, _)| w).collect::<Vec<_>>();
        let nested = sizes(&mut h, &mut roots, AttemptId(31), NESTED_CHUNK_WORDS);
        assert_eq!(nested[0].0, NESTED_CHUNK_WORDS);
        assert_eq!(words(&nested)[..4], [128, 256, 512, 1024]);
        let member = sizes(&mut h, &mut roots, AttemptId(33), MEMBER_CHUNK_WORDS);
        assert_eq!(member[0].0, MEMBER_CHUNK_WORDS);
        assert_eq!(words(&member)[..4], [32, 64, 128, 256]);
        let level0 = sizes(&mut h, &mut roots, AttemptId(34), LEVEL0_CHUNK_WORDS);
        assert_eq!(level0[0].0, LEVEL0_CHUNK_WORDS);
        assert_eq!(words(&level0)[..3], [256, 512, 1024]);
        let outer = sizes(&mut h, &mut roots, AttemptId(32), ATTEMPT_CHUNK_WORDS);
        assert_eq!(outer[0].0, ATTEMPT_CHUNK_WORDS);
        for sizes in [&nested, &member, &level0, &outer] {
            assert!(
                sizes.windows(2).all(|w| w[1].0 == (w[0].0 * 2).min(w[1].1)),
                "doubling up to the chunk size at each opening: {sizes:?}"
            );
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a label is open on one worker at a time")]
    fn a_label_open_on_another_worker_is_refused_in_debug_builds() {
        // ADR-020 A.5: the map of open labels keeps one worker per label, and `StillOpen` reads
        // it; opening a label open on another worker would lose the first worker's entry.
        let mut h0 = heap(2);
        h0.begin_attempt(W0, AttemptId(41));
        let mut h1 = h0.shared().clone().attach(W1);
        h1.begin_nested_attempt(W1, AttemptId(41));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a label is open on one worker at a time")]
    fn a_label_open_twice_on_one_worker_is_refused_in_debug_builds() {
        // ADR-020 A.5: the first `end_attempt` would forget a label still open beneath.
        let mut h = heap(1);
        h.begin_attempt(W0, AttemptId(42));
        h.begin_nested_attempt(W0, AttemptId(43));
        h.begin_nested_attempt(W0, AttemptId(42));
    }

    #[test]
    fn a_label_reopened_after_its_end_is_fine() {
        // ADR-019 B.8: a label is opened again on the worker that runs its process next, after
        // the previous run ended it; only a label open at the time is refused, and the guards
        // name the worker it is open on.
        let mut h0 = heap(2);
        let mut roots = RootSet::new();
        h0.begin_attempt(W0, AttemptId(44));
        alloc(&mut h0, &mut roots, 1);
        h0.end_attempt(W0, AttemptId(44)).unwrap();
        let mut h1 = h0.shared().clone().attach(W1);
        let mut roots1 = RootSet::new();
        // Worker 0 idle while worker 1 allocates (a collection it leads holds worker 0).
        h0.idle(&mut [&mut roots], || {
            h1.begin_attempt(W1, AttemptId(44));
            alloc(&mut h1, &mut roots1, 1);
        });
        assert_eq!(
            h0.discard_attempt(AttemptId(44)),
            Err(AttemptError::StillOpen(W1))
        );
        h1.end_attempt(W1, AttemptId(44)).unwrap();
        drop(h1);
        assert!(h0.discard_attempt(AttemptId(44)).unwrap() >= 1);
        check(&h0, &[AttemptId(44)], "after the discard");
    }

    /// Words allocated per collection over the room (ADR-032 E.11.7's F2; slice WS-LS0): a fixed
    /// heap whose room holds fewer than four of today's chunks, four workers' allocators taking
    /// turns, each allocating one object of 202 words a turn, none kept. Answers the words the
    /// turns allocated over the collections they led, divided by the room.
    fn words_per_collection_over_room(turns: usize) -> f64 {
        use std::sync::{Arc, atomic::AtomicUsize};
        const WORKERS: usize = 4;
        let fixed = 1 << 16;
        let mut h0 = Heap::new(HeapConfig {
            workers: WORKERS as u32,
            ..HeapConfig::fixed(fixed)
        });
        let class = ClassIndex::new(2).unwrap();
        let today = chunk_words_for(h0.shared.capacity_words(), h0.shared.config.max_words, 4);
        // The live set: Arrays of 200 slots kept until the room after a collection is 2 to 2.5
        // of today's chunks, so that two workers' first refills and a third's last words take
        // it before the fourth's refill leads the next collection.
        let mut keep = RootSet::new();
        let room = |h: &Heap| h.shared.capacity_words() - h.shared.live.load(Ordering::Acquire);
        h0.collect(&mut [&mut keep]);
        while room(&h0) > 2 * today + today / 2 {
            let o = h0
                .alloc(W0, &mut keep, AllocRequest::pointers(class, 200))
                .unwrap();
            keep.push(o);
            h0.collect(&mut [&mut keep]);
        }
        let room = room(&h0);
        assert!(
            room < 4 * today,
            "the room ({room}) holds fewer than four chunks of {today}"
        );
        let shared = Arc::clone(&h0.shared);
        let turn = Arc::new(AtomicUsize::new(0));
        let before = shared.collections();
        let mut handles = vec![(h0, keep)];
        for k in 1..WORKERS {
            handles.push((
                Arc::clone(&shared).attach(WorkerId(k as u32)),
                RootSet::new(),
            ));
        }
        let threads: Vec<_> = handles
            .into_iter()
            .enumerate()
            .map(|(k, (mut h, mut roots))| {
                let turn = Arc::clone(&turn);
                std::thread::spawn(move || {
                    h.register_idle_thread();
                    for i in 0..turns {
                        let mine = i * WORKERS + k;
                        // The others' turns pass while this worker waits, lent and held by any
                        // collection they lead.
                        h.idle(&mut [&mut roots], || {
                            while turn.load(Ordering::Acquire) != mine {
                                std::hint::spin_loop();
                            }
                        });
                        let w = h.worker;
                        h.alloc(w, &mut roots, AllocRequest::pointers(class, 200))
                            .unwrap();
                        turn.store(mine + 1, Ordering::Release);
                    }
                    h.idle(&mut [&mut roots], || {
                        while turn.load(Ordering::Acquire) != turns * WORKERS {
                            std::hint::spin_loop();
                        }
                    });
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let collections = (shared.collections() - before).max(1) as f64;
        let words = (turns * WORKERS * (header_words(200) + 200)) as f64;
        words / collections / room as f64
    }

    /// ADR-032 E.11.7's F2 (slice WS-LS0; the forcing test of E.11.8): with the TLAB bounded by
    /// the room, a request above half of it in a chunk of its own, the four workers allocate at
    /// least 0.8 of the room between two collections; on main 86601f54 to c52e00f6 about 0.26
    /// (two workers' 1 024-word chunks and a third's last words took the room, the fourth's
    /// refill led the collection, and their tails were dropped).
    #[test]
    fn four_workers_fill_a_tight_fixed_heaps_room_before_it_collects() {
        let share = words_per_collection_over_room(100);
        assert!(
            share >= 0.8,
            "words per collection over the room: {share:.2}"
        );
    }

    /// The bound of F2 leaves the default heap's chunk sizes as they were (slice WS-LS0): with
    /// neither a ceiling nor a fixed heap the rule's budget stays above a third of the live words,
    /// where the cap lies over today's size — at one worker and at four, before and after
    /// collections with a live set.
    #[test]
    fn the_default_heaps_chunk_sizes_are_unchanged() {
        for workers in [1, 4] {
            let mut h = Heap::new(HeapConfig {
                workers,
                ..HeapConfig::default()
            });
            let mut roots = RootSet::new();
            for round in 0..4 {
                for _ in 0..2_000 {
                    alloc(&mut h, &mut roots, 30);
                }
                if round % 2 == 1 {
                    h.collect(&mut [&mut roots]);
                }
                let today = chunk_words_for(
                    h.shared.capacity_words(),
                    h.shared.config.max_words,
                    workers as usize,
                );
                assert_eq!(
                    h.chunk_words(),
                    (today, false),
                    "{workers} workers, round {round}"
                );
            }
        }
    }
}
