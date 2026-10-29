//! The bytecode loop: one instruction per `step`, every slot access through the barrier,
//! safepoints at sends and backward jumps (cancellation delivery), special-selector fast paths
//! with ordinary-send fallback.
//!
//! **Generic over the access mode** (ADR-019 C.1; slice WS-T1.1): `step` and `exec` are
//! instantiated once per [`Mode`] — `mt_authority::Plain` and `transactions::InAttempt` — and
//! hand the barrier the mode's access (`M::access(&mut process.attempt)`), which in `Plain` is a
//! unit struct and costs nothing. A send is `Interpreter::send_in::<M>`, a native frame's step
//! `Interpreter::step_native::<M>`. Inside an attempt (`M::IN_ATTEMPT`, a constant) the arms
//! that the attempt alone needs run: a store into an older `Context` is undo-logged (C.3), and —
//! B.10, slice WS-T1.3 — the backward-jump safepoint and the reads of sealed bindings
//! (`PushGlobal`) and of class-side slots (`PushReceiverVariable`) compare the attempt's code
//! epoch, so that a code change retries the attempt before it reads a rebound constant or loops
//! on in old code without a send (a send compares in `send_in::<InAttempt>`). Temporaries of the
//! running frame need nothing: inside an attempt it is always one of the attempt's own frames,
//! which a rollback discards (C.3).
//!
//! **Shared locations go through the mode** (ADR-019 C.11, D.2–D.4, D.7; slices WS-T1.4,
//! WS-T2.2): a region-0 slot through the barrier, a binding's `VALUE` through the barrier's
//! binding accessors (`read_binding`, `write_binding`), which name a `var` binding to the mode as
//! `Location::Binding` — its orec the binding's own `OREC` —, and a class-side slot — a
//! runtime-protected class object's, which the barrier refuses — through the mode's `read_shared`
//! and `write_shared` directly, under its stripe: `Plain`'s versioned protocol, and inside an
//! attempt its view and its redo buffer, which the commit publishes. A store into an older
//! `Context` goes through the mode too (`rt_set_owned_slot`).
//!
//! **The bytecode park** (ADR-019 F.3, A.5; §4.16.6; slice WS-A9.3): when the barrier answers
//! `Denied::Wait(lease)` — the access is otherwise authorized and only another attempt's
//! transaction-local grant excludes it — the instruction is not executed: like `Denied::Retry`
//! its `pc` goes back to it, and the step answers `Interpreter::wait_for_local_grant`, which parks
//! the process under a `ReExecute` frame until the grant returns (inside an attempt: the attempt
//! retries and waits at its retry point). The frame executes the instruction again from its
//! start, so nothing validated before the wait is reused. A candidate whose access meets a grant
//! of a position preceding it (`Denied::Turn`; ADR-020 J.3, slice WS-F4.2) parks the same way,
//! under a `ReExecute` frame waiting for its turn (`Interpreter::wait_for_turn`), and executes the
//! instruction again after its promotion.

use mt_authority::tm::Location;
use mt_authority::{
    AccessFault, AccessMode, Denied, read_binding, read_slot, write_binding, write_slot,
};
use mt_bytecode::layout::{block, method};
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::Oop;
use mt_core::layout::{class_object, context, special_objects};
use mt_heap::Heap;
use mt_process::{FaultCompletion, FrameKind, Pending, Process, ProcessState, RetryWait};

use crate::blocks::HomeStatus;
use crate::runtime::{
    declares_var, require, rt_bytes, rt_int, rt_set_owned_slot, rt_slot, special,
};
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

/// The fault a mode's refusal of a slot access raises (ADR-019 A.5, C.11): the mode's own — a
/// staged limitation, `AccessSuspended` —, a conflict as `AccessFault::Conflict`, which
/// `raise_fault` turns into the attempt's retry, and a cell refusal, which no slot meets, as
/// `NoSuchSlot`.
fn mode_fault(fault: mt_authority::ModeFault) -> AccessFault {
    match fault {
        mt_authority::ModeFault::Access(f) => f,
        mt_authority::ModeFault::Conflict(c) => AccessFault::Conflict(c),
        mt_authority::ModeFault::Cell(_) => AccessFault::NoSuchSlot,
        // ADR-022 C.4 (slice M8.0): a speculative attempt's guard, answered by no mode yet.
        mt_authority::ModeFault::Guard => AccessFault::Guard,
    }
}

