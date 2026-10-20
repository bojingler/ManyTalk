//! Shared storage as versioned cells (§4.14, §3.3–3.4; ADR-006 "TL2-hybrid transactional
//! memory" and hook 1; ADR-011 E.2): the one access barrier of the cells of a
//! `shared_storage_object` (`mt_core::layout::shared_storage_object`).
//!
//! A cell is two words, the value and its *orec*: a SmallInteger whose low two bits are the state
//! (`Unlocked`, `TxLocked`, `Granted`) and whose remaining bits are the version, the holder's age
//! or the lease id ([`Orec`]). Being an immediate the orec is invisible to the collector and never
//! a reference. [`GVC`] is the global clock of ADR-006; it exists from the first `SharedStorage`
//! and **only transactions move it** (ADR-019 D.3, D.5, D.8): a writing commit ticks it
//! (`wv := GVC.fetch_add(1) + 1`) and a transactional read that meets a newer version raises it to
//! that version (the lazy clock, `fetch_max`), while an ordinary write releases its cell with
//! `Unlocked(max(GVC, old) + 1)` without ticking the clock (ADR-006 Evidence: a per-write tick on
//! one global clock serialises every shared write machine-wide). The transactional side is
//! [`crate::tm`].
//!
//! The protocol (`read_cell`, `write_cell`) is the production protocol both executors run, over
//! the sequentially consistent accessors of the shared heap (ADR-011 A.2 step 2):
//! `SharedHeap::compare_exchange_slot` takes the orec from `Unlocked(v)` to `TxLocked`,
//! `set_slot_seqcst` stores the value and releases, `slot_seqcst` reads. Every access is one
//! linearizable event (§3.3) and partial publication is never observed (§3.4) because a reader
//! that sees a different orec after loading the value retries, and a reader or writer that meets a
//! hold — an ordinary writer's `TxLocked(0)` or a commit's `TxLocked(age)` — waits for its release
//! (ADR-019 D.2, D.6). A hold lasts one ordinary access or one commit step, neither of which
//! allocates, parks or reaches a safepoint (debug builds enter a `NoAllocZone` across both), so:
//!
//! - under the parallel executor a waiter spins and then yields its thread until the holder — a
//!   step on another worker, which no ManyTalk preemption can stop — releases (`wait_for_hold`);
//! - under the reference executor, one worker with preemption only between steps, no process ever
//!   meets a hold, and debug builds assert that a heap with a single worker never does;
//! - a `Granted` orec is never spun on: the authority verdict suspends every access but the
//!   exclusive holder's before the orec is read (`AccessSuspended`, a waiting access's queue).
//!
//! Bounds, the read-only mode of a reference and boundary validation of the stored value are the
//! callers' business (the `shared*` primitives of `mt-facilities`): this module touches a cell
//! only after they have all passed, so a failed write leaves the cell unchanged (§4.14.2).
//!
//! **The bodies of `mode::Plain`'s shared accesses** (slice M5.0; ADR-019 A.5, C.1, D.2) are
//! [`plain_read`] and [`plain_write`]: the barrier and the shared primitives reach a shared
//! location through the mode, and the mode's ordinary bodies are here, so that WS-T2 brings
//! region 0 and `var` bindings under their orecs (WS-T2.2) without editing the barrier. As built
//! they are today's protocol: a cell is the versioned cell, a slot of region 0 one sequentially
//! consistent load or store. [`Orec::to_word`] and [`Orec::from_word`] give the encoding of an
//! orec kept outside the heap (`crate::orecs::StripeTable`, D.1).
//!
//! **An exclusive grant's return** releases every cell at `Unlocked(max(GVC, saved) + 1)`
//! ([`return_exclusive`]; ADR-019 D.3, amending ADR-018 B.5's `saved + 1`): reading the clock
//! after the holder's last store puts the cells above every read version sampled before, so a
//! transaction that read a cell before the borrow cannot accept another one after it without
//! revalidating.

use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::Oop;
use mt_core::layout::shared_storage_object as so;
use mt_heap::{Heap, SharedHeap};

use crate::mode::ModeFault;
use crate::shared_tables::SharedTables;
use crate::tm::Location;

/// The global version clock of ADR-006 (`GVC`; ADR-019 D.3, D.5, D.8). Read by every shared
/// write and every grant return; ticked by writing commits and raised by transactional reads that
/// meet a newer version ([`crate::tm`]); never moved by an ordinary access. One per OS process: a
/// clock that unrelated sessions also tick stays a valid clock for each, since it only has to be
/// monotonic, and it is not saved with an image (ADR-019 M).
pub static GVC: AtomicU64 = AtomicU64::new(0);

