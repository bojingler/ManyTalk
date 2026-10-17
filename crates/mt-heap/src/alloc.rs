//! Per-worker allocation handles (bump allocation in chunks, TLAB style) and per-attempt
//! allocation chunks (ADR-006 hook 11).

use mt_core::{
    AllocationClass, AttemptId, Branch, ClassIndex, Format, Header0, Header1, Oop, Tag, WorkerId,
};

use crate::ids::{IdExhausted, IdGenerator, mix64};
use crate::space::{
    ATTEMPT_CHUNK_WORDS, CHUNK_WORDS, Chunk, HEADER_WORDS, Space, body_words, chunk_of,
    chunk_words_for, header_words,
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
}

/// Why an allocation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocError {
    /// Even after a collection and growth to the configured maximum the request does not fit.
    OutOfMemory {
        /// Words the request needed, headers included.
        requested_words: usize,
        /// Capacity of the semispace at the time.
        capacity_words: usize,
    },
    /// The element count exceeds [`MAX_LEN`].
    LengthTooLarge(usize),
    /// [`Allocator::instantiate`] met an undefined class index.
    NoSuchClass(ClassIndex),
    /// The failure requested through [`Heap::inject_allocation_failure`].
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

/// One level of a worker's attempt stack: which chunk it bump-allocates in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) attempt: Option<AttemptId>,
    chunk: Option<usize>,
    next_chunk_words: usize,
}

/// Per-worker state: identity-hash stream, ID block and attempt stack (bottom = committed).
pub(crate) struct WorkerState {
    hash_state: u64,
    block_next: u64,
    block_end: u64,
    pub(crate) frames: Vec<Frame>,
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
            frames: vec![Frame {
                attempt: None,
                chunk: None,
                next_chunk_words: usize::MAX,
            }],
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

    pub(crate) fn forget_chunks(&mut self) {
        self.frames.iter_mut().for_each(|f| f.chunk = None);
    }
}

/// A per-worker allocation handle: bump allocation in the worker's current chunk, collecting
/// (with the roots it was given) when the space is full or in `gc_stress` mode.
///
/// In M2 one handle lives on each worker thread over a shared heap; in M1 the handle borrows the
/// heap for the duration of a batch of allocations.
pub struct Allocator<'h> {
    heap: &'h mut Heap,
    worker: WorkerId,
    roots: &'h mut [&'h mut dyn Roots],
}

impl Heap {
    /// An allocation handle for `worker` whose collections trace `roots`.
    pub fn allocator<'h>(
        &'h mut self,
        worker: WorkerId,
        roots: &'h mut [&'h mut dyn Roots],
    ) -> Allocator<'h> {
        assert!(
            (worker.0 as usize) < self.workers.len(),
            "unknown worker {worker:?}"
        );
        Allocator {
            heap: self,
            worker,
            roots,
        }
    }

    /// One allocation on behalf of `worker` with a single root holder.
    pub fn alloc(
        &mut self,
        worker: WorkerId,
        roots: &mut dyn Roots,
        request: AllocRequest,
    ) -> Result<Oop, AllocError> {
        self.allocator(worker, &mut [roots]).alloc(request)
    }

    fn open_chunk(
        space: &mut Space,
        chunks: &mut Vec<Chunk>,
        attempt: Option<AttemptId>,
        words: usize,
        limit: usize,
    ) -> Option<usize> {
        let start = space.acquire(words, limit)?;
        chunks.push(Chunk {
            start,
            end: start + words,
            top: start,
            attempt,
            discarded: false,
        });
        Some(chunks.len() - 1)
    }

    /// Ordinary chunk size for the active space (see [`chunk_words_for`]).
    fn chunk_words(&self) -> usize {
        chunk_words_for(self.space.capacity(), self.config.max_words)
    }

    /// Reserves `words` for `worker` in its current chunk, a fresh chunk or a dedicated large
    /// chunk; `limit` bounds the space (its capacity before a collection, `max_words` after).
    fn reserve(&mut self, worker: WorkerId, words: usize, limit: usize) -> Option<usize> {
        let chunk_words = self.chunk_words();
        let frame = self.workers[worker.0 as usize]
            .frames
            .last_mut()
            .expect("the base frame always exists");
        if let Some(ci) = frame.chunk {
            let c = &mut self.chunks[ci];
            if c.top + words <= c.end {
                c.top += words;
                return Some(c.top - words);
            }
        }
        if words > chunk_words {
            let ci = Self::open_chunk(
                &mut self.space,
                &mut self.chunks,
                frame.attempt,
                words,
                limit,
            )?;
            let c = &mut self.chunks[ci];
            c.top = c.end;
            return Some(c.start);
        }
        let room = limit.saturating_sub(self.space.top);
        let size = frame.next_chunk_words.min(chunk_words).max(words).min(room);
        if size < words {
            return None;
        }
        let ci = Self::open_chunk(
            &mut self.space,
            &mut self.chunks,
            frame.attempt,
            size,
            limit,
        )?;
        frame.chunk = Some(ci);
        frame.next_chunk_words = (size * 2).min(CHUNK_WORDS);
        let c = &mut self.chunks[ci];
        c.top += words;
        Some(c.start)
    }

    /// Opens attempt `attempt` on `worker`: from now on its allocations go to chunks labelled
    /// with the attempt. Attempts nest (closed children, §20).
    pub fn begin_attempt(&mut self, worker: WorkerId, attempt: AttemptId) {
        self.workers[worker.0 as usize].frames.push(Frame {
            attempt: Some(attempt),
            chunk: None,
            next_chunk_words: ATTEMPT_CHUNK_WORDS,
        });
    }

    /// Closes the worker's current attempt, which must be `attempt`; its chunks keep their label
    /// until [`Heap::commit_attempt`] or [`Heap::discard_attempt`] decides their fate.
    pub fn end_attempt(
        &mut self,
        worker: WorkerId,
        attempt: AttemptId,
    ) -> Result<(), AttemptError> {
        let frames = &mut self.workers[worker.0 as usize].frames;
        if frames.len() > 1 && frames.last().is_some_and(|f| f.attempt == Some(attempt)) {
            frames.pop();
            Ok(())
        } else {
            Err(AttemptError::NotCurrent(worker))
        }
    }

    /// The attempt the worker currently allocates for, `None` in committed state.
    pub fn current_attempt(&self, worker: WorkerId) -> Option<AttemptId> {
        self.workers[worker.0 as usize]
            .frames
            .last()
            .and_then(|f| f.attempt)
    }

    fn worker_with_open(&self, attempt: AttemptId) -> Option<WorkerId> {
        self.workers
            .iter()
            .position(|w| w.frames.iter().any(|f| f.attempt == Some(attempt)))
            .map(|i| WorkerId(i as u32))
    }

    /// Relabels every chunk of `attempt` as belonging to `into` (the parent attempt, or `None`
    /// for committed state). Returns the number of chunks relabelled.
    pub fn commit_attempt(
        &mut self,
        attempt: AttemptId,
        into: Option<AttemptId>,
    ) -> Result<usize, AttemptError> {
        if let Some(w) = self.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        let mut n = 0;
        for c in self
            .chunks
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
        if let Some(w) = self.worker_with_open(attempt) {
            return Err(AttemptError::StillOpen(w));
        }
        let mut n = 0;
        for c in self
            .chunks
            .iter_mut()
            .filter(|c| c.attempt == Some(attempt) && !c.discarded)
        {
            c.discarded = true;
            n += 1;
        }
        Ok(n)
    }

    /// The attempt that allocated `oop` (`None`: committed state). A chunk-table lookup.
    pub fn attempt_of(&self, oop: Oop) -> Option<AttemptId> {
        let i = self.index(oop);
        self.chunks[chunk_of(&self.chunks, i).expect("every object lies in a chunk")].attempt
    }

    /// An attempt that is open on some worker or still owns undecided chunks, if any. An image
    /// may only be saved when this is `None` (assumption A7).
    pub fn open_attempt(&self) -> Option<AttemptId> {
        self.workers
            .iter()
            .flat_map(|w| w.frames.iter().skip(1))
            .filter_map(|f| f.attempt)
            .next()
            .or_else(|| {
                self.chunks
                    .iter()
                    .filter(|c| !c.discarded)
                    .find_map(|c| c.attempt)
            })
    }
}

