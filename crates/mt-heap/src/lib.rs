//! Object memory: two semispaces of atomic words shared by every worker, per-worker allocation
//! chunks (TLABs), object formats, a stop-the-world copying collector under the safepoint
//! handshake, lazy object IDs in a side table and image save/restore.
//!
//! Specification: §1 (branch and completion bits of every object, §1.3 completion), §2 (§2.1
//! stable IDs, §2.2 definitive identity hashes at allocation, §2.5 reservation of IDs), §3.2
//! (reference reads and writes are whole-word operations), §3.3 (sequential consistency of
//! ordinary shared accesses: the SeqCst accessors of shared cells), §5.3 (workers are a
//! scheduling detail), §29 (one tracing domain, roots registered by their holders, "a
//! stop-the-world moving collector is sufficient"). ADR-001 fixes the header words, the hash
//! stream and the ID design; ADR-005 the image format; ADR-006 hooks 2 and 11 the per-attempt
//! allocation chunks and the `Roots` trait; ADR-011 A.2 (steps 1–8) the shared heap of M2
//! slice 2 as built here, with the spike `spikes/multi-worker-heap` as its evidence.
//!
//! # Shape (M2 slice 2)
//!
//! - [`SharedHeap`] is the object memory every worker shares behind an `Arc`: the two
//!   semispaces (`Space`, reserved at `max_words` each; the words never move), the chunk
//!   table, the class table, `nil` and the image root, the identity domain, statistics, the GC
//!   threshold and the handshake words. Every physical accessor takes `&self`.
//! - [`Heap`] is the per-worker handle — the ADR's `WorkerHeap` — that every `&mut Heap` in the
//!   interpreter and primitive signatures denotes: the worker's TLAB and attempt frames, its
//!   identity-hash stream, its ID block, its allocation statistics and its [`WorkerSlot`]. It
//!   dereferences to the shared heap, so reads and writes go through `&self` accessors and
//!   allocation through [`Heap::alloc_with`]. One handle per worker thread (`Send`, not `Sync`).
//! - [`Heap::new`] creates the shared heap with `config.workers` slots and attaches worker 0;
//!   [`SharedHeap::attach`] hands out the other handles.
//!
//! # Invariants maintained
//!
//! - **Addresses are virtual.** A reference is `base + 8 · word_index` into one of the two
//!   semispaces (their bases differ by [`SPACE_STRIDE`]), so every collection relocates every
//!   reference and no oop ever denotes a machine address (ADR-006 hook 10). Image restore
//!   relocates once more into a heap at whatever base the loader chooses.
//! - **H1 is never derived from an address.** The identity hash comes from the worker's
//!   xorshift64* stream at allocation and is copied verbatim by the collector and the image; for
//!   a value, [`SharedHeap::complete_value`] overwrites it once with the semantic hash and sets
//!   the tag to [`Tag::VALUE`] (ADR-001, §1.1).
//! - **The reference-free mark is sound** (ADR-016 §2, the ADR-001 amendment): only
//!   [`SharedHeap::complete_value`] sets FORMAT bit 14, on a value whose slots are immediates,
//!   `nil` or marked values (byte and word values always), in one pass over the slots; nothing
//!   clears it, the collector copies it with H0, and the image loader rejects a mark the slots
//!   do not support. The boundary engine and the failure encoder rely on it to skip the walk.
//! - **IDs are issued once.** The 48-bit counter only moves forward, block remainders are
//!   abandoned, and [`IdTable`] keys are weak: the collector rewrites the key of a moved object
//!   and drops the entry of a dead one, so an ID is never re-issued and never resurrected.
//!   Exhaustion is [`IdExhausted`], never a wrap (§2.1). The table and the generator sit behind
//!   mutexes (first assignment is rare); the block stays per worker.
//! - **Every object lies in exactly one chunk**, labelled with the attempt that was current when
//!   the chunk was opened; the collector preserves the partition, [`Heap::discard_attempt`]
//!   makes a chunk's objects unreachable for the next collection and references into discarded
//!   chunks are cleared to `nil` (counted in [`GcStats::discarded_refs_cleared`]). A worker's
//!   current chunk top is private between safepoints and published at every safepoint, refill
//!   and detach, so the table is exact whenever the world is stopped. A request marked
//!   [`AllocRequest::outside_attempt`] (slice M5.0; ADR-019 C.6) draws from the worker's
//!   committed frame, the bottom of its attempt stack, whatever attempt is open: what the runtime
//!   allocates inside an attempt for later than it (an interned Symbol, the `Context` of an
//!   older frame, the reserved `TransactionFailure`, an export's description, §16.1, §17.2,
//!   §19.9) is committed state from its allocation on. An attempt is attached to the worker that
//!   runs its process only while it runs (`mt_interp`'s executor, ADR-019 B.8), and its record
//!   tells its own allocations by the address ranges [`Heap::attempt_chunk_ranges`] answers,
//!   read again when [`Heap::attempt_stamp`] changes — a new chunk, a collection, another
//!   worker (slice WS-T1.1).
//! - **Nothing moves outside a round of the handshake.** A collection is led by the worker whose
//!   allocation found the space above the threshold (or by [`Heap::collect`]); every other
//!   worker is parked or held with its roots lent before anything is copied (`handshake`).
//!   [`Heap::quiesce`] is the same round without a collection, for authority quiescence
//!   (ADR-002) and image save.
//! - **Reads and plain writes are single-word atomic** (§3.2) in safe code: `Relaxed` loads and
//!   stores of `AtomicU64` words, which compile to plain loads and stores. Shared cells use the
//!   SeqCst accessors ([`SharedHeap::slot_seqcst`], [`SharedHeap::set_slot_seqcst`],
//!   [`SharedHeap::compare_exchange_slot`]) that the versioned-cell protocol of
//!   `mt_authority::shared` builds on (§3.3).
//! - **A collection proves which tags no live object carries** (ADR-022 J row 5, slice WS-A12.3;
//!   [`census`]): the runtime registers [`CollectionHooks`] once
//!   ([`SharedHeap::set_collection_hooks`]); a collection whose hooks ask for it notes every
//!   survivor's H1 tag in a [`TagCensus`] and hands it to them inside its round, where the
//!   authority tables reissue the retired tags it proves absent (`mt_authority::TagReissue`).
//!   H1's tag is copied verbatim and nothing else writes a retired tag, so the proof holds until
//!   the tag is issued again.
//! - **A weak object's referents are treated as its own tag decides** (ADR-023 B.2, C, D.6; slice
//!   WS-W2.1, runtime layout version 10; [`weak`]): at each collection a weak object of tag 0 (the
//!   runtime's tables) loses every referent nothing else reaches, one of tag 1, region 0, a
//!   shared region, a lent region or a lease's storage, or of an owner inside a transaction
//!   attempt keeps all of them for that collection, and every other — a private region's, an
//!   escrowed, retired or discarded one's — loses its identity referents nothing else reaches and
//!   keeps its values; the runtime's hooks answer the policy ([`CollectionHooks::weak_policy`]),
//!   and a loaded image holds every weak object strongly but the runtime's. A reference into a
//!   discarded chunk is cleared, weak or strong (§28.4).
//! - **An ephemeron keeps its value part only while its key is reached from elsewhere** (ADR-023
//!   D.1, D.4; slice WS-W2.2, format kind 5 at runtime layout version 10; [`ephemeron`]): the
//!   policy decides it by its tag as it decides a weak object, and a collection runs the indexed
//!   fixpoint over the others — deferred by its key, released when the copy reaches the key,
//!   cleared, key and value part to `nil`, when nothing but ephemerons' value parts did — and over
//!   the ephemeron roots the runtime's holders name while they are traced, whose fates each holder
//!   learns after the copy ([`EphemeronRootHolder`]). Completion refuses an ephemeron: it is
//!   never a value's.
//!
//! # Physical accessors
//!
//! [`SharedHeap::slot`], [`SharedHeap::set_slot`] and the byte and word accessors are the
//! *physical* storage operations. They check bounds and nothing else: the authority barrier of
//! ADR-002 sits above them in `mt-authority`/`mt-interp` and must be the only caller from
//! interpreter code. Reflection and managed native access go through the same barrier, never
//! through these.
// This crate owns raw heap access. Every `unsafe` block carries a `// SAFETY:` comment (ADR-007).
#![allow(unsafe_code)]

pub mod admitted;
mod alloc;
// ADR-034 A.9, B.2, C.4, C.5 (slice WS-RC3): the compaction on Windows' reservation arm — the side
// tables' reservation, its commit ahead and decommit, the refusals —, run on that arm alone.
#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
mod arm_tests;
// ADR-034 B, C (slices WS-RC2, WS-RC2d): `auto`'s test, bound, switch and return, the requested
// compaction, the fixed heap under `always`.
#[cfg(test)]
mod auto_tests;
mod background;
// ADR-033 B.8 (slice WS-Z0): the test that no store bypasses the store site, a never-shipped
// feature.
#[cfg(feature = "barrier-verify")]
pub mod barrier_verify;
pub mod census;
// ADR-034 C.6 (the administrator's decisions D124, D125; slice WS-RC4): the commit charge held
// within the ceiling on Windows' reservation arm — the arithmetic, tested on every platform.
#[cfg(any(test, all(windows, not(feature = "zeroed-semispaces"))))]
mod charge;
mod classes;
mod clean_stop;
// ADR-034 A (slice WS-RC1): the sliding compaction, `--gc-compact always`.
pub mod compact;
// ADR-034 E.4 (slice WS-RC1): the compaction against the layout oracle and `Copier`, its seeded
// defects.
#[cfg(test)]
mod compact_tests;
pub mod count_up;
// ADR-032 A.2 (slices WS-R1P.1, WS-R1P.2): the serial copy, the tests' oracle, compiled for the
// tests and the never-shipped feature `copier-oracle` alone: since slice WS-R1P.2 no shipped
// build copies with it, Windows' reservation arm included (F item 4).
#[cfg(any(test, feature = "copier-oracle"))]
mod copier;
pub mod ephemeron;
mod gc;
// ADR-033 stage C (the administrator's decisions D133, D135, D136; slices WS-Z5, WS-FC1): the
// frozen code region, its rule, and the measuring build `frozen-census`'s count of what a region
// would keep as garbage. Compiled on every platform — on Windows since slice WS-FC2, its
// reservation arm committing the region as the load and each re-form fill it (ADR-024 B.6) —,
// chosen at the load by `HeapConfig::frozen`.
mod frozen;
// ADR-033 G.7, H.9 (the administrator's decision D136; slice WS-FC3): the frozen code region's
// re-form, its dead objects reclaimed and surviving new code folded in; its map compiled on every
// platform for the copy's signatures, the rest where the region is.
mod reform;
pub mod reshape;
// A change of layouts against its plan and against the serial copy (slice WS-LY1).
#[cfg(test)]
mod reshape_tests;
// ADR-033 stage C, H.3 (slice WS-FC4): the region under the serial oracles — `Copier` against the
// parallel copy, the layout oracle against `Copier` and the compaction against the layout oracle.
#[cfg(test)]
mod frozen_tests;
// ADR-033 G.7, H.9 (the review of the batch of slices WS-FC3 and WS-FC4): the re-form across the
// serial and the parallel copy, its mark's threads, its pause and the ceiling's trigger.
#[cfg(test)]
mod reform_tests;
// ADR-032 G.4 (slices WS-R1P.1, WS-R1P.2): the parallel copy against the oracle, `Copier`, on every
// platform.
#[cfg(test)]
mod copy_tests;
// Immediate Floats, whose words look like any address but for the tag (slice WS-SP5).
#[cfg(test)]
mod float_tests;
#[cfg(feature = "gc-census")]
pub mod gc_census;
#[cfg(feature = "gc-log")]
pub mod gc_log;
mod gc_par;
pub mod guard;
mod handshake;
mod holders;
// ADR-038 B (the administrator's decision D201; slice WS-S1): the semantic hashes' mixer, and the
// hash of a Symbol's name, which the symbol table is keyed by.
mod hash;
// ADR-032 E.10 (slice WS-K92, round GC0's M1): the idle trigger's reading of the heap and its
// collection.
mod idle;
mod ids;
mod image;
#[cfg(debug_assertions)]
pub mod issued_again;
// ADR-037 C.3, F.3 (the administrator's decisions D193, D195; slice WS-Y2): the process-local
// young space's store-side half — the store forms, the predicate, the running domain.
#[cfg(feature = "interp-stats")]
pub mod interp_stats;
mod local;
mod low_space;
// ADR-039 C.1 (slice WS-M1): the hashed method dictionaries, one module for every reader and writer.
pub mod method_dictionary;
#[cfg(any(feature = "gc-log", feature = "gc-census"))]
pub mod nursery;
pub mod open_plan;
pub mod roots;
pub mod rule;
mod run_limit;
// ADR-034 E.4 (slice WS-RC0): the layout oracle against the copy and its seeded defects.
#[cfg(test)]
mod settings_tests;
// ADR-034 A.4 as amended (the administrator's decision D132; slice WS-RC6): the shadow slides —
// the plan's cut, the pool, the slides into buffers and their copies back — against the layout
// oracle, and their seeded defects.
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod slide_tests;
#[cfg(test)]
mod stand_in_tests;
// ADR-034 E.4 (slice WS-RC0): the layout oracle, a serial sliding compaction, for the tests and
// the never-shipped feature `heap-verify` alone.
#[cfg(any(test, feature = "heap-verify"))]
pub mod slide_oracle;
mod space;
// ADR-033 B (the owner's decision D101; slice WS-Z0): the store site, a no-op in every shipped
// build.
mod store_site;
mod stretches;
// ADR-038 (the administrator's decision D201; slice WS-S1): the image's symbol table, hashed — the
// probe, the insertion and the rehash every interning path shares, and the loader's validation.
pub mod symbols;
// ADR-038 E (slice WS-S1): the symbol table's forcing tests, each at the size it forces itself.
#[cfg(test)]
mod symbol_tests;
#[cfg(test)]
mod turn_tests;
// ADR-034 E.4, ADR-033 D.4 (slice WS-RC0): the heap verifier, for the tests and the never-shipped
// feature `heap-verify` alone.
#[cfg(any(test, feature = "heap-verify"))]
pub mod verify;
pub mod weak;

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};

pub use alloc::{
    AllocError, AllocRequest, AllocStats, Allocator, AttemptError, AttemptStamp, MAX_LEN,
};
pub use census::{CollectionHooks, FIRST_CENSUSED_TAG, TagCensus};
pub use classes::{
    CLASS_CAPACITY, ClassRecord, ClassTable, ClassTableError, ImmediateClasses, RawRule,
};
pub use clean_stop::HeldGate;
pub use compact::Compaction;
pub use ephemeron::{EphemeronRootHolder, EphemeronRoots, SettledEphemeronRoot};
#[cfg(feature = "level0-bound")]
pub use gc::LEVEL0_BOUND_IN_GC;
pub use gc::{
    CollectionCounts, GcStats, PAUSE_BOUNDS, PAUSE_BUCKETS, RootSet, Roots, TRIGGERS, Trigger,
    Visit,
};
pub use gc_par::{CopyPool, MAX_COPY_THREADS};
pub use handshake::{ATTN_GATE, ATTN_SAFEPOINT, ATTN_STACK, ATTN_STOP, StopSleeps, WorkerSlot};
pub use hash::{SYMBOL_DOMAIN, SemanticMixer, symbol_hash};
pub use holders::{Held, Reached};
pub use idle::{IdleCollected, IdleReading};
pub use ids::{ID_BLOCK, IdExhausted, IdGenerator, IdTable, feistel48, feistel48_inverse, mix64};
pub use image::{FORMAT_VERSION, ImageError, ImageMeta, LoadedImage, MAGIC};
pub use local::{
    BOUND_BUDGETS, ByFlag, DEFAULT_BUDGET_WORDS, DOMAINS_RESERVED, DomainId, Engaged,
    FOOTPRINT_BUDGETS, FreezeCause, GRANULE_SHIFT, GRANULE_WORDS, LINE_WORDS, LOCAL_SPACE,
    LocalCollection, LocalConfig, LocalCounters, LocalForm, LocalRefused, LocalRoots,
    MAX_LOCAL_WORDS, MIN_BUDGET_WORDS, OWNER_DOMAIN, OWNER_FROZEN, OWNER_LX, POISON, ProcessRoots,
    SLOW_COLLECTION_NS, StackMark, StoreForm, TOP_ROWS, Unengaged, local_slow_paths,
    note_native as local_note_native, report_from_env as local_report_from_env, with_local_config,
};
pub use low_space::{
    CRITICAL_FREE, CRITICAL_LEAVE, CRITICAL_ROW, LOW_ENTER, LOW_LEAVE, LowSpaceMark,
    LowSpaceReading, LowSpaceState,
};
pub use reshape::{Limit, Room, Short, Walked};
pub use roots::{
    RecordDifference, RootRecord, TEST_BUILD, VisitRecords, VisitsDiffer, check_visits,
};
pub use rule::RuleClock;
pub use run_limit::OVERSHOOT_WORDS as RUN_LIMIT_OVERSHOOT_WORDS;
pub use space::{
    ATTEMPT_CHUNK_WORDS, CHUNK_WORDS, Chunk, HEADER_WORDS, LEVEL0_CHUNK_WORDS, MEMBER_CHUNK_WORDS,
    NESTED_CHUNK_WORDS, SPACE_SHIFT, SPACE_STRIDE,
};
pub use stretches::{StretchWalk, Stretches};
pub use weak::{
    AttemptOwner, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment, note_inside_attempt,
    reserved_treatment,
};

use mt_core::{
    Branch, ClassIndex, Format, Header0, Header1, ObjectId, Oop, OopKind, Tag, WorkerId,
};

use crate::alloc::{Several, WorkerState};
use crate::gc::Cause;
use crate::handshake::{Handshake, Place, RoundKind};
use crate::space::{ChunkTable, Shape, Space, View};
use crate::store_site::Overwritten;

/// Whether this build compiles the serial copy as the collector's oracle (ADR-032 A.2): the
/// measuring feature `copier-oracle` (never shipped), where `HeapConfig::copy_threads` 0 selects it
/// for every copy of a heap. `manytalk` accepts `--gc-threads 0` only then.
pub const COPIER_ORACLE: bool = cfg!(feature = "copier-oracle");

/// The live words past which a heap creates its copy threads, by default (ADR-032 B.4: 32 MiB,
/// about 11 ms of serial copy at 0.33 ms per MB; a judgement):
/// [`HeapConfig::copy_threads_at_live_words`].
pub const COPY_THREADS_AT_LIVE_WORDS: usize = (32 << 20) / 8;

#[cfg(target_endian = "big")]
compile_error!(
    "mt-heap's byte-object views assume a little-endian host: byte i of a byte object is bits 8·(i mod 8) of body word i/8, matching the little-endian image format"
);

/// The heap's shared locks — the chunk table's, the open labels' — try before they block
/// (`mt_core::sync::lock`; ADR-021 E.4 d as built, slice WS-A11.2).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mt_core::sync::lock(mutex)
}

/// The spaces [`SharedHeap`]'s `locate` tells apart by one mask: the two semispaces and (ADR-033
/// stage C, G.2; slice WS-FC1 on macOS and Linux, WS-FC2 on Windows) the frozen code region at
/// `base + 2·SPACE_STRIDE` and an empty fourth, so that the mask is two bits (`& 3`) where it is
/// one — whether a heap forms the region or not (`HeapConfig::frozen`).
const SPACES: usize = 4;
/// The frozen region's place among the spaces (ADR-033 stage C, G.2).
pub(crate) const REGION: usize = 2;
/// What `locate` accepts above a heap's base: its two semispaces' strides and the frozen region's
/// (ADR-033 stage C, G.2). Public for the JIT's compiled `locate` (ADR-036 B.7), which keeps the
/// same check in code compiled without `--low-latency`; code compiled under it, and the heap's own
/// `locate`, accept space 3 too ([`HEAP_SPAN`]).
pub const LOCATE_SPAN: u64 = 3 * SPACE_STRIDE;
/// What the heap's `locate` accepts above its base since slice WS-Y3 (ADR-037 A.4): the four
/// spaces, space 3's local chunks among them; compiled code under `--low-latency` too.
pub const HEAP_SPAN: u64 = SPACES as u64 * SPACE_STRIDE;

/// The collections `MANYTALK_GC_STRESS` (`HeapConfig::gc_stress`,
/// [`SharedHeap::set_gc_stress_every`]) forced in this process, counted in the allocation's stress
/// branch alone, which runs only under the setting (ADR-036 J1c; the re-review of ae6551b6):
/// `MANYTALK_JIT_STATS` reports it as `gc_stress`, so that a run that claims GC stress shows it
/// took effect.
static GC_STRESS_COLLECTIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The collections `MANYTALK_GC_STRESS` forced in this process so far (`MANYTALK_JIT_STATS`'
/// `gc_stress`).
pub fn gc_stress_collections() -> u64 {
    GC_STRESS_COLLECTIONS.load(Ordering::Relaxed)
}

/// Counts one collection GC stress forced (the allocation's stress branch).
fn count_gc_stress_collection() {
    GC_STRESS_COLLECTIONS.fetch_add(1, Ordering::Relaxed);
}

/// Whether the build observes every reference store at the store site (ADR-033 B.8, G.8): the test
/// builds `barrier-verify`, whose recorder logs each store, and `frozen-verify`, whose guard
/// refuses one into the frozen region. The JIT's compiled stores then leave the store to the
/// interpreter's `set_slot` (ADR-036 B.5; slice WS-J1a), so that neither test misses one; in every
/// other build the site is the no-op and a compiled store is the plain store.
pub const STORE_SITE_OBSERVED: bool =
    cfg!(any(feature = "barrier-verify", feature = "frozen-verify"));

/// What the JIT's compiled code reads of a worker's heap (ADR-036 B.3, B.7; slice WS-J1a): the
/// worker's attention word, which its polls load, and the space table its `locate` computes with
/// — the first space's base and, per space, the address of its words and of its bump pointer.
/// Taken by safe code ([`Heap::jit_view`]) and tied to the heap's borrow (`'h`): the addresses are
/// the heap's own structures, valid while the heap lives (a collection moves objects, never the
/// spaces' words or the slot), so a view cannot outlive the heap it names:
///
/// ```compile_fail
/// let view = {
///     let heap = mt_heap::Heap::new(mt_heap::HeapConfig::default());
///     heap.jit_view()
/// };
/// ```
#[derive(Clone, Copy, Debug)]
pub struct JitView<'h> {
    attention: usize,
    base: u64,
    spaces: [[usize; 2]; SPACES],
    local_owner: usize,
    local_escaped: usize,
    running_domain: u32,
    heap: std::marker::PhantomData<&'h Heap>,
}

impl JitView<'_> {
    /// The worker's attention word's address (an `AtomicU32`).
    pub fn attention(&self) -> usize {
        self.attention
    }

    /// The first space's virtual base, `locate`'s.
    pub fn base(&self) -> u64 {
        self.base
    }

    /// Per space (`locate`'s four: the two semispaces, the frozen region, an empty fourth): the
    /// address of its first word and of its bump pointer (an `AtomicUsize`, the index below which
    /// words are allocated).
    pub fn spaces(&self) -> [[usize; 2]; SPACES] {
        self.spaces
    }

    /// Space 3's owner table's first word's address (ADR-037 A.4, C.3 (ii); slice WS-Y3): a word
    /// a granule.
    pub fn local_owner(&self) -> usize {
        self.local_owner
    }

    /// Space 3's escaped bitmap's first word's address (ADR-037 A.4, C.3 (ii); slice WS-Y4): a
    /// bit per two words, an object's first word's.
    pub fn local_escaped(&self) -> usize {
        self.local_escaped
    }

    /// The worker's running domain's number (ADR-037 C.3), 0 for none.
    pub fn running_domain(&self) -> u32 {
        self.running_domain
    }
}
/// The write guard's fault (ADR-033 stage C, G.8), out of line.
#[cfg(feature = "frozen-verify")]
#[cold]
#[inline(never)]
fn region_store_fault(oop: Oop) -> ! {
    mt_core::no_alloc::disarm();
    panic!(
        "frozen-verify (ADR-033 stage C, G.8): a store into {oop:?}, an object of the frozen region"
    );
}

/// The region verifier's exit line on standard error (the test build `frozen-verify`; ADR-033
/// G.8; WS-FC4's review, m1): `manytalk` writes it as the command returns.
#[cfg(feature = "frozen-verify")]
pub fn frozen_verify_report_to_stderr() {
    eprintln!("{}", verify::region_report());
}

/// The frozen region's report as the command returns (ADR-033 stage C, H.2;
/// `MANYTALK_FROZEN_REPORT`; the measuring build `frozen-knobs`, never shipped).
#[cfg(feature = "frozen-knobs")]
pub fn frozen_report_from_env(label: &str) {
    frozen::region::report_from_env(label);
}

/// Whether this build can form the frozen code region (ADR-033 stage C, H.3; slice WS-FC1): every
/// build, a heap forming it at its image's load when [`HeapConfig::frozen`] asks — on macOS and
/// Linux since slice WS-FC1, on Windows since slice WS-FC2 (`false` there before it).
pub const FROZEN: bool = true;

/// The frozen code region of a heap, read-only ([`SharedHeap::frozen_code`]; ADR-033 stage C,
/// H.1; slice WS-FC1): what `RuntimeDiagnostics frozenCode` answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrozenCode {
    /// Whether the heap's load formed the region (`HeapConfig::frozen` on macOS and Linux).
    pub formed: bool,
    /// The region's words (G.2): the rule's selection, laid out at the load.
    pub words: usize,
    /// The region's objects.
    pub objects: usize,
    /// The outward list's slots (G.3): the region's slots that refer out of it, roots of every
    /// collection.
    pub outward_slots: usize,
    /// The nanoseconds the region itself cost the load (G.1, G.3): the rule's walk and the layout,
    /// the outward list and the region's `IdTable` entries; 0 where the load formed none.
    pub form_nanos: u64,
    /// The nanoseconds the whole load took (`Heap::load_configured`: decoding, validation, the
    /// reservation, the class table, the relocation copy and the region's cost, if any), at either
    /// setting; 0 for a heap no load made.
    pub load_nanos: u64,
    /// The re-forms of the region so far (ADR-033 G.7, H.9; slice WS-FC3).
    pub reforms: FrozenReforms,
}

/// The re-forms of a heap's frozen code region (ADR-033 G.7, H.9; the administrator's decision
/// D136; slice WS-FC3): what `RuntimeDiagnostics frozenCode` adds to the region's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrozenReforms {
    /// The re-forms done.
    pub count: u64,
    /// The re-forms a trigger asked for and the heap declined (ADR-034 B.2's test, the region's
    /// garbage counted, still failed: the collection compacted or copied as it would have).
    pub declined: u64,
    /// The words the re-forms reclaimed: the region's dead objects.
    pub reclaimed_words: u64,
    /// The words the re-forms folded: surviving new code moved into the region (H.9).
    pub folded_words: u64,
    /// The words the fold-in's rule took but the reservation could not hold, left in the
    /// semispace behind outward slots (H.9).
    pub cut_words: u64,
    /// The last re-form's words reclaimed.
    pub last_reclaimed_words: u64,
    /// The last re-form's words folded.
    pub last_folded_words: u64,
    /// The last re-form's pause by phase, in nanoseconds (H.9): the mark, the selection, the
    /// slide, the fold and the copy, the last the semispace's copy and the region's bookkeeping
    /// after it.
    pub last_phases_nanos: [u64; 5],
    /// The last re-form's whole stop, in nanoseconds.
    pub last_pause_nanos: u64,
    /// The threads that scanned an object in the last re-form's mark, and the most in one
    /// (the leader and the helpers that took the job slot's seats).
    pub last_mark_threads: u64,
    /// The most threads that scanned an object in one re-form's mark.
    pub most_mark_threads: u64,
}

impl From<&frozen::region::Reforms> for FrozenReforms {
    fn from(r: &frozen::region::Reforms) -> FrozenReforms {
        FrozenReforms {
            count: r.count,
            declined: r.declined,
            reclaimed_words: r.reclaimed_words,
            folded_words: r.folded_words,
            cut_words: r.cut_words,
            last_reclaimed_words: r.last_reclaimed_words,
            last_folded_words: r.last_folded_words,
            last_phases_nanos: r.last_phases_ns,
            last_pause_nanos: r.last_pause_ns,
            last_mark_threads: r.last_mark_threads,
            most_mark_threads: r.most_mark_threads,
        }
    }
}

