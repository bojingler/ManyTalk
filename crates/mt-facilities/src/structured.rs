//! The primitives of structured execution (ADR-018 J; `corpus/PRIMITIVES.md` "Structured
//! execution"): task scopes, scoped results and child authorities, parallel collections and
//! reductions, leases, footprints and grants, their diagnostics, and `Array >> asReadOnlyCopy`.
//!
//! The implementations live below this crate, beside the machinery they share — the executor's
//! settlement of structured children (`mt_interp::structured`) and the barrier
//! (`mt_interp::primitives`' ownership module); this module is the table's view of them, as
//! `actors` is for ADR-017. Slice M4.0 registered every row failing into its method body (A.6,
//! N); the streams fill the implementations without changing a row.
//!
//! The observations of a `ScopedResult` (E.7) are implemented here rather than in
//! `mt_interp::structured` (WS-F3's departure from J): they share the future observation's wait,
//! its materialisation of packed minimal records and its `Outcome` (`futures`), which need the
//! facilities' encoder. A `ScopedResult`'s first four slots are a `Future`'s (A.2), so the same
//! code reads both — and parks on both: since the Foundation revision of 2026-10-19 a fork's
//! result is observed once that fork has settled, before or after its scope settles (§10.3).
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): the three observations implemented
//! here are `Forbidden` inside a transaction (H.2: waits and lifecycle observations), refused by
//! the effect gate before their functions run, so their trusted accesses never run inside an
//! attempt.

use mt_core::layout::{scoped_result as sr, well_known_classes as w};
use mt_core::{Pid, Tag};
use mt_heap::Heap;
use mt_interp::{Interpreter, PrimCall, PrimResult, VmError, channels, primitives, structured};
use mt_process::{FaultCompletion, Process};

use crate::PrimFn;
use crate::futures::{handle_state, outcome_of_receiver, park_while_pending};
use crate::support::{
    Out, Pins, fail, is_well_known, ret, rt_set_slot, rt_slot, signal_well_known, slot_index_of,
    sym,
};

/// `TaskScope class >> privateRun:` (E.2, E.6).
pub(crate) const SCOPE_RUN: PrimFn = structured::prim_scope_run;
/// `TaskScope >> privateFork:plan:` and `privateForkAll:plan:` (E.3).
pub(crate) const SCOPE_FORK: PrimFn = structured::prim_scope_fork;
/// `TaskScope >> join` (E.5).
pub(crate) const SCOPE_JOIN: PrimFn = structured::prim_scope_join;
/// `TaskScope >> cancel` (§10.5; ADR-018's amendment on the owner's cancellation).
pub(crate) const SCOPE_CANCEL: PrimFn = structured::prim_scope_cancel;
/// `TaskScope >> keepSettled` (§10.3).
pub(crate) const SCOPE_KEEP_SETTLED: PrimFn = structured::prim_scope_keep_settled;
/// `TaskScope >> nextSettled` (§10.3).
pub(crate) const SCOPE_NEXT_SETTLED: PrimFn = structured::prim_scope_next_settled;
/// `TaskScope >> state`, `isCancelled`, `recordedOutcome` (E.2).
pub(crate) const SCOPE_STATE: PrimFn = structured::prim_scope_state;
/// `ScopedResult >> value` (E.7).
pub(crate) const SCOPED_RESULT_VALUE: PrimFn = scoped_result_value;
/// `ScopedResult >> outcome` (E.7).
pub(crate) const SCOPED_RESULT_OUTCOME: PrimFn = scoped_result_outcome;
/// `ScopedResult >> state` (E.7 as amended).
pub(crate) const SCOPED_RESULT_STATE: PrimFn = scoped_result_state;
/// `privateParallel:kind:plan:` of `Collection` and `ValueSequence` (F.2–F.5).
pub(crate) const COLLECTION_RUN: PrimFn = structured::prim_collection_run;
/// `privateReduce:initial:structure:plan:` of `Collection` and `ValueSequence` (F.6).
pub(crate) const REDUCTION_RUN: PrimFn = structured::prim_reduction_run;
/// `ChildAuthority >> allocationNamed:`, `allocations`, `leases` (E.1).
pub(crate) const CHILD_AUTHORITY_AT: PrimFn = structured::prim_child_authority_at;
/// `BorrowLease >> return`, `AllocationLease >> return` (B.6).
pub(crate) const LEASE_RETURN: PrimFn = primitives::lease_return;
/// `isReturned`, `footprint`, `destination`, `isDelegable`, `isDefault` (B.2, A9.3–A9.4).
pub(crate) const LEASE_STATE: PrimFn = primitives::lease_state;
/// `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`
/// (C.7).
pub(crate) const LEASE_TEMPORARY_FOOTPRINTS: PrimFn = primitives::lease_temporary_footprints;
/// `FootprintDescriptor >> release` (C.7).
pub(crate) const FOOTPRINT_RELEASE: PrimFn = primitives::footprint_release;
/// `RegionControl >> wholeRegionFootprint` (B.3).
pub(crate) const REGION_WHOLE_FOOTPRINT: PrimFn = primitives::region_whole_footprint;
/// `SharedStorageControl >> footprint` (B.5).
pub(crate) const SHARED_STORAGE_FOOTPRINT: PrimFn = primitives::shared_storage_footprint;
/// `SharedStorageControl >> registerRangeFrom:length:` (§4.14.1).
pub(crate) const SHARED_STORAGE_REGISTER_RANGE: PrimFn = primitives::shared_storage_register_range;
/// `SharedStorageControl >> registerDisjointRanges:` (§4.14.1).
pub(crate) const SHARED_STORAGE_REGISTER_DISJOINT_RANGES: PrimFn =
    primitives::shared_storage_register_disjoint_ranges;
