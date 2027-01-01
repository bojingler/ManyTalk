//! The process-local young space (ADR-037; the administrator's decisions D193 and D195): the store
//! site's post-write half and its forms (slice WS-Y2), and since slice WS-Y3 the space itself —
//! space 3, its chunk table and bitmaps, the allocation domains, local allocation, the escape walk,
//! the local collection, the freezes, a domain's end and what a global stop does with the space.
//!
//! # Space 3 (A.4)
//!
//! The local spaces are chunks of one space of their own at `base + 3·SPACE_STRIDE`, the fourth of
//! the four strides `locate`'s mask tells apart (ADR-033 G.2). A heap with `--low-latency`
//! ([`HeapConfig::low_latency`]) reserves it — [`DOMAINS_RESERVED`] domains of
//! [`FOOTPRINT_BUDGETS`] budgets each (build notes 1) — as it reserves a semispace (on Windows a
//! reservation committed as it is carved, elsewhere a mapping the system backs as it is touched);
//! a heap without the switch reserves nothing. Chunks are carved back to back off the space's bump
//! pointer, each a multiple of the granule, [`GRANULE_WORDS`] words (32 KiB): a domain's first
//! chunk one granule, doubling to the budget (A.2). Beside the space, as spaces of their own
//! carved in step with it:
//!
//! - **the chunk table** (the owner table): a word a granule, its chunk's owner and kind — the
//!   domain's number ([`OWNER_DOMAIN`]'s bits) for **L**, with [`OWNER_LX`] for **LX** (the
//!   granule holds an escaped object's header), [`OWNER_FROZEN`] alone for **F** (global in
//!   place), 0 for a chunk no domain holds;
//! - **the escaped bitmap** and **the mark bitmap**: a bit per two words, the bit of an object's
//!   first word (no two objects begin in one pair: an object has two words at least);
//! - **the pinned-line bitmap** (build notes 2): a bit a line ([`LINE_WORDS`] words, ADR-030
//!   I.2), set by the escape walk over every line an escaped object touches, so that a local
//!   collection starts each chunk's line map from it — chunks carved back to back make a range
//!   joined across two chunks reachable, and the pins are per line, never per range.
//!
//! **When the space runs out** (build notes 1, confirmed in A.4 as amended): a domain that finds
//! no chunk — the pool empty and the reservation carved — asks a global stop, which takes every
//! local chunk (E.3 (a)) and empties the space; the allocation that asked goes on after it.
//!
//! # Domains (A.1, H)
//!
//! A domain is a process's ([`Dom`]; the prototype's departure from A.1 kept: an actor's turn is a
//! process of its own, and what an actor keeps escapes into its record). It is keyed by the
//! process's pid while the process lives — it ends at the process's settlement (C.4), before the
//! pid is free — and numbered for the owner table by a [`DomainId`] the heap hands out and takes
//! back at the end. A parked domain's record lies in the heap's registry; the worker running its
//! process **attaches** it for the quantum ([`Heap::local_attach`]): its record moves into the
//! worker thread's slot and its allocation frame — the bump pointer, the hole's end, the words
//! since its last local collection — into cells of that slot, and the worker's running domain is
//! set ([`Heap::running_domain`]); [`Heap::local_detach`] moves them back. So a migration or a
//! steal moves the record and nothing else (H, the scheduler).
//!
//! # The predicate (C.3)
//!
//! A store of a reference into a heap slot escapes its value when **the value is a plain local
//! object of the running domain and the holder is not**. Inline, after the store's checks and
//! before the physical store (the escape's bits come before the store that publishes the
//! reference, ADR-037's amendment of ADR-015):
//!
//! - **(i)** the value's bits outside space 3 → done: one subtraction, a shift and a compare with
//!   a branch, ADR-033 B.3's form. An immediate whose bits fall in the range goes on.
//! - **(ii)** (the on twin's form, [`Engaged`]) the holder in space 3, its granule's entry the
//!   running domain's L → done: a load and a compare.
//! - **Out of line** ([`SharedHeap::local_store_slow`], cold, never inlined; ADR-033 B.4's
//!   may-nots: no allocation, safepoint, lock a collection's leader can hold, Smalltalk or
//!   unwind): an immediate, a word above space 3's top, a free or F chunk's word → done; the
//!   value escaped → done; the holder a plain object of the value's domain → done; else the walk
//!   (C.2), which sets the escaped bit of the value and of every plain local object of its domain
//!   it reaches, in place, with a stack reserved ahead (a domain's record), and freezes the domain
//!   whole should the stack overflow. Every escaped word counts in the heap rule at the escape
//!   (build notes 3): the threshold comes down by it.
//!
//! # The forms (F.3, D195 (3); ADR-030 J.4)
//!
//! Not engaged, the space costs nothing: the switch `--low-latency` is a mode specialisation, not a
//! test per store. Each store path names its form by a type ([`StoreForm`]):
//!
//! - [`Unengaged`]: no post-write half — the interpreter's off twins (`Plain`'s and the other
//!   modes' that need no twin), whose instructions are main's;
//! - [`Engaged`]: the predicate, unconditionally — `Plain`'s on twin, chosen once per dispatch
//!   where the mode is chosen (`mt_interp`'s `Interpreter::run_for`);
//! - [`ByFlag`]: one test of the heap's switch ([`HeapConfig::low_latency`], a field of the heap's
//!   configuration), then the predicate — every other store: the primitives', the runtime's and
//!   the facilities' bookkeeping (the stores [`SharedHeap::set_slot`], `set_slot_seqcst` and
//!   `compare_exchange_slot` make), off the interpreter's step, exec and send loop.
//!
//! The JIT emits the same predicate inline under the switch and today's store without it
//! (`mt_jit`'s `emit_ref_store`), its slow path the interpreter's on twin.
//!
//! # A local collection (D)
//!
//! At an allocation, when the attached domain's local words since its last collection reach the
//! budget ([`Heap::local_due`]), the interpreter collects the domain ([`Heap::local_collect`])
//! from its roots (D.2: the domain's process, the worker's scratch, the interpreter's `pinned` and
//! `parked`), handed to a read-only visitor: every plain object of the domain they reach is marked
//! and scanned, nothing moves. Each chunk's line map is its pinned lines and the marked objects'
//! lines; the free lines' runs are the holes the allocator bumps through next, each opened by a
//! filler header (so that a word of a hole reads as one object's) or, under the poisoning
//! setting, poisoned whole; a wholly free chunk goes to the pool. **The live bound** (D.3): marked
//! and escaped words past [`BOUND_BUDGETS`] budgets escape the survivors in place, and past it in
//! escaped words alone the domain freezes whole (its chunks F). **The footprint bound** (D193 (2),
//! (6)): chunk words past [`LocalConfig::footprint_budgets`] budgets after a collection freeze it
//! whole, counted apart. **The freeze by marking** — at an attempt's entry (D.3, E.5's persist +
//! collect), before an unaudited primitive (B.2's `Freeze`) and a native frame's step — collects
//! and escapes every survivor in place, once per stretch of local allocation (the domain's
//! "quiet" flag, kept across attaches and set by a global stop).
//!
//! # Global stops (E.3 (a))
//!
//! Every global stop takes space 3: its copy treats the space as one more from-space, so that
//! every local object it reaches, plain or escaped, is copied into the global to-space, and then
//! empties it ([`SharedHeap::local_after_stop`]): the chunks, the tables and the pool, every
//! domain's chunks with them (a domain finds its record stale by the stop's count at its next use).
//!
//! [`HeapConfig::low_latency`]: crate::HeapConfig::low_latency

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mt_core::{Branch, ClassIndex, Format, Header0, Header1, Oop};

use crate::handshake::{self, Place};
use crate::space::{SPACE_SHIFT, SPACE_STRIDE, Space, body_words, header_words};
use crate::{
    AllocRequest, Cause, Heap, Roots, RoundKind, SharedHeap, Trigger, WorkerSlot, WorldStop, lock,
};

/// Space 3's place among the four spaces `locate`'s mask tells apart (ADR-037 A.4; ADR-033 A.2's
/// numbering, G.2): the local spaces' chunks at `base + 3·SPACE_STRIDE`.
pub const LOCAL_SPACE: usize = 3;

/// The granule's shift: a chunk begins and ends on a granule, the owner table's unit.
pub const GRANULE_SHIFT: u32 = 12;
/// Words of a granule (32 KiB): a domain's first chunk (A.2) and the owner table's unit.
pub const GRANULE_WORDS: usize = 1 << GRANULE_SHIFT;
/// Words of a line (128 bytes; ADR-030 I.2): what a local collection recycles.
pub const LINE_WORDS: usize = 16;
/// The largest object the local route takes, in words with its header (8 KiB; B.1's size cut).
pub const MAX_LOCAL_WORDS: usize = 1024;
/// The live bound in budgets (ADR-030 D.4; ADR-037 D.3).
pub const BOUND_BUDGETS: usize = 4;
/// The footprint bound in budgets by default (D193 (2), (6); K.4: the prototype's 8), a knob
/// ([`LocalConfig::footprint_budgets`]; 0 for none).
pub const FOOTPRINT_BUDGETS: usize = 8;
/// The budget by default: 1 MiB (D193 (1); `--gc-local-budget`).
pub const DEFAULT_BUDGET_WORDS: usize = (1 << 20) / 8;
/// The smallest budget: a granule.
pub const MIN_BUDGET_WORDS: usize = GRANULE_WORDS;
/// The domains space 3's reservation is sized for, each holding at most the footprint bound
/// (build notes 1): the reservation is this many times the footprint's words.
pub const DOMAINS_RESERVED: usize = 1024;
/// The escape walk's stack, one per thread, reserved at the thread's first attach (the review
/// RV-Y3's F2: one a domain reserved 512 KiB for each process, a commit on Windows): the walk
/// never nests — it runs under its domain's shard lock and calls nothing that walks —, allocates
/// nothing once reserved, and overflows into a whole freeze (C.2), as does a walk on a thread
/// whose stack is not reserved inside a settlement's no-allocation zone.
const WALK_STACK: usize = 1 << 16;

thread_local! {
    static WALK: RefCell<Vec<Oop>> = const { RefCell::new(Vec::new()) };
}

/// The local space's maps' hasher (slice WS-Y7, ADR-037's notes of the slice, item 3): keys are
/// pids and domain numbers, dense counters, so a multiplicative hash spreads them (std only,
/// ADR-007, as `mt_authority`'s `IdHasher`); SipHash cost a turn of an actor (a domain begun
/// and ended) several hundred instructions over its registry, number and publication maps.
#[derive(Default)]
struct KeyHasher(u64);

impl std::hash::Hasher for KeyHasher {
    /// The product's high half folded into its low one: a product's low bits depend on the
    /// key's low bits alone, and the registry's shard keys share `pid % 64` (review RV-Y7), while
    /// the table indexes its buckets by the low bits.
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ u64::from(b)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (n ^ self.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// A map of the local space keyed by a pid or a domain's number ([`KeyHasher`]).
type KeyMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<KeyHasher>>;

/// A run of space 3's words, `(start, end)`.
type Run = (usize, usize);

/// Reserves this thread's walk stack, once.
fn reserve_walk_stack() {
    WALK.with(|stack| {
        if let Ok(mut stack) = stack.try_borrow_mut()
            && stack.capacity() < WALK_STACK
        {
            stack.reserve_exact(WALK_STACK);
        }
    });
}
/// An owner entry's domain bits.
pub const OWNER_DOMAIN: u64 = (1 << 30) - 1;
/// An owner entry's LX bit: the granule holds an escaped object's header.
pub const OWNER_LX: u64 = 1 << 30;
/// An owner entry's F bit: the chunk is global in place (frozen, or an ended domain's LX chunk).
pub const OWNER_FROZEN: u64 = 1 << 31;
/// A recycled word under the poisoning setting (ADR-030 L.3): a header whose format kind (31) no
/// object has, so that a reference into a recycled line reads no object.
pub const POISON: u64 = 0x00DE_AD00_0000_1F00;

/// How a store path forms the store site's post-write half (ADR-037 F.3; D195 (3)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LocalForm {
    /// No post-write half: the instructions of a store without the space.
    Off,
    /// C.3's predicate at every store.
    On,
    /// One test of the heap's switch, then the predicate where it is on.
    Flag,
}

/// A store path's form of the post-write half, as a type (ADR-037 F.3; ADR-030 J.4 (a)): the
/// interpreter's modes name theirs (`mt_interp`'s `Mode::Store`), so that the off twins compile it
/// away and the on twin pays no test of the switch.
pub trait StoreForm: 'static {
    /// The form.
    const LOCAL: LocalForm;
}

/// [`LocalForm::Off`]: the off twins' stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Unengaged;

impl StoreForm for Unengaged {
    const LOCAL: LocalForm = LocalForm::Off;
}

/// [`LocalForm::On`]: the on twin's stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Engaged;

impl StoreForm for Engaged {
    const LOCAL: LocalForm = LocalForm::On;
}

/// [`LocalForm::Flag`]: every other store, the switch tested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ByFlag;

impl StoreForm for ByFlag {
    const LOCAL: LocalForm = LocalForm::Flag;
}

/// An allocation domain's number (ADR-037 A.1: a process), as the running domain's field and
/// space 3's owner table name it: 0 is none, which no chunk names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DomainId(u32);

impl DomainId {
    /// No domain: a worker outside a quantum of the on twin.
    pub const NONE: DomainId = DomainId(0);

    /// The domain numbered `n`; `None` for 0, which is [`DomainId::NONE`].
    pub const fn new(n: u32) -> Option<DomainId> {
        if n == 0 { None } else { Some(DomainId(n)) }
    }

    /// The number, 0 for none.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Why a domain froze (D.3; counted by cause, the footprint bound's apart, D193 (6)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FreezeCause {
    /// The live bound: marked and escaped words past four budgets (D.3).
    Bound,
    /// The footprint bound: chunk words past the knob's budgets after a collection (D193 (6)).
    Footprint,
    /// An attempt's entry (D.3; E.5 parked, D192): persist + collect.
    Attempt,
    /// An unaudited primitive (B.2's `Freeze` row).
    Primitive,
    /// A native frame's step (B.2: every native kind's but `BuildDictionary`'s).
    Native,
    /// The escape walk's stack overflowed (C.2).
    Overflow,
    /// Reflection across processes (C.4): another process read the domain's objects.
    Reflection,
}

impl FreezeCause {
    /// Every cause, in the counters' order.
    pub const ALL: [FreezeCause; 7] = [
        FreezeCause::Bound,
        FreezeCause::Footprint,
        FreezeCause::Attempt,
        FreezeCause::Primitive,
        FreezeCause::Native,
        FreezeCause::Overflow,
        FreezeCause::Reflection,
    ];

    /// The cause's counter's name (`freeze_bound`, …).
    pub const fn counter(self) -> &'static str {
        match self {
            FreezeCause::Bound => "freeze_bound",
            FreezeCause::Footprint => "freeze_footprint",
            FreezeCause::Attempt => "freeze_attempt",
            FreezeCause::Primitive => "freeze_primitive",
            FreezeCause::Native => "freeze_native",
            FreezeCause::Overflow => "freeze_overflow",
            FreezeCause::Reflection => "freeze_reflection",
        }
    }

    /// The cause's name in the counters (`RuntimeDiagnostics localSpace`).
    pub const fn name(self) -> &'static str {
        match self {
            FreezeCause::Bound => "bound",
            FreezeCause::Footprint => "footprint",
            FreezeCause::Attempt => "attempt",
            FreezeCause::Primitive => "primitive",
            FreezeCause::Native => "native",
            FreezeCause::Overflow => "overflow",
            FreezeCause::Reflection => "reflection",
        }
    }
}

/// The local space's settings, fixed for a heap's life (`HeapConfig::local`): the budget
/// (`--gc-local-budget`, D193 (1)), the footprint bound's knob, and the checking settings of the
/// stress runs (ADR-037 H, ADR-030 L.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalConfig {
    /// The words a domain allocates locally between two of its local collections (A.2): 1 MiB by
    /// default, a multiple of the granule.
    pub budget_words: usize,
    /// The footprint bound in budgets (D193 (2), (6)); 0 for none.
    pub footprint_budgets: usize,
    /// GC stress for the local space (H): a local collection at every n-th local allocation of a
    /// domain, 0 never (`MANYTALK_LOCAL_STRESS`).
    pub stress_every: u32,
    /// Recycled lines poisoned (ADR-030 L.3; `MANYTALK_LOCAL_POISON`).
    pub poison: bool,
    /// The checks at every local collection and every domain's end (H): I1 over the holders
    /// outside D.2's roots (the runtime's part) and the hole check (`MANYTALK_LOCAL_VERIFY`).
    pub verify: bool,
}

impl Default for LocalConfig {
    fn default() -> LocalConfig {
        LocalConfig {
            budget_words: DEFAULT_BUDGET_WORDS,
            footprint_budgets: FOOTPRINT_BUDGETS,
            stress_every: 0,
            poison: false,
            verify: false,
        }
    }
}