/// The state word of one cell (ADR-006, ADR-011 C.2), encoded as a SmallInteger whose low
/// [`so::OREC_STATE_BITS`] bits are the state and whose remaining bits the payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Orec {
    /// Nobody holds the cell; the payload is its version.
    Unlocked(u64),
    /// A writer holds the cell for one access or one commit step: an ordinary writer
    /// (`TxLocked(0)`, its pseudo-attempt) or a transactional commit, whose payload is the
    /// transaction's age (ADR-019 A.1, B.9).
    TxLocked(u64),
    /// A lease covers the cell (M4); the payload is the lease id.
    Granted(u32),
}

impl Orec {
    /// Bits available for the payload: a SmallInteger has 62, the state takes 2.
    pub const PAYLOAD_BITS: u32 = 62 - so::OREC_STATE_BITS;
    /// The largest payload an orec can carry.
    pub const PAYLOAD_MAX: u64 = (1 << Self::PAYLOAD_BITS) - 1;

    /// The SmallInteger word; a payload above [`Orec::PAYLOAD_MAX`] is truncated, which a
    /// version reaches after 2⁶⁰ writes of one cell.
    pub fn to_oop(self) -> Oop {
        Oop::small_integer(self.to_word() as i64)
            .expect("an orec fits a SmallInteger by construction")
    }

    /// Decodes a cell's orec word; `None` for anything that is not a non-negative SmallInteger
    /// with a known state (a corrupt cell).
    pub fn from_oop(oop: Oop) -> Option<Orec> {
        let word = oop.small_integer_value()?;
        if word < 0 {
            return None;
        }
        Orec::from_word(word as u64)
    }

    /// The orec as a 62-bit word — the payload above [`so::OREC_STATE_BITS`] state bits — the
    /// value of an inline orec's SmallInteger and of an orec kept outside the heap (the stripe
    /// table, ADR-019 D.1). `Unlocked(0)` is the word 0. A payload above [`Orec::PAYLOAD_MAX`]
    /// is truncated.
    pub const fn to_word(self) -> u64 {
        let (state, payload) = match self {
            Orec::Unlocked(v) => (so::OREC_UNLOCKED, v),
            Orec::TxLocked(a) => (so::OREC_TX_LOCKED, a),
            Orec::Granted(l) => (so::OREC_GRANTED, l as u64),
        };
        ((payload & Self::PAYLOAD_MAX) << so::OREC_STATE_BITS) | state as u64
    }

    /// Decodes an orec word ([`to_word`](Self::to_word)); `None` for a word with an unknown state
    /// or beyond 62 bits.
    pub const fn from_word(word: u64) -> Option<Orec> {
        if word >> (Self::PAYLOAD_BITS + so::OREC_STATE_BITS) != 0 {
            return None;
        }
        let payload = word >> so::OREC_STATE_BITS;
        match (word as i64) & so::OREC_STATE_MASK {
            so::OREC_UNLOCKED => Some(Orec::Unlocked(payload)),
            so::OREC_TX_LOCKED => Some(Orec::TxLocked(payload)),
            so::OREC_GRANTED => Some(Orec::Granted(payload as u32)),
            _ => None,
        }
    }

    /// The version of an unlocked cell.
    pub const fn version(self) -> Option<u64> {
        match self {
            Orec::Unlocked(v) => Some(v),
            _ => None,
        }
    }
}

/// Why a cell access was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CellError {
    /// The cell index is outside `0..SIZE`, or the object is not a storage object.
    Bounds,
    /// The storage's `STATE` word records a read-only grant: writers wait for the grant to end
    /// (§4.16.6; M4).
    ReadOnlyGranted,
    /// The storage's `STATE` word records an exclusive grant (§4.16.6; M4).
    ExclusiveActive,
    /// A writer met a lease's `Granted` orec, which it may not write through (§4.16.6; the
    /// grant's `STATE` refuses first), or a hold (`TxLocked`) outlasted the wait budget, which
    /// only a corrupt image makes it do: a hold lasts one step (ADR-019 D.6).
    Locked,
    /// The orec word is not a valid state word.
    Corrupt,
}

/// How often a reader or writer spins on a held cell before it starts yielding its thread.
const SPIN_BUDGET: u32 = 1 << 12;

/// How many more times a waiter yields its thread for a hold before it answers
/// [`CellError::Locked`].
const YIELD_BUDGET: u32 = 1 << 20;