/// Construction parameters of a heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeapConfig {
    /// Virtual base of the first semispace (non-zero multiple of 8); the second lies
    /// [`SPACE_STRIDE`] above it.
    pub base: u64,
    /// Initial GC threshold of a semispace in words (the "capacity"; it grows after collections).
    pub initial_words: usize,
    /// Words reserved per semispace (must stay below `SPACE_STRIDE / 8`). The reservation is
    /// virtual: pages are committed as they are touched. Bounds allocation; a collection may
    /// exceed the threshold by the tails of its copy chunks but never the reservation.
    ///
    /// On Windows, whose process heap commits a large allocation when it makes it, a semispace is
    /// address space reserved for `max_words` words and committed ahead of use (ADR-024 B.6): a
    /// carve commits up to its end and 16 MiB beyond, and a collection or an image's load commits
    /// its to-space up to the from-space's carved words before anything moves. So a heap charges
    /// the system's commit limit with what it has carved, not with its reservation; a commit the
    /// system refuses is a full space to the allocator (it collects, then reports out of memory),
    /// and to a collection's copy the process's out-of-memory report. The measuring build
    /// `zeroed-semispaces` (ADR-025 V4; never shipped) gives Windows the zeroed allocation instead,
    /// which commits both semispaces when the heap is made.
    pub max_words: usize,
    /// Number of worker slots to create (allocation handles; more can be added with
    /// [`SharedHeap::ensure_workers`]).
    pub workers: u32,
    /// Key of the per-image ID bijection and seed of the hash streams.
    pub id_key: u64,
    /// Salt for semantic hashing (§1.7.5); kept in the image header for `mt-values`.
    pub hash_salt: u64,
    /// Collect at every allocation (stress mode; a full handshake per allocation).
    pub gc_stress: bool,
    /// Both semispaces zeroed allocations, committed at once, instead of address space committed
    /// as the heap fills (ADR-027 B.2; the owner's decision D62; `manytalk --zeroed-semispaces`,
    /// the Windows build's option alone): the arm the loader's from-space takes, whose carves
    /// commit nothing ahead, at a commit charge of both semispaces from the heap's creation on —
    /// 4 GiB at the default [`max_words`](Self::max_words), ADR-024 Context item 7's price. A
    /// run-time choice, unlike the measuring feature `zeroed-semispaces` (ADR-025 V4): the test
    /// binaries keep the reservation unless a test asks. Windows' alone (D69 question 3 (a)):
    /// elsewhere a semispace is a zeroed allocation mapped lazily already.
    #[cfg(windows)]
    pub zeroed_semispaces: bool,
    /// The ceiling in words (ADR-032 E.8, the owner's decisions D92 and D94; `manytalk
    /// --heap-limit SIZE`, by default a quarter of physical memory): the heap's memory over both
    /// semispaces, so that the threshold's bound — what the live words and the budget above them
    /// may reach — is half of it, the rule adapting below it ([`RuleClock`]; E.2). `None` (the
    /// library's default): the reservation bounds the threshold. At the bound a request that does
    /// not fit after a collection is [`AllocError::OutOfMemory`], counted from the copy's top: the
    /// bound less the live words may be carved above it (ADR-032 C.3). Set it through
    /// [`HeapConfig::with_ceiling`], which reserves the ceiling per semispace (twice the bound,
    /// room for the copy's tails, E.9); the copy spends its tails from a budget, so that no
    /// interleaving overruns the to-space.
    pub ceiling_words: Option<usize>,
    /// The fixed heap in words (`manytalk --heap-fixed SIZE`; ADR-032 E.8 — ADR-031 J.2's hold of
    /// slice WS-K15, `--heap-limit` until slice WS-R1P.3): the rule inert, the threshold held as a
    /// budget of SIZE less the live words above the copy's top, and out of memory once the live
    /// words and the words carved since reach SIZE (C.3), so that its collections fall at the same
    /// words at any copy-thread count. Set it through [`HeapConfig::fixed`], which keeps
    /// [`initial_words`](Self::initial_words) at it and reserves twice it. Never with a ceiling.
    pub fixed_words: Option<usize>,
    /// How the heap rule reads time (ADR-032 E.2, E.7; [`RuleClock`]): `Off` by default — the floor
    /// and the bound alone, so that a heap no executor runs (a test's, the image builder's)
    /// collects where its allocations put it —; `manytalk`'s session sets the wall clock under the
    /// parallel executor and counts (steps and κ) under the reference executor.
    pub clock: RuleClock,
    /// Whether the heap works on its idle semispace between rounds (ADR-032 E.3, F item 3;
    /// `crate::background`): its pages touched ahead of the next copy and given back after the heap
    /// shrank, by one copy thread outside every pause. `false` by default (the library's heaps);
    /// `manytalk`'s session sets it.
    pub pages: bool,
    /// The threads a collection copies with, the leader included (ADR-032 B, D.6; slice WS-R1P.1):
    /// the stopped workers take its seats first, then the heap's copy threads. 1 by default — the
    /// copy's one-thread setting, no helper —; `manytalk`'s session fills it from `--gc-threads` or
    /// `MANYTALK_GC_THREADS`, by default with the start's count-up's knee (ADR-032 D.4; slice
    /// WS-R1P.4), or D.6's value for the machine where the count-up falls back; each collection
    /// then copies with as many as V₀'s rule allows (`copy_break_even_words`). Clamped to
    /// [`MAX_COPY_THREADS`]. An image's save and its load copy at one thread whatever it says
    /// (A.2). 0 selects the serial copy, the collector's oracle, for every copy of the heap where
    /// the oracle is compiled (the tests, the measuring feature `copier-oracle`;
    /// [`COPIER_ORACLE`]), and counts as 1 elsewhere. The start's count: since slice WS-E10.2 the
    /// count in force is `SharedHeap::copy_threads`, which `WorldStop::set_copy_threads` changes at
    /// run time, and this field stays as the session started it.
    pub copy_threads: u32,
    /// The live words of the first collection after whose round the heap creates its copy threads
    /// — as many as `copy_threads` asks beyond the stopped workers, parked between collections
    /// (ADR-032 B.4) —: [`COPY_THREADS_AT_LIVE_WORDS`] (32 MiB) by default, so that a heap smaller
    /// than that is copied by the leader and the stopped workers alone; 0 creates them with the
    /// heap (the tests that read the copy at N threads on small heaps, `manytalk`'s test knob
    /// `MANYTALK_GC_EAGER`).
    pub copy_threads_at_live_words: usize,
    /// The break-even volume V₀ in words (ADR-032 D.4; slice WS-R1P.4): the smallest copy two
    /// threads did faster than one in the session's count-up. With it each collection copies with
    /// one thread while the last copy's live words L lie below it and with min(`copy_threads`,
    /// ⌊L ÷ V₀⌋) threads above it, so that every thread has at least a break-even's worth of
    /// copying; L is an exact count (C.3), so the count follows the program, not the layout, and
    /// leaves out the symbol table's array, which no thread copies (slice WS-S3c). 0 (the default,
    /// and `--gc-threads`) copies every collection with `copy_threads`.
    pub copy_break_even_words: usize,
    /// Which full collections compact the active semispace in place instead of copying it
    /// (ADR-034 B.1; slices WS-RC1, WS-RC2, WS-RC2d; `manytalk --gc-compact WHEN`,
    /// `MANYTALK_GC_COMPACT`): [`Compaction::Auto`] by default — those whose copy fails B.2's test
    /// in touched pages, under a ceiling alone, the threshold's bound C′ from the start (B.3, the
    /// administrator's decision D116), its pages a copying heap's while E's threshold lies within
    /// the copying bound and a compacting heap's from `auto`'s switch until its return
    /// (`SharedHeap::rule_after`) —; [`Compaction::Never`], every collection copying under C/2,
    /// the heap before ADR-034; [`Compaction::Always`], every full and requested collection under
    /// C′; an image's save and the count-up's scratch heap copy under each (A.8). A heap without a
    /// ceiling, the library's default, never compacts under `auto`: its reservation bounds both
    /// methods alike.
    pub compaction: Compaction,
    /// Every copy at one thread whatever [`copy_threads`](Self::copy_threads) says, while a
    /// compaction takes the collection's threads (ADR-034 A.8, question 7; slice WS-RC1): the
    /// session sets it under the reference executor with a Level 0 form, where a copy's layout
    /// reaches Level 0's decisions (ADR-032 question 2's scope as amended) and a compaction's
    /// layout is its one-thread layout at any count. `false` by default.
    pub serial_copies: bool,
    /// Whether the image's load forms the frozen code region (ADR-033 stage C, G.1, H.3; slice
    /// WS-FC1): `false` by default — the library's heaps, the builder's (whose image a save writes,
    /// G.5), the count-up's scratch heap —; `manytalk`'s session sets it from `--gc-frozen-code` or
    /// `MANYTALK_GC_FROZEN_CODE`. Read by [`Heap::load_configured`] alone, which asserts the base
    /// aligned to `2·SPACE_STRIDE` where it is set, as the default base is (the region's address
    /// test finds the region's stride by that alignment; the review of slice WS-FC1, m1). On
    /// Windows since slice WS-FC2 ([`FROZEN`]), the region a reservation committed as it fills.
    pub frozen: bool,
    /// The frozen region's words, which a ceiling and a fixed heap count once (ADR-033 stage C,
    /// G.2): **the heap's own** — `SharedHeap`'s constructor sets it from the region the load
    /// formed, 0 without one (and always on Windows), and a caller's value is ignored (the review
    /// of slice WS-FC1, n4). Read it from [`SharedHeap::config`]. It stays the load's: since
    /// slice WS-FC3 a re-form changes the region's words (ADR-033 H.9), which the bounds read as
    /// they stand and [`SharedHeap::frozen_code`] reports.
    pub region_words: usize,
    /// Whether the session engaged the process-local young space (`--low-latency`; ADR-037 F.3,
    /// the administrator's decisions D193 (4) and D195; slice WS-Y2): `false` by default. Fixed
    /// for the heap's life; the stores of [`ByFlag`]'s form test it, the interpreter chooses its
    /// on twin by it once per dispatch, and the JIT compiles C.3's predicate under it. In slice
    /// WS-Y2 it engaged the store's predicate alone; since slice WS-Y3 it reserves space 3 and
    /// the processes of the on twin allocate there (ADR-037 A.4, B.1).
    pub low_latency: bool,
    /// Whether [`ceiling_words`](Self::ceiling_words) is the default that the program chose and not
    /// a limit that its user set (§28.3; slice WS-LY1): `false` by default. A change of a class's
    /// layout may pass a default ceiling for the length of its stop, a given one never
    /// ([`WorldStop::room_for`]); nothing else reads it.
    pub ceiling_is_default: bool,
}

impl HeapConfig {
    /// The default heap under a ceiling of `ceiling_words` words over both semispaces (ADR-032
    /// E.8, E.9): the threshold's bound half of it, each semispace reserving the ceiling — twice
    /// the bound, room for the copy's tails —, the initial threshold the default's at most the
    /// bound. `ceiling_words * 8` must stay below [`SPACE_STRIDE`], which [`SharedHeap::new`]
    /// asserts and `manytalk`'s parser refuses as a usage error first.
    pub fn with_ceiling(ceiling_words: usize) -> HeapConfig {
        let default = HeapConfig::default();
        HeapConfig {
            initial_words: default.initial_words.min(ceiling_words / 2),
            max_words: ceiling_words,
            ceiling_words: Some(ceiling_words),
            ..default
        }
    }

    /// The default heap held at `fixed_words` words (ADR-032 E.8's `--heap-fixed`, ADR-031 J.2's
    /// hold): the hold set, the initial threshold at it and the reservation twice it.
    /// `2 * fixed_words * 8` must stay below [`SPACE_STRIDE`], which [`SharedHeap::new`] asserts
    /// and `manytalk`'s parser refuses as a usage error first.
    pub fn fixed(fixed_words: usize) -> HeapConfig {
        HeapConfig {
            initial_words: fixed_words,
            max_words: fixed_words.saturating_mul(2),
            fixed_words: Some(fixed_words),
            ..HeapConfig::default()
        }
    }

    /// The threshold's bound in words under `never` (ADR-032 E.8): the fixed heap, half the
    /// ceiling, or the reservation. Under `auto` and `always` C′
    /// ([`compacting_bound_words`](Self::compacting_bound_words)) bounds the threshold (ADR-034
    /// B.1, B.3, C.1), and the copying bound, a few MiB below half the ceiling, divides `auto`'s
    /// pages (B.2).
    pub fn bound_words(&self) -> usize {
        // ADR-033 stage C (G.2): the frozen region's words counted once against a fixed heap or a
        // ceiling, so that held cells compare with the base's.
        let (fixed_words, ceiling_words) = self.held_less_region();
        match (fixed_words, ceiling_words) {
            (Some(fixed), _) => fixed,
            (None, Some(ceiling)) => ceiling / 2,
            (None, None) => self.max_words,
        }
        .min(self.max_words)
    }

    /// The fixed heap and the ceiling less the frozen region's words (ADR-033 stage C, G.2).
    fn held_less_region(&self) -> (Option<usize>, Option<usize>) {
        (
            self.fixed_words
                .map(|f| f.saturating_sub(self.region_words)),
            self.ceiling_words
                .map(|c| c.saturating_sub(self.region_words)),
        )
    }

    /// The copying bound in words (ADR-034 B.2; slice WS-RC2) for `workers` allocating workers,
    /// after a collection that left `tails` words of chunk tails and before one whose copy may
    /// leave `next_tails`: under a ceiling C and `auto` or `always`, C/2 less the tails, the
    /// workers' TLAB tails (a mutator chunk each, at most [`CHUNK_WORDS`]) and half the next
    /// copy's tails (the re-check's N4), so that a heap whose threshold stays within it passes
    /// B.2's test; otherwise [`bound_words`](Self::bound_words).
    pub fn copying_bound_words(&self, tails: usize, workers: usize, next_tails: usize) -> usize {
        self.copying_bound_words_under(self.compaction, tails, workers, next_tails)
    }

    /// [`copying_bound_words`](Self::copying_bound_words) under the setting `compaction` (the
    /// setting in force, `SharedHeap::compaction`, since slice WS-E10.2 may differ from the
    /// start's).
    pub fn copying_bound_words_under(
        &self,
        compaction: Compaction,
        tails: usize,
        workers: usize,
        next_tails: usize,
    ) -> usize {
        let (fixed_words, ceiling_words) = self.held_less_region();
        match (fixed_words, ceiling_words) {
            (None, Some(ceiling)) if compaction != Compaction::Never => {
                let tlab = workers.saturating_mul((self.max_words / 64).clamp(64, CHUNK_WORDS));
                (ceiling / 2)
                    .saturating_sub(tails)
                    .saturating_sub(tlab)
                    .saturating_sub(next_tails / 2)
                    .min(self.max_words)
            }
            _ => self.bound_words(),
        }
    }

    /// C′, the threshold's bound in words under `auto` and `always` (ADR-034 B.1, B.3, C.1): the
    /// ceiling less its shadow pool and its side tables, `(ceiling − pool) × 16 384 ÷ 16 736`
    /// (slice WS-RC6; before it `ceiling × 16 384 ÷ 16 744`), about 0.979 of it; the fixed heap
    /// (C.3: a compaction holds it as a copy does), or the reservation without either.
    pub fn compacting_bound_words(&self) -> usize {
        let (fixed_words, ceiling_words) = self.held_less_region();
        match (fixed_words, ceiling_words) {
            (None, Some(ceiling)) => {
                compact::compacting_bound_words(ceiling, self.shadow_pool_words())
                    .min(self.max_words)
            }
            _ => self.bound_words(),
        }
    }

    /// The words of the compaction's shadow pool (ADR-034 A.4 as amended; slice WS-RC6, the
    /// integrator's rulings on the review's M1 and the re-check's m1): a buffer of 4 096 words for
    /// each copy thread the heap may run with — the start's [`copy_threads`](Self::copy_threads)
    /// or the most a run-time setting takes (`SharedHeap::copy_threads_maximum`, the processors
    /// less one), whichever is more —, at most one 128th of the heap's memory: the ceiling, else
    /// the fixed heap, else the reservation (`compact::shadow_buffers`). So it is the machine's,
    /// the same at every start on one machine. Made with the side tables and counted with them
    /// against the ceiling; C′ reserves it.
    pub fn shadow_pool_words(&self) -> usize {
        let words = self
            .ceiling_words
            .or(self.fixed_words)
            .unwrap_or(self.max_words);
        let threads = self.copy_threads.max(gc::copy_threads_maximum());
        compact::shadow_buffers(threads as usize, words) * compact::SHADOW_BUFFER_WORDS
    }

    /// Whether a fixed heap or a ceiling bounds allocation below the reservation (the copy's tails
    /// then come from a budget; ADR-031 J.2's form).
    pub(crate) fn held(&self) -> bool {
        self.fixed_words.is_some() || self.ceiling_words.is_some()
    }
}

impl Default for HeapConfig {
    fn default() -> HeapConfig {
        HeapConfig {
            base: 0x0000_1000_0000_0000,
            initial_words: 1 << 20,
            // 2 GB per semispace. ADR-011 A.2 step 1 names 1 << 30 (8 GB); the smaller
            // reservation keeps the many heaps a `cargo test` run holds at once well inside the
            // address space the platform grants a process (see the slice-2 implementation notes).
            max_words: 1 << 28,
            workers: 1,
            id_key: 0x4D54_6865_6170_4B31,
            hash_salt: 0x4D54_5361_6C74_3031,
            gc_stress: false,
            #[cfg(windows)]
            zeroed_semispaces: false,
            ceiling_words: None,
            fixed_words: None,
            clock: RuleClock::Off,
            pages: false,
            copy_threads: 1,
            copy_threads_at_live_words: COPY_THREADS_AT_LIVE_WORDS,
            copy_break_even_words: 0,
            compaction: Compaction::Auto,
            serial_copies: false,
            frozen: false,
            region_words: 0,
            low_latency: false,
            ceiling_is_default: false,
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
    /// The object is an ephemeron (format kind 5), which is never a value's: the collector writes
    /// it, clearing key and value part when nothing else reaches the key (ADR-023 D.1; slice
    /// WS-W2.2).
    Ephemeron,
}

impl std::fmt::Display for CompletionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CompletionError::NotValueBranch => "the object is not in the value branch",
            CompletionError::AlreadyCompleted => "the value is already completed",
            CompletionError::Ephemeron => "an ephemeron is never a value",
        })
    }
}

impl std::error::Error for CompletionError {}

/// The system refused a heap's reservation (ADR-032 E.9, the review's minor finding 9;
/// [`SharedHeap::try_new`]): `bytes`, both semispaces together, were asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservationRefused {
    /// The bytes of address space the two semispaces asked for.
    pub bytes: u64,
}

impl std::fmt::Display for ReservationRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the system refused to reserve {} bytes for the heap's two semispaces",
            self.bytes
        )
    }
}

impl std::error::Error for ReservationRefused {}

/// Where failed allocations are injected: the `remaining`-th next allocation of `class` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaultPoint {
    pub(crate) class: mt_core::AllocationClass,
    pub(crate) remaining: u64,
}

/// The object memory every worker shares (ADR-011 A.2): two semispaces of atomic words, the
/// chunk table, the class table, the identity domain, statistics and the handshake. Reached
/// through a [`Heap`] handle, which dereferences to it.
///
/// **Its layout** (ADR-032 A.1; slice WS-R1P.1's finding, kept by WS-R1P.3 and WS-R1P.2): the
/// fields the allocation path loads with acquire, `active` and `threshold`, stay within an
/// acquire load's immediate offset (`LDAPUR`, at most 255 bytes on AArch64; `copiers` and the
/// rule boxed). In every build the fields keep their declared order (`repr(C)`): `spaces` first,
/// then `active` and `threshold`, at the spaces' size — 128 bytes on macOS and Linux (four
/// spaces of 32, ADR-033 G.2), 224 on Windows' reservation arm (four of 56 since slice WS-FC2;
/// two before it, 112), 128 in Windows' measuring build `zeroed-semispaces`; in the measuring
/// build `placement`, whose `Space` holds its mapping beside the lent words, 192, 256 (the one
/// build the A.1 assertion below lets off) and 192. The compiler's layout put `active` at 272
/// on the administrator's Windows machine (2026-11-13), past the reach with four spaces (WS-Z3a,
/// WS-FC1), and at 264 in Windows' `zeroed-semispaces` with `placement`, the one build left to it
/// until slice WS-K37.
#[repr(C)]
pub struct SharedHeap {
    spaces: [Space; SPACES],
    active: AtomicUsize,
    /// The index allocation collects at (ADR-032 C.3): the copy's top plus the budget the rule
    /// placed above it ([`SharedHeap::place_threshold`]), read on the allocation path as before.
    threshold: AtomicUsize,
    /// The logical threshold — the live words and the budget above them —, what the threshold rule,
    /// the TLAB size and [`SharedHeap::capacity_words`] read (ADR-032 C.3; slice WS-R1P.1).
    capacity: AtomicUsize,
    /// The live words of the last copy, a collection's or the load's, exactly (ADR-032 C.3): the
    /// threads' copy chunks grow with it (A.4).
    live: AtomicUsize,
    /// The words of `live` that choose the next collection's threads ([`SharedHeap::note_live`]).
    counted: AtomicUsize,
    /// The chunk table with its chunk list per label (ADR-020 A.5).
    chunks: Mutex<ChunkTable>,
    /// Every attempt label open on a worker, with that worker: one worker at a time (ADR-020
    /// A.5's debug assertion in `Heap::begin_attempt`), which the `StillOpen` guards of
    /// `Heap::commit_attempt` and `Heap::discard_attempt` read.
    open_attempts: Mutex<HashMap<mt_core::AttemptId, WorkerId>>,
    nil: AtomicU64,
    image_root: AtomicU64,
    classes: ClassTable,
    ids: Mutex<IdTable>,
    spare_ids: Mutex<IdTable>,
    idgen: Mutex<IdGenerator>,
    slots: RwLock<Vec<Arc<WorkerSlot>>>,
    /// `slots.len()`, readable without the lock: the TLAB size depends on it, and allocation
    /// must not take a shared lock (ADR-011 Evidence: no shared per-allocation state).
    slot_count: std::sync::atomic::AtomicU32,
    handshake: Handshake,
    collections: AtomicU64,
    stats: Mutex<GcStats>,
    /// The heap rule's state and the step counter (ADR-032 E; slice WS-R1P.3), boxed: inline it
    /// would move the fields the allocation path loads with acquire (`active`, `threshold`) past
    /// the reach of a load's offset, as `copiers` would (`gc::RuleCell`).
    rule: Box<gc::RuleCell>,
    /// The symbol-table lock: see [`SharedHeap::symbols_lock`].
    symbols: Mutex<()>,
    /// Collect at every n-th allocation of each worker (0 = never; `gc_stress` is n = 1).
    stress_every: std::sync::atomic::AtomicU32,
    fault_armed: AtomicBool,
    fault: Mutex<Option<FaultPoint>>,
    /// The runtime's part in every collection (ADR-022 J row 5): the tag census's hooks,
    /// registered once ([`SharedHeap::set_collection_hooks`]).
    hooks: OnceLock<Arc<dyn CollectionHooks>>,
    /// The census's bitmap, kept from one collection to the next — all zero between censuses, a
    /// census clearing only the words it set ([`census`]) — and lent to the leader's copy.
    census: Mutex<TagCensus>,
    /// The copy threads and the job slot every helper of a collection looks at (ADR-032 B;
    /// `gc_par`), boxed: inline they would move the fields the allocation path loads with acquire
    /// (`active`, `threshold`) past the reach of a load's offset, an instruction more per load
    /// (ADR-032 A.1: nothing added on the mutator's path; slice WS-R1P.1's notes).
    ///
    /// Shared since slice WS-R1P.4 (`Arc`, the same pointer's size and place): the count-up's
    /// scratch heap creates and places them, and the session's heap takes them over
    /// ([`CopyPool`]; ADR-032 D.4).
    copiers: Arc<gc_par::CopyThreads>,
    config: HeapConfig,
    /// The probe of more copy threads on the observed collections (the owner's decision D108;
    /// slice WS-R1P.9; the measuring build `count-up-knobs` under `MANYTALK_GC_PROBE=1`,
    /// [`count_up::GcProbe`]), boxed as `rule` and `copiers` are; the shipped build has no such
    /// field.
    #[cfg(feature = "count-up-knobs")]
    probe: Box<Mutex<count_up::GcProbe>>,
    /// The bypass test's verifier (ADR-033 B.8; the test build `barrier-verify`, never shipped),
    /// boxed as `rule` and `copiers` are; the shipped build has no such field.
    #[cfg(feature = "barrier-verify")]
    verify: Box<barrier_verify::Verifier>,
    /// The frozen code region's outward list and counts (ADR-033 stage C, G.3), boxed as `rule` is;
    /// its words are `spaces[REGION]`, empty where the load formed no region.
    frozen: Box<frozen::region::Region>,
    /// This heap's number among the process's heaps, from 1, never reused: a [`BytesAt`] names the
    /// heap it was read in (slice WS-T0), so that one heap never reads another's place.
    serial: u64,
    /// Space 3's tables, its domains and counters (ADR-037 A.4; slice WS-Y3), boxed and last, so
    /// that no field before it moves; its words are `spaces[LOCAL_SPACE]`, reserved only under
    /// `--low-latency`.
    local: Box<local::LocalSpace>,
}

/// The process's heaps numbered from 1 ([`SharedHeap::serial`]); 0 names no heap.
static HEAP_SERIALS: AtomicU64 = AtomicU64::new(1);

// ADR-032 A.1 (slice WS-R1P.1's finding, kept by WS-R1P.3): the fields the allocation path loads
// with acquire stay within an acquire load's immediate offset (`LDAPUR`, at most 255 bytes on
// AArch64), so that no field added to `SharedHeap` makes `reserve` and `alloc_with` take an `add`
// before each load; the rule's state is boxed for it. A constant assertion at the crate's level
// since slice WS-K41 (WS-K37's review, n6), evaluated by every build of `mt-heap` at every feature
// set — `cargo check` and `cargo build` as well as the tests —, so that a target no machine here
// runs is checked by any build for it (`cargo clippy` for Windows' two targets on the Mac). Before
// it the assertion sat in the tests (slice WS-K37) and, earlier still, was the test
// `the_allocation_paths_fields_stay_within_a_loads_offset`.
//
// One build is let off (slice WS-FC2): the measuring build `placement` on Windows' reservation arm,
// whose four spaces of 64 bytes — the region's and the fourth among them since WS-FC2 — put
// `active` at 256. It runs on x86-64 alone, where no immediate offset bounds a load; Windows'
// ARM64 build is compiled, never run (ADR-024 A.5), and `placement` is never shipped.
const _: () = assert!(
    cfg!(all(
        windows,
        feature = "placement",
        not(feature = "zeroed-semispaces")
    )) || std::mem::offset_of!(SharedHeap, active) <= 248
        && std::mem::offset_of!(SharedHeap, threshold) <= 248,
    "the allocation path's fields past an acquire load's immediate offset (ADR-032 A.1)"
);

impl SharedHeap {
    /// Takes the two semispaces out of a heap that no handle holds any more, leaving empty ones in
    /// their place (the count-up's scratch heap, whose blocks outlive it: ADR-032 D.4,
    /// `count_up::HeldScratch`). The work between rounds is stopped first, as the drop stops it.
    pub(crate) fn take_spaces(&mut self) -> [Space; 2] {
        self.copiers.background().cancel_and_join();
        let empty = |base| Space::over(base, Vec::new());
        let bases = [self.spaces[0].base, self.spaces[1].base];
        [
            std::mem::replace(&mut self.spaces[0], empty(bases[0])),
            std::mem::replace(&mut self.spaces[1], empty(bases[1])),
        ]
    }
}

impl Drop for SharedHeap {
    fn drop(&mut self) {
        // ADR-032 E.3, F item 3: the work between rounds reads the spaces through a pointer; it
        // stops before they are freed (the fields drop after this).
        self.copiers.background().cancel_and_join();
    }
}

/// Where a byte object's bytes lie ([`SharedHeap::bytes_and_place`]; slice WS-T0, the interpreter's
/// fetch once per activation): the space, the body's first word and the length in bytes, stamped
/// with the heap it was read in and the round of the handshake that was the last when it was read,
/// none being open. Objects move only inside a round (ADR-034 A.5; ADR-011 A.2's handshake), and
/// every round bumps the epoch before anything moves, so a place whose stamp is still the heap's
/// names the object's bytes; [`SharedHeap::bytes_there`] reads them only then. A byte object's
/// format and length are fixed at its allocation, and no operation rewrites them in place.
///
/// Plain data: it borrows nothing, so it may be kept from one step to the next, where a slice of
/// the bytes may not (the borrow of the heap it was read through ends before the heap is borrowed
/// mutably, by an allocation, which may collect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BytesAt {
    /// The heap's [`SharedHeap::serial`]; 0, which no heap has, in [`BytesAt::NOWHERE`].
    serial: u64,
    /// The round of the handshake the place was read in ([`SharedHeap::epoch`]).
    epoch: u64,
    /// The space, `spaces`' index.
    space: usize,
    /// The index of the body's first word in the space.
    first: usize,
    /// The length in bytes.
    len: usize,
}

impl BytesAt {
    /// A place that names no bytes: [`SharedHeap::bytes_there`] answers `None` for it in every
    /// heap (a reader's place before its first [`SharedHeap::bytes_and_place`], and the place
    /// read while a round is open).
    pub const NOWHERE: BytesAt = BytesAt {
        serial: 0,
        epoch: 0,
        space: 0,
        first: 0,
        len: 0,
    };

