//! The observation primitives of a `Future` (§9.2–9.3, §9.8; ADR-011 C.4, F.3): `futureState`,
//! `futureValue`, `futureException`, `futureAwaitOutcome`.
//!
//! A handle is terminal once settlement wrote its `STATE` and `OUTCOME`
//! (`mt_core::layout::future_object`); while it is pending the observer registers in the child
//! record's wait list and parks (`WaitReason::Future`, ADR-011 B.2) after the runtime-internal
//! checkpoint `#awaitOutcomeParked`, and the reissued send reads the handle. Delivery (F.3):
//!
//! - `value`/`join`/`result`: the result; a failure as control — a `#typed` description is
//!   reconstructed ([`crate::failure::reconstruct`]) and the fresh, non-resumable exception is
//!   signalled, a `#descriptive` or `#minimal` one is wrapped in `IndependentFailure`
//!   (F-34.3-182); a cancelled producer delivers outcome-mediated cancellation (§8.8);
//! - `exception`: `nil` when completed, the typed reconstruction (not signalled) or the
//!   `FailureDescription` when failed, cancellation when cancelled;
//! - `awaitOutcome`: a fresh read-only `Outcome` over the same payload identity (§9.8.4,
//!   F-34.3-110), never signalling and never delivering the producer's cancellation (§9.8.2,
//!   F-34.3-107); forbidden in a transaction (§9.8.5).
//!
//! The no-allocation reporting path of settlement (§27.6.4) leaves a SmallInteger-packed
//! `MinimalFailure` in the handle and its origin in the handle's `ORIGIN` slot (ADR-018 A.1:
//! the packed 24 bits carry no 48-bit pid); the first observation materialises the `#minimal`
//! `FailureDescription` (or the `CancellationDescription`) lazily in the observer's context —
//! its `origin` read from `ORIGIN` — and writes it back, so later observations share one
//! identity (§9.8.4 "lazily materialize safe description wrappers").
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): every row here — `futureState`,
//! `futureValue`, `futureException`, `futureAwaitOutcome` — and every caller of the helpers
//! (`ScopedResult`'s observations, `transferClaim`) is `Forbidden` inside a transaction (H.2:
//! waits on independent futures and lifecycle observations of other executions), refused by the
//! effect gate before its function runs, so the trusted stores below — the lazily materialised
//! descriptions written back into a handle's outcome slot, the fresh wrappers — never run
//! inside an attempt; the debug check of `rt_set_slot` holds them to that.

use std::sync::atomic::{Ordering, fence};

use mt_core::layout::{
    cancellation_description as cd, exception_object, failure_description as fd,
    future_object as fo, outcome_object, well_known_classes as w,
};
use mt_core::{AllocationClass, ChildIdx, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall, PrimResult, VmError};
use mt_ledger::{MinimalFailure, Reason, flags};
use mt_process::{FaultCompletion, Pending, Process, Termination, WaitReason};

use crate::failure::{self, Reconstructed};
use crate::support::{
    Out, Pins, fail, is_scheduled, is_well_known, or_nil, ret, rt_int, rt_publish_once,
    rt_set_slot, rt_slot, slot_index_of, small, sym, symbol_is,
};

/// The runtime-internal checkpoint a future's observer arrives at before it parks (ADR-011 B.2).
pub(crate) const AWAIT_PARKED: Option<&str> = Some("awaitOutcomeParked");

/// Whether `oop` is a `Future` the runtime made (runtime-protected since slice WS-K34: a
/// `Future basicNew` named any child to wait on).
pub(crate) fn is_future(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::FUTURE)
        && heap.len(oop) >= fo::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

