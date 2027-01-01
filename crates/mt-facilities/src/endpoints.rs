//! Transfer-result endpoints (§4.18–4.20; ADR-011 C.2–C.6): `transferReceiverCreate`,
//! `transferState`, `transferClaim`, `transferAbandon`, and the descriptor a transfer-mode child
//! answers, `transferResultCreate` (`TransferResult class >> root:unit:`, §4.18.2).
//!
//! # The endpoint state machine
//!
//! A `TransferReceiver` (`mt_core::layout::transfer_receiver`) is created `Pending` by its
//! recipient with an `EndpointRecord` in the admission ledger (C.3) and bound to one producer by
//! `childCreate` (C.6). The transitions and who performs them:
//!
//! - `Pending → Ready`: escrow publication at the producer's settlement
//!   (`mt_interp::executor`, §4.18.3): the unit's region enters `Domain::Escrow`, the record
//!   holds unit, region and root, the claimers are woken.
//! - `Pending → Failed | Cancelled`: the producer's settlement without a result (§4.20.3); the
//!   description is the handle's `RESULT`.
//! - `Ready → Claimed`: [`claim`] (§4.19.2) — `#claimBeforeAcceptance`, then indivisibly
//!   `AuthorityTables::claim_escrow` (the region becomes the recipient's, still sealed),
//!   caches flushed, record and handle updated, the root answered; `#claimAccepted` is reached
//!   by the corpus façade one send later (rule 5 of ADR-011 A.1).
//! - `Pending | Ready → Abandoned`: [`abandon`] (§4.20.2) after `#abandonBeforeAcceptance` — a
//!   `Ready` unit goes to managed discard (`AuthorityTables::discard`, counted in
//!   `ledgerCounts`), a `Pending` producer gets a cancellation request; or the recipient's
//!   termination, with the same two effects (`Executor::abandon_endpoints_of`, §4.20.4).
//!
//! Every transition writes the handle's `STATE` (and `RESULT`), so `state` is a plain read open
//! to any holder (§4.18.4) and a terminal handle needs no record. A record lives until the
//! endpoint is terminal **and** its producer has settled (§4.20.4: a late offer must find
//! `Abandoned` and go to discard); the side that makes both true frees it. The producer's side
//! is its endpoint step at settlement, `Ledger::settle_endpoint`, which under the record's lock
//! frees a terminal record or marks a kept one settled; claim and abandon free a record after
//! their transition unless it still waits for its producer (`Ledger::free_endpoint_once_settled`,
//! slice WS-K11).
//!
//! `claim` and `abandon` check the recipient (`RECIPIENT == pid`) before inspecting anything
//! (§8.11.8) and fail into `OwnershipError`; both are forbidden in a transaction (§4.19.2,
//! §4.20.3). On a terminal endpoint `claim` signals `AlreadyClaimed`, `TransferAbandoned`,
//! delivers the producer's safe failure like `Future >> value` (F.3) or delivers cancellation
//! (§4.19.3).
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): every row of this module but [`region`],
//! which stores nothing in a receiver, is `Forbidden` inside a transaction (H.2, H.3: transfer publication, claiming, abandonment and
//! lifecycle observations), refused by the effect gate before its function runs, so the trusted
//! stores into a handle's `STATE`, `RESULT` and `ENDPOINT` never run inside an attempt; the debug
//! check of `rt_set_slot` holds them to that.
//!
//! **The handle without the lock** (ADR-011, "Handle publication"). A settlement on another worker
//! writes the handle under the endpoints' lock, which `state` does not take, nor whoever finds
//! `ENDPOINT` cleared. Hence the release fence before every store of `STATE` and of `nil` into
//! `ENDPOINT` ([`publish_receiver_slot`]) and the acquire fence behind the two loads
//! ([`endpoint_of`], [`state`]).

use std::sync::Arc;
use std::sync::atomic::{Ordering, fence};

use mt_authority::{Domain, Principal, RegionId, UnitId};
use mt_core::layout::{transfer_receiver as tr, transfer_result, well_known_classes as w};
use mt_core::{AllocationClass, EndpointIdx, FaultOperation, InjectionPoint, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall, PrimResult, VmError, publish_receiver_slot};
use mt_ledger::{CancelOutcome, Closing, EndpointInit, EndpointState, Plan, Recipient};
use mt_process::{Process, WaitReason};

