//! Zoning's counts in the census (ADR-033 D.2; slice WS-Z1; the measuring build `gc-census`,
//! never shipped): what a young zone's minor collections and an old zone would see, counted on
//! today's one-space heap, every count in words. The owner decides on these counts, with WS-Z2's
//! costs, whether ADR-033's prototypes are built (D.1's two break-evens; D102).
//!
//! # The two meanings of "old" (D.2)
//!
//! - **Stage I** (ADR-033 A.1): the old zone is the image. An object is old when it has no birth
//!   record (the census's `before` allocator: the image's objects), young otherwise.
//! - **Stage T** (A.1, A.4): the old zone is the image and every object that survived twice. An
//!   object is old when it has no birth record or its survival count is 2 or more, unless an open
//!   attempt labels it (never tenured, A.4; read at the object's last collection).
//!
//! **The survival count** (D.2; the integrator's ruling of 2026-11-18 on question 1): the
//! collections an object survived, as stage T ages it — a collection the space's threshold or the
//! nursery knob placed adds one (at most "2 or more"); a requested collection, which stays a full
//! one under zoning (C.3) and in stage T tenures every survivor no open attempt labels (A.4), sets
//! every unlabelled survivor to "2 or more" and adds one to a labelled one. The alternative was one
//! survival at every collection, requested ones too.
//!
//! # What is counted
//!
//! - **Per store** (the census's stores): a `zstore` line by the holder's survival count (`0`,
//!   `1`, `2` for two or more, `image`; D.2's "2 or more" is `2` and `image` together), whether an
//!   open attempt labelled the holder at its last collection, and the value's class or survival
//!   count. Then, for each meaning, a store of a young reference into an old holder — B.3's
//!   predicate — is a **record** of B.4: a word naming the holder, or for a holder of more than
//!   [`LARGE_HOLDER_SLOTS`] slots two words naming the slot as well; appended to the storing
//!   thread's buffer unless it equals the buffer's last record (the one-entry filter); a buffer of
//!   [`BUFFER_WORDS`] words, handed in when full; four buffers a worker in all (the integrator's
//!   ruling on question 4; the alternative, four spares beside the one in use). A thread with no
//!   worker's buffer — no `Heap::register_idle_thread` on it, or the worker's slot registered by
//!   another thread since (B.4) — appends nothing and sets the overflow flag: counted apart.
//! - **Per interval** (between two collections; an `interval` line, its `n` the collection that
//!   ends it, `end` the last): the stores through the accessors, the initialising ones, those of a
//!   reference, the interpreter steps; per meaning the stores of a young reference (`yv_`) and those
//!   of them into a young holder (`yy_`), so that with the stores B.3's three states are counted
//!   (the value not young, the holder young, recorded); per meaning the stores of a young value
//!   into an old holder,
//!   the records appended and those the filter dropped, the distinct records (the remembered set's
//!   size: holders, or holder and slot), the distinct holders, the slots a minor collection would
//!   read (a recorded holder's slots, one for a named slot), the words appended, the buffers handed
//!   in, the most one worker filled, the workers that filled four (the pool overflowed), the records
//!   by a thread with no buffer.
//! - **Per collection** (a `collection` line): the words copied and the objects; the image's words
//!   (no birth record); the first survivals (allocated since the last collection, F); the second
//!   (survival count 1, unlabelled: stage T would tenure them); the labelled objects copied again
//!   (survival count 1 or more, U's part a minor collection copies again) and all labelled ones (U);
//!   the old objects (count 2 or more, unlabelled); the old zone's live words after it under stage
//!   T (the image's and the unlabelled objects now aged 2 or more, L_O); the young survivors in
//!   objects of more than [`LARGE_OBJECT_WORDS`] words (A.9); per meaning the old weak objects and
//!   ephemerons with a young referent at its start; and per meaning the **floating garbage**: the
//!   young words a minor collection would keep only because it counts every old object as reached
//!   — a second trace from every old object's slots through young objects, against the words the
//!   whole collection copied. Weak objects' and ephemerons' slots are no roots of that trace (C.2:
//!   weak in a minor collection), and objects in discarded chunks are left out (§28.4).
//!
//! The count-up's scratch heap (ADR-032 D.4) is no program's: its copies are neither intervals nor
//! collections here, and they leave the birth records as they are.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::{Format, Header0, Oop};

