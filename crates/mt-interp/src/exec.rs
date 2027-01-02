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
    AccessFault, AccessMode, Denied, read_binding, read_slot, write_binding_as, write_slot_as,
};
use mt_bytecode::layout::{block, method};
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::Oop;
use mt_core::layout::{class_object, environment, special_objects};
use mt_heap::Heap;
use mt_process::{FaultCompletion, FrameKind, Pending, Process, ProcessState, RetryWait};

use crate::blocks::HomeStatus;
use crate::level0::{Resolution, SendSite};
use crate::runtime::{declares_var, require, rt_int, rt_set_owned_slot, rt_slot, special};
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
        mt_authority::ModeFault::HeldBack(mark) => AccessFault::HeldBack(mark),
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
    /// A transaction that conflicts keep discarding holds the write back (§16.8.2:
    /// `Denied::HeldBack`): the instruction is not executed, its `pc` goes back to it, and the
    /// process waits for the end of the pause (`Interpreter::wait_held_back`).
    HeldBack(mt_authority::precedence::Mark),
    /// The worker's attention word is set (ADR-011 A.2): the instruction is not executed, the
    /// step answers `Step::Yield` with `pc` back at the instruction, and the executor parks at
    /// the handshake before stepping the same process on (it tells this yield from a quantum's
    /// end by the attention word).
    Attention,
    /// An observation or a barrier of the `Level0` mode found the attempt in slot `u8` without
    /// an outcome (ADR-022 C.5; slice WS-L1.1): the instruction is not executed, its `pc` goes
    /// back to it, and the process waits on `WaitReason::Level0` under a `ReExecute` frame — the
    /// executor helping an unclaimed attempt — and executes the instruction again afterwards.
    Level0Wait(u8),
    /// The resolution before the instruction was held at a checkpoint it arrives at before its
    /// effect (ADR-022 N.2, F.4; slice WS-L1.2): the instruction is not executed, its `pc` goes
    /// back to it, and the process parks on `WaitReason::Checkpoint` under a `ReExecute` frame,
    /// executing the instruction again after the release.
    Level0Hold(mt_core::CheckpointId),
    /// The instruction goes to a variable of the receiver by name (§28.3; `crate::renumbering`):
    /// it is executed as the one that has the variable's number of this moment.
    ByName(u16),
    /// Control transferred; the step result.
    Control(Step),
}

/// One bytecode, or one native-frame transition, in mode `M` (ADR-019 C.1).
pub(crate) fn step<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Step {
    // ADR-028 B.3, B.5 (slice WS-L2.1): the chain mode runs a process with an open chain only — a
    // step that closed it inside its own transfer (a cancellation's unwind, D.8) left the loop in
    // this mode, and the next dispatch goes back to the `Level0` mode.
    if M::CHAIN && !process.level0_chain_open() {
        return Step::ModeSwitch;
    }
    // ADR-029 A.2 (`level0-bound`): the census's step (before `Process.steps` advances).
    #[cfg(feature = "level0-bound")]
    crate::level0_bound::step(interp, heap, process);
    // ADR-031 I.2 (measuring build `gc-census`): the step's process, mode and own tags, until the
    // step returns.
    #[cfg(feature = "gc-census")]
    let _census = census_step::<M>(process);
    // ADR-037 H, C.3: `Interpreter::run_low_latency` attaches the domain for a quantum. Without it the freezes
    // before a primitive and a native step (B.2, D.3) would do nothing.
    debug_assert!(
        !M::LOW_LATENCY || heap.local_attached() == Some(process.pid),
        "process {} steps without its local domain",
        process.pid
    );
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
        // ADR-037 B.2 (slice WS-Y3): the on twin's native steps freeze first (`local_route`);
        // every other mode's call is the one before the switch.
        if M::LOW_LATENCY {
            return interp.step_native_low_latency(heap, process, fi, kind);
        }
        return interp.step_native::<M>(heap, process, fi, kind);
    }
    let (bytecodes, pc) = (process.frames[fi].bytecodes, process.frames[fi].pc as usize);
    // Slice WS-T0 (ADR-036 question 7 (b), D164 (7)): the fetch reads the bytecodes at their known
    // place (`fetch::CodePlaces`; located once per activation and after a round of the handshake,
    // `rt_bytes`'s answer), and the decode is inlined (`Instruction::decode_inline`, `decode`'s
    // answer). The slice ends here, before `exec` borrows the heap mutably.
    let (mut instruction, next) = match interp
        .code_places
        .fetch(heap, bytecodes)
        .map(|code| Instruction::decode_inline(code, pc))
    {
        Ok(Ok(decoded)) => decoded,
        Ok(Err(e)) => return Step::Error(VmError::Decode(e)),
        Err(e) => return Step::Error(e),
    };
    process.frames[fi].pc = next as u32;
    // ADR-031 I.2 (measuring build `gc-census`): the instruction's row of the census.
    #[cfg(feature = "gc-census")]
    mt_heap::gc_census::executes(instruction.opcode().mnemonic());
    // The measuring build `interp-stats` (slice WS-J0A): the bytecode by its opcode.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::bytecode(instruction.opcode());
    let ended = loop {
        match exec::<M>(interp, heap, process, fi, pc, instruction) {
            // One pass more and no second call, so that the instructions stay inlined here.
            Exec::ByName(entry) => match interp.variable_by_name(heap, process, fi, entry) {
                Ok(Some(slot)) => instruction = instruction.at_slot(slot),
                Ok(None) => return interp.field_removed(heap, process, fi, instruction),
                Err(e) => return Step::Error(e),
            },
            ended => break ended,
        }
    };
    match ended {
        Exec::Next | Exec::ByName(_) => {}
        Exec::Retry => process.frames[fi].pc = pc as u32,
        Exec::Wait(lease) => {
            process.frames[fi].pc = pc as u32;
            if let Some(step) = interp.wait_for_local_grant::<M>(heap, process, lease) {
                return step;
            }
            // No room to record the wait: the instruction is refused instead.
            process.frames[fi].pc = next as u32;
            let completion = match instruction {
                Instruction::StoreReceiverVariable(_) => FaultCompletion::Discard,
                Instruction::PopStoreReceiverVariable(_) => {
                    process.stack.pop();
                    FaultCompletion::Discard
                }
                _ => FaultCompletion::PushValue,
            };
            return interp.no_room_to_wait(heap, process, completion);
        }
        Exec::Turn => {
            process.frames[fi].pc = pc as u32;
            return interp.wait_for_turn(process);
        }
        Exec::HeldBack(mark) => {
            process.frames[fi].pc = pc as u32;
            return interp.wait_held_back(process, mark);
        }
        Exec::Attention => {
            process.frames[fi].pc = pc as u32;
            process.steps -= 1;
            #[cfg(feature = "gc-census")]
            mt_heap::gc_census::step_undone();
            return Step::Yield;
        }
        Exec::Level0Wait(slot) => {
            process.frames[fi].pc = pc as u32;
            return interp.level0_park(process, slot);
        }
        Exec::Level0Hold(id) => {
            process.frames[fi].pc = pc as u32;
            return interp.level0_park_checkpoint(process, id);
        }
        Exec::Control(step) => {
            // ADR-028 B.5, D.1 step 3 (slice WS-L2.1; WS-P6.4 moved it here from an arm of its own):
            // the chain was resolved before the instruction and closed, so the instruction is not
            // executed, its `pc` goes back to it and `Step::ModeSwitch` executes it again in the
            // `Level0` mode. Compiled away in every other mode (`M::CHAIN`).
            if M::CHAIN && std::mem::take(&mut interp.level0_chain_switch) {
                process.frames[fi].pc = pc as u32;
                process.steps -= 1;
                #[cfg(feature = "gc-census")]
                mt_heap::gc_census::step_undone();
            }
            return step;
        }
    }
    if std::mem::take(&mut interp.yield_requested) {
        return Step::Yield;
    }
    Step::Continue
}

