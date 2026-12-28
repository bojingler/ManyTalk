//! The shared-storage primitives (§4.14; ADR-011 C.4, E): `sharedStorageCreate`, `sharedAt`,
//! `sharedAtPut`, `sharedReadOnly`, `sharedSize`, `sharedMode`, `sharedControlReference`.
//!
//! The storage object (`mt_core::layout::shared_storage_object`) is runtime-protected and never
//! answered; references and controls are runtime-protected handles over it. Every failure is a
//! primitive failure whose method body signals the documented exception in the documented order
//! (read-only mode before bounds before admissibility), and every failure happens before any
//! cell is touched (§4.14.2).
//!
//! **Through the access mode** since slice M5.0 (ADR-019 A.5, C.1, D.3–D.4): `sharedAt` and
//! `sharedAtPut` reach a cell as a `tm::Location::Cell` through an `mt_authority::AccessMode` —
//! the registered functions are the `Plain` instantiations of [`at_in`] and [`at_put_in`], whose
//! behaviour is unchanged: the versioned-cell read and write, and an exclusive grant's holder
//! writing its `Granted` cell in place after the mode's owned-write hook. **Inside an attempt**
//! (slice WS-T1.2) the rows' `fun_in_attempt` are their `InAttempt` instantiations, generic over
//! the interpreter's `transactions::Mode` so that the mode's access over the process's attempt
//! record is built at the access itself, the rest of the primitive — its checks, its signals,
//! its checkpoint — running with the record in place: a read in the attempt's view and a write
//! buffered for the commit (WS-T2.1's TL2), the holder's `Granted` cell written in place under
//! the undo log (C.2), and a read that cannot be made consistent retrying the attempt
//! (`mode_failed`'s conflict arm; B.6, D.3) instead of failing into the method body.
//!
//! **Suspended access** (ADR-019 I.1, WS-A9.1): under a suspending ordinary grant `at:` and
//! `at:put:` signal `AccessSuspended`. **The waiting forms** (I.2, WS-A9.2; §4.14.2):
//! `awaitAt:` and `awaitAt:put:` (`sharedAwaitAt`, `sharedAwaitAtPut`) are validated as `at:`
//! and `at:put:` are, then consult the grants under the tables' write lock — the lock a return
//! takes to wake: no grant suspends the access, and it is performed as the ordinary form
//! performs it; the waiter or one of its structured ancestors holds a suspending grant
//! (`Ledger::structured_ancestry`, `AuthorityTables::suspended_by_ancestry`), and it signals
//! `AccessSuspended` at once; otherwise it takes a ticket in the storage's queue
//! (`AuthorityTables::enqueue_access`; `ResourceExhausted` when its room is denied, nothing
//! queued), pushes its `NativeKind::AccessWait` frame beneath the `Resend` frame of its park,
//! arrives at `#awaitParked` and parks on `WaitReason::Access`, a managed wait and a cancellation
//! point. The return of a grant over the storage wakes, for each slot, the first access to it whose
//! wait it has ended (`Interpreter::return_lease`); the re-issued send finds its frame, revalidates
//! everything, waits again while a grant suspends it or an earlier access to the same slot that
//! none suspends has not proceeded, and otherwise arrives at `#awaitBeforeAccess`, performs — its
//! linearization point — and pops the frame, whose drop hook passes the turn to the next one to
//! that slot (`SessionQueues`, the process's `mt_process::AccessExit`). Every other exit pops the
//! frame too: a failed revalidation before it signals, a cancellation delivered at the `Resend`
//! frame's safepoint as the unwind passes it, the fatal end (`Executor::settle`).
//!
//! **A part of the storage is lent** (§4.14.1; ADR-018's amendment on the loans of a part): only the
//! grants over the accessed cell count, so every question to the tables names the cell
//! (`mt_authority::SharedCell`), and an access asks them only where the storage's `STATE` or, while
//! nothing but parts is lent, the cell's own orec says that a grant may cover it
//! (`mt_authority::shared::cell_is_lent`).
//!
//! **Transaction-local grants** (ADR-019 F.3, I.5; §4.16.6; slice WS-A9.3): an access that only
//! the transaction-local grants of other attempts exclude (`AuthorityTables::shared_verdict`
//! answers `SharedVerdict::Coordinate`) is otherwise authorized, and `at:` and `at:put:` as well
//! as the waiting forms wait for it transparently — never `AccessSuspended` — in the storage's
//! queue, with the waiting forms' frame, checkpoints and baton rule ([`access_in`]): the ticket is
//! marked local and registered in the storage's pending count (ADR-020 I.5; slice WS-A10.1), and
//! while a local ticket is queued the storage is pending external, its `PENDING_EXTERNAL` bit set
//! under the same lock (`mt_authority::mark_pending_external`); the count stops another
//! transaction-local grant over the storage. The re-issued access revalidates everything: an
//! ordinary grant met then is the independent reason the ordinary form signals `AccessSuspended`
//! for; a waiting form waits on for it, its ticket no longer local and out of the count, since the
//! holder of that grant may be the one the count holds back (ADR-019's amendment on the waiting
//! accesses' turn). The last local ticket's leaving clears the bit and wakes the attempts waiting
//! for the count (`mt_interp::local_grants::SessionQueues`). Inside an attempt `at:` and `at:put:`
//! retry instead and wait at the retry point for the grant's return (`RetryWait::Lease`, registered
//! with the transaction's age; [`ordinary_in_attempt`]), and a grant of the attempt's own transaction
//! is `OwnershipError` (ADR-020 I.1); a process its host steps outside the scheduler cannot wait
//! and signals `AccessSuspended`.
//!
//! **Inside an attempt** (I.3, WS-A9.2b; §4.14.2: "Inside a transaction, a waiting access follows
//! the transaction's coordination and recovery rules"; §16.5, §16.6) the rows' `fun_in_attempt`
//! never wait in the attempt and never queue ([`await_in_attempt`]): validated as `at:` and
//! `at:put:` are, an access no grant suspends is performed as the attempt's `at:` and `at:put:`
//! perform it; under the at-once rule — or when its host steps the process outside the
//! scheduler — it signals `AccessSuspended` inside the attempt; otherwise the attempt retries
//! with `RetryWait::Grants { storage, slot, op }`: rolled back, it waits at its retry point
//! ([`retry_wait`], the `RetryWaitHook` [`crate::install`] installs), outside any attempt and
//! outside the order of the slot, registered among the storage's retry waiters under the tables'
//! write lock, and re-executes from its start when a return wakes it. The registration leaves on
//! every other end of the wait: the hook that finds nothing suspending any more, and the boundary
//! frame's drop hook (`SessionQueues`'s `leave_retry`) — the cancellation the retry point
//! delivers, the fatal end.
//!
//! **The trusted accessors** (ADR-019 C.11; WS-T1.4's audit): a cell is never reached through
//! them — every cell access goes through the mode or the cell protocol after the mode's hook.
//! What they read are runtime-protected handles, immutable once created: a reference's `STORAGE`
//! and `MODE`, a control's `PRINCIPAL` and `STORAGE`, the storage's `SIZE`. What they write are
//! fresh handles — a `SharedReference` that `readOnly` or a control's `readWrite`/`readOnly`
//! allocates in the current allocation frame, inside an attempt its chunks — and, outside attempts
//! only, the control `sharedStorageCreate` allocates (`Forbidden` inside one, H.2).

