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
//! - [`AccessMode::read_owned`] (TESSERA, ADR-T01 H14): owner-only storage the barrier admitted
//!   a read of is about to be read. `Plain` does nothing; `InAttempt` records the object while the
//!   attempt's code asked for its owned reads.
//! - [`AccessMode::read_shared`]: a read of a shared location — a `SharedStorage` cell, a `var`
//!   binding's `VALUE`, a region-0 object's slot, a class-side `var` slot, a slot of a shared
//!   region's object (WS-A9.4; J.3). `Plain` runs the ordinary protocol (D.2); `InAttempt` TL2's
//!   transactional read (D.3).
//! - [`AccessMode::write_shared`]: a write of a shared location, the value validated and the
//!   authority checked by the caller. `Plain` writes it (D.2); `InAttempt` buffers it (D.4).
//! - [`AccessMode::read_shared_unit`] and [`AccessMode::write_shared_unit`]: the same for the
//!   64-bit units of a shared byte or word object (D.1), which hold no reference.
//! - [`AccessMode::record_verdict`] (ADR-020 D.3; slice WS-A10.1): an authority verdict the
//!   barrier's slow path took, with its decider, for a closed child's witness. `Plain` records
//!   nothing.
//! - [`AccessMode::awaits_turn`] (ADR-020 J.3; slice WS-F4.2): whether the verdict's decider is a
//!   grant of a position preceding the candidate the attempt runs as, which makes the slow path
//!   answer [`AccessFault::Turn`] — the candidate waits for its turn — instead of the verdict.
//!   `Plain` answers `false`.
//!
//! - [`AccessMode::GUARDED`] (ADR-022 C.4; slice M8.0): whether the mode is a speculative
//!   attempt's, a constant the barrier's dispatch tests before everything else — a guarded mode
//!   admits tag-1 reads and the attempt's own chunks and answers [`ModeFault::Guard`] for every
//!   other tag, reaching no probe and no slow path; `Plain` and the attempt's mode are not
//!   guarded, and the compiler removes the branch from them. `mt-interp`'s `Speculative` mode
//!   (slice WS-L1.1) is the one guarded mode; its `read_shared`, `write_shared`, the unit hooks
//!   and `write_owned` answer `Guard` themselves, since `read_binding` and `write_binding` reach
//!   the mode without the dispatch.
//!
//! Owned reads are the same plain loads in both modes, and the barrier makes them itself. Since
//! TESSERA's slice tessera-hood-readset (ADR-T01 F row H14; ADR-019 B.3 and C.12 as amended) the
//! barrier tells the mode of each one first, [`AccessMode::read_owned`]: `Plain`'s hook is empty
//! and compiles away; an attempt's records the object while its code asked for its owned reads
//! (`Transaction recordReads`), behind one test of the record's flag.
//!
//! **`Plain`** (slice M5.0; WS-T2.2): its owned-write hook is empty, and every shared location
//! runs the versioned protocol over its orec — a cell's inline orec (`crate::shared::read_cell`,
//! `write_cell`), a `var` binding's own `OREC`, the session's stripe of a region-0 object's slot,
//! of a class-side `var` slot and of a byte or word object's unit (D.1, D.2, D.7). Its bodies live
//! in `crate::shared` ([`crate::shared::plain_read`], [`crate::shared::plain_write`],
//! [`crate::shared::plain_read_unit`], [`crate::shared::plain_write_unit`]), which WS-T2 owns.
//! `Plain` holds no reference to an attempt, so no ordinary access can test one.
//!
//! **The attempt's mode** (slices WS-T1.1, WS-T1.2, WS-T1.4, WS-T2.2): its owned-write hook
//! undo-logs; every shared location is read and written through TL2 ([`crate::tm::Tx::read`],
//! [`crate::tm::Tx::write`] and their unit forms), whose [`ModeFault::Conflict`] retries the
//! attempt — `SharedStorage` cells since WS-T1.2, region 0's bindings, slots and units since
//! WS-T2.2 —, but for an object the attempt allocated itself, which it reads and writes in place
//! (J.7).
//!
//! **The trusted accessors** (`crate::read_slot_trusted` and its kin) bypass the mode; ADR-019
//! C.11 holds their callers to it (the barrier's module documentation): a shared location is read
//! with `crate::read_shared_slot_trusted` (a binding's `VALUE` with `crate::read_binding_trusted`),
//! which calls [`AccessMode::read_shared`], and a store on
//! the program's behalf into owner-only storage with `crate::write_owned_slot_trusted`, which
//! calls [`AccessMode::write_owned`] first.

