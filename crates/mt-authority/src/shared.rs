//! Shared storage as versioned cells (§4.14, §3.3–3.4; ADR-006 "TL2-hybrid transactional
//! memory" and hook 1; ADR-011 E.2): the one access barrier of the cells of a
//! `shared_storage_object` (`mt_core::layout::shared_storage_object`).
//!
//! A cell is two words, the value and its *orec*: a SmallInteger whose low two bits are the state
//! (`Unlocked`, `TxLocked`, `Granted`) and whose remaining bits are the version, the holder's age
//! or the lease id ([`Orec`]). Being an immediate the orec is invisible to the collector and never
//! a reference. [`GVC`] is the global clock of ADR-006; it exists from the first `SharedStorage`
//! and **only transactions move it** (ADR-019 D.3, D.5, D.8): a writing commit ticks it under D.8's
//! default commit clock (`wv := GVC.fetch_add(1) + 1`, `tm::Tick`; `tm::NoTick` reads it after the
//! write-back instead) and a transactional read that meets a newer version raises it to that
//! version (the lazy clock, `fetch_max`), while an ordinary write releases its cell with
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
//! [`plain_read`] and [`plain_write`], and for the 64-bit units of byte and word objects
//! [`plain_read_unit`] and [`plain_write_unit`]: the barrier and the shared primitives reach a
//! shared location through the mode, and the mode's ordinary bodies are here.
//!
//! **Region 0 under its orecs** (slice WS-T2.2; ADR-019 D.1, D.2, D.7; §3.3–3.4, §3.4.1, §4.9.1):
//! every shared location runs the cell's protocol over its orec — read: the orec, a wait while it
//! is held, the value, the orec again, a repetition on a change; write: CAS `Unlocked(v)` to
//! `TxLocked(0)`, store, release `Unlocked(max(GVC, v) + 1)` without ticking — and the orec is
//! where D.1 puts it: a cell's inline beside its value, a `var` binding's `VALUE` under the
//! binding's own `OREC` slot (`Location::Binding`, D.1's fallback, layout version 7), and every
//! other shared location — a slot of a region-0 object (`#globals` instances, objects the boot
//! process allocated), a class-side `var` slot of a class object, the 64-bit units of a region-0
//! byte or word object — under a stripe of the session's table (`crate::orecs::StripeTable`) at
//! `mix(identity hash, unit)`. [`Orec::to_word`] and [`Orec::from_word`] give the encoding of a
//! stripe; `OrecAt` is the one interface the protocol uses over both kinds of orec, so that a
//! read, a write and a commit treat cells, bindings and stripes alike. A stripe is shared by
//! unrelated locations, which costs a brief wait or a false conflict (§16.7.1), never a lost
//! update: every location has exactly one orec. Shared regions' objects (WS-A9.4) take the same
//! stripes.
//!
//! **An exclusive grant's return** releases every cell at `Unlocked(max(GVC, saved) + 1)`
//! ([`return_exclusive`]; ADR-019 D.3, amending ADR-018 B.5's `saved + 1`): reading the clock
//! after the holder's last store puts the cells above every read version sampled before, so a
//! transaction that read a cell before the borrow cannot accept another one after it without
//! revalidating.

use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::Oop;
use mt_core::layout::{global_binding, shared_storage_object as so};
use mt_heap::{Heap, SharedHeap};

use crate::mode::ModeFault;
use crate::orecs::StripeTable;
use crate::shared_tables::SharedTables;
use crate::tm::Location;

/// The global version clock of ADR-006 (`GVC`; ADR-019 D.3, D.5, D.8). Read by every shared
/// write and every grant return; ticked by writing commits under D.8's default commit clock
/// (`tm::Tick`; read after the write-back under `tm::NoTick`) and raised by transactional reads
/// that meet a newer version ([`crate::tm`]); never moved by an ordinary access. One per OS process: a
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
    store_value(heap, storage, i, value, true);
    let clock = GVC.load(Ordering::SeqCst);
    let version = clock.max(old) + 1;
    heap.set_slot_seqcst(storage, orec_slot, Orec::Unlocked(version).to_oop());
    // Slice WS-K89: announced once the release made the value visible.
    crate::watch::published(heap, storage, i);
    #[cfg(debug_assertions)]
    drop(zone);
    Ok(version)
}