    /// The length in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the object has no bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// The logical length the dropped tail of a resized object holds (H0's RESIZED; the
/// administrator's decision D205, slice WS-PF6), `word(k)` its body's word `k`, `format` its
/// format and `len` its physical element count; `None` when the tail holds no valid encoding —
/// a length below `len` as [`SharedHeap::set_logical_len`] writes it: an oop object's last slot a
/// SmallInteger from 0 below `len`, a word object's last word below `len`, a byte object's last
/// byte the count dropped from 1 to 254, or 255 with the length in the eight bytes before it and
/// at least 255 bytes dropped. The heap's reads ([`SharedHeap::logical_len`]) and the image
/// loader (RV-PF6's finding 4) decide by it alike.
pub(crate) fn resized_len(
    word: impl Fn(usize) -> u64,
    format: Format,
    len: usize,
) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let byte = |k: usize| (word(k / 8) >> (8 * (k % 8))) as u8;
    match format {
        Format::Bytes => match byte(last) {
            0 => None,
            255 => {
                let start = len.checked_sub(9)?;
                let mut le = [0; 8];
                for (j, b) in le.iter_mut().enumerate() {
                    *b = byte(start + j);
                }
                let logical = usize::try_from(u64::from_le_bytes(le)).ok()?;
                (logical.checked_add(255)? <= len).then_some(logical)
            }
            dropped => len.checked_sub(usize::from(dropped)),
        },
        Format::Words => usize::try_from(word(last)).ok().filter(|&l| l < len),
        f if f.holds_oops() => Oop::from_raw(word(last))
            .small_integer_value()
            .and_then(|v| usize::try_from(v).ok())
            .filter(|&l| l < len),
        _ => None,
    }
}

/// What [`SharedHeap::slot_checked_unless`] found (slice WS-PF6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustedSlot {
    /// Not a reference to an object of an oop format with that slot.
    NoSuchSlot,
    /// The predicate called the object's tag shared: nothing was loaded.
    Shared,
    /// The slot's plain load.
    Loaded(Oop),
}

/// A pointer object's oop slots and identity hash in one lookup ([`SharedHeap::pointer_body`]).
#[derive(Clone, Copy, Debug)]
pub struct PointerBody<'h> {
    /// The oop slots, the object's length of them, as their words.
    pub slots: &'h [AtomicU64],
    /// The identity hash of H1 (ADR-001): address-independent, fixed at allocation.
    pub ident_hash: u32,
}

impl std::fmt::Debug for SharedHeap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedHeap")
            .field("used_words", &self.used_words())
            .field("capacity_words", &self.capacity_words())
            .field("workers", &self.worker_count())
            .field("collections", &self.collections())
            .finish()
    }
}

impl SharedHeap {
    /// An empty shared heap with `config.workers` unattached slots. Its copy threads are those a
    /// [`CopyPool`] lends on this thread ([`CopyPool::lend`]; ADR-032 D.4), else its own, created
    /// as [`HeapConfig::copy_threads_at_live_words`] says.
    ///
    /// # Panics
    ///
    /// Panics when `config.base` is zero or misaligned, when `max_words · 8` reaches
    /// [`SPACE_STRIDE`], when the fixed heap or half the ceiling exceeds `max_words`, when both are
    /// set, or when `workers` is zero; on macOS and Linux also when a semispace would reach past
    /// the next `2·SPACE_STRIDE` boundary above its base's, where the frozen region's address test
    /// would misread its references (ADR-033 G.2; never at an aligned base, the default one among
    /// them); a reservation the system refuses is the process's
    /// out-of-memory report (`std::alloc::handle_alloc_error`), as before. [`SharedHeap::try_new`]
    /// answers the refusal instead.
    pub fn new(config: HeapConfig) -> Arc<SharedHeap> {
        SharedHeap::try_new(config).unwrap_or_else(|_| {
            std::alloc::handle_alloc_error(
                std::alloc::Layout::array::<u64>(config.max_words)
                    .unwrap_or_else(|_| std::alloc::Layout::new::<u64>()),
            )
        })
    }

    /// [`SharedHeap::new`], a reservation the system refuses answered as [`ReservationRefused`]
    /// (ADR-032 E.9, the review's minor finding 9: a heap's ceiling may ask for more address space
    /// than a system grants; `manytalk` makes it a usage error under `--heap-limit` and halves its
    /// default ceiling).
    ///
    /// # Panics
    ///
    /// As [`SharedHeap::new`], but for the refusal.
    pub fn try_new(config: HeapConfig) -> Result<Arc<SharedHeap>, ReservationRefused> {
        SharedHeap::try_with_copiers(config, gc_par::lent_or_new(), ClassTable::default())
    }

    /// [`SharedHeap::try_new`] whose copy threads are `copiers` and class table `classes`
    /// (ADR-032 D.4: the count-up's scratch heap, with a class table of a few records — the
    /// default's 40 MiB block, freed after the count-up, was reused and cleared in full by the
    /// session's on macOS, the integrator's ruling of 2026-11-13 —; the session's heap under
    /// [`CopyPool::lend`]).
    pub(crate) fn try_with_copiers(
        config: HeapConfig,
        copiers: Arc<gc_par::CopyThreads>,
        classes: ClassTable,
    ) -> Result<Arc<SharedHeap>, ReservationRefused> {
        assert!(
            (config.max_words as u64).saturating_mul(8) < SPACE_STRIDE,
            "a semispace must fit below SPACE_STRIDE"
        );
        assert!(
            config
                .fixed_words
                .is_none_or(|fixed| fixed <= config.max_words)
                && config
                    .ceiling_words
                    .is_none_or(|ceiling| ceiling / 2 <= config.max_words),
            "a fixed heap and half a ceiling must fit the reservation"
        );
        assert!(
            config.fixed_words.is_none() || config.ceiling_words.is_none(),
            "a fixed heap or a ceiling, not both"
        );
        assert!(config.workers > 0, "at least one worker");
        // ADR-033 stage C (G.2; the review of slice WS-FC1, m1): the collector's address test
        // finds the region's stride by masking a semispace's base, so no reference into either
        // semispace may read as the region's — whether the heap forms one or not.
        assert!(
            space::region_test_sound(config.base, config.max_words),
            "a heap base whose semispaces reach past the next 2·SPACE_STRIDE boundary: the frozen \
             region's address test would misread their references (ADR-033 G.2); align the base \
             to 2·SPACE_STRIDE or reserve less"
        );
        let refused = ReservationRefused {
            bytes: (config.max_words as u64).saturating_mul(16),
        };
        // ADR-027 B.2, D62: on Windows the switch's zeroed semispaces, or the reservation.
        #[cfg(windows)]
        let space = |base| {
            if config.zeroed_semispaces {
                Space::try_zeroed(base, config.max_words)
            } else {
                Space::try_new(base, config.max_words)
            }
        };
        #[cfg(not(windows))]
        let space = |base| Space::try_new(base, config.max_words);
        let first = space(config.base).ok_or(refused)?;
        let second = space(config.base + SPACE_STRIDE).ok_or(refused)?;
        // ADR-037 A.4 (slice WS-Y3): space 3 reserved under `--low-latency` alone, sized by domains
        // and budget (build notes 1), with its tables; an empty fourth space otherwise.
        let (fourth, local) = if config.low_latency {
            let settings = local::LocalConfig::for_new_heap();
            let reserve = local::LocalSpace::reserve_words(&settings);
            let refused = ReservationRefused {
                bytes: (reserve as u64).saturating_mul(8),
            };
            (
                Space::try_new(config.base + 3 * SPACE_STRIDE, reserve).ok_or(refused)?,
                local::LocalSpace::with_tables(settings, reserve).ok_or(refused)?,
            )
        } else {
            (
                Space::over(config.base + 3 * SPACE_STRIDE, Vec::new()),
                local::LocalSpace::none(),
            )
        };
        // ADR-033 stage C (G.2; the review of slice WS-FC1, n4): the region the loader formed on
        // this thread, or an empty one; its words are the heap's own `region_words`, whatever the
        // caller's configuration said, so that a ceiling and a fixed heap count exactly the region
        // the heap holds.
        let region = frozen::region::take_pending(config.base);
        let config = HeapConfig {
            region_words: region.top(),
            ..config
        };
        // ADR-034 B.2 (slices WS-RC2, WS-RC2d): under `auto` within the copying bound, so that
        // the heap starts copying, its pages ADR-032's, and a heap whose threshold stays within
        // it copies from its first collection on (its bound C′ since D116, its first collection
        // placing E's threshold under it); counted with a copy's tails as the last ones, so that
        // the floor's second term (E.2: the initial threshold) stays within the copying bound
        // after any copy.
        let next_tails = (config.copy_threads.clamp(1, MAX_COPY_THREADS) as usize + 1)
            .saturating_mul(space::copy_chunk_words_for(config.max_words));
        // Under `always` within C′, as at the load (the review's n4).
        let initial = config
            .initial_words
            .min(if config.compaction == Compaction::Always {
                config.compacting_bound_words()
            } else {
                config.copying_bound_words(next_tails, config.workers as usize, next_tails)
            });
        // ADR-033 D.2 (measuring builds; slice WS-Z1): the nursery knob read at the heap's
        // creation, so that a malformed value stops the start.
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let _ = nursery::words();
        let heap = SharedHeap {
            // ADR-033 stage C (G.2; slice WS-FC1): the region the loader formed on this thread, or
            // an empty one, and an empty fourth space; on Windows too since slice WS-FC2.
            spaces: [first, second, region, fourth],
            active: AtomicUsize::new(0),
            threshold: AtomicUsize::new(initial),
            capacity: AtomicUsize::new(initial),
            live: AtomicUsize::new(0),
            counted: AtomicUsize::new(0),
            chunks: Mutex::new(ChunkTable::default()),
            open_attempts: Mutex::new(HashMap::new()),
            nil: AtomicU64::new(0),
            image_root: AtomicU64::new(0),
            classes,
            ids: Mutex::new(IdTable::default()),
            spare_ids: Mutex::new(IdTable::default()),
            idgen: Mutex::new(IdGenerator::new(config.id_key)),
            slots: RwLock::new(
                (0..config.workers)
                    .map(|i| Arc::new(WorkerSlot::new(i)))
                    .collect(),
            ),
            slot_count: std::sync::atomic::AtomicU32::new(config.workers),
            handshake: Handshake::new(),
            collections: AtomicU64::new(0),
            stats: Mutex::new(GcStats::default()),
            rule: Box::new(gc::RuleCell::new(&config, initial, 0)),
            symbols: Mutex::new(()),
            stress_every: std::sync::atomic::AtomicU32::new(u32::from(config.gc_stress)),
            fault_armed: AtomicBool::new(false),
            fault: Mutex::new(None),
            hooks: OnceLock::new(),
            census: Mutex::new(TagCensus::new()),
            copiers,
            config,
            #[cfg(feature = "count-up-knobs")]
            probe: Box::new(Mutex::new(count_up::GcProbe::new(count_up::probe_on()))),
            #[cfg(feature = "barrier-verify")]
            verify: Box::new(barrier_verify::Verifier::new()),
            frozen: Box::default(),
            serial: HEAP_SERIALS.fetch_add(1, Ordering::Relaxed),
            local: Box::new(local),
        };
        heap.warm_locks();
        // ADR-032 B.4: the tests' heaps that read the copy at N threads from the start.
        if config.copy_threads_at_live_words == 0 {
            heap.ensure_copy_threads(0);
        }
        let heap = Arc::new(heap);
        // ADR-037 (slice WS-Y3): `MANYTALK_LOCAL_REPORT` reads the heaps still alive too.
        if heap.config.low_latency {
            local::register_live(&heap);
        }
        Ok(heap)
    }

    /// Touches every lock once so that its lazy initialisation never happens inside a
    /// settlement or a world stop.
    fn warm_locks(&self) {
        drop(lock(&self.chunks));
        drop(lock(&self.open_attempts));
        drop(lock(&self.ids));
        drop(lock(&self.spare_ids));
        drop(lock(&self.idgen));
        drop(lock(&self.stats));
        self.rule.warm_locks();
        drop(lock(&self.symbols));
        drop(lock(&self.fault));
        drop(lock(&self.census));
        #[cfg(feature = "count-up-knobs")]
        drop(lock(&self.probe));
        drop(self.slots.read().unwrap_or_else(PoisonError::into_inner));
    }

    /// The configuration the heap was built with (`gc_stress` reflects later changes).
    pub fn config(&self) -> &HeapConfig {
        &self.config
    }

    /// The copy threads a round wakes for a collection with `others` stopped workers (ADR-032 B.3,
    /// B.4): the seats of [`collection_threads`](Self::collection_threads) the stopped workers
    /// leave, at most the threads that exist.
    fn copy_threads_wanted(&self, cause: Cause, others: usize) -> usize {
        // On every platform since slice WS-R1P.2 (ADR-032 F item 4): Windows' reservation arm
        // copies with the job too.
        self.collection_threads(cause)
            .saturating_sub(1)
            .saturating_sub(others)
    }

    /// Creates the copy threads a collection with `others` stopped workers takes beside them
    /// (ADR-032 B.4): after a round, never inside one.
    fn ensure_copy_threads(&self, others: usize) {
        self.copiers
            .ensure(self.copy_threads_wanted(Cause::Requested, others));
    }

    /// The copy threads that exist (ADR-032 B.4; tests and diagnostics).
    pub fn copy_threads_created(&self) -> usize {
        self.copiers.created()
    }

    /// Creates the copy threads the count in force asks for beside every other worker stopped
    /// (ADR-032 B.4; slice WS-E10.2), once the heap creates copy threads at all — its last copy's
    /// live words past [`HeapConfig::copy_threads_at_live_words`] —, so that the next collection
    /// after [`WorldStop::set_copy_threads`] raised the count copies with it: called after the
    /// stop, outside every round, as a round's leader makes them after its round. Placed as the
    /// pool places every copy thread. A lower count creates nothing and stops nothing: the threads
    /// beyond it stay parked, since a round wakes only the seats it needs.
    pub fn prepare_copy_threads(&self) {
        if self.live.load(Ordering::Acquire) >= self.config.copy_threads_at_live_words {
            let others = (self.worker_count() as usize).saturating_sub(1);
            self.ensure_copy_threads(others);
        }
    }

    /// The job slot's refused claims (ADR-032 A.3, slice WS-K99's claim of the entry word; RV-K99's
    /// nit, slice WS-LS2): the jobs that found the slot holding another job's — a second heap
    /// sharing the copy threads — and ran without helpers. `RuntimeDiagnostics copyThreads`'
    /// `refusedClaims`, beside the threads the last collection was offered and copied with.
    pub fn job_slot_refusals(&self) -> u64 {
        self.copiers.slot().refused()
    }

    /// The count-up's result for this heap's copy threads (ADR-032 D.4; slice WS-R1P.4), when the
    /// session ran one: what `RuntimeDiagnostics copyThreads` reports and the observer compares
    /// with (D.5).
    pub fn count_up(&self) -> Option<&count_up::CountUp> {
        self.copiers.count_up()
    }

    /// The probe of more copy threads (the owner's decision D108; slice WS-R1P.9; the measuring
    /// build `count-up-knobs`), a copy, when `MANYTALK_GC_PROBE=1` switched it on for this heap:
    /// the count in use, the step armed and every probe's reading, for `RuntimeDiagnostics
    /// copyThreads`.
    #[cfg(feature = "count-up-knobs")]
    pub fn probe(&self) -> Option<count_up::GcProbe> {
        let probe = lock(&self.probe);
        probe.is_on().then(|| probe.clone())
    }

    /// Where this heap's copy threads are placed (ADR-032 D.3; slice WS-R1P.4), when a placement
    /// was asked: the placement and the threads placed and refused.
    pub fn copy_placement(&self) -> Option<&mt_platform::ThreadPlacement> {
        self.copiers.placement()
    }

    /// A stopped worker's look for a collection's copy to join (ADR-032 B.1): `true` once it took
    /// part in one. Two relaxed loads of the job slot's line when no copy is offered; called only
    /// inside a stop (A.1).
    #[inline]
    pub(crate) fn help_copy(&self) -> bool {
        self.copiers.slot().help()
    }

    /// Whether a collection's copy offers a seat now (slice WS-PF7): a stopped worker's look
    /// before it sleeps, after which a seat offer wakes it (`WorkerSlot::wake_for_seats`).
    pub(crate) fn copy_offered(&self) -> bool {
        self.copiers.slot().offered()
    }

    /// The stopped workers' sleeps so far, summed over every slot (slice WS-PF7; ADR-011 A.2 as
    /// amended): how often a worker slept through a stop, and how often a sleep ended by the
    /// backstop's timeout after the round's release had passed it over — a lost wake, 0 in a
    /// healthy run.
    pub fn stop_sleeps(&self) -> StopSleeps {
        self.slots().iter().map(|s| s.sleep_counts()).fold(
            StopSleeps::default(),
            |acc, (sleeps, timeout_wakes)| StopSleeps {
                sleeps: acc.sleeps + sleeps,
                timeout_wakes: acc.timeout_wakes + timeout_wakes,
            },
        )
    }

    /// The index in the active semispace allocation may reach after a collection (ADR-032 C.3,
    /// E.8): the copy's top plus the threshold's bound less the live words under a ceiling or a
    /// fixed heap — out of memory then falls when the live words and the words carved since reach
    /// the bound, whatever the copy's tails —, the reservation otherwise. The slow path after a
    /// collection reads it.
    #[inline]
    pub(crate) fn allocation_bound(&self) -> usize {
        self.rule.allocation_bound()
    }

    /// Adds `steps` interpreter steps to the heap rule's clock (ADR-032 E.7): the reference
    /// executor's quantum end, once a quantum, never per step. Nothing unless the heap's
    /// [`HeapConfig::clock`] is [`RuleClock::Steps`].
    #[inline]
    pub fn add_steps(&self, steps: u64) {
        if self.config.clock == RuleClock::Steps {
            self.rule.add_steps(steps);
        }
    }

    /// The work between rounds so far (ADR-032 E.3, F item 3; `crate::background`): tasks
    /// begun, words touched ahead and words given back.
    pub fn pages_counts(&self) -> (u64, u64, u64) {
        self.copiers.background().counts()
    }

    /// Registers the runtime's part in every later collection (ADR-022 J row 5; [`census`]): from
    /// now on each collection asks `hooks` before its copy which tag census to take and tells them
    /// after it what the census found, inside its round. A heap has one set of hooks, its
    /// session's: `false`, and nothing changes, when hooks are registered already.
    pub fn set_collection_hooks(&self, hooks: Arc<dyn CollectionHooks>) -> bool {
        self.hooks.set(hooks).is_ok()
    }

    /// Whether the runtime registered its hooks
    /// ([`set_collection_hooks`](Self::set_collection_hooks)).
    pub fn has_collection_hooks(&self) -> bool {
        self.hooks.get().is_some()
    }

    /// Attaches the calling thread to worker `worker`'s slot and answers its handle.
    ///
    /// It waits for a round in progress to end. A thread that holds a running handle already
    /// attaches the others' before any of their workers may lead a round: such a round waits for
    /// the held handle, which polls nothing meanwhile, and neither would end. Nor does any worker
    /// attach while another one leads round after round: the next round may open between the two
    /// steps here, count this slot and wait for it to park, while this thread waits for that round
    /// to end. A session attaches all of its workers before the first round.
    ///
    /// # Panics
    ///
    /// Panics when the slot does not exist (see [`SharedHeap::ensure_workers`]) or is attached.
    pub fn attach(self: &Arc<SharedHeap>, worker: WorkerId) -> Heap {
        let slot = self
            .worker_slot_of(worker)
            .unwrap_or_else(|| panic!("worker slot {} does not exist", worker.0));
        assert!(
            slot.attach(),
            "worker slot {} is already attached",
            worker.0
        );
        // A round that opened before the slot counted as attached does not wait for it: the new
        // handle (which holds no roots yet) waits for that round to end before it may touch the
        // heap. A round opened from now on includes the slot.
        let mut backoff = handshake::Backoff::new();
        while self.handshake.in_progress() {
            backoff.snooze();
        }
        // ADR-032 A.1: the attaching thread waits in the handle's managed waits until the handle
        // moves (`Heap::register_idle_thread`).
        slot.register_thread();
        // ADR-033 B.8 (test build `barrier-verify`): the worker's log, allocated at attach; the
        // thread-local that reaches it is set in `register_idle_thread`, never here (B.4).
        #[cfg(feature = "barrier-verify")]
        barrier_verify::attached(&slot);
        // A slot that was attached before (in this run or in the saved image) continues its
        // hash stream where it stopped; a fresh slot starts a stream seeded from the image key.
        let state = match slot.published_hash_state() {
            0 => WorkerState::new(
                self.config.id_key
                    ^ (u64::from(worker.0) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ mix64(self.config.hash_salt),
            ),
            published => WorkerState::restore(published),
        };
        Heap {
            shared: Arc::clone(self),
            slot,
            worker,
            state,
            alloc_stats: AllocStats::default(),
            run_limit: run_limit::RunLimit::default(),
            collections_seen: self.collections(),
            stress_count: 0,
            stopping: false,
            lead_backoff: handshake::Backoff::new(),
            lead_since: handshake::WAITS_NOT,
            led: 0,
            published: std::cell::Cell::new(None),
            running_domain: DomainId::NONE,
            local_tally: local::LocalTally::default(),
            #[cfg(debug_assertions)]
            admitted: admitted::Admitted::default(),
        }
    }

    /// Makes sure slots `0..n` exist (adding slots is a quiescent operation: call it before the
    /// workers start, or under [`Heap::quiesce`]).
    pub fn ensure_workers(&self, n: u32) {
        let mut slots = self.slots.write().unwrap_or_else(PoisonError::into_inner);
        while (slots.len() as u32) < n {
            let id = slots.len() as u32;
            slots.push(Arc::new(WorkerSlot::new(id)));
        }
        self.slot_count.store(slots.len() as u32, Ordering::Release);
    }

    /// Number of worker slots (one atomic load).
    pub fn worker_count(&self) -> u32 {
        self.slot_count.load(Ordering::Acquire)
    }

    /// The lock of the image's symbol table (`special_objects::SYMBOL_TABLE`), the one table
    /// every interning path shares: the interpreter's `Interpreter::intern` and the live
    /// compiler's `LiveHeap::intern_symbol` (`mt-boot`) both look a name up and insert it
    /// under it ([`SharedHeap::find_symbol`], [`SharedHeap::insert_symbol`], which take it), so
    /// two workers never insert the same Symbol twice or lose an insertion, and a lookup never sees
    /// a table half rehashed (ADR-015: the table is runtime-protected metadata, changed under its
    /// own lock). It lives here, below both crates. The discipline:
    /// it is held only around reads and in-place writes of the table and **never across an
    /// allocation** — an allocation is a GC point, and a worker that holds the lock while it
    /// waits for a collection round would block every other worker that wants the lock before
    /// its next safepoint.
    pub fn symbols_lock(&self) -> MutexGuard<'_, ()> {
        lock(&self.symbols)
    }

    /// The handshake slot of `worker`, if it exists.
    pub fn worker_slot_of(&self, worker: WorkerId) -> Option<Arc<WorkerSlot>> {
        self.slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(worker.0 as usize)
            .cloned()
    }