/// Parks the observer on a pending `future` (B.2) — or on a pending `ScopedResult`, whose first
/// four slots are a future's (ADR-018 A.2, E.7 as amended) —: `Some(result)` when the primitive
/// must park (or fail: a process outside the scheduler cannot wait), `None` when the handle is
/// terminal and the caller reads it. A child that settled between the state read and the
/// registration is terminal too. `checkpoint` names the runtime-internal checkpoint the
/// observer arrives at before it parks, if any. `again` says that the observer may be registered
/// already: a supervising process that an offer has woken waits once more for the same producer.
pub(crate) fn park_while_pending(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    future: Oop,
    checkpoint: Option<&str>,
    again: bool,
) -> Result<Option<PrimResult>, VmError> {
    let symbols = interp.outcome_symbols();
    let state = handle_state(heap, future)?;
    if state != symbols.pending {
        return Ok(None);
    }
    let Some(idx) = rt_int(heap, future, fo::CHILD)
        .ok()
        .and_then(ChildIdx::unpack)
    else {
        // The producer settled on another worker between the two reads: settlement clears
        // `CHILD` before it stores the terminal `STATE` (ADR-011 A.2). Wait for that
        // settlement through the ledger and read the handle again; only a handle that is
        // still pending without a record is malformed.
        interp.ledger.settlement_barrier();
        return Ok(if handle_state(heap, future)? == symbols.pending {
            Some(PrimResult::Fail)
        } else {
            None
        });
    };
    if !is_scheduled(interp, process) {
        return Ok(Some(PrimResult::Fail));
    }
    if let Some(name) = checkpoint
        && let Some(out) = interp.runtime_checkpoint(heap, process, call, name, false)
    {
        return out.map(Some);
    }
    let pid = Pid(process.pid);
    let registered = if again {
        interp.ledger.push_waiter_once(idx, pid)
    } else {
        interp.ledger.push_waiter(idx, pid)
    };
    if registered {
        Ok(Some(PrimResult::Park(WaitReason::Future(idx))))
    } else {
        Ok(None)
    }
}

/// The wait of an observation of `future` that delivers its producer's offers to the supervising
/// process (§19.12.12): that process fails into the method body where it would wait, which delivers
/// them ([`crate::offer_wait`]); every other one parks ([`park_while_pending`]).
fn observe_while_pending(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    future: Oop,
) -> Result<Option<PrimResult>, VmError> {
    if crate::offer_wait::supervises(heap, process, future)
        && handle_state(heap, future)? == interp.outcome_symbols().pending
    {
        return Ok(Some(PrimResult::Fail));
    }
    park_while_pending(interp, heap, process, call, future, AWAIT_PARKED, false)
}

/// The handle's `STATE`, read with acquire ordering: settlement stores it last, behind a
/// release fence (`Interpreter::publish_outcome`), so a terminal state read here comes with
/// the `OUTCOME` and every write the producer made before settling, whichever worker settled
/// it (ADR-011 A.2).
pub(crate) fn handle_state(heap: &Heap, future: Oop) -> Result<Oop, VmError> {
    let state = rt_slot(heap, future, fo::STATE)?;
    fence(Ordering::Acquire);
    Ok(state)
}

/// Materialises the `#minimal` `FailureDescription` of a packed record (§27.6.4) in the
/// observer's context: `TAG` and `REASON` are the reason Symbol, `DELIVERY` `#minimal`, the
/// payload slots `nil`, `OMITTED` whether detail was omitted, `ORIGIN` the record's origin,
/// `LAPSED_OFFER` the mark `true` when an offer was.
fn materialize_minimal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    minimal: MinimalFailure,
) -> Result<Oop, VmError> {
    let class = interp.require_class(w::FAILURE_DESCRIPTION)?;
    let reason = minimal.reason().map_or("minimal", Reason::symbol);
    let pins = Pins::open(interp);
    let reason_symbol = sym(interp, heap, process, reason)?;
    let reason_h = pins.hold(interp, reason_symbol);
    let delivery = sym(interp, heap, process, "minimal")?;
    let delivery_h = pins.hold(interp, delivery);
    let tag = interp.runtime_tag(process)?;
    let request = AllocRequest::pointers(class, fd::SLOT_COUNT)
        .with_tag(tag)
        .for_runtime()
        .in_class(AllocationClass::Reporting);
    let allocated = interp.alloc(heap, process, request);
    let reason_symbol = pins.get(interp, reason_h);
    let delivery = pins.get(interp, delivery_h);
    pins.release(interp);
    let description = allocated?;
    let nil = interp.nil();
    let omitted = interp.boolean(minimal.flags & flags::DETAIL_OMITTED != 0);
    let truncated = interp.boolean(false);
    let lapsed = if minimal.flags & flags::OFFER_OMITTED != 0 {
        interp.true_object()
    } else {
        nil
    };
    for (slot, value) in [
        (fd::TAG, reason_symbol),
        (fd::SCHEMA, nil),
        (fd::CLASS_NAME, nil),
        (fd::DELIVERY, delivery),
        (fd::MESSAGE_TEXT, nil),
        (fd::FIELDS, nil),
        (fd::CAUSES, nil),
        (fd::OMITTED, omitted),
        (fd::TRUNCATED, truncated),
        (fd::REASON, reason_symbol),
        (fd::ORIGIN, small(Pid(minimal.origin).as_small())),
        (fd::LAPSED_OFFER, lapsed),
    ] {
        rt_set_slot(heap, description, slot, value)?;
    }
    heap.set_tag(description, Tag::VALUE);
    Ok(description)
}

