//! The preliminary shareability assessment (Companion §5; ADR-011 C.4 `boundaryAssess`):
//! `Object >> boundaryAssessmentFor: recipient mode: mode` answers `#admissible`,
//! `#inadmissible` or `#requiresValidation` by running the boundary engine in assessment mode —
//! no grant, no reservation, and indeterminate wherever a verdict would need another process's
//! authority (C-6-010, C-6-015, C-6-016: the assessment is never authority).

use mt_authority::boundary::{self, Mode, Recipient, Violation};
use mt_core::Pid;
use mt_core::layout::well_known_classes as w;
use mt_heap::Heap;
use mt_interp::{Interpreter, PrimCall};
use mt_process::Process;

use crate::support::{Out, fail, is_well_known, ret, sym, symbol_is};

/// `Object >> boundaryAssessmentFor: recipient mode: mode`: `recipient` is `#child`, `#shared`
/// or a `Future`/`Task`; `mode` is `#repeatedSharing` or `#transfer`. Fails for anything else
/// (the body signals `InvalidArgument`).
pub fn boundary_assess(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (receiver, recipient, mode) = (
        call.receiver(process),
        call.arg(process, 0),
        call.arg(process, 1),
    );
    let recipient_ok = symbol_is(heap, recipient, b"child")
        || symbol_is(heap, recipient, b"shared")
        || is_well_known(interp, heap, recipient, w::FUTURE)
        || is_well_known(interp, heap, recipient, w::TASK);
    if !recipient_ok {
        return fail();
    }
    let mode = if symbol_is(heap, mode, b"repeatedSharing") {
        Mode::RepeatedSharing
    } else if symbol_is(heap, mode, b"transfer") {
        Mode::Transfer
    } else {
        return fail();
    };
    let verdict = boundary::validate(
        heap,
        &interp.authority,
        interp.authority.boundary_kinds(),
        receiver,
        Recipient::Assessment {
            by: Pid(process.pid),
        },
        mode,
    );
    let answer = match verdict {
        Ok(()) => "admissible",
        Err(Violation::Indeterminate) => "requiresValidation",
        Err(_) => "inadmissible",
    };
    ret(sym(interp, heap, process, answer)?)
}