use super::{Birth, Key, Word, bump, lock};
use crate::SharedHeap;
use crate::ids::MixHasher;
use crate::space::{Chunk, Space};

/// The census's hasher (the `IdTable`'s): the birth records and the remembered sets are keyed by
/// address.
pub(super) type Mix = BuildHasherDefault<MixHasher>;

/// A record buffer's words (ADR-030A F.5's size; ADR-033 B.4).
pub const BUFFER_WORDS: usize = 1024;

/// The buffers a worker has in all, the one in use among them (B.4's pool of four; the
/// integrator's ruling of 2026-11-18 on question 4): a worker that fills this many in one interval
/// finds the pool empty, and the overflow flag makes the next collection a full one.
pub const POOL_BUFFERS: u64 = 4;

/// A holder of more than this many slots is recorded with its slot (B.4: the copy's piece size).
pub const LARGE_HOLDER_SLOTS: usize = 256;

/// An object of more than this many words is a large one (A.9: 64 Ki words).
pub const LARGE_OBJECT_WORDS: u64 = 64 * 1024;

/// Stage I's meaning of "old", index 0; stage T's, index 1.
const MEANINGS: usize = 2;

/// What kind of collection the census sees (`SharedHeap::collect_world`'s cause).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GcKind {
    /// Placed by the space's threshold or by the nursery knob: what a zoned heap would make a
    /// minor collection.
    Threshold,
    /// Requested (`collectGarbage`, the runner's, the actor table's, GC stress, a save): full
    /// under zoning too (C.3).
    Requested,
    /// A copy of the count-up's scratch heap: no program's.
    Scratch,
}

/// Whether a birth record makes its object old under meaning `m` (the module's documentation).
fn is_old(m: usize, birth: Option<Birth>) -> bool {
    match birth {
        None => true,
        Some(b) => m == 1 && b.survivals >= 2 && !b.labelled,
    }
}

/// One meaning's remembered set over the current interval.
#[derive(Default)]
struct RemSet {
    /// Stores of a young value into an old holder.
    stores: u64,
    /// Records appended (after the one-entry filter) or set aside for want of a buffer.
    records: u64,
    /// Records the one-entry filter dropped.
    filtered: u64,
    /// Records by a thread with no worker's buffer (B.4: the overflow flag).
    unbuffered: u64,
    /// Record words appended.
    words: u64,
    /// Full buffers handed in.
    handins: u64,
    /// The most buffers one worker filled.
    most: u64,
    /// The workers that filled [`POOL_BUFFERS`] (the pool overflowed).
    overflowed: u64,
    /// The distinct records: (holder, slot) for a named slot, (holder, `u64::MAX`) otherwise.
    distinct: HashSet<(u64, u64), Mix>,
    /// The distinct holders.
    holders: HashSet<u64, Mix>,
    /// The slots a minor collection would read for the distinct records.
    slots: u64,
    /// Records not entered into the distinct sets because a settlement zone forbade their growth.
    lost: u64,
}

/// The set's room reserved at each interval's start, so that a record inside a settlement zone
/// (a `NoAllocZone`, §27.6.8) rarely meets a full table.
const SET_ROOM: usize = 1 << 12;

impl RemSet {
    fn fresh() -> RemSet {
        RemSet {
            distinct: HashSet::with_capacity_and_hasher(SET_ROOM, Mix::default()),
            holders: HashSet::with_capacity_and_hasher(SET_ROOM, Mix::default()),
            ..RemSet::default()
        }
    }

    fn fields(&self, m: usize) -> String {
        let s = ["i", "t"][m];
        format!(
            "oy_{s}={} rec_{s}={} filt_{s}={} dist_{s}={} holders_{s}={} slots_{s}={} \
             words_{s}={} handins_{s}={} most_{s}={} over_{s}={} nobuf_{s}={} lost_{s}={}",
            self.stores,
            self.records,
            self.filtered,
            self.distinct.len(),
            self.holders.len(),
            self.slots,
            self.words,
            self.handins,
            self.most,
            self.overflowed,
            self.unbuffered,
            self.lost
        )
    }
}

/// The current interval's remembered sets (the stores' counters are atomics).
static SETS: Mutex<Option<[RemSet; MEANINGS]>> = Mutex::new(None);