use mt_authority::boundary::{self, Mode, Recipient};
use mt_authority::shared as cells;
use mt_authority::tm::Location;
use mt_authority::{
    AccessMode, AuthorityTables, ModeFault, Plain, SharedCell, SharedVerdict, mark_pending_external,
};
use mt_core::layout::{
    shared_reference as sr, shared_storage_control as sc, shared_storage_object as so,
    well_known_classes as w,
};
use mt_core::{AccessWaitIdx, AllocationClass, FaultOperation, InjectionPoint, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::local_grants::SessionQueues;
use mt_interp::transactions;
use mt_interp::{Interpreter, PrimCall, PrimResult};
use mt_process::{Frame, FrameKind, Marker, NativeKind, Process, RetryWait, WaitReason};

use crate::support::{
    Out, Pins, fail, is_scheduled, is_well_known, ret, rt_int, rt_set_slot, rt_slot,
    signal_well_known, small, sym, symbol_is,
};
use mt_authority::Access;

/// Whether `value` may be stored in shared storage (repeated sharing).
fn admissible(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    boundary::validate(
        heap,
        &interp.authority,
        value,
        Recipient::Shared,
        Mode::RepeatedSharing,
    )
    .verdict
    .is_ok()
}

/// `SharedStorage class >> managedSize: count initial: initialValue` (ADR-011 C.4): validates
/// `initialValue` for repeated sharing, allocates the storage with every cell `Unlocked(0)` and
/// answers the owner-bound `SharedStorageControl`. Fails (the body signals `InvalidArgument`,
/// `BoundaryViolation` or `ResourceExhausted`) for a bad count, an inadmissible value, an
/// injected or real allocation failure, or inside a transaction.
pub fn storage_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (count, initial) = (call.arg(process, 0), call.arg(process, 1));
    let Some(count) = count.small_integer_value() else {
        return fail();
    };
    let Ok(size) = usize::try_from(count) else {
        return fail();
    };
    if process.txn.is_some() || !admissible(interp, heap, initial) {
        return fail();
    }
    if mt_ledger::check(
        InjectionPoint::BeforeCompoundAcceptance,
        AllocationClass::Application,
        FaultOperation::SharedStorageCreate,
    )
    .is_err()
    {
        return fail();
    }
    let (Some(storage_class), Some(control_class)) = (
        interp.well_known_class(w::SHARED_STORAGE),
        interp.well_known_class(w::SHARED_STORAGE_CONTROL),
    ) else {
        return fail();
    };
    // The creating process or, in a turn, the actor (§4.14.4), as with a region (ADR-017 A.3).
    let manager = mt_authority::Principal::of(&process.authority).domain();
    let Some(manager) = manager.manager_payload().map(small) else {
        return fail();
    };
    let pins = Pins::open(interp);
    let result = (|| -> Result<Option<Oop>, mt_interp::VmError> {
        let initial = pins.hold(interp, initial);
        let storage = match interp.alloc(
            heap,
            process,
            AllocRequest::pointers(storage_class, so::slot_count(size)).with_tag(Tag::RUNTIME),
        ) {
            Ok(oop) => oop,
            Err(mt_interp::VmError::Allocation(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let initial = pins.get(interp, initial);
        cells::initialise(heap, storage, size, initial, manager);
        // ADR-028 K.2: the measuring build's trace recorder declares the cells (never shipped).
        #[cfg(feature = "level0-trace")]
        mt_interp::level0_trace::created(interp, heap, process, storage, size, initial);
        let storage = pins.hold(interp, storage);
        let control = match interp.alloc(
            heap,
            process,
            AllocRequest::pointers(control_class, sc::SLOT_COUNT).with_tag(Tag::RUNTIME),
        ) {
            Ok(oop) => oop,
            Err(mt_interp::VmError::Allocation(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        for (slot, value) in [
            (sc::STORAGE, pins.get(interp, storage)),
            (sc::PRINCIPAL, manager),
            // No registration yet (§4.14.1).
            (sc::FOOTPRINTS, interp.nil()),
            (sc::FOOTPRINT_COUNT, small(0)),
        ] {
            rt_set_slot(heap, control, slot, value)?;
        }
        Ok(Some(control))
    })();
    pins.release(interp);
    match result? {
        Some(control) => ret(control),
        None => fail(),
    }
}

/// The storage behind a `SharedReference` receiver, or `None` for anything else.
pub(crate) fn reference_storage(interp: &Interpreter, heap: &Heap, reference: Oop) -> Option<Oop> {
    // Slice WS-K34: the runtime's own reference (runtime-protected), never a `basicNew`
    // look-alike whose STORAGE and MODE slots would name any object to write as shared cells.
    if !is_well_known(interp, heap, reference, w::SHARED_REFERENCE)
        || heap.len(reference) < sr::SLOT_COUNT
        || heap.tag(reference) != Tag::RUNTIME
    {
        return None;
    }
    rt_slot(heap, reference, sr::STORAGE).ok()
}

/// Whether the reference is read-only.
fn is_read_only(heap: &Heap, reference: Oop) -> bool {
    rt_slot(heap, reference, sr::MODE).is_ok_and(|mode| symbol_is(heap, mode, b"readOnly"))
}

/// The 0-based cell index of the 1-based corpus `index`, or `None` when out of bounds.
pub(crate) fn cell_index(heap: &Heap, storage: Oop, index: Oop) -> Option<usize> {
    let index = index.small_integer_value()?;
    let size = cells::cell_count(heap, storage)?;
    if index < 1 || index as usize > size {
        return None;
    }
    Some(index as usize - 1)
}

/// `SharedReference >> at: index`: the versioned-cell read (ADR-011 E.2), in ordinary execution
/// ([`at_in`] with `Plain`). Fails for an index out of `1..size` (the body signals
/// `SubscriptOutOfBounds`).
pub fn at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    at_in::<Plain>(interp, heap, process, call)
}

/// `sharedAt` in mode `M` (ADR-019 C.1, D.3): the checks of [`at`], then the mode's read of the
/// cell — inside an attempt (`M` = `InAttempt`, the row's `fun_in_attempt`) a read in the
/// attempt's view, whose conflict retries the attempt. Under a transaction-local grant of another
/// attempt alone the access waits instead of failing ([`access_in`]; ADR-019 F.3).
pub fn at_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    access_in::<M>(interp, heap, process, call, Access::Read, Form::Ordinary)
}

/// The checks of `at:` and `at:put:` in their order (§4.14.2; ADR-011 C.4), before any cell is
/// touched: a `SharedReference` receiver; for a write a read-write one; an index in `1..size`;
/// for a write a value admissible for repeated sharing (F-34.3-017). Answers the storage and the
/// 0-based cell index, or `None` when a check fails — the method body then signals the
/// documented exception in the same order.
fn validate(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
    op: Access,
) -> Option<(Oop, usize)> {
    let reference = call.receiver(process);
    let storage = reference_storage(interp, heap, reference)?;
    if op == Access::Write && is_read_only(heap, reference) {
        return None;
    }
    let i = cell_index(heap, storage, call.arg(process, 0))?;
    if op == Access::Write && !admissible(interp, heap, call.arg(process, 1)) {
        return None;
    }
    Some((storage, i))
}

/// Notes that the grants admit `op` on a cell of `storage`, which the access checks in a build with debug
/// assertions: no point at which this worker may stop lies between the two (ADR-018's amendment "what a
/// verdict rests on once the lock is released", point 2).
fn admitted(heap: &Heap, storage: Oop, op: Access) {
    heap.note_admitted(storage, op == Access::Write);
}

/// What an access asserts of that.
const ASK_AGAIN: &str = "an access to a shared storage by a verdict older than a point at which this worker may have stopped";

/// The mode's read of cell `i` of `storage`, which the grants admit; the mode's access over the
/// process's attempt record is built here, for this one access.
fn read_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    storage: Oop,
    i: usize,
) -> Out {
    debug_assert!(heap.is_admitted(storage, false), "{ASK_AGAIN}");
    let cell = Location::Cell { storage, index: i };
    let read = M::access(&mut process.attempt).read_shared(&interp.authority, heap, cell);
    match read {
        Ok(value) => {
            // ADR-028 K.2: the measuring build's trace recorder (never shipped).
            #[cfg(feature = "level0-trace")]
            mt_interp::level0_trace::read(interp, heap, process, storage, i, value);
            ret(value)
        }
        Err(fault) => mode_failed(interp, heap, process, fault),
    }
}

/// The write of `value` into cell `i` of `storage`, which the grants admit: the holder of an
/// ordinary exclusive grant writes its `Granted` cell in place after the mode's owned-write hook
/// (an owner-only cell for it, ADR-019 C.2; its orec stays `Granted` until the return releases
/// the versions, ADR-018 B.5), anyone else through the mode's shared write — the holder of a
/// transaction-local exclusive grant too, whose cells keep their `Unlocked` orecs (ADR-020 I.3:
/// lent storage keeps its class), so its write goes to its redo buffer until the outer commit.
/// Answers `value`.
fn write_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    storage: Oop,
    i: usize,
    value: Oop,
) -> Out {
    debug_assert!(heap.is_admitted(storage, true), "{ASK_AGAIN}");
    let cell = Location::Cell { storage, index: i };
    if cells::has_grants(heap, storage) && cells::cell_granted(heap, storage, i) {
        let logged = M::access(&mut process.attempt).write_owned(&interp.authority, heap, cell);
        if let Err(fault) = logged {
            return mode_failed(interp, heap, process, fault);
        }
        return match cells::write_granted_cell(heap, storage, i, value) {
            Ok(()) => {
                #[cfg(feature = "level0-trace")]
                mt_interp::level0_trace::write(interp, heap, process, storage, i, value);
                ret(value)
            }
            Err(_) => fail(),
        };
    }
    let written =
        M::access(&mut process.attempt).write_shared(&interp.authority, heap, cell, value);
    match written {
        Ok(()) => {
            // ADR-028 K.2: the measuring build's trace recorder (never shipped).
            #[cfg(feature = "level0-trace")]
            mt_interp::level0_trace::write(interp, heap, process, storage, i, value);
            ret(value)
        }
        Err(fault) => mode_failed(interp, heap, process, fault),
    }
}

/// How a shared primitive ends when its mode did not perform the access (ADR-019 A.5): a refusal
/// of the cell protocol fails into the method body, as before slice M5.0. Inside an attempt a
/// conflict — a read that could not be made consistent (D.3) — retries the attempt (B.6; slice
/// WS-T1.2's arm): internal conflict recovery, never the primitive's failure, so neither the
/// method body nor any handler or `ensure:` block of the discarded attempt runs.
fn mode_failed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    fault: ModeFault,
) -> Out {
    match fault {
        // ADR-020 E.1–E.3, F.6 (slice WS-F4.1): the conflict's kind decides a family member's
        // recovery and an outer attempt's exhaustion.
        ModeFault::Conflict(conflict) => Ok(PrimResult::Control(interp.retry_attempt_for(
            heap,
            process,
            RetryWait::None,
            Some(conflict),
        ))),
        ModeFault::Cell(_) | ModeFault::Access(_) => fail(),
        // §16.8.2 (`mt_interp::progress`): a transaction that conflicts keep discarding holds the
        // write back until its pause ends, before any effect; the send is issued again then.
        ModeFault::HeldBack(mark) => Ok(interp.park_held_back(process, mark)),
        // ADR-022 C.4 (slice M8.0): a speculative attempt's guard. No shared primitive has a
        // `Speculative` instantiation, so the effect gate of that mode drops the attempt before
        // one runs; reaching here is a defect, never a failure into the method body.
        ModeFault::Guard => Err(mt_interp::VmError::Layout(
            "a speculative attempt's guard reached a shared primitive (ADR-022 C.4: the attempt is dropped before the primitive runs)",
        )),
    }
}

/// The text of the `AccessSuspended` of `at:` and `at:put:` under a suspending ordinary grant.
const SUSPENDED: &str = "a borrow of the shared storage suspends this access";

/// `at:` and `at:put:` inside an attempt (ADR-019 C.1, D.3–D.4, I.1, F.3) after their
/// validation: while a grant over the storage lives, an ordinary grant that suspends the access
/// (ADR-018 B.5; §4.15.4–4.15.6, F-34.3-018: an exclusive grant admits its holder alone, and a
/// holder of a read-only sub-lease of it to read; read-only grants admit every reader and no
/// writer) signals `AccessSuspended` before any cell is touched (§4.14.2 "Suspended access"; I.1:
/// the reference's authority is present), which every `OwnershipError` handler receives
/// (F-34.3-215); another transaction's transaction-local grant alone retries the attempt, which
/// waits at its retry point for the grant's return (`RetryWait::Lease`; §4.16.6 option 3,
/// "ordinary internal conflict handling"; slice WS-A9.3; ADR-020 I.4) — never a refusal; a grant
/// of the attempt's own transaction alone signals `OwnershipError` (ADR-020 I.1, §20.13: within
/// the transaction the accepted plan rules). Otherwise the attempt's read or write — a holder's
/// of a transaction-local exclusive grant through TL2 (I.3). The verdict goes into the attempt's
/// witness when it is a closed child's (ADR-020 D.3: "every `SharedStorage` verdict"). A
/// candidate whose verdict a preceding position's grant decides waits for its turn instead,
/// recording nothing, and the access is issued again after its promotion (ADR-020 J.3; slice
/// WS-F4.2: `Interpreter::park_for_turn`). One load of `STATE` while nothing is lent, and of the
/// cell's orec while only other parts of the storage are (§4.14.1).
fn ordinary_in_attempt<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    (storage, i): (Oop, usize),
    op: Access,
) -> Out {
    if cells::cell_is_lent(heap, storage, i) {
        let cell = SharedCell::of(heap, storage, i);
        let (decided, subject, position, ground) = {
            let tables = interp.authority.read();
            let decided = tables.shared_verdict(&process.authority, cell, op);
            (
                decided,
                verdict_subject(heap, cell),
                tables.cell_returned_since(&process.authority, cell, op),
                ground_of_suspension(interp, &tables, heap, (storage, op), decided.verdict),
            )
        };
        if mt_interp::local_grants::process_awaits_turn(process, decided.decider) {
            return Ok(interp.park_for_turn(process));
        }
        record_shared_verdict(process, subject, op, decided);
        match decided.verdict {
            SharedVerdict::Admitted => {
                if let Some(out) = take_cells_back::<M>(interp, heap, process, position) {
                    return out;
                }
            }
            SharedVerdict::Suspended => {
                if let Some(retry) = interp.place_refusal(heap, process, &ground) {
                    return Ok(retry);
                }
                return signal_well_known(
                    interp,
                    heap,
                    process,
                    call,
                    w::ACCESS_SUSPENDED,
                    SUSPENDED,
                );
            }
            SharedVerdict::Coordinate(lease) => {
                let retry = interp.retry_attempt(heap, process, RetryWait::Lease { lease });
                return Ok(PrimResult::Control(retry));
            }
            SharedVerdict::Family(_) => {
                return signal_well_known(interp, heap, process, call, w::OWNERSHIP_ERROR, FAMILY);
            }
        }
    }
    admitted(heap, storage, op);
    perform::<M>(interp, heap, process, call, (storage, i), op)
}