use mt_core::{Oop, Tag};
use mt_heap::Heap;

use crate::barrier::AccessFault;
use crate::context::Access;
use crate::grant_versions::Ground;
use crate::precedence::Mark;
use crate::shared::CellError;
use crate::shared_tables::SharedTables;
use crate::tm::{Conflict, Location, VerdictEntry};

/// Why a mode did not perform an access (ADR-019 A.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeFault {
    /// The versioned-cell protocol refused the access (§4.14.2): bounds, a grant's state word, a
    /// held or corrupt orec ([`CellError`]). Ordinary execution reports it as before: the shared
    /// primitives fail into their method bodies.
    Cell(CellError),
    /// The access is refused before effect with this fault: inside an attempt, `AccessSuspended`
    /// under a suspending ordinary grant (`AccessFault::Suspended`, I.3), or a staged limitation
    /// (`AccessFault::TransactionEffect`: a runtime store into region 0 on the program's behalf
    /// that cannot be buffered; round 1 refused every region-0 write, R).
    Access(AccessFault),
    /// The attempt must retry (B.6): internal conflict recovery, never an application exception
    /// (§16.5). Only an attempt's mode answers it. Its callers hand it to the attempt's retry
    /// (`Interpreter::retry_attempt`, WS-T1.2): the shared primitives directly, the barrier as
    /// [`AccessFault::Conflict`], which the interpreter's `raise_fault` turns into the retry.
    Conflict(Conflict),
    /// A speculative attempt's guard (ADR-022 B.1, C.4; §30.1's "runtime guards"; slice M8.0
    /// declares it): the access is outside what restricted Level 0 may touch — a read of a slot,
    /// byte or word that is neither a completed value's or read-only identity object's (tag 1)
    /// nor inside the attempt's own chunks, a store into any such object, a `var` binding or
    /// shared cell reached through the mode's `read_shared` and `write_shared` hooks. Only the
    /// `Speculative` mode answers it, through a guarded dispatch ([`AccessMode::GUARDED`]) and its
    /// own hooks; never an application exception: the helper ends the attempt as dropped (cause
    /// `Guard`), nothing of it observable, and the continuation re-executes the send inline at its
    /// own position (C.7). Declared by slice M8.0, answered since WS-L1.1.
    Guard,
    /// A transaction that conflicts keep discarding holds writes of the location back, by this mark
    /// (§16.8.2; [`crate::precedence`]). Only ordinary execution's write answers it, before any
    /// effect: the process waits until the pause ends and issues the write again. Never a refusal.
    HeldBack(Mark),
}

/// An access mode (ADR-019 C.1, A.5); see the module documentation. Implemented by [`Plain`]
/// here and by `mt_interp::transactions::AttemptAccess`, which wraps the running attempt's
/// record, in the interpreter (WS-T1.1).
pub trait AccessMode {
    /// Whether the mode is a speculative attempt's (ADR-022 C.4; ADR-002 and ADR-015 §1 as
    /// amended; slice M8.0): a constant the barrier's `dispatch` tests **first** — before the
    /// region-0 branch and the cache probe —, so that a guarded mode admits a completed value's
    /// or read-only identity object's read (tag 1) and — through the range test over the
    /// attempt's chunks ([`guarded_owns`](Self::guarded_owns)) — the attempt's own allocations for
    /// reads and writes, and answers
    /// [`ModeFault::Guard`] for every other tag — `Tag::RUNTIME`, region 0, every subdivision tag,
    /// the owner's own included —, never reaching the probe, the slow path or the caches, which
    /// stay empty. `false` for [`Plain`] and the attempt's mode, where the compiler removes the
    /// branch (the `Plain` loop is measured at M8.0 and at every merge of WS-L); `true` for the
    /// `Speculative` mode (slice WS-L1.1).
    const GUARDED: bool;