/// Waits once more for a held orec — an ordinary writer's `TxLocked(0)` or a commit's
/// `TxLocked(age)`, or a release between two loads of one read — or answers
/// [`CellError::Locked`] (ADR-019 D.6). A hold lasts one ordinary access (two stores) or one
/// commit step, which never allocates, parks or reaches a safepoint, but under several workers
/// the operating system may preempt its thread inside it (ADR-011 A.2; the contended-writer test
/// of `mt-conformance` met it under load), so after [`SPIN_BUDGET`] spins the waiter yields its
/// thread for up to [`YIELD_BUDGET`] rounds; only a corrupt image exhausts that.
///
/// A heap with a single worker — the reference executor's — never meets a hold: preemption
/// falls between steps there, and no orec is held across one. Debug builds assert it, since
/// such a waiter would spin on a lock no thread can release.
pub(crate) fn wait_for_hold(heap: &SharedHeap, waits: &mut u32) -> Result<(), CellError> {
    if cfg!(debug_assertions) && heap.worker_count() <= 1 {
        a_single_worker_met_a_hold();
    }
    *waits += 1;
    if *waits <= SPIN_BUDGET {
        std::hint::spin_loop();
        Ok(())
    } else if *waits <= SPIN_BUDGET + YIELD_BUDGET {
        std::thread::yield_now();
        Ok(())
    } else {
        Err(CellError::Locked)
    }
}

/// The debug assertion of [`wait_for_hold`]. It may fire inside a commit's `NoAllocZone`, so it
/// leaves the zone before the panic machinery allocates.
#[cold]
#[inline(never)]
fn a_single_worker_met_a_hold() -> ! {
    mt_core::no_alloc::disarm();
    panic!(
        "a single worker met a held orec: no orec may be held across a step (ADR-019 D.6), so \
         the reference executor's worker never waits for one"
    )
}

/// Whether `storage` has the layout of a storage object and `i` indexes one of its cells.
pub(crate) fn cell_ok(heap: &SharedHeap, storage: Oop, i: usize) -> bool {
    storage.is_reference()
        && heap.format(storage).holds_oops()
        && heap.len(storage) >= so::NAMED_SLOTS
        && cell_count(heap, storage).is_some_and(|n| i < n)
        && heap.len(storage) >= so::slot_count(i + 1)
}

/// The number of cells of `storage` (its `SIZE` slot), or `None` for anything else.
pub fn cell_count(heap: &SharedHeap, storage: Oop) -> Option<usize> {
    if !storage.is_reference()
        || !heap.format(storage).holds_oops()
        || heap.len(storage) < so::NAMED_SLOTS
    {
        return None;
    }
    let size = heap.slot(storage, so::SIZE).small_integer_value()?;
    usize::try_from(size).ok()
}

/// The `STATE` word of `storage` (§4.16.6; ADR-011 C.2): `readonly_count` in the low bits,
/// `EXCLUSIVE_ACTIVE` and `PENDING_EXTERNAL` above.
pub fn state(heap: &SharedHeap, storage: Oop) -> Option<i64> {
    if !storage.is_reference()
        || !heap.format(storage).holds_oops()
        || heap.len(storage) < so::NAMED_SLOTS
    {
        return None;
    }
    heap.slot(storage, so::STATE).small_integer_value()
}

/// The `STATE` check a writer performs before touching a cell: a non-zero `readonly_count` or
/// an active exclusive grant sends it to the grant wait of §4.16.6 (M4; reported as an error
/// until leases exist).
pub fn state_permits_write(heap: &SharedHeap, storage: Oop) -> Result<(), CellError> {
    let state = state(heap, storage).ok_or(CellError::Bounds)?;
    if state & so::EXCLUSIVE_ACTIVE != 0 {
        return Err(CellError::ExclusiveActive);
    }
    if state & so::READONLY_COUNT_MASK != 0 {
        return Err(CellError::ReadOnlyGranted);
    }
    Ok(())
}

/// Loads the orec of cell `i` (sequentially consistent).
pub(crate) fn load_orec(heap: &SharedHeap, storage: Oop, i: usize) -> Result<Orec, CellError> {
    Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(i))).ok_or(CellError::Corrupt)
}

/// What one versioned read of a cell found ([`load_cell`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellRead {
    /// The value, read between two loads of an orec that stayed `Unlocked(version)`.
    Versioned {
        /// The cell's value.
        value: Oop,
        /// The version both orec loads found.
        version: u64,
    },
    /// The value of a `Granted` cell, which only the holder of the exclusive grant reaches (the
    /// authority verdict refuses everyone else first); its version is the grant's to restore.
    Granted {
        /// The cell's value.
        value: Oop,
    },
}

