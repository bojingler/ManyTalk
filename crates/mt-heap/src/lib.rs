//! Object memory: semispaces with per-worker allocation chunks, object formats, a stop-the-world
//! copying collector, the safepoint handshake primitive, lazy object IDs in a side table and image
//! save/restore.
//!
//! Specification: §1 (branch and completion bits of every object, §1.3 completion), §2 (§2.1
//! stable IDs, §2.2 definitive identity hashes at allocation, §2.5 reservation of IDs), §3.2
//! (reference reads and writes are whole-word operations), §29 (one tracing domain, roots
//! registered by their holders, "a stop-the-world moving collector is sufficient"). ADR-001 fixes
//! the header words, the hash stream and the ID design; ADR-005 the image format; ADR-006 hooks 2
//! and 11 the per-attempt allocation chunks and the `Roots` trait that logs, witnesses and
//! checkpoints will implement.
//!
//! # Invariants maintained
//!
//! - **Addresses are virtual.** A reference is `base + 8 · word_index` into the active
//!   semispace; the two semispaces have different bases, so every collection relocates every
//!   reference and no oop ever denotes a machine address (ADR-006 hook 10). Image restore
//!   relocates once more into a heap at whatever base the loader chooses.
//! - **H1 is never derived from an address.** The identity hash comes from the worker's
//!   xorshift64* stream at allocation and is copied verbatim by the collector and the image; for
//!   a value, [`Heap::complete_value`] overwrites it once with the semantic hash and sets the tag
//!   to [`Tag::VALUE`] (ADR-001, §1.1).
//! - **IDs are issued once.** The 48-bit counter only moves forward, block remainders are
//!   abandoned, and [`IdTable`] keys are weak: the collector rewrites the key of a moved object
//!   and drops the entry of a dead one, so an ID is never re-issued and never resurrected.
//!   Exhaustion is [`IdExhausted`], never a wrap (§2.1).
//! - **Every object lies in exactly one chunk**, labelled with the attempt that was current when
//!   the chunk was opened; the collector preserves the partition, [`Heap::discard_attempt`]
//!   makes a chunk's objects unreachable for the next collection and references into discarded
//!   chunks are cleared to `nil` (counted in [`GcStats::discarded_refs_cleared`]).
//! - **Nothing moves outside a safepoint epoch.** [`Heap::collect`] opens an epoch on the
//!   [`Safepoint`], waits for every worker's acknowledgement (M1: the caller is the only worker
//!   and acknowledges by calling), moves, and releases.
//!
//! # Why a semispace copying collector in M1
//!
//! §29 says a stop-the-world moving collector is sufficient; the `toy-heap` spike validated
//! exactly this design (hash and ID stability across relocation, 1.6 ms per 100 k live objects)
//! and Cheney's algorithm needs no mark stack, no free lists and no sweep. The price is 2× address
//! space (virtual here) and a pause proportional to the live set. A mark-compact collector would
//! keep the same headers (the FORWARDED bit and the overlaying forwarding pointer are already
//! laid out for it), the same `Roots` protocol and the same `IdTable` rebuild, but needs the GC
//! mark bit and a sliding compaction order; a generational collector adds a write barrier at the
//! one access barrier of ADR-002 (every store already goes through it), a remembered set as an
//! extra root source, and a mostly non-moving old space, which would also stop rebuilding the
//! `IdTable` entries of long-lived ID-bearing objects such as processes.
//!
//! # Physical accessors
//!
//! [`Heap::slot`], [`Heap::set_slot`] and the byte and word accessors are the *physical* storage
//! operations. They check bounds and nothing else: the authority barrier of ADR-002 sits above
//! them in `mt-authority`/`mt-interp` and must be the only caller from interpreter code.
//! Reflection and managed native access go through the same barrier, never through these.
// This crate owns raw heap access. Every `unsafe` block carries a `// SAFETY:` comment (ADR-007).
#![allow(unsafe_code)]

mod alloc;
mod classes;
mod gc;
pub mod guard;
mod ids;
mod image;
mod safepoint;
mod space;

pub use alloc::{AllocError, AllocRequest, AllocStats, Allocator, AttemptError, MAX_LEN};
pub use classes::{ClassRecord, ClassTable, ClassTableError, ImmediateClasses};
pub use gc::{GcStats, RootSet, Roots};
pub use ids::{ID_BLOCK, IdExhausted, IdGenerator, IdTable, feistel48, feistel48_inverse, mix64};
pub use image::{FORMAT_VERSION, ImageError, ImageMeta, LoadedImage, MAGIC};
pub use safepoint::Safepoint;
pub use space::{ATTEMPT_CHUNK_WORDS, CHUNK_WORDS, Chunk, HEADER_WORDS, SPACE_STRIDE};