    /// Whether `oop` lies in the speculative attempt's own chunks (ADR-022 C.4, B.2; slice
    /// WS-L1.1): the range test over `Attempt.chunks` by which a guarded dispatch admits the
    /// attempt's own allocations for reads and writes. Asked by the guarded dispatch only, after
    /// the `Tag::VALUE` test; `false` — this default — for every unguarded mode, which never
    /// asks.
    #[inline(always)]
    fn guarded_owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        let _ = (heap, oop);
        false
    }

    /// Owner-only storage at `location` is about to be written: the barrier admitted the write
    /// under the authority it was checked under, and stores after this hook answers `Ok` (C.2).
    /// `tables` lets an attempt's mode tell a runtime store into a shared location — a region-0
    /// object's or a shared region's (ADR-019 D.7, J.3), which the barrier itself never sends here
    /// — from owner-only storage, and refuse it before effect.
    fn write_owned(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<(), ModeFault>;

    /// The contents of `oop`, tagged `tag`, are about to be read as owned storage (ADR-019 B.3
    /// and C.12 as amended for ADR-T01 H14, TESSERA; slice tessera-hood-readset): the barrier's
    /// dispatch admitted a read of a slot, byte or word, or a primitive's whole-object read
    /// ([`crate::resolve_object_in`]), as owned (the dispatch's `Admit::Owned`) — a completed
    /// value's or read-only identity object's (tag 1) included, never a shared location —, and
    /// the load follows when this hook answers `Ok`. [`Plain`] does nothing — this default —,
    /// which compiles away; an attempt's mode records the object into the attempt's owned reads
    /// while its code asked for them, leaving out tag 1, tag 0 and its own allocations, and
    /// answers [`ModeFault::Conflict`] with `Conflict::Exhausted` when the record cannot grow
    /// (ADR-020 F.6's witness exhaustion: the attempt ends without a retry). Never called for a
    /// write.
    #[inline(always)]
    fn read_owned(&mut self, heap: &Heap, tag: Tag, oop: Oop) -> Result<(), ModeFault> {
        let _ = (heap, tag, oop);
        Ok(())
    }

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

    /// The 64-bit unit at the shared `location` — `Location::Slot { object, slot: unit }` of a
    /// byte or word object, a region-0 one since WS-T2.2 — one linearizable event (D.1: byte and
    /// word objects stripe by their units; D.2, D.3). A byte is the unit's byte `index % 8`,
    /// little-endian.
    fn read_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<u64, ModeFault>;

    /// Writes the bits of `bits` that `mask` selects into the 64-bit unit at the shared
    /// `location` of a byte or word object (D.1, D.2, D.4): a byte write selects its byte, a word
    /// write the whole unit; the unit's other bits are kept. The caller checked the authority
    /// first; bytes and words hold no reference, so nothing is validated for sharing.
    fn write_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        mask: u64,
        bits: u64,
    ) -> Result<(), ModeFault>;

    /// An authority verdict the evaluation depends on (ADR-020 D.3; D35, question 10), taken on
    /// the barrier's slow path — a miss, a refill, every verdict it never caches, a store's
    /// validation under a lease — and handed to the mode with its decider: an attempt's mode
    /// records it in the witness of a record that carries one, a closed child's
    /// (`Attempt::witness`; slice WS-A10.1). The cache-hit path never calls it: the caches hold
    /// positive verdicts only, each recorded at its refill. [`Plain`] records nothing — this
    /// default —, so ordinary execution's slow path pays a call it inlines away.
    #[inline(always)]
    fn record_verdict(&mut self, entry: VerdictEntry) {
        let _ = entry;
    }

    /// Whether a verdict decided by `decider` must not reach the evaluation (ADR-020 J.3, D.3;
    /// D35, question 10; slice WS-F4.2): an attempt's mode answers `true` for a family member
    /// running as a candidate when `decider` is the grant of a position that precedes it — E_i,
    /// the authority of its actual entry state, has that grant returned, so the verdict there
    /// would differ —, and the slow path then answers [`AccessFault::Turn`] instead of the
    /// verdict, recording nothing: the candidate waits for its turn and executes the access
    /// again after its promotion. Asked on the slow path only, before the verdict is recorded;
    /// [`Plain`] answers `false` — this default —, which it inlines away.
    #[inline(always)]
    fn awaits_turn(&self, decider: crate::tm::Decider) -> bool {
        let _ = decider;
        false
    }

    /// Whether a refusal has to come with what it rests on ([`Ground`]; §4.14.2): `true` for a
    /// transaction's attempt, whose refusals hold at the point where it is placed
    /// ([`refused_on`](Self::refused_on)). Asked on the slow path only. [`Plain`] answers `false` —
    /// this default —, so ordinary execution reads no version.
    #[inline(always)]
    fn places_refusals(&self) -> bool {
        false
    }

    /// The access is refused, on `ground`, and the refusal reaches the program when this answers
    /// `Ok` (§4.14.2, §16.3; ADR-019's amendment "Refusals and grants in an attempt's view"): an
    /// attempt's mode records it among its reads, or answers the [`Conflict`] when no view keeps
    /// them together. Asked only where [`places_refusals`](Self::places_refusals) answers `true`.
    #[inline(always)]
    fn refused_on(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        ground: &Ground,
    ) -> Result<(), Conflict> {
        let _ = (tables, heap, ground);
        Ok(())
    }

    /// The barrier's slow path admitted `op` over owner-only storage tagged `tag`, decided by
    /// tag, by a lease or by slot, and the access, or the verdict's caching, follows when this
    /// answers `Ok` (§3.4.1; ADR-019 C.2, D.3). An attempt's mode asks the tables at which clock
    /// position an event of another execution last gave the authority back
    /// ([`SharedTables::returned_since`]) and, when that lies past its read version, extends it
    /// first ([`Tx::extend_past`](crate::tm::Tx::extend_past)): the attempt uses the authority
    /// only under a view that contains the event, and answers [`Conflict`] when no such view keeps
    /// its reads. Never asked for a shared region's object, whose slots carry versions, nor on
    /// the cache-hit path: the caches hold only what this hook let through, and what was cached
    /// before the attempt began was given back before its first sample. [`Plain`] answers `Ok` —
    /// this default — without a look, so ordinary execution pays nothing.
    #[inline(always)]
    fn takes_authority(
        &mut self,
        tables: &SharedTables,
        heap: Option<&Heap>,
        tag: Tag,
        op: Access,
    ) -> Result<(), Conflict> {
        let _ = (tables, heap, tag, op);
        Ok(())
    }

    /// An access under a grant over a shared storage, whose cells came back from what was lent on
    /// over them at the clock position `position`
    /// ([`AuthorityTables::storage_returned_since`](crate::AuthorityTables::storage_returned_since);
    /// §3.4.1): [`takes_authority`](Self::takes_authority)'s rule for cells that are `Granted` and
    /// carry no version. [`Plain`] answers `Ok` — this default.
    #[inline(always)]
    fn takes_cells_back(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        position: u64,
    ) -> Result<(), Conflict> {
        let _ = (tables, heap, position);
        Ok(())
    }
}

/// Ordinary execution's mode (ADR-019 C.1): every barrier function as it was before M5 — owned
/// accesses keep ADR-002's fast path, shared ones their versioned protocol. A unit struct, so
/// passing `&mut Plain` costs nothing once the barrier is inlined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Plain;

impl AccessMode for Plain {
    /// Ordinary execution is never guarded (ADR-022 C.4): the barrier's dispatch is the
    /// release's.
    const GUARDED: bool = false;

    #[inline(always)]
    fn write_owned(
        &mut self,
        _tables: &SharedTables,
        _heap: &Heap,
        _location: Location,
    ) -> Result<(), ModeFault> {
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

    #[inline(always)]
    fn read_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<u64, ModeFault> {
        crate::shared::plain_read_unit(tables, heap, location)
    }

    #[inline(always)]
    fn write_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        mask: u64,
        bits: u64,
    ) -> Result<(), ModeFault> {
        crate::shared::plain_write_unit(tables, heap, location, mask, bits)
    }
}