/// The versioned read of cell `i` of `storage` (ADR-011 E.2; ADR-019 D.2, D.3 step 2): load the
/// orec, wait while it is held, load the value, reload the orec, and repeat on a change. One
/// linearizable event; answers the value with the version it was read at.
pub(crate) fn load_cell(heap: &SharedHeap, storage: Oop, i: usize) -> Result<CellRead, CellError> {
    if !cell_ok(heap, storage, i) {
        return Err(CellError::Bounds);
    }
    let mut waits = 0u32;
    loop {
        let before = load_orec(heap, storage, i)?;
        let version = match before {
            Orec::TxLocked(_) => {
                wait_for_hold(heap, &mut waits)?;
                continue;
            }
            Orec::Unlocked(v) => Some(v),
            Orec::Granted(_) => None,
        };
        let value = heap.slot_seqcst(storage, so::value_slot(i));
        if load_orec(heap, storage, i)? == before {
            return Ok(match version {
                Some(version) => CellRead::Versioned { value, version },
                None => CellRead::Granted { value },
            });
        }
        // A writer took and released the cell in between: contention.
        wait_for_hold(heap, &mut waits)?;
    }
}

/// Reads cell `i` of `storage` (ADR-011 E.2): load the orec, wait while it is held (ADR-019
/// D.6), load the value, reload the orec; equal → the value, else retry. One linearizable event.
pub fn read_cell(heap: &SharedHeap, storage: Oop, i: usize) -> Result<Oop, CellError> {
    match load_cell(heap, storage, i)? {
        CellRead::Versioned { value, .. } | CellRead::Granted { value } => Ok(value),
    }
}

/// Writes `value` into cell `i` of `storage` after the caller validated it and checked the
/// reference's mode (ADR-011 E.2; ADR-019 D.2): check `STATE`, take the orec from `Unlocked(v)`
/// to `TxLocked(0)` (the ordinary writer's pseudo-attempt) — waiting for another writer's or a
/// commit's hold (D.6) —, store the value, then read the clock and release with
/// `Unlocked(max(GVC, v) + 1)` **without advancing `GVC`**. Answers the new version. A refused
/// write leaves value and orec unchanged (§4.14.2). The clock is read after the store, so a
/// transaction whose read version was sampled before the store finds the cell above it (D.3).
pub fn write_cell(heap: &Heap, storage: Oop, i: usize, value: Oop) -> Result<u64, CellError> {
    if !cell_ok(heap, storage, i) {
        return Err(CellError::Bounds);
    }
    state_permits_write(heap, storage)?;
    let orec_slot = so::orec_slot(i);
    let locked = Orec::TxLocked(0).to_oop();
    let mut waits = 0u32;
    // CAS Unlocked(v) → TxLocked(0); a hold lasts one step, so the writer waits for it.
    let old = loop {
        let current = heap.slot_seqcst(storage, orec_slot);
        match Orec::from_oop(current).ok_or(CellError::Corrupt)? {
            Orec::Unlocked(v) => {
                if heap
                    .compare_exchange_slot(storage, orec_slot, current, locked)
                    .is_ok()
                {
                    break v;
                }
                // Another writer claimed it first: contention.
            }
            Orec::TxLocked(_) => {}
            Orec::Granted(_) => return Err(CellError::Locked),
        }
        wait_for_hold(heap, &mut waits)?;
    };
    // D.6: the hold allocates nothing; debug builds assert it.
    #[cfg(debug_assertions)]
    let zone = mt_core::no_alloc::NoAllocZone::enter();
    heap.set_slot_seqcst(storage, so::value_slot(i), value);
    let clock = GVC.load(Ordering::SeqCst);
    let version = clock.max(old) + 1;
    heap.set_slot_seqcst(storage, orec_slot, Orec::Unlocked(version).to_oop());
    #[cfg(debug_assertions)]
    drop(zone);
    Ok(version)
}

/// `mode::Plain`'s read of a shared location (ADR-019 C.1, D.2), as built: a cell is the
/// versioned-cell read ([`read_cell`]); a slot is one sequentially consistent load — region 0's
/// access since M2 (§3.3–3.4, ADR-015 §1) — until WS-T2.2 brings region-0 slots under the stripe
/// table and a `var` binding's `VALUE` under the binding's own orec (D.1, D.7). The barrier calls
/// it for region 0 after its dispatch admitted the read, with the slot index checked.
#[inline]
pub fn plain_read(
    _tables: &SharedTables,
    heap: &Heap,
    location: Location,
) -> Result<Oop, ModeFault> {
    match location {
        Location::Cell { storage, index } => {
            read_cell(heap, storage, index).map_err(ModeFault::Cell)
        }
        Location::Slot { object, slot } => Ok(heap.slot_seqcst(object, slot)),
    }
}