impl Allocator<'_> {
    /// The worker this handle allocates for.
    pub fn worker(&self) -> WorkerId {
        self.worker
    }

    /// The heap, for stores into freshly allocated objects.
    pub fn heap(&mut self) -> &mut Heap {
        self.heap
    }

    /// Allocates one object. Pointer slots are filled with `nil`, bytes and words with zero;
    /// IDENT_HASH comes from the worker's stream, never from the address (§2.2).
    ///
    /// May collect (when the space is full, or always in `gc_stress` mode), so every oop the
    /// caller still needs must be reachable from the handle's roots: the interpreter spills its
    /// registers into the frame before allocating.
    pub fn alloc(&mut self, request: AllocRequest) -> Result<Oop, AllocError> {
        debug_assert!(
            !mt_core::no_alloc::is_active(),
            "settlement must never allocate (§27.6.8): a {:?} heap allocation inside a NoAllocZone",
            request.alloc_class
        );
        if request.len > MAX_LEN {
            return Err(AllocError::LengthTooLarge(request.len));
        }
        let header = header_words(request.len);
        let total = header + body_words(request.format, request.len);
        let heap = &mut *self.heap;
        if let Some(f) = &mut heap.fault
            && f.class == request.alloc_class
        {
            if f.remaining == 0 {
                heap.fault = None;
                return Err(AllocError::InjectedFault(request.alloc_class));
            }
            f.remaining -= 1;
        }
        if heap.config.gc_stress {
            heap.collect(self.roots);
        }
        let capacity = heap.space.capacity();
        let start = match heap.reserve(self.worker, total, capacity) {
            Some(s) => s,
            None => {
                heap.collect(self.roots);
                let limit = heap.config.max_words;
                match heap.reserve(self.worker, total, limit) {
                    Some(s) => s,
                    None => {
                        return Err(AllocError::OutOfMemory {
                            requested_words: total,
                            capacity_words: heap.space.capacity(),
                        });
                    }
                }
            }
        };
        let hash = heap.workers[self.worker.0 as usize].next_hash();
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
        let fill = if request.format.holds_oops() {
            heap.nil.raw()
        } else {
            0
        };
        let words = &mut heap.space.words;
        words[start] = h0.raw();
        words[start + 1] = Header1::new(hash, request.tag).raw();
        if header > HEADER_WORDS {
            words[start + 2] = request.len as u64;
        }
        words[start + header..start + total].fill(fill);
        let k = request.alloc_class.index();
        heap.alloc_stats.count[k] += 1;
        heap.alloc_stats.words[k] += total as u64;
        Ok(heap.space.address(start))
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
        let record = *self
            .heap
            .classes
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
        })
    }
}