    /// Every slot, in worker order.
    pub fn slots(&self) -> Vec<Arc<WorkerSlot>> {
        self.slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Which worker stops the world now and which of the others have not come to a safepoint yet, in words,
    /// or `None`. A look from outside, for a session that hangs: it waits for no worker.
    pub fn world_stop(&self) -> Option<String> {
        let leader = self.handshake.leader()?;
        let running: Vec<String> = self
            .slots()
            .iter()
            .filter(|slot| slot.id() != leader && slot.is_running())
            .map(|slot| slot.id().to_string())
            .collect();
        Some(if !self.handshake.in_progress() || running.is_empty() {
            format!("worker {leader} has the world stopped")
        } else {
            let running = running.join(", ");
            format!("worker {leader} stops the world and waits for {running}")
        })
    }

    /// Sets `ATTN_STOP` on every slot (the executor's shutdown of its worker threads).
    pub fn request_stop_all(&self) {
        for slot in self.slots() {
            slot.request_stop();
        }
    }

    /// Rounds of the handshake so far (collections and quiescences).
    pub fn epoch(&self) -> u64 {
        self.handshake.epoch()
    }

    /// Whether a round is open.
    pub fn in_progress(&self) -> bool {
        self.handshake.in_progress()
    }

    /// Collections so far.
    pub fn collections(&self) -> u64 {
        self.collections.load(Ordering::Acquire)
    }

    /// The hash salt for semantic hashing (§1.7.5), saved in the image header.
    pub fn hash_salt(&self) -> u64 {
        self.config.hash_salt
    }

    /// The `nil` object: the fill word of fresh pointer slots and of cleared references.
    /// [`Oop::NULL`] until the boot installs one.
    #[inline]
    pub fn nil(&self) -> Oop {
        Oop::from_raw(self.nil.load(Ordering::Relaxed))
    }

    /// Installs the `nil` object (a root).
    pub fn set_nil(&self, nil: Oop) {
        self.nil.store(nil.raw(), Ordering::Release);
    }

    /// The image root object (a root): everything an image must keep hangs off it.
    pub fn image_root(&self) -> Oop {
        Oop::from_raw(self.image_root.load(Ordering::Relaxed))
    }

    /// Sets the image root object.
    pub fn set_image_root(&self, root: Oop) {
        self.image_root.store(root.raw(), Ordering::Release);
    }

    /// The class table (every method takes `&self`; see [`ClassTable`]).
    pub fn classes(&self) -> &ClassTable {
        &self.classes
    }

    /// The class table, for definition and record updates. The same table as
    /// [`SharedHeap::classes`]: the table is shared and internally synchronised since slice 2.
    pub fn classes_mut(&self) -> &ClassTable {
        &self.classes
    }

    /// Collection statistics.
    pub fn stats(&self) -> GcStats {
        *lock(&self.stats)
    }

    /// The collections by what asked for them and by their pause (slice WS-E11; ADR-032 E as
    /// amended): each set sums to [`GcStats::collections`] read with no collection between (a
    /// collection's end counts both inside its round).
    pub fn collection_counts(&self) -> CollectionCounts {
        self.rule.counts.snapshot()
    }

    /// The low-space levels' reading (ADR-032 E.11.4 part 1; slice WS-LS1):
    /// `RuntimeDiagnostics lowSpace`'s record but its `waiting`, which the scheduler counts.
    pub fn low_space(&self) -> LowSpaceReading {
        self.rule.low.reading()
    }

    /// The low-space signal count, entries into either level: one relaxed load, for the
    /// executor's scheduling points and `RuntimeDiagnostics awaitLowSpaceAfter:` (E.11.4 part 2).
    #[inline]
    pub fn low_space_signals(&self) -> u64 {
        self.rule.low.signals()
    }

    /// The low-space change count, entries and exits: one relaxed load, for the registered
    /// watchers and `RuntimeDiagnostics lowSpaceChanges` (E.11.10).
    #[inline]
    pub fn low_space_changes(&self) -> u64 {
        self.rule.low.changes()
    }

    /// Turns the low-space reporter on with the setting its low line names (`--heap-limit 64M`),
    /// or off with `None` (ADR-032 E.11.4 part 1): the session's `run`, `test`, `serve` and `mcp`
    /// turn it on; a library's heap writes nothing.
    pub fn set_low_space_reporter(&self, setting: Option<String>) {
        self.rule.low.set_reporter(setting);
    }

    /// Whether every allocation first collects.
    pub fn gc_stress(&self) -> bool {
        self.stress_every.load(Ordering::Relaxed) == 1
    }

    /// Switches the collect-at-every-allocation stress mode.
    pub fn set_gc_stress(&self, on: bool) {
        self.stress_every.store(u32::from(on), Ordering::Relaxed);
    }

    /// Collects at every `n`-th allocation of each worker (`0` switches the stress off, `1` is
    /// [`SharedHeap::set_gc_stress`]): a missed root shows at the next collection instead of
    /// whenever the space happens to fill up.
    pub fn set_gc_stress_every(&self, n: u32) {
        self.stress_every.store(n, Ordering::Relaxed);
    }

    /// The stress period ([`SharedHeap::set_gc_stress_every`]); 0 when off.
    pub fn gc_stress_every(&self) -> u32 {
        self.stress_every.load(Ordering::Relaxed)
    }

    /// Makes the allocation of `class` after `after` further successful ones of that class fail
    /// with [`AllocError::InjectedFault`]; replaces any pending injection. Test-only: the armed
    /// check is one relaxed load per allocation, the counting happens under a lock.
    pub fn inject_allocation_failure(&self, class: mt_core::AllocationClass, after: u64) {
        *lock(&self.fault) = Some(FaultPoint {
            class,
            remaining: after,
        });
        self.fault_armed.store(true, Ordering::Release);
    }

    /// Whether an injected failure ([`inject_allocation_failure`](Self::inject_allocation_failure))
    /// falls on a request for native working storage of `class`, which counts as an allocation of
    /// it: a value comparison's (`mt_values`), whose growth no other test can make fail. One
    /// relaxed load where nothing is armed.
    pub fn working_storage_fault(&self, class: mt_core::AllocationClass) -> bool {
        self.fault_armed.load(Ordering::Relaxed) && self.consume_fault(class).is_err()
    }

    pub(crate) fn consume_fault(&self, class: mt_core::AllocationClass) -> Result<(), AllocError> {
        let mut fault = lock(&self.fault);
        match fault.as_mut() {
            Some(f) if f.class == class => {
                if f.remaining == 0 {
                    *fault = None;
                    self.fault_armed.store(false, Ordering::Release);
                    return Err(AllocError::InjectedFault(class));
                }
                f.remaining -= 1;
                Ok(())
            }
            Some(_) => Ok(()),
            None => {
                self.fault_armed.store(false, Ordering::Release);
                Ok(())
            }
        }
    }

    #[inline]
    pub(crate) fn active_space(&self) -> &Space {
        &self.spaces[self.active.load(Ordering::Acquire)]
    }

    /// Virtual base of the active semispace.
    pub fn base(&self) -> u64 {
        self.active_space().base
    }

    /// Words handed out to chunks in the active semispace (an upper bound of the live data).
    pub fn used_words(&self) -> usize {
        self.active_space().top()
    }

    /// The GC threshold of the active semispace in words (the "capacity" that grows after
    /// collections): since slice WS-R1P.1 the logical threshold, the live words and the budget the
    /// rule placed above them, which the threshold rule and the TLAB size read (ADR-032 C.3); the
    /// index allocation collects at lies the copy chunks' tails above it.
    pub fn capacity_words(&self) -> usize {
        self.capacity.load(Ordering::Acquire)
    }

    /// The index in the active semispace allocation collects at:
    /// [`capacity_words`](Self::capacity_words) plus the last copy's chunk tails (ADR-032 C.3), the allocator's one
    /// load of the threshold.
    #[inline]
    pub(crate) fn threshold_words(&self) -> usize {
        self.threshold.load(Ordering::Acquire)
    }

    /// Words reserved per semispace.
    pub fn max_words(&self) -> usize {
        self.config.max_words
    }

    /// Whether an object of `len` bytes could have room in this heap if nothing else were in it
    /// (§27.6.1). For whoever would build so long an answer beside the heap first: what is refused here an
    /// allocation refuses however much a collection frees. What is not refused may still find no room.
    pub fn could_hold_bytes(&self, len: usize) -> Result<(), AllocError> {
        let total = space::header_words(len).saturating_add(space::body_words(Format::Bytes, len));
        let most = self.config.fixed_words.unwrap_or(self.config.max_words);
        if total <= most {
            return Ok(());
        }
        Err(AllocError::OutOfMemory {
            requested_words: total,
            capacity_words: self.capacity_words(),
        })
    }

    /// A copy of the words of the active semispace up to the chunk bump pointer, for diagnostics
    /// and tests (image comparisons); never for interpreter code.
    pub fn raw_words(&self) -> Vec<u64> {
        let space = self.active_space();
        // ADR-027 B.1 (ii): on the reservation's arm one view of the carved words for the walk.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        (0..space.top()).map(|i| space.load(i)).collect()
    }

    /// `true` when `oop` is a reference into the allocated part of the active semispace.
    pub fn contains(&self, oop: Oop) -> bool {
        let space = self.active_space();
        let active = oop.is_reference()
            && space.covers(oop.raw())
            && (((oop.raw() - space.base) >> 3) as usize) < space.top();
        // ADR-033 stage C: or into the frozen region below its top; ADR-037 A.4: or into space 3
        // below its top.
        active || self.in_region(oop) || self.in_space3(oop)
    }

    /// Whether `oop` is a reference into space 3 below its top (ADR-037 A.4).
    #[inline]
    pub(crate) fn in_space3(&self, oop: Oop) -> bool {
        let space = &self.spaces[LOCAL_SPACE];
        oop.is_reference()
            && space.covers(oop.raw())
            && (((oop.raw() - space.base) >> 3) as usize) < space.top()
    }

    /// Whether `oop` is a reference into the frozen region below its top (ADR-033 stage C, G.2).
    #[inline]
    pub(crate) fn in_region(&self, oop: Oop) -> bool {
        let region = &self.spaces[REGION];
        oop.is_reference()
            && region.covers(oop.raw())
            && (((oop.raw() - region.base) >> 3) as usize) < region.top()
    }

    /// Whether `oop` lies in the frozen region (ADR-033 stage C, G.2), which nothing but the
    /// collector writes: for a runtime structure grown in place — a class's `SUBCLASSES` Array
    /// with spare room (slice WS-K81) —, which treats one there as full and moves into a fresh
    /// Array rather than store into it. G.1's rule never selects such an Array today; the test
    /// keeps a later rule, or an image's, from making the store a fault.
    #[inline]
    pub fn in_frozen_region(&self, oop: Oop) -> bool {
        self.in_region(oop)
    }

    /// The region verifier's write guard (ADR-033 stage C, G.8; test build `frozen-verify`): a
    /// physical store into the frozen region is a fault — nothing but the collector's update of
    /// the outward slots, which does not pass here, ever writes it.
    #[cfg(feature = "frozen-verify")]
    #[inline]
    fn guard_region(&self, oop: Oop) {
        if self.in_region(oop) {
            region_store_fault(oop);
        }
    }

    /// The frozen region's words as they stand (ADR-033 G.2): its load's selection, since slice
    /// WS-FC3 changed by each re-form (H.9); 0 where the load formed no region.
    #[inline]
    pub(crate) fn region_words(&self) -> usize {
        self.spaces[REGION].top()
    }

    /// The heap's configuration with the frozen region's words as they stand (ADR-033 G.2, H.9;
    /// slice WS-FC3): what the bounds that count the region once read — a fixed heap's, a
    /// ceiling's, B.2's copying bound and C′ —, so that they follow a re-form's reclaim and
    /// fold-in. [`SharedHeap::config`]'s `region_words` stays the load's.
    pub(crate) fn held_config(&self) -> HeapConfig {
        HeapConfig {
            region_words: self.region_words(),
            ..self.config
        }
    }

    /// Notes that a method dictionary's install replaced `method`, or its removal took it out
    /// (ADR-033 H.9's trigger under a ceiling; the integrator's ruling on the review of slices
    /// WS-FC3 and WS-FC4, m4): where `method` lies in the frozen region its words are added to the
    /// estimate of the region's garbage, which the ceiling's trigger compares with B.2's shortfall
    /// before it marks; a re-form starts the estimate again. Called by the install and removal
    /// primitives with the world stopped; nothing where the load formed no region.
    pub fn note_code_replaced(&self, method: Oop) {
        if self.in_region(method) {
            let words = self.object_words(method) as u64;
            self.frozen
                .replaced_words
                .fetch_add(words, Ordering::Relaxed);
            self.frozen.was_replaced.store(true, Ordering::Release);
        }
    }

    /// Whether a method of the frozen region was ever taken out of its dictionary in this session
    /// ([`note_code_replaced`](Self::note_code_replaced), whose count a re-form starts again): then
    /// the region may hold code that no dictionary leads to ([`WorldStop::walk_region`]).
    pub fn region_code_was_replaced(&self) -> bool {
        self.frozen.was_replaced.load(Ordering::Acquire)
    }

    /// The estimate [`note_code_replaced`](Self::note_code_replaced) adds to, in words, for the
    /// tests of its callers.
    #[doc(hidden)]
    pub fn code_replaced_words(&self) -> u64 {
        self.frozen.replaced_words.load(Ordering::Relaxed)
    }

    /// The frozen region's space (ADR-033 stage C).
    pub(crate) fn region_space(&self) -> &Space {
        &self.spaces[REGION]
    }

    /// The frozen region's state (ADR-033 stage C).
    pub(crate) fn region_state(&self) -> &frozen::region::Region {
        &self.frozen
    }

    /// The frozen code region as `RuntimeDiagnostics frozenCode` reads it (ADR-033 stage C, H.1;
    /// slice WS-FC1): whether the load formed it, its words, objects and outward slots, what the
    /// region cost the load and what the whole load took. A heap no load gave a region — the
    /// option off, the library's heaps — answers no region and zero counts, with the whole load's
    /// time where a load made it (on Windows since slice WS-FC2; every heap there answered
    /// [`FrozenCode::default`] before it). Its words, objects and outward slots change only at a
    /// re-form (ADR-033 G.7, H.9; slice WS-FC3; [`Heap::collect_code_garbage`]), whose record it
    /// carries.
    pub fn frozen_code(&self) -> FrozenCode {
        let words = self.spaces[REGION].top();
        FrozenCode {
            formed: words > 0,
            words,
            objects: self.frozen.objects(),
            outward_slots: self.frozen.outward_len(),
            form_nanos: self.frozen.form_ns.load(Ordering::Relaxed),
            load_nanos: self.frozen.load_ns.load(Ordering::Relaxed),
            reforms: FrozenReforms::from(&*lock(&self.frozen.reforms)),
        }
    }

    /// The frozen region's report line (ADR-033 stage C, H.2; `MANYTALK_FROZEN_REPORT`, the
    /// measuring build `frozen-knobs`).
    #[cfg(feature = "frozen-knobs")]
    pub fn frozen_report(&self) -> String {
        frozen::region::report_line(&self.spaces[REGION], &self.frozen)
    }

    /// The outward list's visit (ADR-033 stage C, G.3): every slot of the list handed to
    /// `visitor` once, in the list's order, and stored back where `visit` rewrites — the
    /// collector's own store into the region, inside the stop. An empty list where the load
    /// formed no region. The measuring build `frozen-knobs` counts the visits and their time for
    /// `MANYTALK_FROZEN_REPORT`.
    pub(crate) fn trace_outward(&self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        #[cfg(feature = "frozen-knobs")]
        let started = std::time::Instant::now();
        let region = &self.spaces[REGION];
        let outward = lock(&self.frozen.outward);
        for &k in outward.iter() {
            let mut o = Oop::from_raw(region.load(k as usize));
            visitor(&mut o);
            if visit.rewrites() {
                region.store(k as usize, o.raw());
            }
        }
        #[cfg(feature = "frozen-knobs")]
        if visit.rewrites() {
            self.frozen.traces.fetch_add(1, Ordering::Relaxed);
            self.frozen.trace_ns.fetch_add(
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                Ordering::Relaxed,
            );
        }
    }

    /// The space holding `oop` and its word index: on the reservation's arm a view of its words
    /// below the bump pointer, borrowed once for the operation, the index checked once against
    /// the borrow's length (ADR-027 B.1 (ii)); off it the space itself. On the arm this function
    /// and `object`, `body` and `oop_body` are always inlined into the accessor that calls them, so
    /// that the view — three words where `&Space` is one — never crosses a call: out of line,
    /// `object`'s answer went through memory at every heap operation of the interpreter (WS-N4.1's
    /// finding 6).
    #[cfg_attr(any(not(windows), feature = "zeroed-semispaces"), inline)]
    #[cfg_attr(all(windows, not(feature = "zeroed-semispaces")), inline(always))]
    fn locate(&self, oop: Oop) -> (View<'_>, usize) {
        let addr = oop.raw();
        let base = self.spaces[0].base;
        assert!(
            oop.is_reference() && addr >= base && addr - base < HEAP_SPAN,
            "{oop:?} is not a reference into the heap at {base:#x}"
        );
        let off = addr - base;
        let which = ((off >> SPACE_SHIFT) & (SPACES as u64 - 1)) as usize;
        // ADR-033 stage C: the active semispace or the frozen region (G.2); ADR-037 A.4: or
        // space 3's local chunks.
        debug_assert!(
            which == self.active.load(Ordering::Relaxed) || which == REGION || which == LOCAL_SPACE,
            "{oop:?} refers into the inactive semispace"
        );
        let space = &self.spaces[which];
        let i = ((off & (SPACE_STRIDE - 1)) >> 3) as usize;
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        assert!(
            i < space.top(),
            "{oop:?} lies above the allocated part of the space"
        );
        (space, i)
    }

    #[inline]
    pub(crate) fn index(&self, oop: Oop) -> usize {
        self.locate(oop).1
    }

    #[cfg_attr(any(not(windows), feature = "zeroed-semispaces"), inline)]
    #[cfg_attr(all(windows, not(feature = "zeroed-semispaces")), inline(always))]
    fn object(&self, oop: Oop) -> (View<'_>, usize, Shape) {
        let (space, i) = self.locate(oop);
        let shape = space
            .shape_at(i)
            .expect("heap invariant: every object has a valid header");
        (space, i, shape)
    }

    /// The first header word.
    #[inline]
    pub fn header0(&self, oop: Oop) -> Header0 {
        let (space, i) = self.locate(oop);
        Header0::from_raw(space.load(i))
    }

    /// The second header word.
    #[inline]
    pub fn header1(&self, oop: Oop) -> Header1 {
        let (space, i) = self.locate(oop);
        Header1::from_raw(space.load(i + 1))
    }

    /// The object's format.
    #[inline]
    pub fn format(&self, oop: Oop) -> Format {
        self.object(oop).2.format
    }

    /// The class index in the header of a heap object.
    #[inline]
    pub fn class_index(&self, oop: Oop) -> ClassIndex {
        self.header0(oop).class_index()
    }

    /// The class index of any oop: the header for a reference, the class table's immediate
    /// classes for immediates, `None` for the null word, the deferred pattern and unset
    /// immediate classes.
    pub fn class_index_of(&self, oop: Oop) -> Option<ClassIndex> {
        match oop.kind() {
            OopKind::Reference => Some(self.class_index(oop)),
            OopKind::SmallInteger => self.classes.immediates().small_integer,
            OopKind::Character => self.classes.immediates().character,
            OopKind::SmallFloat => self.classes.immediates().small_float,
            OopKind::Null | OopKind::Deferred => None,
        }
    }

    /// Element count in the unit of the format (oops, words or bytes).
    #[inline]
    pub fn len(&self, oop: Oop) -> usize {
        self.object(oop).2.len
    }

    /// The element count of `oop` as Smalltalk sees it, in the unit of the format:
    /// [`len`](Self::len), or for an object `basicResize:` shrank (H0's RESIZED; the administrator's
    /// decision D205, slice WS-PF6) the logical length its dropped tail holds
    /// ([`set_logical_len`](Self::set_logical_len)). One locate and one header read: an object
    /// never resized pays one test of the header it reads anyway, and no table, lock or hash
    /// exists (round PF's C2: the world's table of resized objects, a strong root behind a lock and
    /// a SipHash probe, kept every resized object alive).
    #[inline]
    pub fn logical_len(&self, oop: Oop) -> usize {
        let (space, i, shape) = self.object(oop);
        if shape.header.resized() {
            Self::stored_len(space, i + shape.body_offset, shape.format, shape.len)
        } else {
            shape.len
        }
    }

    /// The logical length a resized object's dropped tail holds: the body at word `body`, of
    /// `format` and physical length `len` (D205; [`SharedHeap::set_logical_len`]). A tail without
    /// a valid encoding is an invariant broken — only `set_logical_len` writes one, and the image
    /// loader refuses an image carrying another ([`resized_len`]) —: a debug build panics, a
    /// release build answers the physical length, never a wrapped one (RV-PF6's finding 2).
    #[cold]
    fn stored_len(space: View<'_>, body: usize, format: Format, len: usize) -> usize {
        resized_len(|k| space.load(body + k), format, len).unwrap_or_else(|| {
            debug_assert!(
                false,
                "a RESIZED object of {len} elements without a valid length"
            );
            len
        })
    }

    /// Makes `len` the logical element count of `oop` (`basicResize:`, §4.13.4; the
    /// administrator's decision D205, slice WS-PF6): H0's RESIZED set and the length written into
    /// the dropped tail below the physical count, or the bit cleared at it. Every element from
    /// `len` up is `nil` (`nil`, oop formats) or zero, so the tail keeps nothing alive, but the
    /// length's own encoding — an oop object's last physical slot as a SmallInteger, a word
    /// object's last word, a byte object's last byte as the count dropped below 255, else 255 and
    /// the length in the eight bytes before it —, and elements a growth brings back read `nil` or
    /// zero. The oop stores go through the store site ([`set_slot`](Self::set_slot)). The owner's
    /// structural change (ADR-018 C.8): the caller holds the authority, and nothing else writes
    /// the object meanwhile — true because `basicResize:` refuses every object another process may
    /// write (region 0's, a shared region's, lent storage) and runs outside every attempt
    /// (`mt_interp`'s `basic_resize` argues each route; the review RV-PF6).
    ///
    /// # Panics
    ///
    /// Panics when `len` exceeds the physical count or the object's format has no elements.
    pub fn set_logical_len(&self, oop: Oop, len: usize, nil: Oop) {
        let (space, i, shape) = self.object(oop);
        // No shared object is ever resized (`basicResize:` refuses region 0 and the shared
        // regions; the image loader refuses a RESIZED region-0 object): a shared read of its
        // bytes or units reads them all (`mt_authority::read_bytes`).
        debug_assert_ne!(
            Header1::from_raw(space.load(i + 1)).tag().0,
            mt_core::layout::IMAGE_SHARED_TAG,
            "{oop:?}: a region-0 object resized"
        );
        let physical = shape.len;
        assert!(
            len <= physical,
            "a logical length beyond {oop:?}'s {physical} elements"
        );
        let was = if shape.header.resized() {
            Self::stored_len(space, i + shape.body_offset, shape.format, physical)
        } else {
            physical
        };
        let format = shape.format;
        // The elements to clear: those dropped now (none for a growth), and the old encoding at
        // the tail's end; the rest of the old tail is `nil` or zero already, so a run of shrinks
        // clears each element once.
        let old_encoding = if was == physical {
            physical..physical
        } else if format == Format::Bytes && physical - was >= 255 {
            physical - 9..physical
        } else {
            physical - 1..physical
        };
        let clear = (len..was).chain(old_encoding);
        match format {
            Format::Bytes => clear.for_each(|k| self.set_byte(oop, k, 0)),
            Format::Words => clear.for_each(|k| self.set_word(oop, k, 0)),
            f if f.holds_oops() => clear.for_each(|k| self.set_slot(oop, k, nil)),
            f => panic!("{oop:?} of format {f:?} has no elements to resize"),
        }
        if len == physical {
            space.clear_bits(i, Header0::RESIZED);
            return;
        }
        match format {
            Format::Bytes if physical - len >= 255 => {
                for (j, b) in (len as u64).to_le_bytes().into_iter().enumerate() {
                    self.set_byte(oop, physical - 9 + j, b);
                }
                self.set_byte(oop, physical - 1, 255);
            }
            Format::Bytes => self.set_byte(oop, physical - 1, (physical - len) as u8),
            Format::Words => self.set_word(oop, physical - 1, len as u64),
            _ => {
                let length = Oop::small_integer(len as i64).expect("a length is a SmallInteger");
                self.set_slot(oop, physical - 1, length);
            }
        }
        space.or_bits(i, Header0::RESIZED);
    }

    /// Total words the object occupies, headers included.
    #[inline]
    pub fn object_words(&self, oop: Oop) -> usize {
        self.object(oop).2.total_words()
    }

    /// The branch (§1).
    #[inline]
    pub fn branch(&self, oop: Oop) -> Branch {
        self.header0(oop).branch()
    }

    /// COMPLETED (§1.3).
    #[inline]
    pub fn is_completed(&self, oop: Oop) -> bool {
        self.header0(oop).completed()
    }

    /// The ownership tag in H1.
    #[inline]
    pub fn tag(&self, oop: Oop) -> Tag {
        self.header1(oop).tag()
    }

    /// Rewrites the ownership tag (registration and lease consolidation, ADR-002; runs under
    /// the quiescence handshake there).
    pub fn set_tag(&self, oop: Oop, tag: Tag) {
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        let (space, i) = self.locate(oop);
        space.store(
            i + 1,
            Header1::from_raw(space.load(i + 1)).with_tag(tag).raw(),
        );
    }

    /// The identity hash (§2.2); for a completed value its semantic hash.
    #[inline]
    pub fn ident_hash(&self, oop: Oop) -> u32 {
        self.header1(oop).ident_hash()
    }

    /// Debug builds, for the tests: gives `oop` the identity hash `hash`, for which nobody has asked yet.
    /// Two objects share one too seldom for a test to wait for it.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn set_ident_hash(&self, oop: Oop, hash: u32) {
        let (space, i) = self.locate(oop);
        let header = Header1::from_raw(space.load(i + 1));
        space.store(i + 1, header.with_ident_hash(hash).raw());
    }

    /// [`ident_hash`](Self::ident_hash) always inlined, `locate` and the load of H1 with it: the
    /// method cache's key on every send's lookup (`mt_interp::send::selector_key`; ADR-026 B.5 as
    /// amended for 0.7.0, slice WS-SC1), where x86-64's inliner left `header1` a call.
    #[inline(always)]
    pub fn ident_hash_inline(&self, oop: Oop) -> u32 {
        let (space, i) = self.locate(oop);
        Header1::from_raw(space.load(i + 1)).ident_hash()
    }

    /// Completes a value (§1.3): sets COMPLETED, stores the semantic hash computed by
    /// `mt-values` as IDENT_HASH and tags the object [`Tag::VALUE`] (ADR-001, ADR-002). The
    /// object is construction storage of the caller: no other worker reaches it yet.
    ///
    /// Completion also records whether the value is **reference-free** (ADR-016 §2, the
    /// ADR-001 amendment): FORMAT bit 14 is written with COMPLETED when the representation holds
    /// no identity reference at any depth. A byte or word value always is; a pointer value is
    /// when every slot is an immediate, `nil` or a value marked reference-free — the parts of a
    /// value are completed before it, so one pass over the slots and their headers decides, in
    /// O(slots). Nothing clears the mark afterwards; the collector and the image copy it.
    ///
    /// And for a byte value whether its bytes are **all ASCII** (ADR-021 E.4 b, the ADR-001
    /// amendment of slice WS-A11.3): the format kind becomes `variableByteAscii`
    /// ([`mt_core::Format::BYTES_ASCII_KIND`]) when every byte is below 0x80, checked a word at a
    /// time over the bytes the caller has written — every completer fills a value before it
    /// completes it, since the semantic hash it passes is computed from them —, so that
    /// `String >> at:` and `size` answer such a value in O(1). The kind is decided here alone,
    /// for every path that completes a byte value (`mt-values` for the corpus and the runtime's
    /// primitives, the image builder's completer, the interpreter's stub semantics), whatever its
    /// class, and at completion only (ADR-015 §5.1): never afterwards, since a value's bytes never
    /// change.
    ///
    /// An ephemeron is refused before any change ([`CompletionError::Ephemeron`]; ADR-023 D.1,
    /// slice WS-W2.2): the collector writes it, so it is never a value's.
    pub fn complete_value(&self, oop: Oop, semantic_hash: u32) -> Result<(), CompletionError> {
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        let (space, i, shape) = self.object(oop);
        let h0 = shape.header;
        if h0.branch() != Branch::Value {
            return Err(CompletionError::NotValueBranch);
        }
        if h0.completed() {
            return Err(CompletionError::AlreadyCompleted);
        }
        let (reference_free, ascii) = match shape.format {
            Format::Bytes => (true, Self::byte_view(space, i, &shape).is_ascii()),
            Format::Words => (true, false),
            Format::Pointers => {
                let body = i + shape.body_offset;
                let free = (0..shape.len).all(|k| {
                    let slot = Oop::from_raw(space.load(body + k));
                    slot != oop && self.keeps_reference_free(slot)
                });
                (free, false)
            }
            Format::CompiledCode | Format::Weak => (false, false),
            Format::Ephemeron => return Err(CompletionError::Ephemeron),
        };
        let completed = h0.with_completed(true).with_reference_free(reference_free);
        space.store(
            i,
            if ascii {
                completed.with_ascii(true)
            } else {
                completed
            }
            .raw(),
        );
        space.store(i + 1, Header1::new(semantic_hash, Tag::VALUE).raw());
        Ok(())
    }

    /// Whether `value` is a byte value whose format kind completion made `variableByteAscii`
    /// (ADR-021 E.4 b): a completed byte value whose bytes are all ASCII, each byte one
    /// character. `false` for immediates, for every other object, and for a byte value completed
    /// before the kind existed — "not known to be all ASCII", which is always correct. One load
    /// of the header (inlined across crates: `String >> at:` and `size` ask it at every call).
    #[inline]
    pub fn is_ascii(&self, value: Oop) -> bool {
        value.is_reference() && self.header0(value).ascii()
    }

    /// Whether `value` is a **reference-free** completed value (ADR-016 §2): a heap object
    /// whose FORMAT bit 14 completion set. `false` for immediates (they are not objects; see
    /// [`SharedHeap::keeps_reference_free`]) and for every object the mark is clear on — "not
    /// known to be reference-free", which is always correct.
    #[inline]
    pub fn is_reference_free(&self, value: Oop) -> bool {
        value.is_reference() && self.header0(value).reference_free()
    }

    /// Whether `oop` is a **stand-in** of a remote object (ADR-T01 D.1; the decision T10): a
    /// reference whose H0 has `REMOTE` ([`mt_core::Header0::REMOTE`]), set by
    /// [`SharedHeap::seal_stand_in`] alone and copied with the header by the collector and the
    /// image.
    #[inline]
    pub fn is_remote(&self, oop: Oop) -> bool {
        oop.is_reference() && self.header0(oop).remote()
    }