/// `mode::Plain`'s write of a shared location (ADR-019 C.1, D.2), as built: a cell is the
/// versioned-cell write ([`write_cell`], its `STATE` check included); a slot is one sequentially
/// consistent store, until WS-T2.2 (see [`plain_read`]). The caller validated `value` for
/// repeated sharing and checked the authority (`shared_store_check`, the reference's mode, the
/// storage's grants).
#[inline]
pub fn plain_write(
    _tables: &SharedTables,
    heap: &Heap,
    location: Location,
    value: Oop,
) -> Result<(), ModeFault> {
    match location {
        Location::Cell { storage, index } => write_cell(heap, storage, index, value)
            .map(drop)
            .map_err(ModeFault::Cell),
        Location::Slot { object, slot } => {
            heap.set_slot_seqcst(object, slot, value);
            Ok(())
        }
    }
}

/// Adds `delta` to the storage's `STATE` word with a compare-exchange loop (grants are accepted
/// inside a world stop, but returns run concurrently with other returns). Answers the new word.
fn update_state(heap: &SharedHeap, storage: Oop, f: impl Fn(i64) -> i64) -> Option<i64> {
    loop {
        let current = heap.slot_seqcst(storage, so::STATE);
        let word = current.small_integer_value()?;
        let next = Oop::small_integer(f(word))?;
        if heap
            .compare_exchange_slot(storage, so::STATE, current, next)
            .is_ok()
        {
            return next.small_integer_value();
        }
    }
}

/// A read-only grant over every cell takes effect (ADR-018 B.5, §4.15.5): `readonly_count`
/// grows by one, so every write through any `SharedReference` fails while it lives. The caller
/// runs it inside the acceptance's world stop, so no write is in flight.
pub fn grant_read_only(heap: &SharedHeap, storage: Oop) {
    let _ = update_state(heap, storage, |w| w + 1);
}

/// A read-only grant's return (B.6): `readonly_count` shrinks by one. Allocation-free and
/// without a world stop. The caller (`Interpreter::return_lease`) runs it under the authority
/// tables' write lock, in the step that removes the grant: every access is admitted under that
/// lock, so no writer the grant suspended is admitted while the count still records it — such a
/// writer would take the exclusive holder's in-place path (`sharedAtPut` tests
/// [`has_grants`]) and store without the orec's version.
pub fn return_read_only(heap: &SharedHeap, storage: Oop) {
    let _ = update_state(heap, storage, |w| {
        if w & so::READONLY_COUNT_MASK > 0 {
            w - 1
        } else {
            w
        }
    });
}

/// An exclusive grant over every cell takes effect (ADR-018 B.5, §4.15.4; ADR-006 hook 6):
/// `EXCLUSIVE_ACTIVE` is set and every cell's orec becomes `Granted(lease_slot)`. Answers the
/// highest version it replaced, which the return resumes from, so versions only grow. The caller
/// runs it inside the acceptance's world stop: no ordinary writer holds a cell.
pub fn grant_exclusive(heap: &SharedHeap, storage: Oop, lease_slot: u32) -> u64 {
    let mut saved = 0;
    if let Some(n) = cell_count(heap, storage) {
        for i in 0..n {
            if let Ok(Orec::Unlocked(v)) = load_orec(heap, storage, i) {
                saved = saved.max(v);
            }
            heap.set_slot_seqcst(
                storage,
                so::orec_slot(i),
                Orec::Granted(lease_slot).to_oop(),
            );
        }
    }
    let _ = update_state(heap, storage, |w| w | so::EXCLUSIVE_ACTIVE);
    saved
}

/// An exclusive grant's return (ADR-018 B.6): every orec becomes `Unlocked(max(GVC,
/// saved_version) + 1)` and then `EXCLUSIVE_ACTIVE` is cleared — a writer that sees the bit
/// cleared finds the cells unlocked at versions above every version before the grant.
/// Allocation-free and without a world stop. The caller (`Interpreter::return_lease`) runs it
/// under the authority tables' write lock, in the step that removes the grant, so for every
/// accessor the grant's removal and the marks' restoration are one step: an access is admitted
/// under that lock (`AuthorityTables::shared_access`), so none is admitted while the cells are
/// released — none takes the holder's in-place path or reads a `Granted` cell — and the holder,
/// the only one who reached the cells in place, has stopped accessing them.
///
/// The clock is read here, after the holder's last store (ADR-019 D.3, amending ADR-018 B.5's
/// `saved_version + 1`): the released version then lies above every read version a transaction
/// sampled before the return, so one that read a cell before the borrow and reads another after
/// it must extend, and its revalidation fails on the first cell. `saved_version + 1` alone can
/// lie at or below such a read version, when other commits carried the clock past the cells.
pub fn return_exclusive(heap: &SharedHeap, storage: Oop, saved_version: u64) {
    if let Some(n) = cell_count(heap, storage) {
        let clock = GVC.load(Ordering::SeqCst);
        let released = Orec::Unlocked(clock.max(saved_version) + 1).to_oop();
        for i in 0..n {
            heap.set_slot_seqcst(storage, so::orec_slot(i), released);
        }
    }
    let _ = update_state(heap, storage, |w| w & !so::EXCLUSIVE_ACTIVE);
}