/// The one store of a cell's value (slice WS-K89; [`crate::watch`], "The choke point"): every
/// path that publishes a value into cell `i` of `storage` stores it here — sequentially consistent
/// with `seqcst`, as an ordinary write, a commit's write-back and an undo store it, plain as a fold
/// in place stores the writer's own — and announces it with [`crate::watch::published`] once a
/// reader sees it. In debug builds the store counts as unannounced until then. Allocation-free.
#[inline]
pub fn store_value(heap: &SharedHeap, storage: Oop, i: usize, value: Oop, seqcst: bool) {
    if seqcst {
        heap.set_slot_seqcst(storage, so::value_slot(i), value);
    } else {
        heap.set_slot(storage, so::value_slot(i), value);
    }
    crate::watch::stored();
}

/// A rollback's restore of cell `i` of `storage` to `old` (ADR-019 C.2; `mt-interp`'s
/// `replay_undo`): stored through the choke point and announced at once — no orec is held for an
/// undone in-place write — so that a watcher that saw the undone value looks again (slice WS-K89).
pub fn restore_value(heap: &SharedHeap, storage: Oop, i: usize, old: Oop) {
    store_value(heap, storage, i, old, true);
    crate::watch::published(heap, storage, i);
}

// ─────────────── region 0's locations under their orecs (ADR-019 D.1, D.2, D.7) ───────────────

/// Whether `binding` has the layout of a binding object since layout version 7
/// (`mt_core::layout::global_binding`: `KEY`, `VALUE`, then the inline `OREC` of `VALUE`).
#[inline]
pub fn binding_ok(heap: &SharedHeap, binding: Oop) -> bool {
    binding.is_reference()
        && heap.format(binding).holds_oops()
        && heap.len(binding) >= global_binding::SLOT_COUNT
}

/// Whether `object` has pointer slot `slot`.
pub(crate) fn pointer_slot_ok(heap: &SharedHeap, object: Oop, slot: usize) -> bool {
    object.is_reference() && heap.format(object).holds_oops() && slot < heap.len(object)
}

/// Whether `object` is a byte or word object with the 64-bit unit `unit` (D.1: such objects
/// stripe by their units).
pub(crate) fn unit_ok(heap: &SharedHeap, object: Oop, unit: usize) -> bool {
    object.is_reference() && heap.units(object).is_some_and(|units| unit < units)
}

/// Where the orec of a shared location lives (ADR-019 D.1): inline in the heap — a cell's, a
/// `var` binding's `OREC`, a SmallInteger in the object's word — or in a stripe of the session's
/// table, which every other shared location shares by `mix(identity hash, unit)`. Every operation
/// on it is sequentially consistent (D.2), so the stripes and the inline orecs take part in one
/// total order. Both hold the word itself, found once per access ([`SharedHeap::pointer_body`]),
/// so an access loads its orec twice and its value once without locating the object again.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OrecAt<'t> {
    /// The word of an inline orec, whose SmallInteger is the orec ([`Orec::to_oop`]).
    Inline(&'t AtomicU64),
    /// Stripe `index` of the session's table (`crate::orecs::StripeTable`), whose word is the
    /// orec ([`Orec::to_word`]).
    Stripe {
        /// The stripe's word.
        orec: &'t AtomicU64,
        /// Its index in the table, what a read-set entry records (no oop, D.1).
        index: u32,
    },
}

