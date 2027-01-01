//! The **records of the reconstructed exceptions** (ADR-019 L.5; ADR-011 F.3): which exceptions
//! nothing can resume, because they were reconstructed from a failure description or at a
//! transaction's abort boundary (§18.3, §5.5.5; F-34.3-185).
//!
//! Every signal asks once whether its exception is one of them (ADR-040 B), and nearly every
//! exception is not. So the question takes no lock, and what it costs does not depend on how many
//! reconstructed exceptions there are: each kind has a weak table hashed by identity
//! (`IdentitySet`), which is read without its lock.

#[cfg(debug_assertions)]
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering, fence};
use std::sync::{Mutex, MutexGuard};

use mt_core::layout::well_known_classes;
use mt_core::{Format, Oop, Tag};
use mt_heap::{AllocRequest, Heap, SharedHeap};
use mt_process::Process;

use crate::{Interpreter, VmError, lock};

/// What an exception without resumption authority was reconstructed at (ADR-019 L.5), recorded by
/// [`Interpreter::mark_non_resumable`] and answered by [`Interpreter::non_resumable_kind`]:
/// `exceptionResume` on it signals the boundary's error instead of resuming, before the
/// `isResumable` that `Exception >> resume:` consults afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NonResumable {
    /// Reconstructed from a `FailureDescription` (ADR-011 F.3): a future's, a task's or a
    /// structured child's failure, or `FailureDescription >> reconstruct`. Resuming it signals
    /// `ProtectedSemanticsError` (F-34.3-185).
    Reconstructed,
    /// Reconstructed typed at a transaction's abort boundary (ADR-019 L.4): there is no signal
    /// point to resume, since the attempt that held it is discarded (§18.3). Resuming it signals
    /// `TransactionBoundaryError`, as resuming a `TransactionFailure` does, whose class alone
    /// makes it of this kind (L.6–L.7); M6's `atomicNested:` reuses the kind (F-34.3-222).
    Boundary,
}

/// A place that has never held an entry: the end of every search that comes to it. A SmallInteger,
/// which no collection touches; a cleared entry is `nil`.
const EMPTY: Oop = match Oop::small_integer(0) {
    Some(zero) => zero,
    None => unreachable!(),
};

/// The places of the smallest table.
const FEWEST_PLACES: usize = 16;

/// A set of objects held weakly, hashed by identity and **read without a lock**.
///
/// The table is a runtime-protected object of format `Weak` (`Tag::RUNTIME`; ADR-023 B.2) with a
/// power of two of places. An entry stands at the first free place from its identity hash on, which
/// the object's header holds and which moves with it. The world traces the table, not its places, so
/// a collection forwards an entry that something else keeps alive and clears one that died to `nil`.
///
/// **The searches stay short.** At most half the places are not [`EMPTY`], the cleared ones counted
/// ([`Interpreter::mark_non_resumable`] replaces the table before that), so a search looks at two or
/// three places on average, however many entries live or wait for a collection.
///
/// **What a reader relies on**, which takes no lock:
///
/// - *Nothing moves under it.* Only a collection moves an object, or clears or forwards an entry, and
///   only with the world stopped; a search has no safepoint, so none runs meanwhile. No round's own
///   work asks for an entry.
/// - *An entry keeps its place* in its table for as long as it lives. A writer fills an empty or a
///   cleared place and touches no other, and a full table is replaced, never rearranged.
/// - *The replaced table stays as it was* until the next collection of the global heap, which
///   needs that same stop: the table lies there, outside every attempt's chunks (ADR-019 C.6), so
///   neither a discard nor a local collection takes its storage (ADR-037 B.3: no weak object is
///   local).
/// - *It sees every entry that it can have the object of.* The writer's `Release` fence comes after
///   the entry and before the exception leaves its hands; the reader's `Acquire` fence comes after it
///   got the exception, by whatever load. The table's pointer has a pair of its own, `Release` and
///   `Acquire`, for the contents of a table that was installed since.
///
/// Runtime bookkeeping (ADR-019 C.11; §16.7.2): the table is the session's, and its places are written
/// with the heap's own stores. An entry recorded inside an attempt is never undone, and one whose
/// object a discard takes away is cleared by the next collection like any dead one.
#[derive(Debug)]
pub(crate) struct IdentitySet {
    table: WeakTable,
    /// Held by whoever writes the table: how many of its places are not [`EMPTY`].
    taken: Mutex<usize>,
}