impl LocalConfig {
    /// The settings a heap made on this thread under `--low-latency` takes: those of the
    /// innermost [`with_local_config`] around its making, else [`from_env`](Self::from_env)'s
    /// (the defaults where a variable is malformed). Not a field of `HeapConfig`, which the
    /// shared heap holds, so that the heap's layout stays the one before the switch (F.3).
    pub(crate) fn for_new_heap() -> LocalConfig {
        SCOPED
            .with(Cell::get)
            .unwrap_or_else(|| LocalConfig::from_env().unwrap_or_default())
    }

    /// The default settings with the checking settings read from the environment
    /// (`MANYTALK_LOCAL_STRESS`, `MANYTALK_LOCAL_POISON`, `MANYTALK_LOCAL_VERIFY`,
    /// `MANYTALK_LOCAL_FOOTPRINT`): what `manytalk`'s sessions start from. A malformed value is
    /// an error naming the variable.
    pub fn from_env() -> Result<LocalConfig, String> {
        let mut config = LocalConfig::default();
        if let Ok(v) = std::env::var("MANYTALK_LOCAL_STRESS") {
            config.stress_every = v
                .parse()
                .map_err(|_| format!("MANYTALK_LOCAL_STRESS={v}: a count of allocations"))?;
        }
        if let Ok(v) = std::env::var("MANYTALK_LOCAL_FOOTPRINT") {
            config.footprint_budgets = v
                .parse()
                .map_err(|_| format!("MANYTALK_LOCAL_FOOTPRINT={v}: a count of budgets"))?;
        }
        config.poison = std::env::var_os("MANYTALK_LOCAL_POISON").is_some_and(|v| v != "0");
        config.verify = std::env::var_os("MANYTALK_LOCAL_VERIFY").is_some_and(|v| v != "0");
        Ok(config)
    }
}

thread_local! {
    /// The settings [`with_local_config`] gives the heaps made inside it on this thread.
    static SCOPED: Cell<Option<LocalConfig>> = const { Cell::new(None) };
}

/// Runs `make` with `config` the local space's settings of every heap it makes on this thread
/// under `--low-latency` (ADR-037 A.2, D.3, H; slice WS-Y3): the session's budget
/// (`--gc-local-budget`, D193 (1)), the footprint bound's knob and the checking settings.
pub fn with_local_config<R>(config: LocalConfig, make: impl FnOnce() -> R) -> R {
    let outer = SCOPED.with(|c| c.replace(Some(config)));
    let made = make();
    SCOPED.with(|c| c.set(outer));
    made
}

/// Why a request under `--low-latency` went global (ADR-037 E.2's table of the words each rule
/// leaves global; the brief's merge gate 7), in `GLOBAL_REASONS`' order.
pub const GLOBAL_REASONS: [&str; 9] = [
    "attempt",
    "execution",
    "tag",
    "detached",
    "blocked",
    "format",
    "class",
    "size",
    "full",
];

/// Counts `request`'s words as left global for the reason `GLOBAL_REASONS[reason]` in the
/// worker's `tally` (a request past the address space's reach, which the heap refuses, counts
/// nothing): the route's global path, under the switch alone (`RuntimeDiagnostics localSpace`'s
/// `global*`, the System view's share of words local; slice WS-Y4, per worker since RV-Y4's S2).
pub(crate) fn note_global(tally: &LocalTally, reason: usize, request: &crate::AllocRequest) {
    if request.len >= 1 << 40 {
        return;
    }
    let words = header_words(request.len) + body_words(request.format, request.len);
    LocalTally::bump(&tally.global[reason.min(8)], words as u64);
    if reason == 2 && reporting() {
        *lock(&TAG_CLASSES)
            .get_or_insert_with(HashMap::new)
            .entry(request.class.get())
            .or_default() += words as u64;
    }
}

/// The words the route's tag rule left global, by class index (the report's `tag_class_*`, under
/// `MANYTALK_LOCAL_REPORT` alone; slice WS-Y3b's look at what it keeps global).
static TAG_CLASSES: Mutex<Option<HashMap<u32, u64>>> = Mutex::new(None);

/// Whether `MANYTALK_LOCAL_REPORT` is set, read once a process: the freezes are then counted by
/// what asked them (a row's name, a native frame's kind), for the report alone.
fn reporting() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("MANYTALK_LOCAL_REPORT").is_some())
}

/// The freezes by marking that did freeze, by what asked them (slice WS-Y3b; the report's
/// `freeze_by_*`): a `Freeze` row's name, a native frame's kind, `atomicEntry`.
static FREEZES_BY: Mutex<Option<HashMap<&'static str, u64>>> = Mutex::new(None);

/// The freezes by marking that found no plain local object reachable — the domain's words since
/// its last freeze all dead (the report's `freeze_empty`).
static FREEZES_EMPTY: AtomicU64 = AtomicU64::new(0);

/// The words domain ends froze (their LX chunks), and the words of those the heap rule was debited
/// past the allowance (`MANYTALK_LOCAL_REPORT`'s `end_frozen`, `end_debited`).
static END_FROZEN: AtomicU64 = AtomicU64::new(0);
static END_DEBITED: AtomicU64 = AtomicU64::new(0);
/// The orphans adopted and their free words (`orphans_adopted`, `orphan_words_adopted`).
static ORPHANS_ADOPTED: AtomicU64 = AtomicU64::new(0);
static ORPHAN_WORDS_ADOPTED: AtomicU64 = AtomicU64::new(0);

/// Counts a freeze by marking that `what` asked (cold: a freeze collects the domain): a `Freeze`
/// row's (`row`) in `heap`'s counters by its name — the System view's top unaudited primitives,
/// guiding B.2's audit (slice WS-Y4) —, and every one under `MANYTALK_LOCAL_REPORT`.
pub(crate) fn note_freeze(heap: &SharedHeap, what: &'static str, row: bool) {
    if row {
        *lock(&heap.local.stats.freezes_by).entry(what).or_default() += 1;
    }
    if reporting() {
        *lock(&FREEZES_BY)
            .get_or_insert_with(HashMap::new)
            .entry(what)
            .or_default() += 1;
        LAST_FREEZE.with(|last| last.set(what));
    }
}

/// The native steps a domain's process took with something allocated since its last freeze, by
/// kind (`MANYTALK_LOCAL_REPORT` alone: `native_by_*`; slice WS-Y3b's reading of the native
/// freezes).
static NATIVE_BY: Mutex<Option<HashMap<&'static str, u64>>> = Mutex::new(None);

/// Counts a native step of kind `what` for the report.
pub fn note_native(what: &'static str) {
    if reporting() {
        *lock(&NATIVE_BY)
            .get_or_insert_with(HashMap::new)
            .entry(what)
            .or_default() += 1;
    }
}

thread_local! {
    /// What asked this thread's last freeze (the report's `freeze_empty_by_*`).
    static LAST_FREEZE: Cell<&'static str> = const { Cell::new("other") };
}

/// The freezes that marked nothing, by what asked them (`MANYTALK_LOCAL_REPORT` alone).
static FREEZES_EMPTY_BY: Mutex<Option<HashMap<&'static str, u64>>> = Mutex::new(None);

/// The out-of-line path's entries in this process (ADR-037 C.3), counted on the cold path alone:
/// what a test reads to see the predicate engaged.
static SLOW_PATHS: AtomicU64 = AtomicU64::new(0);

/// The out-of-line path's entries in this process so far, counted on the cold path alone.
pub fn local_slow_paths() -> u64 {
    SLOW_PATHS.load(Ordering::Relaxed)
}

/// The local space's counters (ADR-037; the brief's item 11: read through `RuntimeDiagnostics
/// localSpace`, shown by the System view from WS-Y4), one heap's, never timed but for the local
/// collections' own time.
#[derive(Debug, Default)]
pub(crate) struct LocalStats {
    objects: AtomicU64,
    words: AtomicU64,
    collections: AtomicU64,
    collection_ns: AtomicU64,
    max_collection_ns: AtomicU64,
    marked_words: AtomicU64,
    survivors: AtomicU64,
    walks: AtomicU64,
    escaped_objects: AtomicU64,
    escaped_words: AtomicU64,
    largest_walk: AtomicU64,
    crossings: AtomicU64,
    freezes: [AtomicU64; 7],
    frozen_words: AtomicU64,
    chunks_carved: AtomicU64,
    chunk_words_carved: AtomicU64,
    chunks_reused: AtomicU64,
    ceiling_refusals: AtomicU64,
    domains: AtomicU64,
    domains_ended: AtomicU64,
    stops: AtomicU64,
    stop_chunk_words: AtomicU64,
    space_full: AtomicU64,
    foreign: AtomicU64,
    violations: AtomicU64,
    // Slice WS-Y4 (the System view's group B; the rule: counts only, slow paths only, nothing
    // without the switch).
    stop_words: AtomicU64,
    /// The compactions that took space 3 (the gate's compacting leg reads it; the review
    /// RV-Y4's delta).
    compactions: AtomicU64,
    slow_collections: AtomicU64,
    frames_read: AtomicU64,
    global: [AtomicU64; 9],
    /// Words of chunks frozen whole or orphaned since the last stop, which it takes.
    frozen_pending: AtomicU64,
    /// The `Freeze` rows' freezes by the row's name.
    freezes_by: Mutex<HashMap<&'static str, u64>>,
}

/// A worker's counts of what is counted at every allocation under the switch — the objects and
/// words allocated locally, the words the route left global by reason —, plain (the review
/// RV-Y4's S2: no shared line written per allocation, the counters' rule): added into the heap's
/// [`LocalStats`] at the worker's slow points ([`Heap::local_flush_tally`]: a chunk's refill, a
/// local collection, the quantum's detach, a safepoint's park, a managed wait, the handle's drop,
/// a read of the counters through the handle), so that a reading lags at most what the other
/// workers allocated since theirs.
#[derive(Debug, Default)]
pub(crate) struct LocalTally {
    objects: std::cell::Cell<u64>,
    words: std::cell::Cell<u64>,
    global: [std::cell::Cell<u64>; 9],
}

impl LocalTally {
    #[inline]
    fn bump(cell: &std::cell::Cell<u64>, n: u64) {
        cell.set(cell.get() + n);
    }
}

/// A local collection over this many nanoseconds counts among the slow ones (the System view's
/// "over 1 ms"; slice WS-Y4).
pub const SLOW_COLLECTION_NS: u64 = 1_000_000;

/// How many of the rows that froze the most the counters name ([`LocalCounters::top_rows`]).
pub const TOP_ROWS: usize = 5;

/// A snapshot of the local space's counters (ADR-037; `RuntimeDiagnostics localSpace`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalCounters {
    /// Whether the heap engaged the space (`--low-latency`).
    pub engaged: bool,
    /// The budget in words.
    pub budget_words: u64,
    /// Objects and words allocated locally.
    pub objects: u64,
    /// Words allocated locally, headers included.
    pub words: u64,
    /// Local collections, their summed time and the longest (ns), the words they marked.
    pub collections: u64,
    /// Nanoseconds the local collections took, summed.
    pub collection_ns: u64,
    /// The longest local collection's nanoseconds.
    pub max_collection_ns: u64,
    /// Words the local collections marked.
    pub marked_words: u64,
    /// Escape walks (a store's and a crossing's), the objects and words they escaped and the
    /// largest walk's words.
    pub walks: u64,
    /// Objects the walks and the freezes by marking escaped.
    pub escaped_objects: u64,
    /// Words the walks and the freezes by marking escaped.
    pub escaped_words: u64,
    /// The largest walk's words.
    pub largest_walk: u64,
    /// Escapes at a crossing of the runtime (C.4: the boundary engine's rule 0, an ID, a
    /// settlement's remains, a record's oops).
    pub crossings: u64,
    /// Freezes by cause, in [`FreezeCause::ALL`]'s order (the footprint bound's apart, D193
    /// (6)).
    pub freezes: [u64; 7],
    /// Words a whole freeze turned global.
    pub frozen_words: u64,
    /// Chunks carved, their words, and chunks taken from the pool.
    pub chunks_carved: u64,
    /// Words of the chunks carved.
    pub chunk_words_carved: u64,
    /// Carves the ceiling refused (A.3): the allocation took the global route.
    pub ceiling_refusals: u64,
    /// Chunks taken again from the pool.
    pub chunks_reused: u64,
    /// Domains begun and ended.
    pub domains: u64,
    /// Domains ended (their process settled).
    pub domains_ended: u64,
    /// Global stops that took the space, and the chunk words they took.
    pub stops: u64,
    /// Chunk words the global stops took.
    pub stop_chunk_words: u64,
    /// Global stops the space's exhaustion asked (build notes 1).
    pub space_full: u64,
    /// Slow paths that found a plain-looking value of a domain attached to another thread.
    pub foreign: u64,
    /// Violations the checks found (I1 and the hole check; 0 unless they run).
    pub violations: u64,
    /// The words space 3 holds carved now.
    pub carved_words: u64,
    /// The live words of space 3 the global stops took (copied out, or evacuated by a
    /// compaction; E.3 (a), slice WS-Y4): what (a') would have kept local.
    pub stop_words: u64,
    /// The compactions under the switch, which took space 3 (H; slice WS-Y4): the report's
    /// `compactions`, not among `localSpace`'s keys.
    pub compactions: u64,
    /// Local collections over [`SLOW_COLLECTION_NS`] (1 ms).
    pub slow_collections: u64,
    /// Frames the local collections' roots read (RV-Y3's hazard 7; slice WS-Y4): bounded by the
    /// stack's low-water mark since the domain's last freeze.
    pub frames_read: u64,
    /// The live bound in words (D.3: [`BOUND_BUDGETS`] budgets).
    pub live_bound_words: u64,
    /// The footprint bound in words (D193 (2), (6); 0 for none).
    pub footprint_bound_words: u64,
    /// The size cut in words: no larger object goes local (B.1).
    pub size_cut_words: u64,
    /// The words of chunks frozen whole or orphaned since the last global stop, which takes them.
    pub frozen_pending_words: u64,
    /// The words of the free pool's chunks and the orphans' free lines now.
    pub pool_words: u64,
    /// The words the route left global, by reason, in `GLOBAL_REASONS`' order.
    pub global_words: [u64; 9],
    /// The `Freeze` rows that froze the most, by name, at most [`TOP_ROWS`], most first (not
    /// among [`pairs`](Self::pairs)).
    pub top_rows: Vec<(&'static str, u64)>,
}

/// Every dropped heap's counters, summed: what `MANYTALK_LOCAL_REPORT` reports as the command
/// returns ([`report_from_env`]).
static TOTALS: std::sync::LazyLock<Mutex<LocalCounters>> =
    std::sync::LazyLock::new(|| Mutex::new(LocalCounters::default()));

/// The heaps under `--low-latency` this process made, which the report reads where they are still
/// alive as the command returns (a served image's process exits with its heap).
static LIVE: Mutex<Vec<std::sync::Weak<SharedHeap>>> = Mutex::new(Vec::new());

/// Registers `heap` for the report (`SharedHeap::try_new` under `--low-latency`).
pub(crate) fn register_live(heap: &std::sync::Arc<SharedHeap>) {
    let mut live = lock(&LIVE);
    live.retain(|w| w.strong_count() > 0);
    live.push(std::sync::Arc::downgrade(heap));
}

impl Drop for LocalSpace {
    fn drop(&mut self) {
        let mine = self.stats.snapshot();
        if mine.objects == 0 && mine.walks == 0 && mine.stops == 0 {
            return;
        }
        let mut totals = lock(&TOTALS);
        totals.engaged = true;
        totals.budget_words = self.config.budget_words as u64;
        totals.add(&mine);
    }
}

impl LocalCounters {
    /// Adds `other`'s counts (the maxima as maxima).
    fn add(&mut self, other: &LocalCounters) {
        self.objects += other.objects;
        self.words += other.words;
        self.collections += other.collections;
        self.collection_ns += other.collection_ns;
        self.max_collection_ns = self.max_collection_ns.max(other.max_collection_ns);
        self.marked_words += other.marked_words;
        self.walks += other.walks;
        self.escaped_objects += other.escaped_objects;
        self.escaped_words += other.escaped_words;
        self.largest_walk = self.largest_walk.max(other.largest_walk);
        self.crossings += other.crossings;
        for (mine, theirs) in self.freezes.iter_mut().zip(other.freezes) {
            *mine += theirs;
        }
        self.frozen_words += other.frozen_words;
        self.chunks_carved += other.chunks_carved;
        self.chunk_words_carved += other.chunk_words_carved;
        self.ceiling_refusals += other.ceiling_refusals;
        self.chunks_reused += other.chunks_reused;
        self.domains += other.domains;
        self.domains_ended += other.domains_ended;
        self.stops += other.stops;
        self.stop_chunk_words += other.stop_chunk_words;
        self.space_full += other.space_full;
        self.foreign += other.foreign;
        self.violations += other.violations;
        self.stop_words += other.stop_words;
        self.compactions += other.compactions;
        self.slow_collections += other.slow_collections;
        self.frames_read += other.frames_read;
        self.live_bound_words = self.live_bound_words.max(other.live_bound_words);
        self.footprint_bound_words = self.footprint_bound_words.max(other.footprint_bound_words);
        self.size_cut_words = self.size_cut_words.max(other.size_cut_words);
        self.frozen_pending_words += other.frozen_pending_words;
        self.pool_words += other.pool_words;
        for (mine, theirs) in self.global_words.iter_mut().zip(other.global_words) {
            *mine += theirs;
        }
        let mut rows: HashMap<&'static str, u64> = self.top_rows.iter().copied().collect();
        for &(row, n) in &other.top_rows {
            *rows.entry(row).or_default() += n;
        }
        self.top_rows = top_of(rows.into_iter());
    }