/// What the suspension of an attempt's `op` on `storage` rests on (§4.14.2;
/// `mt_authority::Ground`), taken under the lock of the verdict; empty for every other verdict.
fn ground_of_suspension(
    interp: &Interpreter,
    tables: &mt_authority::AuthorityTables,
    heap: &Heap,
    (storage, op): (Oop, Access),
    verdict: SharedVerdict,
) -> mt_authority::Ground {
    match verdict {
        SharedVerdict::Suspended => {
            tables.ground_of_cells(interp.authority.stripes(), heap, storage, op)
        }
        _ => mt_authority::Ground::default(),
    }
}

/// The attempt's access under a grant over cells that came back from what was lent on over them at
/// clock position `position`, 0 for every other access (§3.4.1; ADR-018's amendment on sub-leases
/// of a storage): under a view that contains the return, else the attempt retries. `None` to go
/// on.
fn take_cells_back<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    position: u64,
) -> Option<Out> {
    if position == 0 {
        return None;
    }
    let taken = M::access(&mut process.attempt).takes_cells_back(&interp.authority, heap, position);
    match taken {
        Ok(()) => None,
        Err(conflict) => Some(mode_failed(
            interp,
            heap,
            process,
            ModeFault::Conflict(conflict),
        )),
    }
}

/// The text of the `OwnershipError` of an access a grant of the accessor's own transaction
/// excludes (ADR-020 I.1).
const FAMILY: &str = "a transaction-local grant of the same transaction excludes this access: within a transaction the accepted plan rules (§20.13)";