use crate::futures::{
    cancellation_payload, deliver_failure, failure_payload, observe_cancelled_producer,
};
use crate::support::{
    Out, fail, is_scheduled, is_well_known, or_nil, ret, rt_int, rt_set_slot, rt_slot,
    signal_named, signal_well_known, small,
};

/// Whether `oop` is a `TransferReceiver` the runtime made: since slice WS-K34 runtime-protected
/// too, as `receiverCreate` allocates it — a `TransferReceiver basicNew` naming another
/// process's pid and endpoint claimed, abandoned or bound that endpoint (§4.21, F-34.3).
fn is_receiver(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_well_known(interp, heap, oop, w::TRANSFER_RECEIVER)
        && heap.len(oop) >= tr::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

fn is_recipient(heap: &Heap, receiver: Oop, process: &Process) -> bool {
    rt_int(heap, receiver, tr::RECIPIENT).is_ok_and(|p| p == mt_core::Pid(process.pid).as_small())
}

/// Whether the producer bound to `receiver` was created with an offer channel (§19.12.12), settled or
/// not. Its supervising process is the recipient.
fn is_supervised(heap: &Heap, receiver: Oop) -> bool {
    rt_int(heap, receiver, tr::SUPERVISOR).is_ok()
}

/// The endpoint record index of a receiver while its record lives. `None` comes with the terminal
/// `STATE` and its `RESULT` and `ORIGIN`, whichever worker settled the endpoint: the load has an
/// acquire fence behind it, for the release before the store of `nil`
/// ([`publish_receiver_slot`]; ADR-011, "Handle publication"). With an index the record is read under
/// the endpoints' lock.
fn endpoint_of(heap: &Heap, receiver: Oop) -> Option<EndpointIdx> {
    let idx = (rt_int(heap, receiver, tr::ENDPOINT).ok()).and_then(EndpointIdx::unpack);
    fence(Ordering::Acquire);
    idx
}

/// `TransferReceiver class >> new` (`transferReceiverCreate`; §4.18.1, ADR-011 C.4): a
/// `Pending` endpoint bound to the current process's domain. The fault hook and the ledger are
/// asked before the handle is allocated (G); a failure leaves nothing behind and the body
/// signals `ResourceExhausted`. Forbidden in a transaction.
pub fn receiver_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    if process.txn.is_some() {
        return fail();
    }
    let Some(class) = interp.well_known_class(w::TRANSFER_RECEIVER) else {
        return fail();
    };
    let ledger = Arc::clone(&interp.ledger);
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EndpointCreate,
        )
        .is_err()
    {
        return fail();
    }
    let Ok(mut reservation) = ledger.reserve(Plan::ONE_ENDPOINT) else {
        return fail();
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::EndpointCreate,
        )
        .is_err()
    {
        return fail();
    }
    interp.ensure_outcome_symbols(heap, process)?;
    let request = AllocRequest::pointers(class, tr::SLOT_COUNT)
        .with_tag(Tag::RUNTIME)
        .in_class(AllocationClass::Admission);
    let handle = match interp.alloc(heap, process, request) {
        Ok(oop) => oop,
        Err(VmError::Allocation(_)) => return fail(),
        Err(e) => return Err(e),
    };
    // Read after the allocation, a GC point: the symbols move with the heap.
    let symbols = interp.outcome_symbols();
    let nil = interp.nil();
    rt_set_slot(heap, handle, tr::ENDPOINT, nil)?;
    rt_set_slot(
        heap,
        handle,
        tr::RECIPIENT,
        small(mt_core::Pid(process.pid).as_small()),
    )?;
    rt_set_slot(heap, handle, tr::STATE, or_nil(interp, symbols.pending))?;
    rt_set_slot(heap, handle, tr::RESULT, nil)?;
    rt_set_slot(heap, handle, tr::ORIGIN, nil)?;
    rt_set_slot(heap, handle, tr::SUPERVISOR, nil)?;
    let domain = (Principal::of(&process.authority).domain().manager_payload())
        .ok_or(VmError::Layout("the receiving domain does not pack"))?;
    rt_set_slot(heap, handle, tr::DOMAIN, small(domain))?;
    rt_set_slot(heap, handle, tr::REGION, nil)?;
    // Acceptance: the record exists from here and the handle points at it.
    let idx = ledger.accept_endpoint(
        &mut reservation,
        EndpointInit {
            recipient: Recipient::Process(Pid(process.pid)),
            handle,
        },
    );
    drop(reservation);
    let packed = idx
        .pack()
        .ok_or(VmError::Layout("endpoint index does not pack"))?;
    rt_set_slot(heap, handle, tr::ENDPOINT, small(packed))?;
    ret(handle)
}