/// How an instruction ended.
enum Exec {
    /// Fall through; `pc` was already advanced.
    Next,
    /// A barrier miss refilled the cache: re-execute the instruction.
    Retry,
    /// Only another attempt's transaction-local grant excludes the access (ADR-019 F.3, A.5:
    /// `Denied::Wait`): the instruction is not executed, its `pc` goes back to it, and the
    /// process waits for the grant — parked under a `ReExecute` frame, or, inside an attempt, at
    /// its retry point (`Interpreter::wait_for_local_grant`).
    Wait(mt_core::LeaseIdx),
    /// A candidate's access meets a grant of a position preceding it (ADR-020 J.3: `Denied::Turn`;
    /// slice WS-F4.2): the instruction is not executed, its `pc` goes back to it, and the member
    /// waits for its turn under a `ReExecute` frame (`Interpreter::wait_for_turn`), the verdict
    /// never reaching its evaluation.
    Turn,
    /// The worker's attention word is set (ADR-011 A.2): the instruction is not executed, the
    /// step answers `Step::Yield` with `pc` back at the instruction, and the executor parks at
    /// the handshake before stepping the same process on (it tells this yield from a quantum's
    /// end by the attention word).
    Attention,
    /// Control transferred; the step result.
    Control(Step),
}

/// One bytecode, or one native-frame transition, in mode `M` (ADR-019 C.1).
pub(crate) fn step<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Step {
    process.steps += 1;
    match process.state {
        ProcessState::Finished(v) => return Step::Done(v),
        ProcessState::Terminated(t) => return Step::Terminated(t),
        ProcessState::Runnable => {}
    }
    let Some(fi) = process.top_index() else {
        return Step::Error(VmError::NotRunnable);
    };
    if let FrameKind::Native(kind) = process.frames[fi].kind {
        return interp.step_native::<M>(heap, process, fi, kind);
    }
    let (bytecodes, pc) = (process.frames[fi].bytecodes, process.frames[fi].pc as usize);
    let (instruction, next) =
        match rt_bytes(heap, bytecodes).map(|code| Instruction::decode(code, pc)) {
            Ok(Ok(decoded)) => decoded,
            Ok(Err(e)) => return Step::Error(VmError::Decode(e)),
            Err(e) => return Step::Error(e),
        };
    process.frames[fi].pc = next as u32;
    match exec::<M>(interp, heap, process, fi, instruction) {
        Exec::Next => {}
        Exec::Retry => process.frames[fi].pc = pc as u32,
        Exec::Wait(lease) => {
            process.frames[fi].pc = pc as u32;
            return interp.wait_for_local_grant::<M>(heap, process, lease);
        }
        Exec::Turn => {
            process.frames[fi].pc = pc as u32;
            return interp.wait_for_turn(process);
        }
        Exec::Attention => {
            process.frames[fi].pc = pc as u32;
            process.steps -= 1;
            return Step::Yield;
        }
        Exec::Control(step) => return step,
    }
    if std::mem::take(&mut interp.yield_requested) {
        return Step::Yield;
    }
    Step::Continue
}

/// The attention poll of ADR-011 A.2 at sends and backward jumps: one relaxed load of the
/// worker's own word (a requested world stop, or the executor's stop).
#[inline(always)]
fn attention(heap: &Heap) -> bool {
    heap.attention() != 0
}

/// A safepoint: deliver external cancellation when unmasked (§8.2–8.3).
pub(crate) fn safepoint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Step> {
    if process.accept_cancellation() {
        return Some(interp.unwind(
            heap,
            process,
            Pending::Terminate(mt_process::Termination::Cancelled),
        ));
    }
    None
}

fn pop(process: &mut Process) -> Result<Oop, VmError> {
    process.stack.pop().ok_or(VmError::StackUnderflow)
}

fn peek(process: &Process) -> Result<Oop, VmError> {
    process.stack.last().copied().ok_or(VmError::StackUnderflow)
}