    /// The counters as `key=value` words, in a fixed order (`MANYTALK_LOCAL_REPORT`'s line,
    /// `RuntimeDiagnostics localSpace`'s keys).
    pub fn pairs(&self) -> Vec<(&'static str, u64)> {
        let mut pairs = vec![
            ("budget_words", self.budget_words),
            ("objects", self.objects),
            ("words", self.words),
            ("collections", self.collections),
            ("collection_ns", self.collection_ns),
            ("max_collection_ns", self.max_collection_ns),
            ("marked_words", self.marked_words),
            ("walks", self.walks),
            ("escaped_objects", self.escaped_objects),
            ("escaped_words", self.escaped_words),
            ("largest_walk", self.largest_walk),
            ("crossings", self.crossings),
        ];
        for cause in FreezeCause::ALL {
            pairs.push((cause.counter(), self.freezes[cause as usize]));
        }
        pairs.extend([
            ("frozen_words", self.frozen_words),
            ("chunks_carved", self.chunks_carved),
            ("chunk_words_carved", self.chunk_words_carved),
            ("chunks_reused", self.chunks_reused),
            ("domains", self.domains),
            ("domains_ended", self.domains_ended),
            ("stops", self.stops),
            ("stop_chunk_words", self.stop_chunk_words),
            ("space_full", self.space_full),
            ("foreign", self.foreign),
            ("violations", self.violations),
            ("carved_words", self.carved_words),
            // Slice WS-Y4's, appended (the record's earlier elements keep their places).
            ("stop_words", self.stop_words),
            ("slow_collections", self.slow_collections),
            ("frames_read", self.frames_read),
            ("live_bound_words", self.live_bound_words),
            ("footprint_bound_words", self.footprint_bound_words),
            ("size_cut_words", self.size_cut_words),
            ("frozen_pending_words", self.frozen_pending_words),
            ("pool_words", self.pool_words),
        ]);
        for (reason, words) in GLOBAL_REASONS.iter().zip(self.global_words) {
            pairs.push((global_key(reason), words));
        }
        pairs
    }
}

/// The counters' key of the words the route left global for `reason` (`global_attempt`, …).
fn global_key(reason: &str) -> &'static str {
    match reason {
        "attempt" => "global_attempt",
        "execution" => "global_execution",
        "tag" => "global_tag",
        "detached" => "global_detached",
        "blocked" => "global_blocked",
        "format" => "global_format",
        "class" => "global_class",
        "size" => "global_size",
        _ => "global_full",
    }
}

/// The [`TOP_ROWS`] largest counts of `rows`, most first, ties by name.
fn top_of(rows: impl Iterator<Item = (&'static str, u64)>) -> Vec<(&'static str, u64)> {
    let mut rows: Vec<(&'static str, u64)> = rows.collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    rows.truncate(TOP_ROWS);
    rows
}

/// `MANYTALK_LOCAL_REPORT` (ADR-037; slice WS-Y3): when the variable names a file (or `1` or
/// `stderr`), the local space's counters of every heap the command dropped, summed, as one line
/// `local: <label>: key=value …` as the command returns; nothing when it is unset or no heap
/// engaged the space. A heap still alive is read as it stands: its live handles' tallies not yet
/// added (each worker's allocations since its last slow point, `LocalTally`) are not in it — a
/// dropped handle adds its own.
pub fn report_from_env(label: &str) {
    use std::io::Write as _;
    let Some(target) = std::env::var_os("MANYTALK_LOCAL_REPORT") else {
        return;
    };
    let mut totals = lock(&TOTALS).clone();
    for heap in lock(&LIVE).iter().filter_map(std::sync::Weak::upgrade) {
        let mine = heap.local_counters();
        totals.engaged = true;
        totals.budget_words = mine.budget_words;
        totals.add(&mine);
    }
    let mut text = format!("local: {label}:");
    for (key, value) in totals.pairs() {
        text.push_str(&format!(" {key}={value}"));
    }
    // Not among `localSpace`'s keys, whose record keeps its layout (slices WS-Y3b, WS-Y4).
    text.push_str(&format!(" ceiling_refusals={}", totals.ceiling_refusals));
    text.push_str(&format!(" compactions={}", totals.compactions));
    text.push_str(&format!(
        " slow_paths={} freeze_empty={} end_frozen={} end_debited={} orphans_adopted={} \
         orphan_words_adopted={}",
        SLOW_PATHS.load(Ordering::Relaxed),
        FREEZES_EMPTY.load(Ordering::Relaxed),
        END_FROZEN.load(Ordering::Relaxed),
        END_DEBITED.load(Ordering::Relaxed),
        ORPHANS_ADOPTED.load(Ordering::Relaxed),
        ORPHAN_WORDS_ADOPTED.load(Ordering::Relaxed)
    ));
    let mut tags: Vec<(u32, u64)> = lock(&TAG_CLASSES)
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
        .unwrap_or_default();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (class, words) in tags.into_iter().take(8) {
        text.push_str(&format!(" tag_class_{class}={words}"));
    }
    let mut by: Vec<(&str, u64)> = lock(&FREEZES_BY)
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
        .unwrap_or_default();
    by.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (what, n) in by.into_iter().take(24) {
        text.push_str(&format!(" freeze_by_{what}={n}"));
    }
    let mut empty: Vec<(&str, u64)> = lock(&FREEZES_EMPTY_BY)
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
        .unwrap_or_default();
    empty.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (what, n) in empty.into_iter().take(8) {
        text.push_str(&format!(" freeze_empty_by_{what}={n}"));
    }
    let mut native: Vec<(&str, u64)> = lock(&NATIVE_BY)
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
        .unwrap_or_default();
    native.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (what, n) in native {
        text.push_str(&format!(" native_by_{what}={n}"));
    }
    text.push('\n');
    let target = target.to_string_lossy();
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target.as_ref())
    {
        let _ = file.write_all(text.as_bytes());
    } else {
        eprintln!("local: cannot append to {target}");
    }
}

impl LocalStats {
    fn add(cell: &AtomicU64, n: u64) {
        cell.fetch_add(n, Ordering::Relaxed);
    }

    fn snapshot(&self) -> LocalCounters {
        let g = |c: &AtomicU64| c.load(Ordering::Relaxed);
        LocalCounters {
            engaged: false,
            budget_words: 0,
            objects: g(&self.objects),
            words: g(&self.words),
            collections: g(&self.collections),
            collection_ns: g(&self.collection_ns),
            max_collection_ns: g(&self.max_collection_ns),
            marked_words: g(&self.marked_words),
            walks: g(&self.walks),
            escaped_objects: g(&self.escaped_objects),
            escaped_words: g(&self.escaped_words),
            largest_walk: g(&self.largest_walk),
            crossings: g(&self.crossings),
            freezes: std::array::from_fn(|k| g(&self.freezes[k])),
            frozen_words: g(&self.frozen_words),
            chunks_carved: g(&self.chunks_carved),
            chunk_words_carved: g(&self.chunk_words_carved),
            ceiling_refusals: g(&self.ceiling_refusals),
            chunks_reused: g(&self.chunks_reused),
            domains: g(&self.domains),
            domains_ended: g(&self.domains_ended),
            stops: g(&self.stops),
            stop_chunk_words: g(&self.stop_chunk_words),
            space_full: g(&self.space_full),
            foreign: g(&self.foreign),
            violations: g(&self.violations),
            carved_words: 0,
            stop_words: g(&self.stop_words),
            compactions: g(&self.compactions),
            slow_collections: g(&self.slow_collections),
            frames_read: g(&self.frames_read),
            live_bound_words: 0,
            footprint_bound_words: 0,
            size_cut_words: 0,
            frozen_pending_words: g(&self.frozen_pending),
            pool_words: 0,
            global_words: std::array::from_fn(|k| g(&self.global[k])),
            top_rows: top_of(lock(&self.freezes_by).iter().map(|(k, v)| (*k, *v))),
        }
    }
}

/// The registry's shards: a domain's record is found by its pid, under its shard's lock alone.
const SHARDS: usize = 64;

/// The domain numbers in use and free (an ended domain's number is free at once: no owner entry
/// names it any more).
#[derive(Default)]
struct Ids {
    next: u32,
    free: Vec<u32>,
    /// A number's pid, for the slow path that finds a value of a parked domain.
    pid: KeyMap<u32, u64>,
}

/// The pool of free chunks (start, end), and the lock every carve of space 3 takes.
#[derive(Default)]
struct Pool {
    free: Vec<(usize, usize)>,
    /// The chunks of ended domains that hold escaped objects (C.4 as amended by slice WS-Y3b):
    /// global in place (F) until a domain adopts one.
    orphans: Vec<Orphan>,
}

/// An ended domain's chunk that holds escaped objects (C.4 as amended by slice WS-Y3b).
#[derive(Default)]
struct Orphan {
    /// Its words, `(start, end)`.
    chunk: Run,
    /// The words of its lines no escaped object pins.
    free: usize,
    /// Its escaped objects' ranges, kept under the checking setting (`MANYTALK_LOCAL_VERIFY`):
    /// H's scan reads them while it is an orphan, its adopter's checks once adopted (the review
    /// of WS-Y3b's delta, its item 1).
    escaped: Vec<Run>,
}

/// An orphan as its adopter takes it ([`SharedHeap::local_adopt`]).
struct Adopted {
    chunk: Run,
    /// Its free line runs, the adopter's holes.
    holes: Vec<Run>,
    /// Its escaped objects' ranges (under the checking setting).
    escaped: Vec<Run>,
    /// Its pinned words.
    pinned: usize,
}

/// Space 3's side and its tables (A.4), boxed in the [`SharedHeap`]: empty, reserving nothing,
/// in a heap without `--low-latency`.
pub(crate) struct LocalSpace {
    pub(crate) config: LocalConfig,
    /// The owner table: a word a granule.
    owner: Space,
    /// The escaped and the mark bitmap: a bit per two words.
    escaped: Space,
    mark: Space,
    /// The pinned-line bitmap: a bit a line.
    pins: Space,
    pool: Mutex<Pool>,
    registry: Vec<Mutex<KeyMap<u64, Box<Dom>>>>,
    ids: Mutex<Ids>,
    /// The global stops that took the space: a domain's record and a worker's frame belong to one.
    epoch: AtomicU64,
    /// Every recycling of space 3's words so far — a local collection's holes, a domain's chunks
    /// pooled, a stop — so that a cache keyed by an address compares it at lookup (the worker's
    /// String positions, WS-K54; the brief's item 9).
    recycles: AtomicU64,
    /// The dead words of the chunks domains' ends froze since the last global stop (slice
    /// WS-Y3b): the stop takes them, so they count against the threshold only past
    /// [`FROZEN_ALLOWANCE_BUDGETS`] budgets.
    frozen_dead: AtomicUsize,
    /// The words debited from the threshold since the last stop (escapes, whole freezes, the
    /// orphans past their allowance): global words the idle trigger reads as allocated (ADR-032
    /// E.10; slice WS-Y3b).
    debited: AtomicUsize,
    /// The words that H's scan read when a stop had just emptied the space, at least
    /// [`SCAN_BASE_WORDS`], and those that it has read beyond them since: 0 after a stop
    /// ([`SharedHeap::note_scan`]).
    scan_base: AtomicUsize,
    scan_beyond: AtomicUsize,
    /// Per live domain, by its process's pid, its chunk words and its freezes so far, published at
    /// its slow paths — a refill, a collection, a freeze — for the Processes view (slice
    /// WS-Y4): a domain attached on another worker is out of the registry while it runs.
    published: Mutex<KeyMap<u64, (u64, u64)>>,
    pub(crate) stats: LocalStats,
}

/// The budgets of dead words in frozen chunks the domains' ends may leave between two global
/// stops before they count against the threshold (slice WS-Y3b; ADR-037's notes of WS-Y3, the
/// domain's end): below it the next stop credits them, above it they count as before, so that
/// space 3's committed words stay bounded between stops.
pub const FROZEN_ALLOWANCE_BUDGETS: usize = 16;

/// What a stop costs in H's scans of the world that it leaves (the checking setting): once the scans
/// since the last one have read this many times that much beyond it, the checks ask for a stop
/// ([`Heap::local_scan_wants_stop`]).
const SCAN_STOP_AFTER: usize = 16;

/// The least that a world counts for in that rule, so that a small heap isn't stopped for little.
const SCAN_BASE_WORDS: usize = 1 << 16;

/// A side table's words for space 3 reserving `words` words, one word per `ratio` of them.
fn side_words(words: usize, ratio: usize) -> usize {
    words.div_ceil(ratio).max(1)
}

impl LocalSpace {
    /// The side of a heap without the switch: nothing reserved.
    pub(crate) fn none() -> LocalSpace {
        LocalSpace::with_tables(LocalConfig::default(), 0).expect("an empty space reserves nothing")
    }

    /// Space 3's tables for a space of `reserve` words, `None` when the system refuses them.
    pub(crate) fn with_tables(config: LocalConfig, reserve: usize) -> Option<LocalSpace> {
        // The tables' bases name no object: they are side tables, never referenced.
        let table = |base: u64, words: usize| {
            if reserve == 0 {
                Some(Space::over(base, Vec::new()))
            } else {
                Space::try_new(base, words)
            }
        };
        Some(LocalSpace {
            config,
            owner: table(8, side_words(reserve, GRANULE_WORDS))?,
            escaped: table(8, side_words(reserve, 128))?,
            mark: table(8, side_words(reserve, 128))?,
            pins: table(8, side_words(reserve, LINE_WORDS * 64))?,
            pool: Mutex::new(Pool::default()),
            registry: (0..SHARDS).map(|_| Mutex::new(KeyMap::default())).collect(),
            ids: Mutex::new(Ids {
                next: 1,
                ..Ids::default()
            }),
            epoch: AtomicU64::new(0),
            recycles: AtomicU64::new(0),
            frozen_dead: AtomicUsize::new(0),
            debited: AtomicUsize::new(0),
            scan_base: AtomicUsize::new(0),
            scan_beyond: AtomicUsize::new(0),
            published: Mutex::new(KeyMap::default()),
            stats: LocalStats::default(),
        })
    }

    /// The words space 3 reserves for `config` (build notes 1): [`DOMAINS_RESERVED`] domains at
    /// the footprint bound, at least eight budgets each, within a stride.
    pub(crate) fn reserve_words(config: &LocalConfig) -> usize {
        let budgets = config.footprint_budgets.max(FOOTPRINT_BUDGETS);
        config
            .budget_words
            .saturating_mul(budgets)
            .saturating_mul(DOMAINS_RESERVED)
            .min((SPACE_STRIDE / 8) as usize / 2)
    }

    #[inline]
    fn shard(&self, pid: u64) -> &Mutex<KeyMap<u64, Box<Dom>>> {
        &self.registry[(pid as usize) % SHARDS]
    }

    /// The owner entry of word `w` of space 3.
    #[inline(always)]
    fn owner_of(&self, w: usize) -> u64 {
        self.owner.load(w >> GRANULE_SHIFT)
    }

    fn set_owner(&self, start: usize, end: usize, entry: u64) {
        for g in (start >> GRANULE_SHIFT)..(end >> GRANULE_SHIFT) {
            self.owner.store(g, entry);
        }
    }

    #[inline]
    fn bit(table: &Space, bit: usize) -> bool {
        table.load(bit / 64) >> (bit % 64) & 1 == 1
    }

    #[inline]
    fn set_bit(table: &Space, bit: usize) {
        table.words[bit / 64].fetch_or(1 << (bit % 64), Ordering::Relaxed);
    }

    #[inline]
    fn clear_bit(table: &Space, bit: usize) {
        table.words[bit / 64].fetch_and(!(1 << (bit % 64)), Ordering::Relaxed);
    }

    /// Whether the object at word `w` of space 3 escaped.
    #[inline]
    fn escaped_at(&self, w: usize) -> bool {
        Self::bit(&self.escaped, w / 2)
    }

    /// The pinned lines of chunk `s..e` (granule-aligned, so its lines fill whole words of the
    /// bitmap): a population count a bitmap word (slice WS-Y7; a test a line before — 256 of
    /// them for a granule's chunk at every domain's end, an actor's turn's).
    fn pinned_lines(&self, s: usize, e: usize) -> usize {
        debug_assert!(s.is_multiple_of(LINE_WORDS * 64) && e.is_multiple_of(LINE_WORDS * 64));
        (s / LINE_WORDS / 64..e / LINE_WORDS / 64)
            .map(|w| self.pins.load(w).count_ones() as usize)
            .sum()
    }

    /// Pins the lines of `w..w + n`.
    fn pin(&self, w: usize, n: usize) {
        for line in w / LINE_WORDS..=(w + n.max(1) - 1) / LINE_WORDS {
            Self::set_bit(&self.pins, line);
        }
    }

    /// The side tables carved to cover space 3's words below `end` (A.4: carved in step with the
    /// space, so that on Windows' reservation arm each commits as the space does). `false` when
    /// the system refuses a commit.
    fn cover(&self, end: usize) -> bool {
        [
            (&self.owner, side_words(end, GRANULE_WORDS)),
            (&self.escaped, side_words(end, 128)),
            (&self.mark, side_words(end, 128)),
            (&self.pins, side_words(end, LINE_WORDS * 64)),
        ]
        .into_iter()
        .all(|(table, need)| {
            // Carved to `need` exactly: on Windows' reservation arm nothing is committed ahead
            // of the space's own carve (the review RV-Y3's F1: 16 MiB per table at the first
            // chunk otherwise, outside the ceiling).
            let top = table.top();
            need <= top || table.acquire(need - top, need).is_some()
        })
    }
}

/// One allocation domain's record (A.1; H): its chunks, its holes after its last local
/// collection, its allocation frame while parked, its counts and the walk's stack, reserved once.
pub(crate) struct Dom {
    id: u32,
    pid: u64,
    /// The global stops it belongs to ([`LocalSpace::epoch`]): a stale record has no chunks.
    epoch: u64,
    /// Its chunks, `(start, end)` word indices of space 3.
    chunks: Vec<(usize, usize)>,
    /// Free line runs after its last local collection, in chunk order; `hole` the next to take.
    holes: Vec<(usize, usize)>,
    hole: usize,
    /// The allocation frame saved at its detach.
    top: usize,
    end: usize,
    since: usize,
    next_chunk_words: usize,
    /// Its own escaped words in its chunks (counted in the heap rule at the escape).
    escaped_words: usize,
    /// The pinned words of the orphans it adopted, counted in the heap rule at their escapes in
    /// the ended domains: a whole freeze does not count them again.
    adopted_pinned: usize,
    /// No plain local object allocated since its last freeze by marking or global stop (D.3; the
    /// prototype's flag kept across attaches).
    quiet: bool,
    /// Allocations since its last stress collection.
    stress: u32,
    /// A local collection's marked objects, `(word, words)`.
    marked: Vec<(usize, usize)>,
    /// The escaped objects' ranges, kept under the checking setting for the hole check.
    escaped_ranges: Vec<(usize, usize)>,
    /// Its local collections so far.
    collections: u64,
    /// The stack's mark ([`StackMark`]; RV-Y3's hazard 7, slice WS-Y4): the process's frame
    /// generation at the domain's last collection that left no plain local object reachable, and
    /// the lowest frame written since below the frames that mark keeps.
    mark: StackMark,
    /// Its freezes so far, by marking and whole (the Processes view's; slice WS-Y4).
    freezes: u64,
}

/// **The process stack's low-water mark** for a local collection's roots (D.2; RV-Y3's hazard 7,
/// slice WS-Y4): a domain's freeze by marking — and a live bound's escape, a whole freeze —
/// leaves no plain local object reachable from its process; the frames that existed then and were
/// not returned to since — every frame below the topmost one whose generation is at most
/// [`generation`](Self::generation), the process's frame generation counter at that collection —
/// were not written since, so they name no plain local object allocated after it, and the next
/// collection reads its roots from that topmost frame up. A primitive that writes a frame below the
/// top — `Context >> sender` materialising the sender's `Context` — lowers the mark to it
/// ([`frame`](Self::frame); `Heap::local_frame_written`). Under the checking setting the frames
/// below are read too and a plain local object found there is a violation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackMark {
    /// The frame generation counter at the last collection that left nothing plain reachable; 0
    /// for none (every frame is read).
    pub generation: u64,
    /// The lowest frame index written since by a primitive, `usize::MAX` for none.
    pub frame: usize,
}