/// The origin settlement wrote into `handle`'s `origin_slot` beside a packed record (ADR-018
/// A.1): the pid, or 0 when the slot holds none.
fn packed_origin(heap: &Heap, handle: Oop, origin_slot: usize) -> Result<u64, VmError> {
    Ok(rt_slot(heap, handle, origin_slot)?
        .small_integer_value()
        .and_then(Pid::from_small)
        .map_or(0, |pid| pid.0))
}

/// The failed payload of `handle`'s slot `slot` as a `FailureDescription`, materialising a
/// packed minimal record once — its origin read from `origin_slot` (ADR-018 A.1) — and writing
/// it back (F-34.3-110: one identity per outcome); a record of a process out of memory as a typed
/// `ResourceExhausted` (`Interpreter::exhaustion_description`, D199).
pub(crate) fn failure_payload(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    handle: Oop,
    slot: usize,
    origin_slot: usize,
) -> Result<Oop, VmError> {
    let payload = rt_slot(heap, handle, slot)?;
    let Some(minimal) = payload
        .small_integer_value()
        .and_then(MinimalFailure::unpack)
    else {
        return Ok(payload);
    };
    let minimal = minimal.with_origin(packed_origin(heap, handle, origin_slot)?);
    let pins = Pins::open(interp);
    let handle_h = pins.hold(interp, handle);
    // D199 (slice WS-K96): a process out of memory is delivered as a typed `ResourceExhausted`,
    // made here in the observer's context; any other record as its `#minimal` description.
    let description = match interp.exhaustion_description(heap, process, minimal) {
        Ok(Some(description)) => Ok(description),
        Ok(None) => materialize_minimal(interp, heap, process, minimal),
        Err(error) => Err(error),
    };
    let handle = pins.get(interp, handle_h);
    pins.release(interp);
    let description = description?;
    // Two observers on different workers may materialise at once: the first publication wins
    // and both answer it (one identity on every observation, §9.8.4).
    rt_publish_once(heap, handle, slot, payload, description)
}

/// The cancelled payload of `handle`'s slot `slot` as a `CancellationDescription`,
/// materialising a packed minimal record (the description could not be allocated at
/// settlement) once — its origin read from `origin_slot` (ADR-018 A.1) — and writing it back.
pub(crate) fn cancellation_payload(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    handle: Oop,
    slot: usize,
    origin_slot: usize,
) -> Result<Oop, VmError> {
    let payload = rt_slot(heap, handle, slot)?;
    let Some(minimal) = payload
        .small_integer_value()
        .and_then(MinimalFailure::unpack)
    else {
        return Ok(payload);
    };
    let minimal = minimal.with_origin(packed_origin(heap, handle, origin_slot)?);
    let class = interp.require_class(w::CANCELLATION_DESCRIPTION)?;
    let pins = Pins::open(interp);
    let handle_h = pins.hold(interp, handle);
    let tag = interp.runtime_tag(process)?;
    let request = AllocRequest::pointers(class, cd::SLOT_COUNT)
        .with_tag(tag)
        .for_runtime()
        .in_class(AllocationClass::Reporting);
    let allocated = interp.alloc(heap, process, request);
    let handle = pins.get(interp, handle_h);
    pins.release(interp);
    let description = allocated?;
    let nil = interp.nil();
    rt_set_slot(heap, description, cd::REASON, nil)?;
    rt_set_slot(
        heap,
        description,
        cd::ORIGIN,
        small(Pid(minimal.origin).as_small()),
    )?;
    heap.set_tag(description, Tag::VALUE);
    rt_publish_once(heap, handle, slot, payload, description)
}