/// `TransferReceiver >> state` (§4.18.4): the endpoint state Symbol, open to any holder. Read with
/// acquire ordering, as a future's: a holder that sees the endpoint settled sees what the producer
/// did before.
pub fn state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !is_receiver(interp, heap, receiver) {
        return fail();
    }
    let state = rt_slot(heap, receiver, tr::STATE)?;
    fence(Ordering::Acquire);
    ret(state)
}

/// Frees the endpoint record unless it still waits for its producer — bound, before its
/// endpoint step at settlement — and clears the handle's index once the record is gone
/// (§4.20.4; `Ledger::free_endpoint_once_settled`, slice WS-K11).
fn free_if_producer_settled(
    interp: &Interpreter,
    heap: &mut Heap,
    receiver: Oop,
    idx: EndpointIdx,
) {
    if interp.ledger.free_endpoint_once_settled(idx) {
        publish_receiver_slot(heap, receiver, tr::ENDPOINT, interp.nil());
    }
}

/// `TransferReceiver >> privateClaim` (`transferClaim`; §4.19, ADR-011 C.4). Recipient only
/// (the body signals `OwnershipError`); forbidden in a transaction (`TransactionEffectError`).
/// `Pending` parks (`WaitReason::Claim`), or fails into the body where the recipient supervises the
/// producer: the body delivers its offers ([`await_offer`]); `Ready` claims after `#claimBeforeAcceptance`;
/// `Claimed` signals `AlreadyClaimed`, `Abandoned` `TransferAbandoned`, `Failed` the producer's
/// safe failure, `Cancelled` delivers cancellation (§4.19.3).
pub fn claim(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !is_receiver(interp, heap, receiver)
        || !is_recipient(heap, receiver, process)
        || process.txn.is_some()
    {
        return fail();
    }
    // The state is re-read whenever the waiter registration finds the endpoint no longer
    // `Pending` (the producer published or failed on another worker in between, ADR-011 A.2).
    while let Some(idx) = endpoint_of(heap, receiver) {
        let record = interp
            .ledger
            .with_endpoint(idx, |r| (r.state(), r.region, r.unit, r.root));
        match record {
            Some((EndpointState::Pending, ..)) => {
                if !is_scheduled(interp, process) || is_supervised(heap, receiver) {
                    return fail();
                }
                if interp.ledger.push_endpoint_waiter(idx, Pid(process.pid)) {
                    return Ok(PrimResult::Park(WaitReason::Claim(idx)));
                }
                // Left `Pending` meanwhile, or the record is gone: look again.
            }
            Some((EndpointState::Ready, Some(region), Some(unit), _)) => {
                return claim_ready(
                    interp,
                    heap,
                    process,
                    call,
                    idx,
                    RegionId(region),
                    UnitId(unit),
                );
            }
            // Terminal (or stale): the handle says which state.
            _ => break,
        }
    }
    let symbols = interp.outcome_symbols();
    let state = rt_slot(heap, receiver, tr::STATE)?;
    if state == symbols.claimed {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::ALREADY_CLAIMED,
            "the transfer result was already claimed",
        );
    }
    if state == symbols.abandoned {
        return signal_named(
            interp,
            heap,
            process,
            call,
            "TransferAbandoned",
            "the transfer result was abandoned and its unit discarded",
        );
    }
    if state == symbols.failed {
        let description = failure_payload(interp, heap, process, receiver, tr::RESULT, tr::ORIGIN)?;
        return deliver_failure(interp, heap, process, call, description);
    }
    if state == symbols.cancelled {
        return observe_cancelled_producer(
            interp,
            heap,
            process,
            call,
            receiver,
            (tr::RESULT, tr::ORIGIN),
            true,
        );
    }
    fail()
}

