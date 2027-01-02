//! Processes, contexts, dynamic bindings and process-local state (`corpus/PRIMITIVES.md`
//! "Processes, contexts, dynamic bindings, process-local state").

use std::sync::atomic::{Ordering, fence};

use mt_authority::AccessFault;
use mt_core::layout::{block_closure, context, environment, process_object, well_known_classes};
use mt_core::{AllocationClass, Oop, Tag};
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::placeholders::global_names;
use crate::runtime::{rt_set_bookkeeping_slot, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

/// `ProcessorScheduler >> activeProcess`.
pub fn active_process(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    if process.object.is_null() {
        return Ok(PrimResult::Fail);
    }
    ret(process.object)
}

/// `ProcessorScheduler >> yield`: a scheduling safe point; the step answers `Yield`.
pub fn process_yield(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.yield_requested = true;
    ret(call.receiver(process))
}

/// Whether `oop` is a `Process` the runtime made: runtime-protected, as each constructor of one
/// allocates it (slice WS-RG; §28.2). The boundary engine admits the class, so a `Process
/// basicNew:` crossed to another process, which read there what its maker kept in it.
fn is_process(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::PROCESS)
        && heap.len(oop) >= process_object::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

/// `Process >> name`: the copy that [`process_set_name`] stored, or an actor's name in its turn's
/// process. Another worker may have stored it a moment ago: the fence is the other half of the one there.
pub fn process_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !is_process(interp, heap, receiver) {
        return Ok(PrimResult::Fail);
    }
    let name = rt_slot(heap, receiver, process_object::NAME)?;
    fence(Ordering::Acquire);
    ret(name)
}

/// Inside a transaction's attempt (ADR-019 H.1, open question 10; WS-T1.3): `Some` when the
/// receiver is another process than the active one, whose name, priority or termination is
/// another execution's state, which no validation of the attempt covers: refused before effect
/// with `TransactionEffectError`, the receiver dropped. `None` for the active process, for a
/// receiver that is no `Process`, which the row's ordinary function treats as outside, and
/// outside a transaction's attempt — no transaction, or no record, the effect gate's rule
/// (`Interpreter::send_in`: the rest of the step that ended the attempt, a `Process.txn` a test
/// set by hand) — under broader Level 0's chain too, whose record is no transaction's and which
/// never sets `Process.txn` (ADR-028 B.6; the review of slice WS-L2.1, finding 2 and its N2: the
/// chain mode runs `processName` through this column). A write-once rule is held to the same
/// outside a transaction (§4.9.5).
fn refuse_other_process(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Option<PrimResult> {
    let receiver = call.receiver(process);
    let in_attempt = process.txn.is_some() && process.attempt.is_some();
    if !(in_attempt || process.rule_restricts())
        || receiver == process.object
        || !is_process(interp, heap, receiver)
    {
        return None;
    }
    process.stack.truncate(call.base - 1);
    Some(
        match interp.signal_named(
            heap,
            process,
            crate::placeholders::global_names::TRANSACTION_EFFECT_ERROR,
            // ADR-019 H.1.
            "the name, priority or termination of another process inside a transaction or the initialization rule of a write-once binding: another execution's state, which joins no validation of the transaction",
            mt_process::FaultCompletion::PushValue,
        ) {
            Some(step) => PrimResult::Control(step),
            None => PrimResult::Fail,
        },
    )
}

/// `Process >> name` inside a transaction's attempt (ADR-019 H.1; WS-T1.3): the active process's
/// own name as outside — a process renames itself, so the name of another one is its state —,
/// another process's refused with `TransactionEffectError` before effect.
pub fn process_name_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_other_process(interp, heap, process, call) {
        return Ok(refused);
    }
    process_name(interp, heap, process, call)
}

/// `Process >> priority` inside a transaction's attempt (ADR-019 H.1; WS-T1.3): the active
/// process's as outside, another process's refused with `TransactionEffectError` before effect
/// (outside it fails into `OwnershipError`).
pub fn process_priority_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_other_process(interp, heap, process, call) {
        return Ok(refused);
    }
    process_priority(interp, heap, process, call)
}

/// `Process >> isTerminated` inside a transaction's attempt (ADR-019 H.1; WS-T1.3): the active
/// process answers `false` as outside, another process is refused with `TransactionEffectError`
/// before effect (outside it fails into `OwnershipError`).
pub fn process_is_terminated_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_other_process(interp, heap, process, call) {
        return Ok(refused);
    }
    process_is_terminated(interp, heap, process, call)
}