impl IdentitySet {
    pub(crate) fn new() -> IdentitySet {
        let set = IdentitySet {
            table: WeakTable::new(),
            taken: Mutex::new(0),
        };
        // A lazily initialised std lock is touched here, never first inside a settlement.
        drop(lock(&set.taken));
        set
    }

    /// The table, with the contents that it was installed with.
    fn table(&self) -> Oop {
        self.table.get()
    }

    /// The writer's hold on the table.
    fn write(&self) -> MutexGuard<'_, usize> {
        #[cfg(debug_assertions)]
        count(|work| work.locks += 1);
        lock(&self.taken)
    }

    /// Whether `object`, a reference, is an entry.
    pub(crate) fn contains(&self, heap: &SharedHeap, object: Oop) -> bool {
        fence(Ordering::Acquire);
        let table = self.table();
        // `nil`, which is what a cleared place holds, is no entry.
        if table.is_null() || object == heap.nil() {
            return false;
        }
        search(heap, table, object).is_ok()
    }

    /// Whether there is an entry beside `object` that has its identity hash and is `like` it.
    pub(crate) fn has_twin(
        &self,
        heap: &SharedHeap,
        object: Oop,
        like: impl Fn(Oop) -> bool,
    ) -> bool {
        fence(Ordering::Acquire);
        let table = self.table();
        if table.is_null() {
            return false;
        }
        let hash = heap.ident_hash(object);
        let last = heap.len(table) - 1;
        // Wherever they were entered, those with one hash stand before the first empty place.
        (0..=last)
            .map(|n| heap.slot(table, (hash as usize + n) & last))
            .take_while(|&entry| entry != EMPTY)
            .filter(|&entry| entry != heap.nil() && entry != object)
            .any(|entry| heap.ident_hash(entry) == hash && like(entry))
    }

    /// Adds `object`, which may be an entry already, or answers how many places a new table needs.
    pub(crate) fn insert(&self, heap: &SharedHeap, object: Oop) -> Result<(), usize> {
        let mut taken = self.write();
        let table = self.table();
        if table.is_null() {
            return Err(FEWEST_PLACES);
        }
        let Err(free) = search(heap, table, object) else {
            // Another worker's entry, perhaps: whoever gets `object` from this one sees it as well.
            fence(Ordering::Release);
            return Ok(());
        };
        if heap.slot(table, free) == EMPTY {
            if 2 * (*taken + 1) > heap.len(table) {
                return Err(places_for(entries(heap, table).count()));
            }
            *taken += 1;
        }
        heap.set_slot(table, free, object);
        fence(Ordering::Release);
        Ok(())
    }

    /// Installs `table`, a fresh weak object of [`places_for`]'s length, with the entries that live;
    /// not when it is too small for them by now, or when the current one has room again.
    pub(crate) fn replace(&self, heap: &SharedHeap, table: Oop) {
        let mut taken = self.write();
        let old = self.table();
        let live = if old.is_null() {
            0
        } else {
            entries(heap, old).count()
        };
        let room = !old.is_null() && 2 * (*taken + 1) <= heap.len(old);
        if room || 2 * (live + 1) > heap.len(table) {
            return;
        }
        for place in 0..heap.len(table) {
            heap.set_slot(table, place, EMPTY);
        }
        if !old.is_null() {
            for entry in entries(heap, old) {
                if let Err(free) = search(heap, table, entry) {
                    heap.set_slot(table, free, entry);
                }
            }
        }
        self.table.install(table);
        *taken = live;
    }

    /// How many entries no collection has cleared.
    fn live(&self, heap: &SharedHeap) -> usize {
        let _taken = self.write();
        let table = self.table();
        if table.is_null() {
            return 0;
        }
        entries(heap, table).count()
    }

    /// Visits the table, not its entries ([`WeakTable::trace`]).
    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.table.trace(visitor);
    }
}

/// Where the session holds a weak table of its own, a root of the world: a runtime-protected object of
/// format `Weak`, or [`Oop::NULL`] before the first entry.
#[derive(Debug)]
pub(crate) struct WeakTable(AtomicU64);

impl WeakTable {
    pub(crate) fn new() -> WeakTable {
        WeakTable(AtomicU64::new(Oop::NULL.raw()))
    }

    /// The table, with the contents that it was installed with.
    pub(crate) fn get(&self) -> Oop {
        Oop::from_raw(self.0.load(Ordering::Acquire))
    }

