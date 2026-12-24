//! The exception primitives (`corpus/PRIMITIVES.md` "Exceptions and unwinding"); the machinery
//! lives in [`crate::unwind`].

use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{Marker, Pending, Process};

use super::{PrimCall, PrimResult};
use crate::transactions::Mode;
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// `Exception >> signal`, in mode `M` (ADR-019 C.1, C.11): the row's `fun` is the `Plain`
/// instantiation, its `fun_in_attempt` the `InAttempt` one, whose store of the signal context
/// goes through the attempt's mode (`Interpreter::begin_signal`).
pub fn exception_signal<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_signal::<M>(heap, process, call))
}

/// `Exception >> return:`.
pub fn exception_return(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let value = call.arg(process, 0);
    let Some(activation) = process.find_handler(call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::HandlerReturn {
            handler: activation.handler,
            value,
        },
    )))
}

/// `Exception >> retry`.
pub fn exception_retry(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(activation) = process.find_handler(call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::Retry {
            handler: activation.handler,
            block: Oop::NULL,
        },
    )))
}

/// `Exception >> retryUsing:`.
pub fn exception_retry_using(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let block = call.arg(process, 0);
    let Some(activation) = process.find_handler(call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::Retry {
            handler: activation.handler,
            block,
        },
    )))
}

/// `Exception >> primResume:` and, by arity, `Exception >> primRefuseIfReconstructed` (ADR-019
/// L.5). A reconstructed exception has no resumption authority, so both signal before any effect,
/// by the kind its record carries (`Interpreter::non_resumable_kind`): `TransactionBoundaryError`
/// for one reconstructed at a transaction's abort boundary — the signal point it would resume
/// was discarded with the attempt (§18.3) — and `ProtectedSemanticsError` for one reconstructed
/// from a failure description (ADR-011 F.3; F-34.3-185). A `TransactionFailure` (exactly that
/// class) without a record is of the boundary kind by its class: the runtime creates it only at
/// an abort boundary — the descriptive delivery, the reservation delivered under exhaustion,
/// which therefore needs no record and so no allocation (L.6–L.7). Otherwise `primResume:`
/// resumes and `primRefuseIfReconstructed` fails into its body, which answers nil:
/// `Exception >> resume:` sends it before it consults `isResumable`, so resuming an `Error`
/// reconstructed at a boundary reports the boundary rather than its non-resumability.
pub fn exception_resume(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    resume(interp, heap, process, call, false)
}

/// `Exception >> primResumeEvaluating: aBlock` (slice WS-L1a; ANSI's `resignalAs:`, §5.5.4): the
/// unwind of `exceptionResume` to the receiver's signal environment — the frames above its
/// `HandlerRun` frame dropped, their `ensure:` and `ifCurtailed:` blocks run —, then the
/// `HandlerRun` frame dropped too, its handler re-armed, and `aBlock` evaluated in its place, so
/// that the block's value is the value of the waiting `signal` (or `outer`). Refuses a
/// reconstruction as `exceptionResume` does; does not ask `isResumable` (ANSI's `resignalAs:`
/// applies to any exception). Fails outside an active handler of the receiver.
pub fn exception_resume_evaluating(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    resume(interp, heap, process, call, true)
}

/// `exceptionResume` and `exceptionResumeEvaluating`.
fn resume(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    evaluate: bool,
) -> Out {
    let receiver = call.receiver(process);
    let kind = interp.non_resumable_kind(receiver).or_else(|| {
        interp
            .is_instance_of_well_known(
                heap,
                receiver,
                mt_core::layout::well_known_classes::TRANSACTION_FAILURE,
            )
            .then_some(crate::NonResumable::Boundary)
    });
    if let Some(kind) = kind {
        let (class, message) = match kind {
            crate::NonResumable::Boundary => (
                crate::placeholders::global_names::TRANSACTION_BOUNDARY_ERROR,
                "an exception reconstructed at a transaction's abort boundary cannot be resumed: its signal point was discarded with the aborted attempt",
            ),
            crate::NonResumable::Reconstructed => (
                crate::placeholders::global_names::PROTECTED_SEMANTICS_ERROR,
                "a reconstructed exception cannot be resumed",
            ),
        };
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                class,
                message,
                mt_process::FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    if call.arity == 0 {
        return Ok(PrimResult::Fail);
    }
    let value = call.arg(process, 0);
    let Some(activation) = process.find_handler(receiver) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::Resume {
            run: activation.run,
            value,
            evaluate,
        },
    )))
}