fn exec<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    fi: usize,
    instruction: Instruction,
) -> Exec {
    use Instruction as I;
    let frame = process.frames[fi];
    let result: Result<Exec, VmError> = (|| match instruction {
        I::PushReceiverVariable(n) => {
            let accessed = read_slot(
                &mut M::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                frame.receiver,
                n as usize,
            );
            match accessed {
                Ok(v) => {
                    process.stack.push(v);
                    Ok(Exec::Next)
                }
                Err(Denied::Retry) => Ok(Exec::Retry),
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::Fault(f)) => {
                    if f == AccessFault::Ownership
                        && interp.is_class_side_slot(heap, frame.receiver, n as usize)
                    {
                        // B.10 (WS-T1.3): code modification may rebind a sealed class-side slot,
                        // which this load reads without a send, so inside an attempt the code
                        // epoch is compared first — at every class-side read, a `var` slot's
                        // too, which only detects a change earlier.
                        if M::IN_ATTEMPT && interp.code_changed(process) {
                            return Ok(Exec::Control(interp.retry_attempt(
                                heap,
                                process,
                                RetryWait::None,
                            )));
                        }
                        // Class-side state is shared storage (§3.3–3.4, §3.4.1, §4.9.1): a shared
                        // location read through the mode under its stripe (ADR-019 C.11, D.1–D.3,
                        // D.7) — `Plain`'s versioned read, the attempt's view with its own redo
                        // first and a read-set entry, a sealed slot's too (telling it from a `var`
                        // one costs a metaclass walk; its stripe changes only with a location
                        // that shares it). The barrier checked the slot index.
                        let location = Location::Slot {
                            object: frame.receiver,
                            slot: n as usize,
                        };
                        let read = M::access(&mut process.attempt).read_shared(
                            &interp.authority,
                            heap,
                            location,
                        );
                        return match read {
                            Ok(v) => {
                                process.stack.push(v);
                                Ok(Exec::Next)
                            }
                            Err(fault) => Ok(Exec::Control(interp.raise_fault(
                                heap,
                                process,
                                mode_fault(fault),
                                FaultCompletion::PushValue,
                            ))),
                        };
                    }
                    Ok(Exec::Control(interp.raise_fault(
                        heap,
                        process,
                        f,
                        FaultCompletion::PushValue,
                    )))
                }
            }
        }
        I::PushTemporary(n) => {
            let v = interp.read_temp(heap, process, fi, n as usize)?;
            process.stack.push(v);
            Ok(Exec::Next)
        }
        I::PushOuterTemporary { level, index } => {
            let ctx = interp.outer_context(heap, &frame, level)?;
            let v = rt_slot(heap, ctx, context::NAMED_SLOTS + index as usize)?;
            process.stack.push(v);
            Ok(Exec::Next)
        }
        I::PushLiteral(n) => {
            let v = rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?;
            process.stack.push(v);
            Ok(Exec::Next)
        }
        I::PushGlobal(n) => {
            let binding = rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?;
            // B.10 (WS-T1.3): a sealed binding is code metadata that code modification may rebind
            // (`Smalltalk at:put:`, §28.3) and this load reads without a send, so inside an
            // attempt the code epoch is compared before it; a `var` binding is ordinary shared
            // state, which no code change rebinds.
            if M::IN_ATTEMPT
                && heap.tag(binding) == mt_core::Tag::IMMUTABLE
                && interp.code_changed(process)
            {
                return Ok(Exec::Control(interp.retry_attempt(
                    heap,
                    process,
                    RetryWait::None,
                )));
            }
            // A `var` binding is the shared location `Location::Binding`, under the binding's
            // own orec (ADR-019 D.1, D.7); a sealed one a plain load.
            let accessed = read_binding(
                &mut M::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                binding,
            );
            match accessed {
                Ok(v) => {
                    process.stack.push(v);
                    Ok(Exec::Next)
                }
                Err(Denied::Retry) => Ok(Exec::Retry),
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::Fault(f)) => Ok(Exec::Control(interp.raise_fault(
                    heap,
                    process,
                    f,
                    FaultCompletion::PushValue,
                ))),
            }
        }
        I::PushSelf => {
            process.stack.push(frame.receiver);
            Ok(Exec::Next)
        }
        I::PushNil => {
            process.stack.push(interp.nil);
            Ok(Exec::Next)
        }
        I::PushTrue => {
            process.stack.push(interp.true_object);
            Ok(Exec::Next)
        }
        I::PushFalse => {
            process.stack.push(interp.false_object);
            Ok(Exec::Next)
        }
        I::PushThisContext => {
            let ctx = interp.materialise(heap, process, fi)?;
            process.stack.push(ctx);
            Ok(Exec::Next)
        }
        I::StoreReceiverVariable(n) | I::PopStoreReceiverVariable(n) => {
            let pops = matches!(instruction, I::PopStoreReceiverVariable(_));
            let value = peek(process)?;
            let accessed = write_slot(
                &mut M::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                frame.receiver,
                n as usize,
                value,
            );
            match accessed {
                Ok(()) => {
                    if pops {
                        process.stack.pop();
                    }
                    Ok(Exec::Next)
                }
                Err(Denied::Retry) => Ok(Exec::Retry),
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::Fault(f)) => {
                    if f == AccessFault::Ownership
                        && interp.is_class_side_slot(heap, frame.receiver, n as usize)
                    {
                        // A sealed class side refuses the store before effect unless the
                        // variable is declared `var` (ADR-014 §1, §4.9); this check precedes
                        // the boundary validation below.
                        if interp.is_sealed_class_side_slot(heap, frame.receiver, n as usize) {
                            if pops {
                                process.stack.pop();
                            }
                            return Ok(Exec::Control(interp.raise_fault(
                                heap,
                                process,
                                AccessFault::Immutable,
                                FaultCompletion::Discard,
                            )));
                        }
                        // Class-side state is shared storage (ADR-011 E.3): the stored value
                        // must be admissible for repeated sharing.
                        if let Err(f) =
                            mt_authority::shared_store_check(&interp.authority, heap, value)
                        {
                            if pops {
                                process.stack.pop();
                            }
                            return Ok(Exec::Control(interp.raise_fault(
                                heap,
                                process,
                                f,
                                FaultCompletion::Discard,
                            )));
                        }
                        // A shared location written through the mode under its stripe (ADR-019
                        // C.11, D.1, D.2, D.4, D.7), validated first as the barrier validates a
                        // region-0 store: `Plain`'s versioned write, and inside an attempt a redo
                        // entry the commit publishes, but in place for a class object the
                        // attempt allocated itself (J.7). The barrier checked the slot index.
                        let location = Location::Slot {
                            object: frame.receiver,
                            slot: n as usize,
                        };
                        let written = M::access(&mut process.attempt).write_shared(
                            &interp.authority,
                            heap,
                            location,
                            value,
                        );
                        if pops {
                            process.stack.pop();
                        }
                        return match written {
                            Ok(()) => Ok(Exec::Next),
                            Err(fault) => Ok(Exec::Control(interp.raise_fault(
                                heap,
                                process,
                                mode_fault(fault),
                                FaultCompletion::Discard,
                            ))),
                        };
                    }
                    if pops {
                        process.stack.pop();
                    }
                    Ok(Exec::Control(interp.raise_fault(
                        heap,
                        process,
                        f,
                        FaultCompletion::Discard,
                    )))
                }
            }
        }
        I::StoreTemporary(n) | I::PopStoreTemporary(n) => {
            let value = peek(process)?;
            interp.write_temp(heap, process, fi, n as usize, value)?;
            if matches!(instruction, I::PopStoreTemporary(_)) {
                process.stack.pop();
            }
            Ok(Exec::Next)
        }
        I::StoreOuterTemporary { level, index } | I::PopStoreOuterTemporary { level, index } => {
            let pops = matches!(instruction, I::PopStoreOuterTemporary { .. });
            let value = peek(process)?;
            let ctx = interp.outer_context(heap, &frame, level)?;
            let slot = context::NAMED_SLOTS + index as usize;
            // C.3: a store into an older `Context` — the defining context of the `atomic:` block
            // or of a block created before the attempt — is undo-logged like an object slot,
            // through the mode (ADR-019 C.11); the attempt's own contexts need nothing, since a
            // discard takes them away. With `Plain` the trusted store.
            let stored = rt_set_owned_slot(
                &mut M::access(&mut process.attempt),
                &interp.authority,
                heap,
                ctx,
                slot,
                value,
            );
            match stored {
                Ok(()) => {}
                Err(AccessFault::NoSuchSlot | AccessFault::Immutable) => {
                    return Err(VmError::Layout("outer temporary store"));
                }
                Err(f) => {
                    if pops {
                        process.stack.pop();
                    }
                    return Ok(Exec::Control(interp.raise_fault(
                        heap,
                        process,
                        f,
                        FaultCompletion::Discard,
                    )));
                }
            }
            if pops {
                process.stack.pop();
            }
            Ok(Exec::Next)
        }
        I::StoreGlobal(n) | I::PopStoreGlobal(n) => {
            let pops = matches!(instruction, I::PopStoreGlobal(_));
            let value = peek(process)?;
            let binding = rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?;
            // A `var` binding takes the value through the mode under its own orec, validated for
            // repeated sharing first (ADR-019 D.1, D.4, D.7); a sealed one refuses (ADR-014).
            let accessed = write_binding(
                &mut M::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                binding,
                value,
            );
            match accessed {
                Ok(()) => {
                    if pops {
                        process.stack.pop();
                    }
                    Ok(Exec::Next)
                }
                Err(Denied::Retry) => Ok(Exec::Retry),
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::Fault(f)) => {
                    if pops {
                        process.stack.pop();
                    }
                    Ok(Exec::Control(interp.raise_fault(
                        heap,
                        process,
                        f,
                        FaultCompletion::Discard,
                    )))
                }
            }
        }
        I::PopBindTemporary(n) => {
            let value = pop(process)?;
            interp.write_temp(heap, process, fi, n as usize, value)?;
            Ok(Exec::Next)
        }
        I::Send { selector, arity } => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            let selector = rt_slot(heap, frame.code, method::LITERALS_START + selector as usize)?;
            Ok(Exec::Control(interp.send_in::<M>(
                heap,
                process,
                selector,
                arity as usize,
                None,
            )))
        }
        I::SuperSend { selector, arity } => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            let selector = rt_slot(heap, frame.code, method::LITERALS_START + selector as usize)?;
            let home_method = match frame.kind {
                FrameKind::Block => rt_slot(heap, frame.code, block::HOME_METHOD)?,
                _ => frame.code,
            };
            let class = rt_slot(heap, home_method, method::CLASS)?;
            let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
            if superclass.is_null() || superclass == interp.nil {
                return Err(VmError::Layout("super send from a root class"));
            }
            Ok(Exec::Control(interp.send_in::<M>(
                heap,
                process,
                selector,
                arity as usize,
                Some(superclass),
            )))
        }
        I::SendSpecial(s) => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            let n = process.stack.len();
            if n < 2 {
                return Err(VmError::StackUnderflow);
            }
            let (a, b) = (process.stack[n - 2], process.stack[n - 1]);
            if let Some(v) = special_fast_path(interp, s, a, b) {
                process.stack.truncate(n - 2);
                process.stack.push(v);
                return Ok(Exec::Next);
            }
            let selectors = special(heap, interp, special_objects::SPECIAL_SELECTORS)?;
            let selector = rt_slot(heap, selectors, s.index() as usize)?;
            Ok(Exec::Control(
                interp.send_in::<M>(heap, process, selector, 1, None),
            ))
        }
        I::Jump(d) => {
            process.frames[fi].pc += u32::from(d);
            Ok(Exec::Next)
        }
        I::JumpIfTrue(d) | I::JumpIfFalse(d) => {
            let v = pop(process)?;
            let want = matches!(instruction, I::JumpIfTrue(_));
            if v == interp.true_object {
                if want {
                    process.frames[fi].pc += u32::from(d);
                }
                Ok(Exec::Next)
            } else if v == interp.false_object {
                if !want {
                    process.frames[fi].pc += u32::from(d);
                }
                Ok(Exec::Next)
            } else {
                Ok(Exec::Control(must_be_boolean::<M>(
                    interp, heap, process, v,
                )))
            }
        }
        I::JumpBackward(d) => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            // B.10 (WS-T1.3): a loop of inlined special selectors never sends, so inside an
            // attempt its backward jump compares the code epoch; a change retries the attempt.
            if M::IN_ATTEMPT && interp.code_changed(process) {
                return Ok(Exec::Control(interp.retry_attempt(
                    heap,
                    process,
                    RetryWait::None,
                )));
            }
            process.frames[fi].pc -= u32::from(d);
            Ok(Exec::Next)
        }
        I::ReturnMethod | I::ReturnBlock => {
            let v = pop(process)?;
            Ok(Exec::Control(interp.return_from_top(heap, process, v)))
        }
        I::ReturnNonLocal => {
            let value = pop(process)?;
            match interp.home_status(heap, process, frame.home)? {
                HomeStatus::Live(home) => Ok(Exec::Control(interp.unwind(
                    heap,
                    process,
                    Pending::Return { home, value },
                ))),
                HomeStatus::Dead | HomeStatus::Foreign => Ok(Exec::Control(interp.cannot_return(
                    heap,
                    process,
                    FaultCompletion::BlockReturn,
                ))),
            }
        }
        I::CreateBlock { block, copied } => {
            if copied != 0 {
                return Err(VmError::CopiedValuesUnsupported);
            }
            let closure = interp.create_block(heap, process, fi, block as usize)?;
            process.stack.push(closure);
            Ok(Exec::Next)
        }
        I::Pop => {
            pop(process)?;
            Ok(Exec::Next)
        }
        I::Dup => {
            let v = peek(process)?;
            process.stack.push(v);
            Ok(Exec::Next)
        }
    })();
    match result {
        Ok(e) => e,
        Err(e) => Exec::Control(Step::Error(e)),
    }
}