    /// Puts `table` in the place of the current one, for its writer, who holds the lock.
    pub(crate) fn install(&self, table: Oop) {
        self.0.store(table.raw(), Ordering::Release);
    }

    /// Visits the table, not its entries. Stores only what a collection has moved: a visit that only
    /// reads runs beside the other workers, one of which may be replacing the table.
    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        let before = self.get();
        if before.is_null() {
            return;
        }
        let mut table = before;
        visitor(&mut table);
        if table != before {
            self.install(table);
        }
    }
}

/// The place of `object` in `table`, or where an insertion puts it: the first cleared place on the
/// way, but only once the search has come to an empty one, so that no object stands there twice.
fn search(heap: &SharedHeap, table: Oop, object: Oop) -> Result<usize, usize> {
    let nil = heap.nil();
    let last = heap.len(table) - 1;
    let mut place = heap.ident_hash(object) as usize & last;
    let mut cleared = None;
    loop {
        #[cfg(debug_assertions)]
        count(|work| work.places += 1);
        let entry = heap.slot(table, place);
        if entry == object {
            return Ok(place);
        }
        if entry == EMPTY {
            return Err(cleared.unwrap_or(place));
        }
        if entry == nil {
            cleared = cleared.or(Some(place));
        }
        place = (place + 1) & last;
    }
}

/// The entries of `table` that no collection has cleared.
fn entries(heap: &SharedHeap, table: Oop) -> impl Iterator<Item = Oop> + '_ {
    let nil = heap.nil();
    (0..heap.len(table))
        .map(move |place| heap.slot(table, place))
        .filter(move |&entry| entry != EMPTY && entry != nil)
}

/// The places of a table that `live` entries fill to a quarter at most: as many again fit before the
/// next one.
pub(crate) fn places_for(live: usize) -> usize {
    (4 * live).next_power_of_two().max(FEWEST_PLACES)
}

/// What the questions and the records of this thread have cost, counted in debug builds: the measure
/// of the tests, which time nothing.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Exceptions asked about ([`Interpreter::non_resumable_kind`]).
    pub questions: u64,
    /// Places of the tables looked at, by questions and records.
    pub places: u64,
    /// Times a table's lock was taken.
    pub locks: u64,
}

#[cfg(debug_assertions)]
thread_local! {
    static WORK: Cell<Work> = const { Cell::new(Work { questions: 0, places: 0, locks: 0 }) };
}

#[cfg(debug_assertions)]
fn count(add: impl FnOnce(&mut Work)) {
    let mut work = WORK.get();
    add(&mut work);
    WORK.set(work);
}

/// [`Work`] of this thread, which begins to count anew.
#[cfg(debug_assertions)]
pub fn take_work() -> Work {
    WORK.take()
}

impl Interpreter {
    /// The exceptions recorded as of `kind`.
    fn non_resumable_set(&self, kind: NonResumable) -> &IdentitySet {
        match kind {
            NonResumable::Reconstructed => &self.world.non_resumable,
            NonResumable::Boundary => &self.world.boundary_non_resumable,
        }
    }

    /// Records a reconstructed exception and what it was reconstructed at (ADR-011 F.3; ADR-019
    /// L.5): a fresh identity with no resumption authority, so `exceptionResume` on it signals
    /// `ProtectedSemanticsError` for [`NonResumable::Reconstructed`] (F-34.3-185) and
    /// `TransactionBoundaryError` for [`NonResumable::Boundary`] (§18.3). The record is weak
    /// (`World::non_resumable`, `World::boundary_non_resumable`): it lasts as long as the
    /// exception does. A table without room is replaced, which allocates in `process`'s
    /// context, outside any attempt's chunks — a GC point, across which `exception` is rooted;
    /// answers its current oop. An allocation failure leaves the exception unrecorded and is the
    /// caller's to handle (it must not deliver it).
    pub fn mark_non_resumable(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        kind: NonResumable,
    ) -> Result<Oop, VmError> {
        if !exception.is_reference() {
            return Ok(exception);
        }
        self.record_weakly(
            heap,
            process,
            exception,
            |interp, exception| {
                (interp.non_resumable_set(kind)).insert(&interp.shared_heap, exception)
            },
            |interp, table| (interp.non_resumable_set(kind)).replace(&interp.shared_heap, table),
        )
    }