impl OrecAt<'_> {
    /// The orec, one SeqCst load; `None` for a word that is no state word.
    #[inline]
    pub(crate) fn load(self) -> Option<Orec> {
        match self {
            OrecAt::Inline(word) => Orec::from_oop(Oop::from_raw(word.load(Ordering::SeqCst))),
            OrecAt::Stripe { orec, .. } => Orec::from_word(orec.load(Ordering::SeqCst)),
        }
    }

    /// Takes the orec from `current` to `new` in one SeqCst compare-exchange; whether it took.
    #[inline]
    pub(crate) fn compare_exchange(self, current: Orec, new: Orec) -> bool {
        let (word, current, new) = match self {
            OrecAt::Inline(word) => (word, current.to_oop().raw(), new.to_oop().raw()),
            OrecAt::Stripe { orec, .. } => (orec, current.to_word(), new.to_word()),
        };
        word.compare_exchange(current, new, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// Stores `orec`, SeqCst: a release.
    #[inline]
    pub(crate) fn store(self, orec: Orec) {
        match self {
            OrecAt::Inline(word) => word.store(orec.to_oop().raw(), Ordering::SeqCst),
            OrecAt::Stripe { orec: word, .. } => word.store(orec.to_word(), Ordering::SeqCst),
        }
    }

    /// The stripe's index, or `None` for an inline orec.
    #[inline]
    pub(crate) fn stripe(self) -> Option<u32> {
        match self {
            OrecAt::Stripe { index, .. } => Some(index),
            OrecAt::Inline(_) => None,
        }
    }
}

/// The stripe of unit `unit` of the object whose identity hash is `ident_hash`, in the session's
/// table (D.1): `mix(identity hash, unit)` modulo its size. The identity hash is
/// address-independent (ADR-001), so the stripe survives collections.
#[inline]
pub(crate) fn stripe_at(stripes: &StripeTable, ident_hash: u32, unit: usize) -> OrecAt<'_> {
    let index = stripes.index_of(ident_hash, unit);
    OrecAt::Stripe {
        orec: stripes.orec(index),
        index: index as u32,
    }
}

/// The stripe of unit `unit` of `object` (see [`stripe_at`]).
#[inline]
pub(crate) fn stripe_of<'t>(
    stripes: &'t StripeTable,
    heap: &SharedHeap,
    object: Oop,
    unit: usize,
) -> OrecAt<'t> {
    stripe_at(stripes, heap.ident_hash(object), unit)
}

/// The inline orec of `location` — a cell's, a binding's `OREC` — or `None` for a striped one
/// or a location outside its object (D.1).
#[inline]
pub(crate) fn inline_orec(heap: &SharedHeap, location: Location) -> Option<OrecAt<'_>> {
    let (object, slot) = match location {
        Location::Cell { storage, index } => (storage, so::orec_slot(index)),
        Location::Binding { binding } => (binding, global_binding::OREC),
        Location::Slot { .. } => return None,
    };
    heap.pointer_body(object)?
        .slots
        .get(slot)
        .map(OrecAt::Inline)
}

/// The versioned read of D.2 over `orec` (D.3 step 2): load the orec, wait while it is held,
/// read with `load`, reload the orec, and repeat on a change. `Granted` is a cell's alone (an
/// exclusive borrow, reached only by its holder): over a binding's orec or a stripe, which have
/// no `Granted` state (D.3), it is a corrupt word. Answers the value with the version it was read
/// at, `None` for a `Granted` cell.
#[inline]
fn load_versioned<T>(
    heap: &SharedHeap,
    orec: OrecAt<'_>,
    granted: bool,
    load: impl Fn() -> T,
) -> Result<(T, Option<u64>), CellError> {
    let mut waits = 0u32;
    loop {
        let before = orec.load().ok_or(CellError::Corrupt)?;
        let version = match before {
            Orec::TxLocked(_) => {
                wait_for_hold(heap, &mut waits)?;
                continue;
            }
            Orec::Unlocked(v) => Some(v),
            Orec::Granted(_) if granted => None,
            Orec::Granted(_) => return Err(CellError::Corrupt),
        };
        let value = load();
        if orec.load() == Some(before) {
            return Ok((value, version));
        }
        // A writer took and released the orec in between: contention.
        wait_for_hold(heap, &mut waits)?;
    }
}

/// What one versioned read of a pointer-valued location found ([`load_location`]): the value,
/// the version it was read at (`None`: a `Granted` cell, the exclusive holder's), and the stripe
/// it was validated against, for a slot.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocationRead {
    /// The value.
    pub(crate) value: Oop,
    /// The version both orec loads found, or `None` for a `Granted` cell.
    pub(crate) version: Option<u64>,
    /// The stripe's index, for a slot.
    pub(crate) stripe: Option<u32>,
}