    /// Makes the fresh byte object `oop` a **stand-in** (ADR-T01 D.1; T10; the `standInNew`
    /// primitive's last step): H0's `REMOTE` set, H1 the identity hash `ident_hash` — the OID's,
    /// TESSERA edition 18 R5.4 ([`mt_core::layout::stand_in::oid_hash`]) — and tag 1, immutable
    /// contents, so that every process may read it and none write it. The caller allocated `oop`
    /// in the identity branch with the [`mt_core::layout::stand_in`] body and wrote that body;
    /// no other worker reaches it yet. Nothing clears the bit afterwards.
    ///
    /// # Panics
    ///
    /// Panics (debug builds) when `oop` is no identity byte object of the stand-in's size.
    pub fn seal_stand_in(&self, oop: Oop, ident_hash: u32) {
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(all(feature = "frozen-verify", not(windows)))]
        self.guard_region(oop);
        let (space, i, shape) = self.object(oop);
        debug_assert!(
            shape.format == Format::Bytes
                && shape.len == mt_core::layout::stand_in::SIZE
                && shape.header.branch() == Branch::Identity
                && !shape.header.completed(),
            "a stand-in is an identity byte object of the stand-in's size"
        );
        space.store(i, shape.header.with_remote(true).raw());
        space.store(i + 1, Header1::new(ident_hash, Tag::VALUE).raw());
    }

    /// Gives the fresh object `oop` the identity hash `ident_hash` in place of the one its
    /// allocation drew (ADR-T01 B.4; the `residentNew` primitive's last step: a remote object's hash
    /// is its OID's), its ownership tag kept. The caller allocated `oop` and has answered it to
    /// nobody yet, so nothing has read the drawn hash: an object's hash never changes once it was
    /// seen (§2.2).
    pub fn set_fresh_hash(&self, oop: Oop, ident_hash: u32) {
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(all(feature = "frozen-verify", not(windows)))]
        self.guard_region(oop);
        let tag = self.tag(oop);
        let (space, i, _) = self.object(oop);
        space.store(i + 1, Header1::new(ident_hash, tag).raw());
    }

    /// Whether `slot`, stored in a value, keeps the value reference-free (ADR-016 §2): an
    /// immediate (SmallInteger, Character, SmallFloat), `nil` (the heap's, whatever its own
    /// representation) or a value marked reference-free. `true` and `false` are completed
    /// zero-field values, marked when the boot completes them. The null word and a deferred
    /// reference never qualify.
    #[inline]
    pub fn keeps_reference_free(&self, slot: Oop) -> bool {
        match slot.kind() {
            OopKind::SmallInteger | OopKind::Character | OopKind::SmallFloat => true,
            OopKind::Reference => slot == self.nil() || self.header0(slot).reference_free(),
            OopKind::Null | OopKind::Deferred => false,
        }
    }

    #[cfg_attr(any(not(windows), feature = "zeroed-semispaces"), inline)]
    #[cfg_attr(all(windows, not(feature = "zeroed-semispaces")), inline(always))]
    fn body(&self, oop: Oop, wants: &[Format], index: usize) -> (View<'_>, usize) {
        let (space, i, shape) = self.object(oop);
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
        (space, i + shape.body_offset)
    }

    /// The body of an object of one of the four oop formats — pointers, compiled code, weak and,
    /// since slice WS-W2.2, ephemeron ([`Format::holds_oops`]; ADR-023 D.1) —, decided by one test
    /// of the decoded format, as many oop formats as there are.
    #[cfg_attr(any(not(windows), feature = "zeroed-semispaces"), inline)]
    #[cfg_attr(all(windows, not(feature = "zeroed-semispaces")), inline(always))]
    fn oop_body(&self, oop: Oop, index: usize) -> (View<'_>, usize) {
        let (space, i, shape) = self.object(oop);
        assert!(
            shape.format.holds_oops(),
            "{oop:?} has format {:?}, not an oop format",
            shape.format
        );
        assert!(
            index < shape.len,
            "index {index} out of bounds for {oop:?} of length {}",
            shape.len
        );
        (space, i + shape.body_offset)
    }

    /// Reads oop slot `index` of a pointer, compiled-code, weak or ephemeron object.
    ///
    /// # Panics
    ///
    /// Panics on a wrong format or an index out of bounds.
    #[inline]
    pub fn slot(&self, oop: Oop, index: usize) -> Oop {
        let (space, b) = self.oop_body(oop, index);
        let value = Oop::from_raw(space.load(b + index));
        // ADR-031 I.2 (measuring build `gc-census`): a load a barrier would see.
        #[cfg(feature = "gc-census")]
        gc_census::load(self, oop, value, gc_census::Path::Plain);
        value
    }

    /// Oop slot `index` of `oop` when `oop` is a reference to an object of an oop format with
    /// more than `index` slots, else `None`: the checks of [`SharedHeap::format`] and
    /// [`SharedHeap::len`] and the load of [`SharedHeap::slot`] over one locate and one header
    /// read — the trusted reads' (`mt_authority::read_slot_trusted`), which located the object
    /// three times (slice WS-PF6; round PF's C1). The predicate is the JIT's `checked_object`'s
    /// (ADR-036 B.7), whose miss the interpreter answers with this one: an object with the
    /// overflow length is admitted here and missed there.
    #[inline]
    pub fn slot_checked(&self, oop: Oop, index: usize) -> Option<Oop> {
        if !oop.is_reference() {
            return None;
        }
        let (space, i, shape) = self.object(oop);
        if !shape.format.holds_oops() || index >= shape.len {
            return None;
        }
        let value = Oop::from_raw(space.load(i + shape.body_offset + index));
        // ADR-031 I.2 (measuring build `gc-census`): a load a barrier would see.
        #[cfg(feature = "gc-census")]
        gc_census::load(self, oop, value, gc_census::Path::Plain);
        Some(value)
    }

    /// [`slot_checked`](Self::slot_checked) for a slot that may be a shared location: one
    /// locate, the checks, then the object's ownership tag handed to `shared`; where it answers
    /// `true` nothing is loaded ([`TrustedSlot::Shared`]: the caller reads the slot through its
    /// access mode, ADR-019 C.11), otherwise the slot's plain load (slice WS-PF6).
    #[inline]
    pub fn slot_checked_unless(
        &self,
        oop: Oop,
        index: usize,
        shared: impl FnOnce(Tag) -> bool,
    ) -> TrustedSlot {
        if !oop.is_reference() {
            return TrustedSlot::NoSuchSlot;
        }
        let (space, i, shape) = self.object(oop);
        if !shape.format.holds_oops() || index >= shape.len {
            return TrustedSlot::NoSuchSlot;
        }
        if shared(Header1::from_raw(space.load(i + 1)).tag()) {
            return TrustedSlot::Shared;
        }
        let value = Oop::from_raw(space.load(i + shape.body_offset + index));
        // ADR-031 I.2 (measuring build `gc-census`): a load a barrier would see.
        #[cfg(feature = "gc-census")]
        gc_census::load(self, oop, value, gc_census::Path::Plain);
        TrustedSlot::Loaded(value)
    }

    /// Byte `index` of `oop` when `oop` is a reference to a byte object with more than `index`
    /// bytes, else `None`: [`SharedHeap::byte`] with its checks in one locate (slice WS-PF6).
    #[inline]
    pub fn byte_checked(&self, oop: Oop, index: usize) -> Option<u8> {
        if !oop.is_reference() {
            return None;
        }
        let (space, i, shape) = self.object(oop);
        if shape.format != Format::Bytes || index >= shape.len {
            return None;
        }
        // ADR-031 I.2 (measuring build `gc-census`): a byte access, apart.
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, false);
        Some((space.load(i + shape.body_offset + index / 8) >> (8 * (index % 8))) as u8)
    }

    /// Raw word `index` of `oop` when `oop` is a reference to a word object with more than
    /// `index` words, else `None`: [`SharedHeap::word`] with its checks in one locate (slice
    /// WS-PF6).
    #[inline]
    pub fn word_checked(&self, oop: Oop, index: usize) -> Option<u64> {
        if !oop.is_reference() {
            return None;
        }
        let (space, i, shape) = self.object(oop);
        if shape.format != Format::Words || index >= shape.len {
            return None;
        }
        // ADR-031 I.2 (measuring build `gc-census`): a word access, apart.
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, false);
        Some(space.load(i + shape.body_offset + index))
    }

    /// The bytes of `oop` when it is a reference to a byte object, else `None`:
    /// [`SharedHeap::bytes`] with its check in one locate (slice WS-PF6).
    #[inline]
    pub fn bytes_checked(&self, oop: Oop) -> Option<&[u8]> {
        if !oop.is_reference() {
            return None;
        }
        let (space, i, shape) = self.object(oop);
        (shape.format == Format::Bytes).then(|| Self::byte_view(space, i, &shape))
    }

    /// Writes oop slot `index` (a relaxed store: process-owned storage has one writer by
    /// authority, ADR-011 A.2 step 2).
    ///
    /// # Panics
    ///
    /// Panics on a wrong format, an index out of bounds or a deferred reference (never produced
    /// before stage 7).
    ///
    /// The store site's post-write half in [`ByFlag`]'s form (ADR-037 F.3; ADR-030 J.4): one test
    /// of [`HeapConfig::low_latency`], then C.3's predicate where the session engaged the local
    /// space — the primitives', the runtime's and the facilities' stores. The interpreter's twins
    /// store through [`Heap::set_slot_as`] in their mode's form instead.
    #[inline(always)]
    pub fn set_slot(&self, oop: Oop, index: usize, value: Oop) {
        self.set_slot_in::<ByFlag>(oop, index, value, DomainId::NONE);
    }

    /// [`set_slot`](Self::set_slot) with the store site's post-write half in form `F`, by a worker
    /// running `domain` (ADR-037 C.3, F.3): [`Unengaged`]'s is the store without the space.
    #[inline]
    pub(crate) fn set_slot_in<F: StoreForm>(
        &self,
        oop: Oop,
        index: usize,
        value: Oop,
        domain: DomainId,
    ) {
        self.set_slot_inlined::<F>(oop, index, value, domain);
    }

    /// [`set_slot_in`](Self::set_slot_in), always inlined: the on twin's stores
    /// (`Heap::set_slot_as::<Engaged>`; slice WS-Y7), whose predicate the compiler kept out of
    /// line otherwise.
    #[inline(always)]
    pub(crate) fn set_slot_inlined<F: StoreForm>(
        &self,
        oop: Oop,
        index: usize,
        value: Oop,
        domain: DomainId,
    ) {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        debug_assert!(
            !value.is_deferred(),
            "no deferred reference may be stored before stage 7"
        );
        debug_assert!(
            !value.is_reference() || self.contains(value),
            "storing {value:?} into slot {index} of {oop:?}: not a reference into the active \
             space (stale across a collection?)"
        );
        let (space, b) = self.oop_body(oop, index);
        // ADR-033 B.1, B.8: the store site, a no-op in every shipped build but for ADR-037's
        // post-write half in form `F`.
        self.store_site::<F>(oop, space, b, index, value, Overwritten::Relaxed, domain);
        space.store(b + index, value.raw());
    }

    /// Reads oop slot `index` with sequentially consistent ordering (the cells of shared
    /// storage, ADR-011 E.2).
    #[inline]
    pub fn slot_seqcst(&self, oop: Oop, index: usize) -> Oop {
        let (space, b) = self.oop_body(oop, index);
        let value = Oop::from_raw(space.words[b + index].load(Ordering::SeqCst));
        // ADR-031 I.2 (measuring build `gc-census`).
        #[cfg(feature = "gc-census")]
        gc_census::load(self, oop, value, gc_census::Path::SeqCst);
        value
    }

    /// Writes oop slot `index` with sequentially consistent ordering.
    #[inline]
    pub fn set_slot_seqcst(&self, oop: Oop, index: usize, value: Oop) {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        debug_assert!(!value.is_deferred());
        let (space, b) = self.oop_body(oop, index);
        // ADR-033 B.1, B.8: the store site, a no-op in every shipped build but for ADR-037's
        // post-write half, [`ByFlag`]'s form: a shared location's holder is global.
        self.store_site::<ByFlag>(
            oop,
            space,
            b,
            index,
            value,
            Overwritten::SeqCst,
            DomainId::NONE,
        );
        space.words[b + index].store(value.raw(), Ordering::SeqCst);
    }

    /// Compares oop slot `index` with `expected` and, when equal, stores `new`, as one
    /// sequentially consistent operation; answers the previous value as `Err` when it differed.
    #[inline]
    pub fn compare_exchange_slot(
        &self,
        oop: Oop,
        index: usize,
        expected: Oop,
        new: Oop,
    ) -> Result<Oop, Oop> {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        debug_assert!(!new.is_deferred());
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        let (space, b) = self.oop_body(oop, index);
        // ADR-037 C.3 (slice WS-Y2): the post-write half, [`ByFlag`]'s form, before the exchange
        // that would publish `new` — the escape's bits before the store that publishes the
        // reference; an exchange that fails stored nothing, and a value it escaped stays global,
        // which is always safe.
        self.local_half::<ByFlag>(oop, new, DomainId::NONE);
        let exchanged = space.words[b + index]
            .compare_exchange(
                expected.raw(),
                new.raw(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .map(Oop::from_raw)
            .map_err(Oop::from_raw);
        // ADR-033 B.1, B.8: an exchange that took is a store, and passes the store site with the
        // word it found.
        if let Ok(old) = exchanged {
            self.store_site::<Unengaged>(
                oop,
                space,
                b,
                index,
                new,
                Overwritten::Exchanged(old),
                DomainId::NONE,
            );
        }
        // ADR-031 I.2 (measuring build `gc-census`): a failed exchange stores nothing, and is
        // counted apart.
        #[cfg(feature = "gc-census")]
        if exchanged.is_err() {
            gc_census::cas_failed();
        }
        exchanged
    }

    /// The oop slots and the identity hash of a pointer, compiled-code, weak or ephemeron object,
    /// found in one lookup of its header (ADR-019 D.2; slice WS-T2.2): what the versioned protocol
    /// of a shared location needs for one access — an orec slot, a value slot and the orec slot
    /// again, or a value slot and the identity hash its stripe is keyed by — without locating the
    /// object once per load. The slots are the object's words, which the caller loads with the
    /// ordering the protocol prescribes; a store of a reference goes through
    /// [`SharedHeap::set_slot_seqcst`] and its checks, a compare-exchange of an orec — an
    /// immediate — may use the word. The view is valid until the next safepoint (a collection
    /// moves the object). `None` for an immediate or any other format.
    #[inline]
    pub fn pointer_body(&self, oop: Oop) -> Option<PointerBody<'_>> {
        if !oop.is_reference() {
            return None;
        }
        let (space, i, shape) = self.object(oop);
        if !shape.format.holds_oops() {
            return None;
        }
        let body = i + shape.body_offset;
        Some(PointerBody {
            slots: &space.words[body..body + shape.len],
            ident_hash: Header1::from_raw(space.load(i + 1)).ident_hash(),
        })
    }

    /// Reads raw word `index` of a word object.
    #[inline]
    pub fn word(&self, oop: Oop, index: usize) -> u64 {
        let (space, b) = self.body(oop, &[Format::Words], index);
        // ADR-031 I.2 (measuring build `gc-census`): a word access, apart.
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, false);
        space.load(b + index)
    }

    /// Writes raw word `index` of a word object.
    #[inline]
    pub fn set_word(&self, oop: Oop, index: usize, value: u64) {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        let (space, b) = self.body(oop, &[Format::Words], index);
        // ADR-031 I.2 (measuring build `gc-census`).
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, true);
        space.store(b + index, value);
    }

    /// Reads byte `index` of a byte object.
    #[inline]
    pub fn byte(&self, oop: Oop, index: usize) -> u8 {
        let (space, b) = self.body(oop, &[Format::Bytes], index);
        // ADR-031 I.2 (measuring build `gc-census`): a byte access, apart.
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, false);
        (space.load(b + index / 8) >> (8 * (index % 8))) as u8
    }

    /// Writes byte `index` of a byte object as an atomic read-modify-write of its word (ADR-011
    /// A.2 step 2): the other seven bytes of the word are never lost to a concurrent writer of
    /// a neighbouring byte. Never into a completed value (§1.3), whose bytes never change — the
    /// ASCII kind (ADR-021 E.4 b) and `String >> at:`'s positions (slice WS-K54) rely on it —,
    /// which debug builds check.
    pub fn set_byte(&self, oop: Oop, index: usize, value: u8) {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        debug_assert!(
            !self.header0(oop).completed(),
            "writing byte {index} of {oop:?}, a completed value"
        );
        let (space, b) = self.body(oop, &[Format::Bytes], index);
        // ADR-031 I.2 (measuring build `gc-census`).
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, true);
        let shift = 8 * (index % 8);
        let mask = !(0xFFu64 << shift);
        let byte = u64::from(value) << shift;
        space.words[b + index / 8]
            .update(Ordering::Relaxed, Ordering::Relaxed, |w| (w & mask) | byte);
    }

    /// The number of 64-bit units of a byte or word object (ADR-019 D.1: the byte and word
    /// objects of shared storage stripe by their units): a word object's words, the words that
    /// hold a byte object's bytes; `None` for any other format.
    pub fn units(&self, oop: Oop) -> Option<usize> {
        match self.format(oop) {
            Format::Bytes => Some(self.len(oop).div_ceil(8)),
            Format::Words => Some(self.len(oop)),
            _ => None,
        }
    }

    /// Unit `unit` of a byte or word object, one sequentially consistent load (ADR-019 D.1–D.2):
    /// a word object's word `unit`, or the word that holds bytes `8·unit` to `8·unit + 7` of a
    /// byte object — little-endian, the bytes past the object's end zero.
    ///
    /// # Panics
    ///
    /// Panics on another format or a unit out of bounds.
    pub fn unit_seqcst(&self, oop: Oop, unit: usize) -> u64 {
        let (space, word, _) = self.unit_word(oop, unit);
        // ADR-031 I.2 (measuring build `gc-census`): a shared unit's access, apart.
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, false);
        space.words[word].load(Ordering::SeqCst)
    }

    /// Stores the bits of `bits` that `mask` selects into unit `unit` of a byte or word object,
    /// one sequentially consistent read-modify-write of its word (ADR-019 D.2, D.5): the bits
    /// `mask` leaves out — another writer's bytes of the unit — are kept, and a byte object's
    /// bytes past its end stay zero whatever `mask` selects. Never into a completed value (§1.3),
    /// which is no shared location — debug builds check it (ADR-021 E.4 b; slice WS-K54).
    ///
    /// # Panics
    ///
    /// Panics on another format or a unit out of bounds.
    pub fn update_unit_seqcst(&self, oop: Oop, unit: usize, mask: u64, bits: u64) {
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        debug_assert!(
            !self.header0(oop).completed(),
            "writing unit {unit} of {oop:?}, a completed value"
        );
        let (space, word, valid) = self.unit_word(oop, unit);
        // ADR-031 I.2 (measuring build `gc-census`).
        #[cfg(feature = "gc-census")]
        gc_census::unit(self, oop, true);
        let mask = mask & valid;
        space.words[word].update(Ordering::SeqCst, Ordering::SeqCst, |w| {
            (w & !mask) | (bits & mask)
        });
    }

    /// The space, the word index and the mask of the bits within the object of unit `unit` of a
    /// byte or word object.
    fn unit_word(&self, oop: Oop, unit: usize) -> (View<'_>, usize, u64) {
        let (space, i, shape) = self.object(oop);
        let (units, valid) = match shape.format {
            Format::Bytes => {
                let left = shape.len.saturating_sub(unit * 8);
                let valid = if left >= 8 {
                    u64::MAX
                } else {
                    (1u64 << (8 * left)) - 1
                };
                (shape.len.div_ceil(8), valid)
            }
            Format::Words => (shape.len, u64::MAX),
            other => panic!("{oop:?} has format {other:?}, not a byte or word object"),
        };
        assert!(
            unit < units,
            "unit {unit} out of bounds for {oop:?} of {units} units"
        );
        (space, i + shape.body_offset + unit, valid)
    }

    /// The bytes of a byte object.
    ///
    /// # Panics
    ///
    /// Panics when `oop` is not a byte object.
    pub fn bytes(&self, oop: Oop) -> &[u8] {
        let (space, i, shape) = self.object(oop);
        assert_eq!(shape.format, Format::Bytes, "{oop:?} is not a byte object");
        Self::byte_view(space, i, &shape)
    }

    /// The bytes of a byte object as Smalltalk sees them: [`bytes`](Self::bytes) up to its
    /// logical length, a `basicResize:`d object's (H0's RESIZED, D205) — one locate and one
    /// header read, the readers' hot path's (`String >> at:` and `size` through
    /// `mt_authority::read_bytes`; the review RV-PF6's re-check).
    ///
    /// # Panics
    ///
    /// Panics when `oop` is not a byte object.
    pub fn logical_bytes(&self, oop: Oop) -> &[u8] {
        let (space, i, shape) = self.object(oop);
        assert_eq!(shape.format, Format::Bytes, "{oop:?} is not a byte object");
        let body = i + shape.body_offset;
        let len = if shape.header.resized() {
            Self::stored_len(space, body, shape.format, shape.len)
        } else {
            shape.len
        };
        Self::body_bytes(&space.words[body..i + shape.total_words()], len)
    }

    /// The bytes of the byte object whose header is at word `i` of `space`, of shape `shape`.
    fn byte_view<'s>(space: View<'s>, i: usize, shape: &Shape) -> &'s [u8] {
        Self::body_bytes(
            &space.words[i + shape.body_offset..i + shape.total_words()],
            shape.len,
        )
    }

    /// The first `len` bytes of `words`, the body of a byte object ([`SharedHeap::byte_view`],
    /// [`SharedHeap::bytes_there`]).
    #[inline(always)]
    fn body_bytes(words: &[AtomicU64], len: usize) -> &[u8] {
        // SAFETY: `AtomicU64` has the layout of `u64`; `u8` has alignment 1 and no invalid bit
        // patterns; the view covers exactly the `words.len() * 8` initialised bytes of `words`
        // and borrows them for the same lifetime. The bytes have one writer (their owner, or the
        // allocator while under construction) and the collector moves nothing while the reader
        // is running, so no other thread writes them during the borrow. On `bytes_there`'s path
        // the words are a place read earlier, and freedom from data races rests on its stamp
        // check: the place was read in this heap while no round was open, and no round has
        // opened since, so the words are still that byte object's body and nothing has been
        // copied or slid over them (a place read in another heap or before a round answers
        // nothing). Byte order within a word is the host's, pinned to little-endian by the
        // `compile_error!` above.
        let all =
            unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), words.len() * 8) };
        &all[..len]
    }

    /// This heap's number among the process's heaps (from 1, never reused; slice WS-T0).
    #[inline]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The bytes of `oop`, as [`SharedHeap::bytes`] answers them, and where they lie, for a reader
    /// that reads them again and again — the interpreter's fetch, once per activation (slice
    /// WS-T0) —: `None` when `oop` is not a byte object (an immediate, the null word, another
    /// format), as [`SharedHeap::format`] tells; a reference outside the heap panics as there.
    /// Read them again with [`SharedHeap::bytes_there`], which answers them while no round of the
    /// handshake has opened since.
    ///
    /// The place is stamped with the round only when none is open: between a round's opening and
    /// this worker's park the object has not moved yet but may before this worker runs again,
    /// while the epoch it would be stamped with stays the same, so the place answered then is
    /// [`BytesAt::NOWHERE`] (the bytes are this call's to read; the next read locates the object
    /// again). The epoch is read before `released`: a round opened between the two reads is
    /// either seen open or bumps the epoch past the stamp.
    pub fn bytes_and_place(&self, oop: Oop) -> Option<(&[u8], BytesAt)> {
        if !oop.is_reference() {
            return None;
        }
        let epoch = self.handshake.epoch_relaxed();
        let open = self.handshake.released_relaxed() != epoch;
        let (space, i, shape) = self.object(oop);
        if shape.format != Format::Bytes {
            return None;
        }
        debug_assert!(space.covers(oop.raw()), "{oop:?} lies outside its space");
        let at = if open {
            BytesAt::NOWHERE
        } else {
            BytesAt {
                serial: self.serial,
                epoch,
                space: ((oop.raw() - self.spaces[0].base) >> SPACE_SHIFT) as usize & (SPACES - 1),
                first: i + shape.body_offset,
                len: shape.len,
            }
        };
        Some((Self::byte_view(space, i, &shape), at))
    }

    /// The bytes at `at`, as [`SharedHeap::bytes`] answers them for the object whose place
    /// [`SharedHeap::bytes_and_place`] read; `None` when `at` was read in another heap or a round
    /// of the handshake has opened since (the object may have moved: read its place again), and
    /// for [`BytesAt::NOWHERE`]. No header is read: the stamp's two compares, then a borrow of the
    /// space's words, checked once against their length.
    #[inline(always)]
    pub fn bytes_there(&self, at: &BytesAt) -> Option<&[u8]> {
        if at.serial != self.serial || at.epoch != self.handshake.epoch_relaxed() {
            return None;
        }
        let space = &self.spaces[at.space & (SPACES - 1)];
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        let words = space.words.get(at.first..at.first + at.len.div_ceil(8))?;
        Some(Self::body_bytes(words, at.len))
    }

    /// Copies `data` into a byte object of exactly `data.len()` bytes: construction storage or
    /// an identity object, never a completed value (§1.3; ADR-021 E.4 b, slice WS-K54), which
    /// debug builds check.
    ///
    /// # Panics
    ///
    /// Panics on a length mismatch or a wrong format.
    pub fn set_bytes(&self, oop: Oop, data: &[u8]) {
        #[cfg(debug_assertions)]
        issued_again::stores(self, oop);
        // ADR-033 stage C (test build `frozen-verify`, G.8): the region verifier's write guard.
        #[cfg(feature = "frozen-verify")]
        self.guard_region(oop);
        let (space, i, shape) = self.object(oop);
        assert_eq!(shape.format, Format::Bytes, "{oop:?} is not a byte object");
        assert_eq!(data.len(), shape.len, "byte length mismatch for {oop:?}");
        debug_assert!(
            !shape.header.completed(),
            "writing the bytes of {oop:?}, a completed value"
        );
        let body = i + shape.body_offset;
        for (k, chunk) in data.chunks(8).enumerate() {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            space.store(body + k, u64::from_le_bytes(word));
        }
    }

    /// The object ID if one was assigned; never assigns.
    pub fn peek_id(&self, oop: Oop) -> Option<ObjectId> {
        lock(&self.ids).get(oop)
    }

    /// `true` when the object has an ID (HAS_ID).
    pub fn has_id(&self, oop: Oop) -> bool {
        self.header0(oop).has_id()
    }

    /// Number of live objects with an ID (the diagnostic ADR-001 points at).
    pub fn id_count(&self) -> usize {
        lock(&self.ids).len()
    }

    /// Runs `f` over the side table of object IDs (diagnostics: "how many objects have IDs").
    pub fn with_id_table<R>(&self, f: impl FnOnce(&IdTable) -> R) -> R {
        f(&lock(&self.ids))
    }

    /// The ID generator (high-water mark and key), a snapshot.
    pub fn id_generator(&self) -> IdGenerator {
        *lock(&self.idgen)
    }

    /// Moves the ID high-water mark forward (exhaustion tests and diagnostics;
    /// [`IdGenerator::advance_high_water_mark`]).
    pub fn advance_id_high_water_mark(&self, mark: u64) {
        lock(&self.idgen).advance_high_water_mark(mark);
    }

    pub(crate) fn worker_with_open(&self, attempt: mt_core::AttemptId) -> Option<WorkerId> {
        lock(&self.open_attempts).get(&attempt).copied()
    }
}

/// The per-worker heap handle (the `WorkerHeap` of ADR-011 A.2): the worker's TLAB and attempt
/// frames, identity-hash stream, ID block, allocation statistics and handshake slot over the
/// [`SharedHeap`] it dereferences to. One per worker thread; `Send`, not `Sync`.
pub struct Heap {
    shared: Arc<SharedHeap>,
    slot: Arc<WorkerSlot>,
    worker: WorkerId,
    state: WorkerState,
    alloc_stats: AllocStats,
    /// What the run on this worker may still allocate, while it has a limit ([`run_limit`]).
    run_limit: run_limit::RunLimit,
    /// The collection count this worker's TLAB was opened under: a change means the TLAB is
    /// gone (the chunk table was rebuilt while this worker was parked or idle).
    collections_seen: u64,
    /// Allocations since the last stress collection of this worker.
    pub(crate) stress_count: u32,
    /// Whether this worker holds the world stopped ([`Heap::stop_world`]): it may not allocate,
    /// since it could not collect inside its own round.
    pub(crate) stopping: bool,
    /// The wait of a requester for leadership while another leads ([`Heap::lead`]).
    lead_backoff: handshake::Backoff,
    /// The last round when this worker began to ask for the lead it has not got yet, or
    /// [`handshake::WAITS_NOT`].
    lead_since: u64,
    /// The last round this worker led, 0 for none.
    led: u64,
    /// What `publish_tlab` last wrote into the chunk table — `(collections_seen, chunk, top)`
    /// of a single allocation frame — so that an unchanged TLAB is not published again.
    pub(crate) published: std::cell::Cell<Option<(u64, usize, usize)>>,
    /// The running domain (ADR-037 C.3; [`Heap::running_domain`]): [`DomainId::NONE`] until slice
    /// WS-Y3 attaches domains where a quantum starts.
    running_domain: DomainId,
    /// This worker's per-allocation counts of the local space (ADR-037; the review RV-Y4's S2),
    /// plain, added into the heap's counters at the worker's slow points.
    pub(crate) local_tally: local::LocalTally,
    /// The shared objects admitted since this worker might have stopped last ([`admitted`]).
    #[cfg(debug_assertions)]
    admitted: admitted::Admitted,
}

impl std::fmt::Debug for Heap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Heap")
            .field("worker", &self.worker)
            .field("shared", &*self.shared)
            .finish()
    }
}

impl Deref for Heap {
    type Target = SharedHeap;

    fn deref(&self) -> &SharedHeap {
        &self.shared
    }
}

impl Drop for Heap {
    fn drop(&mut self) {
        // ADR-037 H (the review RV-Y3's F6): a domain this handle attached goes back to its
        // heap's registry, so the thread's slot names no domain of a heap whose handle is gone.
        self.local_detach();
        self.publish_tlab();
        // ADR-033 B.4, B.8 (test build `barrier-verify`): the slot's log has no registered thread
        // any more, and this thread's thread-local no longer names it.
        #[cfg(feature = "barrier-verify")]
        barrier_verify::detached(&self.shared, &self.slot);
        self.slot.detach(self.state.hash_state());
        // ADR-033 B.4 (measuring build `gc-census`; slice WS-Z1): the thread-local cleared at
        // detach.
        #[cfg(feature = "gc-census")]
        gc_census::detach_worker(self.worker.0);
    }
}

impl Heap {
    /// A fresh heap with `config.workers` slots, attached to worker 0.
    pub fn new(config: HeapConfig) -> Heap {
        SharedHeap::new(config).attach(WorkerId(0))
    }

    /// A heap with [`HeapConfig::default`].
    pub fn with_defaults() -> Heap {
        Heap::new(HeapConfig::default())
    }

    /// The shared object memory.
    pub fn shared(&self) -> &Arc<SharedHeap> {
        &self.shared
    }

    /// This handle's worker.
    pub fn worker(&self) -> WorkerId {
        self.worker
    }

    /// This handle's slot (the attention word the dispatch loop polls).
    pub fn worker_slot(&self) -> &Arc<WorkerSlot> {
        &self.slot
    }

    /// The attention word of this worker: non-zero when a safepoint is requested
    /// ([`ATTN_SAFEPOINT`]) or the thread should stop ([`ATTN_STOP`]). One relaxed load.
    #[inline]
    pub fn attention(&self) -> u32 {
        self.slot.attention()
    }

    /// Runs `run`, a quantum of a process, with this worker's attention word as the alarm for a large
    /// stack that grows meanwhile ([`ATTN_STACK`]). The bit is clear again when it answers.
    pub fn with_growth_alarm<R>(&mut self, run: impl FnOnce(&mut Heap) -> R) -> R {
        let slot = Arc::clone(&self.slot);
        let word = slot.attention_word();
        let answer = mt_core::stack::growth_alarmed(word, ATTN_STACK, || run(self));
        if word.load(Ordering::Relaxed) & ATTN_STACK != 0 {
            word.fetch_and(!ATTN_STACK, Ordering::Relaxed);
        }
        answer
    }

