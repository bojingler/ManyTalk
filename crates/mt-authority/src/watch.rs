//! Watched cells (slice WS-K89; ADR-011 B.1 and C.4 as amended, ADR-019's note of the slice): a
//! process that waits for its inputs without polling — the MCP endpoint (ADR-035's amendment of
//! WS-K89) — registers the cells it consumes, and every publication of a new value into one of them
//! signals it, so that its wait ([`EventSink`], the scheduler's per-process event count) ends.
//!
//! # The choke point
//!
//! A cell's value is stored by [`crate::shared::store_value`] alone — every path: an ordinary write
//! (`shared::write_cell`), a grant holder's in-place write (`shared::write_granted_cell`), a
//! transaction's commit and Level 0's release (`tm::Tx::commit`, `tm::Tx::release_level0`), a
//! family's fold in place (`tm::Tx::fold`), a rollback's undo (`shared::restore_value`, which
//! `mt-interp`'s `replay_undo` calls) —, and announced by [`published`] once the value is visible to
//! a reader: after the cell's orec is released, never before (a reader woken by the signal that
//! read the old value would wait again, and the wake would be lost). The store and the announcement
//! are two calls because the release sits between them; in debug builds every store counts as
//! unannounced on its thread until its announcement ([`unannounced`]), which the executor asserts
//! is none at the end of every run, so that a store path that forgets its announcement fails the
//! tests rather than losing a wake. `shared::initialise` stores a fresh storage's cells, which
//! nobody can have registered yet, and announces nothing.
//!
//! # The registry
//!
//! One per operating-system process, as the global version clock is (`shared::GVC`): an entry is
//! the shared heap's address (the session's), the storage's identity hash (ADR-001: stable across
//! collections, so that the registry holds no reference the collector would have to trace), the
//! cell (an index, or [`ANY_CELL`]), the watching process's pid and the weak sink that signals it
//! — its scheduler, which the registry never keeps alive. Two storages of one session with equal
//! hashes, a rare 32-bit collision, signal each other's watchers when both are watched: a spurious
//! signal, which a waiter tolerates since it looks at its inputs again (ADR-011 B.2).
//!
//! Which storages the registry may hold is in the storages themselves: the [`so::WATCHED`] bit of
//! the `STATE` word, set by [`watch`] under the registry's lock. An announcement first reads that
//! word — sequentially consistent, after the value's own sequentially consistent store or release,
//! so that a registration at the same moment either sees the value (the waiter looks at its inputs
//! after registering) or is seen here (Dekker's pairing) — and with the bit clear answers at once:
//! a store into a storage nobody watches costs that one load, lock-free, whatever else this
//! process watches. With the bit set it takes the lock and scans the registrations; a storage left
//! without any loses its bit there or at its last [`unwatch`].
//! Signals are sent under the registry's lock; a sink takes the scheduler's locks and never this
//! one, so the order is fixed. Nothing here allocates once an entry is in: an announcement runs
//! inside a commit's allocation-free step (ADR-019 D.6).

use std::sync::{Mutex, PoisonError, Weak};

use mt_core::Oop;
use mt_core::layout::shared_storage_object as so;
use mt_heap::SharedHeap;

/// What a watched cell's publication signals: the scheduler of the watching process's session,
/// which counts the signal against the process and wakes it (`mt_sched::Scheduler::signal`).
pub trait EventSink: Send + Sync {
    /// Signals process `pid`; `false` when the session holds no such process.
    fn signal(&self, pid: u64) -> bool;

    /// Whether the session still holds process `pid`: a registration of a process that ended
    /// without withdrawing it goes at the next registration ([`watch`]).
    fn holds(&self, pid: u64) -> bool;
}

/// The cell index of a registration that every cell of the storage matches.
pub const ANY_CELL: usize = usize::MAX;

/// One registration.
struct Entry {
    heap: usize,
    hash: u32,
    index: usize,
    pid: u64,
    sink: Weak<dyn EventSink>,
}

/// The registrations of every session of this operating-system process.
static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