/// What a verdict on `cell` is about. While a part of the storage is lent one slot's verdict says
/// nothing of another's, so it is the slot; else one entry stands for all of them. Asked under the lock
/// under which the verdict is made: the return of the last part clears the mark under it, and a verdict on
/// one slot would pass for one on the whole storage.
fn verdict_subject(heap: &Heap, cell: SharedCell) -> mt_authority::tm::VerdictSubject {
    use mt_authority::tm::VerdictSubject;
    match cells::has_parts_lent(heap, cell.storage) {
        true => VerdictSubject::Slots {
            object: cell.storage,
            first: cell.slot,
            len: 1,
        },
        false => VerdictSubject::Storage(cell.storage),
    }
}

/// Records a `SharedStorage` verdict in the witness of the attempt `process` runs, when it is a
/// closed child's (ADR-020 D.3; `mt_interp::local_grants::record_verdict`): what it is about
/// ([`verdict_subject`]), the operation, the verdict and its decider. The access goes by the verdict
/// itself and never by the entry.
fn record_shared_verdict(
    process: &mut Process,
    subject: mt_authority::tm::VerdictSubject,
    op: Access,
    decided: mt_authority::tm::Decided<SharedVerdict>,
) {
    use mt_authority::tm::{VerdictEntry, VerdictOp, VerdictOutcome};
    if process.attempt.is_none() {
        return;
    }
    let verdict = match decided.verdict {
        SharedVerdict::Admitted => VerdictOutcome::Admitted,
        SharedVerdict::Suspended => VerdictOutcome::Fault(mt_authority::AccessFault::Suspended),
        SharedVerdict::Coordinate(lease) => {
            VerdictOutcome::Fault(mt_authority::AccessFault::Coordinate(lease))
        }
        SharedVerdict::Family(_) => VerdictOutcome::Fault(mt_authority::AccessFault::Ownership),
    };
    mt_interp::local_grants::record_verdict_of(
        process,
        VerdictEntry {
            subject,
            op: match op {
                Access::Read => VerdictOp::Read,
                Access::Write => VerdictOp::Write,
            },
            verdict,
            decider: decided.decider,
        },
    );
}

/// The access an admitted `at:` or `at:put:` performs when it never queued: the mode's read, or
/// the runtime-internal checkpoint `#sharedWriteBeforeAcceptance` and the mode's write.
fn perform<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    (storage, i): (Oop, usize),
    op: Access,
) -> Out {
    match op {
        Access::Read => read_in::<M>(interp, heap, process, storage, i),
        Access::Write => write_checked::<M>(interp, heap, process, call, storage, i),
    }
}

/// `SharedReference >> at: index put: value` (ADR-011 C.4, E.2; F-34.3-017): a read-only
/// reference fails before anything is inspected (`OwnershipError`), then the bounds
/// (`SubscriptOutOfBounds`), then the value is validated for repeated sharing
/// (`BoundaryViolation`); then the runtime-internal checkpoint `#sharedWriteBeforeAcceptance`
/// (ADR-011 A.1) and only then is the cell written. Answers `value`. In ordinary execution:
/// [`at_put_in`] with `Plain`.
pub fn at_put(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    at_put_in::<Plain>(interp, heap, process, call)
}

