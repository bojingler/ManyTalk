//! The wait at which an observation delivers restart offers (§19.12.9, §19.12.12; ADR-041 J):
//! `offerAwait` of a `Future`, of a `ScopedResult` and of a `TaskScope`. Answering and declining are
//! `mt_interp::channels`'.
//!
//! An observation whose caller supervises never parks in its own primitive: that one fails into its
//! method body, which waits here in a loop, handles each offer as an ordinary send, and observes
//! again once the producer has settled. A supervising process parked in `futureValue` would be
//! woken by a later offer in a wait that delivers nothing.

use mt_core::layout::{future_object as fo, scoped_result as sr, well_known_classes as w};
use mt_core::{ChannelIdx, ChildIdx, Pid};
use mt_heap::Heap;
use mt_interp::structured::checked_scope;
use mt_interp::{Interpreter, PrimCall, PrimResult, VmError, channels};
use mt_process::{Process, WaitReason};

use crate::futures::{self, handle_state, park_while_pending};
use crate::structured;
use crate::support::{Out, fail, is_scheduled, is_well_known, ret, rt_int, signal_well_known};

/// Whether `process` is the supervising process of `future`'s producer (§19.12.12: the process that
/// created it), settled or not. `false` for an unsupervised producer.
pub(crate) fn supervises(heap: &Heap, process: &Process, future: mt_core::Oop) -> bool {
    rt_int(heap, future, fo::SUPERVISOR) == Ok(Pid(process.pid).as_small())
}

/// `privateAwaitOffer: aBoolean` of `Future`, `ScopedResult` and `TaskScope` (`offerAwait`): waits for
/// an offer that the calling process answers for or for the settlement of the producer, whichever is
/// first, and answers the `LiveOffer`, or `nil` when the producer has settled. Of a future the offers
/// are its producer's, of a scoped result and of a scope those of all supervised children of the
/// scope. A scope's wait ends when `nextSettled` has something to answer ([`await_in_scope`]).
///
/// Only the supervising process may call it — `OwnershipError` before anything is observed, also of
/// an unsupervised future —, of a scoped result and of a scope the scope's owner. With `true` the call
/// is the data delivery of `awaitOutcomeOrOffer`, which answers every pending offer; with `false` one
/// whose condition the process is handling is left out.
pub fn offer_await(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let handle = call.receiver(process);
    let of_scope = is_well_known(interp, heap, handle, w::SCOPED_RESULT);
    if call.arity != 1 || !is_scheduled(interp, process) {
        return fail();
    }
    if is_well_known(interp, heap, handle, w::TASK_SCOPE) {
        return await_in_scope(interp, heap, process, call);
    }
    if of_scope {
        if let Some(out) = structured::owner_check(interp, heap, process, call)? {
            return Ok(out);
        }
    } else if !futures::is_future(interp, heap, handle) {
        return fail();
    } else if !supervises(heap, process, handle) {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "only the process that created the child with an offer channel waits for its offers \
             (§19.12.9)",
        );
    }
    if handle_state(heap, handle)? != interp.outcome_symbols().pending {
        return ret(interp.nil());
    }
    // A scoped result's first slots are a future's (ADR-018 A.2). A producer that settles here has
    // no record and no channel any more; the wait below reads its handle again.
    const { assert!(fo::CHILD == sr::CHILD) };
    let channel = if of_scope {
        channels::scope_of_result(heap, handle)
            .and_then(|scope| interp.ledger.channel_of_scope(scope))
    } else {
        rt_int(heap, handle, fo::CHILD)
            .ok()
            .and_then(ChildIdx::unpack)
            .and_then(|child| interp.ledger.channel_of(child))
    };
    if let Some(channel) = channel
        && let Some(live) = next_offer(interp, heap, process, call, channel)?
    {
        return Ok(live);
    }
    let checkpoint = (!of_scope).then_some(futures::AWAIT_PARKED).flatten();
    match park_while_pending(interp, heap, process, call, handle, checkpoint, true)? {
        Some(out) => Ok(out),
        None => ret(interp.nil()),
    }
}

/// The `LiveOffer` for the earliest pending offer of `channel`, without those that the process is
/// handling unless the call asks for every one. `None` where there is none: the process then waits for
/// the next, as the channel notes.
fn next_offer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    channel: ChannelIdx,
) -> Result<Option<PrimResult>, VmError> {
    let handled = if call.arg(process, 0) == interp.boolean(true) {
        Vec::new()
    } else {
        interp.handled_offers(heap, process)
    };
    let Some(offer) = interp.ledger.next_offer(channel, None, &handled, true) else {
        return Ok(None);
    };
    let live = interp.new_live_offer(heap, process, offer)?;
    ret(live).map(Some)
}

/// The wait of `TaskScope >> nextSettled` in a scope with supervised children (§19.12.12): for an offer
/// of one of them, or until a child has settled that the operation has not answered or none is
/// unfinished. `nil` then, and the operation looks again. A child that has settled goes before an
/// offer, as in a result request.
fn await_in_scope(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(interp, heap, process, call, "wait for the children of")? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    if !interp.ledger.awaits_settled(scope, false) {
        return ret(interp.nil());
    }
    if let Some(channel) = interp.ledger.channel_of_scope(scope)
        && let Some(live) = next_offer(interp, heap, process, call, channel)?
    {
        return Ok(live);
    }
    // One that settled since the look above is found here, under the lock that the settlement takes.
    if interp.ledger.awaits_settled(scope, true) {
        return Ok(PrimResult::Park(WaitReason::Scope(scope)));
    }
    ret(interp.nil())
}
