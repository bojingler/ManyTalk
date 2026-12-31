//! Processes, contexts, dynamic bindings and process-local state (`corpus/PRIMITIVES.md`
//! "Processes, contexts, dynamic bindings, process-local state").

use std::sync::atomic::{Ordering, fence};

use mt_authority::AccessFault;
use mt_bytecode::layout::block;
use mt_core::layout::{context, process_object, well_known_classes};
use mt_core::{AllocationClass, Oop, Tag};
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::runtime::{rt_int, rt_set_bookkeeping_slot, rt_slot, small, symbol_is};
use crate::transactions::Mode;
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
            "the name, priority or termination of another process inside a transaction or the initialization rule of a write-once binding (§4.9.5): another execution's state, which joins no validation of the transaction",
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

/// `Context >> sender`: the next non-native frame below a live context (materialised on
/// demand), the recorded sender for a dead one, `nil` at the bottom. The entry method below the
/// body of an operation's invocation is no activation of the child's: the body is its base
/// (§28.1; `Interpreter::is_callback_entry`).
pub fn context_sender(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    let Some(index) = interp.live_frame_of_context(heap, process, ctx)? else {
        return ret(rt_slot(heap, ctx, context::SENDER)?);
    };
    let Some(sender) = (0..index).rev().find(|&j| !process.frames[j].is_native()) else {
        return ret(interp.nil);
    };
    if interp.is_callback_entry(heap, process, sender) {
        return ret(interp.nil);
    }
    let sender_ctx = interp.materialise(heap, process, sender)?;
    let ctx = call.receiver(process);
    // C.11 bookkeeping: the sender link of a live context, a runtime cache of the frame chain.
    // Inside an attempt a context older than the attempt has an older sender, whose context
    // `materialise` placed outside the attempt's chunks (C.3), so the link stays valid across an
    // abort; a context of the attempt's own frames goes with the discard.
    rt_set_bookkeeping_slot(heap, ctx, context::SENDER, sender_ctx)?;
    ret(sender_ctx)
}

/// `Context >> method`.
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
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, ctx, context::RECEIVER)?)
}

/// `Context >> pc`.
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

/// `Context >> home`.
pub fn context_home(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(ctx) = context_receiver_of(interp, heap, call, process) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, ctx, context::HOME)?)
}

fn temp_count(heap: &Heap, ctx: Oop) -> usize {
    heap.len(ctx).saturating_sub(context::NAMED_SLOTS)
}

/// Whether `ctx` is an activation of another process than `process`, whose lexical state a
/// context's representation grants no authority over (§6.8.1, §28.1; ADR-018 A9.1: contexts
/// reachable from a dead child's surviving storage stay its own).
fn foreign_context(heap: &Heap, process: &Process, ctx: Oop) -> Result<bool, VmError> {
    Ok(!process.object.is_null() && rt_slot(heap, ctx, context::PROCESS)? != process.object)
}

/// `Context >> tempAt:` (arguments first, 1-based); another process's activation answers
/// `OwnershipError`.
pub fn context_temp_at(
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
    match int_arg(call, process, 0) {
        Some(i) if i >= 1 && (i as usize) <= temp_count(heap, ctx) => {
            ret(rt_slot(heap, ctx, context::NAMED_SLOTS + i as usize - 1)?)
        }
        _ => Ok(PrimResult::Fail),
    }
}

/// Whether slot `i` (1-based) of `code` is declared `#binding` in its `TEMPS` table: an inlined
/// binding-block parameter or loop variable, or an assign-once or initialised temporary
/// (ADR-012 §5).
fn is_binding_slot(heap: &Heap, code: Oop, i: usize) -> Result<bool, VmError> {
    let temps = rt_slot(heap, code, block::TEMPS)?;
    if !temps.is_reference() || !heap.format(temps).holds_oops() || i > heap.len(temps) {
        return Ok(false);
    }
    let declaration = rt_slot(heap, temps, i - 1)?;
    if !declaration.is_reference()
        || !heap.format(declaration).holds_oops()
        || heap.len(declaration) < 2
    {
        return Ok(false);
    }
    Ok(symbol_is(heap, rt_slot(heap, declaration, 1)?, b"binding"))
}

/// `Context >> tempAt:put:`; an argument or binding slot answers `ImmutableError` (§6.8.4,
/// ADR-004, ADR-012 §5), another process's activation `OwnershipError`. In mode `M` (ADR-019
/// C.3, C.5): inside an attempt the store into a context older than the attempt is undo-logged
/// like an object slot, so an abort restores the temporary; the attempt's own contexts need
/// nothing.
pub fn context_temp_at_put<M: Mode>(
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
    let value = call.arg(process, 1);
    let Some(i) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    if i < 1 || i as usize > temp_count(heap, ctx) {
        return Ok(PrimResult::Fail);
    }
    let code = rt_slot(heap, ctx, context::CODE)?;
    let num_args = rt_int(heap, code, block::NUM_ARGS)?;
    if i <= num_args || is_binding_slot(heap, code, i as usize)? {
        return Ok(fault(interp, heap, process, call, AccessFault::Immutable));
    }
    let slot = context::NAMED_SLOTS + i as usize - 1;
    // Through the mode (ADR-019 C.3, C.11): with `Plain` the trusted store, inside an attempt the
    // undo entry first for a context older than the attempt.
    // ADR-037 F.3 (slice WS-Y2): the store in the mode's form, its off form testing nothing.
    let stored = crate::runtime::rt_set_owned_slot::<_, M::Store>(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        heap,
        ctx,
        slot,
        value,
    );
    match stored {
        Ok(()) => ret(value),
        Err(f) => Ok(fault(interp, heap, process, call, f)),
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