/// A non-boolean reached a conditional jump: send `mustBeBoolean` to it and continue after the
/// jump without jumping (the answer is discarded).
fn must_be_boolean<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    value: Oop,
) -> Step {
    let selector = match require(interp.selectors.must_be_boolean, "mustBeBoolean") {
        Ok(s) => s,
        Err(e) => return Step::Error(e),
    };
    let nil = interp.nil;
    process.push_native_fresh(
        mt_process::NativeKind::AfterFault(FaultCompletion::Discard),
        mt_process::Marker::None,
        nil,
    );
    process.stack.push(value);
    interp.send_in::<M>(heap, process, selector, 0, None)
}

/// The SmallInteger and identity fast paths of `sendSpecial`; `None` falls back to a send.
fn special_fast_path(interp: &Interpreter, s: SpecialSelector, a: Oop, b: Oop) -> Option<Oop> {
    use SpecialSelector as S;
    match s {
        S::Identical | S::NotIdentical => {
            // Equal words are always identical; two different immediates are always different;
            // anything involving a heap object defers to `identityEqual` (representation
            // identity for completed values, §1.1).
            let identical = if a == b {
                true
            } else if a.is_immediate() && b.is_immediate() {
                false
            } else {
                return None;
            };
            Some(interp.boolean(identical == (s == S::Identical)))
        }
        _ => {
            let (x, y) = (a.small_integer_value()?, b.small_integer_value()?);
            let int = |v: Option<i64>| v.and_then(Oop::small_integer);
            match s {
                S::Plus => int(x.checked_add(y)),
                S::Minus => int(x.checked_sub(y)),
                S::Times => int(x.checked_mul(y)),
                S::Divide => (y != 0 && x % y == 0)
                    .then(|| int(x.checked_div(y)))
                    .flatten(),
                S::IntegerDivide => (y != 0)
                    .then(|| floor_div(x, y))
                    .flatten()
                    .and_then(Oop::small_integer),
                S::Modulo => (y != 0).then(|| int(Some(floor_mod(x, y)))).flatten(),
                S::Less => Some(interp.boolean(x < y)),
                S::Greater => Some(interp.boolean(x > y)),
                S::LessOrEqual => Some(interp.boolean(x <= y)),
                S::GreaterOrEqual => Some(interp.boolean(x >= y)),
                S::Equal => Some(interp.boolean(x == y)),
                S::NotEqual => Some(interp.boolean(x != y)),
                S::Identical | S::NotIdentical => None,
            }
        }
    }
}