/// `IndependentFailure on: description`, built by the runtime: a fresh instance in the
/// observer's region whose `failureDescription` slot (found by name, so the corpus header is
/// the source of truth) holds `description` and whose `messageText` names the tag. What the producer
/// offered is its lapsed offer, too.
fn independent_failure_on(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    description: Oop,
) -> Result<Oop, VmError> {
    let class = interp.require_class(w::INDEPENDENT_FAILURE)?;
    let tag_text = if is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION)
        && heap.len(description) >= fd::SLOT_COUNT
    {
        let tag = rt_slot(heap, description, fd::TAG)?;
        if tag.is_reference() && heap.format(tag) == mt_core::Format::Bytes {
            String::from_utf8_lossy(heap.bytes(tag)).into_owned()
        } else {
            "failure".to_owned()
        }
    } else {
        "failure".to_owned()
    };
    let message = format!("independent failure: {tag_text}");
    let pins = Pins::open(interp);
    let description_h = pins.hold(interp, description);
    let name = sym(interp, heap, process, "failureDescription")?;
    let name_h = pins.hold(interp, name);
    let exception = interp.new_exception(heap, process, class, &message);
    let description = pins.get(interp, description_h);
    let name = pins.get(interp, name_h);
    pins.release(interp);
    let exception = exception?;
    let class_object = interp.class_object(heap, class)?;
    if let Some(slot) = slot_index_of(interp, heap, class_object, name)?
        && slot < heap.len(exception)
    {
        rt_set_slot(heap, exception, slot, description)?;
    }
    if is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION)
        && heap.len(exception) > exception_object::LAPSED_OFFER
    {
        let lapsed = rt_slot(heap, description, fd::LAPSED_OFFER)?;
        rt_set_slot(heap, exception, exception_object::LAPSED_OFFER, lapsed)?;
    }
    Ok(exception)
}

/// Delivers a failed outcome as control (ADR-011 F.3): the typed reconstruction signalled as
/// itself, a descriptive or minimal description wrapped in `IndependentFailure`.
pub(crate) fn deliver_failure(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    description: Oop,
) -> Out {
    process.stack.truncate(call.base - 1);
    let exception = match failure::reconstruct(interp, heap, process, description)? {
        Reconstructed::Typed(exception) => exception,
        Reconstructed::Descriptive(description) => {
            independent_failure_on(interp, heap, process, description)?
        }
    };
    Ok(PrimResult::Control(interp.signal_existing(
        heap,
        process,
        exception,
        FaultCompletion::PushValue,
    )))
}

/// `ProducerCancelled on: description`, built by the runtime: a fresh instance in the observer's
/// region whose `cancellationDescription` slot (found by name, so the corpus header is the source
/// of truth) holds `description` — the cancelled-producer condition of §9.3 (the Foundation
/// revision of 2026-10-19; ADR-011 F.3 as amended).
fn producer_cancelled_on(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    description: Oop,
) -> Result<Oop, VmError> {
    let Some(class) = interp.global_class(heap, "ProducerCancelled") else {
        return Err(VmError::Layout("ProducerCancelled is not in the image"));
    };
    let pins = Pins::open(interp);
    let description_h = pins.hold(interp, description);
    let name = sym(interp, heap, process, "cancellationDescription")?;
    let name_h = pins.hold(interp, name);
    let exception = interp.new_exception(heap, process, class, "the producer was cancelled");
    let description = pins.get(interp, description_h);
    let name = pins.get(interp, name_h);
    pins.release(interp);
    let exception = exception?;
    let class_object = interp.class_object(heap, class)?;
    if let Some(slot) = slot_index_of(interp, heap, class_object, name)?
        && slot < heap.len(exception)
    {
        rt_set_slot(heap, exception, slot, description)?;
    }
    Ok(exception)
}

/// The observer's own cancellation, if one is pending and deliverable, as the non-resumable
/// control transfer of §8.3: §9.3 delivers it in preference to the cancelled-producer condition
/// when the observer finds its producer cancelled.
fn own_cancellation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Option<Out> {
    if !process.accept_cancellation() {
        return None;
    }
    process.stack.truncate(call.base - 1);
    Some(Ok(PrimResult::Control(interp.unwind(
        heap,
        process,
        Pending::Terminate(Termination::Cancelled),
    ))))
}