impl StackMark {
    /// No mark: every frame is read.
    pub const NONE: StackMark = StackMark {
        generation: 0,
        frame: usize::MAX,
    };
}

impl Dom {
    fn new(id: u32, pid: u64, epoch: u64) -> Dom {
        Dom {
            id,
            pid,
            epoch,
            chunks: Vec::new(),
            holes: Vec::new(),
            hole: 0,
            top: 0,
            end: 0,
            since: 0,
            next_chunk_words: GRANULE_WORDS,
            escaped_words: 0,
            adopted_pinned: 0,
            quiet: true,
            stress: 0,
            marked: Vec::new(),
            escaped_ranges: Vec::new(),
            collections: 0,
            mark: StackMark::NONE,
            freezes: 0,
        }
    }

    /// A record taken again for process `pid`'s new domain `id` (slice WS-Y7: the thread's spare
    /// record, [`Slot::spare`]): [`Dom::new`]'s state, its vectors' room kept up to a bound.
    fn recycle(&mut self, id: u32, pid: u64, epoch: u64) {
        /// The room a spare record's vectors keep (entries), so that a thread's spare holds
        /// little past a large domain's end.
        const KEPT: usize = 256;
        let keep = |v: &mut Vec<(usize, usize)>| {
            v.clear();
            if v.capacity() > KEPT {
                v.shrink_to(KEPT);
            }
            std::mem::take(v)
        };
        let (chunks, holes, marked, escaped_ranges) = (
            keep(&mut self.chunks),
            keep(&mut self.holes),
            keep(&mut self.marked),
            keep(&mut self.escaped_ranges),
        );
        *self = Dom {
            chunks,
            holes,
            marked,
            escaped_ranges,
            ..Dom::new(id, pid, epoch)
        };
    }

    /// The chunks are gone (a global stop took them).
    fn reset(&mut self, epoch: u64) {
        self.epoch = epoch;
        self.chunks.clear();
        self.drop_chunks();
        self.quiet = true;
    }

    /// Forgets the chunks' allocation state (a stop or a whole freeze took them).
    fn drop_chunks(&mut self) {
        self.chunks.clear();
        self.holes.clear();
        self.hole = 0;
        self.top = 0;
        self.end = 0;
        self.since = 0;
        self.next_chunk_words = GRANULE_WORDS;
        self.escaped_words = 0;
        self.adopted_pinned = 0;
        self.escaped_ranges.clear();
    }

    fn chunk_words(&self) -> usize {
        self.chunks.iter().map(|&(s, e)| e - s).sum()
    }
}

/// A worker thread's slot (H): the record of the domain it runs and its allocation frame, in
/// cells, so that the shared heap's paths — the store's slow path, a crossing's escape — find the
/// domain the thread runs without the worker's handle.
struct Slot {
    serial: Cell<u64>,
    attached: Cell<bool>,
    /// Inside a `Freeze` row or a native step (B.2): the route allocates global while it runs.
    blocked: Cell<u32>,
    top: Cell<usize>,
    end: Cell<usize>,
    since: Cell<usize>,
    epoch: Cell<u64>,
    /// **The fast frame** (slice WS-Y7; B.1, D.1): the pid of the process whose requests
    /// [`Heap::alloc_local_fast`] may bump into the frame, [`NO_FAST`] for none — set by
    /// [`Heap::alloc_local`] once it placed an object with the domain attached, not blocked and
    /// not quiet, and no stress setting; cleared by everything that changes the frame, the
    /// domain's record or the stretch (an attach, a detach, a block, a local collection, a
    /// freeze, a domain's end, a frame reset), so that a fast allocation finds B.1's slot
    /// conditions as the slow path last found them.
    fast_pid: Cell<u64>,
    /// The bump pointer at which the attached domain's words since its last local collection
    /// reach the budget (D.1's due point, `since` and `top` advancing together within a frame):
    /// a fast allocation starts below it, so that every local collection falls where the slow
    /// path's `local_due` puts it — the reference executor's exact counts (H).
    fast_due: Cell<usize>,
    dom: RefCell<Option<Box<Dom>>>,
    /// An ended domain's record kept for the thread's next new domain (slice WS-Y7, ADR-037's
    /// notes of the slice, item 3: an actor's turn begins and ends a domain, whose record and
    /// vectors were allocated and freed each time).
    spare: RefCell<Option<Box<Dom>>>,
}

/// [`Slot::fast_pid`]'s value for no fast frame.
const NO_FAST: u64 = u64::MAX;

impl Slot {
    /// The allocation frame emptied (a collection, a freeze, a stop took it), the fast frame
    /// with it.
    #[inline]
    fn reset_frame(&self) {
        self.top.set(0);
        self.end.set(0);
        self.since.set(0);
        self.fast_pid.set(NO_FAST);
    }
}

thread_local! {
    static SLOT: Slot = const {
        Slot {
            serial: Cell::new(0),
            attached: Cell::new(false),
            blocked: Cell::new(0),
            top: Cell::new(0),
            end: Cell::new(0),
            since: Cell::new(0),
            epoch: Cell::new(0),
            fast_pid: Cell::new(NO_FAST),
            fast_due: Cell::new(0),
            dom: RefCell::new(None),
            spare: RefCell::new(None),
        }
    };
}

/// What the local route's allocation answers when it cannot place an object locally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalRefused {
    /// No domain attached on this worker, or the request too large: the global path.
    Global,
    /// Space 3 has no chunk left: a global stop empties it (build notes 1).
    Full,
}