/// `SharedStorageControl >> unregister:` (§4.14.1, §4.13.5).
pub(crate) const SHARED_STORAGE_UNREGISTER: PrimFn = primitives::shared_storage_unregister;
/// `SharedStorageControl >> registeredFootprints`.
pub(crate) const SHARED_STORAGE_REGISTERED_FOOTPRINTS: PrimFn =
    primitives::shared_storage_registered_footprints;
/// `RuntimeDiagnostics class >> leases` (K).
pub(crate) const LEASES_SNAPSHOT: PrimFn = primitives::leases_snapshot;
/// `RuntimeDiagnostics class >> scopes` (K).
pub(crate) const SCOPES_SNAPSHOT: PrimFn = structured::prim_scopes_snapshot;
/// `OwnedRegion >> grants` (K).
pub(crate) const REGION_GRANTS: PrimFn = primitives::region_grants;
/// `Array >> regionAt:` (§11.9.3).
pub(crate) const ARRAY_REGION_AT: PrimFn = structured::prim_array_region_at;
/// `Array >> asReadOnlyCopy` (F.7).
pub(crate) const ARRAY_AS_READ_ONLY_COPY: PrimFn = structured::prim_array_as_read_only_copy;
/// `SafeCallable >> privateLeaseGranted` (B.7, I; WS-F3.6): a sequential lending's invocation
/// arrives at `#leaseGranted` as it starts.
pub(crate) const CALLBACK_LEASE_GRANTED: PrimFn = structured::prim_callback_lease_granted;