/// A write by the holder of an exclusive grant (ADR-018 B.5): the cell's orec stays
/// `Granted`, the value is stored sequentially consistent; the return releases the versions.
/// The caller checked the holder (`AuthorityTables::shared_access`) and validated the value.
pub fn write_granted_cell(
    heap: &Heap,
    storage: Oop,
    i: usize,
    value: Oop,
) -> Result<(), CellError> {
    if !cell_ok(heap, storage, i) {
        return Err(CellError::Bounds);
    }
    heap.set_slot_seqcst(storage, so::value_slot(i), value);
    Ok(())
}

/// Whether the storage's `STATE` word records a grant: one load, the shared primitives' fast
/// path while nothing is lent.
pub fn has_grants(heap: &Heap, storage: Oop) -> bool {
    state(heap, storage).is_some_and(|w| w & (so::READONLY_COUNT_MASK | so::EXCLUSIVE_ACTIVE) != 0)
}

/// Initialises the cells of a freshly allocated storage object: every value `initial`, every
/// orec `Unlocked(0)`, `STATE` zero, `SIZE` the cell count and `MANAGER` as given. The caller
/// validated `initial` for repeated sharing.
pub fn initialise(heap: &Heap, storage: Oop, size: usize, initial: Oop, manager: Oop) {
    heap.set_slot(storage, so::STATE, Oop::small_integer(0).expect("zero"));
    heap.set_slot(storage, so::MANAGER, manager);
    heap.set_slot(
        storage,
        so::SIZE,
        Oop::small_integer(size as i64).expect("a cell count fits"),
    );
    for i in 0..size {
        heap.set_slot(storage, so::value_slot(i), initial);
        heap.set_slot(storage, so::orec_slot(i), Orec::Unlocked(0).to_oop());
    }
}