/// The versioned read of a pointer-valued shared location (ADR-019 D.2, D.3 step 2): a cell
/// under its inline orec ([`load_cell`]), a binding's `VALUE` under its `OREC`, a pointer slot
/// under its stripe — the object located once, its words loaded SeqCst. One linearizable event.
/// A location outside its object is `Bounds`.
pub(crate) fn load_location(
    tables: &SharedTables,
    heap: &SharedHeap,
    location: Location,
) -> Result<LocationRead, CellError> {
    match location {
        Location::Cell { storage, index } => {
            let (value, version) = match load_cell(heap, storage, index)? {
                CellRead::Versioned { value, version } => (value, Some(version)),
                CellRead::Granted { value } => (value, None),
            };
            Ok(LocationRead {
                value,
                version,
                stripe: None,
            })
        }
        Location::Binding { binding } => {
            let body = heap
                .pointer_body(binding)
                .filter(|body| body.slots.len() >= global_binding::SLOT_COUNT)
                .ok_or(CellError::Bounds)?;
            let value = &body.slots[global_binding::VALUE];
            let orec = OrecAt::Inline(&body.slots[global_binding::OREC]);
            let (value, version) = load_versioned(heap, orec, false, || {
                let v = Oop::from_raw(value.load(Ordering::SeqCst));
                // ADR-031 I.2 (measuring build `gc-census`): a load of a slot's word.
                #[cfg(feature = "gc-census")]
                mt_heap::gc_census::versioned_load(heap, binding, v);
                v
            })?;
            Ok(LocationRead {
                value,
                version,
                stripe: None,
            })
        }
        Location::Slot { object, slot } => {
            let body = heap
                .pointer_body(object)
                .filter(|body| slot < body.slots.len())
                .ok_or(CellError::Bounds)?;
            let value = &body.slots[slot];
            let orec = stripe_at(tables.stripes(), body.ident_hash, slot);
            let (value, version) = load_versioned(heap, orec, false, || {
                let v = Oop::from_raw(value.load(Ordering::SeqCst));
                // ADR-031 I.2 (measuring build `gc-census`): a load of a slot's word.
                #[cfg(feature = "gc-census")]
                mt_heap::gc_census::versioned_load(heap, object, v);
                v
            })?;
            Ok(LocationRead {
                value,
                version,
                stripe: orec.stripe(),
            })
        }
    }
}

/// The versioned read of the 64-bit unit `unit` of a shared byte or word object (D.1, D.2):
/// under the unit's stripe, the unit loaded whole (`SharedHeap::unit_seqcst`). Answers the unit,
/// its version and the stripe's index. A location that is no unit of a byte or word object is
/// `Bounds`.
pub(crate) fn load_unit(
    tables: &SharedTables,
    heap: &SharedHeap,
    location: Location,
) -> Result<(u64, u64, u32), CellError> {
    let Location::Slot { object, slot: unit } = location else {
        return Err(CellError::Bounds);
    };
    if !unit_ok(heap, object, unit) {
        return Err(CellError::Bounds);
    }
    let orec = stripe_of(tables.stripes(), heap, object, unit);
    let (bits, version) = load_versioned(heap, orec, false, || heap.unit_seqcst(object, unit))?;
    Ok((
        bits,
        version.ok_or(CellError::Corrupt)?,
        orec.stripe().ok_or(CellError::Corrupt)?,
    ))
}

/// D.2's ordinary write over `orec`, which is not a cell's (a binding's `OREC`, a stripe): CAS
/// `Unlocked(v)` to `TxLocked(0)` — waiting for another writer's or a commit's hold (D.6) —, run
/// `store`, read the clock and release `Unlocked(max(GVC, v) + 1)` without ticking it. Answers
/// the new version. Neither has a `Granted` state, so meeting one is a corrupt word.
fn write_versioned(
    heap: &SharedHeap,
    orec: OrecAt<'_>,
    store: impl FnOnce(),
) -> Result<u64, CellError> {
    let locked = Orec::TxLocked(0);
    let mut waits = 0u32;
    let old = loop {
        match orec.load().ok_or(CellError::Corrupt)? {
            Orec::Unlocked(v) => {
                if orec.compare_exchange(Orec::Unlocked(v), locked) {
                    break v;
                }
                // Another writer claimed it first: contention.
            }
            Orec::TxLocked(_) => {}
            Orec::Granted(_) => return Err(CellError::Corrupt),
        }
        wait_for_hold(heap, &mut waits)?;
    };
    // D.6: the hold allocates nothing; debug builds assert it.
    #[cfg(debug_assertions)]
    let zone = mt_core::no_alloc::NoAllocZone::enter();
    store();
    let clock = GVC.load(Ordering::SeqCst);
    let version = clock.max(old) + 1;
    orec.store(Orec::Unlocked(version));
    #[cfg(debug_assertions)]
    drop(zone);
    Ok(version)
}

