//! The events of a process (slice WS-K89; ADR-011 B.1 and C.4 as amended; the administrator's
//! decision D189): a wait for "anything new among my inputs, or this deadline" without polling,
//! which the MCP endpoint's loop uses (ADR-035's amendment of WS-K89, `McpEndpoint >> serveFrom:`).
//!
//! - `sharedWatchCell` (`SharedReference >> watchAt: anIndexOrNil`) registers the active process
//!   as a watcher of a cell, or of every cell with `nil`: every later publication into it signals
//!   the process (`mt_authority::watch`, whose choke point every store path goes through);
//!   `sharedUnwatchCell` withdraws it, `processUnwatchAll` (`Processor unwatchAll`) every one of
//!   the process. A host's own input signals its process the same way
//!   (`mt_sched::Scheduler::signal_event`; `manytalk mcp`'s line channel).
//! - `processEventCount` (`Processor eventCount`) answers the active process's event count, the
//!   signals it was sent so far.
//! - `processAwaitEvent` (`Processor awaitEventAfter: aCount forMillis: someMillis`) answers `true`
//!   at once when the count is no longer `aCount`, else parks the process on
//!   `WaitReason::Sleep` — wait kind `#sleep`, a cancellation point, never a deadlock (ADR-011
//!   A.1) — until a signal (`true`) or the deadline (`false`). The re-executed send compares the
//!   count again, so a spurious wake parks again and a signal whose wake another park consumed —
//!   `wake_pending`, ADR-011 B.2 — is still seen; a signal withdraws the sleep's timer
//!   (`Scheduler::cancel_timer`).
//!
//!   With a Symbol in place of the milliseconds (`awaitEventAfter: aCount for: aSymbol of:
//!   aSharedReference`; ADR-011's amendment "A queue's wait") it waits without a deadline, on
//!   `WaitReason::Change` — wait kind `#change` —, for a change of a shared cell that the process
//!   watches, as a `SharedQueue` waits for an element or for room. Only a process of the session
//!   writes such a cell, so this wait is part of a deadlock as a future's is, and the report says
//!   the Symbol. A host's input never ends it: whoever waits for the host has a deadline.
//!
//! The protocol of a waiter: read `eventCount`, look at every input (a queue's counters, a cell's
//! value), and when nothing is to be done `awaitEventAfter:` the count read first: a publication
//! after the look rose the count, one before it was seen. Each row is forbidden inside a
//! transaction (a registration or a wait is no effect a rollback could undo) and a barrier for
//! Level 0; a process outside the scheduler, which cannot park, fails.

use std::sync::{Arc, Weak};

use mt_authority::watch::{self, ANY_CELL, EventSink};
use mt_core::Pid;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_interp::{Interpreter, PrimCall, PrimResult};
use mt_process::{Process, WaitReason};

use crate::shared::{cell_index, reference_storage};
use crate::support::{Out, fail, is_well_known, ret, small, symbol_is};

/// The session's sink: its scheduler, weakly (the registry never keeps a session alive).
fn sink_of(interp: &Interpreter) -> Weak<dyn EventSink> {
    let sink: Arc<dyn EventSink> = interp.sched.clone();
    Arc::downgrade(&sink)
}