    /// The view the JIT's compiled code reads (ADR-036 B.3, B.7; [`JitView`]). On Windows'
    /// reservation arm (slice WS-J2a) each space's words are named as the interpreter's views
    /// borrow them: the reservation's first word and its own bump pointer, below which every word
    /// is committed, so that compiled code's `locate` reaches no word a decommit gave back. `None`
    /// for no system today (an `Option` for a heap that could give compiled code no view).
    pub fn jit_view(&self) -> Option<JitView<'_>> {
        let mut spaces = [[0usize; 2]; SPACES];
        for (k, space) in self.shared.spaces.iter().enumerate() {
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            {
                spaces[k] = [
                    space.words.as_ptr() as usize,
                    std::ptr::from_ref(&space.bump) as usize,
                ];
            }
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            {
                spaces[k] = space.jit_addresses();
            }
        }
        Some(JitView {
            attention: std::ptr::from_ref(self.slot.attention_word()) as usize,
            base: self.shared.spaces[0].base,
            spaces,
            local_owner: self.shared.local_owner_address(),
            local_escaped: self.shared.local_escaped_address(),
            running_domain: self.running_domain.get(),
            heap: std::marker::PhantomData,
        })
    }

    /// The body words of the pointer object `oop` (a format whose body holds oops), as the JIT's
    /// compiled code reads them (ADR-036 B.2; slice WS-J1b: the code table's methods, held by a
    /// weak object): a shared borrow of the heap's own words, so that compiled code given its
    /// address and length reads only words the object holds; `None` for anything else. Valid until
    /// the next collection, which may move the object: compiled code takes it again after every
    /// point at which one may run.
    pub fn jit_body(&self, oop: Oop) -> Option<&[AtomicU64]> {
        if !self.shared.contains(oop) {
            return None;
        }
        // On the reservation's arm the space's view lends the words below its bump pointer.
        let (space, i, shape) = self.shared.object(oop);
        if !shape.format.holds_oops() {
            return None;
        }
        let start = i + shape.body_offset;
        space.words.get(start..start.checked_add(shape.len)?)
    }

    /// Adds a worker slot and answers its id (an attach point for another thread;
    /// [`SharedHeap::ensure_workers`]). Quiescent: call it before the workers start.
    pub fn add_worker(&self) -> WorkerId {
        let n = self.shared.worker_count();
        self.shared.ensure_workers(n + 1);
        WorkerId(n)
    }

    /// Allocation counts and words of this worker per [`mt_core::AllocationClass`].
    pub fn alloc_stats(&self) -> &AllocStats {
        &self.alloc_stats
    }

    /// Hash-stream state of a worker (saved with the image; tests compare it across restore):
    /// this handle's own, or the value another worker published at its last safepoint.
    pub fn hash_stream_state(&self, worker: WorkerId) -> u64 {
        if worker == self.worker {
            self.state.hash_state()
        } else {
            self.shared
                .worker_slot_of(worker)
                .map_or(0, |s| s.published_hash_state())
        }
    }

    /// The chunk table of the active semispace, sorted by start, with this worker's chunk tops
    /// published.
    pub fn chunks(&self) -> Vec<Chunk> {
        self.publish_tlab();
        lock(&self.shared.chunks).chunks.clone()
    }

    /// The object ID, assigned on first request (§2.1, §2.5): the worker takes a counter block,
    /// the value goes through the keyed bijection, the result is recorded in the `IdTable` and
    /// HAS_ID is set. Repeated requests answer the same ID; two workers asking for the same
    /// object at once agree because the check and the insertion run under the table's lock.
    pub fn object_id(&mut self, worker: WorkerId, oop: Oop) -> Result<ObjectId, IdExhausted> {
        debug_assert_eq!(worker, self.worker);
        // ADR-037 C.4, G (slice WS-Y3): an object with an ID escapes (the IdTable keys it by its
        // address, and any process may name it by the ID).
        self.shared.local_escape(oop);
        let (space, i) = self.shared.locate(oop);
        let mut ids = lock(&self.shared.ids);
        let h0 = Header0::from_raw(space.load(i));
        if h0.has_id() {
            return Ok(ids.get(oop).expect("HAS_ID implies an IdTable entry"));
        }
        let id = {
            let mut idgen = lock(&self.shared.idgen);
            let counter = self.state.next_counter(&mut idgen)?;
            idgen.id_of_counter(counter)
        };
        // One atomic read-modify-write: RESIZED is written outside the ID table's lock.
        space.or_bits(i, Header0::HAS_ID);
        assert!(
            ids.insert(oop, id),
            "a fresh ID for an object without HAS_ID"
        );
        Ok(id)
    }

    /// After a round: the TLAB is gone when a collection happened meanwhile.
    fn refresh(&mut self) {
        let now = self.shared.collections();
        if now != self.collections_seen {
            self.collections_seen = now;
            self.state.forget_chunks();
        }
    }

    /// Parks at a requested safepoint, standing at `place`: lends `roots`, acknowledges, spins
    /// until the round is released. `false` when no round is requested (the attention word is
    /// clear).
    pub(crate) fn park_if_requested(&mut self, roots: &mut [&mut dyn Roots], place: Place) -> bool {
        if self.slot.attention() & ATTN_SAFEPOINT == 0 {
            return false;
        }
        let epoch = self.shared.handshake.epoch();
        self.publish_tlab();
        self.local_flush_tally();
        let mut several = Several(roots);
        self.slot.park(&mut several, self.state.hash_state(), place);
        let mut backoff = handshake::Backoff::new();
        while !self.shared.handshake.released(epoch) {
            // ADR-032 B.1: a parked worker takes a seat of the round's copy when one is offered.
            if self.shared.help_copy() {
                backoff.reset();
                continue;
            }
            // Slice WS-PF7: a stop that lasts, the worker sleeps until the release or a seat
            // offer wakes it.
            if backoff.snooze_or_sleep() {
                let shared = &self.shared;
                self.slot.sleep(|| {
                    (!shared.handshake.released(epoch) && !shared.copy_offered()).then_some(epoch)
                });
            }
        }
        self.slot.unpark();
        self.refresh();
        true
    }

    /// Leads a round of `kind` with the world stopped: takes leadership (parking through the
    /// rounds of other requesters meanwhile), waits until every other worker is parked or held,
    /// collects when `kind` is a collection (tracing `roots`, the lent roots and the heap's own;
    /// `cause` says why, for the threshold; `request` the words of the allocation that found the
    /// space full, carried into the round for ADR-034 B.2's switch, 0 for a requested collection),
    /// runs `f`, releases everyone. Answers `true` when this call led a collection and `false` when
    /// it parked through another requester's round instead (the caller re-evaluates). A panic
    /// between the round's open and its close, other workers stopped, ends the process, its
    /// message printed first (slice WS-K88; `handshake::or_abort_in_stop`). The collection counts
    /// under the trigger its cause names ([`Trigger::of`]; [`lead_as`](Self::lead_as)).
    pub(crate) fn lead(
        &mut self,
        roots: &mut [&mut dyn Roots],
        kind: RoundKind,
        cause: Cause,
        request: usize,
        f: impl FnOnce(&mut Heap, &mut [&mut dyn Roots]),
    ) -> bool {
        self.lead_as(roots, kind, cause, Trigger::of(cause), request, f)
    }

    /// [`lead`](Self::lead), a collection's round counting under `trigger` (slice WS-E11; ADR-032
    /// E, E.10): at the collection's end, inside the round, the trigger's count and the pause's
    /// bucket count it ([`SharedHeap::collection_counts`]) — the idle trigger's collections, its
    /// backstop's and the local space's stops name their own; every other leader its cause's.
    pub(crate) fn lead_as(
        &mut self,
        roots: &mut [&mut dyn Roots],
        kind: RoundKind,
        cause: Cause,
        trigger: Trigger,
        request: usize,
        f: impl FnOnce(&mut Heap, &mut [&mut dyn Roots]),
    ) -> bool {
        debug_assert!(
            !self.stopping,
            "a round inside this worker's own world stop"
        );
        self.may_stop();
        let me = self.worker.0;
        if !self.try_lead() {
            // The others know of it until the caller looks whether it still needs the round.
            self.wait_to_lead();
            if self.park_if_requested(roots, Place::Inside) {
                self.lead_backoff.reset();
            } else {
                self.lead_backoff.snooze();
            }
            self.slot.wait_no_more(&self.shared.handshake);
            return false;
        }
        self.lead_backoff.reset();
        // ADR-032 E.3, F item 3 (the review's finding M2): the work between rounds on the idle
        // semispace — the next copy's to-space — stops at its slice's end before a collection's
        // round opens; the workers run meanwhile.
        if kind == RoundKind::Collect {
            self.shared.copiers.background().cancel_and_join();
        }
        let slots = self.shared.slots();
        // Slice WS-PF7 (`gc-log`): the round's whole stop, from its open to its close's end.
        #[cfg(feature = "gc-log")]
        let log = StopLog::begin();
        let (epoch, others) = self.shared.handshake.open(me, kind, &slots);
        self.led = epoch;
        let stopped = others.len();
        // Slice WS-K88: from the open to the close the other workers wait for this leader, so a
        // panic in between ends the process, its message printed first; a leader alone unwinds
        // (`handshake::or_abort_in_stop`).
        let posted = handshake::or_abort_in_stop(me, kind, stopped, || {
            // ADR-032 B.4: a collection wakes the copy threads its seats need beyond the stopped
            // workers before it waits for them, so that the wake overlaps the stop.
            let wanted = if kind == RoundKind::Collect {
                self.shared.copy_threads_wanted(cause, others.len())
            } else {
                0
            };
            let round = self.shared.copiers.wake(wanted);
            self.shared.handshake.wait_parked(&others);
            self.publish_tlab();
            if kind == RoundKind::Collect {
                self.collect_in_round(roots, &others, cause, trigger, request, round.woken, None);
            }
            // The copy threads woken for the round park again (also on a panic's unwinding).
            drop(round);
            f(self, roots);
            self.refresh();
            // ADR-032 E.3, F item 3: the collection's work between rounds is posted before the
            // round closes, so that the next leader's cancellation, which follows the close,
            // sees it.
            kind == RoundKind::Collect && self.shared.post_pages()
        });
        self.shared.handshake.close(epoch, &others);
        if kind == RoundKind::Collect {
            #[cfg(feature = "gc-log")]
            log.amend(&self.shared);
            self.after_collecting(stopped, posted);
        }
        true
    }

    /// The collection of a round this worker leads, every worker in `others` stopped and this
    /// one's TLAB published ([`lead_as`](Self::lead_as); [`WorldStop::collect_with`], with a plan
    /// that gives objects another shape): `woken` copy threads wait for its seats. Answers how many
    /// instances got another shape, by the plan's maps.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn collect_in_round(
        &self,
        roots: &mut [&mut dyn Roots],
        others: &[&WorkerSlot],
        cause: Cause,
        trigger: Trigger,
        request: usize,
        woken: usize,
        reshaping: Option<reshape::Reshaping<'_>>,
    ) -> Vec<u64> {
        // ADR-032 E.11.7's F1 (slice WS-LS1): the young space's stop is allocation-driven
        // where it was needed — its leader finds space 3 carved out at the round's start.
        let driven = match trigger {
            Trigger::Threshold => true,
            Trigger::LocalSpaceFull => self.shared.local_carved_out(),
            _ => false,
        };
        // At most the leader, the stopped workers and the woken copy threads (the review's
        // finding m2): a leader that copies alone lays the heap out at one thread's chunk.
        let threads = self
            .shared
            .collection_threads(cause)
            .min(1 + others.len() + woken);
        let reshaped = self
            .shared
            .collect_world(roots, others, cause, threads, request, reshaping);
        // Slice WS-E11: the collection's trigger and its pause's bucket, at its end.
        let (pause, collections) = {
            let stats = lock(&self.shared.stats);
            (stats.last_pause, stats.collections)
        };
        self.shared.rule.counts.note(trigger, pause);
        // ADR-032 E.11 (slice WS-LS1): the low-space levels' step, inside the round.
        if !matches!(cause, Cause::CountUp(_)) {
            let _mark = self.shared.rule.low.step(
                self.shared.live.load(Ordering::Acquire),
                self.shared.rule.low.bound(),
                driven,
                collections,
                {
                    let now = std::time::Instant::now();
                    now.checked_sub(pause).unwrap_or(now)
                },
                pause,
            );
            #[cfg(feature = "gc-log")]
            if let Some(mark) = _mark {
                gc_log::amend_low_space(mark.name());
            }
        }
        reshaped
    }

    /// What a collection's leader does once its round, with `stopped` other workers, is closed;
    /// `posted` whether the collection left work between rounds.
    pub(crate) fn after_collecting(&self, stopped: usize, posted: bool) {
        // ADR-032 E.11.4 part 1 (slice WS-LS1): the reporter's lines, after the release, never
        // inside the stop.
        for line in self.shared.rule.low.take_lines() {
            eprintln!("{line}");
        }
        // ADR-032 B.4: once a collection's live words pass the mark, the copy threads are created,
        // after the round, never inside one.
        if self.shared.live.load(Ordering::Acquire) >= self.shared.config.copy_threads_at_live_words
        {
            self.shared.ensure_copy_threads(stopped);
        }
        // D108 (measuring build `count-up-knobs`): the threads of a probe armed by this round's
        // collection, made after the round as B.4 makes every copy thread.
        #[cfg(feature = "count-up-knobs")]
        self.shared.ensure_probe_threads(stopped);
        // Copy thread 0 runs it after the release, created now when none exists (B.4).
        if posted {
            self.shared.copiers.start_background();
        }
    }

    /// Runs `f` with the world stopped and nothing moved (authority quiescence, ADR-002; image
    /// save; diagnostics). `roots` are this worker's holders, lent when the call has to park
    /// through another requester's round first. Every other worker has reached a safepoint —
    /// and, through the executor, flushed its authority caches — when `f` runs.
    pub fn quiesce(
        &mut self,
        roots: &mut [&mut dyn Roots],
        f: impl FnOnce(&mut Heap, &mut [&mut dyn Roots]),
    ) {
        let mut f = Some(f);
        while !self.lead(
            roots,
            RoundKind::Quiesce,
            Cause::Requested,
            0,
            |heap, roots| f.take().expect("led once")(heap, roots),
        ) {}
    }

    /// A collection of this heap copied by `threads` threads, the leader included (ADR-032 D.4):
    /// the count-up's copies of its scratch heap, never a program's.
    pub(crate) fn collect_at(&mut self, roots: &mut dyn Roots, threads: usize) {
        while !self.lead(
            &mut [&mut *roots],
            RoundKind::Collect,
            Cause::CountUp(threads),
            0,
            |_, _| (),
        ) {}
    }

    /// Stop-the-world semispace collection, led by this worker: every oop reachable from
    /// `roots`, from the heap's own roots (`nil`, the image root, the class table) and from the
    /// roots the other workers lent at their safepoints is copied to the other semispace; the
    /// `IdTable` is rebuilt for the survivors with HAS_ID; references into discarded chunks are
    /// cleared to `nil`, and a weak object's slots as the weak policy treats its tag (ADR-023
    /// B.2; [`weak`]); every worker's TLAB is gone afterwards.
    pub fn collect(&mut self, roots: &mut [&mut dyn Roots]) {
        while !self.lead(roots, RoundKind::Collect, Cause::Requested, 0, |_, _| ()) {}
    }

    /// [`collect`](Self::collect) for the process-local young space (ADR-037 A.3, B.1's build notes
    /// 1): the global stop a refill asks when space 3 is carved out, a requested collection to the
    /// heap rule as before, counted under [`Trigger::LocalSpaceFull`] (slice WS-E11) so that the
    /// System view tells the young space's stops from the program's requests.
    ///
    /// Answers whether this call led the stop. `false` when the worker parked through another
    /// worker's collection instead, which emptied space 3 as well: the caller carves again and
    /// asks again only if still refused, as `reserve_after_collecting` does for the global carve
    /// (ADR-032 E.11.7's F3 (a); slice WS-LS0 — before it the call led a stop of its own anyway, so
    /// that N domains refused at once gave N stops, the later ones freeing nothing).
    pub fn collect_for_local_space(&mut self, roots: &mut [&mut dyn Roots]) -> bool {
        let seen = self.shared.collections();
        loop {
            if self.lead_as(
                roots,
                RoundKind::Collect,
                Cause::Requested,
                Trigger::LocalSpaceFull,
                0,
                |_, _| (),
            ) {
                return true;
            }
            if self.shared.collections() != seen {
                self.needs_no_round();
                return false;
            }
        }
    }

    /// A requested collection that compacts the heap in place and gives memory back
    /// (`RuntimeDiagnostics collectGarbageCompacting`; ADR-034 B.4; slice WS-RC2), led by this
    /// worker as [`Heap::collect`] is: under every setting of [`HeapConfig::compaction`] but
    /// [`Compaction::Never`], where it copies, the idle semispace's pages are given back in its
    /// pause before the side tables are touched, then the active semispace is compacted
    /// (`crate::compact`), and after it the active one's pages above the threshold and its tails
    /// and the side tables' pages are given back; no touch ahead is planned until the next
    /// collection, so that an application about to go idle returns memory. Its price is the next
    /// copy's first touch of the pages given back (B.4). Where the side tables are refused it
    /// copies (C.4).
    pub fn collect_compacting(&mut self, roots: &mut [&mut dyn Roots]) {
        while !self.lead(roots, RoundKind::Collect, Cause::Compacting, 0, |_, _| ()) {}
    }

    /// A requested collection that **re-forms the frozen code region** first
    /// (`RuntimeDiagnostics collectCodeGarbage`; ADR-033 G.7, H.9; the administrator's decision
    /// D136; slice WS-FC3), led by this worker as [`Heap::collect`] is: in one stop a full mark
    /// from the roots with the region traced and its outward list no root, the region's dead
    /// objects reclaimed by a slide over its range, the surviving new code — the installed
    /// methods compiled since the load or the last re-form, with what G.1's rule takes from them
    /// — folded in above the slid top, then the semispace's copy. Under a ceiling where the copy
    /// would not fit even with the region's garbage counted (ADR-034 B.2), the re-form is declined
    /// and the collection runs as a requested one. Without a region (`--gc-frozen-code off`, a
    /// heap no load made) a requested collection.
    /// [`SharedHeap::frozen_code`] reads the re-forms' record.
    pub fn collect_code_garbage(&mut self, roots: &mut [&mut dyn Roots]) {
        while !self.lead(roots, RoundKind::Collect, Cause::CodeGarbage, 0, |_, _| ()) {}
    }

    /// A safepoint (ADR-011 A.2): when [`Heap::attention`] has [`ATTN_SAFEPOINT`] set, lends
    /// `roots` and parks until the round is released; a no-op otherwise. The caller flushes its
    /// authority caches first (quiescence, ADR-002). It may stand inside an operation, with a
    /// length or a slot number in a local: a clean stop ([`Heap::stop_world_clean`]) does not
    /// begin while it parks here. The executor's own is
    /// [`safepoint_between`](Self::safepoint_between).
    pub fn safepoint(&mut self, roots: &mut [&mut dyn Roots]) {
        self.may_stop();
        self.park_if_requested(roots, Place::Inside);
    }

    /// Stops the world and answers the stop (the code-modification boundary of ADR-015 H7, which
    /// `mt_interp` drives): leads a quiescence round — parking through the rounds of other
    /// requesters meanwhile, with `roots` lent — and returns once every other worker is parked
    /// at a safepoint or held idle. While the [`WorldStop`] lives nothing moves and no other
    /// worker runs; the caller rewrites runtime metadata through it (it dereferences to this
    /// handle) without allocating from the heap — a debug build asserts that — and dropping it
    /// releases the round, which every worker acquires before it runs again. Waiting to lead is
    /// a GC point: no oop may live in a Rust local across this call.
    pub fn stop_world(&mut self, roots: &mut [&mut dyn Roots]) -> WorldStop<'_> {
        self.may_stop();
        self.take_lead(roots, Place::Inside);
        let (epoch, slots, others) = self.open_stop();
        WorldStop::new(self, epoch, slots, others, 0)
    }

    /// Takes the lead of the rounds, parking at `place` through those of other requesters
    /// meanwhile, of which each leads once more at most. A GC point.
    #[inline(always)]
    pub(crate) fn take_lead(&mut self, roots: &mut [&mut dyn Roots], place: Place) {
        if !self.try_lead() {
            self.wait_for_the_lead(roots, place);
        }
    }

    /// [`take_lead`](Self::take_lead) where another worker leads or has the turn.
    #[cold]
    #[inline(never)]
    fn wait_for_the_lead(&mut self, roots: &mut [&mut dyn Roots], place: Place) {
        self.wait_to_lead();
        let mut backoff = handshake::Backoff::new();
        while !self.try_lead() {
            if self.park_if_requested(roots, place) {
                backoff.reset();
            } else {
                backoff.snooze();
            }
        }
        self.slot.wait_no_more(&self.shared.handshake);
    }

    /// Takes the lead where nobody has it and no other worker has the turn (`handshake`'s "Whose turn it
    /// is").
    #[inline(always)]
    pub(crate) fn try_lead(&mut self) -> bool {
        if self.shared.handshake.is_waited_for() && self.leaves_the_turn() {
            return false;
        }
        let leads = self.shared.handshake.try_lead(self.worker.0);
        if leads {
            self.lead_since = handshake::WAITS_NOT;
        }
        leads
    }

    /// Whether another worker waits that waited already when this one last led.
    #[cold]
    fn leaves_the_turn(&self) -> bool {
        let waits =
            |slot: &Arc<WorkerSlot>| slot.id() != self.worker.0 && slot.waits_since() <= self.led;
        self.led > 0 && self.shared.slots().iter().any(waits)
    }

    /// This worker waits to lead, since it first asked for the round it still wants.
    #[cold]
    fn wait_to_lead(&mut self) {
        if self.lead_since == handshake::WAITS_NOT {
            self.lead_since = self.shared.handshake.epoch();
        }
        self.slot
            .wait_to_lead(&self.shared.handshake, self.lead_since);
    }

    /// The round that [`lead`](Self::lead) could not lead is not needed any more.
    pub(crate) fn needs_no_round(&mut self) {
        self.lead_since = handshake::WAITS_NOT;
    }

    /// Opens a quiescence round, whose lead this worker has, and answers once every other worker is
    /// parked or held: the round's epoch, the worker slots and the numbers of the others.
    pub(crate) fn open_stop(&mut self) -> (u64, Vec<Arc<WorkerSlot>>, Vec<u32>) {
        let me = self.worker.0;
        let slots = self.shared.slots();
        let (epoch, others) = {
            let (epoch, others) = self.shared.handshake.open(me, RoundKind::Quiesce, &slots);
            self.led = epoch;
            // Slice WS-K88 (its review's nit): from the open on the others wait for this leader,
            // so a panic before the stop is handed out ends the process too.
            handshake::or_abort_in_stop(me, RoundKind::Quiesce, others.len(), || {
                self.shared.handshake.wait_parked(&others);
                self.publish_tlab();
            });
            (epoch, others.iter().map(|s| s.id()).collect())
        };
        (epoch, slots, others)
    }

    /// A managed wait: `roots` are lent for its duration (the slot is `IDLE`, which a leader may
    /// take to `HELD` and trace), `wait` runs — it must not touch the heap —, and the worker
    /// resumes once no leader holds it. Answers what `wait` answered. A panic in `wait` goes on
    /// after the worker took its roots back: they lie in frames the unwinding leaves, which a
    /// leader must not trace.
    pub fn idle<R>(&mut self, roots: &mut [&mut dyn Roots], wait: impl FnOnce() -> R) -> R {
        self.may_stop();
        self.publish_tlab();
        self.local_flush_tally();
        let mut several = Several(roots);
        self.slot.go_idle(&mut several, self.state.hash_state());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(wait));
        // ADR-032 B.1: while a leader holds this worker, it takes a seat of the round's copy when
        // one is offered.
        let shared = &self.shared;
        self.slot.wake_helping(
            &shared.handshake,
            || shared.help_copy(),
            || shared.copy_offered(),
        );
        self.refresh();
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    /// Registers the calling thread as the one that waits in this handle's managed waits
    /// ([`Heap::idle`]; ADR-032 A.1, B.1, the review's finding M1): a collection's leader unparks
    /// it while it holds the worker, so that it joins the copy instead of sleeping out its idle
    /// slice. [`SharedHeap::attach`] registers the attaching thread; whoever moves a handle to
    /// another thread registers that one once — the executor's `run_worker` at its start, the
    /// session on its own thread. Nothing is stored per idle entry.
    pub fn register_idle_thread(&self) {
        self.slot.register_thread();
        // ADR-033 B.4, B.8 (test build `barrier-verify`): this thread's stores go to the slot's
        // log through the thread-local set here, and nowhere else.
        #[cfg(feature = "barrier-verify")]
        barrier_verify::register(&self.shared, &self.slot);
        // ADR-033 B.4, D.2 (measuring build `gc-census`; slice WS-Z1): the thread-local that names
        // the worker whose record buffer this thread appends to, set here and nowhere else.
        #[cfg(feature = "gc-census")]
        gc_census::register_worker(self.worker.0);
    }
}

/// A stopped world, led by one worker ([`Heap::stop_world`]): every other attached worker is
/// parked at a safepoint or held idle until the stop is dropped. It dereferences to the leader's
/// heap handle; heap allocation is not allowed while it lives (the leader cannot collect inside
/// its own round; [`Heap::alloc_with`] asserts it in debug builds). Dropping it releases the
/// round: the leader's writes happen before every other worker's next step (ADR-015 H2/H7: the
/// release store of `released`, acquired by the parked workers; the `HELD → IDLE` exchange for
/// idle ones). A panic that unwinds it while other workers are stopped ends the process instead
/// of releasing them into metadata half rewritten (slice WS-K88, as a round's leader's panic does:
/// `handshake::or_abort_in_stop`); a leader alone unwinds.
pub struct WorldStop<'h> {
    heap: &'h mut Heap,
    epoch: u64,
    slots: Vec<Arc<WorkerSlot>>,
    others: Vec<u32>,
    /// Whether the thread was unwinding already when the stop began (a drop's stop), so that only
    /// a panic inside the stop ends the process.
    unwinding: bool,
    /// The rounds opened until every other worker stood between two instructions, this one
    /// included; 0 where the stop did not ask ([`Heap::stop_world`]).
    clean: u32,
    /// The collection this stop ran ([`WorldStop::collect_with`]): whether it left work between
    /// rounds.
    collected: Option<bool>,
    #[cfg(feature = "gc-log")]
    log: StopLog,
}

/// A stop's entry in the measuring build's log (slice WS-PF7): the stop from its open to its
/// close's end, amended to the record of the collection that ran inside it.
#[cfg(feature = "gc-log")]
struct StopLog {
    opened: std::time::Instant,
    last: Option<usize>,
}

#[cfg(feature = "gc-log")]
impl StopLog {
    fn begin() -> StopLog {
        StopLog {
            opened: std::time::Instant::now(),
            last: crate::gc_log::last(),
        }
    }

    fn amend(&self, shared: &SharedHeap) {
        crate::gc_log::amend_stop(
            self.last,
            self.opened.elapsed(),
            shared.stop_sleeps().timeout_wakes,
        );
    }
}

impl Deref for WorldStop<'_> {
    type Target = Heap;

    fn deref(&self) -> &Heap {
        self.heap
    }
}

impl DerefMut for WorldStop<'_> {
    fn deref_mut(&mut self) -> &mut Heap {
        self.heap
    }
}

impl<'h> WorldStop<'h> {
    /// The stop of `heap`, whose round `epoch` is open and the workers `others` stopped.
    fn new(
        heap: &'h mut Heap,
        epoch: u64,
        slots: Vec<Arc<WorkerSlot>>,
        others: Vec<u32>,
        clean: u32,
    ) -> WorldStop<'h> {
        heap.stopping = true;
        WorldStop {
            heap,
            epoch,
            slots,
            others,
            unwinding: std::thread::panicking(),
            clean,
            collected: None,
            #[cfg(feature = "gc-log")]
            log: StopLog::begin(),
        }
    }
}

impl WorldStop<'_> {
    /// Sets the copy threads at run time, `--gc-threads N`'s meaning from the next collection on
    /// (ADR-032 B, D.4 as amended by slice WS-E10.2; `RuntimeDiagnostics copyThreads:`): under the
    /// stop, so that no collection is under way; answers the count it replaced. Call
    /// [`SharedHeap::prepare_copy_threads`] after the stop. The refusals:
    /// [`SettingRefused`].
    pub fn set_copy_threads(&mut self, threads: u32) -> Result<u32, SettingRefused> {
        self.heap.shared.set_copy_threads_stopped(threads)
    }

    /// Sets which full collections compact, from the next collection's start on (ADR-034 B.1 as
    /// amended by slice WS-E10.2; `RuntimeDiagnostics compactionSetting:`): under the stop, so that
    /// no pause is under way; answers the setting it replaced. The refusals of `never`:
    /// [`SettingRefused`].
    pub fn set_compaction(&mut self, setting: Compaction) -> Result<Compaction, SettingRefused> {
        self.heap.shared.set_compaction_stopped(setting)
    }
}

