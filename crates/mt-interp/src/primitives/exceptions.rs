//! The exception primitives (`corpus/PRIMITIVES.md` "Exceptions and unwinding"); the machinery
//! lives in [`crate::unwind`].

use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{Pending, Process};

use super::{PrimCall, PrimResult};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// `Exception >> signal`.
pub fn exception_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_signal(heap, process, call))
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

/// `Exception >> primResume:`. A reconstructed exception (`Interpreter::non_resumable`,
/// ADR-011 F.3) has no resumption authority: `ProtectedSemanticsError` (F-34.3-185).
pub fn exception_resume(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let value = call.arg(process, 0);
    let receiver = call.receiver(process);
    if interp.is_non_resumable(receiver) {
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                crate::placeholders::global_names::PROTECTED_SEMANTICS_ERROR,
                "a reconstructed exception cannot be resumed",
                mt_process::FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    let Some(activation) = process.find_handler(receiver) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::Resume {
            run: activation.run,
            value,
        },
    )))
}

/// `Exception >> outer`.
pub fn exception_outer(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(interp.begin_outer(process, call))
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
        && let Err(f) = mt_authority::resolve_object(
            &interp.authority,
            &mut process.authority,
            heap,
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