/// The census's step (ADR-031 I.2; measuring build `gc-census`, slice WS-P8.1a): the process's pid,
/// the mode's name and the process's own tags — its home region's and its default allocation
/// lease's subdivision's —, for the census's kinds, until the answered guard drops.
#[cfg(feature = "gc-census")]
fn census_step<M: Mode>(process: &Process) -> mt_heap::gc_census::StepGuard {
    let mode = if M::CHAIN {
        "level0chain"
    } else if M::SPECULATIVE {
        "speculative"
    } else if M::LEVEL0 {
        "level0"
    } else if M::IN_ATTEMPT {
        "inattempt"
    } else {
        "plain"
    };
    let authority = &process.authority;
    let own = mt_heap::gc_census::Own {
        home: authority.has_home().then(|| authority.home_tag().0),
        default: match authority.default {
            Some(mt_authority::DefaultLease { sub: Some(sub), .. }) => Some(sub.tag().0),
            _ => None,
        },
    };
    mt_heap::gc_census::step_begins(mode, process.pid, own)
}

/// The attention poll of ADR-011 A.2 at sends and backward jumps: one relaxed load of the
/// worker's own word (a requested world stop, or the executor's stop).
#[inline(always)]
fn attention(heap: &Heap) -> bool {
    // The measuring build `interp-stats` (slice WS-J0A): a poll.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::count(crate::interp_stats::Counter::AttentionPolls);
    heap.attention() != 0
}

/// A safepoint: deliver external cancellation when unmasked (§8.2–8.3).
pub(crate) fn safepoint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Step> {
    // The measuring build `interp-stats` (slice WS-J0A): a safepoint's check.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::count(crate::interp_stats::Counter::Safepoints);
    if process.accept_cancellation() {
        return Some(interp.unwind(
            heap,
            process,
            Pending::Terminate(mt_process::Termination::Cancelled),
        ));
    }
    None
}