/// `sharedAtPut` in mode `M` (ADR-019 C.1, C.2, D.4): the checks and the checkpoint of
/// [`at_put`], then the write — the holder of an exclusive grant writes its `Granted` cell in
/// place after the mode's owned-write hook (an owner-only cell for it, C.2, which an attempt
/// undo-logs), anyone else through the mode's shared write, which an attempt (`M` =
/// `InAttempt`, the row's `fun_in_attempt`) buffers for its commit.
pub fn at_put_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    access_in::<M>(interp, heap, process, call, Access::Write, Form::Ordinary)
}

/// The tail of `at:put:` once the grants admit the write: the runtime-internal checkpoint
/// `#sharedWriteBeforeAcceptance` (ADR-011 A.1; a hold leaves the cell unwritten and the
/// re-executed send re-validates everything), then the write of the call's value.
fn write_checked<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    storage: Oop,
    i: usize,
) -> Out {
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "sharedWriteBeforeAcceptance", true)
    {
        return out;
    }
    let value = call.arg(process, 1);
    write_in::<M>(interp, heap, process, storage, i, value)
}

/// The checkpoint a waiting access arrives at once it is queued, before it parks (ADR-019 P).
const AWAIT_PARKED: &str = "awaitParked";

/// The checkpoint a waiting access arrives at once it has revalidated, before its
/// linearization (ADR-019 P).
const AWAIT_BEFORE_ACCESS: &str = "awaitBeforeAccess";

/// `SharedReference >> awaitAt: index` (`sharedAwaitAt`, ADR-019 I.2; §4.14.2): the waiting form
/// of `at:` in ordinary execution ([`await_at_in`] with `Plain`).
pub fn await_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    await_at_in::<Plain>(interp, heap, process, call)
}

/// `sharedAwaitAt` in mode `M` ([`await_in`] of a read): inside an attempt (`M` = `InAttempt`,
/// the row's `fun_in_attempt`, slice WS-A9.2b) the in-attempt form of I.3.
pub fn await_at_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    await_in::<M>(interp, heap, process, call, Access::Read)
}

/// `SharedReference >> awaitAt: index put: value` (`sharedAwaitAtPut`, ADR-019 I.2; §4.14.2): the
/// waiting form of `at:put:`, validated as it is ([`await_at_put_in`] with `Plain`).
pub fn await_at_put(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    await_at_put_in::<Plain>(interp, heap, process, call)
}

/// `sharedAwaitAtPut` in mode `M` ([`await_in`] of a write): inside an attempt (`M` =
/// `InAttempt`, the row's `fun_in_attempt`, slice WS-A9.2b) the in-attempt form of I.3.
pub fn await_at_put_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    await_in::<M>(interp, heap, process, call, Access::Write)
}

/// What a queued or queueing access does once the grants are known, decided under the tables'
/// write lock (ADR-019 I.2, F.3).
enum Decision {
    /// No grant suspends it and it never queued: performed as the ordinary form performs it.
    Perform,
    /// Queued, admitted and the first such access to its slot: it performs — its linearization
    /// point — and passes the turn on.
    PerformQueued,
    /// A suspending grant is the waiter's or a structured ancestor's: `AccessSuspended` at once.
    AtOnce,
    /// `at:` or `at:put:` under a suspending ordinary grant: `AccessSuspended` (I.1), an
    /// independent reason even after a wait for a transaction-local grant ("Revalidation after
    /// suspension").
    Suspended,
    /// Only a grant of the accessor's own transaction excludes it: `OwnershipError` (ADR-020
    /// I.1).
    Family,
    /// Queued now under this ticket: it parks.
    Enqueued(AccessWaitIdx, u64),
    /// Not queued: the room for its ticket is denied (`ResourceExhausted`), before any effect.
    NoRoom,
    /// Already queued and suspended, or behind another access to the same slot: it parks again.
    Wait(AccessWaitIdx, u64),
    /// It would queue inside a chain of broader Level 0 (ADR-028 I.1 row 4): a barrier, the chain
    /// resolved and the send issued again before anything is queued.
    Barrier,
}

/// Which protocol an access to the cells follows (§4.14.2; ADR-019 I.1–I.2, F.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// `at:` and `at:put:`: under a suspending ordinary grant `AccessSuspended` (I.1); under the
    /// transaction-local grants of other attempts alone the transparent wait of §4.16.6, in the
    /// storage's queue (F.3).
    Ordinary,
    /// `awaitAt:` and `awaitAt:put:`: the wait in the queue under any suspending grant (I.2),
    /// `AccessSuspended` at once under the at-once rule.
    Waiting,
}

/// The waiting forms in mode `M` (ADR-019 I.2; §4.14.2; the module documentation): validation as
/// for `at:` and `at:put:`; then the grants under the lock a return takes to wake — performed at
/// once when none suspends the access, `AccessSuspended` at once under the at-once rule, queued
/// and parked otherwise —; a re-executed queued access revalidates everything, waits again or
/// performs, and every exit but a park pops its frame first, which passes the turn on; one that
/// finds itself suspended again passes it on before it parks. Inside an attempt the in-attempt form
/// instead ([`await_in_attempt`], I.3), which never queues.
pub fn await_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    op: Access,
) -> Out {
    access_in::<M>(interp, heap, process, call, op, Form::Waiting)
}

