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
//! writing its `Granted` cell in place after the mode's owned-write hook. An attempt's
//! instantiation, registered as the rows' `fun_in_attempt`, is WS-T1.2's with WS-T2.1's TL2.
//! The waiting forms `awaitAt:` and `awaitAt:put:` (`sharedAwaitAt`, `sharedAwaitAtPut`; ADR-019
//! I.2–I.3) are registered failing into their method bodies until WS-A9.2.

use mt_authority::boundary::{self, Mode, Recipient};
use mt_authority::shared as cells;
use mt_authority::tm::Location;
use mt_authority::{AccessMode, ModeFault, Plain};
use mt_core::layout::{
    shared_reference as sr, shared_storage_control as sc, shared_storage_object as so,
    well_known_classes as w,
};
use mt_core::{AllocationClass, FaultOperation, InjectionPoint, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall};
use mt_process::Process;

use crate::support::{
    Out, Pins, fail, is_well_known, ret, rt_int, rt_set_slot, rt_slot, signal_well_known, small,
    sym, symbol_is,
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
        cells::initialise(
            heap,
            storage,
            size,
            initial,
            small(mt_core::Pid(process.pid).as_small()),
        );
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
        rt_set_slot(heap, control, sc::STORAGE, pins.get(interp, storage))?;
        rt_set_slot(
            heap,
            control,
            sc::PRINCIPAL,
            small(mt_core::Pid(process.pid).as_small()),
        )?;
        Ok(Some(control))
    })();
    pins.release(interp);
    match result? {
        Some(control) => ret(control),
        None => fail(),
    }
}

/// The storage behind a `SharedReference` receiver, or `None` for anything else.
fn reference_storage(interp: &Interpreter, heap: &Heap, reference: Oop) -> Option<Oop> {
    if !is_well_known(interp, heap, reference, w::SHARED_REFERENCE)
        || heap.len(reference) < sr::SLOT_COUNT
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
fn cell_index(heap: &Heap, storage: Oop, index: Oop) -> Option<usize> {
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
    at_in(&mut Plain, interp, heap, process, call)
}

/// `sharedAt` in `mode` (ADR-019 C.1, D.3): the checks of [`at`], then the mode's read of the
/// cell.
pub fn at_in<M: AccessMode>(
    mode: &mut M,
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(storage) = reference_storage(interp, heap, call.receiver(process)) else {
        return fail();
    };
    let Some(i) = cell_index(heap, storage, call.arg(process, 0)) else {
        return fail();
    };
    if let Some(refused) = suspended(interp, heap, process, call, storage, Access::Read) {
        return refused;
    }
    let cell = Location::Cell { storage, index: i };
    match mode.read_shared(&interp.authority, heap, cell) {
        Ok(value) => ret(value),
        Err(fault) => mode_failed(fault),
    }
}

/// How a shared primitive ends when its mode did not perform the access (ADR-019 A.5): a refusal
/// of the cell protocol fails into the method body, as before slice M5.0. `Plain` answers
/// nothing else; an attempt's suspended access and its conflict are WS-T1.2's and WS-A9.2's.
fn mode_failed(fault: ModeFault) -> Out {
    match fault {
        ModeFault::Cell(_) | ModeFault::Access(_) | ModeFault::Conflict(_) => fail(),
    }
}

/// A grant over the storage suspends the access (ADR-018 B.5; §4.15.4–4.15.6, F-34.3-018): an
/// exclusive grant admits its holder alone (and a holder of a read-only sub-lease of it to
/// read), read-only grants admit every reader and no writer. `AccessSuspended` before any cell
/// is touched (§4.14.2 "Suspended access"; ADR-019 I.1: the reference's authority is present, a
/// live ordinary grant suspends it), which every `OwnershipError` handler receives
/// (F-34.3-215); `None` when the access proceeds. One load of `STATE` while nothing is lent.
fn suspended(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    storage: Oop,
    op: Access,
) -> Option<Out> {
    if !cells::has_grants(heap, storage) {
        return None;
    }
    let access = interp
        .authority
        .read()
        .shared_access(&process.authority, storage, op);
    match access {
        Ok(()) => None,
        Err(_) => Some(signal_well_known(
            interp,
            heap,
            process,
            call,
            w::ACCESS_SUSPENDED,
            "a borrow of the shared storage suspends this access",
        )),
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
    at_put_in(&mut Plain, interp, heap, process, call)
}

/// `sharedAtPut` in `mode` (ADR-019 C.1, C.2, D.4): the checks and the checkpoint of [`at_put`],
/// then the write — the holder of an exclusive grant writes its `Granted` cell in place after the
/// mode's owned-write hook (an owner-only cell for it, C.2), anyone else through the mode's
/// shared write.
pub fn at_put_in<M: AccessMode>(
    mode: &mut M,
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let reference = call.receiver(process);
    let Some(storage) = reference_storage(interp, heap, reference) else {
        return fail();
    };
    if is_read_only(heap, reference) {
        return fail();
    }
    let Some(i) = cell_index(heap, storage, call.arg(process, 0)) else {
        return fail();
    };
    let value = call.arg(process, 1);
    if !admissible(interp, heap, value) {
        return fail();
    }
    if let Some(refused) = suspended(interp, heap, process, call, storage, Access::Write) {
        return refused;
    }
    // The runtime-internal checkpoint before the write (ADR-011 A.1): a hold leaves the cell
    // unwritten and the re-executed send re-validates everything above.
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "sharedWriteBeforeAcceptance", true)
    {
        return out;
    }
    // The holder of an exclusive grant writes the cell in place; its orec stays `Granted`
    // until the return releases the versions (ADR-018 B.5).
    let cell = Location::Cell { storage, index: i };
    if cells::has_grants(heap, storage) {
        if let Err(fault) = mode.write_owned(heap, cell) {
            return mode_failed(fault);
        }
        return match cells::write_granted_cell(heap, storage, i, value) {
            Ok(()) => ret(value),
            Err(_) => fail(),
        };
    }
    match mode.write_shared(&interp.authority, heap, cell, value) {
        Ok(()) => ret(value),
        Err(fault) => mode_failed(fault),
    }
}

/// `SharedReference >> awaitAt: index` (`sharedAwaitAt`, ADR-019 I.2–I.3; §4.14.2): as `at:`
/// when no grant suspends the read; under a suspending ordinary grant held by the waiter or a
/// structured ancestor `AccessSuspended` at once, else the read waits in the storage's FIFO
/// (`WaitReason::Access`) and is performed once the grants have returned. Slice M5.0 registers
/// it failing into the method body, which signals that waiting accesses are not available yet
/// (WS-A9.2).
pub fn await_at(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    fail()
}

/// `SharedReference >> awaitAt: index put: value` (`sharedAwaitAtPut`, ADR-019 I.2–I.3): the
/// waiting form of `at:put:`, validated as it is. Slice M5.0 registers it failing into the
/// method body (WS-A9.2).
pub fn await_at_put(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    fail()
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
/// references, for the principal only (the body signals `OwnershipError`).
pub fn control_reference(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    if !is_well_known(interp, heap, control, w::SHARED_STORAGE_CONTROL)
        || heap.len(control) < sc::SLOT_COUNT
    {
        return fail();
    }
    if rt_int(heap, control, sc::PRINCIPAL)? != mt_core::Pid(process.pid).as_small() {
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
    let storage = rt_slot(heap, control, sc::STORAGE)?;
    match new_reference(interp, heap, process, storage, mode)? {
        Some(reference) => ret(reference),
        None => fail(),
    }
}