use mt_core::{
    Branch, ClassIndex, Format, Header0, Header1, ObjectId, Oop, OopKind, Tag, WorkerId,
};

use crate::alloc::WorkerState;
use crate::space::{Shape, Space, shape_at};

#[cfg(target_endian = "big")]
compile_error!(
    "mt-heap's byte-object views assume a little-endian host: byte i of a byte object is bits 8·(i mod 8) of body word i/8, matching the little-endian image format"
);

/// Construction parameters of a [`Heap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeapConfig {
    /// Virtual base of the first semispace (non-zero multiple of 8); the second lies
    /// [`SPACE_STRIDE`] above it.
    pub base: u64,
    /// Initial capacity of a semispace in words.
    pub initial_words: usize,
    /// Largest capacity a semispace may grow to, in words (must stay below `SPACE_STRIDE / 8`).
    /// Bounds allocation; a collection may exceed it by the tails of its copy chunks.
    pub max_words: usize,
    /// Number of workers (allocation handles) to create.
    pub workers: u32,
    /// Key of the per-image ID bijection and seed of the hash streams.
    pub id_key: u64,
    /// Salt for semantic hashing (§1.7.5); kept in the image header for `mt-values`.
    pub hash_salt: u64,
    /// Collect at every allocation (stress mode).
    pub gc_stress: bool,
}

impl Default for HeapConfig {
    fn default() -> HeapConfig {
        HeapConfig {
            base: 0x0000_1000_0000_0000,
            initial_words: 1 << 20,
            max_words: 1 << 32,
            workers: 1,
            id_key: 0x4D54_6865_6170_4B31,
            hash_salt: 0x4D54_5361_6C74_3031,
            gc_stress: false,
        }
    }
}

/// A value-completion request that the header refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionError {
    /// The object is in the identity branch.
    NotValueBranch,
    /// COMPLETED was already set; a value's hash never changes afterwards (§1.7.5).
    AlreadyCompleted,
}

impl std::fmt::Display for CompletionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CompletionError::NotValueBranch => "the object is not in the value branch",
            CompletionError::AlreadyCompleted => "the value is already completed",
        })
    }
}

impl std::error::Error for CompletionError {}

/// Where failed allocations are injected: the `remaining`-th next allocation of `class` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaultPoint {
    pub(crate) class: mt_core::AllocationClass,
    pub(crate) remaining: u64,
}

/// The object memory: two semispaces, the chunk table, per-worker allocation state, the class
/// table, the identity domain (`IdTable` and generator) and the safepoint.
pub struct Heap {
    pub(crate) space: Space,
    pub(crate) spare: Space,
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) workers: Vec<WorkerState>,
    pub(crate) nil: Oop,
    pub(crate) image_root: Oop,
    pub(crate) classes: ClassTable,
    pub(crate) ids: IdTable,
    pub(crate) spare_ids: IdTable,
    pub(crate) idgen: IdGenerator,
    pub(crate) safepoint: Safepoint,
    pub(crate) stats: GcStats,
    pub(crate) alloc_stats: AllocStats,
    pub(crate) fault: Option<FaultPoint>,
    pub(crate) config: HeapConfig,
}

impl Heap {
    /// An empty heap.
    ///
    /// # Panics
    ///
    /// Panics when `config.base` is zero or misaligned, when `max_words · 8` reaches
    /// [`SPACE_STRIDE`], or when `workers` is zero.
    pub fn new(config: HeapConfig) -> Heap {
        assert!(
            (config.max_words as u64).saturating_mul(8) < SPACE_STRIDE,
            "a semispace must fit below SPACE_STRIDE"
        );
        assert!(config.workers > 0, "at least one worker");
        let mut heap = Heap {
            space: Space::new(config.base, config.initial_words.min(config.max_words)),
            spare: Space::new(config.base + SPACE_STRIDE, 0),
            chunks: Vec::new(),
            workers: Vec::new(),
            nil: Oop::NULL,
            image_root: Oop::NULL,
            classes: ClassTable::default(),
            ids: IdTable::default(),
            spare_ids: IdTable::default(),
            idgen: IdGenerator::new(config.id_key),
            safepoint: Safepoint::new(0),
            stats: GcStats::default(),
            alloc_stats: AllocStats::default(),
            fault: None,
            config,
        };
        for _ in 0..config.workers {
            heap.add_worker();
        }
        heap
    }

