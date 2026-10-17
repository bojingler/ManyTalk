//! The cancellation capability (§8.11.4–8.11.5; ADR-011 C.2, C.4): `taskCancellation` issues a
//! bearer `CancellationCapability` for a `Task`'s child, `cancellationCancel` records the
//! request by possession, `cancellationIsActive` and `cancellationIsRequested` observe the
//! capability's own status.
//!
//! A capability (`mt_core::layout::cancellation_capability`) holds the child's packed record
//! index, the identity hash of the target `Process` object and a status Symbol; it never holds
//! the `Process`, the handle or a result, so possession grants exactly `cancel` (§8.11.4). Its
//! authority ends with the target's lifecycle: once the record is gone (settlement freed it),
//! `cancel` is a no-op, `isActive` answers `false` and the status is written `#ended` lazily
//! by the next observation (settlement allocates nothing and does not know the capabilities).
//! Requests are forbidden in a transaction, no-ops included (§8.11.4). Issuing a capability is
//! a lifecycle-authority operation of the principal alone, forbidden in a transaction, and a
//! failure leaves no partially initialised capability (§8.11.5).

use mt_core::layout::{cancellation_capability as cc, task_object, well_known_classes as w};
use mt_core::{AllocationClass, ChildIdx, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall};
use mt_ledger::CancelOutcome;
use mt_process::Process;

use crate::support::{
    Out, Pins, fail, is_well_known, ret, rt_int, rt_set_slot, rt_slot, small, sym,
};

fn is_task(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::TASK) && heap.len(oop) >= task_object::SLOT_COUNT
}

fn task_principal_ok(heap: &Heap, task: Oop, process: &Process) -> bool {
    rt_int(heap, task, task_object::PRINCIPAL).is_ok_and(|p| p == i64::from(process.pid))
}

fn is_capability(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::CANCELLATION_CAPABILITY) && heap.len(oop) >= cc::SLOT_COUNT
}

/// The child record the capability targets, if the index is still live.
fn target(heap: &Heap, capability: Oop) -> Option<ChildIdx> {
    rt_int(heap, capability, cc::CHILD)
        .ok()
        .and_then(ChildIdx::unpack)
}

/// `Task >> cancellation` (ADR-011 C.4; §8.11.5): a fresh bearer `CancellationCapability` for
/// the task's child. Principal only and forbidden in a transaction (the body signals
/// `OwnershipError`); an ended target yields a capability whose status is `#ended`.
pub fn task_cancellation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let task = call.receiver(process);
    if !is_task(interp, heap, task)
        || !task_principal_ok(heap, task, process)
        || process.txn.is_some()
    {
        return fail();
    }
    let class = interp.require_class(w::CANCELLATION_CAPABILITY)?;
    let child = rt_slot(heap, task, task_object::CHILD)?;
    let idx = child.small_integer_value().and_then(ChildIdx::unpack);
    let live = idx.is_some_and(|idx| interp.ledger.child_lives(idx));
    // The target's identity hash (identity only, §8.11.4): the child's Process object, found
    // through its record and the scheduler slot; 0 when the target is gone.
    let hash = idx
        .and_then(|idx| interp.ledger.producer_of(idx))
        .and_then(|pid| interp.sched.with_process(pid, |p| p.object))
        .filter(|object| object.is_reference())
        .map_or(0, |object| heap.ident_hash(object));
    let pins = Pins::open(interp);
    let child_h = pins.hold(interp, child);
    let status = sym(interp, heap, process, if live { "active" } else { "ended" })?;
    let status_h = pins.hold(interp, status);
    let request = AllocRequest::pointers(class, cc::SLOT_COUNT)
        .with_tag(Tag::RUNTIME)
        .in_class(AllocationClass::Admission);
    let allocated = interp.alloc(heap, process, request);
    let child = pins.get(interp, child_h);
    let status = pins.get(interp, status_h);
    pins.release(interp);
    let capability = match allocated {
        Ok(oop) => oop,
        Err(mt_interp::VmError::Allocation(_)) => return fail(),
        Err(e) => return Err(e),
    };
    rt_set_slot(heap, capability, cc::CHILD, child)?;
    rt_set_slot(heap, capability, cc::TARGET_HASH, small(i64::from(hash)))?;
    rt_set_slot(heap, capability, cc::STATUS, status)?;
    ret(capability)
}

/// Writes `#ended` into a capability whose target is gone (lazily, at observation).
fn note_ended(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    capability: Oop,
) -> Result<(), mt_interp::VmError> {
    let pins = Pins::open(interp);
    let capability_h = pins.hold(interp, capability);
    let ended = sym(interp, heap, process, "ended")?;
    let capability = pins.get(interp, capability_h);
    pins.release(interp);
    let nil = interp.nil();
    rt_set_slot(heap, capability, cc::STATUS, ended)?;
    rt_set_slot(heap, capability, cc::CHILD, nil)
}

/// `CancellationCapability >> cancel` (`request`): records the request against the target and
/// wakes it (ADR-011 B.4) by possession alone; a terminal target is a no-op. Fails in a
/// transaction (the body signals `TransactionEffectError`, §8.11.4).
pub fn cancellation_cancel(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let capability = call.receiver(process);
    if !is_capability(interp, heap, capability) || process.txn.is_some() {
        return fail();
    }
    match target(heap, capability).map(|idx| interp.ledger.request_cancel(idx)) {
        Some(CancelOutcome::Requested(pid)) => {
            interp.sched.wake(pid);
        }
        Some(CancelOutcome::NoOpTerminal) => note_ended(interp, heap, process, capability)?,
        None => {}
    }
    ret(call.receiver(process))
}

/// `CancellationCapability >> isActive`: whether the target is not yet terminal — the
/// capability's own status (§8.11.2), nothing about the target's outcome.
pub fn cancellation_is_active(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let capability = call.receiver(process);
    if !is_capability(interp, heap, capability) {
        return fail();
    }
    let live = target(heap, capability).is_some_and(|idx| interp.ledger.child_lives(idx));
    if !live {
        note_ended(interp, heap, process, capability)?;
    }
    ret(interp.boolean(live))
}

/// `CancellationCapability >> isRequested`: whether a cancellation request is recorded against
/// the still-live target (through this or any other path); `false` once the target is terminal
/// (the capability's authority ended with it).
pub fn cancellation_is_requested(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let capability = call.receiver(process);
    if !is_capability(interp, heap, capability) {
        return fail();
    }
    let requested = target(heap, capability)
        .and_then(|idx| interp.ledger.child(idx))
        .is_some_and(|info| info.cancel_requested);
    ret(interp.boolean(requested))
}