#[cfg(debug_assertions)]
thread_local! {
    /// Debug builds: the stores of this thread not yet announced ([`unannounced`]).
    static UNANNOUNCED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn heap_key(heap: &SharedHeap) -> usize {
    std::ptr::from_ref(heap) as usize
}

fn entries() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    ENTRIES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sets or clears `storage`'s [`so::WATCHED`] bit with a compare-exchange loop, as every change of
/// its `STATE` word is made (`shared::update_state`, `grants::mark_pending_external`); the other
/// bits are kept. The caller holds the registry's lock. Allocation-free.
fn mark_watched(heap: &SharedHeap, storage: Oop, on: bool) {
    loop {
        let current = heap.slot_seqcst(storage, so::STATE);
        let Some(word) = current.small_integer_value() else {
            return;
        };
        let next = if on {
            word | so::WATCHED
        } else {
            word & !so::WATCHED
        };
        if next == word {
            return;
        }
        let Some(next) = Oop::small_integer(next) else {
            return;
        };
        if heap
            .compare_exchange_slot(storage, so::STATE, current, next)
            .is_ok()
        {
            return;
        }
    }
}

/// Whether `storage`'s `STATE` word carries [`so::WATCHED`]: the announcement's one load.
#[inline]
fn is_watched(heap: &SharedHeap, storage: Oop) -> bool {
    heap.slot_seqcst(storage, so::STATE)
        .small_integer_value()
        .is_some_and(|word| word & so::WATCHED != 0)
}

/// Registers process `pid` of `sink`'s session as a watcher of cell `index` (0-based, or
/// [`ANY_CELL`]) of `storage`: every later publication there signals it. A registration that
/// exists already is kept as it is. The storage's [`so::WATCHED`] bit is set before the lock goes;
/// the caller looks at the cell after this returns, never before: a value published meanwhile is
/// then either seen there or signalled (the store's load of the bit, sequentially consistent,
/// after its value's own sequentially consistent store or release). Whether the registration is new.
pub fn watch(
    heap: &SharedHeap,
    storage: Oop,
    index: usize,
    pid: u64,
    sink: Weak<dyn EventSink>,
) -> bool {
    let key = heap_key(heap);
    let hash = heap.ident_hash(storage);
    let mut entries = entries();
    // The registrations of ended processes and of dropped sessions go first: the registry holds
    // the live watchers alone, whatever ended without withdrawing its own.
    entries.retain(|e| e.sink.upgrade().is_some_and(|sink| sink.holds(e.pid)));
    let exists = entries.iter().any(|e| {
        e.heap == key && e.hash == hash && e.index == index && e.pid == pid && e.sink.ptr_eq(&sink)
    });
    if !exists {
        entries.push(Entry {
            heap: key,
            hash,
            index,
            pid,
            sink,
        });
    }
    mark_watched(heap, storage, true);
    !exists
}

/// Withdraws process `pid`'s registration of cell `index` of `storage` (in `sink`'s session); none
/// is no error. The storage's [`so::WATCHED`] bit goes with its last registration.
pub fn unwatch(
    heap: &SharedHeap,
    storage: Oop,
    index: usize,
    pid: u64,
    sink: &Weak<dyn EventSink>,
) {
    let key = heap_key(heap);
    let hash = heap.ident_hash(storage);
    let mut entries = entries();
    entries.retain(|e| {
        !(e.heap == key
            && e.hash == hash
            && e.index == index
            && e.pid == pid
            && e.sink.ptr_eq(sink))
            && e.sink.strong_count() > 0
    });
    if !entries.iter().any(|e| e.heap == key && e.hash == hash) {
        mark_watched(heap, storage, false);
    }
}

/// Withdraws every registration of process `pid` of `sink`'s session (its stop). The storages'
/// bits stay until their next announcement finds no registration ([`published`]).
pub fn unwatch_all(pid: u64, sink: &Weak<dyn EventSink>) {
    entries().retain(|e| !(e.pid == pid && e.sink.ptr_eq(sink)) && e.sink.strong_count() > 0);
}

/// Withdraws every registration of process `pid` of the session whose sink is at `sink` — its
/// scheduler, which calls this when the process ends (`mt_sched::Scheduler`'s settlement of a
/// process that registered), so that a pid's next life inherits none. As [`unwatch_all`].
pub fn unwatch_process(pid: u64, sink: *const ()) {
    entries().retain(|e| {
        !(e.pid == pid && Weak::as_ptr(&e.sink).cast::<()>() == sink) && e.sink.strong_count() > 0
    });
}

/// How many registrations process `pid` of `sink`'s session holds (diagnostics and tests).
pub fn watched_by(pid: u64, sink: &Weak<dyn EventSink>) -> usize {
    entries()
        .iter()
        .filter(|e| e.pid == pid && e.sink.ptr_eq(sink))
        .count()
}

/// Counts a store of a cell's value as unannounced on this thread (debug builds); the store's
/// path announces it with [`published`] once the value is visible.
#[inline]
pub(crate) fn stored() {
    #[cfg(debug_assertions)]
    UNANNOUNCED.with(|c| c.set(c.get() + 1));
}

/// The stores of this thread not yet announced: zero whenever no store path is under way, which
/// the executor asserts at the end of every run in debug builds (always zero in release builds).
pub fn unannounced() -> u64 {
    #[cfg(debug_assertions)]
    return UNANNOUNCED.with(std::cell::Cell::get);
    #[cfg(not(debug_assertions))]
    0
}

/// **The choke point of publication**: cell `index` (0-based) of `storage` holds a new value that
/// every reader sees — its orec released, a commit's after every release. Signals every process
/// registered for the cell. Allocation-free; one sequentially consistent load of the storage's
/// `STATE` word when nobody watches it ([`so::WATCHED`] clear), exact and lock-free.
#[inline]
pub fn published(heap: &SharedHeap, storage: Oop, index: usize) {
    #[cfg(debug_assertions)]
    UNANNOUNCED.with(|c| c.set(c.get().saturating_sub(1)));
    if is_watched(heap, storage) {
        signal_watchers(heap, storage, index);
    }
}

/// The watched storage's announcement: under the registry's lock, every registration of the cell
/// is signalled; a storage none of whose registrations is left — its watcher ended without
/// withdrawing it ([`unwatch_all`], [`unwatch_process`]) — loses its bit here, so that its later
/// stores take the fast path again. Allocation-free.
#[cold]
fn signal_watchers(heap: &SharedHeap, storage: Oop, index: usize) {
    let hash = heap.ident_hash(storage);
    let key = heap_key(heap);
    let entries = entries();
    let mut registered = false;
    for e in entries.iter().filter(|e| e.heap == key && e.hash == hash) {
        registered = true;
        if (e.index == ANY_CELL || e.index == index)
            && let Some(sink) = e.sink.upgrade()
        {
            sink.signal(e.pid);
        }
    }
    if !registered {
        mark_watched(heap, storage, false);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A sink that records its signals, and runs a probe at each: what a woken reader would see.
    pub(crate) struct Recorder {
        pub(crate) signals: AtomicU64,
        pub(crate) probe: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
        /// A pid the session no longer holds (`EventSink::holds`), or none.
        pub(crate) ended: AtomicU64,
    }

    impl Recorder {
        pub(crate) fn new() -> Arc<Recorder> {
            let recorder = Arc::new(Recorder {
                signals: AtomicU64::new(0),
                probe: Mutex::new(None),
                ended: AtomicU64::new(0),
            });
            // A std mutex may set itself up at its first lock: not inside a store's
            // allocation-free step.
            drop(recorder.probe.lock().unwrap());
            recorder
        }

        pub(crate) fn weak(self: &Arc<Self>) -> Weak<dyn EventSink> {
            let sink: Arc<dyn EventSink> = self.clone();
            Arc::downgrade(&sink)
        }

        pub(crate) fn count(&self) -> u64 {
            self.signals.load(Ordering::SeqCst)
        }
    }

    impl EventSink for Recorder {
        fn signal(&self, _pid: u64) -> bool {
            self.signals.fetch_add(1, Ordering::SeqCst);
            if let Some(probe) = self.probe.lock().unwrap().as_ref() {
                probe();
            }
            true
        }

        fn holds(&self, pid: u64) -> bool {
            self.ended.load(Ordering::SeqCst) != pid
        }
    }

    #[test]
    fn a_registration_of_an_ended_process_or_a_dropped_session_goes_at_the_next() {
        // `watch` keeps the live watchers alone: an entry whose process its session no longer
        // holds, or whose session is gone, is removed when anyone registers.
        let mut heap = mt_heap::Heap::new(mt_heap::HeapConfig::default());
        let mut roots = mt_heap::RootSet::new();
        let req = mt_heap::AllocRequest::new(
            mt_core::ClassIndex::new(1).unwrap(),
            mt_core::Format::Pointers,
            mt_core::layout::shared_storage_object::slot_count(2),
        )
        .with_tag(mt_core::Tag::RUNTIME);
        let s = heap.alloc(mt_core::WorkerId(0), &mut roots, req).unwrap();
        crate::shared::initialise(&heap, s, 2, Oop::small_integer(0).unwrap(), Oop::NULL);
        roots.push(s);
        let alive = Recorder::new();
        watch(&heap, s, 0, 7, alive.weak());
        watch(&heap, s, 1, 8, alive.weak());
        let gone = Recorder::new();
        watch(&heap, s, 0, 9, gone.weak());
        drop(gone);
        alive.ended.store(7, Ordering::SeqCst);
        watch(&heap, s, 1, 10, alive.weak());
        assert_eq!(watched_by(7, &alive.weak()), 0, "its process ended");
        assert_eq!(watched_by(8, &alive.weak()), 1);
        assert_eq!(watched_by(10, &alive.weak()), 1);
        assert!(
            entries()
                .iter()
                .all(|e| e.sink.strong_count() > 0 || e.pid != 9),
            "its session dropped"
        );
        unwatch_all(8, &alive.weak());
        unwatch_all(10, &alive.weak());
    }

    #[test]
    fn the_watched_bit_follows_the_registrations_and_a_stale_one_goes_at_the_next_store() {
        // The bit is set by the first registration and goes with the last withdrawal; one left by
        // a watcher that ended without withdrawing goes at the storage's next announcement; a
        // storage whose bit is clear signals nobody. The grants' bits are kept throughout.
        let mut heap = mt_heap::Heap::new(mt_heap::HeapConfig::default());
        let mut roots = mt_heap::RootSet::new();
        let req = mt_heap::AllocRequest::new(
            mt_core::ClassIndex::new(1).unwrap(),
            mt_core::Format::Pointers,
            so::slot_count(2),
        )
        .with_tag(mt_core::Tag::RUNTIME);
        let s = heap.alloc(mt_core::WorkerId(0), &mut roots, req).unwrap();
        crate::shared::initialise(&heap, s, 2, Oop::small_integer(0).unwrap(), Oop::NULL);
        roots.push(s);
        heap.set_slot(
            s,
            so::STATE,
            Oop::small_integer(so::PENDING_EXTERNAL | 2).unwrap(),
        );
        let state = |heap: &mt_heap::Heap| heap.slot(s, so::STATE).small_integer_value().unwrap();
        let recorder = Recorder::new();
        assert!(!is_watched(&heap, s));
        published(&heap, s, 0);
        assert_eq!(recorder.count(), 0);
        watch(&heap, s, 0, 21, recorder.weak());
        watch(&heap, s, 1, 21, recorder.weak());
        assert_eq!(state(&heap), so::PENDING_EXTERNAL | so::WATCHED | 2);
        published(&heap, s, 1);
        assert_eq!(recorder.count(), 1);
        unwatch(&heap, s, 0, 21, &recorder.weak());
        assert!(is_watched(&heap, s), "cell 1 is still watched");
        unwatch(&heap, s, 1, 21, &recorder.weak());
        assert_eq!(
            state(&heap),
            so::PENDING_EXTERNAL | 2,
            "the last withdrawal clears it"
        );
        // A watcher that ends without withdrawing: its scheduler withdraws its registrations by
        // pid, and the bit goes at the next store.
        watch(&heap, s, 0, 22, recorder.weak());
        let sink: Arc<dyn EventSink> = recorder.clone();
        unwatch_process(22, Arc::as_ptr(&sink).cast::<()>());
        assert_eq!(watched_by(22, &recorder.weak()), 0);
        assert!(is_watched(&heap, s), "stale until the next store");
        published(&heap, s, 0);
        assert_eq!(recorder.count(), 1, "nobody left to signal");
        assert_eq!(state(&heap), so::PENDING_EXTERNAL | 2);
    }
}
