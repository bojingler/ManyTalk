//! Per-worker allocation (bump allocation in a thread-local chunk, TLAB style) and per-attempt
//! allocation chunks (ADR-006 hook 11), over the shared heap of ADR-011 A.2 step 3.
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
use crate::handshake::RoundKind;
use crate::ids::{IdExhausted, IdGenerator, mix64};
use crate::space::{
    ATTEMPT_CHUNK_WORDS, CHUNK_WORDS, Chunk, HEADER_WORDS, body_words, chunk_words_for,
    header_words,
};
use crate::{Heap, Roots};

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
    /// Even after a collection the request does not fit the reserved semispace.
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
    /// The failure requested through `Heap::inject_allocation_failure`.
    InjectedFault(AllocationClass),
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

/// Per-worker state: identity-hash stream, ID block and attempt stack (bottom = committed).
pub(crate) struct WorkerState {
    hash_state: u64,
    block_next: u64,
    block_end: u64,
    pub(crate) frames: Vec<Frame>,
    /// How many times this worker changed what an attempt's chunks are: a chunk opened for an
    /// attempt's frame, an attempt attached or detached ([`Heap::attempt_stamp`], ADR-019 C.2).
    attempt_changes: u64,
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

    /// Every TLAB is gone (after a collection): the next allocation opens a fresh chunk.
    pub(crate) fn forget_chunks(&mut self) {
        for f in &mut self.frames {
            f.chunk = None;
            f.top = 0;
            f.end = 0;
        }
    }

    pub(crate) fn current(&self) -> &Frame {
        self.frames.last().expect("the base frame always exists")
    }
}

/// Several root holders traced as one (what a worker lends at a safepoint).
pub(crate) struct Several<'a, 'b>(pub(crate) &'a mut [&'b mut dyn Roots]);