/// The owner check every observation of a `ScopedResult` makes first (E.7, §10.9):
/// `OwnershipError` before anything is inspected for any other process. `None` when the
/// observation may proceed.
pub(crate) fn owner_check(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Option<PrimResult>, VmError> {
    let handle = call.receiver(process);
    // Slice WS-K34: the runtime's own handle (runtime-protected), never a look-alike.
    if !is_well_known(interp, heap, handle, w::SCOPED_RESULT)
        || heap.len(handle) < sr::SLOT_COUNT
        || heap.tag(handle) != Tag::RUNTIME
    {
        return fail().map(Some);
    }
    let owner = rt_slot(heap, handle, sr::OWNER)?
        .small_integer_value()
        .and_then(Pid::from_small);
    if owner != Some(Pid(process.pid)) {
        return signal_well_known(
            interp,
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "only the scope's owner may observe its results",
        )
        .map(Some);
    }
    Ok(None)
}

/// The checks both result requests of a `ScopedResult` make first (E.7 as amended; §10.3 as
/// revised on 2026-10-19): the owner only, then the fork's own settlement — a request before it
/// parks the owner on the fork's record, a managed wait and so a cancellation point (§8.4), which
/// neither closes the scope nor begins its settlement; the fork's settlement wakes it, its
/// authority returned before its outcome became visible (D.3, §4.22.7), and the primitive runs
/// again. `None` when the observation may proceed: the fork is terminal, and the handle's state
/// was read with acquire ordering, pairing with the release of `publish_outcome`.
///
/// In a scope with an offer channel the request fails into its method body instead of parking,
/// whichever child it waits for: the owner's wait delivers the offers of all supervised children of
/// the scope (§19.12.12; [`crate::offer_wait`]).
fn checked_observation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Option<PrimResult>, VmError> {
    if let Some(out) = owner_check(interp, heap, process, call)? {
        return Ok(Some(out));
    }
    let handle = call.receiver(process);
    if channels::scope_offers(interp, heap, handle)
        && handle_state(heap, handle)? == interp.outcome_symbols().pending
    {
        return Ok(Some(PrimResult::Fail));
    }
    park_while_pending(interp, heap, process, call, handle, None, false)
}

/// `ScopedResult >> value` (`scopedResultValue`, ADR-018 E.7 as amended): the fork's result once
/// the fork has settled, waiting for it before; for a failed or cancelled fork a `NoResult`
/// carrying its `Outcome` is signalled — an observation error, never a new child failure and
/// never the aggregate again (§10.3).
fn scoped_result_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(out) = checked_observation(interp, heap, process, call)? {
        return Ok(out);
    }
    let handle = call.receiver(process);
    let state = rt_slot(heap, handle, sr::STATE)?;
    if state == interp.outcome_symbols().completed {
        return ret(rt_slot(heap, handle, sr::OUTCOME)?);
    }
    let failed = state == interp.outcome_symbols().failed;
    let Some(outcome) = outcome_of_receiver(interp, heap, process, call)? else {
        return fail();
    };
    let class = interp.require_class(w::NO_RESULT)?;
    let pins = Pins::open(interp);
    let outcome_h = pins.hold(interp, outcome);
    let name = sym(interp, heap, process, "outcome");
    let name_h = name.map(|name| pins.hold(interp, name));
    let message = if failed {
        "the child failed: it has no result"
    } else {
        "the child was cancelled: it has no result"
    };
    let exception = interp.new_exception(heap, process, class, message);
    let outcome = pins.get(interp, outcome_h);
    let name = name_h.map(|h| pins.get(interp, h));
    pins.release(interp);
    let exception = exception?;
    let class_object = interp.class_object(heap, class)?;
    if let Some(slot) = slot_index_of(interp, heap, class_object, name?)?
        && slot < heap.len(exception)
    {
        rt_set_slot(heap, exception, slot, outcome)?;
    }
    process.stack.truncate(call.base - 1);
    Ok(PrimResult::Control(interp.signal_existing(
        heap,
        process,
        exception,
        FaultCompletion::PushValue,
    )))
}

/// `ScopedResult >> outcome` (`scopedResultOutcome`, ADR-018 E.7 as amended, §9.8): the fork's
/// `Outcome` as data once the fork has settled, waiting for it before — a fresh read-only wrapper
/// over the same payload identity.
fn scoped_result_outcome(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(out) = checked_observation(interp, heap, process, call)? {
        return Ok(out);
    }
    match outcome_of_receiver(interp, heap, process, call)? {
        Some(outcome) => ret(outcome),
        None => fail(),
    }
}

/// `ScopedResult >> state` (`scopedResultState`, ADR-018 E.7 as amended; §10.3: the owner may
/// inspect whether a child has settled without waiting): `#pending` until the fork has settled,
/// then `#completed`, `#failed` or `#cancelled`. Owner only.
fn scoped_result_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(out) = owner_check(interp, heap, process, call)? {
        return Ok(out);
    }
    ret(handle_state(heap, call.receiver(process))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_observations_are_the_facilities_own() {
        // E.7: the two observations are registered from here, every other row from below. Slice
        // WS-K61's audit: a linker that folds identical functions cannot mislead these addresses —
        // the first compares a function with itself, the second this module's observation with
        // the one-line failing entry below, whose machine code differs.
        assert!(std::ptr::fn_addr_eq(
            SCOPED_RESULT_VALUE,
            scoped_result_value as PrimFn
        ));
        assert!(!std::ptr::fn_addr_eq(
            SCOPED_RESULT_VALUE,
            structured::prim_scoped_result_value as PrimFn
        ));
    }
}