fn ns(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// What a local collection leaves of a domain's chunks (`SharedHeap::line_map`).
#[derive(Default)]
struct LineMap {
    /// The chunks that hold a survivor or a pinned line, and the free line runs in them.
    kept: Vec<Run>,
    holes: Vec<Run>,
    /// The chunks that are free whole.
    freed: Vec<Run>,
}

/// The free line runs of chunk `(start, end)` where `used` (a bit a line, from the chunk's first
/// line) is clear, appended to `holes`.
fn holes_from_bits(start: usize, end: usize, used: &[u64], holes: &mut Vec<(usize, usize)>) {
    let lines = (end - start) / LINE_WORDS;
    let mut l = 0;
    while l < lines {
        let word = used[l / 64];
        if l % 64 == 0 && word == u64::MAX {
            l += 64;
            continue;
        }
        if word >> (l % 64) & 1 == 1 {
            l += 1;
            continue;
        }
        let s = l;
        while l < lines && used[l / 64] >> (l % 64) & 1 == 0 {
            l += 1;
        }
        holes.push((start + s * LINE_WORDS, start + l * LINE_WORDS));
    }
}

/// Appends the range `(w, n)`, joined to the last when they touch.
fn push_range(list: &mut Vec<(usize, usize)>, w: usize, n: usize) {
    if let Some(last) = list.last_mut()
        && last.0 + last.1 == w
    {
        last.1 += n;
        return;
    }
    list.push((w, n));
}

impl SharedHeap {
    /// Whether the session engaged the local space (`--low-latency`; ADR-037 F.3, D193 (4)):
    /// [`HeapConfig::low_latency`](crate::HeapConfig::low_latency), fixed when the heap was made.
    /// The test of [`ByFlag`]'s stores and of `run_for`'s choice of the on twin.
    #[inline(always)]
    pub fn low_latency(&self) -> bool {
        self.config.low_latency
    }

    /// Space 3.
    #[inline(always)]
    fn space3(&self) -> &Space {
        &self.spaces[LOCAL_SPACE]
    }

    /// The owner table's first word's address, which compiled code's predicate (ii) reads (C.3;
    /// `JitView::local_owner`).
    pub(crate) fn local_owner_address(&self) -> usize {
        let words: &[std::sync::atomic::AtomicU64] = &self.local.owner.words;
        words.as_ptr() as usize
    }

    /// The escaped bitmap's first word's address, which compiled code's predicate (ii) reads for a
    /// holder in an LX granule of the running domain (C.3; slice WS-Y4: `JitView::local_escaped`).
    pub(crate) fn local_escaped_address(&self) -> usize {
        let words: &[std::sync::atomic::AtomicU64] = &self.local.escaped.words;
        words.as_ptr() as usize
    }

    /// Space 3, for the copy that takes it (E.3 (a)).
    #[inline]
    pub(crate) fn local_space(&self) -> &Space {
        self.space3()
    }

    /// The store site's post-write half in form `F` (ADR-037 C.3; the module's documentation): the
    /// store of `value` into `holder` by a worker running `domain`, before the physical store.
    #[inline(always)]
    pub(crate) fn local_half<F: StoreForm>(&self, holder: Oop, value: Oop, domain: DomainId) {
        // RV-Y2's condition (d) (slice WS-Y3; the test build `heap-verify` alone): with the switch
        // on, an `Unengaged` store — `InAttempt`'s, the other modes' without a twin, C.5's omitted
        // ones — never stores a plain local object, which no attempt's process holds (D.3).
        #[cfg(feature = "heap-verify")]
        if matches!(F::LOCAL, LocalForm::Off) && self.config.low_latency {
            self.verify_unengaged(holder, value);
        }
        let engaged = match F::LOCAL {
            LocalForm::Off => false,
            LocalForm::On => true,
            LocalForm::Flag => self.config.low_latency,
        };
        // C.3 (i): the value's bits outside space 3 → done.
        if engaged && self.in_local_space(value) {
            // C.3 (ii), the on twin's: the holder a plain object of the running domain — its
            // granule's entry the domain's L; or, since slice WS-Y4, the domain's LX (an escaped
            // object or an adopted orphan's in the granule) with the holder's escaped bit clear.
            if matches!(F::LOCAL, LocalForm::On)
                && domain != DomainId::NONE
                && self.in_local_space(holder)
            {
                let entry = self.local_owner_of(holder);
                let own = u64::from(domain.get());
                if entry == own
                    || (entry == own | OWNER_LX && !self.local.escaped_at(self.local_index(holder)))
                {
                    return;
                }
            }
            self.local_store_slow(holder, value, domain);
        }
    }

    /// RV-Y2's condition (d) (the test build `heap-verify`): an `Unengaged` store's value with the
    /// switch on is no plain local object; a fault otherwise.
    #[cfg(feature = "heap-verify")]
    #[cold]
    #[inline(never)]
    fn verify_unengaged(&self, holder: Oop, value: Oop) {
        if self.is_plain_local(value) {
            mt_core::no_alloc::disarm();
            panic!(
                "heap-verify (ADR-037 F.3, RV-Y2's condition (d)): an Unengaged store of the plain \
                 local object {value:?} into {holder:?} with --low-latency on"
            );
        }
    }

    /// C.3 (i): whether `value`'s bits lie in space 3's stride, `base + 3·SPACE_STRIDE` and the
    /// stride above it — one subtraction, a shift and a compare; an immediate may answer `true`.
    #[inline(always)]
    pub(crate) fn in_local_space(&self, value: Oop) -> bool {
        value.raw().wrapping_sub(self.spaces[0].base) >> SPACE_SHIFT == LOCAL_SPACE as u64
    }

    /// The word index of `oop`, a reference into space 3's stride.
    #[inline(always)]
    fn local_index(&self, oop: Oop) -> usize {
        ((oop.raw() - self.spaces[0].base) & (SPACE_STRIDE - 1)) as usize >> 3
    }

    /// The owner entry of `oop`'s granule, `oop` a reference into space 3's stride below its top.
    #[inline(always)]
    fn local_owner_of(&self, oop: Oop) -> u64 {
        let w = self.local_index(oop);
        if w >= self.space3().top() {
            return OWNER_FROZEN;
        }
        self.local.owner_of(w)
    }

    /// Whether `oop` is a **plain local object** (C.1): a reference into a chunk of space 3 a
    /// domain holds (L or LX), its escaped bit clear. What I1 forbids a global holder to name.
    pub fn is_plain_local(&self, oop: Oop) -> bool {
        if !oop.is_reference() || !self.in_local_space(oop) {
            return false;
        }
        let w = self.local_index(oop);
        if w >= self.space3().top() {
            return false;
        }
        let entry = self.local.owner_of(w);
        entry & OWNER_FROZEN == 0 && entry & OWNER_DOMAIN != 0 && !self.local.escaped_at(w)
    }

    /// The domain whose plain local object `oop` is, if it is one.
    fn plain_local_domain(&self, oop: Oop) -> Option<u32> {
        if !self.is_plain_local(oop) {
            return None;
        }
        Some((self.local.owner_of(self.local_index(oop)) & OWNER_DOMAIN) as u32)
    }

    /// The out-of-line path (ADR-037 C.3; ADR-033 B.4's may-nots: it allocates nothing, reaches no
    /// safepoint, takes no lock a collection's leader holds, calls no Smalltalk and does not
    /// unwind): the value escaped or global → done; the holder a plain object of the value's
    /// domain → done; else the walk, which escapes the value's closure in place (C.2).
    #[cold]
    #[inline(never)]
    fn local_store_slow(&self, holder: Oop, value: Oop, domain: DomainId) {
        SLOW_PATHS.fetch_add(1, Ordering::Relaxed);
        let _ = domain;
        let Some(d) = self.plain_local_domain(value) else {
            return;
        };
        if self.plain_local_domain(holder) == Some(d) {
            return;
        }
        self.escape_walk(d, value);
    }

    /// Escapes `value`'s closure if it is a plain local object (C.4: a crossing of the boundary
    /// engine, an ID, a settlement's remains, a record's oops): one test of the switch, then the
    /// walk out of line.
    #[inline]
    pub fn local_escape(&self, value: Oop) {
        if self.config.low_latency && self.in_local_space(value) {
            self.local_escape_slow(value);
        }
    }

    #[cold]
    #[inline(never)]
    fn local_escape_slow(&self, value: Oop) {
        if let Some(d) = self.plain_local_domain(value) {
            LocalStats::add(&self.local.stats.crossings, 1);
            self.escape_walk(d, value);
        }
    }

    /// The walk for domain `d` (C.2): with the record this thread runs, or a parked one's from the
    /// registry; a domain another thread runs is counted (`foreign`) — I1 says no other thread
    /// reaches its plain objects.
    fn escape_walk(&self, d: u32, value: Oop) {
        let serial = self.serial;
        let walked = SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return false;
            }
            let mut dom = slot.dom.borrow_mut();
            match dom.as_deref_mut() {
                Some(dom) if dom.id == d => {
                    if self.walk(dom, value) {
                        // A whole freeze inside the walk: the worker's frame goes with the chunks.
                        slot.reset_frame();
                    }
                    true
                }
                _ => false,
            }
        });
        if walked {
            return;
        }
        let pid = lock(&self.local.ids).pid.get(&d).copied();
        let Some(pid) = pid else {
            LocalStats::add(&self.local.stats.foreign, 1);
            return;
        };
        let mut shard = lock(self.local.shard(pid));
        match shard.get_mut(&pid) {
            Some(dom) if dom.id == d => {
                self.walk(dom, value);
            }
            _ => LocalStats::add(&self.local.stats.foreign, 1),
        }
    }

    /// The walk over `dom`'s plain objects from `value`: each escaped in place — its bit, its
    /// header's granule LX, its lines pinned —, its slots followed (weak slots too: their referents
    /// escape). Answers whether the stack overflowed into a whole freeze.
    fn walk(&self, dom: &mut Dom, value: Oop) -> bool {
        if dom.epoch != self.local.epoch.load(Ordering::Acquire) {
            return false;
        }
        let local = &self.local;
        if !mt_core::no_alloc::is_active() {
            reserve_walk_stack();
        }
        let (objects, words, overflow) = WALK.with(|stack| match stack.try_borrow_mut() {
            Ok(mut stack) if stack.capacity() > 0 => self.walk_with(dom, value, &mut stack),
            _ => (0, 0, true),
        });
        // The escape's bits before the store that publishes the reference (ADR-037's amendment of
        // ADR-015).
        std::sync::atomic::fence(Ordering::Release);
        // Build notes 3: escaped words count in the heap rule at the escape.
        self.local_debit(words);
        let stats = &local.stats;
        LocalStats::add(&stats.walks, 1);
        LocalStats::add(&stats.escaped_objects, objects);
        LocalStats::add(&stats.escaped_words, words as u64);
        stats
            .largest_walk
            .fetch_max(words as u64, Ordering::Relaxed);
        if overflow {
            self.freeze_whole(dom, FreezeCause::Overflow);
        }
        overflow
    }

    /// The walk's loop on this thread's stack: the objects and words it escaped, and whether the
    /// stack overflowed.
    fn walk_with(&self, dom: &mut Dom, value: Oop, stack: &mut Vec<Oop>) -> (u64, usize, bool) {
        let space = self.space3();
        let top = space.top();
        let local = &self.local;
        stack.clear();
        stack.push(value);
        let (mut objects, mut words) = (0u64, 0usize);
        let mut overflow = false;
        while let Some(o) = stack.pop() {
            if !o.is_reference() || !self.in_local_space(o) {
                continue;
            }
            let w = self.local_index(o);
            if w >= top {
                continue;
            }
            let entry = local.owner_of(w);
            if entry & OWNER_FROZEN != 0 || (entry & OWNER_DOMAIN) as u32 != dom.id {
                continue;
            }
            if local.escaped_at(w) {
                continue;
            }
            let Some(shape) = space.shape_at(w) else {
                continue;
            };
            let n = shape.total_words();
            LocalSpace::set_bit(&local.escaped, w / 2);
            local.owner.words[w >> GRANULE_SHIFT].fetch_or(OWNER_LX, Ordering::Relaxed);
            local.pin(w, n);
            dom.escaped_words += n;
            if local.config.verify {
                push_range(&mut dom.escaped_ranges, w, n);
            }
            objects += 1;
            words += n;
            if shape.format.holds_oops() {
                let b = w + shape.body_offset;
                for k in 0..shape.len {
                    let s = Oop::from_raw(space.load(b + k));
                    if !s.is_reference() || !self.in_local_space(s) {
                        continue;
                    }
                    if stack.len() == stack.capacity() {
                        overflow = true;
                        break;
                    }
                    stack.push(s);
                }
            }
            if overflow {
                break;
            }
        }
        (objects, words, overflow)
    }

    /// Words of space 3 that became global (an escape, a freeze) count in the global heap's
    /// budget: the threshold comes down by them, so that the next global stop comes as much
    /// nearer (build notes 3).
    fn local_debit(&self, words: usize) {
        if words == 0 {
            return;
        }
        self.local.debited.fetch_add(words, Ordering::Relaxed);
        let _ = self
            .threshold
            .try_update(Ordering::AcqRel, Ordering::Acquire, |t| {
                Some(t.saturating_sub(words))
            });
    }

    /// Freezes `dom` whole (D.3): its chunks F, global in place, their words not yet counted
    /// counted; the domain goes on in a fresh chunk.
    fn freeze_whole(&self, dom: &mut Dom, cause: FreezeCause) {
        let words = dom.chunk_words();
        for &(s, e) in &dom.chunks {
            self.local.set_owner(s, e, OWNER_FROZEN);
        }
        self.local_debit(
            words
                .saturating_sub(dom.escaped_words)
                .saturating_sub(dom.adopted_pinned),
        );
        let stats = &self.local.stats;
        LocalStats::add(&stats.freezes[cause as usize], 1);
        LocalStats::add(&stats.frozen_words, words as u64);
        LocalStats::add(&stats.frozen_pending, words as u64);
        dom.drop_chunks();
        dom.quiet = true;
        dom.freezes += 1;
        self.local_publish(dom);
    }

    /// Publishes `dom`'s chunk words and freezes for the Processes view (slice WS-Y4; a slow
    /// path's).
    fn local_publish(&self, dom: &Dom) {
        lock(&self.local.published).insert(dom.pid, (dom.chunk_words() as u64, dom.freezes));
    }

    /// Process `pid`'s domain's chunk words and freezes as last published (the Processes view's
    /// columns; slice WS-Y4): `None` without the switch or without a domain.
    pub fn local_process_counts(&self, pid: u64) -> Option<(u64, u64)> {
        if !self.config.low_latency {
            return None;
        }
        lock(&self.local.published).get(&pid).copied()
    }

    /// Freezes process `pid`'s domain whole where it is parked (C.4: reflection across processes;
    /// the reader's view of another process's objects): nothing if it runs on a worker now or has
    /// no domain.
    pub fn local_freeze_parked(&self, pid: u64) {
        if !self.config.low_latency {
            return;
        }
        let mut shard = lock(self.local.shard(pid));
        if let Some(dom) = shard.get_mut(&pid)
            && dom.epoch == self.local.epoch.load(Ordering::Acquire)
            && !dom.chunks.is_empty()
        {
            self.freeze_whole(dom, FreezeCause::Reflection);
        }
    }

    /// The leader, inside a global stop after its copy took space 3 (E.3 (a)): the space, its
    /// tables and the pool emptied; every domain's record and every worker's frame stale from now
    /// on (the stop's count).
    pub(crate) fn local_after_stop(&self) {
        if !self.config.low_latency {
            return;
        }
        let local = &self.local;
        let space = self.space3();
        let top = space.top();
        for (table, used) in [
            (&local.owner, side_words(top, GRANULE_WORDS)),
            (&local.escaped, side_words(top, 128)),
            (&local.mark, side_words(top, 128)),
            (&local.pins, side_words(top, LINE_WORDS * 64)),
        ] {
            for i in 0..used.min(table.top()) {
                table.store(i, 0);
            }
            table.reset();
        }
        space.reset();
        {
            let mut pool = lock(&local.pool);
            pool.free.clear();
            pool.orphans.clear();
        }
        local.epoch.fetch_add(1, Ordering::AcqRel);
        local.recycles.fetch_add(1, Ordering::Release);
        local.frozen_dead.store(0, Ordering::Release);
        local.debited.store(0, Ordering::Release);
        local.scan_base.store(0, Ordering::Release);
        local.scan_beyond.store(0, Ordering::Release);
        local.stats.frozen_pending.store(0, Ordering::Relaxed);
        for counts in lock(&local.published).values_mut() {
            counts.0 = 0;
        }
        LocalStats::add(&local.stats.stops, 1);
        LocalStats::add(&local.stats.stop_chunk_words, top as u64);
    }

    /// The local space's counters (ADR-037; `RuntimeDiagnostics localSpace`).
    pub fn local_counters(&self) -> LocalCounters {
        let mut counters = self.local.stats.snapshot();
        counters.engaged = self.config.low_latency;
        if !counters.engaged {
            return counters;
        }
        let config = &self.local.config;
        counters.budget_words = config.budget_words as u64;
        counters.carved_words = self.space3().top() as u64;
        // What is in force (slice WS-Y4; the System view's first rows).
        counters.live_bound_words = (BOUND_BUDGETS * config.budget_words) as u64;
        counters.footprint_bound_words = (config.footprint_budgets * config.budget_words) as u64;
        counters.size_cut_words = MAX_LOCAL_WORDS as u64;
        let pool = lock(&self.local.pool);
        counters.pool_words = pool
            .free
            .iter()
            .map(|&(s, e)| (e - s) as u64)
            .chain(pool.orphans.iter().map(|o| o.free as u64))
            .sum();
        counters
    }

    /// Counts `words`, the live words of space 3 a global stop took — a copy's from space 3, a
    /// compaction's evacuation (E.3 (a); slice WS-Y4).
    pub(crate) fn local_note_stop_words(&self, words: usize) {
        if words > 0 {
            LocalStats::add(&self.local.stats.stop_words, words as u64);
        }
    }

    /// Counts a compaction under the switch (H; the review RV-Y4's delta: the gate's compacting
    /// leg shows it compacted); nothing without it.
    pub(crate) fn local_note_compaction(&self) {
        if self.config.low_latency {
            LocalStats::add(&self.local.stats.compactions, 1);
        }
    }

    /// The recycling count of space 3 that a cache keyed by `oop`'s address must compare at
    /// lookup: `Some` for a reference into space 3, whose words a local collection or a domain's
    /// end may hand to another object, `None` for every other (only a global stop moves those,
    /// and a stop empties every such cache with the interpreter's trace).
    #[inline]
    pub fn local_recycles_for(&self, oop: Oop) -> Option<u64> {
        (self.config.low_latency && oop.is_reference() && self.in_local_space(oop))
            .then(|| self.local.recycles.load(Ordering::Acquire))
    }

    /// The local space's settings (`HeapConfig::local` as the heap took it).
    pub fn local_config(&self) -> LocalConfig {
        self.local.config
    }

    /// Counts a violation the checks found and reports it on standard error (ADR-037 H; the
    /// stress runs read the count and the lines).
    pub fn local_violation(&self, what: &str) {
        LocalStats::add(&self.local.stats.violations, 1);
        eprintln!("local: I1 violation: {what}");
    }

    /// Whether space 3 is carved out (ADR-032 E.11.7's F1 and F3 (a); slice WS-LS1): less than a
    /// granule left below the allocation bound, the active space's carve counted, and no pooled
    /// chunk — what a domain's refill would find. Read at a stop's start, inside its round, so
    /// that the young space's stop counts toward E.11's critical row only where it was needed.
    /// `false` without the switch.
    pub(crate) fn local_carved_out(&self) -> bool {
        if !self.config.low_latency {
            return false;
        }
        let room = self
            .allocation_bound()
            .saturating_sub(self.active_space().top())
            .saturating_sub(self.space3().top());
        room < GRANULE_WORDS && lock(&self.local.pool).free.is_empty()
    }

    /// The words debited from the threshold since the last stop (escapes, whole freezes, orphans
    /// past their allowance): what the idle trigger counts as allocated beside the global chunks'
    /// words (ADR-032 E.10 as amended by slice WS-Y3b). 0 without the switch.
    pub(crate) fn local_debited(&self) -> usize {
        if !self.config.low_latency {
            return 0;
        }
        self.local.debited.load(Ordering::Acquire)
    }

    /// A chunk of `words` words (a multiple of the granule) for domain `id`, at least `need`: from
    /// the pool, else carved off space 3 with its tables — where less than `words` is left below
    /// the allocation bound, the room's whole granules, as the TLAB's last chunk takes the room
    /// (ADR-032 E.11.7's F3 (b); slice WS-LS0: before it a chunk that had doubled past the room was
    /// refused, and the domain asked a global stop with room left). `None` when the space is
    /// carved out, or when the carve would pass the ceiling (A.3: space 3's carved words count
    /// against it with the active space's), so that the allocation takes the global route and its
    /// collection — which empties space 3 — or its orderly out-of-memory failure.
    fn local_chunk(&self, id: u32, words: usize, need: usize) -> Option<(usize, usize)> {
        let local = &self.local;
        let mut pool = lock(&local.pool);
        if let Some(k) = pool.free.iter().position(|&(s, e)| e - s >= words) {
            let (s, e) = pool.free.swap_remove(k);
            local.set_owner(s, e, u64::from(id));
            LocalStats::add(&local.stats.chunks_reused, 1);
            return Some((s, e));
        }
        let space = self.space3();
        // A.3 (the review RV-Y3's F1): the active space's top and space 3's carved words stay
        // within the allocation bound together — the ceiling's copying bound, `--heap-limit`'s and
        // `--heap-fixed`'s, the reservation without one —, so that a global stop's copy, which
        // takes both, never passes the to-space's reservation (`copy_parallel`'s tail budget).
        // Under the chunk table's lock, as the global carve (`open_chunk`), so the two carves see
        // each other's tops; the limit bounds the commit ahead on Windows' reservation arm too.
        let carved = {
            let _table = lock(&self.chunks);
            let room = self
                .allocation_bound()
                .saturating_sub(self.active_space().top());
            // F3 (b): the room's whole granules when the chunk is larger, at least `need`. Under
            // the lock the other carves of space 3 wait, so its top stays as read.
            let left = room.saturating_sub(space.top());
            let words = words.min(left - left % GRANULE_WORDS).max(need);
            space.acquire(words, room).map(|start| (start, words))
        };
        let Some((start, words)) = carved else {
            LocalStats::add(&local.stats.ceiling_refusals, 1);
            return None;
        };
        if !local.cover(start + words) {
            return None;
        }
        local.set_owner(start, start + words, u64::from(id));
        drop(pool);
        LocalStats::add(&local.stats.chunks_carved, 1);
        LocalStats::add(&local.stats.chunk_words_carved, words as u64);
        Some((start, start + words))
    }

    /// An orphan (an ended domain's chunk holding escaped objects) with at least `total` free
    /// words, adopted by domain `id` (C.4 as amended by slice WS-Y3b): its granules the domain's
    /// (their LX bits kept), its free line runs — the lines no escaped object pins, which held the
    /// ended domain's plain objects, dead by I1 — answered as holes, filled (poisoned under the
    /// poisoning setting) as a local collection's are. Its escaped objects stay pinned where they
    /// are, global as before; they count in the adopter's footprint (its chunk words), not in its
    /// live bound. `None` when no orphan has room.
    fn local_adopt(&self, id: u32, total: usize) -> Option<Adopted> {
        let local = &self.local;
        let orphan = {
            let mut pool = lock(&local.pool);
            let k = pool
                .orphans
                .iter()
                .position(|orphan| orphan.free >= total.max(LINE_WORDS * 8))?;
            let orphan = pool.orphans.swap_remove(k);
            for g in (orphan.chunk.0 >> GRANULE_SHIFT)..(orphan.chunk.1 >> GRANULE_SHIFT) {
                let lx = local.owner.load(g) & OWNER_LX;
                local.owner.store(g, u64::from(id) | lx);
            }
            orphan
        };
        let ((s, e), free) = (orphan.chunk, orphan.free);
        let lines = (e - s) / LINE_WORDS;
        let mut used = vec![0u64; lines.div_ceil(64)];
        for (l, word) in used.iter_mut().enumerate() {
            *word = local.pins.load(s / LINE_WORDS / 64 + l);
        }
        let mut holes = Vec::new();
        holes_from_bits(s, e, &used, &mut holes);
        let space = self.space3();
        for &(hs, he) in &holes {
            self.local_fill(space, hs, he);
        }
        let _ = local
            .frozen_dead
            .try_update(Ordering::AcqRel, Ordering::Acquire, |d| {
                Some(d.saturating_sub(free))
            });
        ORPHANS_ADOPTED.fetch_add(1, Ordering::Relaxed);
        ORPHAN_WORDS_ADOPTED.fetch_add(free as u64, Ordering::Relaxed);
        Some(Adopted {
            chunk: (s, e),
            holes,
            escaped: orphan.escaped,
            pinned: e - s - free,
        })
    }

    /// A domain's number for process `pid`.
    fn local_new_id(&self, pid: u64) -> u32 {
        let mut ids = lock(&self.local.ids);
        let id = match ids.free.pop() {
            Some(id) => id,
            None => {
                let id = ids.next;
                assert!(
                    u64::from(id) <= OWNER_DOMAIN,
                    "more live allocation domains than the owner table numbers"
                );
                ids.next += 1;
                id
            }
        };
        ids.pid.insert(id, pid);
        LocalStats::add(&self.local.stats.domains, 1);
        id
    }

    /// Ends `dom` (C.4): its L chunks to the pool, its LX chunks F (global in place, their words
    /// counted), its number free.
    fn end_dom(&self, dom: &mut Dom) {
        let local = &self.local;
        if dom.epoch == local.epoch.load(Ordering::Acquire) {
            let mut frozen = 0;
            let mut dead = 0;
            let mut free = Vec::new();
            let mut orphans = Vec::new();
            for &(s, e) in &dom.chunks {
                // The chunk's lines an escaped object pins (C.2: every escape pins its lines);
                // the others hold the ended domain's plain objects, dead by I1.
                let pinned = local.pinned_lines(s, e) * LINE_WORDS;
                if pinned > 0 {
                    // F, global in place, each granule's LX bit kept: an adopter's on-twin store
                    // test (C.3 (ii)) must not take an escaped object for a plain-chunk holder.
                    for g in (s >> GRANULE_SHIFT)..(e >> GRANULE_SHIFT) {
                        let lx = local.owner.load(g) & OWNER_LX;
                        local.owner.store(g, OWNER_FROZEN | lx);
                    }
                    frozen += e - s;
                    dead += e - s - pinned;
                    let escaped = if local.config.verify {
                        dom.escaped_ranges
                            .iter()
                            .copied()
                            .filter(|&(w, _)| w >= s && w < e)
                            .collect()
                    } else {
                        Vec::new()
                    };
                    orphans.push(Orphan {
                        chunk: (s, e),
                        free: e - s - pinned,
                        escaped,
                    });
                } else {
                    local.set_owner(s, e, 0);
                    free.push((s, e));
                }
            }
            // The orphans' dead words (their escaped words counted at the escape): the next
            // domains that need a chunk adopt the orphans and allocate into those words
            // (`local_chunk`), so the heap rule is debited only for what the orphans hold past
            // the allowance, until the next stop takes them (slice WS-Y3b: without the adoption
            // the suite's 65 K domain ends froze 157 M words, 76 M of them debited — most of the
            // threshold stops).
            let allowance = FROZEN_ALLOWANCE_BUDGETS * local.config.budget_words;
            let before = local.frozen_dead.fetch_add(dead, Ordering::AcqRel);
            let debit =
                (before + dead).saturating_sub(allowance) - before.saturating_sub(allowance);
            self.local_debit(debit);
            END_FROZEN.fetch_add(frozen as u64, Ordering::Relaxed);
            LocalStats::add(&local.stats.frozen_pending, frozen as u64);
            END_DEBITED.fetch_add(debit as u64, Ordering::Relaxed);
            if !free.is_empty() || !orphans.is_empty() {
                local.recycles.fetch_add(1, Ordering::Release);
                let mut pool = lock(&local.pool);
                pool.free.extend(free);
                pool.orphans.extend(orphans);
            }
        }
        dom.chunks.clear();
        lock(&local.published).remove(&dom.pid);
        let mut ids = lock(&local.ids);
        ids.pid.remove(&dom.id);
        ids.free.push(dom.id);
        drop(ids);
        LocalStats::add(&local.stats.domains_ended, 1);
    }

    /// Ends process `pid`'s domain where it is parked (C.4: the process settled on no worker
    /// that runs its domain); nothing if it has none.
    pub fn local_end_parked(&self, pid: u64) {
        if !self.config.low_latency {
            return;
        }
        let dom = lock(self.local.shard(pid)).remove(&pid);
        if let Some(mut dom) = dom {
            self.end_dom(&mut dom);
            keep_spare(dom);
        }
    }
}