/// The ordinary write of a pointer-valued shared location (ADR-019 D.2): a cell through
/// [`write_cell`] (its `STATE` check included), a binding's `VALUE` under its `OREC` and a pointer
/// slot under its stripe through the same protocol — lock, store (SeqCst), release above the
/// clock without ticking it. Answers the new version. The caller validated `value` for repeated
/// sharing and checked the authority. A location outside its object is `Bounds`.
pub(crate) fn write_location(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    value: Oop,
) -> Result<u64, CellError> {
    match location {
        Location::Cell { storage, index } => write_cell(heap, storage, index, value),
        Location::Binding { binding } => {
            let body = heap
                .pointer_body(binding)
                .filter(|body| body.slots.len() >= global_binding::SLOT_COUNT)
                .ok_or(CellError::Bounds)?;
            write_versioned(
                heap,
                OrecAt::Inline(&body.slots[global_binding::OREC]),
                || heap.set_slot_seqcst(binding, global_binding::VALUE, value),
            )
        }
        Location::Slot { object, slot } => {
            let body = heap
                .pointer_body(object)
                .filter(|body| slot < body.slots.len())
                .ok_or(CellError::Bounds)?;
            // The table is reached before the hold (D.6: no allocation inside it).
            let orec = stripe_at(tables.stripes(), body.ident_hash, slot);
            write_versioned(heap, orec, || heap.set_slot_seqcst(object, slot, value))
        }
    }
}

/// The ordinary write of the bits of `bits` that `mask` selects into the 64-bit unit at
/// `location` of a shared byte or word object (D.1, D.2): under the unit's stripe, one
/// read-modify-write of its word (`SharedHeap::update_unit_seqcst`), so another writer's bytes of
/// the unit are kept. Answers the new version.
pub(crate) fn write_unit(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    mask: u64,
    bits: u64,
) -> Result<u64, CellError> {
    let Location::Slot { object, slot: unit } = location else {
        return Err(CellError::Bounds);
    };
    if !unit_ok(heap, object, unit) {
        return Err(CellError::Bounds);
    }
    let orec = stripe_of(tables.stripes(), heap, object, unit);
    write_versioned(heap, orec, || {
        heap.update_unit_seqcst(object, unit, mask, bits)
    })
}

/// `mode::Plain`'s read of a shared location (ADR-019 C.1, D.2, D.7): one linearizable event
/// under the location's orec — a cell's inline orec ([`read_cell`]), a `var` binding's `OREC`, a
/// region-0 object's or class-side `var` slot's stripe (slice WS-T2.2). The barrier calls it for
/// region 0 after its dispatch admitted the read, with the slot index checked, and so do the
/// callers that hold a binding and the class-side path of the interpreter.
#[inline]
pub fn plain_read(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
) -> Result<Oop, ModeFault> {
    match location {
        Location::Cell { storage, index } => read_cell(heap, storage, index),
        Location::Binding { .. } | Location::Slot { .. } => {
            load_location(tables, heap, location).map(|read| read.value)
        }
    }
    .map_err(ModeFault::Cell)
}

/// `mode::Plain`'s write of a shared location (ADR-019 C.1, D.2, D.7): the versioned write under
/// the location's orec — a cell's ([`write_cell`], its `STATE` check included), a `var`
/// binding's `OREC`, a slot's stripe — CAS `Unlocked(v)` to `TxLocked(0)`, store, release
/// `Unlocked(max(GVC, v) + 1)` without ticking the clock (slice WS-T2.2). The caller validated
/// `value` for repeated sharing and checked the authority (`shared_store_check`, the reference's
/// mode, the storage's grants).
#[inline]
pub fn plain_write(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    value: Oop,
) -> Result<(), ModeFault> {
    write_location(tables, heap, location, value)
        .map(drop)
        .map_err(ModeFault::Cell)
}