/// `at:`, `at:put:` and the waiting forms in mode `M` (§4.14.2; ADR-019 I.1–I.3, F.3; the module
/// documentation), after their validation: an access that never queued and meets no grant is
/// performed at once, as since M2; otherwise the grants decide under the tables' write lock, the
/// lock a return takes to wake. The ordinary form signals `AccessSuspended` under a suspending
/// ordinary grant and the waiting form queues (I.2); under the transaction-local grants of other
/// attempts alone either queues as a **local** ticket (F.3: §4.16.6's transparent wait, the
/// storage pending external while it waits, its `PENDING_EXTERNAL` bit set in the same step).
/// A re-executed queued access revalidates everything — an independent reason refuses it as it
/// would have before it waited — and waits again or performs, and every exit but a park pops its
/// frame first, which passes the turn of its slot on. It performs once the grants admit it, unless
/// an earlier access to the same slot that they admit too has not proceeded yet: an earlier one
/// that a grant still suspends holds it up no longer than that grant does itself, and one to
/// another slot never does (§4.14.2; `AuthorityTables::waits_its_turn`). Inside an attempt the
/// forms follow the transaction's rules ([`ordinary_in_attempt`], [`await_in_attempt`]) and never
/// queue.
fn access_in<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    op: Access,
    form: Form,
) -> Out {
    let queued = queued_access(process, call);
    let Some((storage, i)) = validate(interp, heap, process, call, op) else {
        leave_queue(process, queued);
        return fail();
    };
    if process.txn.is_some() {
        // ADR-019 I.3: an attempt neither queues nor parks; a send re-issued from a queue never
        // reaches here inside one, so there is nothing to leave but for robustness.
        leave_queue(process, queued);
        return match form {
            Form::Ordinary => {
                ordinary_in_attempt::<M>(interp, heap, process, call, (storage, i), op)
            }
            Form::Waiting => await_in_attempt::<M>(interp, heap, process, call, (storage, i), op),
        };
    }
    // Nothing queued and the cell not lent: the access performs at once, as it always has (one load
    // of `STATE`, and of the cell's orec while other parts of the storage are lent).
    if queued.is_none() && !cells::cell_is_lent(heap, storage, i) {
        admitted(heap, storage, op);
        return perform::<M>(interp, heap, process, call, (storage, i), op);
    }
    // A re-executed access whose last arrival at #awaitParked held re-arrives there first: only
    // the hold's release, never a wake meant for the queue, lets it go on (ADR-019 P).
    let mut parked = false;
    if let Some((queue, ticket)) = queued
        && interp
            .authority
            .read()
            .access_queues()
            .ticket(queue, ticket)
            .is_some_and(|t| t.held)
    {
        if let Some(out) = arrive(interp, heap, process, call, AWAIT_PARKED, false) {
            return out;
        }
        interp
            .authority
            .write()
            .set_access_held(queue, ticket, false);
        parked = true;
    }
    // The at-once rule compares the suspending grants with the waiter's structured ancestry,
    // asked of the ledger before the tables' lock is taken (the two locks never nest). Grants
    // over the storage are installed in a world stop, so none appears while this runs.
    let ancestry = if form == Form::Waiting && cells::cell_is_lent(heap, storage, i) {
        interp.ledger.structured_ancestry(Pid(process.pid))
    } else {
        Vec::new()
    };
    let scheduled = is_scheduled(interp, process);
    let pid = Pid(process.pid);
    let cell = SharedCell::of(heap, storage, i);
    let chained = process.level0_chain_open();
    let (decision, released, turn) = {
        let mut tables = interp.authority.write();
        let verdict = tables.shared_verdict(&process.authority, cell, op).verdict;
        let decision = match verdict {
            SharedVerdict::Admitted => match queued {
                None => Decision::Perform,
                Some((queue, ticket)) if tables.waits_its_turn(queue, ticket) => {
                    Decision::Wait(queue, ticket)
                }
                Some(_) => Decision::PerformQueued,
            },
            SharedVerdict::Suspended => match form {
                Form::Ordinary => Decision::Suspended,
                Form::Waiting
                    if tables.suspended_by_ancestry(&process.authority, cell, op, &ancestry) =>
                {
                    Decision::AtOnce
                }
                // A process its host steps outside the scheduler cannot wait.
                Form::Waiting if !scheduled => Decision::AtOnce,
                Form::Waiting if chained => Decision::Barrier,
                Form::Waiting => queue_or_wait(&mut tables, queued, cell, pid, op, false),
            },
            // ADR-019 F.3 (§4.16.6): only another attempt's transaction-local grant excludes the
            // access, which is otherwise authorized — never a refusal: it waits in the queue as a
            // local ticket. A process its host steps outside the scheduler cannot wait.
            SharedVerdict::Coordinate(_) if !scheduled => match form {
                Form::Ordinary => Decision::Suspended,
                Form::Waiting => Decision::AtOnce,
            },
            SharedVerdict::Coordinate(_) if chained => Decision::Barrier,
            SharedVerdict::Coordinate(_) => queue_or_wait(&mut tables, queued, cell, pid, op, true),
            // ADR-020 I.1: a grant of the accessor's own transaction (a holder outside its
            // attempt, which no ordinary execution is): `OwnershipError`, never a wait.
            SharedVerdict::Family(_) => Decision::Family,
        };
        // An access that was woken for its turn and waits on, for a grant accepted meanwhile,
        // records what it waits for now — under an ordinary grant it no longer holds back a
        // transaction-local one (ADR-020 I.5) — and passes the turn of its slot on: the wait of a
        // later one may have ended. Found under the lock of its own look, so that no return falls
        // between.
        let (released, turn) = match decision {
            Decision::Wait(queue, ticket) if verdict != SharedVerdict::Admitted => {
                let local = matches!(verdict, SharedVerdict::Coordinate(_));
                let released = tables.set_access_local(queue, ticket, local);
                (released, tables.next_access_to_wake(cell))
            }
            _ => (None, None),
        };
        // The storage's `PENDING_EXTERNAL` bit follows its local tickets in the same step (F.3).
        if tables.access_queues().pending_external(storage) {
            mark_pending_external(heap.shared(), storage, true);
        } else if released.as_ref().is_some_and(|r| r.cleared.is_some()) {
            mark_pending_external(heap.shared(), storage, false);
        }
        (decision, released, turn)
    };
    if matches!(decision, Decision::Perform | Decision::PerformQueued) {
        admitted(heap, storage, op);
    }
    if let Some(next) = turn {
        interp.sched.wake(next.pid);
    }
    if let Some(mut released) = released {
        interp.sched.wake_all(&mut released.waiters);
    }
    match decision {
        Decision::Perform => perform::<M>(interp, heap, process, call, (storage, i), op),
        Decision::Suspended => {
            leave_queue(process, queued);
            signal_well_known(interp, heap, process, call, w::ACCESS_SUSPENDED, SUSPENDED)
        }
        Decision::Family => {
            leave_queue(process, queued);
            signal_well_known(interp, heap, process, call, w::OWNERSHIP_ERROR, FAMILY)
        }
        Decision::PerformQueued => {
            if let Some(out) = arrive(interp, heap, process, call, AWAIT_BEFORE_ACCESS, true) {
                return out;
            }
            let out = match op {
                Access::Read => read_in::<M>(interp, heap, process, storage, i),
                Access::Write => {
                    let value = call.arg(process, 1);
                    write_in::<M>(interp, heap, process, storage, i, value)
                }
            };
            // A write that a transaction's pause holds back keeps its turn (§16.8.2).
            if let Ok(PrimResult::Park(_)) = out {
                return out;
            }
            // After the access, its linearization point: the frame leaves, the turn passes on.
            leave_queue(process, queued);
            out
        }
        Decision::AtOnce => {
            leave_queue(process, queued);
            signal_well_known(
                interp,
                heap,
                process,
                call,
                w::ACCESS_SUSPENDED,
                "the waiting execution or a structured ancestor holds the grant that suspends this access, which cannot return before it settles (§4.14.2)",
            )
        }
        Decision::NoRoom => signal_well_known(
            interp,
            heap,
            process,
            call,
            w::RESOURCE_EXHAUSTED,
            "the wait for this access to a shared storage could not be recorded",
        ),
        Decision::Enqueued(queue, ticket) => {
            SessionQueues::install(interp, heap, process);
            process.push_native(
                NativeKind::AccessWait { queue, ticket },
                Marker::RuntimeCleanup,
                call.arity,
            );
            park(interp, heap, process, call, queue, ticket)
        }
        Decision::Barrier => Ok(PrimResult::Control(interp.retry_attempt(
            heap,
            process,
            RetryWait::None,
        ))),
        Decision::Wait(queue, _) if parked => Ok(PrimResult::Park(WaitReason::Access(queue))),
        Decision::Wait(queue, ticket) => park(interp, heap, process, call, queue, ticket),
    }
}