/// The current interval's stores through the accessors, initialising ones, stores of a reference
/// (not initialising), and interpreter steps.
static STORES: AtomicU64 = AtomicU64::new(0);
static INIT_STORES: AtomicU64 = AtomicU64::new(0);
static REF_STORES: AtomicU64 = AtomicU64::new(0);
static STEPS: AtomicU64 = AtomicU64::new(0);

/// Per meaning, the current interval's stores of a young reference (initialising ones among
/// them) and, of those, the stores into a young holder: with the stores and the records, B.3's
/// three states — the value not young, the holder young, recorded — whose costs WS-Z2 reads.
static YOUNG_VALUE: [AtomicU64; MEANINGS] = [AtomicU64::new(0), AtomicU64::new(0)];
static YOUNG_INTO_YOUNG: [AtomicU64; MEANINGS] = [AtomicU64::new(0), AtomicU64::new(0)];

/// The intervals so far: a collection of the program's heap ends one.
static EPOCH: AtomicU64 = AtomicU64::new(0);

/// The `collection` and `interval` lines so far, in order.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The program's collections so far (the scratch heap's left out): the `n` of the next
/// `collection` line.
static COLLECTED: AtomicU64 = AtomicU64::new(0);

/// Each worker's registered thread (B.4: the thread that called `Heap::register_idle_thread`
/// last).
static WORKERS: Mutex<Option<HashMap<u32, std::thread::ThreadId>>> = Mutex::new(None);

/// A thread's buffer state for one meaning, as of interval `epoch`.
#[derive(Clone, Copy, Debug, Default)]
struct Buffer {
    /// The last record appended this interval.
    last: Option<(u64, u64)>,
    /// Words in the buffer in use.
    used: usize,
    /// Buffers filled and handed in this interval.
    filled: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Buffers {
    epoch: u64,
    of: [Buffer; MEANINGS],
}

thread_local! {
    /// The worker whose slot this thread registered (B.4's thread-local), if any.
    static WORKER: Cell<Option<u32>> = const { Cell::new(None) };
    static BUFFERS: Cell<Buffers> = Cell::new(Buffers::default());
}

/// `Heap::register_idle_thread` on this thread for `worker` (B.4: the thread-local is set there
/// and nowhere else).
pub fn register_worker(worker: u32) {
    WORKER.with(|w| w.set(Some(worker)));
    lock(&WORKERS)
        .get_or_insert_with(HashMap::new)
        .insert(worker, std::thread::current().id());
}

/// A handle of `worker` detaches on this thread (B.4: the thread-local is cleared at detach).
pub fn detach_worker(worker: u32) {
    WORKER.with(|w| {
        if w.get() == Some(worker) {
            w.set(None);
        }
    });
}

/// Whether this thread has a worker's buffer (B.4): it registered a worker whose slot no other
/// thread registered since.
fn has_buffer() -> bool {
    let Some(worker) = WORKER.with(Cell::get) else {
        return false;
    };
    lock(&WORKERS)
        .as_ref()
        .and_then(|m| m.get(&worker).copied())
        == Some(std::thread::current().id())
}

/// An interpreter step begins (`step_begins`) or is undone.
pub(super) fn step(by: i64) {
    if by >= 0 {
        STEPS.fetch_add(by as u64, Ordering::Relaxed);
    } else {
        STEPS.fetch_sub(by.unsigned_abs(), Ordering::Relaxed);
    }
}

/// The value's class on a `zstore` line: `imm`, `nil`, `null`, a survival count, `image`, or
/// `ref` for a reference the active space does not hold.
fn value_class(word: Word, contained: bool, birth: Option<Birth>) -> &'static str {
    match word {
        Word::Immediate => "imm",
        Word::Nil => "nil",
        Word::Null => "null",
        Word::Reference if !contained => "ref",
        Word::Reference => survival_class(birth),
    }
}

/// A heap object's survival class: `0`, `1`, `2` (two or more), `image`.
fn survival_class(birth: Option<Birth>) -> &'static str {
    match birth.map(|b| b.survivals) {
        None => "image",
        Some(0) => "0",
        Some(1) => "1",
        Some(_) => "2",
    }
}

