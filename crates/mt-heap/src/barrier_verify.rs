//! The test that no store bypasses the store site (ADR-033 B.8; the owner's decision D101; slice
//! WS-Z0): the never-shipped feature `barrier-verify`. The default build compiles none of it.
//!
//! # What it checks
//!
//! The store site (`SharedHeap::store_site`) records every store's slot — its word in the
//! active space, which names the holder and the slot at once — into its worker's log. At each
//! collection the leader, before anything is copied, compares every oop slot of every object that
//! existed at the last collection's end (the chunks below the last copy's top, `start..top` each)
//! with the snapshot that collection left, and **fails on any slot whose word changed without a
//! record**, unless the old and the new word are both no reference (ADR-030A F.2 row 5): the orecs
//! the versioned protocol writes through [`crate::PointerBody`] into a binding's or a cell's oop
//! slot (`mt_authority`'s `OrecAt::Inline`, `release_range_unchanged`) are SmallIntegers. It holds
//! both halves' premises at once: a young check needs every store into an old holder seen, a
//! snapshot marker every overwrite of an object older than its snapshot.
//!
//! - **An interval** runs from a snapshot — a collection's end, or the image's load, B.5's range
//!   form over the loaded words (`SharedHeap::loaded_range`) — to the next collection's start.
//!   A heap made empty (`Heap::new`) has no snapshot before its first collection, which compares
//!   nothing.
//! - **The logs** (B.4, B.8): one of [`LOG_RECORDS`] records per worker (2²², 2²⁰ until the review
//!   of slice WS-FC2), in its [`WorkerSlot`], allocated when the worker attaches, never grown (a
//!   settlement's `NoAllocZone` forbids it); a record equal to
//!   the log's last is not appended again (B.4's one-entry filter). The site reaches the log
//!   through a thread-local that names the heap and the slot, set only in
//!   `Heap::register_idle_thread`, never in `attach`, and cleared at detach; the slot records the
//!   thread that registered last, and a store whose thread-local names another heap or none, or
//!   whose slot's registered thread is another, has no buffer — B.4's case that sets the heap's
//!   overflow flag. Here such a store is counted and recorded into the heap's own log of
//!   [`LOG_RECORDS`] records, appended lock-free, so that it is still seen (the count-up's
//!   scratch heap and the tests' handles store before any registration).
//! - **An overflowed interval fails and names itself**: a record past a log's end is counted, and
//!   the next collection fails before it compares, so that a log too small is found, not hidden.
//! - **A log a quarter full asks the interval's end** (slice WS-Y3b): the heap's threshold is
//!   lowered, so that the next chunk a mutator opens collects, and the local space's next refill
//!   refuses, which collects at once ([`SharedHeap::barrier_verify_full`]).
//!   The intervals follow the collections, and under `--low-latency` those are few — the local
//!   spaces take most of the allocation, and the idle trigger and the threshold count the escapes
//!   alone (ADR-037) —, so that the suite's interval after collection 55 had grown past a log's
//!   end; the verifying build alone collects more often, which changes no outcome.
//! - **A failure** names the interval, every changed slot without a record (up to
//!   [`SHOWN_SLOTS`]: its holder's address, class index and length, the slot, the old and the new
//!   word) and their number, on standard error, and aborts the process: the leader holds the
//!   world stopped, so a panic would leave the other workers parked. The tests record failures
//!   instead ([`SharedHeap::barrier_verify_failures`]).
//!
//! What the run verified is reported as the command returns ([`report`]): the intervals, the oop
//! slots compared, the changed ones with a record and between two non-references, the largest
//! log's fill, the stores with no buffer.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mt_core::{Format, Header0, Oop};

use crate::space::{HEADER_WORDS, Space};
use crate::{SharedHeap, WorkerSlot};

/// The records of a worker's log, and of the heap's own: 2²² since the review of slice WS-FC2
/// (m1; B.8 had 2²⁰ a worker). The image suite's largest interval under the reference executor and
/// `MANYTALK_GC_STRESS=10000` had grown to 940 891 to 1 014 334 records of 2²⁰ (90 to 97 %), and
/// one run on the administrator's Windows machine to 1 216 319, which aborted the run for no
/// fault; an interval's stores follow a test's progress against the clock (the MCP tests poll).
/// Each log is 32 MiB, allocated zeroed at a worker's attach (and the heap's own at its
/// creation): on macOS and Linux its pages are backed as the records touch them, so a run's
/// resident size grows by what it records alone; on Windows the process heap commits each log
/// whole, about 2 GiB at 63 workers where 2²⁰ committed 512 MiB.
pub const LOG_RECORDS: usize = 1 << 22;