    /// Records `object`, a reference, in a weak table of the session's: `insert` adds it or answers how
    /// many places a new table needs, and `replace` installs that. It is allocated in `process`'s context:
    /// a GC point, across which `object` is rooted; answers its current oop.
    pub(crate) fn record_weakly(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        object: Oop,
        insert: impl Fn(&Interpreter, Oop) -> Result<(), usize>,
        replace: impl Fn(&Interpreter, Oop),
    ) -> Result<Oop, VmError> {
        let mut object = object;
        while let Err(places) = insert(self, object) {
            // No lock is held across the allocation: a collection waits for every worker, one that
            // waits for the lock among them. The table is the session's, so inside a transaction's
            // attempt it is allocated outside the attempt's chunks (ADR-019 C.6): an abort's discard
            // must not take it away.
            let mark = self.scratch.len();
            self.scratch.push(object);
            let table = self
                .require_class(well_known_classes::ARRAY)
                .and_then(|array| {
                    let request = AllocRequest::new(array, Format::Weak, places)
                        .with_tag(Tag::RUNTIME)
                        .outside_attempt();
                    heap.outside_run_limit(|heap| self.alloc(heap, process, request))
                });
            object = self.scratch[mark];
            self.scratch.truncate(mark);
            replace(self, table?);
        }
        Ok(object)
    }

    /// What `exception` was reconstructed at, when it is recorded as having no resumption
    /// authority (ADR-019 L.5; the record lasts as long as the exception), else `None`. Takes no
    /// lock, and looks at a few places whatever is recorded (`IdentitySet`).
    pub fn non_resumable_kind(&self, exception: Oop) -> Option<NonResumable> {
        if !exception.is_reference() {
            return None;
        }
        #[cfg(debug_assertions)]
        count(|work| work.questions += 1);
        [NonResumable::Boundary, NonResumable::Reconstructed]
            .into_iter()
            .find(|&kind| {
                self.non_resumable_set(kind)
                    .contains(&self.shared_heap, exception)
            })
    }

    /// Why nothing can resume `exception`, whatever its class answers (§18.3, §5.5.5): what it was
    /// reconstructed at. A `TransactionFailure`, exactly that class, without a record is of the
    /// boundary's kind, since the runtime creates it only there (ADR-019 L.6, L.7). Such an
    /// exception has no standard restart.
    pub(crate) fn refuses_resumption(&self, heap: &Heap, exception: Oop) -> Option<NonResumable> {
        self.non_resumable_kind(exception).or_else(|| {
            self.is_instance_of_well_known(heap, exception, well_known_classes::TRANSACTION_FAILURE)
                .then_some(NonResumable::Boundary)
        })
    }

    /// Whether `exception` was reconstructed — from a failure description or at an abort
    /// boundary — and is still recorded (the record lasts as long as the exception).
    pub fn is_non_resumable(&self, exception: Oop) -> bool {
        self.non_resumable_kind(exception).is_some()
    }

    /// How many reconstructed exceptions of either kind are recorded and not yet collected (a
    /// diagnostic: the weak records drop the others at the next collection).
    pub fn non_resumable_count(&self) -> usize {
        [NonResumable::Reconstructed, NonResumable::Boundary]
            .into_iter()
            .map(|kind| self.non_resumable_set(kind).live(&self.shared_heap))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use mt_core::{ClassIndex, WorkerId};
    use mt_heap::{Compaction, HeapConfig, Roots, Visit};

    use super::*;

    /// A worker's objects, and for one of the workers the set's table, as the world traces it.
    struct Held<'a> {
        oops: Vec<Oop>,
        set: Option<&'a IdentitySet>,
    }