/// Why a collector setting was not changed at run time (slice WS-E10.2;
/// [`WorldStop::set_copy_threads`], [`WorldStop::set_compaction`]): nothing changed. Its text
/// names the reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingRefused {
    /// A copy-thread count of 0, or above the processors the process may use less one
    /// (`SharedHeap::copy_threads_maximum`) and not the start's.
    CopyThreadsOutOfRange {
        /// The count asked for.
        threads: u32,
        /// The most a run-time setting takes.
        most: u32,
    },
    /// The reference executor with a Level 0 form: every copy at one thread, so that a seed
    /// repeats (ADR-032 question 2's scope; `HeapConfig::serial_copies`).
    SerialCopies,
    /// The serial copy, the collector's oracle (a start's count 0; the test builds alone).
    SerialOracle,
    /// `never` while `auto` has switched (ADR-034 B.2): the heap's pages are a compacting heap's
    /// until a full collection returns.
    Switched,
    /// `never` with the threshold past `never`'s bound, half the ceiling (a heap under `always`
    /// that grew past it).
    PastNeverBound {
        /// The logical threshold.
        threshold_words: usize,
        /// `never`'s bound.
        bound_words: usize,
    },
    /// `never` with the ceiling below twice the live words (C.3).
    CeilingBelowTwiceLive {
        /// The ceiling.
        ceiling_words: usize,
        /// The live words of the last collection.
        live_words: usize,
    },
    /// `never` where a semispace's touched or planned pages lie past what `never` holds, its
    /// bound and a copy's tails (pages a compaction touched).
    TouchedPages {
        /// The semispace's touched or planned words.
        touched_words: usize,
        /// What `never` holds.
        holds_words: usize,
    },
}

impl std::fmt::Display for SettingRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mib = |words: usize| words as f64 * 8.0 / (1024.0 * 1024.0);
        match *self {
            SettingRefused::CopyThreadsOutOfRange { threads, most } => write!(
                f,
                "{threads} is not a copy-thread count from 1 to {most}, the processors this \
                 process may use less one (the start's count is taken too)"
            ),
            SettingRefused::SerialCopies => f.write_str(
                "the reference executor with a Level 0 form copies every collection at one thread, \
                 so that a seed repeats: the copy threads stay 1",
            ),
            SettingRefused::SerialOracle => f.write_str(
                "this heap copies by the serial copy, the collector's oracle (--gc-threads 0)",
            ),
            SettingRefused::Switched => f.write_str(
                "auto has switched: the heap compacts until a full collection returns to the copy; \
                 never takes a heap that copies",
            ),
            SettingRefused::PastNeverBound {
                threshold_words,
                bound_words,
            } => write!(
                f,
                "the threshold, {:.1} MiB, lies past never's bound, half the ceiling, {:.1} MiB: \
                 never takes the heap once its threshold falls within it",
                mib(threshold_words),
                mib(bound_words)
            ),
            SettingRefused::CeilingBelowTwiceLive {
                ceiling_words,
                live_words,
            } => write!(
                f,
                "the ceiling, {:.1} MiB, is below twice the live words, {:.1} MiB",
                mib(ceiling_words),
                mib(live_words)
            ),
            SettingRefused::TouchedPages {
                touched_words,
                holds_words,
            } => write!(
                f,
                "a semispace's touched pages, {:.1} MiB, lie past what never holds, {:.1} MiB \
                 (half the ceiling and a copy's tails): pages a compaction touched, \
                 given back once auto returns to the copy",
                mib(touched_words),
                mib(holds_words)
            ),
        }
    }
}

impl std::error::Error for SettingRefused {}