/// The changed slots without a record a failure lists; the rest are counted.
pub const SHOWN_SLOTS: usize = 20;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The next heap's number (never reused, so a thread-local naming a dropped heap names none).
static NEXT_HEAP: AtomicU64 = AtomicU64::new(1);
/// The next thread's number (0 is no thread).
static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// This thread's number, given at its first use.
    static THREAD: Cell<u64> = const { Cell::new(0) };
    /// The heap and the slot whose log this thread's stores go to (B.4): set in
    /// `Heap::register_idle_thread`, cleared at detach. A raw pointer and a number, so that no
    /// access allocates or registers a destructor.
    static SITE: Cell<(u64, *const WorkerSlot)> = const { Cell::new((0, std::ptr::null())) };
}

fn thread_number() -> u64 {
    THREAD.with(|t| match t.get() {
        0 => {
            let n = NEXT_THREAD.fetch_add(1, Ordering::Relaxed);
            t.set(n);
            n
        }
        n => n,
    })
}

/// A log of records: the slots' words in the active space.
pub(crate) struct Log {
    records: Box<[AtomicU64]>,
    len: AtomicUsize,
    /// Records past the end this interval.
    lost: AtomicU64,
    /// The thread that registered last (B.4), 0 for none: a worker's log only.
    thread: AtomicU64,
}

impl Log {
    fn new() -> Log {
        Log {
            records: crate::space::zeroed_words(LOG_RECORDS),
            len: AtomicUsize::new(0),
            lost: AtomicU64::new(0),
            thread: AtomicU64::new(0),
        }
    }

    /// Appends `word` unless it equals the last record: one thread appends to a worker's log.
    #[inline]
    fn append(&self, word: u64) {
        let n = self.len.load(Ordering::Relaxed);
        if n > 0 && self.records[n - 1].load(Ordering::Relaxed) == word {
            return;
        }
        if n == self.records.len() {
            self.lost.fetch_add(1, Ordering::Relaxed);
            return;
        }
        self.records[n].store(word, Ordering::Relaxed);
        self.len.store(n + 1, Ordering::Relaxed);
    }