/// The safepoint where a wait resumes — a `Resend`, `ReExecute` or `Level0Checkpoint` frame on
/// top (ADR-011 B.2, B.4): a cancellation delivered here leaves the wait unperformed, so the
/// process first withdraws from everything it waited in ([`Interpreter::withdraw_wait`]), and then
/// the unwinding begins. It runs the first cleanup in this very step: an `ensure:` argument that is
/// no block is sent `value` there, and a primitive behind that may wait anew. Without a
/// cancellation it is [`safepoint`].
pub(crate) fn safepoint_at_wait(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Step> {
    if process.accept_cancellation() {
        interp.withdraw_wait(process);
        return Some(interp.unwind(
            heap,
            process,
            Pending::Terminate(mt_process::Termination::Cancelled),
        ));
    }
    None
}

/// Whether an attempt of restricted Level 0 lives in `process`'s table (ADR-022 D.6: the one
/// load every barrier and observation of the `Level0` mode pays while none does).
#[inline(always)]
fn level0_live(process: &Process) -> bool {
    process
        .level0
        .as_ref()
        .is_some_and(|table| table.live() != 0)
}

/// The `Level0` mode's resolution before an observing or barrier instruction (ADR-022 C.5, C.6,
/// E.1): `None` when every live slot in scope — the frames from index `from` up — is accepted
/// and its result substituted, so that the instruction proceeds and reads values; otherwise how
/// the instruction ends: abandoned by a rewind (the frame executes an earlier send inline), or
/// waiting for an outcome.
#[cold]
#[inline(never)]
fn level0_resolution(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    from: u32,
) -> Option<Exec> {
    match interp.level0_resolve(heap, process, from) {
        Resolution::Proceed => None,
        Resolution::Rewound => Some(Exec::Control(Step::Continue)),
        Resolution::Wait(slot) => Some(Exec::Level0Wait(slot)),
        Resolution::Hold(id) => Some(Exec::Level0Hold(id)),
    }
}

/// A barrier of the `Level0` mode (ADR-022 E.1 rows 8, 10, 11): every live slot resolved before
/// the instruction's first effect. Compiled away in every other mode. In the `Level0Chain` mode
/// (ADR-028 I.1) the chain is resolved — released or recovered — and the instruction executes
/// again in the `Level0` mode ([`chain_barrier`]).
#[inline(always)]
fn level0_barrier<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Exec> {
    if M::CHAIN {
        return Some(chain_barrier(interp, heap, process));
    }
    if M::LEVEL0 && level0_live(process) {
        level0_resolution(interp, heap, process, 0)
    } else {
        None
    }
}

/// A barrier of the `Level0Chain` mode (ADR-028 D.1, I.1; slice WS-L2.1): the whole chain resolved
/// before the instruction's first effect. Closed — every segment released —, the instruction
/// executes again in the `Level0` mode (`level0_chain_switch`, read by `step`'s `Exec::Control`
/// arm); a segment recovered, the frame stands at a rewind point and the instruction is abandoned
/// (`Step::ModeSwitch`); a callee without an outcome is waited for and a hold parks, as the
/// `Level0` mode's resolution does.
#[cold]
#[inline(never)]
fn chain_barrier(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process) -> Exec {
    use crate::level0_chain::ChainResolution as R;
    match interp.level0_chain_resolve(heap, process) {
        R::Closed | R::Again => {
            interp.level0_chain_switch = true;
            Exec::Control(Step::ModeSwitch)
        }
        R::Recovered => Exec::Control(Step::ModeSwitch),
        R::Wait(slot) => Exec::Level0Wait(slot),
        R::Hold(id) => Exec::Level0Hold(id),
    }
}

/// Whether `fault`, met by an access of the `Level0Chain` mode, is a barrier of the chain rather
/// than a fault of the program (ADR-028 B.4, B.5, C.2): a refusal meant for a transaction — the
/// chain's own [`crate::transactions::LEVEL0_CHAIN_BARRIER`] among them — or a read that could no
/// longer be made consistent. `false` in every other mode.
#[inline(always)]
fn chain_fault<M: Mode>(fault: AccessFault) -> bool {
    M::CHAIN
        && matches!(
            fault,
            AccessFault::TransactionEffect(_) | AccessFault::Conflict(_)
        )
}

/// [`chain_fault`] for a mode's fault.
#[inline(always)]
fn chain_mode_fault<M: Mode>(fault: &mt_authority::ModeFault) -> bool {
    M::CHAIN
        && matches!(
            fault,
            mt_authority::ModeFault::Conflict(_)
                | mt_authority::ModeFault::Access(AccessFault::TransactionEffect(_))
        )
}

/// The `Level0Chain` mode's resolution before a store of a deferred reference (ADR-028 H.1,
/// C.1): a managed store is no barrier in the chain, but a deferred reference never enters a heap
/// slot, so a store of one resolves the chain first. Compiled away in every other mode.
#[inline(always)]
fn chain_store<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Exec> {
    if M::CHAIN && process.stack.last().is_some_and(|o| o.is_deferred()) {
        Some(chain_barrier(interp, heap, process))
    } else {
        None
    }
}

/// An observation of the `Level0` mode (ADR-022 D.3): when one of the top `count` operands is a
/// deferred reference, every live slot is resolved first (C.6). Compiled away in every other mode.
#[inline(always)]
fn level0_operands<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    count: usize,
) -> Option<Exec> {
    if !(M::LEVEL0 && level0_live(process)) {
        return None;
    }
    let n = process.stack.len();
    if process.stack[n.saturating_sub(count)..]
        .iter()
        .any(|o| o.is_deferred())
    {
        if M::CHAIN {
            return Some(chain_barrier(interp, heap, process));
        }
        level0_resolution(interp, heap, process, 0)
    } else {
        None
    }
}