/// `Process >> name:` (the receiver itself only). The name is a completed String, whose bytes are
/// UTF-8 and stay as they are (§1.8). Its process keeps a copy, allocated outside the running
/// attempt as an interned Symbol is (ADR-019 C.6): any process may read a name at any time
/// (§8.11.7), also while the attempt that set it runs, and what it has read outlasts the attempt.
/// Anything else as the name fails before any effect, and a copy that the heap refuses is
/// `ResourceExhausted`, the old name kept.
pub fn process_set_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (receiver, name) = (call.receiver(process), call.arg(process, 0));
    if receiver != process.object
        || !is_process(interp, heap, receiver)
        || !interp.is_instance_of_well_known(heap, name, well_known_classes::STRING)
        || !heap.is_completed(name)
    {
        return Ok(PrimResult::Fail);
    }
    let bytes = heap.bytes(name).to_vec();
    let copy = match interp.new_byte_value_for(
        heap,
        process,
        well_known_classes::STRING,
        &bytes,
        AllocationClass::Application,
        true,
    ) {
        Ok(copy) => copy,
        Err(VmError::Allocation(_)) => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::RESOURCE_EXHAUSTED,
                "the heap refused the copy of a process's name",
            );
        }
        Err(e) => return Err(e),
    };
    // The allocation was a GC point: the receiver is read again.
    let receiver = call.receiver(process);
    // Another worker reads the name without a lock: it finds the copy's bytes behind the slot.
    fence(Ordering::Release);
    // C.11 bookkeeping: the running process's own name, a label for diagnosis (§4.9). It is no part of the
    // transactional state: never undo-logged, nor held by the entry checkpoint, so it stays after an abort.
    rt_set_bookkeeping_slot(heap, receiver, process_object::NAME, copy)?;
    ret(receiver)
}

/// `Process >> isTerminated`: the active process answers `false`; other processes require an
/// inspection capability (stage 2) and fail into `OwnershipError`.
pub fn process_is_terminated(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.receiver(process) != process.object {
        return Ok(PrimResult::Fail);
    }
    ret(interp.false_object)
}

fn context_receiver_of(
    interp: &Interpreter,
    heap: &Heap,
    call: &PrimCall,
    process: &Process,
) -> Option<Oop> {
    // Slice WS-K34: a context the runtime made (runtime-protected, as `materialise` allocates
    // every one), never a `Context basicNew:` whose CODE and PROCESS slots name what its maker
    // chose, nor any object a method naming the primitive is sent to.
    let ctx = call.receiver(process);
    interp.is_runtime_context(heap, ctx).then_some(ctx)
}

/// Whether `ctx` is an activation of another process than `process`, whose lexical state a
/// context's representation grants no authority over (§6.8.1, §28.1; ADR-018 A9.1: contexts
/// reachable from a dead child's surviving storage stay its own).
fn foreign_context(heap: &Heap, process: &Process, ctx: Oop) -> Result<bool, VmError> {
    Ok(!process.object.is_null() && rt_slot(heap, ctx, context::PROCESS)? != process.object)
}

/// The frame of `call`'s receiver where a read of §28.1 may go on: a live activation of the
/// calling process. Another process's is refused first, whether it lives or not, with `OwnershipError`, and
/// one that has ended with `InvalidContextOperation`.
macro_rules! live_activation {
    ($interp:expr, $heap:expr, $process:expr, $call:expr) => {{
        let Some(ctx) = context_receiver_of($interp, $heap, $call, $process) else {
            return Ok(PrimResult::Fail);
        };
        if foreign_context($heap, $process, ctx)? {
            return Ok(fault(
                $interp,
                $heap,
                $process,
                $call,
                AccessFault::Ownership,
            ));
        }
        match $interp.live_frame_of_context($heap, $process, ctx)? {
            Some(index) => index,
            None => {
                return $interp.signal_from_primitive(
                    $heap,
                    $process,
                    $call,
                    global_names::INVALID_CONTEXT_OPERATION,
                    "the activation of this context has ended: what it held can't be read any more",
                );
            }
        }
    }};
}

/// `Context >> isLive`: whether the activation has been entered and has not exited (§28.1), for its own process.
pub fn context_is_live(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    if foreign_context(heap, process, ctx)? {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    let live = interp.live_frame_of_context(heap, process, ctx)?.is_some();
    ret(interp.boolean(live))
}

/// `Context >> process`: whose activation it is, for everybody (§28.1).
pub fn context_process(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, ctx, context::PROCESS)?)
}

/// `Context >> sender`: the next non-native frame below the live context, materialised on
/// demand, and `nil` at the bottom. The entry method below the
/// body of an operation's invocation is no activation of the child's: the body is its base
/// (§28.1; `Interpreter::is_callback_entry`).
pub fn context_sender(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let index = live_activation!(interp, heap, process, call);
    let Some(sender) = (0..index).rev().find(|&j| !process.frames[j].is_native()) else {
        return ret(interp.nil);
    };
    if interp.is_callback_entry(heap, process, sender) {
        return ret(interp.nil);
    }
    ret(interp.view_of_frame(heap, process, sender)?)
}

/// `Context >> method`, for everybody (§28.1).
pub fn context_method(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, ctx, context::CODE)?)
}

/// `Context >> receiver`.
pub fn context_receiver(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let index = live_activation!(interp, heap, process, call);
    ret(process.frames[index].receiver)
}

/// `Context >> pc`, for everybody (§28.1): of a live activation of the calling process where it is, and
/// otherwise the last position that was written down.
pub fn context_pc(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    match interp.live_frame_of_context(heap, process, ctx)? {
        Some(index) => ret(small(i64::from(process.frames[index].pc))),
        None => ret(rt_slot(heap, ctx, context::PC)?),
    }
}