    /// Appends `word` from any thread (the heap's own log), without the filter.
    #[inline]
    fn append_shared(&self, word: u64) {
        let n = self.len.fetch_add(1, Ordering::Relaxed);
        match self.records.get(n) {
            Some(record) => record.store(word, Ordering::Relaxed),
            None => {
                self.lost.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// The records appended this interval.
    fn records(&self) -> &[AtomicU64] {
        &self.records[..self.len.load(Ordering::Relaxed).min(self.records.len())]
    }

    fn clear(&self) {
        self.len.store(0, Ordering::Relaxed);
        self.lost.store(0, Ordering::Relaxed);
    }
}

/// A heap's verifier: its number, its own log, its snapshot and its failures.
pub(crate) struct Verifier {
    id: u64,
    /// The stores with no buffer (B.4), appended by any thread.
    unbuffered: Log,
    /// Whether a failure aborts the process (every heap's but the tests').
    abort: AtomicBool,
    /// Whether a log passed its mark this interval ([`SharedHeap::barrier_verify_full`]).
    full: AtomicBool,
    state: Mutex<State>,
}

/// The leader's state, used inside a stop only.
#[derive(Default)]
struct State {
    /// The words of the active space below the snapshot's top, as the snapshot left them.
    words: Vec<u64>,
    /// The chunks' `start..top` below that top.
    ranges: Vec<(usize, usize)>,
    /// What the interval is after: `None` before the first snapshot, `Some(0)` the image's load,
    /// `Some(n)` collection n.
    after: Option<u64>,
    /// One bit per word of the snapshot: recorded this interval.
    marks: Vec<u64>,
    /// The failures recorded where the heap does not abort.
    failures: Vec<String>,
}

/// The totals over every heap of the run, for [`report`].
struct Totals {
    intervals: AtomicU64,
    unchecked: AtomicU64,
    slots: AtomicU64,
    recorded: AtomicU64,
    exempt: AtomicU64,
    unbuffered: AtomicU64,
    fill: AtomicU64,
}

static TOTALS: Totals = Totals {
    intervals: AtomicU64::new(0),
    unchecked: AtomicU64::new(0),
    slots: AtomicU64::new(0),
    recorded: AtomicU64::new(0),
    exempt: AtomicU64::new(0),
    unbuffered: AtomicU64::new(0),
    fill: AtomicU64::new(0),
};

impl Verifier {
    pub(crate) fn new() -> Verifier {
        Verifier {
            id: NEXT_HEAP.fetch_add(1, Ordering::Relaxed),
            unbuffered: Log::new(),
            abort: AtomicBool::new(true),
            full: AtomicBool::new(false),
            state: Mutex::new(State::default()),
        }
    }
}

/// The site's recorder (ADR-033 B.8): the store into the slot at `word` of the active space, into
/// the log of this thread's registered slot, else into the heap's own, counted (B.4's overflow).
/// Allocates nothing, takes no lock, never reaches a safepoint.
#[inline(never)]
pub(crate) fn record(heap: &SharedHeap, word: usize) {
    let verifier = &heap.verify;
    let (id, slot) = SITE.with(Cell::get);
    if id == verifier.id {
        // SAFETY: the thread-local names a slot of the heap numbered `id` (set in
        // `register_idle_thread` from that heap's `Arc<WorkerSlot>`); numbers are never reused, so
        // the heap is `heap`, alive while it is borrowed, and its slot vector holds every slot it
        // ever made until it drops, so the slot is alive too.
        let slot = unsafe { &*slot };
        if let Some(log) = slot.verify.get()
            && log.thread.load(Ordering::Relaxed) == thread_number()
        {
            log.append(word as u64);
            if log.len.load(Ordering::Relaxed) == FULL_MARK {
                heap.barrier_verify_full();
            }
            return;
        }
    }
    verifier.unbuffered.append_shared(word as u64);
    // Appended by any thread: at or past the mark (a worker's log, one thread's, passes it once).
    if verifier.unbuffered.len.load(Ordering::Relaxed) >= FULL_MARK {
        heap.barrier_verify_full();
    }
}

/// The records past which a log asks its interval's end: a quarter of it, the rest the stores
/// until the next chunk a mutator opens or the next local refill (the suite under
/// `--low-latency`, whose allocation is local, stored 2.7 M records in a worker's log between
/// the mark and a global chunk's opening).
const FULL_MARK: usize = LOG_RECORDS / 4;

/// A worker attaches: its log, allocated once (B.8: at attach).
pub(crate) fn attached(slot: &WorkerSlot) {
    slot.verify.get_or_init(Log::new);
}

/// `Heap::register_idle_thread` (B.4): this thread's stores go to `slot`'s log from now on, and
/// the slot's registered thread is this one.
pub(crate) fn register(heap: &SharedHeap, slot: &std::sync::Arc<WorkerSlot>) {
    let log = slot.verify.get_or_init(Log::new);
    log.thread.store(thread_number(), Ordering::Relaxed);
    SITE.with(|s| s.set((heap.verify.id, std::sync::Arc::as_ptr(slot))));
}

/// A handle detaches (B.4): its slot has no registered thread any more, and this thread's
/// thread-local, when it names the slot, is cleared.
pub(crate) fn detached(heap: &SharedHeap, slot: &std::sync::Arc<WorkerSlot>) {
    if let Some(log) = slot.verify.get() {
        log.thread.store(0, Ordering::Relaxed);
    }
    SITE.with(|s| {
        if s.get() == (heap.verify.id, std::sync::Arc::as_ptr(slot)) {
            s.set((0, std::ptr::null()));
        }
    });
}

/// Every log of `heap`: its workers' and its own.
fn logs(heap: &SharedHeap, mut f: impl FnMut(Option<u32>, &Log)) {
    for slot in heap.slots() {
        if let Some(log) = slot.verify.get() {
            f(Some(slot.id()), log);
        }
    }
    f(None, &heap.verify.unbuffered);
}

fn interval_name(after: u64) -> String {
    match after {
        0 => "the interval after the image's load".to_owned(),
        n => format!("the interval after collection {n}"),
    }
}

impl SharedHeap {
    /// Takes the snapshot an interval is compared with (B.8), the world stopped or the heap not yet
    /// shared: the active space's words below `top` and its chunks' `start..top` below it; every
    /// log emptied. `after` names the interval (0: the image's load; n: collection n).
    pub(crate) fn barrier_verify_snapshot(&self, top: usize, after: u64) {
        let space = self.active_space();
        let words: &[std::sync::atomic::AtomicU64] = &space.words;
        let mut state = lock(&self.verify.state);
        let state = &mut *state;
        state.words.clear();
        state
            .words
            .extend(words[..top].iter().map(|w| w.load(Ordering::Relaxed)));
        state.ranges.clear();
        state.ranges.extend(
            crate::lock(&self.chunks)
                .chunks
                .iter()
                .filter(|c| c.start < top)
                .map(|c| (c.start, c.top.min(top))),
        );
        state.after = Some(after);
        logs(self, |_, log| log.clear());
    }

    /// Compares the interval that ends now with its snapshot (B.8), the leader in a stop before
    /// anything is copied out of `space`, the active space: fails on a slot changed without a
    /// record (unless both words are no reference) and on an overflowed log.
    pub(crate) fn barrier_verify_check(&self, space: &Space) {
        self.verify.full.store(false, Ordering::Release);
        let mut state = lock(&self.verify.state);
        let state = &mut *state;
        let Some(after) = state.after.take() else {
            TOTALS.unchecked.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let name = interval_name(after);
        // The logs: an overflowed one fails the interval; the others mark their words.
        let top = state.words.len();
        state.marks.clear();
        state.marks.resize(top.div_ceil(64), 0);
        let mut overflowed = Vec::new();
        let mut unbuffered = 0u64;
        logs(self, |worker, log| {
            let lost = log.lost.load(Ordering::Relaxed);
            let records = log.records();
            match worker {
                Some(w) => {
                    TOTALS
                        .fill
                        .fetch_max(records.len() as u64, Ordering::Relaxed);
                    if lost > 0 {
                        overflowed.push(format!(
                            "worker {w}'s log lost {lost} records past its {LOG_RECORDS}"
                        ));
                    }
                }
                None => {
                    unbuffered = records.len() as u64 + lost;
                    if lost > 0 {
                        overflowed.push(format!(
                            "the heap's own log (stores with no buffer) lost {lost} records past \
                             its {LOG_RECORDS}"
                        ));
                    }
                }
            }
            for record in records {
                let word = record.load(Ordering::Relaxed) as usize;
                if word < top {
                    state.marks[word / 64] |= 1 << (word % 64);
                }
            }
        });
        TOTALS.unbuffered.fetch_add(unbuffered, Ordering::Relaxed);
        if !overflowed.is_empty() {
            self.barrier_verify_fail(
                state,
                format!(
                    "barrier-verify: {name} overflowed and is not verified: {}",
                    overflowed.join("; ")
                ),
            );
            return;
        }
        // The walk: every oop slot of every object of the snapshot's chunks.
        let words: &[std::sync::atomic::AtomicU64] = &space.words;
        let (mut slots, mut recorded, mut exempt) = (0u64, 0u64, 0u64);
        let mut bypassed = 0u64;
        let mut shown = Vec::new();
        for &(start, end) in &state.ranges {
            let mut i = start;
            while i < end {
                let header = Header0::from_raw(state.words[i]);
                let Some(format) = header.live_format() else {
                    shown.push(format!(
                        "  no object's header at word {i}: {:#x}",
                        header.raw()
                    ));
                    bypassed += 1;
                    break;
                };
                let (body, len) = if header.overflow_length() {
                    (HEADER_WORDS + 1, state.words[i + HEADER_WORDS] as usize)
                } else {
                    (HEADER_WORDS, header.size() as usize)
                };
                if format.holds_oops() {
                    for k in 0..len {
                        let w = i + body + k;
                        let (old, new) = (state.words[w], words[w].load(Ordering::Relaxed));
                        slots += 1;
                        if old == new {
                            continue;
                        }
                        if state.marks[w / 64] & (1 << (w % 64)) != 0 {
                            recorded += 1;
                        } else if !Oop::from_raw(old).is_reference()
                            && !Oop::from_raw(new).is_reference()
                        {
                            exempt += 1;
                        } else {
                            bypassed += 1;
                            if shown.len() < SHOWN_SLOTS {
                                shown.push(format!(
                                    "  holder {:#x} (class index {}, {len} slots), slot {k}: \
                                     {old:#x} -> {new:#x}",
                                    space.base + 8 * i as u64,
                                    header.class_index().get(),
                                ));
                            }
                        }
                    }
                }
                let body_words = if format == Format::Bytes {
                    len.div_ceil(8)
                } else {
                    len
                };
                i += body + body_words;
            }
        }
        TOTALS.intervals.fetch_add(1, Ordering::Relaxed);
        TOTALS.slots.fetch_add(slots, Ordering::Relaxed);
        TOTALS.recorded.fetch_add(recorded, Ordering::Relaxed);
        TOTALS.exempt.fetch_add(exempt, Ordering::Relaxed);
        if bypassed > 0 {
            self.barrier_verify_fail(
                state,
                format!(
                    "barrier-verify: {name}: {bypassed} oop slots changed without a record (a \
                     store bypassed the site, ADR-033 B.8):\n{}",
                    shown.join("\n")
                ),
            );
        }
    }

    /// A log a quarter full: the threshold lowered to nothing, so that the next chunk a
    /// mutator opens collects, and under `--low-latency` the next local refill refuses
    /// ([`SharedHeap::barrier_verify_wants_stop`]), which collects at once: the interval ends
    /// before the log does (the collection places the threshold again). Atomic stores: no lock,
    /// no allocation, no safepoint, as the site.
    pub(crate) fn barrier_verify_full(&self) {
        self.verify.full.store(true, Ordering::Release);
        self.threshold.store(0, Ordering::Release);
    }

    /// Whether a log passed its mark since the interval began: the local space's refill then
    /// refuses, so that its allocation's global stop ends the interval.
    pub(crate) fn barrier_verify_wants_stop(&self) -> bool {
        self.verify.full.load(Ordering::Acquire)
    }

    fn barrier_verify_fail(&self, state: &mut State, message: String) {
        if self.verify.abort.load(Ordering::Relaxed) {
            eprintln!("{message}");
            std::process::abort();
        }
        state.failures.push(message);
    }

    /// The tests' form (B.8's seeded defects): a failure is recorded, not aborted on, and
    /// [`SharedHeap::barrier_verify_failures`] answers it.
    pub fn barrier_verify_records_failures(&self) {
        self.verify.abort.store(false, Ordering::Relaxed);
    }

    /// The failures recorded so far, taken (after [`SharedHeap::barrier_verify_records_failures`]).
    pub fn barrier_verify_failures(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.verify.state).failures)
    }

    /// The stores with no buffer this interval (B.4's overflow flag), for the tests.
    #[cfg(test)]
    pub(crate) fn barrier_verify_unbuffered(&self) -> usize {
        self.verify.unbuffered.records().len()
    }
}

/// The records worker slot `slot` appended this interval (the tests).
#[cfg(test)]
pub(crate) fn records_of(slot: &WorkerSlot) -> Vec<u64> {
    slot.verify.get().map_or_else(Vec::new, |log| {
        log.records()
            .iter()
            .map(|r| r.load(Ordering::Relaxed))
            .collect()
    })
}

/// What the run verified, one line: the intervals compared, the oop slots compared, the changed
/// ones with a record and between two non-references, the intervals without a snapshot, the
/// largest worker log's fill and the stores with no buffer.
pub fn report() -> String {
    let t = &TOTALS;
    let get = |a: &AtomicU64| a.load(Ordering::Relaxed);
    format!(
        "barrier-verify: {} intervals verified ({} without a snapshot), {} oop slots compared, {} \
         changed with a record, {} changed between two non-references, no store bypassed the site; \
         the largest worker log held {} of {LOG_RECORDS} records; {} stores with no buffer (B.4)",
        get(&t.intervals),
        get(&t.unchecked),
        get(&t.slots),
        get(&t.recorded),
        get(&t.exempt),
        get(&t.fill),
        get(&t.unbuffered),
    )
}

/// [`report`], on standard error: `manytalk` writes it as the command returns.
pub fn report_to_stderr() {
    eprintln!("{}", report());
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mt_core::{Branch, ClassIndex, WorkerId};

    use super::*;
    use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, ImageMeta, RootSet};

    fn config(workers: u32) -> HeapConfig {
        HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 18,
            workers,
            ..HeapConfig::default()
        }
    }

