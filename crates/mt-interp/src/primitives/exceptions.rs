//! The exception primitives (`corpus/PRIMITIVES.md` "Exceptions and unwinding"); the machinery
//! lives in [`crate::unwind`].

use mt_core::Oop;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::{FaultCompletion, Marker, NativeKind, Pending, Process, SearchBy};

use super::{PrimCall, PrimResult};
use crate::placeholders::global_names;
use crate::runtime::small;
use crate::transactions::Mode;
use crate::unwind::{RESTART_BLOCK, RESTART_DECLARATION, RESTART_NAME, RESTART_REPORT};
use crate::{Interpreter, NonResumable, VmError};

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

/// Begins `pending`, the completion of a handler (§5.5.5) or the choice of the standard restart.
/// Where it leaves a transaction or a layer that the handler has entered, what it carries is
/// extracted first, for all of them at once, and the scopes are abandoned on the way (§18.5;
/// `Interpreter::extract_operand`). What cannot leave them is refused here, before anything has
/// unwound: `TransactionBoundaryError`.
fn complete(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    pending: Pending,
) -> Out {
    match interp.extract_operand(heap, process, pending)? {
        Some(pending) => Ok(PrimResult::Control(interp.unwind(heap, process, pending))),
        None => Ok(refuse_discarded(interp, heap, process, call)),
    }
}

/// Refuses a transfer that carries what the transactions it leaves discard.
fn refuse_discarded(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> PrimResult {
    let class = global_names::TRANSACTION_BOUNDARY_ERROR;
    let message = "an object that the abandoned transaction allocated cannot leave it with a handler completion or a restart's arguments: it is discarded with the transaction (§18.5, §19.5); complete the transaction first, or pass a value";
    refuse(interp, heap, process, call, class, message)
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
/// resumes, and without an argument the primitive answers nil while the receiver is signalled in
/// this process and else runs the body, that of `primRefuseIfReconstructed` answering nil too. Two
/// methods of the same arity signal `CannotReturn` there. `primRequireSignalToResume` is what
/// `Exception >> resume:` sends before it asks whether the signal can be resumed, so resuming an
/// `Error` reconstructed at a boundary reports the boundary rather than its non-resumability.
/// `RestartOffered >> requireSignal` refuses what `primResume:` would, before an answer takes
/// effect (ADR-041 J.2). Without an argument nothing is allocated.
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
/// signal's frame dropped, their `ensure:` and `ifCurtailed:` blocks run —, then that
/// frame dropped too, its handler re-armed, and `aBlock` evaluated in its place, so
/// that the block's value is the value of the waiting `signal` (or `outer`). Refuses a
/// reconstruction as `exceptionResume` does; does not ask `isResumable` (ANSI's `resignalAs:`
/// applies to any exception). Fails while no handler of the receiver is running, its default action
/// included: re-signaling is defined relative to the handler that performs it (§5.5.5).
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
    if let Some(kind) = interp.refuses_resumption(heap, call.receiver(process)) {
        let (class, message) = match kind {
            NonResumable::Boundary => (
                global_names::TRANSACTION_BOUNDARY_ERROR,
                "an exception reconstructed at a transaction's abort boundary cannot be resumed: its signal point was discarded with the aborted attempt",
            ),
            NonResumable::Reconstructed => (
                global_names::PROTECTED_SEMANTICS_ERROR,
                "a reconstructed exception cannot be resumed",
            ),
        };
        return Ok(refuse(interp, heap, process, call, class, message));
    }
    // Without an argument the primitive only asks: nil while the receiver is signalled here.
    if call.arity == 0 {
        let signal = process.signal_of(call.receiver(process));
        return Ok(signal.map_or(PrimResult::Fail, |_| PrimResult::Return(interp.nil)));
    }
    // `resume:` needs the signal alone, a re-signal the handler that performs it (§5.5.5).
    if evaluate && process.find_handler(call.receiver(process)).is_none() {
        return Ok(PrimResult::Fail);
    }
    answer_signal(interp, heap, process, call, evaluate)
}

/// Signals an instance of the global class `class` at the send of the primitive, before effect.
fn refuse(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    class: &str,
    message: &str,
) -> PrimResult {
    process.stack.truncate(call.base - 1);
    match interp.signal_named(heap, process, class, message, FaultCompletion::PushValue) {
        Some(step) => PrimResult::Control(step),
        None => PrimResult::Fail,
    }
}

/// The unwind to the receiver's signal (§5.5.5, `Process::signal_of`), whose expression has the
/// first argument as its value, or with `evaluate` what that block answers there: a re-signal, which is
/// that of the handler which performs it (`Process::signal_handled`). Fails while the receiver is not
/// signalled in this process.
fn answer_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    evaluate: bool,
) -> Out {
    let (value, exception) = (call.arg(process, 0), call.receiver(process));
    let signal = if evaluate {
        process.signal_handled(exception)
    } else {
        process.signal_of(exception)
    };
    let Some(signal) = signal else {
        return Ok(PrimResult::Fail);
    };
    let signal = process.frame_ref(signal);
    let pending = Pending::Resume {
        signal,
        value,
        evaluate,
    };
    complete(interp, heap, process, call, pending)
}