impl Roots for Several<'_, '_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visitor);
        }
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

    /// Ordinary chunk size for the active space (see [`chunk_words_for`]).
    fn chunk_words(&self) -> usize {
        chunk_words_for(
            self.shared.capacity_words(),
            self.shared.config.max_words,
            self.shared.worker_count() as usize,
        )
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
        let mut chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
        for f in &self.state.frames {
            if let Some(ci) = f.chunk
                && let Some(c) = chunks.get_mut(ci)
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
        let mut chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
        let start = space.acquire(words, limit)?;
        debug_assert!(
            chunks.last().is_none_or(|c| c.end <= start),
            "the chunk table stays sorted by start"
        );
        let frame = &mut self.state.frames[fi];
        // The chunk the frame leaves behind keeps its exact top.
        if let Some(ci) = frame.chunk
            && let Some(c) = chunks.get_mut(ci)
        {
            c.top = frame.top;
        }
        let index = chunks.len();
        chunks.push(Chunk {
            start,
            end: start + words,
            top: if dedicated { start + words } else { start },
            attempt: frame.attempt,
            discarded: false,
        });
        drop(chunks);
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
        // The slow path: a new chunk (no shared state is read on the fast path above).
        let chunk_words = self.chunk_words();
        let frame = &self.state.frames[fi];
        if total > chunk_words {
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
        if request.len > MAX_LEN {
            return Err(AllocError::LengthTooLarge(request.len));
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
                self.collect(roots);
            }
        }
        // The frame is chosen once: a collection keeps every frame of the attempt stack.
        let fi = self.frame_for(request.outside_attempt);
        let start = match self.reserve(total, self.shared.capacity_words(), fi) {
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
        space.store(start, h0.raw());
        space.store(start + 1, Header1::new(hash, request.tag).raw());
        if header > HEADER_WORDS {
            space.store(start + 2, request.len as u64);
        }
        let fill = if request.format.holds_oops() {
            self.shared.nil().raw()
        } else {
            0
        };
        for k in start + header..start + total {
            space.store(k, fill);
        }
        let k = request.alloc_class.index();
        self.alloc_stats.count[k] += 1;
        self.alloc_stats.words[k] += total as u64;
        Ok(space.address(start))
    }

    /// The slow path of a full space: lead a collection (then the request may use the whole
    /// reservation) or park through the round another requester leads and retry; out of memory
    /// only when a collection led here leaves no room.
    #[cold]
    fn reserve_after_collecting(
        &mut self,
        roots: &mut [&mut dyn Roots],
        total: usize,
        fi: usize,
    ) -> Result<usize, AllocError> {
        loop {
            if self.lead(roots, RoundKind::Collect, Cause::Full, |_, _| ()) {
                let limit = self.shared.config.max_words;
                return self
                    .reserve(total, limit, fi)
                    .ok_or(AllocError::OutOfMemory {
                        requested_words: total,
                        capacity_words: self.shared.capacity_words(),
                    });
            }
            // Another requester led a round meanwhile (this worker parked through it).
            if let Some(start) = self.reserve(total, self.shared.capacity_words(), fi) {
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
    /// allocates into the attempt's chunks, and a resumed attempt opens a fresh chunk with its
    /// label on whichever worker runs it.
    pub fn begin_attempt(&mut self, worker: WorkerId, attempt: AttemptId) {
        debug_assert_eq!(worker, self.worker);
        self.state
            .frames
            .push(Frame::fresh(Some(attempt), ATTEMPT_CHUNK_WORDS));
        self.state.attempt_changes += 1;
        self.shared
            .open_attempts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(attempt, self.worker);
    }

    /// Closes the worker's current attempt, which must be `attempt`; its chunks keep their label
    /// until [`Heap::commit_attempt`] or [`Heap::discard_attempt`] decides their fate.
    /// Allocation-free (a rollback detaches inside a `NoAllocZone`, ADR-019 B.7).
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
                let mut chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(c) = chunks.get_mut(ci) {
                    c.top = frame.top;
                }
            }
            self.shared
                .open_attempts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&attempt);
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
    /// worker, appended to `out` (ADR-019 C.2, J.7): an object lies in one of them exactly when
    /// the attempt allocated it, outside [`AllocRequest::outside_attempt`]. A chunk's range runs
    /// to its end, not its top, so the TLAB filling it changes nothing; a new chunk or a
    /// collection does ([`Heap::attempt_stamp`]). This worker's chunk tops are published first;
    /// one pass over the chunk table under its lock.
    pub fn attempt_chunk_ranges(&self, attempt: AttemptId, out: &mut Vec<(u64, u64)>) {
        self.publish_tlab();
        let space = self.shared.active_space();
        let chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
        out.extend(
            chunks
                .iter()
                .filter(|c| c.attempt == Some(attempt) && !c.discarded)
                .map(|c| (space.address(c.start).raw(), space.address(c.end).raw())),
        );
    }

    /// Relabels every chunk of `attempt` as belonging to `into` (the parent attempt, or `None`
    /// for committed state). Returns the number of chunks relabelled.
    pub fn commit_attempt(
        &mut self,
        attempt: AttemptId,
        into: Option<AttemptId>,
    ) -> Result<usize, AttemptError> {
        if let Some(w) = self.shared.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        self.publish_tlab();
        let mut n = 0;
        let mut chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
        for c in chunks
            .iter_mut()
            .filter(|c| c.attempt == Some(attempt) && !c.discarded)
        {
            c.attempt = into;
            n += 1;
        }
        Ok(n)
    }

    /// Marks every chunk of `attempt` discarded: the next collection drops their objects and
    /// clears any reference to them to `nil`. Legal only once the attempt is closed on every
    /// worker (affected execution has parked, §29). Returns the number of chunks discarded.
    pub fn discard_attempt(&mut self, attempt: AttemptId) -> Result<usize, AttemptError> {
        if let Some(w) = self.shared.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        self.publish_tlab();
        let mut n = 0;
        let mut chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
        for c in chunks
            .iter_mut()
            .filter(|c| c.attempt == Some(attempt) && !c.discarded)
        {
            c.discarded = true;
            n += 1;
        }
        Ok(n)
    }

    /// The attempt that allocated `oop` (`None`: committed state). A chunk-table lookup; this
    /// worker's own chunk tops are published first.
    pub fn attempt_of(&self, oop: Oop) -> Option<AttemptId> {
        self.publish_tlab();
        let i = self.shared.index(oop);
        let chunks = self.shared.chunks.lock().unwrap_or_else(|e| e.into_inner());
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
        self.shared
            .open_attempts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .next()
            .copied()
            .or_else(|| {
                self.shared
                    .chunks
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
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