    fn class(heap: &Heap) -> ClassIndex {
        heap.classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap()
    }

    /// A heap whose holder (four slots) and target survived a collection, so that the interval
    /// now open compares them; failures recorded, not aborted on.
    fn old_pair() -> (Heap, RootSet) {
        let mut heap = Heap::new(config(1));
        heap.register_idle_thread();
        heap.barrier_verify_records_failures();
        let class = class(&heap);
        let mut roots = RootSet::new();
        for len in [4, 1] {
            let o = heap
                .alloc(
                    heap.worker(),
                    &mut roots,
                    AllocRequest::pointers(class, len),
                )
                .unwrap();
            roots.push(o);
        }
        heap.collect(&mut [&mut roots]);
        assert!(heap.barrier_verify_failures().is_empty());
        (heap, roots)
    }

    fn collect(heap: &mut Heap, roots: &mut RootSet) -> Vec<String> {
        heap.collect(&mut [&mut *roots]);
        heap.barrier_verify_failures()
    }

    #[test]
    fn stores_through_the_three_accessors_pass() {
        let (mut heap, mut roots) = old_pair();
        let (holder, target) = (roots[0], roots[1]);
        heap.set_slot(holder, 0, target);
        heap.set_slot_seqcst(holder, 1, target);
        assert!(
            heap.compare_exchange_slot(holder, 2, heap.nil(), target)
                .is_ok()
        );
        assert!(
            heap.compare_exchange_slot(holder, 3, target, target)
                .is_err()
        );
        assert_eq!(collect(&mut heap, &mut roots), Vec::<String>::new());
        // The next interval: a rollback's restoring store is a store like any other.
        let holder = roots[0];
        heap.set_slot(holder, 0, heap.nil());
        assert_eq!(collect(&mut heap, &mut roots), Vec::<String>::new());
    }