/// `mode::Plain`'s read of the 64-bit unit at `location` of a shared byte or word object
/// (ADR-019 D.1, D.2): one linearizable event under the unit's stripe (`load_unit`).
#[inline]
pub fn plain_read_unit(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
) -> Result<u64, ModeFault> {
    load_unit(tables, heap, location)
        .map(|(bits, _, _)| bits)
        .map_err(ModeFault::Cell)
}

/// `mode::Plain`'s write of the bits `mask` selects into the 64-bit unit at `location` of a
/// shared byte or word object (ADR-019 D.1, D.2): the versioned write under the unit's stripe
/// (`write_unit`).
#[inline]
pub fn plain_write_unit(
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    mask: u64,
    bits: u64,
) -> Result<(), ModeFault> {
    write_unit(tables, heap, location, mask, bits)
        .map(drop)
        .map_err(ModeFault::Cell)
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
/// the only one who reached the cells in place, has stopped accessing them. A grant lent on from
/// another exclusive one returns through [`return_to_outer_exclusive`] instead.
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

/// An exclusive grant's return to the holder of the exclusive grant it was lent on from, in
/// `lease_slot` (§4.15.4, §4.16.1; ADR-018's amendment on sub-leases of a storage): the marks of
/// that outer grant again, every orec `Granted(lease_slot)` and `EXCLUSIVE_ACTIVE` left set, so
/// that nobody else reaches the cells until it returns too. No version is released: the outer
/// grant kept the highest one it replaced, and its return resumes from that ([`return_exclusive`]).
/// Allocation-free, under the tables' write lock in the step that removes the inner grant, as
/// [`return_exclusive`].
pub fn return_to_outer_exclusive(heap: &SharedHeap, storage: Oop, lease_slot: u32) {
    if let Some(n) = cell_count(heap, storage) {
        let granted = Orec::Granted(lease_slot).to_oop();
        for i in 0..n {
            heap.set_slot_seqcst(storage, so::orec_slot(i), granted);
        }
    }
}

/// A transaction-local exclusive grant over every cell takes effect (ADR-020 I.3; §3.4.1:
/// lent storage keeps its class): `EXCLUSIVE_ACTIVE` is set — the storage is exclusively lent —
/// and the cells' orecs stay `Unlocked`, since the holder's writes are tentative and stay in its
/// redo buffer until the outer commit, and its reads are recorded TL2 reads. Every access path
/// checks the verdict before it touches an orec (ADR-019 D.6), so an external access still
/// coordinates and a sibling still meets `OwnershipError`. Unlike [`grant_exclusive`] it saves no
/// version: nothing will be written in place. Declared by slice M6.0; every transaction-local
/// exclusive grant over a storage takes this form since WS-A10.1 (`mt-interp`'s
/// `set_storage_marks`).
pub fn grant_exclusive_local(heap: &SharedHeap, storage: Oop) {
    let _ = update_state(heap, storage, |w| w | so::EXCLUSIVE_ACTIVE);
}

/// A transaction-local exclusive grant's return (ADR-020 I.3): clears `EXCLUSIVE_ACTIVE` without
/// a version change — nothing was written in place. Allocation-free, under the tables' write
/// lock in the step that removes the grant, as [`return_exclusive`]. Declared by slice M6.0;
/// every such return takes it since WS-A10.1 (`mt-interp`'s `return_lease`), but for a grant lent
/// on from another exclusive one: the marks are then the outer grant's and stay as they are.
pub fn return_exclusive_local(heap: &SharedHeap, storage: Oop) {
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
    store_value(heap, storage, i, value, true);
    // Slice WS-K89: the orec stays `Granted`; the value is visible to the holder now, and to
    // every reader of a granted cell (`CellRead::Granted`).
    crate::watch::published(heap, storage, i);
    Ok(())
}

/// Whether the storage's `STATE` word records a grant: one load, the shared primitives' fast
/// path while nothing is lent.
pub fn has_grants(heap: &Heap, storage: Oop) -> bool {
    state(heap, storage).is_some_and(|w| w & (so::READONLY_COUNT_MASK | so::EXCLUSIVE_ACTIVE) != 0)
}

/// Whether cell `i` of `storage` is `Granted`: an ordinary exclusive grant's cell, which its
/// holder writes in place ([`write_granted_cell`]) — a transaction-local exclusive grant leaves
/// its cells `Unlocked` and its holder writes through TL2 (ADR-020 I.3). One load.
pub fn cell_granted(heap: &SharedHeap, storage: Oop, i: usize) -> bool {
    cell_ok(heap, storage, i) && matches!(load_orec(heap, storage, i), Ok(Orec::Granted(_)))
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
    fn the_plain_mode_runs_the_versioned_protocol() {
        // ADR-019 C.1, D.2 (slices M5.0, WS-T2.2): a cell through the mode is the versioned cell,
        // a slot the versioned protocol under its stripe, which it advances without ticking the
        // clock; refusals are the cell protocol's.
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
        let stripes = tables.stripes();
        let stripe = stripes.orec(stripes.index_of(heap.ident_hash(s), so::MANAGER));
        assert_eq!(
            Orec::from_word(stripe.load(Ordering::SeqCst)),
            Some(Orec::Unlocked(clock + 1)),
            "the stripe released above the clock"
        );
        assert_eq!(GVC.load(Ordering::SeqCst), clock, "no tick");
        assert_eq!(
            Plain.write_owned(&tables, &heap, slot),
            Ok(()),
            "no hook in Plain"
        );
    }

    #[test]
    fn a_stripe_with_no_state_word_or_a_grant_is_corrupt() {
        // ADR-019 D.1, D.3: a stripe has no `Granted` state (shared regions' grants are decided
        // per access, never in a stripe), so a stripe that holds one — or no state word at all —
        // is reported, never interpreted, and nothing is written.
        let _clock = clock_lock();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let o = storage(&mut heap, &mut roots, 1, int(0));
        let slot = Location::Slot {
            object: o,
            slot: so::MANAGER,
        };
        let stripes = tables.stripes();
        let stripe = stripes.orec(stripes.index_of(heap.ident_hash(o), so::MANAGER));
        for word in [Orec::Granted(3).to_word(), 0b11] {
            stripe.store(word, Ordering::SeqCst);
            assert_eq!(
                plain_read(&tables, &heap, slot),
                Err(ModeFault::Cell(CellError::Corrupt))
            );
            assert_eq!(
                plain_write(&tables, &heap, slot, int(9)),
                Err(ModeFault::Cell(CellError::Corrupt))
            );
            assert_eq!(heap.slot(o, so::MANAGER), Oop::NULL, "unwritten");
        }
        stripe.store(0, Ordering::SeqCst);
    }

    #[test]
    fn readers_and_writers_of_a_stripe_wait_for_its_hold() {
        // ADR-019 D.2, D.6 under the parallel executor: an ordinary reader and writer of a slot
        // whose stripe a commit holds spin and then yield until the release, and the reader sees
        // the commit's value; the writer writes after it, above the release's version.
        let _clock = clock_lock();
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            workers: 3,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let tables = std::sync::Arc::new(SharedTables::new());
        let o = storage(&mut heap, &mut roots, 1, int(0));
        let slot = Location::Slot {
            object: o,
            slot: so::MANAGER,
        };
        let index = tables.stripes().index_of(heap.ident_hash(o), so::MANAGER);
        tables
            .stripes()
            .orec(index)
            .store(Orec::TxLocked(9).to_word(), Ordering::SeqCst);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let spawn = |w: u32, write: bool| {
            let worker = std::sync::Arc::clone(heap.shared()).attach(WorkerId(w));
            let (tables, done) = (std::sync::Arc::clone(&tables), std::sync::Arc::clone(&done));
            std::thread::spawn(move || {
                let seen = if write {
                    plain_write(&tables, &worker, slot, int(100)).map(|()| int(0))
                } else {
                    plain_read(&tables, &worker, slot)
                };
                done.fetch_add(1, Ordering::SeqCst);
                seen
            })
        };
        let reader = spawn(1, false);
        let writer = spawn(2, true);
        for _ in 0..1_000 {
            std::thread::yield_now();
            assert_eq!(
                done.load(Ordering::SeqCst),
                0,
                "an access went through a hold"
            );
        }
        // The commit writes back and releases.
        heap.set_slot_seqcst(o, so::MANAGER, int(42));
        tables
            .stripes()
            .orec(index)
            .store(Orec::Unlocked(7).to_word(), Ordering::SeqCst);
        let (read, written) = heap.idle(&mut [&mut roots], || {
            (reader.join().unwrap(), writer.join().unwrap())
        });
        assert!(read == Ok(int(42)) || read == Ok(int(100)), "{read:?}");
        assert_eq!(written, Ok(int(0)));
        assert_eq!(heap.slot(o, so::MANAGER), int(100));
        let after = Orec::from_word(tables.stripes().orec(index).load(Ordering::SeqCst));
        assert!(
            matches!(after, Some(Orec::Unlocked(v)) if v > 7),
            "{after:?}"
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a single worker met a held orec")]
    fn a_single_worker_never_meets_a_held_stripe() {
        // D.6: no orec is held across a step, a stripe's neither, so the reference executor's
        // one worker meeting a held stripe is a runtime bug, which debug builds report.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let o = storage(&mut heap, &mut roots, 1, int(0));
        let stripes = tables.stripes();
        stripes
            .orec(stripes.index_of(heap.ident_hash(o), so::MANAGER))
            .store(Orec::TxLocked(9).to_word(), Ordering::SeqCst);
        let _ = plain_read(
            &tables,
            &heap,
            Location::Slot {
                object: o,
                slot: so::MANAGER,
            },
        );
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

    #[test]
    fn a_grant_lent_on_returns_the_cells_to_the_outer_one_and_keeps_its_version() {
        // §4.15.4, §4.16.1; ADR-018's amendment on sub-leases of a storage: the inner grant finds
        // no version to save, its return makes the cells the outer grant's again, and the outer
        // one's return still releases them above the highest version from before both, here one
        // the clock has not reached.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 2, int(0));
        for _ in 0..5 {
            write_cell(&heap, s, 1, int(1)).unwrap();
        }
        let saved = grant_exclusive(&heap, s, 7);
        assert_eq!(
            grant_exclusive(&heap, s, 8),
            0,
            "no version left to replace"
        );
        write_granted_cell(&heap, s, 0, int(3)).unwrap();
        return_to_outer_exclusive(&heap, s, 7);
        assert_eq!(state(&heap, s), Some(so::EXCLUSIVE_ACTIVE));
        for i in 0..2 {
            assert_eq!(load_orec(&heap, s, i), Ok(Orec::Granted(7)));
            assert_eq!(
                write_cell(&heap, s, i, int(5)),
                Err(CellError::ExclusiveActive),
                "nobody but the outer holder"
            );
        }
        return_exclusive(&heap, s, saved);
        for i in 0..2 {
            assert!(matches!(load_orec(&heap, s, i), Ok(Orec::Unlocked(v)) if v > saved));
        }
        assert!(!has_grants(&heap, s));
        assert_eq!(read_cell(&heap, s, 0), Ok(int(3)));
    }

    #[test]
    fn a_transaction_local_exclusive_grant_marks_the_state_and_leaves_the_orecs() {
        // ADR-020 I.3 (slice M6.0, declared for WS-A10.1): the storage is marked exclusively lent
        // and its orecs stay `Unlocked` at their versions — the holder's writes stay in its redo
        // buffer —; the return clears the mark without a version change.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 2, int(0));
        let orecs = |heap: &Heap| (0..2).map(|i| load_orec(heap, s, i)).collect::<Vec<_>>();
        let before = orecs(&heap);
        assert!(before.iter().all(|o| matches!(o, Ok(Orec::Unlocked(_)))));
        grant_exclusive_local(&heap, s);
        assert_eq!(state(&heap, s), Some(so::EXCLUSIVE_ACTIVE));
        assert!(has_grants(&heap, s));
        assert_eq!(orecs(&heap), before, "no orec becomes Granted");
        return_exclusive_local(&heap, s);
        assert!(!has_grants(&heap, s));
        assert_eq!(orecs(&heap), before, "no version change");
    }
}