/// Keeps an ended domain's record as the thread's spare, unless it has one (slice WS-Y7).
fn keep_spare(dom: Box<Dom>) {
    SLOT.with(|slot| {
        let mut spare = slot.spare.borrow_mut();
        if spare.is_none() {
            *spare = Some(dom);
        }
    });
}

/// A local collection's roots (D.2): a function that hands every root oop of the domain to the
/// visitor it is given, read-only.
pub type LocalRoots<'a> = dyn FnMut(&mut dyn FnMut(Oop)) + 'a;

/// The oops that every process holds, each with its process's pid, and without one those that the worker
/// itself holds, which are roots of every domain's collection ([`Heap::local_verify_every_domain`]).
pub type ProcessRoots<'a> = dyn FnMut(&mut dyn FnMut(Option<u64>, Oop)) + 'a;

/// The objects one local collection reached, its time and what it froze (the collection's
/// answer, for the interpreter's checks and the tests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalCollection {
    /// Whether a domain was attached and collected.
    pub collected: bool,
    /// The plain objects marked, and their words.
    pub marked_objects: u64,
    /// Words of the marked objects.
    pub marked_words: u64,
    /// The holes handed to the allocator, and their words.
    pub holes: u64,
    /// Words of the holes.
    pub hole_words: u64,
    /// Chunks given back to the pool.
    pub chunks_freed: u64,
    /// Whether the survivors escaped (a freeze by marking or the live bound).
    pub escaped: bool,
    /// Whether the domain froze whole (the live bound's escaped words, the footprint bound).
    pub froze: bool,
}

impl Heap {
    /// The running domain (ADR-037 C.3's last bullet): the field of the worker's state that the
    /// predicate's (ii) compares a holder's chunk with, set at a quantum's start for the whole
    /// quantum ([`Heap::local_attach`]).
    #[inline(always)]
    pub fn running_domain(&self) -> DomainId {
        self.running_domain
    }

    /// Sets the running domain for the quantum that starts (ADR-037 C.3, H).
    #[inline]
    pub fn set_running_domain(&mut self, domain: DomainId) {
        self.running_domain = domain;
    }

    /// Writes oop slot `index` of `oop` as [`SharedHeap::set_slot`] does, the store site's
    /// post-write half in form `F` (ADR-037 F.3): [`Unengaged`] is the store without the space,
    /// instruction for instruction; [`Engaged`] C.3's predicate with this worker's running
    /// domain; [`ByFlag`] [`SharedHeap::set_slot`]'s own form, the switch tested, its out-of-line
    /// path given no domain.
    #[inline(always)]
    pub fn set_slot_as<F: StoreForm>(&self, oop: Oop, index: usize, value: Oop) {
        // The running domain for the on twin's stores alone: a `ByFlag` store's out-of-line path
        // decides by the chunks' owners (C.3), so that its fast path loads nothing more. The on
        // twin's store inlined whole into its caller (slice WS-Y7: out of line it was a call more
        // than the off twins' on every store of a hot primitive); the other forms' as before.
        match F::LOCAL {
            LocalForm::On => {
                self.shared
                    .set_slot_inlined::<F>(oop, index, value, self.running_domain);
            }
            LocalForm::Off | LocalForm::Flag => {
                self.shared
                    .set_slot_in::<F>(oop, index, value, DomainId::NONE);
            }
        }
    }

    /// Attaches process `pid`'s domain to this worker for a quantum (ADR-037 H): its record into
    /// the thread's slot, a new one at the process's first quantum, its frame into the slot's
    /// cells, the running domain set. Nothing without the switch.
    ///
    /// The slot is the thread's, one for every heap (the review RV-Y3's F6): a domain of another
    /// heap still attached on this thread — two heaps under `--low-latency` driven from one thread
    /// without a detach between, which no executor does (a worker serves one heap; the tests that
    /// make several heaps on a thread detach or drop each first) — loses its record here, its
    /// chunks left to that heap's next stop. Debug builds assert it does not happen.
    pub fn local_attach(&mut self, pid: u64) {
        if !self.shared.low_latency() {
            return;
        }
        self.local_detach();
        reserve_walk_stack();
        let shared = &*self.shared;
        let epoch = shared.local.epoch.load(Ordering::Acquire);
        let taken = lock(shared.local.shard(pid)).remove(&pid);
        let mut dom = match taken {
            Some(dom) => dom,
            None => {
                let id = shared.local_new_id(pid);
                match SLOT.with(|slot| slot.spare.borrow_mut().take()) {
                    Some(mut dom) => {
                        dom.recycle(id, pid, epoch);
                        dom
                    }
                    None => Box::new(Dom::new(id, pid, epoch)),
                }
            }
        };
        if dom.epoch != epoch {
            dom.reset(epoch);
        }
        let id = dom.id;
        SLOT.with(|slot| {
            debug_assert!(
                !slot.attached.get() || slot.serial.get() == shared.serial,
                "a domain of another heap is attached on this thread (F6)"
            );
            slot.serial.set(shared.serial);
            slot.attached.set(true);
            slot.top.set(dom.top);
            slot.end.set(dom.end);
            slot.since.set(dom.since);
            slot.epoch.set(epoch);
            slot.fast_pid.set(NO_FAST);
            *slot.dom.borrow_mut() = Some(dom);
        });
        self.running_domain = DomainId(id);
    }