/// Serialises the unit tests that move or observe [`GVC`]: the clock is one per OS process, and
/// the test harness runs this crate's tests on several threads at once, so a test that ticks it
/// (a commit, an extension) would otherwise move it under one that asserts how ordinary writes
/// leave it.
#[cfg(test)]
pub(crate) fn clock_lock() -> std::sync::MutexGuard<'static, ()> {
    static CLOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    CLOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{ClassIndex, Format, Tag, WorkerId};
    use mt_heap::{AllocRequest, HeapConfig, RootSet};

    fn heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        })
    }

    fn storage(heap: &mut Heap, roots: &mut RootSet, size: usize, initial: Oop) -> Oop {
        let req = AllocRequest::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            so::slot_count(size),
        )
        .with_tag(Tag::RUNTIME);
        let oop = heap.alloc(WorkerId(0), roots, req).unwrap();
        roots.push(oop);
        initialise(heap, oop, size, initial, Oop::NULL);
        oop
    }

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    #[test]
    fn orec_round_trips_through_small_integers() {
        for orec in [
            Orec::Unlocked(0),
            Orec::Unlocked(1),
            Orec::Unlocked(Orec::PAYLOAD_MAX),
            Orec::TxLocked(7),
            Orec::Granted(u32::MAX),
        ] {
            let oop = orec.to_oop();
            assert!(oop.is_small_integer());
            assert_eq!(Orec::from_oop(oop), Some(orec), "{orec:?}");
        }
        assert_eq!(Orec::Unlocked(0).to_oop(), int(so::OREC_UNLOCKED));
        assert_eq!(Orec::TxLocked(0).to_oop(), int(so::OREC_TX_LOCKED));
        assert_eq!(Orec::Granted(0).to_oop(), int(so::OREC_GRANTED));
        assert_eq!(Orec::Unlocked(5).version(), Some(5));
        assert_eq!(Orec::TxLocked(5).version(), None);
        assert_eq!(Orec::from_oop(int(-4)), None, "negative words are corrupt");
        assert_eq!(Orec::from_oop(int(0b11)), None, "state 3 is unassigned");
        assert_eq!(Orec::from_oop(Oop::NULL), None);
        assert_eq!(Orec::PAYLOAD_BITS, 60);
        // ADR-019 D.1: the word an orec outside the heap holds is the SmallInteger's value.
        for orec in [
            Orec::Unlocked(0),
            Orec::Unlocked(Orec::PAYLOAD_MAX),
            Orec::TxLocked(3),
            Orec::Granted(11),
        ] {
            assert_eq!(Orec::from_word(orec.to_word()), Some(orec));
            assert_eq!(
                Some(orec.to_word() as i64),
                orec.to_oop().small_integer_value()
            );
        }
        assert_eq!(
            Orec::Unlocked(0).to_word(),
            0,
            "a fresh stripe is Unlocked(0)"
        );
        assert_eq!(Orec::from_word(0b11), None, "state 3 is unassigned");
        assert_eq!(Orec::from_word(1 << 62), None, "beyond 62 bits");
    }

    #[test]
    fn the_plain_mode_runs_todays_protocol() {
        // ADR-019 C.1 (slice M5.0): a cell through the mode is the versioned cell, a slot one
        // sequentially consistent access; refusals are the cell protocol's.
        use crate::mode::{AccessMode, Plain};
        let _clock = clock_lock();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2, int(0));
        let cell = Location::Cell {
            storage: s,
            index: 1,
        };
        let clock = GVC.load(Ordering::SeqCst);
        assert_eq!(Plain.write_shared(&tables, &heap, cell, int(7)), Ok(()));
        assert_eq!(Plain.read_shared(&tables, &heap, cell), Ok(int(7)));
        assert_eq!(read_cell(&heap, s, 1), Ok(int(7)));
        assert_eq!(load_orec(&heap, s, 1), Ok(Orec::Unlocked(clock + 1)));
        let outside = Location::Cell {
            storage: s,
            index: 2,
        };
        assert_eq!(
            Plain.read_shared(&tables, &heap, outside),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        heap.set_slot(s, so::STATE, int(1));
        assert_eq!(
            Plain.write_shared(&tables, &heap, cell, int(8)),
            Err(ModeFault::Cell(CellError::ReadOnlyGranted))
        );
        heap.set_slot(s, so::STATE, int(0));
        let slot = Location::Slot {
            object: s,
            slot: so::MANAGER,
        };
        assert_eq!(Plain.write_shared(&tables, &heap, slot, int(5)), Ok(()));
        assert_eq!(Plain.read_shared(&tables, &heap, slot), Ok(int(5)));
        assert_eq!(Plain.write_owned(&heap, slot), Ok(()), "no hook in Plain");
    }

    #[test]
    fn reads_and_writes_are_versioned_and_never_tick_the_clock() {
        let _clock = clock_lock();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 3, int(0));
        assert_eq!(cell_count(&heap, s), Some(3));
        assert_eq!(state(&heap, s), Some(0));
        let clock = GVC.load(Ordering::SeqCst);
        for i in 0..3 {
            assert_eq!(read_cell(&heap, s, i), Ok(int(0)));
            assert_eq!(load_orec(&heap, s, i), Ok(Orec::Unlocked(0)));
        }
        assert_eq!(write_cell(&heap, s, 1, int(42)), Ok(clock + 1));
        assert_eq!(read_cell(&heap, s, 1), Ok(int(42)));
        assert_eq!(read_cell(&heap, s, 0), Ok(int(0)), "neighbours untouched");
        assert_eq!(load_orec(&heap, s, 1), Ok(Orec::Unlocked(clock + 1)));
        // Versions are strictly monotonic per cell and independent across cells.
        let mut last = clock + 1;
        for v in 1..20 {
            let version = write_cell(&heap, s, 1, int(v)).unwrap();
            assert!(version > last, "{version} > {last}");
            last = version;
            assert_eq!(read_cell(&heap, s, 1), Ok(int(v)));
        }
        assert_eq!(load_orec(&heap, s, 2), Ok(Orec::Unlocked(0)));
        assert_eq!(
            GVC.load(Ordering::SeqCst),
            clock,
            "ordinary writes never advance the global clock"
        );
        // A write releases above the cell's version when the cell is ahead of the clock.
        let high = Orec::Unlocked(clock + 1_000).to_oop();
        heap.set_slot(s, so::orec_slot(2), high);
        assert_eq!(write_cell(&heap, s, 2, int(9)), Ok(clock + 1_001));
    }

    #[test]
    fn refused_writes_leave_the_cell_unchanged() {
        let _clock = clock_lock();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 2, int(5));
        let clock = GVC.load(Ordering::SeqCst);
        assert_eq!(write_cell(&heap, s, 2, int(1)), Err(CellError::Bounds));
        assert_eq!(read_cell(&heap, s, 2), Err(CellError::Bounds));
        assert_eq!(write_cell(&heap, int(3), 0, int(1)), Err(CellError::Bounds));
        assert_eq!(cell_count(&heap, int(3)), None);
        assert_eq!(state(&heap, int(3)), None);
        // A read-only grant count or an exclusive grant refuses before touching anything.
        heap.set_slot(s, so::STATE, int(1));
        assert_eq!(
            write_cell(&heap, s, 0, int(1)),
            Err(CellError::ReadOnlyGranted)
        );
        heap.set_slot(s, so::STATE, int(so::EXCLUSIVE_ACTIVE));
        assert_eq!(
            write_cell(&heap, s, 0, int(1)),
            Err(CellError::ExclusiveActive)
        );
        heap.set_slot(s, so::STATE, int(so::PENDING_EXTERNAL));
        assert_eq!(
            write_cell(&heap, s, 0, int(1)),
            Ok(clock + 1),
            "the anti-starvation bit alone refuses nothing"
        );
        heap.set_slot(s, so::STATE, int(0));
        assert_eq!(read_cell(&heap, s, 0), Ok(int(1)));
        assert_eq!(read_cell(&heap, s, 1), Ok(int(5)));
        // A granted cell refuses a writer (never spun on, ADR-019 D.6) and reads for the
        // holder. A held cell is waited for, which `tm`'s two-worker tests cover.
        heap.set_slot(s, so::orec_slot(1), Orec::Granted(3).to_oop());
        assert_eq!(write_cell(&heap, s, 1, int(8)), Err(CellError::Locked));
        assert_eq!(
            read_cell(&heap, s, 1),
            Ok(int(5)),
            "a granted cell still reads"
        );
        assert_eq!(heap.slot(s, so::value_slot(1)), int(5), "value untouched");
        assert_eq!(
            load_orec(&heap, s, 1),
            Ok(Orec::Granted(3)),
            "orec untouched"
        );
        // A corrupt orec is reported, never interpreted.
        heap.set_slot(s, so::orec_slot(0), int(-1));
        assert_eq!(read_cell(&heap, s, 0), Err(CellError::Corrupt));
        assert_eq!(write_cell(&heap, s, 0, int(1)), Err(CellError::Corrupt));
    }

    #[test]
    fn grants_mark_the_storage_and_their_returns_restore_it_with_higher_versions() {
        // ADR-018 B.5: a read-only grant counts in STATE and stops every writer; an exclusive
        // grant sets EXCLUSIVE_ACTIVE and Granted orecs, its holder writes in place, and the
        // return releases every cell above every version before the grant and above the clock
        // (ADR-019 D.3).
        let _clock = clock_lock();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 3, int(0));
        let clock = GVC.load(Ordering::SeqCst);
        assert!(!has_grants(&heap, s));
        assert_eq!(write_cell(&heap, s, 0, int(1)), Ok(clock + 1));
        assert_eq!(write_cell(&heap, s, 0, int(2)), Ok(clock + 2));
        grant_read_only(&heap, s);
        grant_read_only(&heap, s);
        assert!(has_grants(&heap, s));
        assert_eq!(state(&heap, s), Some(2));
        assert_eq!(
            write_cell(&heap, s, 1, int(5)),
            Err(CellError::ReadOnlyGranted)
        );
        assert_eq!(read_cell(&heap, s, 0), Ok(int(2)), "reads proceed");
        return_read_only(&heap, s);
        return_read_only(&heap, s);
        return_read_only(&heap, s);
        assert_eq!(state(&heap, s), Some(0), "never below zero");
        let saved = grant_exclusive(&heap, s, 7);
        assert_eq!(saved, clock + 2, "the highest version replaced");
        assert_eq!(state(&heap, s), Some(so::EXCLUSIVE_ACTIVE));
        assert_eq!(load_orec(&heap, s, 2), Ok(Orec::Granted(7)));
        assert_eq!(
            write_cell(&heap, s, 1, int(5)),
            Err(CellError::ExclusiveActive)
        );
        assert_eq!(write_granted_cell(&heap, s, 1, int(9)), Ok(()));
        assert_eq!(
            write_granted_cell(&heap, s, 3, int(9)),
            Err(CellError::Bounds)
        );
        assert_eq!(read_cell(&heap, s, 1), Ok(int(9)), "a granted cell reads");
        return_exclusive(&heap, s, saved);
        assert!(!has_grants(&heap, s));
        for i in 0..3 {
            assert_eq!(load_orec(&heap, s, i), Ok(Orec::Unlocked(clock + 3)));
        }
        assert_eq!(
            write_cell(&heap, s, 1, int(10)),
            Ok(clock + 4),
            "versions only grow"
        );
        assert_eq!(read_cell(&heap, s, 1), Ok(int(10)));
        // With the clock ahead of every replaced version, the return releases above the clock.
        let saved = grant_exclusive(&heap, s, 8);
        GVC.fetch_add(100, Ordering::SeqCst);
        let ahead = GVC.load(Ordering::SeqCst);
        return_exclusive(&heap, s, saved);
        assert!(ahead > saved);
        for i in 0..3 {
            assert_eq!(load_orec(&heap, s, i), Ok(Orec::Unlocked(ahead + 1)));
        }
    }
}