    impl Roots for Held<'_> {
        fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.oops.trace(visit, visitor);
            if let Some(set) = self.set {
                set.trace(visitor);
            }
        }
    }

    fn heap(workers: u32, compaction: Compaction) -> Heap {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 18,
            max_words: 1 << 24,
            workers,
            compaction,
            ..HeapConfig::default()
        });
        let nil = object(&mut heap, &mut Vec::new());
        heap.set_nil(nil);
        heap
    }

    /// A class none of these tests looks at.
    fn some_class() -> ClassIndex {
        ClassIndex::new(2).unwrap()
    }

    fn object(heap: &mut Heap, roots: &mut dyn Roots) -> Oop {
        heap.alloc_with(&mut [roots], AllocRequest::pointers(some_class(), 1))
            .unwrap()
    }

    /// Adds `object` as [`Interpreter::mark_non_resumable`] does; answers its current oop.
    fn add(set: &IdentitySet, heap: &mut Heap, held: &mut Held, object: Oop) -> Oop {
        held.oops.push(object);
        while let Err(places) = set.insert(heap, *held.oops.last().unwrap()) {
            let request =
                AllocRequest::new(some_class(), Format::Weak, places).with_tag(Tag::RUNTIME);
            let table = heap.alloc_with(&mut [held], request).unwrap();
            set.replace(heap, table);
        }
        held.oops.pop().unwrap()
    }

    /// The places that a question looks at on average, over 1,000 objects that are no entries.
    fn places_of_a_miss(set: &IdentitySet, heap: &mut Heap, held: &mut Held) -> f64 {
        let asked = 1000;
        let start = held.oops.len();
        for _ in 0..asked {
            let object = object(heap, held);
            held.oops.push(object);
        }
        #[cfg(debug_assertions)]
        take_work();
        for &object in &held.oops[start..] {
            assert!(!set.contains(heap, object));
        }
        held.oops.truncate(start);
        #[cfg(debug_assertions)]
        {
            let work = take_work();
            assert_eq!(work.locks, 0, "a question takes no lock");
            work.places as f64 / asked as f64
        }
        #[cfg(not(debug_assertions))]
        0.0
    }

    /// The mean of a miss in a half-full table is 2.5 places (linear probing, random hashes).
    const FEW: f64 = 4.0;

    #[test]
    fn a_question_costs_the_same_however_many_entries_live() {
        let set = IdentitySet::new();
        let mut heap = heap(1, Compaction::Auto);
        let mut held = Held {
            oops: Vec::new(),
            set: Some(&set),
        };
        assert_eq!(places_of_a_miss(&set, &mut heap, &mut held), 0.0);
        for kept in [1, 1000, 10_000, 40_000] {
            while held.oops.len() < kept {
                let entry = object(&mut heap, &mut held);
                let entry = add(&set, &mut heap, &mut held, entry);
                held.oops.push(entry);
            }
            for collected in [false, true] {
                if collected {
                    heap.collect(&mut [&mut held]);
                }
                assert_eq!(set.live(&heap), kept);
                let places = places_of_a_miss(&set, &mut heap, &mut held);
                assert!(places < FEW, "{kept} entries: {places} places");
                assert!(held.oops.iter().all(|&entry| set.contains(&heap, entry)));
            }
        }
        // They die, all but the first: the places they leave are walked past, and few.
        held.oops.truncate(1);
        heap.collect(&mut [&mut held]);
        assert_eq!(set.live(&heap), 1);
        assert!(set.contains(&heap, held.oops[0]));
        assert!(places_of_a_miss(&set, &mut heap, &mut held) < FEW);
    }

    #[test]
    fn a_question_costs_the_same_however_many_entries_have_died() {
        // Many failures, none kept: cleared places fill the table if nothing counts them.
        for between in [100, 5_000, 100_000] {
            let set = IdentitySet::new();
            let mut heap = heap(1, Compaction::Auto);
            let mut held = Held {
                oops: Vec::new(),
                set: Some(&set),
            };
            for i in 0..100_000 {
                let entry = object(&mut heap, &mut held);
                let entry = add(&set, &mut heap, &mut held, entry);
                assert!(set.contains(&heap, entry));
                if i % between == between - 1 {
                    heap.collect(&mut [&mut held]);
                    let places = places_of_a_miss(&set, &mut heap, &mut held);
                    assert!(places < FEW, "collected after {between}: {places} places");
                }
            }
            heap.collect(&mut [&mut held]);
            assert_eq!(set.live(&heap), 0);
            // The last table is one for what lived, not for all there ever were.
            if between == 100 {
                assert!(heap.len(set.table()) <= 1024);
            }
        }
    }

    #[test]
    fn an_object_is_one_entry_and_a_cleared_place_is_none() {
        let set = IdentitySet::new();
        let mut heap = heap(1, Compaction::Auto);
        let mut held = Held {
            oops: Vec::new(),
            set: Some(&set),
        };
        let fill = |heap: &mut Heap, held: &mut Held, count: usize| {
            for _ in 0..count {
                let entry = object(heap, held);
                let entry = add(&set, heap, held, entry);
                held.oops.push(entry);
            }
        };
        fill(&mut heap, &mut held, 300);
        // Every second one dies: many a survivor lies behind a cleared place then, and an insertion
        // that took the first of those would add it again.
        let mut nth = 0;
        held.oops.retain(|_| {
            nth += 1;
            nth % 2 == 0
        });
        heap.collect(&mut [&mut held]);
        for i in 0..held.oops.len() {
            let entry = held.oops[i];
            held.oops[i] = add(&set, &mut heap, &mut held, entry);
        }
        assert_eq!(set.live(&heap), 150);
        // New ones take cleared places too, where they come to one before an empty one.
        fill(&mut heap, &mut held, 150);
        assert_eq!(set.live(&heap), 300);
        assert!(*lock(&set.taken) < 450);
        assert!(held.oops.iter().all(|&entry| set.contains(&heap, entry)));
    }

    #[test]
    fn nil_is_no_entry_where_a_cleared_place_holds_it() {
        let set = IdentitySet::new();
        let mut heap = heap(1, Compaction::Auto);
        let mut held = Held {
            oops: Vec::new(),
            set: Some(&set),
        };
        // Until the first place that a search for `nil` comes to is a cleared one.
        loop {
            let entry = object(&mut heap, &mut held);
            add(&set, &mut heap, &mut held, entry);
            heap.collect(&mut [&mut held]);
            let (nil, table) = (heap.nil(), set.table());
            if heap.slot(table, heap.ident_hash(nil) as usize % heap.len(table)) == nil {
                break;
            }
        }
        assert!(!set.contains(&heap, heap.nil()));
    }

    #[test]
    fn who_gets_an_entry_from_another_worker_finds_it() {
        // Several workers make objects, add half of them, publish them with a plain store and ask about
        // those that the others have published, while collections move everything and the table is
        // replaced. Which half an object belongs to is known from where it was published.
        const WORKERS: u32 = 4;
        const ROUNDS: usize = 6000;
        const PUBLISHED: usize = 64;
        let recorded = |place: usize| place.is_multiple_of(2);
        for compaction in [Compaction::Auto, Compaction::Always] {
            let set = IdentitySet::new();
            let mut first = heap(WORKERS, compaction);
            let board = first
                .alloc_with(&mut [], AllocRequest::pointers(some_class(), PUBLISHED))
                .unwrap();
            // A root of the heap's own, so that every worker finds it after it has moved.
            first.set_image_root(board);
            first.set_gc_stress_every(997);
            let shared = Arc::clone(first.shared());
            let found = AtomicUsize::new(0);
            let work = |heap: &mut Heap, worker: usize| {
                let mut held = Held {
                    oops: Vec::new(),
                    set: (worker == 0).then_some(&set),
                };
                for round in 0..ROUNDS {
                    let place = (round * 7 + worker * 17) % PUBLISHED;
                    let mut object = object(heap, &mut held);
                    if recorded(place) {
                        object = add(&set, heap, &mut held, object);
                    } else {
                        // What an insertion does for an entry: its header before its publication.
                        fence(Ordering::Release);
                    }
                    heap.set_slot(heap.image_root(), place, object);
                    for ask in 0..8 {
                        let place = (round * 5 + worker * 11 + ask) % PUBLISHED;
                        let other = heap.slot(heap.image_root(), place);
                        if other == heap.nil() {
                            continue;
                        }
                        assert_eq!(set.contains(heap, other), recorded(place));
                        found.fetch_add(1, Ordering::Relaxed);
                    }
                    heap.safepoint(&mut [&mut held]);
                }
            };
            // Attached before a worker leads a round (`SharedHeap::attach`). Worker 0 holds the table,
            // so it stays until the others are gone.
            let others: Vec<Heap> = (1..WORKERS).map(|w| shared.attach(WorkerId(w))).collect();
            let running = AtomicUsize::new(others.len());
            std::thread::scope(|threads| {
                for (i, mut heap) in others.into_iter().enumerate() {
                    let (work, running) = (&work, &running);
                    threads.spawn(move || {
                        work(&mut heap, i + 1);
                        drop(heap);
                        running.fetch_sub(1, Ordering::Release);
                    });
                }
                work(&mut first, 0);
                let mut held = Held {
                    oops: Vec::new(),
                    set: Some(&set),
                };
                while running.load(Ordering::Acquire) > 0 {
                    first.safepoint(&mut [&mut held]);
                    std::thread::yield_now();
                }
                first.collect(&mut [&mut held]);
            });
            assert!(found.load(Ordering::Relaxed) > ROUNDS);
            assert!(first.stats().collections > 10);
            assert_eq!(set.live(&first), PUBLISHED / 2, "{compaction:?}");
        }
    }
}