    /// Detaches the attached domain (the quantum's end): its frame back into its record, the
    /// record back into the registry, the running domain none.
    pub fn local_detach(&mut self) {
        self.local_flush_tally();
        let serial = self.shared.serial;
        let dom = SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return None;
            }
            slot.attached.set(false);
            slot.fast_pid.set(NO_FAST);
            let mut dom = slot.dom.borrow_mut().take()?;
            if slot.epoch.get() == dom.epoch {
                dom.top = slot.top.get();
                dom.end = slot.end.get();
                dom.since = slot.since.get();
            }
            Some(dom)
        });
        self.running_domain = DomainId::NONE;
        if let Some(dom) = dom {
            lock(self.shared.local.shard(dom.pid)).insert(dom.pid, dom);
        }
    }

    /// Counts `request`'s words as left global by the route for the reason
    /// `GLOBAL_REASONS[reason]` (under the switch alone; the System view's share of words
    /// local).
    pub fn local_note_global(&self, reason: usize, request: &AllocRequest) {
        note_global(&self.local_tally, reason, request);
    }

    /// Adds this worker's [`LocalTally`] into the heap's counters and clears it (a slow point:
    /// see the tally's list). Nothing to add without the switch.
    pub(crate) fn local_flush_tally(&self) {
        let tally = &self.local_tally;
        let stats = &self.shared.local.stats;
        let pairs = [
            (&tally.objects, &stats.objects),
            (&tally.words, &stats.words),
        ];
        for (cell, total) in pairs
            .into_iter()
            .chain(tally.global.iter().zip(&stats.global))
        {
            let n = cell.take();
            if n > 0 {
                LocalStats::add(total, n);
            }
        }
    }

    /// The local space's counters ([`SharedHeap::local_counters`]), this worker's tally added
    /// first.
    pub fn local_counters(&self) -> LocalCounters {
        self.local_flush_tally();
        self.shared.local_counters()
    }

    /// Counts a freeze by marking that `what` asks — a `Freeze` row's name (`row`), a native
    /// frame's kind, an attempt's entry — before it runs (cold; under the switch alone).
    pub fn local_note_freeze(&self, what: &'static str, row: bool) {
        note_freeze(&self.shared, what, row);
    }

    /// Opens a stretch in which the route allocates global (B.2: a `Freeze` row or a native step
    /// runs); [`local_unblock`](Self::local_unblock) closes it. Nested stretches count.
    pub fn local_block(&self) {
        SLOT.with(|slot| {
            slot.blocked.set(slot.blocked.get() + 1);
            slot.fast_pid.set(NO_FAST);
        });
    }

    /// Closes a stretch [`local_block`](Self::local_block) opened.
    pub fn local_unblock(&self) {
        SLOT.with(|slot| slot.blocked.set(slot.blocked.get().saturating_sub(1)));
    }

    /// The attached domain's stack mark ([`StackMark`]; slice WS-Y4), [`StackMark::NONE`] without
    /// a domain attached.
    pub fn local_stack_mark(&self) -> StackMark {
        let serial = self.shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return StackMark::NONE;
            }
            slot.dom
                .borrow()
                .as_ref()
                .map_or(StackMark::NONE, |dom| dom.mark)
        })
    }

    /// Sets the attached domain's stack mark at `generation`, its process's frame generation
    /// counter, after a collection that left no plain local object reachable (a freeze by marking,
    /// the live bound's escape, a whole freeze; slice WS-Y4).
    pub fn local_set_stack_mark(&self, generation: u64) {
        let serial = self.shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() == serial
                && slot.attached.get()
                && let Some(dom) = slot.dom.borrow_mut().as_deref_mut()
            {
                dom.mark = StackMark {
                    generation,
                    frame: usize::MAX,
                };
            }
        });
    }

    /// Frame `index` of the attached domain's process was written below its top (a `Context`
    /// materialised for an older frame; slice WS-Y4): the stack mark lowered to it.
    pub fn local_frame_written(&self, index: usize) {
        let serial = self.shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() == serial
                && slot.attached.get()
                && let Some(dom) = slot.dom.borrow_mut().as_deref_mut()
            {
                dom.mark.frame = dom.mark.frame.min(index);
            }
        });
    }

    /// Counts `frames`, the frames a local collection's roots read (the counters' `frames_read`).
    pub fn local_note_frames(&self, frames: usize) {
        LocalStats::add(&self.shared.local.stats.frames_read, frames as u64);
    }

    /// Whether a stretch of [`local_block`](Self::local_block) is open on this worker.
    pub fn local_blocked(&self) -> bool {
        SLOT.with(|slot| slot.blocked.get() != 0)
    }

    /// The process whose domain this worker runs, if any.
    pub fn local_attached(&self) -> Option<u64> {
        let serial = self.shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return None;
            }
            slot.dom.borrow().as_ref().map(|dom| dom.pid)
        })
    }

    /// Ends the domain of process `pid` (C.4: its process settled): the attached one, or a parked
    /// one; nothing if it has none.
    pub fn local_end(&mut self, pid: u64) {
        if !self.shared.low_latency() {
            return;
        }
        if self.local_attached() == Some(pid) {
            let serial = self.shared.serial;
            let dom = SLOT.with(|slot| {
                if slot.serial.get() != serial {
                    return None;
                }
                slot.attached.set(false);
                slot.fast_pid.set(NO_FAST);
                slot.dom.borrow_mut().take()
            });
            self.running_domain = DomainId::NONE;
            if let Some(mut dom) = dom {
                self.shared.end_dom(&mut dom);
                keep_spare(dom);
            }
            return;
        }
        self.shared.local_end_parked(pid);
    }

    /// Whether the attached domain is due a local collection (D.1): its local words since its
    /// last one at the budget, or GC stress's count reached.
    #[inline]
    pub fn local_due(&self) -> bool {
        let serial = self.shared.serial;
        let budget = self.shared.local.config.budget_words;
        let stress = self.shared.local.config.stress_every;
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return false;
            }
            if slot.since.get() >= budget {
                return true;
            }
            stress > 0
                && slot
                    .dom
                    .borrow()
                    .as_ref()
                    .is_some_and(|dom| dom.stress >= stress)
        })
    }

    /// Whether the attached domain allocated nothing local since its last freeze by marking or
    /// the last global stop (D.3's flag): a freeze at an attempt's entry has nothing to do then.
    pub fn local_quiet(&self) -> bool {
        let serial = self.shared.serial;
        let epoch = self.shared.local.epoch.load(Ordering::Acquire);
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() || slot.epoch.get() != epoch {
                return true;
            }
            slot.dom.borrow().as_ref().is_none_or(|dom| dom.quiet)
        })
    }

    /// Allocates `request` in the attached domain's local space (B.1's route chose it): the
    /// bump through the current hole, else the next hole that fits, a pooled chunk or a fresh
    /// one. [`LocalRefused::Global`] without a domain or above the size cut, [`LocalRefused::Full`]
    /// when space 3 has no chunk left. Pointer slots are `nil`, bytes and words zero; the
    /// identity hash from the worker's stream, as [`Heap::alloc_with`]'s. Not a GC point: the
    /// caller ran the local collection [`local_due`](Self::local_due) asked for first.
    ///
    /// Since slice WS-Y7 it opens the **fast frame** for the attached process once it placed the
    /// object — no stress setting, no stretch blocked, the domain no longer quiet —, so that its
    /// next requests bump in [`alloc_local_fast`](Self::alloc_local_fast) until the frame's end
    /// or the due point.
    pub fn alloc_local(&mut self, request: AllocRequest) -> Result<Oop, LocalRefused> {
        self.may_stop();
        if request.len > MAX_LOCAL_WORDS {
            return Err(LocalRefused::Global);
        }
        let header = header_words(request.len);
        let total = header + body_words(request.format, request.len);
        if total > MAX_LOCAL_WORDS {
            return Err(LocalRefused::Global);
        }
        let shared = self.shared.clone();
        let serial = shared.serial;
        let epoch = shared.local.epoch.load(Ordering::Acquire);
        let budget = shared.local.config.budget_words;
        let fast = shared.local.config.stress_every == 0;
        let mut refilled = false;
        let start = SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return Err(LocalRefused::Global);
            }
            if slot.epoch.get() != epoch {
                // A global stop took the chunks since the frame was set.
                slot.epoch.set(epoch);
                slot.reset_frame();
                if let Some(dom) = slot.dom.borrow_mut().as_deref_mut() {
                    dom.reset(epoch);
                }
            }
            let mut top = slot.top.get();
            if top + total > slot.end.get() {
                let mut dom = slot.dom.borrow_mut();
                let dom = dom.as_deref_mut().ok_or(LocalRefused::Global)?;
                let (s, e) = shared.local_refill(dom, total)?;
                slot.end.set(e);
                top = s;
                refilled = true;
            }
            slot.top.set(top + total);
            let since = slot.since.get() + total;
            slot.since.set(since);
            if let Some(dom) = slot.dom.borrow_mut().as_deref_mut() {
                dom.quiet = false;
                dom.stress = dom.stress.saturating_add(1);
                // The fast frame (slice WS-Y7): the next requests of this domain's process bump
                // below the due point, `since` reaching the budget at `fast_due`.
                if fast && slot.blocked.get() == 0 {
                    slot.fast_pid.set(dom.pid);
                    slot.fast_due
                        .set(top + total + budget.saturating_sub(since));
                }
            }
            Ok(top)
        })?;
        let oop = Self::local_init(
            &shared,
            &mut self.state,
            &mut self.alloc_stats,
            &self.local_tally,
            start,
            header,
            total,
            &request,
        );
        if refilled {
            self.local_flush_tally();
        }
        Ok(oop)
    }

    /// **The local route's fast path** (slice WS-Y7; ADR-037 B.1, D.1, the administrator's
    /// decision D197 (3)): `request` bumped into the attached domain's frame for process `pid`
    /// when the fast frame is open for it (the thread's slot: attached, not blocked, not quiet,
    /// no stress setting, as [`alloc_local`](Self::alloc_local) last found them), the frame's
    /// stop count current, the request within the size cut (its header words counted, as
    /// `alloc_local`'s), the bump below the due point and within the frame; `None` otherwise,
    /// with nothing changed, and the caller takes the slow path — B.1's route with its reasons,
    /// [`local_due`](Self::local_due)'s collection,
    /// [`alloc_local`](Self::alloc_local)'s refill. One access to the thread's slot, no lock,
    /// no shared counter written. The caller tested B.1's conditions on the request and the
    /// process (`mt_interp`'s `local_route_holds`) first.
    #[inline]
    pub fn alloc_local_fast(&mut self, request: &AllocRequest, pid: u64) -> Option<Oop> {
        self.may_stop();
        if request.len > MAX_LOCAL_WORDS {
            return None;
        }
        let header = header_words(request.len);
        let total = header + body_words(request.format, request.len);
        // B.1's size cut counts the header words, as `alloc_local`'s does: an object of 1 023 or
        // 1 024 slots is global on both paths (review RV-Y7).
        if total > MAX_LOCAL_WORDS {
            return None;
        }
        let shared = &*self.shared;
        let serial = shared.serial;
        let epoch = shared.local.epoch.load(Ordering::Acquire);
        let start = SLOT.with(|slot| {
            let top = slot.top.get();
            if slot.fast_pid.get() != pid
                || slot.serial.get() != serial
                || slot.epoch.get() != epoch
                || top >= slot.fast_due.get()
                || top + total > slot.end.get()
            {
                return None;
            }
            slot.top.set(top + total);
            slot.since.set(slot.since.get() + total);
            Some(top)
        })?;
        Some(Self::local_init(
            &self.shared,
            &mut self.state,
            &mut self.alloc_stats,
            &self.local_tally,
            start,
            header,
            total,
            request,
        ))
    }

    /// An object's words at `start` of space 3 written as [`alloc_local`](Self::alloc_local)
    /// writes them — its headers, its fill (`nil`, or zero), the identity hash from the worker's
    /// stream — and counted; answers its oop.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn local_init(
        shared: &SharedHeap,
        state: &mut crate::alloc::WorkerState,
        alloc_stats: &mut crate::AllocStats,
        tally: &LocalTally,
        start: usize,
        header: usize,
        total: usize,
        request: &AllocRequest,
    ) -> Oop {
        // Nothing but its own domain walks this space, so a change of a class's layout would miss a
        // method or a block here (§28.3; slice WS-LY1): the callers send them past it.
        #[cfg(any(test, feature = "heap-verify"))]
        assert_ne!(
            request.format,
            Format::CompiledCode,
            "compiled code in the process-local young space"
        );
        let hash = state.next_hash();
        let h0 = if header > crate::space::HEADER_WORDS {
            Header0::new(request.class, request.format, request.branch, 0).with_overflow_length()
        } else {
            Header0::new(
                request.class,
                request.format,
                request.branch,
                request.len as u32,
            )
        };
        let space = shared.space3().view();
        let fill = if request.format.holds_oops() {
            shared.nil().raw()
        } else {
            0
        };
        let object = &space.words[start..start + total];
        object[0].store(h0.raw(), Ordering::Relaxed);
        object[1].store(Header1::new(hash, request.tag).raw(), Ordering::Relaxed);
        if header > crate::space::HEADER_WORDS {
            object[2].store(request.len as u64, Ordering::Relaxed);
        }
        for word in &object[header..] {
            word.store(fill, Ordering::Relaxed);
        }
        let k = request.alloc_class.index();
        alloc_stats.count[k] += 1;
        alloc_stats.words[k] += total as u64;
        LocalTally::bump(&tally.objects, 1);
        LocalTally::bump(&tally.words, total as u64);
        space.address(start)
    }

    /// A local collection of the attached domain (ADR-037 D.2): `roots` hands every root oop of
    /// the domain — its process, the worker's scratch, the interpreter's `pinned` and `parked` —
    /// to its visitor, read-only. `escape` makes it a freeze by marking with that cause (the
    /// survivors escape in place: an attempt's entry, an unaudited primitive, a native step, D.3);
    /// nothing is collected then while the domain is quiet. Answers what it did.
    pub fn local_collect(
        &mut self,
        roots: &mut LocalRoots<'_>,
        escape: Option<FreezeCause>,
    ) -> LocalCollection {
        self.local_flush_tally();
        let shared = self.shared.clone();
        let serial = shared.serial;
        let epoch = shared.local.epoch.load(Ordering::Acquire);
        let started = Instant::now();
        // H's check reads the active space below its chunks' published tops (F5 (a)).
        if shared.local.config.verify {
            self.publish_tlab();
        }
        let result = SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return None;
            }
            let mut dom = slot.dom.borrow_mut();
            let dom = dom.as_deref_mut()?;
            if dom.epoch != epoch || slot.epoch.get() != epoch {
                slot.epoch.set(epoch);
                dom.reset(epoch);
                slot.reset_frame();
            }
            if escape.is_some() && dom.quiet {
                return Some(LocalCollection::default());
            }
            // The current hole's tail is free again: the collection rebuilds every hole.
            let collected = shared.collect_dom(dom, roots, escape, slot.top.get());
            slot.reset_frame();
            Some(collected)
        });
        let Some(collected) = result else {
            return LocalCollection::default();
        };
        if collected.collected {
            let t = ns(started);
            let stats = &shared.local.stats;
            LocalStats::add(&stats.collections, 1);
            LocalStats::add(&stats.collection_ns, t);
            stats.max_collection_ns.fetch_max(t, Ordering::Relaxed);
            if t > SLOW_COLLECTION_NS {
                LocalStats::add(&stats.slow_collections, 1);
            }
            LocalStats::add(&stats.marked_words, collected.marked_words);
            LocalStats::add(&stats.survivors, collected.marked_objects);
        }
        collected
    }

    /// Freezes the attached domain whole (D.3): its chunks F, global in place.
    pub fn local_freeze(&mut self, cause: FreezeCause) {
        let shared = self.shared.clone();
        let serial = shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return;
            }
            if let Some(dom) = slot.dom.borrow_mut().as_deref_mut()
                && dom.epoch == shared.local.epoch.load(Ordering::Acquire)
            {
                shared.freeze_whole(dom, cause);
                slot.reset_frame();
            }
        });
    }

    /// Whether H's scans, under the checking setting, have read so much that only waits for a global
    /// stop that the stop is the smaller work. What they read is what is global: the garbage in it,
    /// and the escaped objects of domains that have ended, stay until a stop and only grow, where
    /// the program allocates locally for a long time without one. A heap of live objects asks for
    /// none, however large it is, and neither does one of several attached workers, whose domains and
    /// active space nobody can read while they run. What to do then is
    /// [`stop_for_the_checks`](Self::stop_for_the_checks).
    #[inline]
    pub fn local_scan_wants_stop(&self) -> bool {
        let local = &self.shared.local;
        local.config.verify
            && local.scan_beyond.load(Ordering::Acquire)
                > SCAN_STOP_AFTER * local.scan_base.load(Ordering::Acquire)
            && self.shared.alone()
    }

    /// The stop that the checks want ([`local_scan_wants_stop`](Self::local_scan_wants_stop)), to
    /// check everything in it and then to collect: after the collection nothing is local any more,
    /// and what was wrong before it is no longer seen. The caller asks `local_scan_wants_stop` again in
    /// it: another worker may have come meanwhile, or a collection; one that attaches from now on
    /// waits for the stop's end. Then it has the attached domain collected
    /// ([`local_collect`](Self::local_collect)) and the others checked
    /// ([`local_verify_every_domain`](Self::local_verify_every_domain)), and collects
    /// ([`WorldStop::collect_local_space`]). A GC point.
    pub fn stop_for_the_checks(&mut self, roots: &mut [&mut dyn Roots]) -> WorldStop<'_> {
        self.may_stop();
        self.take_lead(roots, Place::Inside);
        // ADR-032 E.3 (M2): a collection follows.
        self.shared.copiers.background().cancel_and_join();
        let (epoch, slots, others) = self.open_stop();
        WorldStop::new(self, epoch, slots, others, 0)
    }

    /// What every other domain's next local collection would check, for all of them at once, where
    /// the attached one has just had its own: no global and no escaped object names a plain
    /// local object of any, no process and no plain object names one of another process's, and no
    /// object lies in a hole that a collection would hand out, the escaped objects of ended
    /// domains included, whose chunks the next domain takes. `roots` hands the oops of every process
    /// with its pid, the attached one's too, and the worker's own. Reads alone. `false`, and nothing
    /// checked, where several workers are attached. The holders outside the heap are the caller's
    /// part.
    pub fn local_verify_every_domain(&mut self, roots: &mut ProcessRoots<'_>) -> bool {
        if !self.shared.alone() {
            return false;
        }
        self.publish_tlab();
        let shared = self.shared.clone();
        let epoch = shared.local.epoch.load(Ordering::Acquire);
        let own = SLOT.with(|slot| {
            let dom = slot.dom.borrow();
            let dom = dom.as_deref().filter(|dom| {
                slot.serial.get() == shared.serial && slot.attached.get() && dom.epoch == epoch
            });
            dom.map(|dom| (dom.id, dom.escaped_ranges.clone()))
        });
        let (attached, ranges) = own.unwrap_or_default();
        let of_another = |s: Oop| shared.plain_local_domain(s).filter(|&d| d != attached);
        shared.scan_for(&ranges, &of_another, true);
        let pids = lock(&shared.local.ids).pid.clone();
        let mut held: HashMap<u64, Vec<Oop>> = HashMap::new();
        roots(&mut |pid, oop| {
            let Some(id) = shared.plain_local_domain(oop) else {
                return;
            };
            let owner = pids.get(&id).copied();
            match pid {
                Some(pid) if owner != Some(pid) => shared.local_violation(&format!(
                    "process {pid} names the plain local object {oop:?} of domain {id}"
                )),
                _ => {
                    if let Some(owner) = owner {
                        held.entry(owner).or_default().push(oop);
                    }
                }
            }
        });
        for shard in &shared.local.registry {
            for dom in lock(shard).values_mut() {
                let roots = held.get(&dom.pid).map_or(&[][..], Vec::as_slice);
                shared.check_dom(dom, roots);
            }
        }
        for orphan in &lock(&shared.local.pool).orphans {
            let map = shared.line_map(&[orphan.chunk], &[]);
            let whose = format_args!("a domain that has ended");
            shared.check_holes(&map.holes, &map.freed, orphan.escaped.iter(), whose);
        }
        true
    }

    /// The stack mark of process `pid`'s domain where it is parked ([`StackMark`]), for the checks;
    /// [`StackMark::NONE`] where it has none.
    pub fn local_parked_stack_mark(&self, pid: u64) -> StackMark {
        lock(self.shared.local.shard(pid))
            .get(&pid)
            .map_or(StackMark::NONE, |dom| dom.mark)
    }

    /// The attached domain's chunks, for the checks (`(start, end)` word indices of space 3).
    pub fn local_chunks(&self) -> Vec<(usize, usize)> {
        let serial = self.shared.serial;
        SLOT.with(|slot| {
            if slot.serial.get() != serial || !slot.attached.get() {
                return Vec::new();
            }
            slot.dom
                .borrow()
                .as_ref()
                .map(|dom| dom.chunks.clone())
                .unwrap_or_default()
        })
    }

    /// Whether `oop` is a plain local object of the domain this worker runs (the checks: I1 says
    /// no holder outside D.2's roots names one).
    pub fn is_attached_plain_local(&self, oop: Oop) -> bool {
        let Some(d) = self.shared.plain_local_domain(oop) else {
            return false;
        };
        d == self.running_domain.get() && d != 0
    }

    /// Whether `oop` is a plain local object of process `pid`'s domain, attached here or parked
    /// (the checks at a domain's end).
    pub fn is_plain_local_of(&self, pid: u64, oop: Oop) -> bool {
        let Some(d) = self.shared.plain_local_domain(oop) else {
            return false;
        };
        let ids = lock(&self.shared.local.ids);
        ids.pid.get(&d) == Some(&pid)
    }
}

impl WorldStop<'_> {
    /// The collection of a stop that the checks asked for
    /// ([`Heap::stop_for_the_checks`]), which empties the local space and leaves the scans a small
    /// world. Counted as the local space's own stops are. Once a stop, and the last thing in it.
    pub fn collect_local_space(&mut self, roots: &mut [&mut dyn Roots]) {
        assert!(self.collected.is_none(), "one collection in a stop");
        let others: Vec<&WorkerSlot> = self
            .slots
            .iter()
            .map(|slot| &**slot)
            .filter(|slot| self.others.contains(&slot.id()))
            .collect();
        let heap = &mut *self.heap;
        let me = heap.worker.0;
        let stopped = others.len();
        let posted = handshake::or_abort_in_stop(me, RoundKind::Collect, stopped, || {
            let shared = Arc::clone(&heap.shared);
            let cause = Cause::Requested;
            let wanted = shared.copy_threads_wanted(cause, stopped);
            let round = shared.copiers.wake(wanted);
            let trigger = Trigger::LocalSpaceFull;
            heap.collect_in_round(roots, &others, cause, trigger, 0, round.woken, None);
            drop(round);
            heap.refresh();
            shared.post_pages()
        });
        self.collected = Some(posted);
    }
}

impl SharedHeap {
    /// The allocation's slow path (D.2's "the next hole is its slow path"): the next hole of `dom`
    /// that holds `total` words, else a pooled or fresh chunk, the chunk sizes doubling to the
    /// budget. Answers the range to bump through.
    fn local_refill(&self, dom: &mut Dom, total: usize) -> Result<(usize, usize), LocalRefused> {
        // ADR-033 B.8 (the test build `barrier-verify`; slice WS-Y3b): a store log past its mark
        // ends its interval by the global stop this refusal leads to.
        #[cfg(feature = "barrier-verify")]
        if self.barrier_verify_wants_stop() {
            return Err(LocalRefused::Full);
        }
        while dom.hole < dom.holes.len() {
            let (s, e) = dom.holes[dom.hole];
            dom.hole += 1;
            if e - s >= total {
                return Ok((s, e));
            }
        }
        let budget = self.local.config.budget_words;
        let need = total.next_multiple_of(GRANULE_WORDS);
        let words = dom.next_chunk_words.max(need);
        // An ended domain's orphan first (C.4 as amended by slice WS-Y3b): its free lines become
        // this domain's holes, its escaped objects stay where they are, pinned.
        if let Some(adopted) = self.local_adopt(dom.id, total) {
            dom.chunks.push(adopted.chunk);
            self.local_publish(dom);
            dom.holes = adopted.holes;
            dom.hole = 0;
            dom.adopted_pinned += adopted.pinned;
            // Under the checking setting the adopter's checks read the orphan's escaped objects
            // (I1's second clause, the hole check, H's scan; the review of WS-Y3b's delta).
            dom.escaped_ranges.extend(adopted.escaped);
            while dom.hole < dom.holes.len() {
                let (s, e) = dom.holes[dom.hole];
                dom.hole += 1;
                if e - s >= total {
                    return Ok((s, e));
                }
            }
        }
        let Some((s, e)) = self.local_chunk(dom.id, words, need) else {
            LocalStats::add(&self.local.stats.space_full, 1);
            return Err(LocalRefused::Full);
        };
        dom.chunks.push((s, e));
        dom.next_chunk_words = (dom.next_chunk_words * 2).min(budget.max(GRANULE_WORDS));
        self.local_publish(dom);
        Ok((s, e))
    }