/// `TransferReceiver >> privateAwaitOffer: aBoolean` (`endpointAwaitOffer`; §19.12.12, ADR-041 K):
/// waits until the bound producer offers restarts or its endpoint has left `Pending`, whichever is
/// first, and answers the `LiveOffer`. With `true`, for `awaitOutcomeOrOffer`, any pending offer is
/// answered, and at a `Failed` or `Cancelled` endpoint its description; with `false`, for the wait of
/// `claim`, an offer whose condition the process is handling is left out. `nil` otherwise. The
/// endpoint's state is not changed.
///
/// `OwnershipError`, before anything is observed, for every process but the recipient that created the
/// producer with an offer channel, also when the producer has settled.
pub fn await_offer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if call.arity != 1 || !is_receiver(interp, heap, receiver) || !is_scheduled(interp, process) {
        return fail();
    }
    let as_data = call.arg(process, 0) == interp.boolean(true);
    if !is_recipient(heap, receiver, process) || !is_supervised(heap, receiver) {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            if as_data {
                "only the process that created the producer with an offer channel waits for its \
                 offers"
            } else {
                "only the recipient of a transfer receiver may claim its result"
            },
        );
    }
    // Read again where the endpoint leaves `Pending` between the reads (ADR-011 A.2).
    while let Some(idx) = endpoint_of(heap, receiver) {
        let Some((EndpointState::Pending, channel)) =
            interp.ledger.with_endpoint(idx, |r| (r.state(), r.channel))
        else {
            break;
        };
        if let Some(channel) = channel {
            let handled = if as_data {
                Vec::new()
            } else {
                interp.handled_offers(heap, process)
            };
            if let Some(offer) = interp.ledger.next_offer(channel, None, &handled, true) {
                let live = interp.new_live_offer(heap, process, offer)?;
                return ret(live);
            }
        }
        // Once: a posting wakes the process without taking it from the list.
        if interp
            .ledger
            .push_endpoint_waiter_once(idx, Pid(process.pid))
        {
            return Ok(PrimResult::Park(WaitReason::Claim(idx)));
        }
    }
    if !as_data {
        return ret(interp.nil());
    }
    let symbols = interp.outcome_symbols();
    let state = rt_slot(heap, receiver, tr::STATE)?;
    if state == symbols.failed {
        let description = failure_payload(interp, heap, process, receiver, tr::RESULT, tr::ORIGIN)?;
        return ret(description);
    }
    if state == symbols.cancelled {
        let description =
            cancellation_payload(interp, heap, process, receiver, tr::RESULT, tr::ORIGIN)?;
        return ret(description);
    }
    ret(interp.nil())
}

/// Claim acceptance (§4.19.2): `#claimBeforeAcceptance`, then — indivisibly — the unit leaves
/// escrow into the recipient's domain, the caches are flushed, the record and the handle become
/// `Claimed` with the root as `RESULT`, and the root is answered. The record is freed here, or
/// by the producer's endpoint step should the producer, which published, not have taken it yet
/// (`free_if_producer_settled`). A `Ready` endpoint changes only through its recipient (this
/// process), so the state read before the checkpoint still holds; the handshake is a GC point,
/// so the receiver and the root are read afresh after it (the root from the record, a ledger
/// root).
fn claim_ready(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    idx: EndpointIdx,
    region: RegionId,
    unit: UnitId,
) -> Out {
    if let Some(out) = interp.runtime_checkpoint(heap, process, call, "claimBeforeAcceptance", true)
    {
        return out;
    }
    if interp
        .authority
        .claim_escrow(region, unit, Principal::of(&process.authority).domain())
        .is_err()
    {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::TRANSFER_STATE_ERROR,
            "the unit is not in escrow for this endpoint",
        );
    }
    interp.quiesce(heap, process, &[Domain::Escrow]);
    let receiver = call.receiver(process);
    let symbols = interp.outcome_symbols();
    let mut root = Oop::NULL;
    interp.ledger.with_endpoint_mut(idx, |r| {
        r.state
            .store(EndpointState::Claimed as u8, Ordering::Release);
        root = r.root;
        r.root = Oop::NULL;
    });
    // The endpoint holds the root until its claim, and no longer (§4.12.4).
    let descriptor = interp.descriptor_of_region(heap, region)?;
    rt_set_slot(heap, receiver, tr::REGION, descriptor)?;
    let claimed = or_nil(interp, symbols.claimed);
    publish_receiver_slot(heap, receiver, tr::STATE, claimed);
    free_if_producer_settled(interp, heap, receiver, idx);
    ret(root)
}