    /// A heap with [`HeapConfig::default`].
    pub fn with_defaults() -> Heap {
        Heap::new(HeapConfig::default())
    }

    /// The configuration the heap was built with (`gc_stress` reflects later changes).
    pub fn config(&self) -> &HeapConfig {
        &self.config
    }

    /// Adds a worker with its own hash stream and ID block; returns its id.
    pub fn add_worker(&mut self) -> WorkerId {
        let index = u32::try_from(self.workers.len()).expect("fewer than 2^32 workers");
        let seed = self.config.id_key
            ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ mix64(self.config.hash_salt);
        self.workers.push(WorkerState::new(seed));
        self.safepoint.set_workers(self.workers.len() as u64);
        WorkerId(index)
    }

    /// Number of workers.
    pub fn worker_count(&self) -> u32 {
        self.workers.len() as u32
    }

    /// The hash salt for semantic hashing (§1.7.5), saved in the image header.
    pub fn hash_salt(&self) -> u64 {
        self.config.hash_salt
    }

    /// The `nil` object: the fill word of fresh pointer slots and of cleared references.
    /// [`Oop::NULL`] until the boot installs one.
    pub fn nil(&self) -> Oop {
        self.nil
    }

    /// Installs the `nil` object (a root).
    pub fn set_nil(&mut self, nil: Oop) {
        self.nil = nil;
    }

    /// The image root object (a root): everything an image must keep hangs off it.
    pub fn image_root(&self) -> Oop {
        self.image_root
    }

    /// Sets the image root object.
    pub fn set_image_root(&mut self, root: Oop) {
        self.image_root = root;
    }

    /// The class table.
    pub fn classes(&self) -> &ClassTable {
        &self.classes
    }

    /// The class table, mutably (its oops are traced in place by the collector).
    pub fn classes_mut(&mut self) -> &mut ClassTable {
        &mut self.classes
    }

    /// The safepoint handshake.
    pub fn safepoint(&self) -> &Safepoint {
        &self.safepoint
    }

    /// Collection statistics.
    pub fn stats(&self) -> &GcStats {
        &self.stats
    }

    /// Allocation counts and words per [`mt_core::AllocationClass`].
    pub fn alloc_stats(&self) -> &AllocStats {
        &self.alloc_stats
    }

    /// Whether every allocation first collects.
    pub fn gc_stress(&self) -> bool {
        self.config.gc_stress
    }

    /// Switches the collect-at-every-allocation stress mode.
    pub fn set_gc_stress(&mut self, on: bool) {
        self.config.gc_stress = on;
    }

    /// Makes the allocation of `class` after `after` further successful ones of that class fail
    /// with [`AllocError::InjectedFault`]; replaces any pending injection.
    pub fn inject_allocation_failure(&mut self, class: mt_core::AllocationClass, after: u64) {
        self.fault = Some(FaultPoint {
            class,
            remaining: after,
        });
    }

    /// Virtual base of the active semispace.
    pub fn base(&self) -> u64 {
        self.space.base
    }

    /// Words handed out to chunks in the active semispace (an upper bound of the live data).
    pub fn used_words(&self) -> usize {
        self.space.top
    }

    /// Capacity of the active semispace in words.
    pub fn capacity_words(&self) -> usize {
        self.space.capacity()
    }

    /// The words of the active semispace up to the chunk bump pointer, for diagnostics and tests
    /// (image comparisons); never for interpreter code.
    pub fn raw_words(&self) -> &[u64] {
        &self.space.words[..self.space.top]
    }

    /// The chunk table of the active semispace, sorted by start.
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// `true` when `oop` is a reference into the allocated part of the active semispace.
    pub fn contains(&self, oop: Oop) -> bool {
        oop.is_reference()
            && oop.raw() >= self.space.base
            && (((oop.raw() - self.space.base) >> 3) as usize) < self.space.top
    }

    #[inline]
    pub(crate) fn index(&self, oop: Oop) -> usize {
        self.space.index(oop)
    }

    #[inline]
    pub(crate) fn object(&self, oop: Oop) -> (usize, Shape) {
        let i = self.index(oop);
        (
            i,
            shape_at(&self.space.words, i)
                .expect("heap invariant: every object has a valid header"),
        )
    }

    /// The first header word.
    pub fn header0(&self, oop: Oop) -> Header0 {
        Header0::from_raw(self.space.words[self.index(oop)])
    }

    /// The second header word.
    pub fn header1(&self, oop: Oop) -> Header1 {
        Header1::from_raw(self.space.words[self.index(oop) + 1])
    }

    /// The object's format.
    pub fn format(&self, oop: Oop) -> Format {
        self.object(oop).1.format
    }