/// The storage and the 0-based cell (or [`ANY_CELL`] for `nil`) of a watch row's receiver and
/// argument, or `None` for a receiver that is no `SharedReference` or an index out of bounds.
fn watched_cell(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> Option<(mt_core::Oop, usize)> {
    let storage = reference_storage(interp, heap, call.receiver(process))?;
    let index = call.arg(process, 0);
    if index == interp.nil() {
        return Some((storage, ANY_CELL));
    }
    Some((storage, cell_index(heap, storage, index)?))
}

/// `SharedReference >> watchAt: anIndexOrNil` (`sharedWatchCell`): registers the active process
/// as a watcher of the cell (every cell for `nil`); answers the receiver. Fails for an index out of
/// bounds and for a process outside the scheduler. Sent as `privateWatchAt:` it answers whether the
/// registration is new, so that a wait inside the library withdraws its own and never one that the
/// program had made before (`SharedQueue >> awaitChangeOf:from:for:`).
pub fn watch_cell(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if interp.sched.events_of(Pid(process.pid)).is_none() {
        return fail();
    }
    let Some((storage, index)) = watched_cell(interp, heap, process, call) else {
        return fail();
    };
    interp.sched.note_watching(Pid(process.pid));
    let new = watch::watch(heap, storage, index, process.pid, sink_of(interp));
    if symbol_is(heap, call.selector(interp), b"privateWatchAt:") {
        return ret(interp.boolean(new));
    }
    ret(call.receiver(process))
}

/// `SharedReference >> unwatchAt: anIndexOrNil` (`sharedUnwatchCell`): withdraws the active
/// process's registration of the cell, if any; answers the receiver.
pub fn unwatch_cell(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some((storage, index)) = watched_cell(interp, heap, process, call) else {
        return fail();
    };
    watch::unwatch(heap, storage, index, process.pid, &sink_of(interp));
    ret(call.receiver(process))
}

/// `Processor unwatchAll` (`processUnwatchAll`): withdraws every registration of the active
/// process — since slice WS-LS2 its low-space registration (`watchLowSpace`) too —; answers how
/// many there were.
pub fn unwatch_all(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Out {
    let sink = sink_of(interp);
    let held = watch::watched_by(process.pid, &sink);
    watch::unwatch_all(process.pid, &sink);
    // Slice WS-LS2 (ADR-032 E.11.10): the low-space registration too.
    let low = interp.sched.unwatch_low_space(Pid(process.pid));
    ret(small((held + usize::from(low)) as i64))
}

/// `Processor eventCount` (`processEventCount`): the active process's event count. Fails outside
/// the scheduler.
pub fn event_count(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Out {
    match interp.sched.events_of(Pid(process.pid)) {
        // A SmallInteger holds 2^60 signals: more than a process receives in any lifetime.
        Some(count) => ret(small((count & ((1 << 60) - 1)) as i64)),
        None => fail(),
    }
}

/// `RuntimeDiagnostics awaitLowSpaceAfter: aCount` (`lowSpaceAwait`; ADR-032 E.11.4 part 2; slice
/// WS-LS2): the heap's low-space signal count — its entries into low space and into critical —
/// at once when it is not `aCount`; otherwise the process parks (`WaitReason::LowSpace`, wait kind
/// `#lowSpace`) with no GC point between the comparison and the park, listed among the waiters
/// the executor wakes once the count moved ([`mt_sched::Scheduler::low_space_poll`]). The send is
/// re-executed when the process is woken: it compares again and parks again while the count has
/// not moved, so a spurious wake costs a comparison and a signal between a watcher's last answer
/// and its next send is never lost. Fails outside the scheduler and for an argument that is no
/// non-negative SmallInteger.
pub fn await_low_space(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let pid = Pid(process.pid);
    if interp.sched.events_of(pid).is_none() {
        return fail();
    }
    let Some(seen) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|n| u64::try_from(n).ok())
    else {
        return fail();
    };
    process.last_wait = None;
    let now = heap.low_space_signals() & ((1 << 60) - 1);
    if now != seen {
        return ret(small(now as i64));
    }
    interp.sched.await_low_space(pid);
    Ok(PrimResult::Park(WaitReason::LowSpace))
}

/// `RuntimeDiagnostics watchLowSpace` (`lowSpaceWatch`; ADR-032 E.11.10; slice WS-LS2): registers
/// the active process as a low-space watcher, in the form of `sharedWatchCell`: every later level
/// change — an entry or an exit — signals the process, raising its event count and ending its
/// `Processor awaitEventAfter:forMillis:`. Answers the receiver. Fails outside the scheduler.
pub fn watch_low_space(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let pid = Pid(process.pid);
    if interp.sched.events_of(pid).is_none() {
        return fail();
    }
    interp.sched.watch_low_space(pid);
    ret(call.receiver(process))
}

/// `RuntimeDiagnostics unwatchLowSpace` (`lowSpaceUnwatch`; ADR-032 E.11.10; slice WS-LS2):
/// withdraws the active process's low-space registration, if any (`Processor unwatchAll` does
/// too); answers the receiver.
pub fn unwatch_low_space(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.sched.unwatch_low_space(Pid(process.pid));
    ret(call.receiver(process))
}

/// `RuntimeDiagnostics lowSpaceChanges` (`lowSpaceChanges`; ADR-032 E.11.10; slice WS-LS2): the
/// heap's count of low-space level changes, entries and exits, a SmallInteger read without
/// allocating — what a watcher compares with the count it handled last before it reads
/// `lowSpace`.
pub fn low_space_changes(
    _interp: &mut Interpreter,
    heap: &mut Heap,
    _process: &mut Process,
    _call: &PrimCall,
) -> Out {
    ret(small((heap.low_space_changes() & ((1 << 60) - 1)) as i64))
}

/// `Processor awaitEventAfter: aCount forMillis: someMillis` (`processAwaitEvent`): `true` once the
/// active process's event count is not `aCount`, `false` once `someMillis` passed on the
/// scheduler's clock without that. With a Symbol as its second argument it waits without a deadline
/// (`WaitReason::Change`), for what the Symbol says. Fails outside the scheduler and for other
/// arguments.
pub fn await_event(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let pid = Pid(process.pid);
    let Some(count) = interp.sched.events_of(pid) else {
        return fail();
    };
    let Some(epoch) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|e| u64::try_from(e).ok())
    else {
        return fail();
    };
    let count = count & ((1 << 60) - 1);
    // The re-executed send after a park (ADR-011 B.2): an event, the deadline, or a spurious wake
    // — a stale wake left for the process, another sleep's timer —, which parks again.
    if let Some(WaitReason::Sleep(deadline)) = process.last_wait {
        process.last_wait = None;
        if count != epoch {
            interp.sched.cancel_timer(pid, deadline);
            return ret(interp.boolean(true));
        }
        if interp.sched.now() >= deadline.0 {
            return ret(interp.boolean(false));
        }
        // The park registers its timer again: the first one, still pending, goes.
        interp.sched.cancel_timer(pid, deadline);
        return Ok(PrimResult::Park(WaitReason::Sleep(deadline)));
    }
    process.last_wait = None;
    if is_well_known(
        interp,
        heap,
        call.arg(process, 1),
        well_known_classes::SYMBOL,
    ) {
        // No GC point and no safepoint lies between the comparison and the park, and a signal
        // meanwhile is left as a wake for it (ADR-011 B.2): the re-executed send compares again.
        return if count == epoch {
            Ok(PrimResult::Park(WaitReason::Change))
        } else {
            ret(interp.boolean(true))
        };
    }
    let Some(millis) = call
        .arg(process, 1)
        .small_integer_value()
        .and_then(|m| u64::try_from(m).ok())
    else {
        return fail();
    };
    if count != epoch {
        return ret(interp.boolean(true));
    }
    if millis == 0 {
        return ret(interp.boolean(false));
    }
    Ok(PrimResult::Park(WaitReason::Sleep(
        interp.sched.deadline_in(millis),
    )))
}