impl Drop for WorldStop<'_> {
    fn drop(&mut self) {
        // Slice WS-K88: a panic inside the stop, other workers stopped, ends the process; the
        // panic hook has printed its message.
        if !self.others.is_empty() && !self.unwinding && std::thread::panicking() {
            handshake::abort_in_stop(
                self.heap.worker.0,
                "a world stop (Heap::stop_world)",
                self.others.len(),
                None,
            );
        }
        self.heap.stopping = false;
        self.heap.refresh();
        let others: Vec<&WorkerSlot> = self
            .slots
            .iter()
            .map(|s| &**s)
            .filter(|s| self.others.contains(&s.id()))
            .collect();
        self.heap.shared.handshake.close(self.epoch, &others);
        if let Some(posted) = self.collected {
            #[cfg(feature = "gc-log")]
            self.log.amend(&self.heap.shared);
            self.heap.after_collecting(others.len(), posted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> ClassRecord {
        ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        }
    }

    #[test]
    fn two_handles_share_one_heap_and_a_collection_stops_the_other_worker() {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 2,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let shared = Arc::clone(heap.shared());
        let mut other = shared.attach(WorkerId(1));
        assert_eq!(other.worker(), WorkerId(1));
        let mut roots = RootSet::new();
        let a = heap_alloc(&mut other, &mut roots, class);
        roots.push(a);
        other.set_slot(a, 0, Oop::small_integer(7).unwrap());
        // Worker 1 parks for the round worker 0 leads; its roots are relocated in place.
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            tx.send(()).unwrap();
            while other.attention() & ATTN_SAFEPOINT == 0 {
                std::hint::spin_loop();
            }
            other.safepoint(&mut [&mut roots]);
            let a = roots[0];
            assert!(other.contains(a), "the root was rewritten by the collector");
            assert_eq!(other.slot(a, 0), Oop::small_integer(7).unwrap());
            (other, roots)
        });
        rx.recv().unwrap();
        let mut heap = heap;
        let mut mine = RootSet::new();
        heap.collect(&mut [&mut mine]);
        let (other, roots) = worker.join().unwrap();
        assert_eq!(heap.stats().collections, 1);
        assert_eq!(heap.stats().objects_copied, 1);
        assert!(heap.contains(roots[0]));
        drop(other);
        assert!(
            !heap
                .shared()
                .worker_slot_of(WorkerId(1))
                .unwrap()
                .is_attached()
        );
        // An idle worker is held and released around a round.
        let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
        let mut roots = RootSet::new();
        let b = heap_alloc(&mut other, &mut roots, class);
        roots.push(b);
        let done = Arc::new(AtomicBool::new(false));
        let worker = {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                other.idle(&mut [&mut roots], || {
                    while !done.load(Ordering::Acquire) {
                        std::thread::yield_now();
                    }
                });
                assert!(other.contains(roots[0]));
                other.slot(roots[0], 0)
            })
        };
        heap.collect(&mut [&mut mine]);
        assert_eq!(heap.stats().collections, 2);
        done.store(true, Ordering::Release);
        assert_eq!(worker.join().unwrap(), heap.nil());
        assert_eq!(heap.epoch(), 2);
        assert!(!heap.in_progress());
    }

    /// A panic in a managed wait goes on with the worker running again and its roots taken back:
    /// they lay in frames the unwinding left, where a leader would trace what is there now.
    #[test]
    fn a_panic_in_a_managed_wait_takes_the_roots_back() {
        let mut heap = Heap::new(HeapConfig {
            workers: 2,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut roots = RootSet::new();
            let kept = heap_alloc(&mut other, &mut roots, class);
            roots.push(kept);
            other.idle(&mut [&mut roots], || panic!("the wait ends in a panic"));
        }));
        assert!(caught.is_err());
        assert_eq!(other.slot.state(), handshake::RUNNING);
        drop(other);
        heap.collect(&mut [&mut RootSet::new()]);
        assert_eq!(heap.stats().objects_copied, 0);
    }

    /// ADR-032 E.4, E.6: requested collections back to back never grow the threshold, and full
    /// ones of a heap where nothing survives keep the initial threshold under the wall clock at two
    /// workers — `busy`'s doubling by time and its cap per worker are gone (E.6 (2), (3)).
    #[test]
    fn requested_collections_never_grow_the_threshold_and_busy_is_gone() {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 2,
            clock: RuleClock::Wall,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
        let done = Arc::new(AtomicBool::new(false));
        let worker = {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let mut roots = RootSet::new();
                other.idle(&mut [&mut roots], || {
                    while !done.load(Ordering::Acquire) {
                        std::thread::yield_now();
                    }
                });
            })
        };
        let mut heap = heap;
        let mut mine = RootSet::new();
        for _ in 0..8 {
            heap.collect(&mut [&mut mine]);
        }
        assert_eq!(heap.capacity_words(), 1 << 12);
        // Full collections back to back, nothing surviving: L is 0, so B* is 0 and the floor is
        // the initial threshold, however short the mutators' time against the pause.
        let before = heap.stats().collections;
        while heap.stats().collections < before + 8 {
            heap_alloc(&mut heap, &mut mine, class);
        }
        assert_eq!(heap.capacity_words(), 1 << 12);
        done.store(true, Ordering::Release);
        worker.join().unwrap();
    }

    /// ADR-032 E.2 (the floor) and E.6 (1): the floor reads the live words, not the top, and is
    /// not today's doubling. With 3 000 of a 4 096-word threshold's words surviving, the budget
    /// stays the initial 4 096 (the floor, 3 000, is smaller and a smaller budget waits, E.3): a
    /// threshold of 7 096 words where today's rule doubled to 8 192; with 6 000 surviving the
    /// floor wins, a threshold of twice the live words, 12 000, where today's rule gave 14 192 —
    /// at one and at fifteen copying threads alike.
    #[test]
    fn the_floor_is_twice_the_live_words() {
        for threads in [1, 15] {
            let mut heap = Heap::new(HeapConfig {
                initial_words: 1 << 12,
                max_words: 1 << 16,
                copy_threads: threads,
                copy_threads_at_live_words: 0,
                ..HeapConfig::default()
            });
            let class = heap.classes_mut().define(record()).unwrap();
            let mut roots = RootSet::new();
            for _ in 0..1000 {
                let o = heap_alloc(&mut heap, &mut roots, class);
                roots.push(o);
            }
            heap.collect(&mut [&mut roots]);
            assert_eq!(heap.stats().last_live_words, 3000);
            assert_eq!(heap.capacity_words(), 7096, "{threads} threads");
            for _ in 0..1000 {
                let o = heap_alloc(&mut heap, &mut roots, class);
                roots.push(o);
            }
            heap.collect(&mut [&mut roots]);
            assert_eq!(heap.stats().last_live_words, 6000);
            assert_eq!(heap.capacity_words(), 12_000, "{threads} threads");
        }
    }

    /// ADR-032 E.8 (`--heap-fixed`, ADR-031 J.2's hold): the logical threshold starts at the fixed
    /// heap and stays there across collections forced by a full space, survivors above half of
    /// it, at 1 and 15 workers and whatever the clock: the rule is inert.
    #[test]
    fn a_fixed_heap_holds_the_threshold_across_collections_at_1_and_15_workers() {
        for (workers, clock) in [(1, RuleClock::Steps), (15, RuleClock::Wall)] {
            let limit = 1 << 14;
            let mut heap = Heap::new(HeapConfig {
                workers,
                clock,
                ..HeapConfig::fixed(limit)
            });
            assert_eq!(heap.capacity_words(), limit, "from the start");
            let class = heap.classes_mut().define(record()).unwrap();
            let mut roots = RootSet::new();
            for _ in 0..3500 {
                let o = heap_alloc(&mut heap, &mut roots, class);
                roots.push(o);
            }
            assert!(3500 * 3 > limit / 2, "survivors above half of the limit");
            let mut garbage = RootSet::new();
            while heap.stats().collections < 6 {
                let live = roots.len();
                assert_eq!(live, 3500);
                let w = heap.worker();
                let mut holders: [&mut dyn Roots; 2] = [&mut roots, &mut garbage];
                heap.allocator(w, &mut holders)
                    .alloc(AllocRequest::pointers(class, 1))
                    .unwrap();
                assert_eq!(heap.capacity_words(), limit, "{workers} workers");
            }
            assert_eq!(heap.config().fixed_words, Some(limit));
            assert_eq!(heap.config().max_words, 2 * limit);
        }
    }

    /// ADR-032 E.8, C.3: under a fixed heap allocation occupies at most the fixed heap, counted
    /// from the copy's top — the live words and the words carved since —: a request that does not
    /// fit after the collection it leads is `OutOfMemory`, and a heap that has dropped its
    /// survivors allocates again.
    #[test]
    fn a_fixed_heap_bounds_allocation_and_answers_out_of_memory() {
        let limit = 1 << 14;
        let mut heap = Heap::new(HeapConfig::fixed(limit));
        let w = heap.worker();
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let error = loop {
            match heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
                Ok(o) => roots.push(o),
                Err(error) => break error,
            }
        };
        assert_eq!(
            error,
            AllocError::OutOfMemory {
                requested_words: 102,
                capacity_words: limit
            }
        );
        assert!(heap.stats().collections >= 1, "a collection was led first");
        assert!(roots.len() * 102 <= limit, "{} survivors", roots.len());
        assert!(roots.len() * 102 + 102 > limit, "{} survivors", roots.len());
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 100, "survivor {i}");
        }
        roots.clear();
        // What could never have room is told without an allocation.
        assert_eq!(heap.could_hold_bytes((limit - 8) * 8), Ok(()));
        for bytes in [limit * 8, usize::MAX] {
            let refused = heap.could_hold_bytes(bytes).unwrap_err();
            assert!(
                matches!(refused, AllocError::OutOfMemory { .. }),
                "{refused}"
            );
        }
        // Larger than the fixed heap, smaller than the reservation.
        let error = heap
            .alloc(w, &mut roots, AllocRequest::pointers(class, limit + 100))
            .unwrap_err();
        assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
        heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100))
            .unwrap();
        assert_eq!(heap.capacity_words(), limit);
    }

    /// ADR-032 E.8, E.9: a ceiling's arithmetic — the reservation per semispace the ceiling, the
    /// threshold's bound half of it, the initial threshold at most the bound — and its bound at
    /// work: the rule grows the threshold with the live words (the floor) up to the bound, and a
    /// request that does not fit below it after a collection is `OutOfMemory`, counted from the
    /// copy's top.
    ///
    /// Under `--gc-compact never` since slice WS-RC2: `auto`, the default, runs on past half the
    /// ceiling ([`under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime`]).
    #[test]
    fn a_ceiling_bounds_the_threshold_at_half_of_it() {
        let ceiling = 1 << 16;
        let config = HeapConfig {
            compaction: Compaction::Never,
            ..HeapConfig::with_ceiling(ceiling)
        };
        assert_eq!(config.max_words, ceiling, "the reservation is the ceiling");
        assert_eq!(config.bound_words(), ceiling / 2);
        assert_eq!(
            config.initial_words,
            HeapConfig::default().initial_words.min(1 << 15)
        );
        assert_eq!(
            HeapConfig::default().bound_words(),
            1 << 28,
            "no ceiling: the reservation"
        );
        assert_eq!(HeapConfig::fixed(1 << 14).bound_words(), 1 << 14);
        let mut heap = Heap::new(config);
        assert_eq!(
            heap.capacity_words(),
            1 << 15,
            "the initial threshold, at the bound"
        );
        let w = heap.worker();
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let error = loop {
            match heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
                Ok(o) => roots.push(o),
                Err(error) => break error,
            }
        };
        assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
        let live = roots.len() * 102;
        assert!(
            live <= ceiling / 2 && live + 102 > ceiling / 2,
            "{live} live words"
        );
        assert!(heap.capacity_words() <= ceiling / 2);
        assert!(heap.used_words() <= heap.config().max_words);
    }

    /// ADR-034 B.2, B.3, C.1, C.5, E.4 (slices WS-RC2, WS-RC2d): under `auto`, the default, the
    /// same live set grows past half the ceiling. The heap copies while B.2's test passes and E's
    /// threshold, bounded by C′ from the start (D116), lies within the copying bound — C/2 less
    /// the last copy's tails, the TLAB tails and half the next copy's tails —; the collection that
    /// places it past **switches** in its pause: the idle semispace's pages given back; the full
    /// collections after it compact where the test fails, and out of memory falls at C′, where
    /// `never` reports it at C/2. The heap's memory — both semispaces' touched pages and the side
    /// tables' — stays within the ceiling and the switching copy's tails.
    #[test]
    fn under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime() {
        let ceiling = 1 << 16;
        let config = HeapConfig::with_ceiling(ceiling);
        assert_eq!(config.compaction, Compaction::Auto, "the default");
        let c_prime = config.compacting_bound_words();
        assert_eq!(
            c_prime,
            compact::compacting_bound_words(ceiling, config.shadow_pool_words())
        );
        let mut heap = Heap::new(config);
        let w = heap.worker();
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let error = loop {
            match heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
                Ok(o) => roots.push(o),
                Err(error) => break error,
            }
        };
        assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
        let live = roots.len() * 102;
        assert!(
            live > ceiling / 2,
            "{live} live words: past half the ceiling"
        );
        assert!(
            live <= c_prime && live + 102 > c_prime,
            "{live} live words: out of memory at C' {c_prime}"
        );
        assert!(heap.capacity_words() <= c_prime);
        let stats = heap.stats();
        assert_eq!(stats.compaction_switches, 1, "{stats:?}");
        assert!(
            stats.compactions >= 1 && stats.compactions < stats.collections,
            "{stats:?}"
        );
        assert!(heap.shared.rule.switched());
        // The memory: the idle semispace given back at the switch and never touched again, the
        // active one and the side tables within the ceiling and the switching copy's tails.
        let ([a, b], side) = heap.shared.rule.touched();
        let active = heap.shared.active.load(Ordering::Acquire);
        let (active_touched, idle_touched) = if active == 0 { (a, b) } else { (b, a) };
        assert_eq!(
            idle_touched, 0,
            "the idle semispace given back at the switch"
        );
        let chunk = space::copy_chunk_words_for(ceiling);
        let memory = active_touched + gc::side_table_words(&heap.shared.config, side);
        assert!(
            memory <= ceiling + 2 * chunk,
            "{memory} words against {ceiling}"
        );
        assert_eq!(
            stats.side_table_words as usize,
            gc::side_table_words(&heap.shared.config, side)
        );
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 100, "survivor {i}");
        }
    }

    /// ADR-031 J.2 (slice WS-K15's tail budget), under a fixed heap (ADR-032 E.8): live data near
    /// the bound in the shapes that waste the most in a copy. 200 attempt labels hold one small
    /// object each, in chunks of the 15 workers' 273 words but a 2 048-word copy chunk each: the
    /// naive copy carves 409 600 words, a reservation of 131 072 at twice the fixed heap. Objects
    /// of half a copy chunk and one word, dedicated with no tail in the from-space, each waste half
    /// a chunk. The copy completes within the reservation, keeps every object and repeats.
    #[test]
    fn a_copy_near_the_fixed_heap_with_adversarial_chunk_tails_completes() {
        let limit = 1 << 16;
        let mut heap = Heap::new(HeapConfig {
            workers: 15,
            ..HeapConfig::fixed(limit)
        });
        let w = heap.worker();
        let class = heap.classes_mut().define(record()).unwrap();
        let copy_chunk = space::copy_chunk_words_for(heap.config().max_words);
        assert_eq!(copy_chunk, 2048);
        let mut roots = RootSet::new();
        for label in 1..=200_i64 {
            let id = mt_core::AttemptId(label as u64);
            heap.begin_attempt(w, id);
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(class, 4))
                .unwrap();
            heap.set_slot(o, 0, Oop::small_integer(label).unwrap());
            roots.push(o);
            heap.end_attempt(w, id).unwrap();
        }
        let half_and_one = copy_chunk / 2 + 1 - HEADER_WORDS;
        for i in 0..10_i64 {
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(class, half_and_one))
                .unwrap();
            heap.set_slot(o, 0, Oop::small_integer(1000 + i).unwrap());
            roots.push(o);
        }
        assert_eq!(heap.stats().collections, 0);
        let carved = heap.used_words();
        assert!(carved > limit * 9 / 10 && carved < limit, "{carved} words");
        for round in 0..3 {
            heap.collect(&mut [&mut roots]);
            let to = heap.shared().active_space();
            assert!(to.top() <= heap.config().max_words, "round {round}");
            assert_eq!(heap.capacity_words(), limit, "round {round}");
            for (i, &o) in roots.iter().enumerate() {
                let expected = if i < 200 {
                    1 + i as i64
                } else {
                    800 + i as i64
                };
                assert_eq!(
                    heap.slot(o, 0),
                    Oop::small_integer(expected).unwrap(),
                    "round {round}, root {i}"
                );
                assert_eq!(heap.len(o), if i < 200 { 4 } else { half_and_one });
            }
        }
    }

    /// A small image of 1 500 objects (the frozen region's tests below).
    fn small_image() -> Vec<u8> {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        for _ in 0..1500 {
            let o = heap_alloc(&mut heap, &mut roots, class);
            roots.push(o);
        }
        heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap()
    }

    /// ADR-033 stage C, G.2 (the review of slice WS-FC1, m1): the address test masks a
    /// semispace's base down to 2·SPACE_STRIDE, so a heap's semispaces must not reach past the
    /// next such boundary — always so at an aligned base, so at the tests' second base for small
    /// semispaces, not where a semispace starts a GiB below a boundary and reserves two.
    #[test]
    fn the_region_address_test_is_sound_at_the_bases_heaps_take() {
        let pair = 2 * SPACE_STRIDE;
        assert!(space::region_test_sound(
            HeapConfig::default().base,
            1 << 28
        ));
        assert!(space::region_test_sound(
            pair,
            (SPACE_STRIDE / 8 - 1) as usize
        ));
        assert!(space::region_test_sound(0x0000_7F00_0000_0000, 1 << 28));
        assert!(!space::region_test_sound(
            0x0000_7F00_0000_0000,
            (1 << 40) / 8 + 1
        ));
        assert!(!space::region_test_sound(pair - (1 << 30), 1 << 28));
        assert!(!space::region_test_sound(u64::MAX - 7, 1));
    }

    /// The review of slice WS-FC1, m1: a heap whose semispaces would let the address test misread
    /// their references is refused when it is made, before anything is reserved.
    #[test]
    #[should_panic(expected = "the frozen region's address test would misread their references")]
    fn a_heap_base_the_region_test_would_misread_is_refused() {
        let _ = SharedHeap::try_new(HeapConfig {
            base: 2 * SPACE_STRIDE - (1 << 30),
            max_words: 1 << 28,
            ..HeapConfig::default()
        });
    }

    /// The review of slice WS-FC1, m1: a load that would form the frozen region at a base not
    /// aligned to 2·SPACE_STRIDE — the tests' second base — is refused before it forms anything,
    /// where it panicked at the first collection before.
    #[test]
    #[should_panic(expected = "aligned to 2·SPACE_STRIDE (ADR-033 G.2): 0x7f0000000000 is not")]
    fn a_frozen_load_at_an_unaligned_base_is_refused() {
        let image = small_image();
        let _ = Heap::load_configured(
            &image,
            HeapConfig {
                base: 0x0000_7F00_0000_0000,
                frozen: true,
                ..HeapConfig::default()
            },
        );
    }

    /// ADR-033 stage C (the review of slice WS-FC1, m1 and n4): at an aligned base other than the
    /// default a frozen load is taken and its heap collects, the same image at the tests' second
    /// base without the region loads as before, and `region_words` is the heap's own — a caller's
    /// value is ignored, the region the load formed counted.
    #[test]
    fn a_frozen_load_at_an_aligned_base_collects_and_region_words_is_the_heaps() {
        let image = small_image();
        let aligned = 4 * SPACE_STRIDE + HeapConfig::default().base;
        let mut loaded = Heap::load_configured(
            &image,
            HeapConfig {
                base: aligned,
                frozen: true,
                region_words: 12_345,
                ..HeapConfig::default()
            },
        )
        .unwrap();
        let code = loaded.heap.frozen_code();
        assert_eq!(loaded.heap.config().region_words, code.words);
        assert!(code.load_nanos > 0);
        let mut roots = RootSet::new();
        roots.extend(loaded.roots.iter().copied());
        loaded.heap.collect(&mut [&mut roots]);
        loaded.heap.collect(&mut [&mut roots]);
        assert_eq!(loaded.heap.frozen_code().words, code.words);
        let plain = Heap::load_configured(
            &image,
            HeapConfig {
                base: 0x0000_7F00_0000_0000,
                region_words: 12_345,
                ..HeapConfig::default()
            },
        )
        .unwrap();
        assert_eq!(plain.heap.config().region_words, 0);
        assert!(!plain.heap.frozen_code().formed);
        assert_eq!(plain.heap.frozen_code().form_nanos, 0);
        let made = Heap::new(HeapConfig {
            region_words: 12_345,
            ..HeapConfig::default()
        });
        assert_eq!(made.config().region_words, 0, "a caller's value is ignored");
        assert_eq!(made.frozen_code(), FrozenCode::default());
    }

    /// ADR-032 E.5, E.8 (ADR-031 J.2, brief point 2 of slice WS-K15): `Heap::load_configured`
    /// carries the ceiling and the fixed heap: a default load's logical threshold is today's
    /// `max(capacity, 2 × the image's live words)`, a ceiling's the same at most half of it, a
    /// fixed heap's the fixed heap from the start; an image either leaves no room is refused,
    /// naming both sizes in the option's unit, and a refused reservation is answered, not an
    /// abort.
    #[test]
    fn a_loaded_heap_takes_its_ceiling_or_fixed_heap_and_is_refused_below_its_image() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        for _ in 0..1500 {
            let o = heap_alloc(&mut heap, &mut roots, class);
            roots.push(o);
        }
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let default = Heap::load_with(&image, HeapConfig::default().base, 1 << 20).unwrap();
        let live = default.heap.stats().last_live_words as usize;
        let live = if live == 0 { 4500 } else { live };
        assert_eq!(
            default.heap.capacity_words(),
            HeapConfig::default().initial_words.max(live * 2)
        );
        assert_eq!(default.heap.config().fixed_words, None);
        let limit = 1 << 14;
        let loaded = Heap::load_configured(
            &image,
            HeapConfig {
                base: HeapConfig::default().base + (1 << 40),
                ..HeapConfig::fixed(limit)
            },
        )
        .unwrap();
        assert_eq!(loaded.heap.capacity_words(), limit, "held from the start");
        assert_eq!(loaded.heap.config().fixed_words, Some(limit));
        assert_eq!(loaded.heap.config().max_words, 2 * limit);
        // 1 500 objects of three words: 4 000 passes the reservation and fails on the words it
        // occupies once loaded, 1 000 fails before anything is copied.
        for small in [4000, 1000] {
            match Heap::load_configured(&image, HeapConfig::fixed(small)) {
                Err(ImageError::BelowHeapLimit {
                    limit_bytes,
                    image_bytes,
                    fixed,
                }) => {
                    assert!(fixed);
                    assert_eq!(limit_bytes, small as u64 * 8);
                    assert!(image_bytes >= 4500 * 8, "{image_bytes}");
                }
                Err(other) => panic!("fixed {small}: {other}"),
                Ok(_) => panic!("fixed {small} opened"),
            }
        }
        let error = Heap::load_configured(&image, HeapConfig::fixed(1000))
            .err()
            .unwrap();
        assert!(error.to_string().contains("below what the image needs"));
        assert!(
            error
                .to_string()
                .starts_with("the fixed heap of 8000 bytes")
        );
        // Just above what the image occupies it opens.
        let above = loaded.heap.used_words() + 8;
        let loaded = Heap::load_configured(&image, HeapConfig::fixed(above)).unwrap();
        assert_eq!(loaded.heap.capacity_words(), above);
        // A ceiling under `never`: the logical threshold at most half of it; below twice the
        // image refused, in the ceiling's unit (both semispaces).
        let never = |ceiling| HeapConfig {
            compaction: Compaction::Never,
            ..HeapConfig::with_ceiling(ceiling)
        };
        let ceiling = Heap::load_configured(&image, never(1 << 16)).unwrap();
        // The initial threshold at the bound (2¹⁵ words), above twice the 4 500 live words.
        assert_eq!(ceiling.heap.capacity_words(), 1 << 15);
        match Heap::load_configured(&image, never(8000)) {
            Err(ImageError::BelowHeapLimit {
                limit_bytes,
                image_bytes,
                fixed,
            }) => {
                assert!(!fixed);
                assert_eq!(limit_bytes, 64_000);
                assert!(image_bytes >= 2 * 4500 * 8, "{image_bytes}");
            }
            Err(other) => panic!("ceiling: {other}"),
            Ok(_) => panic!("a ceiling below twice the image opened"),
        }
        // ADR-034 B.2, C.3 (the review's m6; slice WS-RC2): under `auto` the same ceiling, between
        // about 1.02 times the image and twice it, opens already switched — the bound C′ — and
        // its first full collection compacts by B.2's test; refused only below the image and its
        // side tables, named so.
        let auto = Heap::load_configured(&image, HeapConfig::with_ceiling(8000)).unwrap();
        assert!(auto.heap.shared.rule.switched(), "loaded switched");
        let c_prime = compact::compacting_bound_words(8000, 0);
        assert!(auto.heap.capacity_words() <= c_prime);
        assert!(auto.heap.capacity_words() > 4000, "past half the ceiling");
        let mut auto = auto;
        let mut roots = RootSet::new();
        roots.extend(auto.roots.iter().copied());
        auto.heap.collect(&mut [&mut roots]);
        assert_eq!(
            auto.heap.stats().compactions,
            1,
            "the first collection compacts"
        );
        // Slice WS-RC2d (B.2 as D116 left it): the bound C′ from the start, so a ceiling of three
        // times the image loads switched too — its threshold, twice the image, past the copying
        // bound —, one of six times as a copying heap, its threshold within it.
        for (times, switched) in [(3, true), (6, false)] {
            let config = HeapConfig {
                base: HeapConfig::default().base + (2 << 40),
                ..HeapConfig::with_ceiling(times * 4500)
            };
            let loaded = Heap::load_configured(&image, config).unwrap();
            let shared = &loaded.heap.shared;
            let copying = shared.copying_bound(0, 0);
            assert_eq!(shared.rule.switched(), switched, "{times} times the image");
            assert_eq!(
                loaded.heap.capacity_words() > copying,
                switched,
                "{times} times: threshold {} against the copying bound {copying}",
                loaded.heap.capacity_words()
            );
            assert_eq!(loaded.heap.stats().compaction_switches, u64::from(switched));
        }
        let used = 4500;
        let below = used / 2 + used / 4;
        match Heap::load_configured(&image, HeapConfig::with_ceiling(below)) {
            Err(ImageError::BelowHeapLimit {
                limit_bytes,
                image_bytes,
                fixed,
            }) => {
                assert!(!fixed);
                assert_eq!(limit_bytes, below as u64 * 8);
                assert!(
                    image_bytes < 2 * 4500 * 8,
                    "{image_bytes}: its side tables, not twice"
                );
            }
            Err(other) => panic!("ceiling: {other}"),
            Ok(_) => panic!("a ceiling below the image opened"),
        }
        // ADR-034 C.4, C.6 (D125; WS-RC4's review, m4): a semispace of half the ceiling — the
        // halved `--zeroed-semispaces`' shape, its bound C/2 under every setting — refuses an
        // image past half the ceiling with twice the image as the need, under `auto` too.
        for compaction in [Compaction::Auto, Compaction::Always, Compaction::Never] {
            let halved = HeapConfig {
                compaction,
                max_words: 4000,
                ..HeapConfig::with_ceiling(8000)
            };
            match Heap::load_configured(&image, halved) {
                Err(ImageError::BelowHeapLimit {
                    limit_bytes,
                    image_bytes,
                    fixed,
                }) => {
                    assert!(!fixed);
                    assert_eq!(limit_bytes, 64_000);
                    assert!(
                        image_bytes >= 2 * 4500 * 8,
                        "{compaction:?}: {image_bytes}: twice the image"
                    );
                }
                Err(other) => panic!("halved, {compaction:?}: {other}"),
                Ok(_) => panic!("halved, {compaction:?}: an image past half the ceiling opened"),
            }
        }
        // ADR-032 E.9 (minor finding 9): a reservation past what the system grants is answered,
        // never an abort — 2 TiB per semispace, past this process's address space on the test
        // machines? Not asserted: a system may grant it lazily. What is asserted is the type.
        let refused = ImageError::ReservationRefused { bytes: 1 << 42 };
        assert!(refused.to_string().contains("refused to reserve"));
    }

    /// Waits, a millisecond at a time, until `done` answers true; at most ten seconds.
    fn eventually(what: &str, mut done: impl FnMut() -> bool) {
        let start = std::time::Instant::now();
        while !done() {
            assert!(start.elapsed().as_secs() < 10, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// ADR-032 F item 3 (slice WS-R1P.3): as a live set grows, copy thread 0 touches the idle
    /// semispace ahead of the copy that will fill it, between rounds — created for it although the
    /// heap copies at one thread —, and never moves an object or changes a word.
    #[test]
    fn the_idle_semispace_is_touched_ahead_as_the_heap_grows() {
        let mut heap = Heap::new(HeapConfig {
            pages: true,
            ..HeapConfig::with_ceiling(1 << 26)
        });
        assert_eq!(heap.shared().copy_threads_created(), 0);
        let class = heap.classes_mut().define(record()).unwrap();
        let w = heap.worker();
        let mut roots = RootSet::new();
        for step in 0..6_i64 {
            // 4 MiB more live data a step, collected each time.
            for i in 0..8 {
                let o = heap
                    .alloc(w, &mut roots, AllocRequest::pointers(class, 65_536))
                    .unwrap();
                heap.set_slot(o, 0, Oop::small_integer(step * 8 + i).unwrap());
                roots.push(o);
            }
            heap.collect(&mut [&mut roots]);
        }
        eventually("a touch ahead", || heap.shared().pages_counts().1 > 0);
        assert!(
            heap.shared().copy_threads_created() >= 1,
            "copy thread 0 runs it"
        );
        for (k, &o) in roots.iter().enumerate() {
            assert_eq!(heap.slot(o, 0), Oop::small_integer(k as i64).unwrap());
            assert_eq!(heap.slot(o, 1), heap.nil());
        }
    }

    /// ADR-032 E.3 (slice WS-R1P.3): after four quiet intervals the rule halves the budget, and a
    /// shrink that lowers the threshold's high-water mark by a quarter and 64 MiB has the idle
    /// semispace's pages above the new threshold given back between rounds (on macOS and Linux by
    /// `madvise`, on Windows' reservation arm by a decommit; nothing elsewhere), and the other
    /// semispace's after the next flip; the heap keeps every object and allocates again.
    #[test]
    #[cfg_attr(
        all(windows, feature = "zeroed-semispaces"),
        ignore = "zeroed-semispaces: zeroed allocations give no page back (ADR-032 D.8's fallback)"
    )]
    fn a_quiet_heap_shrinks_and_gives_its_pages_back() {
        let mut heap = Heap::new(HeapConfig {
            pages: true,
            clock: RuleClock::Steps,
            ..HeapConfig::with_ceiling(1 << 26)
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let w = heap.worker();
        let mut roots = RootSet::new();
        let keep = heap
            .alloc(w, &mut roots, AllocRequest::pointers(class, 16))
            .unwrap();
        heap.set_slot(keep, 0, Oop::small_integer(42).unwrap());
        roots.push(keep);
        // Full collections of a space filled with garbage, `steps` added per 8 MiB carved.
        let cycle = |heap: &mut Heap, roots: &mut RootSet, steps: u64| {
            let before = heap.stats().collections;
            while heap.stats().collections == before {
                heap.add_steps(steps);
                heap.alloc(w, roots, AllocRequest::pointers(class, 1 << 20))
                    .unwrap();
            }
        };
        // A burst: 1 M words a step, B* far past the bound — the threshold at the bound.
        cycle(&mut heap, &mut roots, 1);
        cycle(&mut heap, &mut roots, 1);
        let high = heap.shared().rule.budget().0;
        assert!(high > 30 << 20, "the budget at the bound: {high}");
        // Then quiet: a step count that makes the pauses' share nil.
        let mut budgets = Vec::new();
        for _ in 0..7 {
            cycle(&mut heap, &mut roots, 1 << 40);
            budgets.push(heap.shared().rule.budget().0);
        }
        assert_eq!(&budgets[..3], &[high; 3], "three quiet intervals keep it");
        assert_eq!(budgets[3], high / 2, "the fourth halves it");
        assert!(budgets[4] <= high / 4);
        let gives_back = cfg!(any(target_os = "macos", target_os = "linux", windows));
        if gives_back {
            eventually("pages given back", || heap.shared().pages_counts().2 > 0);
        }
        assert_eq!(heap.slot(roots[0], 0), Oop::small_integer(42).unwrap());
        heap.alloc(w, &mut roots, AllocRequest::pointers(class, 1 << 20))
            .unwrap();
    }

    fn heap_alloc(heap: &mut Heap, roots: &mut RootSet, class: ClassIndex) -> Oop {
        heap.alloc(heap.worker(), roots, AllocRequest::pointers(class, 1))
            .unwrap()
    }

    #[test]
    fn seqcst_accessors_and_compare_exchange() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let o = heap_alloc(&mut heap, &mut roots, class);
        let (one, two) = (
            Oop::small_integer(1).unwrap(),
            Oop::small_integer(2).unwrap(),
        );
        heap.set_slot_seqcst(o, 0, one);
        assert_eq!(heap.slot_seqcst(o, 0), one);
        assert_eq!(heap.compare_exchange_slot(o, 0, two, one), Err(one));
        assert_eq!(heap.compare_exchange_slot(o, 0, one, two), Ok(one));
        assert_eq!(heap.slot(o, 0), two);
        assert_eq!(
            CompletionError::NotValueBranch.to_string(),
            "the object is not in the value branch"
        );
        assert!(format!("{heap:?}").contains("worker"));
    }

    /// ADR-024 B.6: on Windows a heap commits what it carves and a step, not its reservation, and
    /// a collection commits its to-space up to the from-space's carved words and a copy chunk
    /// before anything moves.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[test]
    fn a_heap_commits_its_carves_and_a_collection_its_to_space() {
        let mut heap = Heap::new(HeapConfig::default());
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        for i in 0..1000 {
            let o = heap_alloc(&mut heap, &mut roots, class);
            heap.set_slot(o, 0, Oop::small_integer(i).unwrap());
            roots.push(o);
        }
        let shared = Arc::clone(heap.shared());
        let from = shared.active_space();
        let carved = from.top();
        assert!(
            from.words.len() < 1 << 22 && from.words.len() >= carved,
            "a fresh heap commits its carves and a step, not its 2 GiB"
        );
        heap.collect(&mut [&mut roots]);
        let to = shared.active_space();
        assert!(!std::ptr::eq(from, to));
        assert!(
            to.words.len() >= carved + space::copy_chunk_words_for(shared.config.max_words),
            "the to-space was committed up to the bound before the copy"
        );
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.slot(o, 0), Oop::small_integer(i as i64).unwrap());
        }
    }

    /// ADR-027 B.2, the owner's decision D62 (Windows only, D69 question 3 (a)): a heap made with
    /// the switch `zeroed_semispaces` runs — allocates, collects, saves and loads — as one without
    /// it; both semispaces are then zeroed allocations (`Words::Plain` on the reservation's arm),
    /// whole from the heap's creation, which no carve and no copy commits ahead, where the default
    /// reservation commits nothing before its first carve. The switch reaches a loaded image's heap
    /// too (`Heap::load_configured`). The default is off.
    #[cfg(windows)]
    #[test]
    fn the_switch_makes_both_semispaces_zeroed_allocations() {
        assert!(!HeapConfig::default().zeroed_semispaces);
        let config = HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 20,
            zeroed_semispaces: true,
            ..HeapConfig::default()
        };
        // The two semispaces; the frozen region and the fourth space, empty here, since slice
        // WS-FC2.
        let whole = |heap: &Heap| {
            heap.shared.spaces[..2]
                .iter()
                .all(|space| space.words.len() == config.max_words && is_plain(space))
        };
        let mut heap = Heap::new(config);
        assert!(
            whole(&heap),
            "both semispaces whole from the heap's creation"
        );
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        for i in 0..1000 {
            let o = heap_alloc(&mut heap, &mut roots, class);
            heap.set_slot(o, 0, Oop::small_integer(i).unwrap());
            roots.push(o);
        }
        heap.collect(&mut [&mut roots]);
        assert!(whole(&heap), "carves and the copy committed nothing more");
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.slot(o, 0), Oop::small_integer(i as i64).unwrap());
        }
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_configured(&image, config).unwrap();
        assert!(
            whole(&loaded.heap),
            "the loaded image's heap takes the switch"
        );
        assert!(loaded.heap.config().zeroed_semispaces);
        for (i, &o) in loaded.roots.iter().enumerate() {
            assert_eq!(
                loaded.heap.slot(o, 0),
                Oop::small_integer(i as i64).unwrap()
            );
        }
        let default = Heap::load_with(&image, config.base, config.max_words).unwrap();
        assert!(!default.heap.config().zeroed_semispaces);
        #[cfg(not(feature = "zeroed-semispaces"))]
        for space in &Heap::new(HeapConfig {
            zeroed_semispaces: false,
            ..config
        })
        .shared
        .spaces[..2]
        {
            assert!(
                !is_plain(space) && space.words.is_empty(),
                "the reservation, nothing committed"
            );
        }
    }

    /// Whether a semispace's words are the zeroed allocation's arm (`Words::Plain`) on the
    /// reservation's arm of Windows.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn is_plain(space: &Space) -> bool {
        matches!(space.words, space::Words::Plain(_))
    }

    /// In the measuring build `zeroed-semispaces` a semispace's words are a zeroed allocation always.
    #[cfg(all(windows, feature = "zeroed-semispaces"))]
    fn is_plain(_space: &Space) -> bool {
        true
    }

    /// ADR-027 B.1 (ii), ADR-024 B.6 (every platform): a copy that carves past its to-space's
    /// bound (`copy_bound`) — on Windows committing on demand — needs the copy's view of its
    /// to-space taken again after each carve (the parallel copy's `Job::cover`, since slice
    /// WS-R1P.2 on every platform; the oracle's `Copier::open`), so that the chunks carved past the
    /// first view are reachable. Pairs of a 24-word and a 40-word object fill the mutator's
    /// 64-word chunks without a tail; copied with every large object first, each leaves a tail in
    /// its copy chunk, so the copy carves more words than the from-space holds and the bound
    /// counts. Without the second view on the reservation's arm the copy panics at its subslice
    /// (the negative control, ADR-027 B.1 "Tests").
    #[test]
    fn a_copy_past_its_to_space_bound_borrows_again_after_each_carve() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 12,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let (mut small, mut large) = (Vec::new(), Vec::new());
        for i in 0..10 {
            for (slots, list) in [(22, &mut small), (38, &mut large)] {
                let request = AllocRequest::pointers(class, slots);
                let o = heap.alloc(heap.worker(), &mut roots, request).unwrap();
                heap.set_slot(o, 0, Oop::small_integer(i).unwrap());
                list.push(o);
                roots.push(o);
            }
        }
        let carved = heap.used_words();
        assert_eq!(
            (heap.collections(), carved),
            (0, 20 * 32),
            "packed, no tail"
        );
        roots.oops = large.iter().chain(&small).copied().collect();
        heap.collect(&mut [&mut roots]);
        let to = heap.shared().active_space();
        let bound = carved + space::copy_chunk_words_for(heap.config().max_words);
        assert!(
            to.top() > bound,
            "the copy carved past its bound: {}",
            to.top()
        );
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        assert!(to.words.len() >= to.top(), "committed on demand");
        for (k, &o) in roots.iter().enumerate() {
            let expected = Oop::small_integer((k % 10) as i64).unwrap();
            assert_eq!(heap.slot(o, 0), expected, "root {k}");
            assert_eq!(heap.len(o), if k < 10 { 38 } else { 22 });
        }
    }

    #[test]
    fn quiescence_runs_with_the_world_stopped_and_slots_can_be_added() {
        let mut heap = Heap::with_defaults();
        assert_eq!(heap.worker_count(), 1);
        let w = heap.add_worker();
        assert_eq!((w, heap.worker_count()), (WorkerId(1), 2));
        heap.shared().ensure_workers(1);
        assert_eq!(heap.worker_count(), 2);
        let mut ran = 0;
        let mut roots = RootSet::new();
        heap.quiesce(&mut [&mut roots], |heap, _| {
            ran += 1;
            assert!(heap.in_progress());
        });
        assert_eq!((ran, heap.epoch(), heap.collections()), (1, 1, 0));
        heap.shared().request_stop_all();
        assert!(heap.worker_slot().stop_requested());
        assert_eq!(heap.hash_stream_state(WorkerId(1)), 0, "never attached");
        assert_ne!(heap.hash_stream_state(WorkerId(0)), 0);
    }

    #[test]
    fn a_world_stop_holds_the_other_worker_until_it_is_dropped() {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 2,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let mut heap = heap;
        let a = heap_alloc(&mut heap, &mut roots, class);
        roots.push(a);
        let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
        let released = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let seen = Arc::clone(&released);
        // Worker 1 polls its attention word like the dispatch loop; once parked it reads the
        // slot the stopping worker wrote, after the release (ADR-015 H7: the write happens before
        // the parked worker's next step).
        let worker = std::thread::spawn(move || {
            tx.send(()).unwrap();
            while other.attention() & ATTN_SAFEPOINT == 0 {
                std::hint::spin_loop();
            }
            let mut mine = RootSet::new();
            other.safepoint(&mut [&mut mine]);
            assert!(
                seen.load(Ordering::Acquire),
                "parked until the stop was dropped"
            );
            let value = other.slot(a, 0);
            (other, value)
        });
        rx.recv().unwrap();
        {
            let stop = heap.stop_world(&mut [&mut roots]);
            stop.set_slot(a, 0, Oop::small_integer(42).unwrap());
            released.store(true, Ordering::Release);
        }
        let (other, value) = worker.join().unwrap();
        assert_eq!(value, Oop::small_integer(42).unwrap());
        assert_eq!(heap.stats().collections, 0, "a stop moves nothing");
        drop(other);
    }

    /// Slice WS-T0: a byte object's place answers its bytes while no round opened since it was
    /// read, in its own heap only; a round of either kind, another format, an immediate and the
    /// place of no object answer none; a place read while a round is open is none; and the place
    /// read again after a collection answers the moved object's bytes.
    #[test]
    fn a_place_answers_the_bytes_until_a_round_opens() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let bytes_of = |heap: &mut Heap, roots: &mut RootSet, data: &[u8]| {
            let request = AllocRequest::new(class, Format::Bytes, data.len());
            let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
            heap.set_bytes(oop, data);
            roots.push(oop);
            oop
        };
        let code = bytes_of(
            &mut heap,
            &mut roots,
            &[0x05, 0x40, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        );
        let empty = bytes_of(&mut heap, &mut roots, &[]);
        let pointers = heap_alloc(&mut heap, &mut roots, class);
        let place = |heap: &Heap, oop: Oop| {
            heap.bytes_and_place(oop).map(|(bytes, at)| {
                assert_eq!(bytes, heap.bytes(oop));
                at
            })
        };
        let at = place(&heap, code).unwrap();
        assert_eq!((at.len(), at.is_empty()), (11, false));
        assert_eq!(heap.bytes_there(&at), Some(heap.bytes(code)));
        let none = place(&heap, empty).unwrap();
        assert_eq!(heap.bytes_there(&none), Some(&[][..]));
        assert!(none.is_empty());
        assert_eq!(heap.bytes_and_place(pointers), None);
        assert_eq!(heap.bytes_and_place(Oop::small_integer(3).unwrap()), None);
        assert_eq!(heap.bytes_and_place(Oop::NULL), None);
        assert_eq!(heap.bytes_there(&BytesAt::NOWHERE), None);
        // Another heap never reads this one's place, whatever its epoch.
        let other = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        assert_ne!(other.serial(), heap.serial());
        assert_eq!(other.bytes_there(&at), None);
        // While a round is open the bytes are answered and no place is kept: the object may move
        // before the reader runs again, the epoch staying the round's.
        {
            let stop = heap.stop_world(&mut []);
            assert_eq!(heap_bytes_and_place_in(&stop, code), BytesAt::NOWHERE);
        }
        // The quiescence moved nothing but opened a round: the place is read again.
        assert_eq!(heap.bytes_there(&at), None);
        let at = place(&heap, code).unwrap();
        assert_eq!(heap.bytes_there(&at), Some(heap.bytes(code)));
        // A collection moves the object: the old place answers nothing, the new one its bytes.
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.bytes_there(&at), None);
        let moved = roots[0];
        assert_ne!(moved, code, "the collection moved the object");
        let there = place(&heap, moved).unwrap();
        assert_eq!(
            heap.bytes_there(&there),
            Some(&[0x05, 0x40, 1, 2, 3, 4, 5, 6, 7, 8, 9][..])
        );
    }

    /// The place `bytes_and_place` answers inside a world stop, its bytes checked.
    fn heap_bytes_and_place_in(heap: &Heap, oop: Oop) -> BytesAt {
        let (bytes, at) = heap.bytes_and_place(oop).unwrap();
        assert_eq!(bytes, heap.bytes(oop));
        at
    }

    #[test]
    fn byte_writes_of_two_workers_to_one_word_lose_nothing() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 2,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let request = AllocRequest::new(class, Format::Bytes, 8);
        let bytes = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
        let other = Arc::clone(heap.shared()).attach(WorkerId(1));
        const ROUNDS: u32 = 200_000;
        // Two writers of neighbouring bytes of one word (no allocation, so no round): each
        // write is an atomic read-modify-write of the word, so neither erases the other's.
        // Each writer reads its byte back: a lost update by the other writer would revert it.
        let writer = std::thread::spawn(move || {
            let mut reverted = 0u32;
            for i in 0..ROUNDS {
                let v = (i % 251) as u8;
                other.set_byte(bytes, 1, v);
                reverted += u32::from(other.byte(bytes, 1) != v);
            }
            (other, reverted)
        });
        let mut reverted_0 = 0u32;
        for i in 0..ROUNDS {
            let v = (i % 241) as u8;
            heap.set_byte(bytes, 0, v);
            reverted_0 += u32::from(heap.byte(bytes, 0) != v);
        }
        let (other, reverted_1) = writer.join().unwrap();
        assert_eq!((reverted_0, reverted_1), (0, 0), "a byte write was lost");
        assert_eq!(heap.byte(bytes, 0), ((ROUNDS - 1) % 241) as u8);
        assert_eq!(heap.byte(bytes, 1), ((ROUNDS - 1) % 251) as u8);
        drop(other);
    }

    /// Hooks that ask for a census of the tags below `limit` and record, inside the round, which
    /// of the `probes` it proves absent (ADR-022 J row 5).
    struct Recorder {
        heap: Arc<SharedHeap>,
        limit: Mutex<Option<u32>>,
        probes: Vec<u32>,
        seen: Mutex<Vec<Vec<(u32, bool)>>>,
    }

    impl CollectionHooks for Recorder {
        fn census_limit(&self) -> Option<u32> {
            assert!(self.heap.in_progress(), "asked inside the round");
            *lock(&self.limit)
        }

        fn census_taken(&self, census: &TagCensus) {
            assert!(self.heap.in_progress(), "told inside the round");
            let found = self
                .probes
                .iter()
                .map(|&tag| (tag, census.proves_absent(tag)))
                .collect();
            lock(&self.seen).push(found);
        }
    }

    #[test]
    fn a_collection_takes_the_census_its_hooks_ask_for_inside_its_round() {
        // ADR-022 J row 5 (slice WS-A12.3): the copy notes every survivor's H1 tag; the hooks
        // learn, the world still stopped, which tags of the census's range no live object
        // carries — a dead object's tag among them, never a live one's —, and nothing about the
        // reserved tags 0 and 1, region 0's tag 2 or a tag from the limit on (ADR-001).
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap.classes_mut().define(record()).unwrap();
        let mut roots = RootSet::new();
        let make = |heap: &mut Heap, roots: &mut RootSet, tag: u32, live: bool| {
            let o = heap_alloc(heap, roots, class);
            heap.set_tag(o, Tag(tag));
            if live {
                roots.push(o);
            }
        };
        for (tag, live) in [
            (0, true),
            (1, true),
            (2, true),
            (5, true),
            (9, true),
            (9, false),
            (6, false),
            (7, false),
            (130, true),
            (300, true),
        ] {
            make(&mut heap, &mut roots, tag, live);
        }
        let probes = vec![0, 1, 2, 3, 5, 6, 7, 9, 130, 199, 200, 300];
        let hooks = Arc::new(Recorder {
            heap: Arc::clone(heap.shared()),
            limit: Mutex::new(Some(200)),
            probes: probes.clone(),
            seen: Mutex::new(Vec::new()),
        });
        assert!(!heap.has_collection_hooks());
        assert!(heap.set_collection_hooks(Arc::clone(&hooks) as Arc<dyn CollectionHooks>));
        assert!(
            !heap.set_collection_hooks(Arc::clone(&hooks) as Arc<dyn CollectionHooks>),
            "one set of hooks per heap"
        );
        heap.collect(&mut [&mut roots]);
        let absent = [3, 6, 7, 199];
        let expected: Vec<(u32, bool)> = probes
            .iter()
            .map(|&tag| (tag, absent.contains(&tag)))
            .collect();
        assert_eq!(
            lock(&hooks.seen).as_slice(),
            std::slice::from_ref(&expected)
        );
        assert_eq!(heap.stats().censuses, 1);
        // The proof holds through the next census: the live objects still carry their tags.
        heap.collect(&mut [&mut roots]);
        assert_eq!(lock(&hooks.seen)[1], expected);
        // A collection whose hooks ask for no census notes nothing and tells them nothing.
        *lock(&hooks.limit) = None;
        heap.collect(&mut [&mut roots]);
        assert_eq!(lock(&hooks.seen).len(), 2);
        assert_eq!(heap.stats().censuses, 2);
        assert_eq!(heap.stats().collections, 3);
        // An object dropped since: its tag is proved absent by the next census, under GC stress
        // too (a collection at every allocation).
        roots.retain(|&o| heap.tag(o) != Tag(5));
        *lock(&hooks.limit) = Some(200);
        heap.set_gc_stress(true);
        heap_alloc(&mut heap, &mut roots, class);
        heap.set_gc_stress(false);
        let last = lock(&hooks.seen).last().cloned().unwrap();
        assert!(last.contains(&(5, true)) && last.contains(&(9, false)));
        assert!(roots.iter().all(|&o| heap.contains(o)));
    }

    /// The child's switch of [`a_panic_inside_a_stop_with_another_worker_stopped_aborts`]: the
    /// stop its probe panics in (test code's own variable; the library reads none).
    const STOP_PANIC_PROBE: &str = "MT_HEAP_STOP_PANIC_PROBE";

    /// Roots whose tracing panics: a fault inside a collection's round.
    struct Panicking;

    impl Roots for Panicking {
        fn trace(&mut self, _visit: Visit, _visitor: &mut dyn FnMut(&mut Oop)) {
            panic!("seeded: a panic while the collection traces its roots");
        }
    }

    /// The probe: worker 0 of a heap of two panics inside `stop` — a collection's round (its roots'
    /// tracing), a quiescence round's work, a world stop —, worker 1 idle on a thread of its own and
    /// held by the stop, unless `alone`, where no other worker is attached.
    fn stop_panic_probe(stop: &str, alone: bool) {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 2,
            ..HeapConfig::default()
        });
        if !alone {
            let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut roots = RootSet::new();
                other.idle(&mut [&mut roots], || {
                    tx.send(()).unwrap();
                    loop {
                        std::thread::park();
                    }
                });
            });
            rx.recv().unwrap();
        }
        let mut mine = RootSet::new();
        match stop {
            "collection" => heap.collect(&mut [&mut Panicking]),
            "quiescence" => heap.quiesce(&mut [&mut mine], |_, _| {
                panic!("seeded: a panic in a quiescence round's work")
            }),
            "world stop" => {
                let _stop = heap.stop_world(&mut [&mut mine]);
                panic!("seeded: a panic inside a world stop");
            }
            _ => unreachable!("{stop}"),
        }
    }

    /// Slice WS-K88 (WS-AVL's hang): a panic of a stop's leader while another worker is stopped
    /// ends the process at once — a child process each, which must end by the abort's signal well
    /// within a minute instead of hanging —, with the stop, the workers it held and, inside a
    /// round, the panic's message named on standard error; a leader alone unwinds, as before.
    #[test]
    fn a_panic_inside_a_stop_with_another_worker_stopped_aborts() {
        if let Ok(stop) = std::env::var(STOP_PANIC_PROBE) {
            stop_panic_probe(&stop, false);
            return;
        }
        for stop in ["collection", "quiescence", "world stop"] {
            let caught = std::panic::catch_unwind(|| stop_panic_probe(stop, true));
            assert!(caught.is_err(), "{stop}: alone, the panic unwinds");
        }
        for (stop, named, message) in [
            (
                "collection",
                "a collection's round",
                Some("while the collection traces its roots"),
            ),
            (
                "quiescence",
                "a quiescence round",
                Some("in a quiescence round's work"),
            ),
            ("world stop", "a world stop (Heap::stop_world)", None),
        ] {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "tests::a_panic_inside_a_stop_with_another_worker_stopped_aborts",
                    "--exact",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(STOP_PANIC_PROBE, stop)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let status = loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status;
                }
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    panic!("{stop}: the process hung instead of aborting");
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            let mut stderr = String::new();
            std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
            assert!(!status.success(), "{stop}: {status:?}\n{stderr}");
            #[cfg(unix)]
            assert_eq!(
                std::os::unix::process::ExitStatusExt::signal(&status),
                Some(6),
                "{stop}: aborted (SIGABRT)\n{stderr}"
            );
            let line = stderr
                .lines()
                .find(|l| l.starts_with("mt-heap: worker 0 panicked inside "))
                .unwrap_or_else(|| panic!("{stop}: no abort line\n{stderr}"));
            assert!(
                line.contains(&format!("inside {named}, 1 other worker stopped"))
                    && line.contains("so the process aborts")
                    && message.is_none_or(|m| line.contains(m)),
                "{stop}: {line}"
            );
        }
    }
}