/// Floor modulo (`\\`): the result has the sign of the divisor.
pub(crate) fn floor_mod(x: i64, y: i64) -> i64 {
    let r = x % y;
    if r != 0 && ((r < 0) != (y < 0)) {
        r + y
    } else {
        r
    }
}

/// Floor division (`//`).
pub(crate) fn floor_div(x: i64, y: i64) -> Option<i64> {
    let q = x.checked_div(y)?;
    let r = x % y;
    Some(if r != 0 && ((r < 0) != (y < 0)) {
        q - 1
    } else {
        q
    })
}

impl Interpreter {
    /// Whether `receiver` is a class object and `slot` one of its class-instance variables
    /// (slot ≥ `class_object::SLOT_COUNT`). Class objects are runtime-protected, but their
    /// class-side state is ordinary state of class-side methods (ADR-006: shared/class-side
    /// state becomes versioned cells in M2), so the bytecodes of those methods reach it
    /// directly; the runtime slots below stay reachable only through the `Behavior` primitives.
    pub fn is_class_side_slot(&self, heap: &Heap, receiver: Oop, slot: usize) -> bool {
        if slot < class_object::SLOT_COUNT
            || !receiver.is_reference()
            || heap.tag(receiver) != mt_core::Tag::RUNTIME
        {
            return false;
        }
        let Some(class_of_receiver) = heap.class_index_of(receiver) else {
            return false;
        };
        let Ok(class_object) = self.class_object(heap, class_of_receiver) else {
            return false;
        };
        self.is_instance_of_well_known(
            heap,
            class_object,
            mt_core::layout::well_known_classes::METACLASS,
        )
    }