    /// B.8's first seeded defect: a reference written straight into the word.
    #[test]
    fn a_reference_written_straight_into_the_word_fails() {
        let (mut heap, mut roots) = old_pair();
        let (holder, target) = (roots[0], roots[1]);
        let (space, i) = heap.locate(holder);
        space.store(i + HEADER_WORDS + 2, target.raw());
        let failures = collect(&mut heap, &mut roots);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("the interval after collection 1: 1 oop slots changed without")
                && failures[0].contains(&format!("holder {:#x}", holder.raw()))
                && failures[0].contains("slot 2:"),
            "{failures:?}"
        );
    }

    /// B.8's second seeded defect: a reference stored through `PointerBody::slots`.
    #[test]
    fn a_reference_stored_through_the_pointer_body_fails() {
        let (mut heap, mut roots) = old_pair();
        let (holder, target) = (roots[0], roots[1]);
        heap.pointer_body(holder).unwrap().slots[1].store(target.raw(), Ordering::SeqCst);
        let failures = collect(&mut heap, &mut roots);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].contains("slot 1:"), "{failures:?}");
    }

    /// B.8's exemption: an orec, a SmallInteger over a SmallInteger, written through
    /// `PointerBody::slots` as `OrecAt::Inline` writes it; a SmallInteger over a reference is not.
    #[test]
    fn an_immediate_over_an_immediate_is_exempt_and_over_a_reference_is_not() {
        let (mut heap, mut roots) = old_pair();
        let (holder, target) = (roots[0], roots[1]);
        heap.set_slot(holder, 0, Oop::small_integer(1).unwrap());
        heap.set_slot(holder, 3, target);
        assert!(collect(&mut heap, &mut roots).is_empty());
        let holder = roots[0];
        let body = heap.pointer_body(holder).unwrap();
        body.slots[0].store(Oop::small_integer(2).unwrap().raw(), Ordering::SeqCst);
        assert!(collect(&mut heap, &mut roots).is_empty());
        let holder = roots[0];
        let body = heap.pointer_body(holder).unwrap();
        body.slots[3].store(Oop::small_integer(3).unwrap().raw(), Ordering::SeqCst);
        let failures = collect(&mut heap, &mut roots);
        assert_eq!(
            failures.len(),
            1,
            "a SmallInteger over a reference: {failures:?}"
        );
        assert!(failures[0].contains("slot 3:"), "{failures:?}");
    }

    /// B.8: an interval whose log overflowed fails and names itself, and compares nothing.
    #[test]
    fn an_overflowed_interval_fails_and_names_itself() {
        let (mut heap, mut roots) = old_pair();
        let holder = roots[0];
        // Two slots in turn, so that the one-entry filter keeps every record.
        for n in 0..=LOG_RECORDS {
            heap.set_slot(holder, n % 2, Oop::small_integer(n as i64).unwrap());
        }
        let failures = collect(&mut heap, &mut roots);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("the interval after collection 1 overflowed")
                && failures[0].contains("worker 0's log lost 1 records"),
            "{failures:?}"
        );
        // The next interval starts empty.
        let holder = roots[0];
        heap.set_slot(holder, 0, heap.nil());
        assert!(collect(&mut heap, &mut roots).is_empty());
    }

    /// B.4's thread-local (the re-check's N1): two handles attached on one thread, one moved to
    /// another; each thread appends to its own slot's log only, and a store on a thread that is no
    /// longer its slot's registered one has no buffer.
    #[test]
    fn each_thread_appends_to_its_own_slot_and_a_moved_handle_leaves_none() {
        let mut heap = Heap::new(config(2));
        heap.barrier_verify_records_failures();
        let shared = Arc::clone(heap.shared());
        let mut other = shared.attach(WorkerId(1));
        let class = class(&heap);
        let mut roots = RootSet::new();
        let a = heap
            .alloc(heap.worker(), &mut roots, AllocRequest::pointers(class, 2))
            .unwrap();
        roots.push(a);
        let b = other
            .alloc(other.worker(), &mut roots, AllocRequest::pointers(class, 2))
            .unwrap();
        roots.push(b);
        // Neither registered yet: both attached on this thread, which has no buffer.
        heap.set_slot(a, 0, Oop::small_integer(1).unwrap());
        assert_eq!(shared.barrier_verify_unbuffered(), 1);
        heap.register_idle_thread();
        heap.set_slot(a, 1, Oop::small_integer(2).unwrap());
        let other = std::thread::spawn(move || {
            other.register_idle_thread();
            other.set_slot(b, 0, Oop::small_integer(3).unwrap());
            other
        })
        .join()
        .unwrap();
        let word = |o: Oop, k: usize| (shared.index(o) + HEADER_WORDS + k) as u64;
        let slots = shared.slots();
        assert_eq!(records_of(&slots[0]), vec![word(a, 1)]);
        assert_eq!(records_of(&slots[1]), vec![word(b, 0)]);
        // Worker 0's handle moves to a third thread, which registers it: this thread's
        // thread-local still names slot 0, whose registered thread is now the other one.
        let heap = std::thread::spawn(move || {
            heap.register_idle_thread();
            heap
        })
        .join()
        .unwrap();
        shared.set_slot(a, 0, Oop::small_integer(4).unwrap());
        assert_eq!(
            records_of(&slots[0]),
            vec![word(a, 1)],
            "no record of this thread's"
        );
        assert_eq!(shared.barrier_verify_unbuffered(), 2);
        drop(other);
        let mut heap = heap;
        heap.collect(&mut [&mut roots]);
        assert!(heap.barrier_verify_failures().is_empty());
    }

    /// B.5's range form at the image's load begins the first interval: a bypass before the
    /// loaded heap's first collection is found by it.
    #[test]
    fn the_loads_range_form_begins_the_first_interval() {
        let (mut heap, mut roots) = old_pair();
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, HeapConfig::default().base, 1 << 18).unwrap();
        let mut heap = loaded.heap;
        heap.register_idle_thread();
        heap.barrier_verify_records_failures();
        let mut roots = RootSet::new();
        roots.extend(loaded.roots);
        let (holder, target) = (roots[0], roots[1]);
        heap.set_slot(holder, 0, target);
        heap.pointer_body(holder).unwrap().slots[3].store(target.raw(), Ordering::SeqCst);
        let failures = collect(&mut heap, &mut roots);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("the interval after the image's load: 1 oop slots")
                && failures[0].contains("slot 3:"),
            "{failures:?}"
        );
    }
}