/// `TransferReceiver >> region` (`transferRegion`; §4.19.2, §4.17.5): a handle on the region of the claimed
/// unit, for the receiving domain as long as it owns the unit, whatever the result is or exposes. It claims
/// nothing and is not one-shot. `TransferStateError` for the receiving domain while nothing has been
/// claimed. Fails for every other execution, before anything is inspected, and once the unit has gone on;
/// the body signals `OwnershipError`. An observation, the one row of this module that a transaction permits.
pub fn region(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !is_receiver(interp, heap, receiver) {
        return fail();
    }
    let domain = (rt_int(heap, receiver, tr::DOMAIN).ok()).and_then(Domain::from_manager_payload);
    if domain != Some(Principal::of(&process.authority).domain()) {
        return fail();
    }
    let state = rt_slot(heap, receiver, tr::STATE)?;
    fence(Ordering::Acquire);
    if state != or_nil(interp, interp.outcome_symbols().claimed) {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::TRANSFER_STATE_ERROR,
            "the receiver has the region of a unit once it has been claimed",
        );
    }
    let descriptor = rt_slot(heap, receiver, tr::REGION)?;
    let region = (interp.region_of_descriptor(heap, descriptor))
        .filter(|&region| interp.authority.has_control_of(&process.authority, region));
    let Some(region) = region else {
        return fail();
    };
    ret(interp.region_handle(heap, process, region)?)
}

/// `TransferReceiver >> abandon` (`transferAbandon`; §4.20.2–4.20.3, ADR-011 C.4). Recipient
/// only; forbidden in a transaction. After `#abandonBeforeAcceptance`: `Ready` → `Abandoned`
/// and managed discard of the unit; `Pending` → `Abandoned`, in the same event the end of the
/// producer's offers and of its channel (§19.12.12, ADR-041 K), and a cancellation request to the
/// producer; `Abandoned`, `Failed`, `Cancelled` → no-op; `Claimed` → `TransferStateError`.
pub fn abandon(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !is_receiver(interp, heap, receiver)
        || !is_recipient(heap, receiver, process)
        || process.txn.is_some()
    {
        return fail();
    }
    let symbols = interp.outcome_symbols();
    let claimed_error = |interp: &mut Interpreter, heap: &mut Heap, process: &mut Process| {
        signal_well_known(
            interp,
            heap,
            process,
            call,
            w::TRANSFER_STATE_ERROR,
            "a claimed transfer result cannot be abandoned",
        )
    };
    let Some(idx) = endpoint_of(heap, receiver) else {
        // Terminal without a record: the handle says which terminal state.
        if rt_slot(heap, receiver, tr::STATE)? == symbols.claimed {
            return claimed_error(interp, heap, process);
        }
        return ret(receiver);
    };
    let Some(state) = interp.ledger.with_endpoint(idx, |r| r.state()) else {
        if rt_slot(heap, receiver, tr::STATE)? == symbols.claimed {
            return claimed_error(interp, heap, process);
        }
        return ret(receiver);
    };
    match state {
        EndpointState::Claimed => claimed_error(interp, heap, process),
        EndpointState::Abandoned | EndpointState::Failed | EndpointState::Cancelled => {
            ret(receiver)
        }
        EndpointState::Pending | EndpointState::Ready => {
            if let Some(out) =
                interp.runtime_checkpoint(heap, process, call, "abandonBeforeAcceptance", true)
            {
                return out;
            }
            // Acceptance (§4.20.2): the endpoint is abandoned and, for a ready result, the
            // unit discarded, atomically; nothing below allocates. The state is re-read under
            // the record's lock: the producer may have published or failed on another worker
            // since the read above (ADR-011 A.2).
            let abandoned = or_nil(interp, symbols.abandoned);
            let receiver = call.receiver(process);
            let decided = interp
                .ledger
                .with_endpoint_mut(idx, |r| match r.state() {
                    EndpointState::Pending | EndpointState::Ready => {
                        let was_ready = r.state() == EndpointState::Ready;
                        r.state
                            .store(EndpointState::Abandoned as u8, Ordering::Release);
                        r.root = Oop::NULL;
                        publish_receiver_slot(heap, receiver, tr::STATE, abandoned);
                        // No answer is accepted from here on (§19.12.12). The request below wakes
                        // the producer; so does another one that came before it.
                        if let Some(channel) = r.channel {
                            drop(interp.ledger.close_channel(channel, Closing::Withdraw));
                        }
                        Some(Ok((was_ready, r.region, r.unit, r.producer)))
                    }
                    EndpointState::Claimed => Some(Err(())),
                    _ => None,
                })
                .flatten();
            let (was_ready, region, unit, producer) = match decided {
                Some(Ok(decided)) => decided,
                Some(Err(())) => return claimed_error(interp, heap, process),
                None => return ret(receiver),
            };
            if was_ready {
                if let (Some(region), Some(unit)) = (region, unit)
                    && interp
                        .authority
                        .discard(RegionId(region), UnitId(unit))
                        .is_ok()
                {
                    interp.ledger.note_discarded_unit();
                }
                interp.quiesce(heap, process, &[Domain::Escrow]);
            } else if let Some(producer) = producer
                && let CancelOutcome::Requested(pid) = interp.ledger.request_cancel(producer)
            {
                interp.sched.wake(pid);
            }
            // The handshake is a GC point: the receiver is read afresh.
            let receiver = call.receiver(process);
            free_if_producer_settled(interp, heap, receiver, idx);
            ret(receiver)
        }
    }
}