    /// Whether a store into class-side slot `slot` of the class object `receiver` is refused
    /// because its class side is sealed (ADR-014 §1): the metaclass's declarations record
    /// (`class_object::CLASS_SIDE_DECLARATIONS`) is read-only and the variable of the slot is
    /// not declared `var` — a `{ name. #var }` pair of the record of the metaclass of the chain
    /// that adds it (runtime layout version 8, ADR-021 F.1; `runtime::declares_var`). A slot no
    /// metaclass of the chain names (an instance variable of `Class` itself) is sealed with its
    /// class side. Reads are unaffected; an unsealed class side (the boot phase, a hand-built
    /// class) answers `false` at once.
    pub fn is_sealed_class_side_slot(&self, heap: &Heap, receiver: Oop, slot: usize) -> bool {
        let declarations_of = |metaclass: Oop| -> Option<Oop> {
            let declarations =
                rt_slot(heap, metaclass, class_object::CLASS_SIDE_DECLARATIONS).ok()?;
            (declarations.is_reference()
                && declarations != self.nil
                && heap.format(declarations) == mt_core::Format::Pointers)
                .then_some(declarations)
        };
        let Some(index) = heap.class_index_of(receiver) else {
            return false;
        };
        let Ok(metaclass) = self.class_object(heap, index) else {
            return false;
        };
        match declarations_of(metaclass) {
            Some(declarations) if heap.tag(declarations) == mt_core::Tag::IMMUTABLE => {}
            _ => return false,
        }
        // The metaclass of the chain whose own class-instance variables contain the slot: a
        // metaclass's FORMAT counts the named slots of its instance, the class object, and its
        // INSTANCE_VARIABLE_NAMES are the last of them.
        let mut current = metaclass;
        for _ in 0..u16::MAX {
            let is_metaclass = rt_slot(heap, current, class_object::THIS_CLASS)
                .is_ok_and(|this| this.is_reference() && this != self.nil);
            if !is_metaclass {
                break;
            }
            let total = rt_int(heap, current, class_object::FORMAT)
                .ok()
                .and_then(class_object::decode)
                .map_or(0, |(_, named)| named as usize);
            let names = rt_slot(heap, current, class_object::INSTANCE_VARIABLE_NAMES)
                .ok()
                .filter(|n| n.is_reference() && *n != self.nil);
            let own = names.map_or(0, |n| heap.len(n));
            if (total.saturating_sub(own)..total).contains(&slot) {
                let Some(name) = names.and_then(|n| rt_slot(heap, n, slot + own - total).ok())
                else {
                    return true;
                };
                let declared_var = declarations_of(current).is_some_and(|declarations| {
                    declares_var(heap, declarations, name, self.selectors.var_form)
                });
                return !declared_var;
            }
            match rt_slot(heap, current, class_object::SUPERCLASS) {
                Ok(next) if next.is_reference() && next != self.nil => current = next,
                _ => break,
            }
        }
        true
    }
}