/// A store of `value` into slot `slot` of `holder` (the census's `store`): its `zstore` line, the
/// interval's counters and, per meaning, the record B.4 would make. `holder_birth` and
/// `value_birth` are the census's records (`None` for the image's objects and for words that are
/// no heap object); `contained` says whether the value is a reference the active space holds.
#[allow(clippy::too_many_arguments)]
pub(super) fn store(
    heap: &SharedHeap,
    holder: Oop,
    slot: usize,
    init: bool,
    holder_birth: Option<Birth>,
    value: Word,
    contained: bool,
    value_birth: Option<Birth>,
) {
    STORES.fetch_add(1, Ordering::Relaxed);
    if init {
        INIT_STORES.fetch_add(1, Ordering::Relaxed);
    } else if value.is_reference() {
        REF_STORES.fetch_add(1, Ordering::Relaxed);
    }
    bump(
        Key::ZStore {
            init,
            holder: survival_class(holder_birth),
            labelled: holder_birth.is_some_and(|b| b.labelled),
            value: value_class(value, contained, value_birth),
        },
        1,
    );
    if value != Word::Reference || !contained || value_birth.is_none() {
        return;
    }
    let mut slots = None;
    for m in 0..MEANINGS {
        if is_old(m, value_birth) {
            continue;
        }
        YOUNG_VALUE[m].fetch_add(1, Ordering::Relaxed);
        // An initialising store's holder was allocated in the same step: young, never recorded.
        if init || !is_old(m, holder_birth) {
            YOUNG_INTO_YOUNG[m].fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let len = *slots.get_or_insert_with(|| heap.len(holder));
        record(m, holder.raw(), slot as u64, len);
    }
}

/// One record of meaning `m` (the module's documentation), into the current interval's sets and
/// this thread's buffers.
fn record(m: usize, holder: u64, slot: u64, len: usize) {
    let buffered = has_buffer();
    let epoch = EPOCH.load(Ordering::Acquire);
    let mut state = BUFFERS.with(Cell::get);
    if state.epoch != epoch {
        state = Buffers {
            epoch,
            ..Buffers::default()
        };
    }
    let mut sets = lock(&SETS);
    let sets = sets.get_or_insert_with(|| [RemSet::fresh(), RemSet::fresh()]);
    let buffer = buffered.then_some(&mut state.of[m]);
    record_into(&mut sets[m], buffer, holder, slot, len);
    BUFFERS.with(|b| b.set(state));
}

/// [`record`]'s rule over one meaning's set and the storing thread's buffer (`None`: the thread
/// has no worker's buffer, B.4).
fn record_into(set: &mut RemSet, buffer: Option<&mut Buffer>, holder: u64, slot: u64, len: usize) {
    let large = len > LARGE_HOLDER_SLOTS;
    let key = (holder, if large { slot } else { u64::MAX });
    let words = if large { 2 } else { 1 };
    set.stores += 1;
    match buffer {
        Some(buffer) => {
            if buffer.last == Some(key) {
                set.filtered += 1;
                return;
            }
            buffer.last = Some(key);
            if buffer.used + words > BUFFER_WORDS {
                buffer.used = 0;
                buffer.filled += 1;
                set.handins += 1;
                set.most = set.most.max(buffer.filled);
                if buffer.filled == POOL_BUFFERS {
                    set.overflowed += 1;
                }
            }
            buffer.used += words;
            set.words += words as u64;
        }
        None => set.unbuffered += 1,
    }
    set.records += 1;
    // The distinct sets, which must not grow inside a settlement zone (a debug build's allocator
    // refuses there; §27.6.8).
    let room = !mt_core::no_alloc::is_active();
    if !set.distinct.contains(&key) {
        if room || set.distinct.len() < set.distinct.capacity() {
            set.distinct.insert(key);
            set.slots += if large { 1 } else { len as u64 };
        } else {
            set.lost += 1;
        }
    }
    if (room || set.holders.len() < set.holders.capacity()) && !set.holders.contains(&holder) {
        set.holders.insert(holder);
    }
}

/// The current interval's line, `n` its collection or `end`; with `reset`, the counters start
/// again (a collection ends the interval).
fn interval_line(n: &str, reset: bool) -> String {
    let take = |c: &AtomicU64| {
        if reset {
            c.swap(0, Ordering::Relaxed)
        } else {
            c.load(Ordering::Relaxed)
        }
    };
    let (stores, init, refs, steps) = (
        take(&STORES),
        take(&INIT_STORES),
        take(&REF_STORES),
        take(&STEPS),
    );
    let states = format!(
        "yv_i={} yy_i={} yv_t={} yy_t={}",
        take(&YOUNG_VALUE[0]),
        take(&YOUNG_INTO_YOUNG[0]),
        take(&YOUNG_VALUE[1]),
        take(&YOUNG_INTO_YOUNG[1])
    );
    let mut sets = lock(&SETS);
    let fresh = || [RemSet::fresh(), RemSet::fresh()];
    let fields = {
        let sets = sets.get_or_insert_with(fresh);
        format!("{} {}", sets[0].fields(0), sets[1].fields(1))
    };
    if reset {
        *sets = Some(fresh());
    }
    format!(
        "gc-census: interval n={n} stores={stores} initstores={init} refstores={refs} \
         steps={steps} {states} {fields}"
    )
}

/// What a collection's start found, for its end (the floating garbage, the weak objects).
struct Pending {
    kind: GcKind,
    /// The young objects (from-space index, words) each meaning's second trace marked.
    marked: [Vec<(usize, u64)>; MEANINGS],
    /// Old weak objects and old ephemerons with a young referent, per meaning.
    weak: [u64; MEANINGS],
    ephemerons: [u64; MEANINGS],
    /// Floating garbage per meaning, words (after the copy).
    floating: [u64; MEANINGS],
    /// The from-space words walked.
    walked: u64,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

/// A bitmap over word indices.
struct Bits(Vec<u64>);

impl Bits {
    fn new(words: usize) -> Bits {
        Bits(vec![0; words.div_ceil(64)])
    }
    #[inline]
    fn get(&self, i: usize) -> bool {
        self.0
            .get(i / 64)
            .is_some_and(|w| w & (1u64 << (i % 64)) != 0)
    }
    #[inline]
    fn set(&mut self, i: usize) {
        if let Some(w) = self.0.get_mut(i / 64) {
            *w |= 1u64 << (i % 64);
        }
    }
}

/// A collection of the heap whose from-space is `from` and whose chunk table was `chunks` starts,
/// the world stopped, before anything moves: the interval ends, and the weak objects and the second
/// trace are read from the intact from-space.
pub(crate) fn collection_starts(from: &Space, chunks: &[Chunk], kind: GcKind) {
    if kind == GcKind::Scratch {
        *lock(&PENDING) = Some(Pending {
            kind,
            marked: [Vec::new(), Vec::new()],
            weak: [0; MEANINGS],
            ephemerons: [0; MEANINGS],
            floating: [0; MEANINGS],
            walked: 0,
        });
        return;
    }
    let n = COLLECTED.load(Ordering::Acquire);
    let line = interval_line(&n.to_string(), true);
    lock(&LINES).push(line);
    EPOCH.fetch_add(1, Ordering::AcqRel);
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    let view = from;
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    let view = from.view();
    let top = view.top();
    let base = from.base;
    // The young objects of each meaning, by their header's index.
    let mut young = [Bits::new(top), Bits::new(top)];
    if let Some(births) = lock(&super::BIRTHS).as_ref() {
        for (&addr, &b) in births {
            if !from.covers(addr) {
                continue;
            }
            let i = ((addr - base) >> 3) as usize;
            if i >= top {
                continue;
            }
            young[0].set(i);
            if !is_old(1, Some(b)) {
                young[1].set(i);
            }
        }
    }
    let discarded: Vec<(usize, usize)> = chunks
        .iter()
        .filter(|c| c.discarded)
        .map(|c| (c.start, c.top))
        .collect();
    let in_discarded = |i: usize| discarded.iter().any(|&(s, t)| i >= s && i < t);
    // The young object a word refers to, if any, by meaning.
    let young_at = |young: &Bits, w: u64| -> Option<usize> {
        let oop = Oop::from_raw(w);
        if !oop.is_reference() || !from.covers(w) {
            return None;
        }
        let j = ((w - base) >> 3) as usize;
        (j < top && young.get(j) && !in_discarded(j)).then_some(j)
    };
    let mut marks = [Bits::new(top), Bits::new(top)];
    let mut stacks: [Vec<usize>; MEANINGS] = [Vec::new(), Vec::new()];
    let mut marked: [Vec<(usize, u64)>; MEANINGS] = [Vec::new(), Vec::new()];
    let mut weak = [0u64; MEANINGS];
    let mut ephemerons = [0u64; MEANINGS];
    let mut walked = 0u64;
    for chunk in chunks.iter().filter(|c| !c.discarded) {
        let mut i = chunk.start;
        while i < chunk.top.min(top) {
            let Some(shape) = view.shape_at(i) else {
                break;
            };
            let n = shape.total_words();
            walked += n as u64;
            let body = i + shape.body_offset;
            let slots = || (body..body + shape.len.min(n)).map(|s| view.load(s));
            for m in 0..MEANINGS {
                if young[m].get(i) {
                    continue;
                }
                match shape.format {
                    Format::Weak | Format::Ephemeron => {
                        if slots().any(|w| young_at(&young[m], w).is_some()) {
                            if shape.format == Format::Weak {
                                weak[m] += 1;
                            } else {
                                ephemerons[m] += 1;
                            }
                        }
                    }
                    Format::Pointers | Format::CompiledCode => {
                        for w in slots() {
                            if let Some(j) = young_at(&young[m], w)
                                && !marks[m].get(j)
                            {
                                marks[m].set(j);
                                stacks[m].push(j);
                            }
                        }
                    }
                    Format::Bytes | Format::Words => {}
                }
            }
            i += n.max(1);
        }
    }
    // The second trace: through young objects only, each old object a root.
    for m in 0..MEANINGS {
        while let Some(j) = stacks[m].pop() {
            let Some(shape) = view.shape_at(j) else {
                continue;
            };
            let n = shape.total_words();
            marked[m].push((j, n as u64));
            if !matches!(shape.format, Format::Pointers | Format::CompiledCode) {
                continue;
            }
            let body = j + shape.body_offset;
            for s in body..body + shape.len.min(n) {
                if let Some(k) = young_at(&young[m], view.load(s))
                    && !marks[m].get(k)
                {
                    marks[m].set(k);
                    stacks[m].push(k);
                }
            }
        }
    }
    *lock(&PENDING) = Some(Pending {
        kind,
        marked,
        weak,
        ephemerons,
        floating: [0; MEANINGS],
        walked,
    });
}

/// The copy is done, from-space not yet reset: the second trace's marked objects that the
/// collection did not copy (no forwarding header) are the floating garbage.
pub(crate) fn copied(from: &Space) {
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    let view = from;
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    let view = from.view();
    let mut pending = lock(&PENDING);
    let Some(p) = pending.as_mut() else {
        return;
    };
    for m in 0..MEANINGS {
        p.floating[m] = p.marked[m]
            .iter()
            .filter(|&&(j, _)| {
                !Header0::from_raw(view.load(j))
                    .forwarding_address()
                    .is_some_and(|a| a != 0)
            })
            .map(|&(_, n)| n)
            .sum();
    }
}

/// The collection ended: `moves` names every object it copied (old address, new address, words);
/// `to_base` is the to-space's base and `labelled` the word ranges of its chunks an open attempt
/// labels. The records follow their objects, aged as the module's documentation says; every other
/// record is dropped (its object is dead). Answers `false` for the count-up's scratch copies, which
/// leave the records as they are.
pub(super) fn collection_ends(
    births: &mut Option<HashMap<u64, Birth, Mix>>,
    moves: &[(u64, u64, u64)],
    to_base: u64,
    labelled: &[(usize, usize)],
) -> bool {
    let Some(p) = lock(&PENDING).take() else {
        return false;
    };
    if p.kind == GcKind::Scratch {
        return false;
    }
    let requested = p.kind == GcKind::Requested;
    let is_labelled = |to: u64| {
        if labelled.is_empty() {
            return false;
        }
        let i = ((to - to_base) >> 3) as usize;
        labelled.iter().any(|&(s, t)| i >= s && i < t)
    };
    #[derive(Default)]
    struct Counts {
        copied: u64,
        objects: u64,
        image: u64,
        first: u64,
        second: u64,
        again: u64,
        old: u64,
        labelled: u64,
        old_live: u64,
        large: u64,
    }
    let mut c = Counts::default();
    let old = births.take();
    let mut next: HashMap<u64, Birth, Mix> =
        HashMap::with_capacity_and_hasher(moves.len(), Mix::default());
    for &(from, to, words) in moves {
        let lab = is_labelled(to);
        c.copied += words;
        c.objects += 1;
        if lab {
            c.labelled += words;
        }
        let Some(b) = old.as_ref().and_then(|m| m.get(&from).copied()) else {
            c.image += words;
            c.old_live += words;
            continue;
        };
        let s = b.survivals;
        if s == 0 {
            c.first += words;
        } else if lab {
            c.again += words;
        } else if s == 1 {
            c.second += words;
        } else {
            c.old += words;
        }
        if words > LARGE_OBJECT_WORDS && (s <= 1 || lab) {
            c.large += words;
        }
        let survivals = if requested && !lab { 2 } else { (s + 1).min(2) };
        if survivals >= 2 && !lab {
            c.old_live += words;
        }
        next.insert(
            to,
            Birth {
                young: false,
                survivals,
                labelled: lab,
                ..b
            },
        );
    }
    *births = Some(next);
    let n = COLLECTED.fetch_add(1, Ordering::AcqRel);
    lock(&LINES).push(format!(
        "gc-census: collection n={n} cause={} copied={} objects={} image={} first={} second={} \
         again={} old={} labelled={} oldlive_t={} large={} weak_i={} eph_i={} weak_t={} eph_t={} \
         floating_i={} floating_t={} walked={}",
        if requested { "requested" } else { "threshold" },
        c.copied,
        c.objects,
        c.image,
        c.first,
        c.second,
        c.again,
        c.old,
        c.labelled,
        c.old_live,
        c.large,
        p.weak[0],
        p.ephemerons[0],
        p.weak[1],
        p.ephemerons[1],
        p.floating[0],
        p.floating[1],
        p.walked
    ));
    true
}

/// The report's zoning lines: every `collection` and `interval` line in order, then the open
/// interval's as `interval n=end`.
pub(super) fn report_lines(text: &mut String) {
    for line in lock(&LINES).iter() {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(&interval_line("end", false));
    text.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B.4's buffer and filter: a repeat of the last record is dropped, a record for a holder of
    /// more than 256 slots takes two words and names its slot, and the fourth buffer a worker
    /// fills overflows its pool of four; a thread with no worker's buffer appends nothing and
    /// filters nothing.
    #[test]
    fn the_filter_the_buffers_and_the_pool() {
        let mut set = RemSet::fresh();
        let mut buffer = Buffer::default();
        // Two stores into one small holder: one record, one filtered.
        record_into(&mut set, Some(&mut buffer), 0x1000, 3, 16);
        record_into(&mut set, Some(&mut buffer), 0x1000, 5, 16);
        // Another holder between: both recorded again.
        record_into(&mut set, Some(&mut buffer), 0x2000, 0, 16);
        record_into(&mut set, Some(&mut buffer), 0x1000, 3, 16);
        assert_eq!(
            (set.stores, set.records, set.filtered, set.words),
            (4, 3, 1, 3)
        );
        assert_eq!(
            (set.distinct.len(), set.holders.len(), set.slots),
            (2, 2, 32)
        );
        // A large holder: each slot its own record of two words, 512 to a buffer; the 2 049th
        // record finds four buffers filled, and the fourth hand-in overflows the pool.
        let mut set = RemSet::fresh();
        let mut buffer = Buffer::default();
        for slot in 0..2049u64 {
            record_into(&mut set, Some(&mut buffer), 0x3000, slot, 4096);
        }
        assert_eq!(
            (set.records, set.words, set.handins, set.most),
            (2049, 4098, 4, 4)
        );
        assert_eq!((set.overflowed, set.slots, set.unbuffered), (1, 2049, 0));
        assert_eq!((set.distinct.len(), set.holders.len()), (2049, 1));
        // No buffer: every record is unbuffered and none is filtered.
        let mut set = RemSet::fresh();
        record_into(&mut set, None, 0x1000, 0, 16);
        record_into(&mut set, None, 0x1000, 0, 16);
        assert_eq!(
            (set.records, set.unbuffered, set.filtered, set.words),
            (2, 2, 0, 0)
        );
        assert_eq!(set.distinct.len(), 1);
    }

    /// The thread-local of B.4: set by a registration, cleared by its worker's detach, and a
    /// buffer only while no other thread registered the same worker since.
    #[test]
    fn a_buffer_needs_the_last_registration() {
        assert!(!has_buffer());
        register_worker(4242);
        assert!(has_buffer());
        std::thread::spawn(|| register_worker(4242)).join().unwrap();
        assert!(!has_buffer(), "another thread registered the worker since");
        register_worker(4242);
        assert!(has_buffer());
        detach_worker(4241);
        assert!(has_buffer(), "another worker's detach");
        detach_worker(4242);
        assert!(!has_buffer());
    }
}