    /// The class index in the header of a heap object.
    pub fn class_index(&self, oop: Oop) -> ClassIndex {
        self.header0(oop).class_index()
    }

    /// The class index of any oop: the header for a reference, the class table's immediate
    /// classes for immediates, `None` for the null word, the deferred pattern and unset
    /// immediate classes.
    pub fn class_index_of(&self, oop: Oop) -> Option<ClassIndex> {
        let imm = self.classes.immediates();
        match oop.kind() {
            OopKind::Reference => Some(self.class_index(oop)),
            OopKind::SmallInteger => imm.small_integer,
            OopKind::Character => imm.character,
            OopKind::SmallFloat => imm.small_float,
            OopKind::Null | OopKind::Deferred => None,
        }
    }

    /// Element count in the unit of the format (oops, words or bytes).
    pub fn len(&self, oop: Oop) -> usize {
        self.object(oop).1.len
    }

    /// Total words the object occupies, headers included.
    pub fn object_words(&self, oop: Oop) -> usize {
        self.object(oop).1.total_words()
    }

    /// The branch (§1).
    pub fn branch(&self, oop: Oop) -> Branch {
        self.header0(oop).branch()
    }

    /// COMPLETED (§1.3).
    pub fn is_completed(&self, oop: Oop) -> bool {
        self.header0(oop).completed()
    }

    /// The ownership tag in H1.
    pub fn tag(&self, oop: Oop) -> Tag {
        self.header1(oop).tag()
    }

    /// Rewrites the ownership tag (registration and lease consolidation, ADR-002; runs under
    /// the quiescence handshake there).
    pub fn set_tag(&mut self, oop: Oop, tag: Tag) {
        let i = self.index(oop) + 1;
        self.space.words[i] = Header1::from_raw(self.space.words[i]).with_tag(tag).raw();
    }

    /// The identity hash (§2.2); for a completed value its semantic hash.
    pub fn ident_hash(&self, oop: Oop) -> u32 {
        self.header1(oop).ident_hash()
    }

    /// Completes a value (§1.3): sets COMPLETED, stores the semantic hash computed by
    /// `mt-values` as IDENT_HASH and tags the object [`Tag::VALUE`] (ADR-001, ADR-002).
    pub fn complete_value(&mut self, oop: Oop, semantic_hash: u32) -> Result<(), CompletionError> {
        let i = self.index(oop);
        let h0 = Header0::from_raw(self.space.words[i]);
        if h0.branch() != Branch::Value {
            return Err(CompletionError::NotValueBranch);
        }
        if h0.completed() {
            return Err(CompletionError::AlreadyCompleted);
        }
        self.space.words[i] = h0.with_completed(true).raw();
        self.space.words[i + 1] = Header1::new(semantic_hash, Tag::VALUE).raw();
        Ok(())
    }

    fn body(&self, oop: Oop, wants: &[Format], index: usize) -> usize {
        let (i, shape) = self.object(oop);
        assert!(
            wants.contains(&shape.format),
            "{oop:?} has format {:?}, not one of {wants:?}",
            shape.format
        );
        assert!(
            index < shape.len,
            "index {index} out of bounds for {oop:?} of length {}",
            shape.len
        );
        i + shape.body_offset
    }

    /// Reads oop slot `index` of a pointer, compiled-code or weak object.
    ///
    /// # Panics
    ///
    /// Panics on a wrong format or an index out of bounds.
    #[inline]
    pub fn slot(&self, oop: Oop, index: usize) -> Oop {
        let b = self.body(
            oop,
            &[Format::Pointers, Format::CompiledCode, Format::Weak],
            index,
        );
        Oop::from_raw(self.space.words[b + index])
    }

    /// Writes oop slot `index`.
    ///
    /// # Panics
    ///
    /// Panics on a wrong format, an index out of bounds or a deferred reference (never produced
    /// before stage 7).
    #[inline]
    pub fn set_slot(&mut self, oop: Oop, index: usize, value: Oop) {
        debug_assert!(
            !value.is_deferred(),
            "no deferred reference may be stored before stage 7"
        );
        let b = self.body(
            oop,
            &[Format::Pointers, Format::CompiledCode, Format::Weak],
            index,
        );
        self.space.words[b + index] = value.raw();
    }

    /// Reads raw word `index` of a word object.
    pub fn word(&self, oop: Oop, index: usize) -> u64 {
        let b = self.body(oop, &[Format::Words], index);
        self.space.words[b + index]
    }