/// `Exception >> primAnswer: aValue` (§5.5.5; ADR-040 B): the value of the default action that ran
/// because no handler accepted a forwarded exception is that of the signal: of `outer`, or after a
/// `pass` of the signal expression that was passed, whose handler does not go on.
///
/// Where that signal has ended meanwhile the send fails into its body, which signals `CannotReturn`. The
/// default action is over then, so the activation that ran it, the sender, loses its mark: the error is
/// one of the `pass` expression (§5.5.6), and a handler around that is asked for it.
pub fn exception_answer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §18.2: the value of the action is lost where the signal delivers what has crossed a boundary.
    let exception = call.receiver(process);
    if let Some(sender) = process.top_index()
        && process.signal_of(exception).is_some()
        && process.delivers(sender, exception)
    {
        process.lose_crossed(sender, exception);
    }
    let answered = answer_signal(interp, heap, process, call, false)?;
    if matches!(answered, PrimResult::Fail)
        && let Some(sender) = process.frames.last_mut()
        && matches!(sender.marker, Marker::DefaultAction(_))
    {
        sender.marker = Marker::None;
    }
    Ok(answered)
}

/// What a send of `isResumable` runs before the method that it finds, whichever class has it
/// (`Interpreter::resolve_method`; §5.5.5): `false` for a reconstruction, which nothing can resume
/// (§18.3), and for an exception that is signalled in this process the answer that its signal recorded
/// as it began. It fails into the method's body in every other case — the signal is asking, or has
/// ended, or there was none, or the receiver is no exception — and reads no slot of the receiver.
pub fn exception_is_resumable(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !receiver.is_reference() {
        return Ok(PrimResult::Fail);
    }
    if interp.refuses_resumption(heap, receiver).is_some() {
        return Ok(PrimResult::Return(interp.boolean(false)));
    }
    let recorded = process.signal_resumable(receiver);
    Ok(recorded.map_or(PrimResult::Fail, |resumable| {
        PrimResult::Return(interp.boolean(resumable))
    }))
}

/// `Exception >> primRestarts` (§5.5.3; ADR-040 D): the restarts that the signal of the receiver
/// sees, as a read-only Array: whether the signal can be resumed, then for each selectable restart,
/// innermost first, its name, report text, parameter count, offer declaration and whether choosing it
/// at the signal point abandons a transaction. The standard restart is not among them. Fails while the
/// receiver is not signalled in this process, before anything of it is read (§5.5.6).
pub fn exception_restarts(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    const ROW: usize = 5;
    let exception = call.receiver(process);
    let Some(signal) = process.signal_of(exception) else {
        return Ok(PrimResult::Fail);
    };
    let resumable = process.signal_resumable(exception) == Some(true);
    let mut rows = vec![interp.boolean(resumable)];
    for (index, abandons) in process.restarts_below(signal) {
        let slot = |i| interp.read_temp(heap, process, index, i);
        let name = slot(RESTART_NAME)?;
        if rows[1..].iter().step_by(ROW).any(|&inner| inner == name) {
            continue;
        }
        let parameters = interp.block_arity(heap, slot(RESTART_BLOCK)?);
        rows.extend([
            name,
            slot(RESTART_REPORT)?,
            small(parameters.unwrap_or(0) as i64),
            slot(RESTART_DECLARATION)?,
            interp.boolean(abandons),
        ]);
    }
    let record = super::ownership::read_only_record(interp, heap, process, &rows)?;
    Ok(PrimResult::Return(record))
}

