//! Access modes (ADR-019 C.1; ADR-015 §4; §3.4.1, §16): how an access the barrier admitted is
//! performed — in ordinary execution ([`Plain`]) or inside a transaction's attempt (the
//! interpreter's `mt_interp::transactions::AttemptAccess`, the access of its `InAttempt` mode,
//! which wraps the attempt's record; WS-T1.1).
//!
//! Everything a step reaches is generic over the mode and instantiated once per mode, so the mode
//! is chosen per quantum and switched only where an attempt begins or ends, never tested per
//! access (C.1). The barrier's slot, byte and word functions take the mode as their first
//! argument (`crate::read_slot(&mut Plain, ...)`), and so do the shared primitives of
//! `mt-facilities` (`sharedAt`, `sharedAtPut`). A mode answers three questions, over a
//! [`Location`]:
//!
//! - [`AccessMode::write_owned`]: owner-only storage the barrier admitted a write of is about to
//!   change. `Plain` does nothing; `InAttempt` appends the unit's old contents to the attempt's
//!   undo log before the store, unless the attempt allocated the object (C.2).
//! - [`AccessMode::read_shared`]: a read of a shared location — a `SharedStorage` cell, a
//!   region-0 object's slot. `Plain` runs the ordinary protocol (D.2); `InAttempt` TL2's
//!   transactional read (D.3).
//! - [`AccessMode::write_shared`]: a write of a shared location, the value validated and the
//!   authority checked by the caller. `Plain` writes it (D.2); `InAttempt` buffers it (D.4).
//!
//! Owned reads are the same plain loads in both modes, and the barrier makes them itself.
//!
//! **Plain keeps today's behaviour** (slice M5.0): its owned-write hook is empty, a cell is the
//! versioned cell of `crate::shared` (`read_cell`, `write_cell`), and a slot of region 0 is one
//! sequentially consistent load or store, as before. Its shared bodies live in `crate::shared`
//! ([`crate::shared::plain_read`], [`crate::shared::plain_write`]), which WS-T2 owns: WS-T2.2
//! brings region 0 and `var` bindings under their orecs there without editing the barrier. `Plain`
//! holds no reference to an attempt, so no ordinary access can test one.
//!
//! **The attempt's mode in round 1** (slices WS-T1.1, WS-T1.2, WS-T1.4): its owned-write hook
//! undo-logs; a `SharedStorage` cell is read and written through TL2 ([`crate::tm::Tx::read`] and
//! [`crate::tm::Tx::write`], WS-T1.2), whose [`ModeFault::Conflict`] retries the attempt; a
//! region-0 slot is read through `Tx::read` too — the attempt's own redo first, otherwise one
//! sequentially consistent load, untracked — and its write is refused before effect with
//! `AccessFault::TransactionEffect` until WS-T2.2, but for an object the attempt allocated
//! itself.
//!
//! **The trusted accessors** (`crate::read_slot_trusted` and its kin) bypass the mode; ADR-019
//! C.11 holds their callers to it (the barrier's module documentation): a shared location is read
//! with `crate::read_shared_slot_trusted`, which calls [`AccessMode::read_shared`], and a store on
//! the program's behalf into owner-only storage with `crate::write_owned_slot_trusted`, which
//! calls [`AccessMode::write_owned`] first.

use mt_core::Oop;
use mt_heap::Heap;

use crate::barrier::AccessFault;
use crate::shared::CellError;
use crate::shared_tables::SharedTables;
use crate::tm::{Conflict, Location};

/// Why a mode did not perform an access (ADR-019 A.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeFault {
    /// The versioned-cell protocol refused the access (§4.14.2): bounds, a grant's state word, a
    /// held or corrupt orec ([`CellError`]). Ordinary execution reports it as before: the shared
    /// primitives fail into their method bodies.
    Cell(CellError),
    /// The access is refused before effect with this fault: inside an attempt, `AccessSuspended`
    /// under a suspending ordinary grant (`AccessFault::Suspended`, I.3), or a staged limitation
    /// of round 1 (`AccessFault::TransactionEffect`: region-0 writes until WS-T2.2, R).
    Access(AccessFault),
    /// The attempt must retry (B.6): internal conflict recovery, never an application exception
    /// (§16.5). Only an attempt's mode answers it. Its callers hand it to the attempt's retry
    /// (`Interpreter::retry_attempt`, WS-T1.2): the shared primitives directly, the barrier as
    /// [`AccessFault::Conflict`], which the interpreter's `raise_fault` turns into the retry.
    Conflict(Conflict),
}

/// An access mode (ADR-019 C.1, A.5); see the module documentation. Implemented by [`Plain`]
/// here and by `mt_interp::transactions::AttemptAccess`, which wraps the running attempt's
/// record, in the interpreter (WS-T1.1).
pub trait AccessMode {
    /// Owner-only storage at `location` is about to be written: the barrier admitted the write
    /// under the authority it was checked under, and stores after this hook answers `Ok` (C.2).
    fn write_owned(&mut self, heap: &Heap, location: Location) -> Result<(), ModeFault>;

    /// The value at the shared `location` (D.2, D.3), one linearizable event (§3.3).
    fn read_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<Oop, ModeFault>;

    /// Writes `value` to the shared `location` (D.2, D.4): the caller validated `value` for
    /// repeated sharing and checked the authority first.
    fn write_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault>;
}

/// Ordinary execution's mode (ADR-019 C.1): every barrier function as it was before M5 — owned
/// accesses keep ADR-002's fast path, shared ones their versioned protocol. A unit struct, so
/// passing `&mut Plain` costs nothing once the barrier is inlined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Plain;

impl AccessMode for Plain {
    #[inline(always)]
    fn write_owned(&mut self, _heap: &Heap, _location: Location) -> Result<(), ModeFault> {
        Ok(())
    }

    #[inline(always)]
    fn read_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<Oop, ModeFault> {
        crate::shared::plain_read(tables, heap, location)
    }

    #[inline(always)]
    fn write_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault> {
        crate::shared::plain_write(tables, heap, location, value)
    }
}