/// `TransferResult class >> root: anObject unit: aTransferUnit` (`transferResultCreate`;
/// §4.18.2, §33.5): the read-only descriptor a transfer-mode child answers. Fails into the body
/// for anything but a sealed `TransferUnit` whose region the current process owns (the body
/// signals `InvalidArgument`, `TransferStateError` or `OwnershipError`) and inside a
/// transaction; a root that is neither storage in the unit nor a value, shared or protocol
/// object signals `BoundaryViolation` here (the unit's outgoing references are validated at
/// publication, §4.17.2).
pub fn result_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (root, unit_object) = (call.arg(process, 0), call.arg(process, 1));
    if process.txn.is_some() {
        return fail();
    }
    let Some((region, unit)) = interp.transfer_unit_parts(heap, unit_object) else {
        return fail();
    };
    let Some(record) = interp.authority.region(region) else {
        return fail();
    };
    if record.sealed != Some(unit) {
        return fail();
    }
    if !Principal::of(&process.authority).holds(record.domain) {
        // The body signals `OwnershipError` (§4.18.2: the producer must own the whole unit;
        // a turn produces from a region of its actor, ADR-017 A.3).
        return fail();
    }
    let root_ok = !root.is_reference() || {
        let tag = heap.tag(root);
        tag == Tag::VALUE
            || tag == Tag::RUNTIME
            || tag.0 == mt_core::layout::IMAGE_SHARED_TAG
            || interp.authority.region_of_tag(tag) == Some(region)
    };
    if !root_ok {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::BOUNDARY_VIOLATION,
            "the root of a transfer result must be storage in the unit or a value",
        );
    }
    let class = interp.require_class(w::TRANSFER_RESULT)?;
    // A read-only descriptor the runtime creates (ADR-018 C.2): never fresh storage.
    let result = interp.alloc_runtime_instance(heap, process, class, 0)?;
    if heap.len(result) < transfer_result::SLOT_COUNT {
        return Err(VmError::Layout("TransferResult slots"));
    }
    let (root, unit_object) = (call.arg(process, 0), call.arg(process, 1));
    rt_set_slot(heap, result, transfer_result::UNIT, unit_object)?;
    rt_set_slot(heap, result, transfer_result::ROOT, root)?;
    // A read-only descriptor; the boundary engine admits it only as a transfer-mode result.
    heap.set_tag(result, Tag::VALUE);
    ret(result)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::atomic::AtomicUsize;

    use mt_core::{ClassIndex, WorkerId};
    use mt_heap::{HeapConfig, RootSet};

    use super::*;

    /// How often the receivers are settled anew: a million settlements in all.
    const ROUNDS: i64 = 2_000;

    /// Spins until `done`. The other thread gets the core now and then, should there be one alone.
    fn spin_until(done: impl Fn() -> bool) {
        let mut turns = 0_u32;
        while !done() {
            turns = turns.wrapping_add(1);
            if turns.is_multiple_of(4096) {
                std::thread::yield_now();
            } else {
                std::hint::spin_loop();
            }
        }
    }

    /// Settles a receiver as `Interpreter::take_endpoint_step` does, with `payload` for all of it.
    fn settle(heap: &mut Heap, receiver: Oop, payload: Oop, nil: Oop) {
        rt_set_slot(heap, receiver, tr::RESULT, payload).unwrap();
        rt_set_slot(heap, receiver, tr::ORIGIN, payload).unwrap();
        publish_receiver_slot(heap, receiver, tr::STATE, payload);
        publish_receiver_slot(heap, receiver, tr::ENDPOINT, nil);
    }

    #[test]
    fn whoever_finds_the_endpoint_cleared_finds_the_settled_state() {
        // ADR-011, "Handle publication"; ADR-015: the recipient reads its receiver without the lock
        // that the settling worker holds. Two threads on one heap, in step from receiver to
        // receiver; between the two stores and the two loads of one receiver nothing orders them
        // but the fences. Two loads of one cache line hardly change their order, so the receivers lie at
        // every offset in a line that an object can have, and some have the two slots in different ones.
        // In three runs each on an Apple M4 Max, the recipient read an old state or result 35 to 3,220
        // times without the fences, 210 to 527 times with the release fence alone, 109 to 189 times with
        // the acquire fence alone and never with both.
        let mut heap = Heap::new(HeapConfig {
            workers: 2,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let request = AllocRequest::pointers(class, tr::SLOT_COUNT).with_tag(Tag::RUNTIME);
        let filler = AllocRequest::pointers(class, 1);
        let receivers: Vec<Oop> = (0..512)
            .map(|_| {
                heap.alloc(WorkerId(0), &mut roots, filler).unwrap();
                heap.alloc(WorkerId(0), &mut roots, request).unwrap()
            })
            .collect();
        let offsets: HashSet<u64> = (receivers.iter())
            .map(|receiver| receiver.address().unwrap() % 128)
            .collect();
        assert_eq!(offsets.len(), 16, "of the 16 words in 128 bytes");
        // Any reference does for nil: it is no index.
        let nil = receivers[0];
        let live = small(EndpointIdx::new(1, 1).pack().unwrap());
        for &receiver in &receivers {
            rt_set_slot(&mut heap, receiver, tr::ENDPOINT, live).unwrap();
        }
        let mut recipient = heap.shared().clone().attach(WorkerId(1));
        // How many settlements the recipient has read: the next receiver is settled, and the last one
        // made pending again, only then.
        let read = AtomicUsize::new(0);
        // Counted and not asserted there: the settling thread waits for every reading.
        let stale = AtomicUsize::new(0);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                let heap = &mut recipient;
                for round in 1..=ROUNDS {
                    for &receiver in &receivers {
                        // Its slots are in this core's cache, as after an earlier look.
                        let _ = rt_slot(heap, receiver, tr::STATE);
                        spin_until(|| endpoint_of(heap, receiver).is_none());
                        let seen = [tr::STATE, tr::RESULT, tr::ORIGIN]
                            .map(|slot| rt_slot(heap, receiver, slot).unwrap());
                        if seen != [small(round); 3] {
                            stale.fetch_add(1, Ordering::Relaxed);
                        }
                        read.fetch_add(1, Ordering::Release);
                    }
                }
            });
            let mut settled = 0;
            for round in 1..=ROUNDS {
                for &receiver in &receivers {
                    settle(&mut heap, receiver, small(round), nil);
                    settled += 1;
                    spin_until(|| read.load(Ordering::Acquire) == settled);
                    rt_set_slot(&mut heap, receiver, tr::ENDPOINT, live).unwrap();
                }
            }
        });
        assert_eq!(
            stale.into_inner(),
            0,
            "of {} settlements",
            read.into_inner()
        );
    }
}