/// `Exception >> primInvokeRestart: aName withArguments: anArray standard: aBoolean` (§5.5.4;
/// ADR-040 E): the transfer to the innermost restart named `aName` that the receiver's signal sees,
/// or with `aBoolean` to the signal itself, its standard restart — which a reconstruction does not
/// have. Answers, with nothing unwound, nil when no restart has the name and the number of
/// arguments it takes when `anArray` has another. The arguments are read here, into an Array of the
/// runtime, so that no cleanup on the way changes them. Fails while the receiver is not signalled in
/// this process.
///
/// A transfer out of transactions or layers abandons them on the way and carries its arguments out
/// as a completion carries its value ([`complete`]; `Interpreter::extract_arguments`).
pub fn restart_invoke(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let exception = call.receiver(process);
    let (name, array) = (call.arg(process, 0), call.arg(process, 1));
    let standard = call.arg(process, 2) == interp.boolean(true)
        && interp.refuses_resumption(heap, exception).is_none();
    let Some(signal) = process.signal_of(exception) else {
        return Ok(PrimResult::Fail);
    };
    if !interp.is_instance_of_well_known(heap, array, well_known_classes::ARRAY) {
        return Ok(PrimResult::Fail);
    }
    let (target, parameters) = if standard {
        (signal, 1)
    } else {
        let mut named = None;
        let name = interp.name_to_compare(heap, name);
        for (index, _) in process.restarts_below(signal) {
            if interp.read_temp(heap, process, index, RESTART_NAME)? == name {
                named = Some(index);
                break;
            }
        }
        let Some(index) = named else {
            return Ok(PrimResult::Return(interp.nil));
        };
        let block = interp.read_temp(heap, process, index, RESTART_BLOCK)?;
        (index, interp.block_arity(heap, block).unwrap_or(0))
    };
    if interp.logical_len(heap, array) != parameters {
        return Ok(PrimResult::Return(small(parameters as i64)));
    }
    let arguments = match super::read_arguments(interp, heap, process, array, parameters) {
        Ok(arguments) => arguments,
        Err(f) => return Ok(super::fault(interp, heap, process, call, f)),
    };
    let frame = process.frame_ref(target);
    if standard {
        let pending = Pending::Resume {
            signal: frame,
            value: arguments[0],
            evaluate: false,
        };
        return complete(interp, heap, process, call, pending);
    }
    let Some(arguments) = interp.extract_arguments(heap, process, target, arguments)? else {
        return Ok(refuse_discarded(interp, heap, process, call));
    };
    let pending = Pending::Restart { frame, arguments };
    Ok(PrimResult::Control(interp.unwind(heap, process, pending)))
}

/// `BlockClosure >> checkedDeclaration: aDeclaration` (§5.5.2, §19.12.2; ADR-041 D): the declaration
/// of the parameters of a restart whose block is the receiver, checked and copied into a completed
/// value ([`crate::declarations::declare`]). Fails, with nothing established, for one that is not
/// supported or has another number of parameters than the block. The Arrays of `aDeclaration` are
/// read as the process may read them.
pub fn restart_declaration(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (block, declaration) = (call.receiver(process), call.arg(process, 0));
    let Some(parameters) = interp.block_arity(heap, block) else {
        return Ok(PrimResult::Fail);
    };
    Ok(
        match crate::declarations::declare(interp, heap, process, declaration, parameters)? {
            Ok(Some(checked)) => PrimResult::Return(checked),
            Ok(None) => PrimResult::Fail,
            Err(refused) => super::fault(interp, heap, process, call, refused),
        },
    )
}

/// `Exception >> isNested` (§5.5.4): whether a handler enclosing the active one would take the receiver.
/// A handler search that asks the selectors `outer` would ask and runs nothing
/// (`Interpreter::step_is_nested`), so what a selector signals goes the way it goes for a signal
/// (§5.5.5; ADR-040 C). Fails when the receiver has no active handler.
pub fn exception_is_nested(
    interp: &mut Interpreter,
    _heap: &mut Heap,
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
    process.push_native(
        NativeKind::HandlerSearch {
            exception,
            cursor: handler as u32,
            begun_by: SearchBy::IsNested,
            resumable: None,
            asking: false,
        },
        Marker::None,
        0,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    Ok(PrimResult::Pushed)
}

/// `Exception >> enclosingHandlerSelectors` (slice WS-L1a). Kept until the next runtime layout for the
/// `isNested` of an image that 0.11 built: without this primitive it would signal `CannotReturn`. The
/// exception selectors of the handler frames below the receiver's active handler that its `outer`
/// search would ask, innermost first, as a read-only Array — the walk of the search itself
/// (`Interpreter::step_handler_search`; `Process::search_frames_below`), stopping where the search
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
    for (i, asked) in process.search_frames_below(handler) {
        match process.frames[i].marker {
            Marker::Handler { .. } if asked => {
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

/// `Exception >> primOuter`: a signal of its own (§5.5.5), whose search goes on with the handlers that enclose the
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
    Ok(interp.begin_outer(heap, process, call, false))
}

/// `Exception >> pass`: the search of `outer`, which signals nothing (§5.5.5; ADR-040 B).
pub fn exception_pass(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_outer(heap, process, call, true))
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
