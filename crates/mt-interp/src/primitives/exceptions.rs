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
    let handler = activation.handler;
    let pending = Pending::HandlerReturn { handler, value };
    complete(interp, heap, process, call, pending)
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
    let handler = activation.handler;
    let block = Oop::NULL;
    complete(
        interp,
        heap,
        process,
        call,
        Pending::Retry { handler, block },
    )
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
    let handler = activation.handler;
    complete(
        interp,
        heap,
        process,
        call,
        Pending::Retry { handler, block },
    )
}

/// Begins `pending`, the completion of a handler (§5.5.5). Where it leaves a transaction or a layer
/// that the handler has entered, what it carries is extracted first, for all of them at once, and
/// the scopes are abandoned on the way (§18.5; `Interpreter::extract_operand`). What cannot leave
/// them is refused here, before anything has unwound: `TransactionBoundaryError`.
fn complete(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    pending: Pending,
) -> Out {
    match interp.extract_operand(heap, process, pending)? {
        Some(pending) => Ok(PrimResult::Control(interp.unwind(heap, process, pending))),
        None => Ok(refuse(
            interp,
            heap,
            process,
            call,
            crate::placeholders::global_names::TRANSACTION_BOUNDARY_ERROR,
            "an object that the abandoned transaction allocated cannot leave it with a handler completion: it is discarded with the transaction (§18.5, §19.5); complete the transaction first, or pass a value",
        )),
    }
}

/// Signals `class` with `message` at the send `call`, before any effect of it.
fn refuse(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    class: &'static str,
    message: &str,
) -> PrimResult {
    process.stack.truncate(call.base - 1);
    let completion = mt_process::FaultCompletion::PushValue;
    match interp.signal_named(heap, process, class, message, completion) {
        Some(step) => PrimResult::Control(step),
        None => PrimResult::Fail,
    }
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
        return Ok(refuse(interp, heap, process, call, class, message));
    }
    if call.arity == 0 {
        return Ok(PrimResult::Fail);
    }
    let value = call.arg(process, 0);
    let Some(activation) = process.find_handler(receiver) else {
        return Ok(PrimResult::Fail);
    };
    let pending = Pending::Resume {
        run: activation.run,
        value,
        evaluate,
    };
    complete(interp, heap, process, call, pending)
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

/// `Exception >> outer`, which `pass` sends: the search goes on with the handlers that enclose the
/// one that forwards. Inside a transaction or a layer which that handler has entered, the exception
/// crosses the scope's boundary first, and its reconstruction goes to the same handlers (§18.5):
/// none of them runs on the tentative state, and `outer` does not return.
///
/// An exception of which no handler is running has no search to continue: `CannotReturn`, as its
/// other completions signal it from the corpus (`Exception >> signalNotActive:`; §5.5.6). The
/// method's body, the default action, runs for a search that found no handler.
pub fn exception_outer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_outer(heap, process, call))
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