/// The observation of a cancelled independent producer whose `slot` of `handle` holds the
/// cancellation (§9.3, §4.19.3 as revised on 2026-10-19; ADR-011 F.3 as amended): the
/// observer's own pending cancellation if any, otherwise `ProducerCancelled` carrying the
/// producer's `CancellationDescription` — signalled, or answered as the value when `signal` is
/// false (`Future >> exception`). An ordinary failure of the observer, never its cancellation:
/// the observer's cancellation domain is independent of the producer's (§8.6).
pub(crate) fn observe_cancelled_producer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    handle: Oop,
    (slot, origin_slot): (usize, usize),
    signal: bool,
) -> Out {
    if let Some(out) = own_cancellation(interp, heap, process, call) {
        return out;
    }
    let description = cancellation_payload(interp, heap, process, handle, slot, origin_slot)?;
    let exception = producer_cancelled_on(interp, heap, process, description)?;
    if !signal {
        return ret(exception);
    }
    process.stack.truncate(call.base - 1);
    Ok(PrimResult::Control(interp.signal_existing(
        heap,
        process,
        exception,
        FaultCompletion::PushValue,
    )))
}

/// `Future >> state`: `#pending`, `#completed`, `#failed` or `#cancelled`.
/// `Future >> watchSettlement` (`futureWatch`, slice WS-K89): `true` when the handle is terminal;
/// otherwise the active process is registered, once, among the waiters of the producer's record —
/// whose settlement wakes it and raises its event count (`mt_sched::Scheduler::wake_all`), so that
/// its `processAwaitEvent` ends — and `false`. The registration is the one a `value` makes before
/// it parks ([`park_while_pending`]), without the park: a producer that settled between the state
/// read and the registration answers `true`. Fails for a receiver that is no `Future`, outside
/// the scheduler, and for a pending handle without a record, as `futureValue` does.
pub fn future_watch(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) || interp.sched.events_of(Pid(process.pid)).is_none() {
        return fail();
    }
    let pending = interp.outcome_symbols().pending;
    if handle_state(heap, future)? != pending {
        return ret(interp.boolean(true));
    }
    let Some(idx) = rt_int(heap, future, fo::CHILD)
        .ok()
        .and_then(ChildIdx::unpack)
    else {
        // As `futureValue` (`park_while_pending`): the producer settled on another worker between
        // the two reads, or the handle is malformed — pending without a record —, which fails.
        interp.ledger.settlement_barrier();
        if handle_state(heap, future)? == pending {
            return fail();
        }
        return ret(interp.boolean(true));
    };
    if interp.ledger.push_waiter_once(idx, Pid(process.pid)) {
        ret(interp.boolean(false))
    } else {
        ret(interp.boolean(true))
    }
}

pub fn future_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) {
        return fail();
    }
    ret(handle_state(heap, future)?)
}

/// `Future >> value` (`join`, `result`): parks while pending; the result when completed; the
/// failure as control when failed (F.3); the cancelled-producer condition when cancelled (§9.3
/// as revised on 2026-10-19). Repeatable (§9.3).
pub fn future_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) {
        return fail();
    }
    if let Some(out) = observe_while_pending(interp, heap, process, call, future)? {
        return Ok(out);
    }
    let symbols = interp.outcome_symbols();
    let state = handle_state(heap, future)?;
    if state == symbols.completed {
        return ret(rt_slot(heap, future, fo::OUTCOME)?);
    }
    if state == symbols.cancelled {
        return observe_cancelled_producer(
            interp,
            heap,
            process,
            call,
            future,
            (fo::OUTCOME, fo::ORIGIN),
            true,
        );
    }
    if state == symbols.failed {
        let description = failure_payload(interp, heap, process, future, fo::OUTCOME, fo::ORIGIN)?;
        return deliver_failure(interp, heap, process, call, description);
    }
    fail()
}