    /// The local collection of `dom` (D.2, D.3), its current hole bumped to `top`: mark, the line
    /// maps and holes, the hole check, the marks cleared, the bounds.
    fn collect_dom(
        &self,
        dom: &mut Dom,
        roots: &mut LocalRoots<'_>,
        escape: Option<FreezeCause>,
        top: usize,
    ) -> LocalCollection {
        let _ = top;
        let local = &self.local;
        let space = self.space3();
        let id = dom.id;
        dom.collections += 1;
        let mut collection = LocalCollection {
            collected: true,
            ..LocalCollection::default()
        };
        self.mark_dom(dom, roots);
        let marked_words: usize = dom.marked.iter().map(|&(_, n)| n).sum();
        collection.marked_objects = dom.marked.len() as u64;
        collection.marked_words = marked_words as u64;
        let live = marked_words + dom.escaped_words;
        let bound = BOUND_BUDGETS * local.config.budget_words;
        let escape = escape.or((live > bound).then_some(FreezeCause::Bound));
        // A freeze by marking (D.3, E.1): every survivor escapes where it lies, its words counted.
        if let Some(cause) = escape {
            if dom.marked.is_empty() {
                FREEZES_EMPTY.fetch_add(1, Ordering::Relaxed);
                if reporting() {
                    let what = LAST_FREEZE.with(|last| last.replace("other"));
                    *lock(&FREEZES_EMPTY_BY)
                        .get_or_insert_with(HashMap::new)
                        .entry(what)
                        .or_default() += 1;
                }
            }
            for &(w, n) in &dom.marked {
                LocalSpace::set_bit(&local.escaped, w / 2);
                local.owner.words[w >> GRANULE_SHIFT].fetch_or(OWNER_LX, Ordering::Relaxed);
                local.pin(w, n);
                if local.config.verify {
                    push_range(&mut dom.escaped_ranges, w, n);
                }
            }
            dom.escaped_words += marked_words;
            self.local_debit(marked_words);
            let stats = &local.stats;
            LocalStats::add(&stats.freezes[cause as usize], 1);
            LocalStats::add(&stats.escaped_objects, dom.marked.len() as u64);
            LocalStats::add(&stats.escaped_words, marked_words as u64);
            collection.escaped = true;
            dom.quiet = true;
            dom.freezes += 1;
            if dom.escaped_words > bound {
                // D.3's whole freeze: the pinned words themselves pass the bound.
                self.freeze_whole(dom, FreezeCause::Bound);
                collection.froze = true;
                return collection;
            }
        } else {
            dom.quiet = dom.marked.is_empty();
        }
        // Recycle in place (D.2 3.): what the line maps leave free.
        dom.marked.sort_unstable();
        let LineMap { kept, freed, holes } = self.line_map(&dom.chunks, &dom.marked);
        // I1's second clause (C.1), under the checking setting: an escaped object's referents are
        // escaped or global — no slot of one names a plain object of the domain.
        if local.config.verify {
            for &(w, n) in &dom.escaped_ranges {
                let mut at = w;
                while at < w + n {
                    let Some(shape) = space.shape_at(at) else {
                        break;
                    };
                    if shape.format.holds_oops() {
                        for k in 0..shape.len {
                            let s = Oop::from_raw(space.load(at + shape.body_offset + k));
                            if self.plain_local_domain(s) == Some(id) {
                                self.local_violation(&format!(
                                    "the escaped object at word {at} of domain {id} (pid {}) \
                                     names the plain local object {s:?} in its slot {k}",
                                    dom.pid
                                ));
                            }
                        }
                    }
                    at += shape.total_words();
                }
            }
        }
        // H's main clause (the review RV-Y3's F5 (a)), under the checking setting: no global or
        // escaped object names a plain object of the domain.
        if local.config.verify {
            self.verify_main_clause(id);
        }
        if local.config.verify {
            let objects = dom.marked.iter().chain(&dom.escaped_ranges);
            let whose = format_args!("domain {} (pid {})", dom.id, dom.pid);
            self.check_holes(&holes, &freed, objects, whose);
        }
        // Every cache keyed by an address learns of it at its next lookup (the item 9 of the
        // brief: a String's positions).
        local.recycles.fetch_add(1, Ordering::Release);
        // The holes opened (D.2 3.: a filler header each, so that the space stays parsable) or
        // poisoned whole (ADR-030 L.3).
        for &(s, e) in &holes {
            self.local_fill(space, s, e);
        }
        for &(s, e) in &freed {
            local.set_owner(s, e, 0);
            self.local_fill(space, s, e);
        }
        collection.holes = holes.len() as u64;
        collection.hole_words = holes.iter().map(|&(s, e)| (e - s) as u64).sum();
        collection.chunks_freed = freed.len() as u64;
        if !freed.is_empty() {
            lock(&local.pool).free.extend(freed);
        }
        dom.chunks = kept;
        dom.holes = holes;
        dom.hole = 0;
        dom.since = 0;
        dom.stress = 0;
        // The footprint bound (D193 (2), (6)): chunk words past the knob's budgets after a
        // collection freeze the domain whole, counted apart.
        let footprint = local.config.footprint_budgets;
        if footprint > 0 && dom.chunk_words() > footprint * local.config.budget_words {
            self.freeze_whole(dom, FreezeCause::Footprint);
            collection.froze = true;
        } else {
            self.local_publish(dom);
        }
        collection
    }

    /// A local collection's mark: from `roots` every plain object of `dom` that is reached, into its
    /// `marked`; escaped, foreign and global objects are not entered (their referents are escaped
    /// or global by I1). Under the checking setting a reference into another domain is a violation.
    fn mark_dom(&self, dom: &mut Dom, roots: &mut LocalRoots<'_>) {
        let local = &self.local;
        let space = self.space3();
        let space_top = space.top();
        let id = dom.id;
        dom.marked.clear();
        let mut stack: Vec<usize> = Vec::new();
        {
            let push = |o: Oop, stack: &mut Vec<usize>| {
                if !o.is_reference() || !self.in_local_space(o) {
                    return;
                }
                let w = self.local_index(o);
                if w >= space_top
                    || local.owner_of(w) & (OWNER_FROZEN | OWNER_DOMAIN) != u64::from(id)
                {
                    return;
                }
                if local.escaped_at(w) || LocalSpace::bit(&local.mark, w / 2) {
                    return;
                }
                LocalSpace::set_bit(&local.mark, w / 2);
                stack.push(w);
            };
            roots(&mut |o: Oop| push(o, &mut stack));
            let verify = local.config.verify;
            while let Some(w) = stack.pop() {
                let Some(shape) = space.shape_at(w) else {
                    continue;
                };
                let n = shape.total_words();
                dom.marked.push((w, n));
                if shape.format.holds_oops() {
                    let b = w + shape.body_offset;
                    for k in 0..shape.len {
                        let s = Oop::from_raw(space.load(b + k));
                        // H's main clause, foreign objects (the review RV-Y3's F5 (a)): no
                        // survivor of this domain names another domain's plain object; the other
                        // domain's survivors are read at its own collections.
                        if verify
                            && let Some(other) = self.plain_local_domain(s)
                            && other != id
                        {
                            self.local_violation(&format!(
                                "the object at word {w} of domain {id} (pid {}) names the plain \
                                 object {s:?} of domain {other} in its slot {k}",
                                dom.pid
                            ));
                        }
                        push(s, &mut stack);
                    }
                }
            }
        }
        // The marks cleared before anything else reads the bitmap.
        for &(w, _) in &dom.marked {
            LocalSpace::clear_bit(&local.mark, w / 2);
        }
    }

    /// What a local collection leaves of `chunks`, its survivors `marked` in address order: per chunk
    /// the line map, its pinned lines and the marked objects' lines, and the free runs between.
    fn line_map(&self, chunks: &[Run], marked: &[Run]) -> LineMap {
        let mut map = LineMap::default();
        for &(s, e) in chunks {
            let lines = (e - s) / LINE_WORDS;
            let mut used = vec![0u64; lines.div_ceil(64)];
            for (l, word) in used.iter_mut().enumerate() {
                let line = s / LINE_WORDS + l * 64;
                *word = self.local.pins.load(line / 64);
                // The pins table's words align with the chunk's lines: chunks begin on a granule,
                // whose lines are a whole number of the table's words.
            }
            let from = marked.partition_point(|&(w, _)| w < s);
            for &(w, n) in &marked[from..] {
                if w >= e {
                    break;
                }
                let first = (w - s) / LINE_WORDS;
                let last = ((w + n).min(e) - 1 - s) / LINE_WORDS;
                for l in first..=last {
                    used[l / 64] |= 1 << (l % 64);
                }
            }
            if used.iter().all(|&word| word == 0) {
                map.freed.push((s, e));
                continue;
            }
            map.kept.push((s, e));
            holes_from_bits(s, e, &used, &mut map.holes);
        }
        map
    }

    /// The hole check (K.2; build notes 2), independent of the line map's code: no word of `objects`,
    /// the survivors and the escaped objects of `whose` domain, lies in a hole or a chunk that is
    /// handed out.
    fn check_holes<'a>(
        &self,
        holes: &[Run],
        freed: &[Run],
        objects: impl Iterator<Item = &'a Run>,
        whose: std::fmt::Arguments<'_>,
    ) {
        let mut sorted = [holes, freed].concat();
        sorted.sort_unstable();
        for &(w, n) in objects {
            let i = sorted.partition_point(|&(_, e)| e <= w);
            if i < sorted.len() && sorted[i].0 < w + n {
                self.local_violation(&format!(
                    "hole check: words {w}..{} of {whose} lie in the hole {}..{}",
                    w + n,
                    sorted[i].0,
                    sorted[i].1
                ));
            }
        }
    }

    /// What its next local collection would check of the parked `dom`, whose process holds `roots`,
    /// with nothing recycled: the mark with its foreign references, and the holes that it would leave.
    fn check_dom(&self, dom: &mut Dom, roots: &[Oop]) {
        if dom.epoch != self.local.epoch.load(Ordering::Acquire) {
            return;
        }
        self.mark_dom(dom, &mut |visit: &mut dyn FnMut(Oop)| {
            roots.iter().for_each(|&oop| visit(oop));
        });
        dom.marked.sort_unstable();
        let map = self.line_map(&dom.chunks, &dom.marked);
        let objects = dom.marked.iter().chain(&dom.escaped_ranges);
        let whose = format_args!("domain {} (pid {})", dom.id, dom.pid);
        self.check_holes(&map.holes, &map.freed, objects, whose);
    }

    /// H's main clause at a local collection of domain `id` (the review RV-Y3's F5 (a)): no slot
    /// of an escaped object of space 3 and none of a global object of the active space names a
    /// plain object of the domain. The escaped objects are read through the records of them
    /// kept under the checking setting: every domain's record in the registry — every domain but
    /// those other workers run now, which read theirs at their own collections; the collecting
    /// domain's own, I1's second clause read them before — and every orphan's in the pool (an
    /// adopter takes its orphan's into its record). The active space is
    /// read below its chunks' published tops (the collecting worker published its own first)
    /// while one worker is attached — the reference executor's: under several, another worker's
    /// dedicated chunk may hold an object whose header and fill are not written yet, and its old
    /// words are no object's. The objects a whole freeze made global in place (F chunks) are
    /// read where a record names them as escaped only: a domain's
    /// chunks are parsable by its own records alone (its holes, its abandoned tails). The frozen
    /// region's (the image's) are not read: its stores pass the site as any global's, and the
    /// region verifier (`frozen-verify`) guards them.
    fn verify_main_clause(&self, id: u32) {
        let own = |s: Oop| self.plain_local_domain(s).filter(|&d| d == id);
        let alone = self.alone();
        let read = self.scan_for(&[], &own, alone);
        if alone {
            self.note_scan(read);
        }
    }

    /// Counts a scan of `read` words for [`Heap::local_scan_wants_stop`]: the first after a stop says
    /// how large the world is that a stop leaves, every later one what it read beyond that.
    fn note_scan(&self, read: usize) {
        let local = &self.local;
        match local.scan_base.load(Ordering::Acquire) {
            0 => {
                let base = read.max(SCAN_BASE_WORDS);
                local.scan_base.store(base, Ordering::Release);
            }
            base => {
                let beyond = read.saturating_sub(base);
                local.scan_beyond.fetch_add(beyond, Ordering::AcqRel);
            }
        }
    }

    /// Whether one worker at most is attached: H's scan reads the active space then alone.
    fn alone(&self) -> bool {
        let slots = self.slots.read();
        let slots = slots.unwrap_or_else(std::sync::PoisonError::into_inner);
        slots.iter().filter(|slot| slot.is_attached()).count() <= 1
    }

    /// The scan of [`verify_main_clause`](Self::verify_main_clause), and of the escaped objects in
    /// `ranges` beside: a slot whose object `plain` gives a domain for is a violation. The active space
    /// is read where `active` says so. Answers the words read.
    fn scan_for(&self, ranges: &[Run], plain: &dyn Fn(Oop) -> Option<u32>, active: bool) -> usize {
        let local = &self.local;
        let space = self.space3();
        let top = space.top();
        let read = Cell::new(0);
        // Reported at once, without the pid, which lies under another lock than the records read.
        let named = |what: &str, at: usize, k: usize, s: Oop, id: u32| {
            self.local_violation(&format!(
                "{what} at word {at} names the plain local object {s:?} of domain {id} in its \
                 slot {k} (H)"
            ));
        };
        let parse = |view: &Space, start: usize, end: usize, what: &str| {
            read.set(read.get() + (end - start));
            let mut at = start;
            while at < end {
                let Some(shape) = view.shape_at(at) else {
                    break;
                };
                let n = shape.total_words();
                if n == 0 || at + n > end {
                    break;
                }
                if shape.format.holds_oops() {
                    for k in 0..shape.len {
                        let s = Oop::from_raw(view.load(at + shape.body_offset + k));
                        if s.is_reference()
                            && self.in_local_space(s)
                            && let Some(id) = plain(s)
                        {
                            named(what, at, k, s, id);
                        }
                    }
                }
                at += n;
            }
        };
        for &(w, n) in ranges {
            if w + n <= top {
                parse(space, w, w + n, "the escaped object");
            }
        }
        for shard in local.registry.iter() {
            let shard = lock(shard);
            for dom in shard.values() {
                if dom.epoch != local.epoch.load(Ordering::Acquire) {
                    continue;
                }
                for &(w, n) in &dom.escaped_ranges {
                    if w + n <= top {
                        parse(space, w, w + n, "the escaped object");
                    }
                }
            }
        }
        // The orphans' escaped objects (the review of WS-Y3b's delta, its item 1).
        for orphan in lock(&local.pool).orphans.iter() {
            for &(w, n) in &orphan.escaped {
                if w + n <= top {
                    parse(space, w, w + n, "an orphan's escaped object");
                }
            }
        }
        if !active {
            return read.get();
        }
        let chunks: Vec<(usize, usize)> = lock(&self.chunks)
            .chunks
            .iter()
            .filter(|c| !c.discarded)
            .map(|c| (c.start, c.top))
            .collect();
        let active = self.active_space();
        for (start, end) in chunks {
            parse(active, start, end, "the global object");
        }
        read.get()
    }

    /// Words `s..e` of space 3 handed back: poisoned under the poisoning setting, else opened by a
    /// filler header (a words object of class 0 over the run).
    fn local_fill(&self, space: &Space, s: usize, e: usize) {
        if self.local.config.poison {
            for k in s..e {
                space.store(k, POISON);
            }
        } else if e - s >= crate::space::HEADER_WORDS {
            let class = ClassIndex::new(0).expect("class index 0");
            let n = e - s - crate::space::HEADER_WORDS;
            if n <= Header0::MAX_SIZE as usize {
                space.store(
                    s,
                    Header0::new(class, Format::Words, Branch::Identity, n as u32).raw(),
                );
                space.store(s + 1, 0);
            }
        }
    }
}

// ADR-037 C.3, F.3 (slices WS-Y2, WS-Y3): the forms of the post-write half, the predicate's tests,
// the local space's allocation, escape, collection, freezes and a stop's take. The out-of-line
// path's entries are a process-wide count, so the tests run one at a time.
#[cfg(test)]
mod tests;