/// Queues the access of `pid` to `cell`, or keeps it waiting if it is queued
/// already. A new ticket is `local` when the access waits for a transaction-local grant (ADR-019
/// F.3). The caller holds the tables' write lock.
fn queue_or_wait(
    tables: &mut AuthorityTables,
    queued: Option<(AccessWaitIdx, u64)>,
    cell: SharedCell,
    pid: Pid,
    op: Access,
    local: bool,
) -> Decision {
    match queued {
        Some((queue, ticket)) => Decision::Wait(queue, ticket),
        None => match tables.enqueue_access(cell, pid, op, local) {
            Some((queue, ticket)) => Decision::Enqueued(queue, ticket),
            None => Decision::NoRoom,
        },
    }
}

/// The waiting forms inside an attempt (ADR-019 I.3; §4.14.2: "Inside a transaction, a waiting
/// access follows the transaction's coordination and recovery rules"; §16.5, §16.6), after the
/// validation of `at:` and `at:put:`: when no grant suspends the access it is performed as the
/// attempt's `at:` and `at:put:` perform it — a read in the attempt's view and a write buffered
/// for its commit (TL2), the holder's `Granted` cell in place under the undo log, the write after
/// `#sharedWriteBeforeAcceptance` —; when the waiter or one of its structured ancestors holds a
/// suspending grant (the at-once rule), or its host steps it outside the scheduler, the access
/// signals `AccessSuspended` inside the attempt, as `at:` and `at:put:` do there; otherwise the
/// attempt retries (B.6) with `RetryWait::Grants`: rolled back, it waits at its retry point
/// ([`retry_wait`]) for the grants to return and re-executes from its start. An attempt never
/// waits holding tentative state, nor for an ordinary grant's return, an application event
/// (§16.6) — and never takes a ticket of the storage's queue, so a retried attempt, which may not
/// repeat this access at all, strands no queue. The grants are only read here: the decision to
/// wait is the retry point's, taken again under the write lock. Transaction-local grants follow
/// the verdicts of ADR-020 I.1 and I.4: another transaction's alone retries the attempt, which
/// waits for that grant's return (`RetryWait::Lease`) registered with its age in the grant's
/// pending count (I.5); one of the attempt's own transaction alone is `OwnershipError`. The
/// verdict goes into the attempt's witness when it is a closed child's (D.3).
fn await_in_attempt<M: transactions::Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    (storage, i): (Oop, usize),
    op: Access,
) -> Out {
    if cells::cell_is_lent(heap, storage, i) {
        let cell = SharedCell::of(heap, storage, i);
        // The ancestry first: the ledger's lock and the tables' never nest.
        let ancestry = interp.ledger.structured_ancestry(Pid(process.pid));
        let scheduled = is_scheduled(interp, process);
        let (decided, subject, at_once, position, ground) = {
            let tables = interp.authority.read();
            let decided = tables.shared_verdict(&process.authority, cell, op);
            let at_once = decided.verdict == SharedVerdict::Suspended
                && (!scheduled
                    || tables.suspended_by_ancestry(&process.authority, cell, op, &ancestry));
            let position = tables.cell_returned_since(&process.authority, cell, op);
            let ground =
                ground_of_suspension(interp, &tables, heap, (storage, op), decided.verdict);
            let subject = verdict_subject(heap, cell);
            (decided, subject, at_once, position, ground)
        };
        // ADR-020 J.3 (slice WS-F4.2): a candidate's verdict decided by a preceding position.
        if mt_interp::local_grants::process_awaits_turn(process, decided.decider) {
            return Ok(interp.park_for_turn(process));
        }
        record_shared_verdict(process, subject, op, decided);
        let suspended = match decided.verdict {
            SharedVerdict::Admitted => None,
            SharedVerdict::Coordinate(lease) => {
                let retry = interp.retry_attempt(heap, process, RetryWait::Lease { lease });
                return Ok(PrimResult::Control(retry));
            }
            SharedVerdict::Family(_) => {
                return signal_well_known(interp, heap, process, call, w::OWNERSHIP_ERROR, FAMILY);
            }
            SharedVerdict::Suspended => Some(at_once),
        };
        match suspended {
            None => {
                if let Some(out) = take_cells_back::<M>(interp, heap, process, position) {
                    return out;
                }
            }
            Some(true) => {
                if let Some(retry) = interp.place_refusal(heap, process, &ground) {
                    return Ok(retry);
                }
                return signal_well_known(
                    interp,
                    heap,
                    process,
                    call,
                    w::ACCESS_SUSPENDED,
                    "the waiting execution or a structured ancestor holds the grant that suspends this access, which cannot return before it settles (§4.14.2)",
                );
            }
            Some(false) => {
                let slot = cell.slot;
                let wait = RetryWait::Grants { storage, slot, op };
                return Ok(PrimResult::Control(
                    interp.retry_attempt(heap, process, wait),
                ));
            }
        }
    }
    admitted(heap, storage, op);
    match op {
        Access::Read => read_in::<M>(interp, heap, process, storage, i),
        Access::Write => write_checked::<M>(interp, heap, process, call, storage, i),
    }
}