/// `Future >> exception`: parks while pending; `nil` when completed; a fresh typed
/// reconstruction (non-resumable, not signalled) or the `FailureDescription` when failed; a
/// fresh `ProducerCancelled`, not signalled, when cancelled (§9.3 as revised).
pub fn future_exception(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) {
        return fail();
    }
    if let Some(out) = observe_while_pending(interp, heap, process, call, future)? {
        return Ok(out);
    }
    let symbols = interp.outcome_symbols();
    let state = handle_state(heap, future)?;
    if state == symbols.completed {
        return ret(interp.nil());
    }
    if state == symbols.cancelled {
        return observe_cancelled_producer(
            interp,
            heap,
            process,
            call,
            future,
            (fo::OUTCOME, fo::ORIGIN),
            false,
        );
    }
    if state == symbols.failed {
        let description = failure_payload(interp, heap, process, future, fo::OUTCOME, fo::ORIGIN)?;
        return match failure::reconstruct(interp, heap, process, description)? {
            Reconstructed::Typed(exception) => ret(exception),
            Reconstructed::Descriptive(description) => ret(description),
        };
    }
    fail()
}

/// `Future >> awaitOutcome` (§9.8; ADR-011 C.4): parks while pending; then a fresh read-only
/// `Outcome` whose `VARIANT` is `#succeeded`, `#failed` or `#cancelled` and whose `PAYLOAD` is
/// the result, the `FailureDescription` or the `CancellationDescription` (the same identity on
/// every observation). Never signals the producer's failure or delivers its cancellation. Fails
/// in a transaction (the body signals `TransactionEffectError`).
pub fn future_await_outcome(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) || process.txn.is_some() {
        return fail();
    }
    if let Some(out) = observe_while_pending(interp, heap, process, call, future)? {
        return Ok(out);
    }
    match outcome_of_receiver(interp, heap, process, call)? {
        Some(outcome) => ret(outcome),
        None => fail(),
    }
}

/// A fresh read-only `Outcome` over the terminal handle that is `call`'s receiver — a
/// `future_object` or a `scoped_result`, whose `STATE`, `OUTCOME` and `ORIGIN` slots coincide
/// (ADR-018 A.2) — or `None` for a handle that is not terminal (§9.8.2, §9.8.4; ADR-018 E.7).
pub(crate) fn outcome_of_receiver(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Option<Oop>, VmError> {
    let future = call.receiver(process);
    let symbols = interp.outcome_symbols();
    let state = handle_state(heap, future)?;
    // Interning `#succeeded` and materialising a packed record allocate, and an allocation may
    // move every object: neither `future` nor `state` is read after one. The variant is the
    // interpreter's Symbol (a root) read afterwards, the result read through the receiver.
    let (variant, payload) = if state == symbols.completed {
        let variant = if symbols.succeeded.is_null() {
            sym(interp, heap, process, "succeeded")?
        } else {
            symbols.succeeded
        };
        (variant, rt_slot(heap, call.receiver(process), fo::OUTCOME)?)
    } else if state == symbols.failed {
        let payload = failure_payload(interp, heap, process, future, fo::OUTCOME, fo::ORIGIN)?;
        (interp.outcome_symbols().failed, payload)
    } else if state == symbols.cancelled {
        let payload = cancellation_payload(interp, heap, process, future, fo::OUTCOME, fo::ORIGIN)?;
        (interp.outcome_symbols().cancelled, payload)
    } else {
        return Ok(None);
    };
    debug_assert!(
        [b"succeeded".as_slice(), b"failed", b"cancelled"]
            .into_iter()
            .any(|name| symbol_is(heap, variant, name))
    );
    let class = interp.require_class(w::OUTCOME)?;
    let pins = Pins::open(interp);
    let variant_h = pins.hold(interp, variant);
    let payload_h = pins.hold(interp, payload);
    let tag = interp.runtime_tag(process)?;
    let allocated = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, outcome_object::SLOT_COUNT)
            .with_tag(tag)
            .for_runtime(),
    );
    let variant = pins.get(interp, variant_h);
    let payload = pins.get(interp, payload_h);
    pins.release(interp);
    let outcome = allocated?;
    rt_set_slot(
        heap,
        outcome,
        outcome_object::VARIANT,
        or_nil(interp, variant),
    )?;
    rt_set_slot(
        heap,
        outcome,
        outcome_object::PAYLOAD,
        or_nil(interp, payload),
    )?;
    // A read-only wrapper (tag VALUE): every holder may read it and it passes every boundary.
    heap.set_tag(outcome, Tag::VALUE);
    Ok(Some(outcome))
}