    /// Writes raw word `index` of a word object.
    pub fn set_word(&mut self, oop: Oop, index: usize, value: u64) {
        let b = self.body(oop, &[Format::Words], index);
        self.space.words[b + index] = value;
    }

    /// Reads byte `index` of a byte object.
    pub fn byte(&self, oop: Oop, index: usize) -> u8 {
        let b = self.body(oop, &[Format::Bytes], index);
        (self.space.words[b + index / 8] >> (8 * (index % 8))) as u8
    }

    /// Writes byte `index` of a byte object.
    pub fn set_byte(&mut self, oop: Oop, index: usize, value: u8) {
        let b = self.body(oop, &[Format::Bytes], index);
        let w = &mut self.space.words[b + index / 8];
        let shift = 8 * (index % 8);
        *w = (*w & !(0xFF << shift)) | ((value as u64) << shift);
    }

    /// The bytes of a byte object.
    ///
    /// # Panics
    ///
    /// Panics when `oop` is not a byte object.
    pub fn bytes(&self, oop: Oop) -> &[u8] {
        let (i, shape) = self.object(oop);
        assert_eq!(shape.format, Format::Bytes, "{oop:?} is not a byte object");
        let words = &self.space.words[i + shape.body_offset..i + shape.total_words()];
        // SAFETY: `u8` has alignment 1 and no invalid bit patterns; the view covers exactly the
        // `words.len() * 8` initialised bytes owned by `words` and borrows them for the same
        // lifetime, so no aliasing or validity rule is violated. Byte order within a word is the
        // host's, pinned to little-endian by the `compile_error!` above.
        let all =
            unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), words.len() * 8) };
        &all[..shape.len]
    }

    /// The bytes of a byte object, mutably.
    ///
    /// # Panics
    ///
    /// Panics when `oop` is not a byte object.
    pub fn bytes_mut(&mut self, oop: Oop) -> &mut [u8] {
        let (i, shape) = self.object(oop);
        assert_eq!(shape.format, Format::Bytes, "{oop:?} is not a byte object");
        let words = &mut self.space.words[i + shape.body_offset..i + shape.total_words()];
        // SAFETY: as in `bytes`; the unique borrow of `words` is handed on as a unique borrow of
        // the same memory, so nothing else can observe the bytes while the view lives.
        let all = unsafe {
            std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), words.len() * 8)
        };
        &mut all[..shape.len]
    }

    /// Copies `data` into a byte object of exactly `data.len()` bytes.
    ///
    /// # Panics
    ///
    /// Panics on a length mismatch or a wrong format.
    pub fn set_bytes(&mut self, oop: Oop, data: &[u8]) {
        self.bytes_mut(oop).copy_from_slice(data);
    }

    /// The object ID, assigned on first request (§2.1, §2.5): the worker takes a counter block,
    /// the value goes through the keyed bijection, the result is recorded in the `IdTable` and
    /// HAS_ID is set. Repeated requests answer the same ID.
    pub fn object_id(&mut self, worker: WorkerId, oop: Oop) -> Result<ObjectId, IdExhausted> {
        let i = self.index(oop);
        let h0 = Header0::from_raw(self.space.words[i]);
        if h0.has_id() {
            return Ok(self.ids.get(oop).expect("HAS_ID implies an IdTable entry"));
        }
        let counter = self.workers[worker.0 as usize].next_counter(&mut self.idgen)?;
        let id = self.idgen.id_of_counter(counter);
        self.space.words[i] = h0.with_has_id(true).raw();
        assert!(
            self.ids.insert(oop, id),
            "a fresh ID for an object without HAS_ID"
        );
        Ok(id)
    }

    /// The object ID if one was assigned; never assigns.
    pub fn peek_id(&self, oop: Oop) -> Option<ObjectId> {
        self.ids.get(oop)
    }

    /// `true` when the object has an ID (HAS_ID).
    pub fn has_id(&self, oop: Oop) -> bool {
        self.header0(oop).has_id()
    }

    /// The side table of object IDs (diagnostics: "how many objects have IDs").
    pub fn id_table(&self) -> &IdTable {
        &self.ids
    }

    /// The ID generator (high-water mark and key).
    pub fn id_generator(&self) -> &IdGenerator {
        &self.idgen
    }

    /// The ID generator, mutably (only [`IdGenerator::advance_high_water_mark`] is mutating).
    pub fn id_generator_mut(&mut self) -> &mut IdGenerator {
        &mut self.idgen
    }

    /// Hash-stream state of a worker (saved with the image; tests compare it across restore).
    pub fn hash_stream_state(&self, worker: WorkerId) -> u64 {
        self.workers[worker.0 as usize].hash_state()
    }
}