/// The wait of a transaction at its retry point for the grants that suspended its waiting
/// access (ADR-019 I.3, B.6 step 3; `mt_interp::transactions::RetryWaitHook`, which
/// [`crate::install`] installs): the boundary frame calls it after the backoff, outside any
/// attempt, each time it is stepped in its `Retry` phase, until it answers `None`.
///
/// Under the tables' write lock — the lock under which a return removes a grant and takes the
/// storage's retry waiters (`Interpreter::return_lease`) — it checks the live grants: while an
/// ordinary one suspends `op` and the at-once rule does not hold, the process is registered among
/// the storage's retry waiters (`AuthorityTables::register_retry_wait`: with its slot and no
/// ticket, once however often it is woken) and `Some(WaitReason::Access(queue))` parks it, a
/// managed wait and a cancellation point, wait kind `#access`; a return then finds the
/// registration and wakes it — or the scheduler remembers the wake for the park, should the
/// return come between the check and the park — and no wake is lost. Otherwise any registration
/// left goes and `None` begins the next attempt, which re-executes the block from its start: its
/// waiting access, if it repeats it, performs, or signals `AccessSuspended` at once should a
/// structured ancestor's grant suspend it by then. A cancellation request wakes the parked
/// process too; the retry point delivers it before it asks again, and the boundary frame's drop
/// hook leaves the registration (`SessionQueues`), so none survives the wait.
pub fn retry_wait(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    storage: Oop,
    slot: u32,
    op: Access,
) -> Result<Option<WaitReason>, mt_interp::VmError> {
    let pid = Pid(process.pid);
    // Grants over the storage are installed in a world stop, so none appears while this runs;
    // the ancestry is asked of the ledger before the tables' lock is taken (they never nest).
    let cell = SharedCell::of(heap, storage, slot as usize);
    let granted = cells::cell_is_lent(heap, storage, slot as usize);
    let ancestry = if granted {
        interp.ledger.structured_ancestry(pid)
    } else {
        Vec::new()
    };
    if granted {
        SessionQueues::install(interp, heap, process);
    }
    let mut tables = interp.authority.write();
    // A transaction-local grant alone does not hold it here: the next attempt meets it and waits
    // for it registered in the storage's pending count (`RetryWait::Lease`; ADR-020 I.5).
    let waits = granted
        && tables.shared_verdict(&process.authority, cell, op).verdict == SharedVerdict::Suspended
        && !tables.suspended_by_ancestry(&process.authority, cell, op, &ancestry);
    if waits {
        let queue = tables.register_retry_wait(cell, pid, op);
        return Ok(Some(WaitReason::Access(queue)));
    }
    tables.leave_retry_wait(storage, pid);
    Ok(None)
}

/// The queued access a re-executed waiting access finds beneath the send it re-issued
/// (ADR-019 I.2): the `AccessWait` frame on top, pushed over this very receiver and arguments.
fn queued_access(process: &Process, call: &PrimCall) -> Option<(AccessWaitIdx, u64)> {
    let frame = process.frames.last()?;
    match frame.kind {
        FrameKind::Native(NativeKind::AccessWait { queue, ticket })
            if frame.base as usize == call.base =>
        {
            Some((queue, ticket))
        }
        _ => None,
    }
}

/// Ends a queued access (ADR-019 I.2, "the baton passes on every exit"): pops its frame, whose
/// drop hook removes the ticket and wakes the access whose turn it is then. Nothing for an access
/// that never queued. The receiver and arguments stay where the frame found them.
fn leave_queue(process: &mut Process, queued: Option<(AccessWaitIdx, u64)>) {
    if queued.is_some() {
        process.pop_frame();
    }
}

/// Arrives at `#awaitParked` and parks on the queue (ADR-019 I.2, P) — or, when the arrival
/// holds, on the checkpoint, the ticket marked so that the re-executed access re-arrives there
/// first. The access's frame stays beneath the `Resend` frame either park puts above it.
fn park(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    queue: AccessWaitIdx,
    ticket: u64,
) -> Out {
    match arrive(interp, heap, process, call, AWAIT_PARKED, false) {
        None => Ok(PrimResult::Park(WaitReason::Access(queue))),
        Some(Ok(PrimResult::Park(reason))) => {
            interp
                .authority
                .write()
                .set_access_held(queue, ticket, true);
            Ok(PrimResult::Park(reason))
        }
        Some(other) => other,
    }
}

/// Arrives at a queued access's runtime-internal checkpoint `name` (ADR-019 P; ADR-011 A.1):
/// `None` to go on; for a hold the park, the access's frame kept beneath the `Resend` frame the
/// send pushes, so the re-executed access finds itself queued; for a script's error the signal,
/// the access ended — its frame left first, passing the turn on. The frame is set aside while the
/// scheduler decides, so a signal's frames never sit above it.
fn arrive(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    name: &str,
    honour_yield: bool,
) -> Option<Out> {
    let aside: Option<Frame> = queued_access(process, call).and_then(|_| process.frames.pop());
    let out = interp.runtime_checkpoint(heap, process, call, name, honour_yield);
    match (&out, aside) {
        (None | Some(Ok(PrimResult::Park(_))), Some(frame)) => process.frames.push(frame),
        (Some(_), Some(frame)) => process.run_drop_hook(&frame),
        (_, None) => {}
    }
    out
}

/// A fresh `SharedReference` over `storage` with `mode` (`"readWrite"` or `"readOnly"`).
fn new_reference(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    storage: Oop,
    mode: &str,
) -> Result<Option<Oop>, mt_interp::VmError> {
    let Some(class) = interp.well_known_class(w::SHARED_REFERENCE) else {
        return Ok(None);
    };
    let pins = Pins::open(interp);
    let result = (|| {
        let storage = pins.hold(interp, storage);
        let mode = sym(interp, heap, process, mode)?;
        let mode = pins.hold(interp, mode);
        let reference = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(class, sr::SLOT_COUNT).with_tag(Tag::RUNTIME),
        )?;
        rt_set_slot(heap, reference, sr::STORAGE, pins.get(interp, storage))?;
        rt_set_slot(heap, reference, sr::MODE, pins.get(interp, mode))?;
        Ok(Some(reference))
    })();
    pins.release(interp);
    result
}

/// `SharedReference >> readOnly`: a read-only reference to the same storage; not reversible
/// (§4.14.3).
pub fn read_only(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(storage) = reference_storage(interp, heap, call.receiver(process)) else {
        return fail();
    };
    match new_reference(interp, heap, process, storage, "readOnly")? {
        Some(reference) => ret(reference),
        None => fail(),
    }
}

/// `SharedReference >> size`: the cell count.
pub fn size(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(storage) = reference_storage(interp, heap, call.receiver(process)) else {
        return fail();
    };
    ret(small(rt_int(heap, storage, so::SIZE)?))
}

/// `SharedReference >> mode`: `#readWrite` or `#readOnly`.
pub fn mode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let reference = call.receiver(process);
    if reference_storage(interp, heap, reference).is_none() {
        return fail();
    }
    ret(rt_slot(heap, reference, sr::MODE)?)
}

/// `SharedStorageControl >> readWrite` and `readOnly` (dispatching on the selector): the
/// references, for the storage's manager only (§4.14.4; the body signals `OwnershipError`).
pub fn control_reference(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(control) = interp.storage_control(heap, call.receiver(process)) else {
        return fail();
    };
    if !control.managed_by(&process.authority) {
        return fail();
    }
    let selector = call.selector(interp);
    let mode = if symbol_is(heap, selector, b"readOnly") {
        "readOnly"
    } else if symbol_is(heap, selector, b"readWrite") {
        "readWrite"
    } else {
        return fail();
    };
    match new_reference(interp, heap, process, control.storage, mode)? {
        Some(reference) => ret(reference),
        None => fail(),
    }
}