/// The `Speculative` mode's poll at its safepoints (ADR-022 C.4, I; H10 step 6): a moved code
/// epoch or the owner's drop request ends the attempt. Compiled away in every other mode.
#[inline(always)]
fn level0_poll<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Option<Exec> {
    if M::SPECULATIVE
        && let Some(cause) = interp.level0_poll(process)
    {
        return Some(Exec::Control(interp.level0_drop(heap, process, cause)));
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
    pc: usize,
    instruction: Instruction,
) -> Exec {
    use Instruction as I;
    let frame = process.frames[fi];
    let result: Result<Exec, VmError> = (|| match instruction {
        I::PushReceiverVariable(n) => {
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::BytecodeBarrierAccesses);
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
                // ADR-028 I.1 row 4: a wait inside the chain is a barrier.
                Err(Denied::Wait(_) | Denied::Turn | Denied::HeldBack(_)) if M::CHAIN => {
                    Ok(chain_barrier(interp, heap, process))
                }
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::HeldBack(mark)) => Ok(Exec::HeldBack(mark)),
                Err(Denied::Fault(f)) if chain_fault::<M>(f) => {
                    Ok(chain_barrier(interp, heap, process))
                }
                Err(Denied::Fault(f)) => {
                    // ADR-022 B.2 (slice WS-L1.1): inside a speculative attempt a sealed class-side
                    // slot — code metadata a modification rebinds, with the epoch compared first —
                    // is read plainly; a `var` one is shared storage, a guard; every other refusal
                    // of the guarded dispatch ends the attempt.
                    if M::SPECULATIVE {
                        if f == AccessFault::Guard
                            && interp.is_class_side_slot(heap, frame.receiver, n as usize)
                            && interp.is_sealed_class_side_slot(heap, frame.receiver, n as usize)
                        {
                            if interp.code_changed(process) {
                                return Ok(Exec::Control(interp.level0_drop(
                                    heap,
                                    process,
                                    mt_process::DropCause::Epoch,
                                )));
                            }
                            let v = rt_slot(heap, frame.receiver, n as usize)?;
                            process.stack.push(v);
                            return Ok(Exec::Next);
                        }
                        return Ok(Exec::Control(interp.raise_fault(
                            heap,
                            process,
                            f,
                            FaultCompletion::PushValue,
                        )));
                    }
                    if f == AccessFault::Ownership
                        && interp.is_class_side_slot(heap, frame.receiver, n as usize)
                    {
                        // ADR-029 A.2 (`level0-bound`): a `var` class-side slot is shared.
                        #[cfg(feature = "level0-bound")]
                        crate::level0_bound::note_class_side(interp.is_sealed_class_side_slot(
                            heap,
                            frame.receiver,
                            n as usize,
                        ));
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
                            Err(fault) if chain_mode_fault::<M>(&fault) => {
                                Ok(chain_barrier(interp, heap, process))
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
        I::PushReceiverVariableByName(entry) => Ok(Exec::ByName(entry)),
        I::StoreReceiverVariableByName(entry) | I::PopStoreReceiverVariableByName(entry) => {
            // ADR-022 E.1 row 10, as for a store by number, and here before the store may signal
            // that its variable is gone. The chain's stores are logged in place.
            if !M::CHAIN
                && let Some(e) = level0_barrier::<M>(interp, heap, process)
            {
                return Ok(e);
            }
            Ok(Exec::ByName(entry))
        }
        I::PushTemporary(n) => {
            let v = interp.read_temp(heap, process, fi, n as usize)?;
            process.stack.push(v);
            Ok(Exec::Next)
        }
        I::PushOuterTemporary { level, index } => {
            let ctx = interp.outer_context(heap, &frame, level)?;
            // ADR-029 A.2 (`level0-bound`): a mutable cell of a context older than the extent is
            // `o` for the activations it is older for; a manifest-named immutable binding is free.
            #[cfg(feature = "level0-bound")]
            {
                let readable =
                    interp.level0_outer_readable(heap, process, &frame, ctx, level, index);
                crate::level0_bound::outer_read(heap, process, ctx, readable);
            }
            // ADR-022 B.2 (slice WS-L1.1): inside a speculative attempt an outer temporary is
            // read only from a context the attempt materialised, or as an immutable binding the
            // block's manifest names (a block argument admitted by its manifest, C.1); a mutable
            // cell of the continuation's is a guard.
            if M::SPECULATIVE
                && !interp.level0_outer_readable(heap, process, &frame, ctx, level, index)
            {
                return Ok(Exec::Control(interp.level0_drop(
                    heap,
                    process,
                    mt_process::DropCause::Guard,
                )));
            }
            let v = rt_slot(heap, ctx, environment::NAMED_SLOTS + index as usize)?;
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
                // ADR-022 I: a speculative attempt is dropped, never retried.
                if M::SPECULATIVE {
                    return Ok(Exec::Control(interp.level0_drop(
                        heap,
                        process,
                        mt_process::DropCause::Epoch,
                    )));
                }
                return Ok(Exec::Control(interp.retry_attempt(
                    heap,
                    process,
                    RetryWait::None,
                )));
            }
            // A `var` binding is the shared location `Location::Binding`, under the binding's
            // own orec (ADR-019 D.1, D.7); a sealed one a plain load.
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::BytecodeBarrierAccesses);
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
                Err(Denied::Wait(_) | Denied::Turn | Denied::HeldBack(_)) if M::CHAIN => {
                    Ok(chain_barrier(interp, heap, process))
                }
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::HeldBack(mark)) => Ok(Exec::HeldBack(mark)),
                Err(Denied::Fault(f)) if chain_fault::<M>(f) => {
                    Ok(chain_barrier(interp, heap, process))
                }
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
            // ADR-022 E.1 row 8: a barrier of the continuation, a guard inside an attempt (B.2).
            if M::SPECULATIVE {
                return Ok(Exec::Control(interp.level0_drop(
                    heap,
                    process,
                    mt_process::DropCause::Guard,
                )));
            }
            if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            // ADR-029 A.2 (`level0-bound`): `g` on every activation on the side stack.
            #[cfg(feature = "level0-bound")]
            crate::level0_bound::guard_event();
            let view = interp.view_as::<M::Store>(heap, process, fi)?;
            process.stack.push(view);
            Ok(Exec::Next)
        }
        I::StoreReceiverVariable(n) | I::PopStoreReceiverVariable(n) => {
            // ADR-022 E.1 row 10: a managed store of the continuation resolves first. ADR-028 C.1,
            // I.1: in the chain it is logged in place (or buffered, a class-side `var` slot), a
            // deferred value resolving first.
            if M::CHAIN {
                if let Some(e) = chain_store::<M>(interp, heap, process) {
                    return Ok(e);
                }
            } else if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            let pops = matches!(instruction, I::PopStoreReceiverVariable(_));
            let value = peek(process)?;
            // No closure is ever this receiver (slice WS-K40, the administrator's decision D141):
            // a method is installed only in the class it was compiled for or a subclass, the
            // verifier bounds the index by that class's instance variables, and `BlockClosure`,
            // `IdentityObject` and `Object` declare none (`behaviorInstallMethod`).
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::BytecodeBarrierAccesses);
            // ADR-037 F.3 (slice WS-Y2): the store's post-write half in the mode's form.
            let accessed = write_slot_as::<_, M::Store>(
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
                Err(Denied::Wait(_) | Denied::Turn | Denied::HeldBack(_)) if M::CHAIN => {
                    Ok(chain_barrier(interp, heap, process))
                }
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::HeldBack(mark)) => Ok(Exec::HeldBack(mark)),
                Err(Denied::Fault(f)) if chain_fault::<M>(f) => {
                    Ok(chain_barrier(interp, heap, process))
                }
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
                        // ADR-029 A.2 (`level0-bound`): a store into a `var` class-side slot is `s`.
                        #[cfg(feature = "level0-bound")]
                        crate::level0_bound::note_class_side(false);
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
                        if let Err(fault) = &written
                            && chain_mode_fault::<M>(fault)
                        {
                            return Ok(chain_barrier(interp, heap, process));
                        }
                        // Before the value is popped: the instruction executes again.
                        if let Err(mt_authority::ModeFault::HeldBack(mark)) = written {
                            return Ok(Exec::HeldBack(mark));
                        }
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
            // ADR-022 D.2, E.1 row 10 (slice WS-L1.1): a materialised frame's temporaries live in
            // its heap `Context`, so a store into one is a managed store — a barrier, resolving
            // every live slot first: no deferred reference enters a heap slot, and a rewind finds
            // the temporaries as they were at the issue (the snapshot holds the stack's alone).
            if M::LEVEL0
                && frame.is_materialised()
                && let Some(e) = level0_barrier::<M>(interp, heap, process)
            {
                return Ok(e);
            }
            let value = peek(process)?;
            interp.write_temp_in::<M::Store>(heap, process, fi, n as usize, value)?;
            if matches!(instruction, I::PopStoreTemporary(_)) {
                process.stack.pop();
            }
            Ok(Exec::Next)
        }
        I::StoreOuterTemporary { level, index } | I::PopStoreOuterTemporary { level, index } => {
            // ADR-022 E.1 row 10. ADR-028 C.1: in the chain an older context's slot is logged in
            // place, a deferred value resolving first.
            if M::CHAIN {
                if let Some(e) = chain_store::<M>(interp, heap, process) {
                    return Ok(e);
                }
            } else if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            let pops = matches!(instruction, I::PopStoreOuterTemporary { .. });
            let value = peek(process)?;
            let ctx = interp.outer_context(heap, &frame, level)?;
            // ADR-029 A.2 (`level0-bound`): a store into a context older than the extent.
            #[cfg(feature = "level0-bound")]
            crate::level0_bound::outer_write(heap, process, ctx);
            let slot = environment::NAMED_SLOTS + index as usize;
            // C.3: a store into an older `Context` — the defining context of the `atomic:` block
            // or of a block created before the attempt — is undo-logged like an object slot,
            // through the mode (ADR-019 C.11); the attempt's own contexts need nothing, since a
            // discard takes them away. With `Plain` the trusted store.
            let stored = rt_set_owned_slot::<_, M::Store>(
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
                Err(f) if chain_fault::<M>(f) => {
                    return Ok(chain_barrier(interp, heap, process));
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
            // ADR-022 E.1 row 10. ADR-028 C.2: in the chain a `var` binding's value is buffered, a
            // deferred value resolving first.
            if M::CHAIN {
                if let Some(e) = chain_store::<M>(interp, heap, process) {
                    return Ok(e);
                }
            } else if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            let pops = matches!(instruction, I::PopStoreGlobal(_));
            let value = peek(process)?;
            let binding = rt_slot(heap, frame.code, method::LITERALS_START + n as usize)?;
            // A `var` binding takes the value through the mode under its own orec, validated for
            // repeated sharing first (ADR-019 D.1, D.4, D.7); a sealed one refuses (ADR-014).
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::BytecodeBarrierAccesses);
            let accessed = write_binding_as::<_, M::Store>(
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
                Err(Denied::Wait(_) | Denied::Turn | Denied::HeldBack(_)) if M::CHAIN => {
                    Ok(chain_barrier(interp, heap, process))
                }
                Err(Denied::Wait(lease)) => Ok(Exec::Wait(lease)),
                Err(Denied::Turn) => Ok(Exec::Turn),
                Err(Denied::HeldBack(mark)) => Ok(Exec::HeldBack(mark)),
                Err(Denied::Fault(f)) if chain_fault::<M>(f) => {
                    Ok(chain_barrier(interp, heap, process))
                }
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
            // As `StoreTemporary` (E.1 row 10 for a materialised frame).
            if M::LEVEL0
                && frame.is_materialised()
                && let Some(e) = level0_barrier::<M>(interp, heap, process)
            {
                return Ok(e);
            }
            let value = pop(process)?;
            interp.write_temp_in::<M::Store>(heap, process, fi, n as usize, value)?;
            Ok(Exec::Next)
        }
        I::Send { selector, arity } => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(e) = level0_poll::<M>(interp, heap, process) {
                return Ok(e);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            // ADR-022 D.3: the receiver and every argument resolve before the lookup.
            if let Some(e) = level0_operands::<M>(interp, heap, process, arity as usize + 1) {
                return Ok(e);
            }
            let selector = rt_slot(heap, frame.code, method::LITERALS_START + selector as usize)?;
            // The measuring build `interp-stats` (slice WS-J0A): the send and its site.
            #[cfg(feature = "interp-stats")]
            {
                crate::interp_stats::count(crate::interp_stats::Counter::BytecodeSends);
                let below = process.stack.len().checked_sub(1 + arity as usize);
                if let Some(&receiver) = below.and_then(|k| process.stack.get(k)) {
                    crate::interp_stats::site(heap, frame.bytecodes, pc, receiver);
                }
            }
            if M::LEVEL0 {
                // ADR-022 C.1: a candidate send at its site.
                let site = SendSite {
                    frame: fi,
                    pc: pc as u32,
                };
                return Ok(Exec::Control(interp.send_at::<M>(
                    heap,
                    process,
                    selector,
                    arity as usize,
                    None,
                    Some(site),
                )));
            }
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
            if let Some(e) = level0_poll::<M>(interp, heap, process) {
                return Ok(e);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            if let Some(e) = level0_operands::<M>(interp, heap, process, arity as usize + 1) {
                return Ok(e);
            }
            let selector = rt_slot(heap, frame.code, method::LITERALS_START + selector as usize)?;
            // The measuring build `interp-stats` (slice WS-J0A): the send and its site.
            #[cfg(feature = "interp-stats")]
            {
                crate::interp_stats::count(crate::interp_stats::Counter::BytecodeSends);
                let below = process.stack.len().checked_sub(1 + arity as usize);
                if let Some(&receiver) = below.and_then(|k| process.stack.get(k)) {
                    crate::interp_stats::site(heap, frame.bytecodes, pc, receiver);
                }
            }
            let home_method = match frame.kind {
                FrameKind::Block => rt_slot(heap, frame.code, block::HOME_METHOD)?,
                _ => frame.code,
            };
            let class = rt_slot(heap, home_method, method::CLASS)?;
            let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
            let lookup_class = if superclass.is_null() || superclass == interp.nil {
                interp.rootless_super(heap, process, selector, arity as usize)?
            } else {
                Some(superclass)
            };
            if M::LEVEL0 {
                let site = SendSite {
                    frame: fi,
                    pc: pc as u32,
                };
                return Ok(Exec::Control(interp.send_at::<M>(
                    heap,
                    process,
                    selector,
                    arity as usize,
                    lookup_class,
                    Some(site),
                )));
            }
            Ok(Exec::Control(interp.send_in::<M>(
                heap,
                process,
                selector,
                arity as usize,
                lookup_class,
            )))
        }
        I::SendSpecial(s) => {
            if attention(heap) {
                return Ok(Exec::Attention);
            }
            if let Some(e) = level0_poll::<M>(interp, heap, process) {
                return Ok(e);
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
                // The measuring build `interp-stats` (slice WS-J0A): the fast path.
                #[cfg(feature = "interp-stats")]
                crate::interp_stats::count(crate::interp_stats::Counter::SpecialFast);
                process.stack.truncate(n - 2);
                process.stack.push(v);
                return Ok(Exec::Next);
            }
            // The measuring build `interp-stats` (slice WS-J0A): the fallback send and its site.
            #[cfg(feature = "interp-stats")]
            {
                crate::interp_stats::count(crate::interp_stats::Counter::SpecialSlow);
                crate::interp_stats::site(heap, frame.bytecodes, pc, a);
            }
            // ADR-022 D.3: the fast path takes no deferred operand (it is neither a SmallInteger
            // nor an immediate; two equal words are identical whatever they resolve to), so the
            // slow path resolves.
            if let Some(e) = level0_operands::<M>(interp, heap, process, 2) {
                return Ok(e);
            }
            // D190: `==` and `~~` are the runtime's, answered for every receiver before any
            // lookup (`Interpreter::identity_send`, which `send_at` asks for every other send of
            // either): after the attempt's code-epoch test, as `send_at` makes it (a change takes
            // the send, which retries or drops the attempt), on the operands as the resolution of
            // Level 0 left them.
            if matches!(
                s,
                SpecialSelector::Identical | SpecialSelector::NotIdentical
            ) && !(M::IN_ATTEMPT && interp.code_changed(process))
            {
                let (a, b) = (process.stack[n - 2], process.stack[n - 1]);
                if let Some(v) = interp
                    .identity_answer(heap, a, b, s == SpecialSelector::NotIdentical)
                    .map_err(|e| VmError::comparison(heap, e))?
                {
                    process.stack.truncate(n - 2);
                    process.stack.push(interp.boolean(v));
                    return Ok(Exec::Next);
                }
            }
            // `=` and `~=` of any other pair go on to the send, where the branches decide before
            // the lookup (§1.7.4; `Interpreter::equality_send`): the fast path above answers two
            // SmallIntegers alone, both of them values.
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
            // ADR-022 D.3: a deferred operand of a conditional jump is observed.
            if let Some(e) = level0_operands::<M>(interp, heap, process, 1) {
                return Ok(e);
            }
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
            if let Some(e) = level0_poll::<M>(interp, heap, process) {
                return Ok(e);
            }
            if let Some(step) = safepoint(interp, heap, process) {
                return Ok(Exec::Control(step));
            }
            // B.10 (WS-T1.3): a loop of inlined special selectors never sends, so inside an
            // attempt its backward jump compares the code epoch; a change retries the attempt
            // (a speculative attempt's poll above dropped it already, ADR-022 I).
            if M::IN_ATTEMPT && !M::SPECULATIVE && interp.code_changed(process) {
                return Ok(Exec::Control(interp.retry_attempt(
                    heap,
                    process,
                    RetryWait::None,
                )));
            }
            // ADR-028 B.5, C.3: the chain's backward jump that finds the code epoch moved resolves
            // at once — its unreleased segments are recovered.
            if M::CHAIN && interp.level0_chain_epoch_moved(process) {
                return Ok(chain_barrier(interp, heap, process));
            }
            process.frames[fi].pc -= u32::from(d);
            Ok(Exec::Next)
        }
        I::ReturnMethod | I::ReturnBlock => {
            // ADR-022 D.5, E.1 rows 9 and 14: the issuing frame's return resolves its live slots
            // first (a turn's entry's return ends the turn's attempts).
            if M::LEVEL0
                && level0_live(process)
                && process
                    .level0
                    .as_ref()
                    .is_some_and(|table| table.has_live_issuer_from(fi as u32))
            {
                // ADR-028 D.1: under the chain the issuing frame's return resolves the whole chain
                // — a later segment is released only after every earlier one.
                if M::CHAIN {
                    return Ok(chain_barrier(interp, heap, process));
                }
                if let Some(e) = level0_resolution(interp, heap, process, fi as u32) {
                    return Ok(e);
                }
            }
            let v = pop(process)?;
            Ok(Exec::Control(interp.return_from_top(heap, process, v)))
        }
        I::ReturnNonLocal => {
            // ADR-022 E.1 row 9: a non-local return resolves every live slot first.
            if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            let value = pop(process)?;
            match interp.home_status(heap, process, frame.home)? {
                HomeStatus::Live(home) => {
                    // ADR-029 A.2 (`level0-bound`): the activations above the home are left.
                    #[cfg(feature = "level0-bound")]
                    if let Some(index) = process.live_index(home) {
                        crate::level0_bound::non_local_return(process, index);
                    }
                    Ok(Exec::Control(
                        interp.begin_return(heap, process, home, value),
                    ))
                }
                // ADR-022 B.2: a non-local return whose home lies outside the attempt is a guard.
                HomeStatus::Dead | HomeStatus::Foreign if M::SPECULATIVE => Ok(Exec::Control(
                    interp.level0_drop(heap, process, mt_process::DropCause::Guard),
                )),
                HomeStatus::Dead | HomeStatus::Foreign => Ok(Exec::Control(
                    interp.invalid_return(heap, process, frame.home),
                )),
            }
        }
        I::CreateBlock { block, copied } => {
            if copied != 0 {
                return Err(VmError::CopiedValuesUnsupported);
            }
            // ADR-022 E.1 row 11, D.2: creating a block materialises the frame — its temporaries
            // move into a heap `Context` — so every live slot resolves first.
            if let Some(e) = level0_barrier::<M>(interp, heap, process) {
                return Ok(e);
            }
            let closure = interp.create_block_in::<M::Store>(heap, process, fi, block as usize)?;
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
    // ADR-022 B.2: a non-boolean jump inside a speculative attempt signals: the attempt drops.
    if M::SPECULATIVE {
        let _ = value;
        return interp.level0_drop(heap, process, mt_process::DropCause::Exception);
    }
    // ADR-029 A.2 (`level0-bound`): a signal.
    #[cfg(feature = "level0-bound")]
    crate::level0_bound::guard_event();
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

/// The SmallInteger, Float and identity fast paths of `sendSpecial`; `None` falls back to a send.
fn special_fast_path(interp: &Interpreter, s: SpecialSelector, a: Oop, b: Oop) -> Option<Oop> {
    use SpecialSelector as S;
    match s {
        S::Identical | S::NotIdentical => {
            let identical = identity_fast(a, b, interp.nil)?;
            Some(interp.boolean(identical == (s == S::Identical)))
        }
        _ => {
            let (Some(x), Some(y)) = (a.small_integer_value(), b.small_integer_value()) else {
                return float_fast_path(interp, s, a, b);
            };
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

/// `sendSpecial` on two Floats in the reference itself, or on one and a SmallInteger (slice WS-SP5), as
/// the methods of `Float` and `Integer` answer it: a program that saves one of these anew is not asked,
/// as it is not for two SmallIntegers. An immediate is never NaN nor an infinity, so the order of two
/// `f64`s is §1.8.4's. A SmallInteger in an arithmetic operation becomes the nearest Float, as `asFloat`
/// makes it; in a comparison it counts exactly, and from 2⁵³ on, where not every integer is a Float,
/// the send compares. A result that no immediate holds is made by the send.
fn float_fast_path(interp: &Interpreter, s: SpecialSelector, a: Oop, b: Oop) -> Option<Oop> {
    use SpecialSelector as S;
    let arithmetic = matches!(s, S::Plus | S::Minus | S::Times | S::Divide);
    let number = |o: Oop| {
        o.small_float_value().or_else(|| {
            let v = o.small_integer_value()?;
            (arithmetic || (-(1 << 53)..1 << 53).contains(&v)).then_some(v as f64)
        })
    };
    let (x, y) = (number(a)?, number(b)?);
    match s {
        S::Plus => Oop::small_float(x + y),
        S::Minus => Oop::small_float(x - y),
        S::Times => Oop::small_float(x * y),
        S::Divide => Oop::small_float(x / y),
        S::Less => Some(interp.boolean(x < y)),
        S::Greater => Some(interp.boolean(x > y)),
        S::LessOrEqual => Some(interp.boolean(x <= y)),
        S::GreaterOrEqual => Some(interp.boolean(x >= y)),
        S::Equal => Some(interp.boolean(x == y)),
        S::NotEqual => Some(interp.boolean(x != y)),
        S::IntegerDivide | S::Modulo | S::Identical | S::NotIdentical => None,
    }
}

/// The identity fast path of `sendSpecial ==` and `~~`: whether `a == b` without a send, or
/// `None` for the slow path. Equal words are always identical; two different immediates are always
/// different; and since the administrator's decision D190 nil is different from every other
/// immediate or reference: no class answers `==` itself (the runtime answers it before any
/// lookup) and no second `UndefinedObject` exists (`basicNew` refuses one, copies answer nil
/// itself, an image carrying one is refused), so `Interpreter::identical` would answer false. Any
/// other pair with a reference, and the null word or a deferred reference, takes the slow path,
/// which asks `Interpreter::identical` (representation identity for completed values, §1.1;
/// ADR-004's and ADR-036's notes of slice WS-K93). The JIT's templates answer the same pairs
/// (`mt-jit`'s `special_model`).
fn identity_fast(a: Oop, b: Oop, nil: Oop) -> Option<bool> {
    if a == b {
        Some(true)
    } else if ((a.is_immediate() || a == nil) && (b.is_immediate() || b == nil))
        || (a == nil && b.is_reference())
        || (b == nil && a.is_reference())
    {
        Some(false)
    } else {
        None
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

#[cfg(test)]
mod tests {
    use super::identity_fast;
    use mt_core::Oop;

    /// The identity fast path (D190; slice WS-K93) over every kind of operand, in both orders:
    /// equal words identical; two immediates, and nil against any immediate or reference, not;
    /// every other pair — two references neither nil, the null word, a deferred word — the slow
    /// path, which asks `Interpreter::identical` (and resolves a deferred word first in Level 0).
    #[test]
    fn the_identity_fast_path_answers_nil_against_everything_but_a_deferred_or_null_word() {
        let nil = Oop::from_raw(0x1_0010);
        let (r1, r2) = (Oop::from_raw(0x2_0000), Oop::from_raw(0x2_0040));
        let immediates = [
            Oop::small_integer(0).unwrap(),
            Oop::small_integer(-7).unwrap(),
            Oop::small_integer(Oop::SMALL_INTEGER_MAX).unwrap(),
            Oop::character(65).unwrap(),
        ];
        let (null, d1, d2) = (Oop::NULL, Oop::deferred(0, 1), Oop::deferred(3, 9));
        let all = [&immediates[..], &[nil, r1, r2, null, d1, d2]].concat();
        for &a in &all {
            assert_eq!(identity_fast(a, a, nil), Some(true), "{a:?}");
        }
        for &x in immediates.iter().chain([r1, r2].iter()) {
            assert_eq!(identity_fast(nil, x, nil), Some(false), "nil == {x:?}");
            assert_eq!(identity_fast(x, nil, nil), Some(false), "{x:?} == nil");
        }
        for (i, &a) in immediates.iter().enumerate() {
            for (j, &b) in immediates.iter().enumerate() {
                if i != j {
                    assert_eq!(identity_fast(a, b, nil), Some(false), "{a:?} == {b:?}");
                }
            }
        }
        for slow in [null, d1, d2] {
            for &x in &all {
                if x != slow {
                    assert_eq!(identity_fast(slow, x, nil), None, "{slow:?} == {x:?}");
                    assert_eq!(identity_fast(x, slow, nil), None, "{x:?} == {slow:?}");
                }
            }
        }
        for (a, b) in [(r1, r2), (r2, r1), (r1, immediates[0]), (immediates[3], r2)] {
            assert_eq!(identity_fast(a, b, nil), None, "{a:?} == {b:?}");
        }
    }
}
