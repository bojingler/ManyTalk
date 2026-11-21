//! The cancellation capability (§8.11.4–8.11.5; ADR-011 C.2, C.4): `taskCancellation` issues a
//! bearer `CancellationCapability` for a `Task`'s child, `cancellationCancel` records the
//! request by possession, `cancellationIsActive` and `cancellationIsRequested` observe the
//! capability's own status. And the task's one scheduling permission (§8.11.6): `taskPriority`
//! and `taskSetPriority` read and change the child's base priority within the range the handle
//! records.
//!
//! # Base priority (§6.6, §8.11.6, §27.2)
//!
//! A base priority is a scheduler band: `0` low, `1` normal, `2` high. A child inherits its
//! creator's (§6.2). The principal of a `Task` changes its child's with `priority:` inside the
//! handle's `PRIORITY_RANGE` (the scheduler's bands, fixed at creation); the ledger record, the
//! scheduler slot (`Scheduler::set_band`: a queued child moves into the new band at once, a
//! parked one is queued in it when woken, a running one when it next yields or parks) and the
//! handle's `PRIORITY` are updated together. Base priority affects latency only: the weighted
//! round-robin serves every band (§27.2), and settlement does not wait for a band. A terminal
//! task's base priority can no longer change: `priority:` is then a no-op for the principal,
//! as a cancellation of a terminal target is (§8.11.4), and `priority` keeps answering the base
//! priority the task ran with.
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
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): every row of this module is
//! `Forbidden` inside a transaction (H.2), refused by the effect gate before its function runs,
//! so its trusted stores — a capability's status, a task handle's `PRIORITY` — never run inside
//! an attempt; the debug check of `rt_set_slot` holds them to that.

use mt_core::layout::{
    cancellation_capability as cc, future_object, task_object, well_known_classes as w,
};
use mt_core::{AllocationClass, ChildIdx, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall};
use mt_process::Process;

use crate::support::{
    Out, Pins, fail, is_well_known, ret, rt_int, rt_set_slot, rt_slot, signal_named,
    signal_well_known, small, sym,
};

/// Whether `oop` is a `Task` the runtime made (runtime-protected since slice WS-K34: a
/// `Task basicNew` naming the caller's pid as its principal reprioritised or cancelled any
/// child).
fn is_task(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::TASK)
        && heap.len(oop) >= task_object::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

fn task_principal_ok(heap: &Heap, task: Oop, process: &Process) -> bool {
    rt_int(heap, task, task_object::PRINCIPAL)
        .is_ok_and(|p| p == mt_core::Pid(process.pid).as_small())
}

/// Whether `oop` is a `CancellationCapability` the runtime made (runtime-protected since slice
/// WS-K34: a `basicNew` look-alike cancelled any child by its index, §8.11.5).
fn is_capability(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::CANCELLATION_CAPABILITY)
        && heap.len(oop) >= cc::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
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

/// `Task >> priority` (ADR-011 C.4; §8.11.6): the child's base priority, a band. Principal only
/// (the body signals `OwnershipError`).
pub fn task_priority(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let task = call.receiver(process);
    if !is_task(interp, heap, task) || !task_principal_ok(heap, task, process) {
        return fail();
    }
    ret(rt_slot(heap, task, task_object::PRIORITY)?)
}

/// `Task >> priority: aBand` (ADR-011 C.4; §8.11.6): changes the child's base priority — the
/// ledger record, the scheduler slot and the handle — when the handle permits it and the band
/// lies in its `PRIORITY_RANGE`; answers the task. Refused before any effect: by another
/// process (`OwnershipError`, §8.11.8), inside a transaction (`TransactionEffectError`:
/// scheduling changes are forbidden there, §8.11.6), by a handle without the permission
/// (`OwnershipError`) and for anything but an Integer in the range (`InvalidPriority`). A
/// terminal task is left as it is (see the module documentation).
pub fn task_set_priority(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let task = call.receiver(process);
    if !is_task(interp, heap, task) {
        return fail();
    }
    if !task_principal_ok(heap, task, process) {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "only the principal of a task may change its priority",
        );
    }
    if process.txn.is_some() {
        return signal_named(
            interp,
            heap,
            process,
            call,
            "TransactionEffectError",
            "a scheduling change inside a transaction (§8.11.6)",
        );
    }
    let permitted = rt_int(heap, task, task_object::PERMISSIONS)
        .is_ok_and(|bits| bits & task_object::PERMISSION_PRIORITY != 0);
    if !permitted {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "this task handle does not authorize priority changes (§8.11.6)",
        );
    }
    let range = rt_slot(heap, task, task_object::PRIORITY_RANGE)?;
    let (low, high) = (rt_int(heap, range, 0)?, rt_int(heap, range, 1)?);
    let band = call
        .arg(process, 0)
        .small_integer_value()
        .filter(|b| (low..=high).contains(b));
    let Some(band) = band else {
        return signal_named(
            interp,
            heap,
            process,
            call,
            "InvalidPriority",
            &format!("a task's priority is an Integer from {low} to {high} (§8.11.6)"),
        );
    };
    let band = u8::try_from(band).map_err(|_| mt_interp::VmError::Layout("band"))?;
    // Terminal once its outcome is observable: settlement publishes the observation's STATE
    // before it frees the record (behind a release fence, read here with acquire), so a task
    // whose result the principal has seen is never re-banded on another worker meanwhile.
    let observation = rt_slot(heap, task, task_object::OBSERVATION)?;
    let state = rt_slot(heap, observation, future_object::STATE)?;
    std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
    if state != interp.outcome_symbols().pending {
        return ret(call.receiver(process));
    }
    let idx = rt_int(heap, task, task_object::CHILD)
        .ok()
        .and_then(ChildIdx::unpack);
    let child = idx.and_then(|idx| {
        interp.ledger.with_child_mut(idx, |record| {
            record.base_priority = band;
            record.pid
        })
    });
    // A live child changes band in the scheduler (the linearization point of the change); one
    // that settled meanwhile is left as it ran.
    if let Some(pid) = child
        && interp.sched.set_band(pid, band)
    {
        rt_set_slot(heap, task, task_object::PRIORITY, small(i64::from(band)))?;
    }
    ret(call.receiver(process))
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
/// wakes it (ADR-011 B.4) by possession alone; a terminal target is a no-op. A request to an
/// actor whose turn has not started is withdrawn instead (§15.6; ADR-017 D.2). Fails in a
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
    if let Some(idx) = target(heap, capability)
        && !interp.cancel_record(heap, process, idx)?
    {
        let capability = call.receiver(process);
        note_ended(interp, heap, process, capability)?;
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