/// The context of the activation whose environment `home` is, where it is one of `process`, and `nil` for another's and
/// for none: who asks for a home gets its description then (§6.8.8, §6.8.11).
fn own_home(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, home: Oop) -> Out {
    if !interp.is_environment(heap, home)
        || rt_slot(heap, home, environment::PROCESS)? != process.object
    {
        return ret(interp.nil);
    }
    ret(interp.view_of_environment(heap, process, home)?)
}

/// `Context >> primHome`: the home of a live block activation, itself for a method's, and `nil` where the
/// block crossed a boundary or is another process's.
pub fn context_home(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let index = live_activation!(interp, heap, process, call);
    let frame = process.frames[index];
    if frame.kind == mt_process::FrameKind::Method {
        return ret(call.receiver(process));
    }
    own_home(interp, heap, process, frame.home)
}

/// `BlockClosure >> primHome`: the home activation of the block for the process that has made the block, and
/// `nil` for another or where the block was made in the body of a child (§6.8.11).
pub fn block_home(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let closure = call.receiver(process);
    if !interp.is_runtime_closure(heap, closure) {
        return Ok(PrimResult::Fail);
    }
    let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
    if !interp.is_environment(heap, outer) {
        return ret(interp.nil);
    }
    let home = rt_slot(heap, outer, environment::HOME)?;
    own_home(interp, heap, process, home)
}

/// `BlockClosure >> primVariableAt: k`: what the `k`-th variable holds that the block takes from the scopes
/// around it, in the order of its capture manifest, the immutable bindings first. For the process that made
/// the block alone: of another's the variables can't be read (§6.8.11).
pub fn block_variable_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let closure = call.receiver(process);
    if !interp.is_runtime_closure(heap, closure) {
        return Ok(PrimResult::Fail);
    }
    let bindings = crate::capture::captures(interp, heap, closure)?.bindings;
    let wanted = int_arg(call, process, 0)
        .and_then(|k| usize::try_from(k).ok())
        .and_then(|k| bindings.get(k.checked_sub(1)?));
    let Some(&(level, index)) = wanted else {
        return Ok(PrimResult::Fail);
    };
    let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
    if !interp.is_environment(heap, outer) {
        return Ok(PrimResult::Fail);
    }
    if !process.object.is_null() && rt_slot(heap, outer, environment::PROCESS)? != process.object {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    ret(crate::capture::captured_value(
        interp, heap, closure, level, index,
    )?)
}

/// `Context >> tempAt:` (arguments first, 1-based).
pub fn context_temp_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let index = live_activation!(interp, heap, process, call);
    match int_arg(call, process, 0) {
        Some(i) if i >= 1 && i <= i64::from(process.frames[index].num_temps) => {
            ret(interp.read_temp(heap, process, index, i as usize - 1)?)
        }
        _ => Ok(PrimResult::Fail),
    }
}

/// `DynamicBinding >> isBound`.
pub fn dynamic_binding_is_bound(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bound = process.binding(call.receiver(process)).is_some();
    ret(interp.boolean(bound))
}

/// `DynamicBinding >> privateValue`.
pub fn dynamic_binding_value(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(match process.binding(call.receiver(process)) {
        Some(v) => PrimResult::Return(v),
        None => PrimResult::Fail,
    })
}

/// `DynamicBinding >> privateBind:` (inside an attempt the entry checkpoint restores the
/// bindings at a rollback, ADR-019 C.4).
pub fn dynamic_binding_bind(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (key, value) = (call.receiver(process), call.arg(process, 0));
    process.bind(key, value);
    ret(value)
}

/// `DynamicBinding >> privateUnbind`.
pub fn dynamic_binding_unbind(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let key = call.receiver(process);
    process.unbind(key);
    ret(key)
}

/// `ProcessLocal >> isBound`.
pub fn process_local_is_bound(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bound = process.local(call.receiver(process)).is_some();
    ret(interp.boolean(bound))
}

/// `ProcessLocal >> privateValue`.
pub fn process_local_value(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(match process.local(call.receiver(process)) {
        Some(v) => PrimResult::Return(v),
        None => PrimResult::Fail,
    })
}

/// `ProcessLocal >> value:` (inside an attempt the entry checkpoint restores the process-local
/// state at a rollback, ADR-019 C.4).
pub fn process_local_set(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (key, value) = (call.receiver(process), call.arg(process, 0));
    process.set_local(key, value);
    ret(value)
}

/// `Process >> priority`: the base priority band (§6.6) of the active process — the band the
/// scheduler holds for it, which its task's principal may have changed (`Task >> priority:`,
/// §8.11.6); other processes need an inspection capability (stage 2) and fail into
/// `OwnershipError`.
pub fn process_priority(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.receiver(process) != process.object || process.object.is_null() {
        return Ok(PrimResult::Fail);
    }
    ret(small(i64::from(interp.base_priority(process))))
}