/// `Exception >> enclosingHandlerSelectors` (slice WS-L1a; ANSI's `isNested`, §5.5.4): the
/// exception selectors of the handler frames below the receiver's active handler that its `outer`
/// search would ask, innermost first, as a read-only Array — the walk of the search itself
/// (`Interpreter::step_handler_search`; `Process::live_frames_below`), stopping where the search
/// stops for this exception: at a transaction's or a layer's abort boundary and at a task scope's
/// boundary for an `Error` (ADR-019 L.1, ADR-018 E.6). Fails when the receiver has no active handler. Reads the frames only: no
/// `handles:` runs here, the corpus asks each selector.
pub fn exception_enclosing_selectors(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let exception = call.receiver(process);
    let Some(handler) = process
        .find_handler(exception)
        .and_then(|activation| process.live_index(activation.handler))
    else {
        return Ok(PrimResult::Fail);
    };
    let is_error = interp.is_error(heap, exception);
    let mut selectors = Vec::new();
    for i in process.live_frames_below(handler) {
        match process.frames[i].marker {
            Marker::Handler { active: false } => {
                selectors.push(interp.read_temp(heap, process, i, 0)?);
            }
            Marker::AbortBoundary => break,
            Marker::ScopeBoundary if is_error => break,
            _ => {}
        }
    }
    let record = super::ownership::read_only_record(interp, heap, process, &selectors)?;
    Ok(PrimResult::Return(record))
}

/// `Exception >> outer`.
pub fn exception_outer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_outer(heap, process, call))
}

/// `Exception >> outer` inside a transaction's attempt, the row's `fun_in_attempt` (ADR-019 L.1,
/// the `outer`/`pass` bullet; §18.2; WS-T1.3): an attempt entered in a handler block may send
/// `outer` — or `pass`, which reaches it — to the exception that handler handles; the search
/// would continue from the handler's `on:do:` frame, below the boundary, never meet the marker,
/// and run outside handlers' predicates and blocks on the attempt's tentative state ("an outside
/// handler must never execute against the aborting scope's tentative state"). Such an exception —
/// its active handler frame below the attempt's boundary frame — is therefore refused, before
/// effect, with `TransactionEffectError` inside the attempt: code that means to forward it does so
/// after `atomic:` returns. Its `return:`, `retry`, `retryUsing:` and `resume:` stay transfers out
/// of the attempt, which commit (B.5). An exception handled inside the attempt goes on as outside
/// ([`exception_outer`]): a forwarded `Warning` or `Notification` then crosses (L.1).
///
/// **The same rule at a layer's boundary** (ADR-020 G.4, T3.1's open item 7, decided by slice
/// WS-X2.1; §20.14: "handlers established inside the block are in scope under §18.1; handlers
/// outside it are across the child's abort boundary"; §18.2; D33): the boundary that counts is
/// the **innermost open abort boundary** — the innermost `atomicNested:` layer's `NestedBoundary`
/// frame while a layer is open, else the attempt's (a family member's `ChildBoundary` for a
/// member, below which its own process has no handler). A layer entered in a handler block of the
/// enclosing attempt that forwards that handler's exception would run the enclosing attempt's
/// handlers — across the layer's boundary — on the layer's tentative state, so it is refused
/// alike, inside the layer, where its handlers may handle the refusal or let it cross as the
/// layer's failure; the layer's merge or discard comes first, and the code forwards after
/// `atomicNested:` returns. A `return:`, `retry`, `retryUsing:` or `resume:` of such an exception
/// is a transfer out of the layer, which merges it (G.3).
pub fn exception_outer_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let exception = call.receiver(process);
    let (boundary, layered) = process.attempt.as_ref().map_or((None, false), |attempt| {
        let frame = attempt
            .layers
            .last()
            .map_or(attempt.boundary, |layer| layer.boundary);
        (process.live_index(frame), !attempt.layers.is_empty())
    });
    let handler = process
        .find_handler(exception)
        .and_then(|activation| process.live_index(activation.handler));
    if let (Some(boundary), Some(handler)) = (boundary, handler)
        && handler < boundary
    {
        let message = if layered {
            "outer or pass of an exception whose handler lies below an atomicNested: layer's abort boundary: refused inside the layer, so that no handler across the layer's boundary runs on its tentative state (ADR-020 G.4, ADR-019 L.1; §20.14, §18.2); forward it after atomicNested: returns"
        } else {
            "outer or pass of an exception whose handler lies below the transaction's abort boundary: refused inside the transaction, so that no outside handler runs on its tentative state (ADR-019 L.1; §18.2); forward it after atomic: returns"
        };
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                crate::placeholders::global_names::TRANSACTION_EFFECT_ERROR,
                message,
                mt_process::FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    exception_outer(interp, heap, process, call)
}

/// `Error >> defaultAction`: report and terminate the process after its cleanups (§8.3). The
/// report hands the exception's `messageText` to the host, so the process must be able to read
/// the exception (§4.1, ADR-002). Another principal's exception, reached through a retained
/// alias, signals `OwnershipError` at the send instead, before anything is reported or
/// terminated.
pub fn unhandled_exception(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let exception = call.receiver(process);
    if exception.is_reference()
        && let Err(f) = crate::local_grants::resolve_object_of(
            interp,
            heap,
            process,
            exception,
            mt_authority::Access::Read,
        )
    {
        return Ok(super::fault(interp, heap, process, call, f));
    }
    Ok(PrimResult::Control(
        interp.unhandled(heap, process, exception),
    ))
}
