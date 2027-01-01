//! Transfer units (§4.17; ADR-011 C.4): `transferUnitDefine` seals an owned region into a unit
//! and answers its read-only `TransferUnit` descriptor, `transferUnitUnseal` dissolves it while
//! nothing is in escrow. Endpoints, claim and abandonment (§4.18–4.20) arrive with the second
//! round of this crate, once the ledger holds endpoint records.
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): both rows are `Forbidden` inside a
//! transaction (§16.6: transfer-unit definition and dissolution), refused by the effect gate
//! before their functions run.

use mt_core::Tag;
use mt_core::layout::{transfer_unit as tu, well_known_classes as w};
use mt_heap::Heap;
use mt_interp::{Interpreter, PrimCall};
use mt_process::Process;

use crate::support::{Out, Pins, fail, is_well_known, ret, rt_set_slot, small};

/// `TransferUnit class >> define: anOwnedRegion` (§4.17.1; ADR-011 C.4): the region must be
/// owned by the current process and unsealed (`tables.seal`); answers the read-only descriptor
/// naming the region and the unit id. Fails (the body signals `OwnershipError`, `RegionSealed`
/// or `TransactionEffectError`) otherwise, and before any effect. The region is the one the
/// handle's runtime-protected control names (`Interpreter::owned_region_parts`; slice WS-RG): a
/// handle over a descriptor its maker filled sealed the process's home region, whose transfer left
/// the process without a region it could signal an error in. Such a handle is `OwnershipError`.
pub fn unit_define(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let owned = call.arg(process, 0);
    // A shared region of ordinary objects never becomes a transfer unit, nor do its objects
    // (§4.14.5 "Management"; ADR-019 J.6): `OwnershipError` before any effect, whoever asks — its
    // manager included, whose management capability registers and lends but never transfers.
    if is_well_known(interp, heap, owned, w::SHARED_REGION) && process.txn.is_none() {
        return crate::support::signal_named(
            interp,
            heap,
            process,
            call,
            "OwnershipError",
            "a shared region and its objects never become a transfer unit",
        );
    }
    if !is_well_known(interp, heap, owned, w::OWNED_REGION) || process.txn.is_some() {
        return fail();
    }
    let Some((region, descriptor)) = interp.owned_region_parts(heap, owned) else {
        return crate::support::signal_named(
            interp,
            heap,
            process,
            call,
            "OwnershipError",
            "define: takes an OwnedRegion the runtime made, with its own descriptor and control",
        );
    };
    let Some(unit_class) = interp.well_known_class(w::TRANSFER_UNIT) else {
        return fail();
    };
    // Authority first: the seal is the acceptance; the descriptor allocation follows and is
    // undone by unsealing if it fails.
    // A turn seals a region of its actor for a transfer out (ADR-017 A.3; §14.3).
    let unit = match interp.authority.seal(&process.authority, region) {
        Ok(unit) => unit,
        // A live grant over the region (ADR-018 C.8): defining a unit is a structural change.
        Err(mt_core::ErrorCategory::BorrowConflict) => {
            return crate::support::signal_named(
                interp,
                heap,
                process,
                call,
                "BorrowConflict",
                "a live grant covers the region: it cannot become a transfer unit while lent",
            );
        }
        // The owner is asked before the seal: a region that was handed over may be sealed still, by
        // its new owner's unit (§4.17.5).
        Err(mt_core::ErrorCategory::OwnershipError) => {
            return crate::support::signal_named(
                interp,
                heap,
                process,
                call,
                "OwnershipError",
                "only the owner of the region may define a transfer unit over it",
            );
        }
        Err(_) => return fail(),
    };
    let pins = Pins::open(interp);
    let descriptor = pins.hold(interp, descriptor);
    // A read-only descriptor the runtime creates (ADR-018 C.2): never fresh storage.
    let allocated = interp.alloc_runtime_instance(heap, process, unit_class, 0);
    let descriptor = pins.get(interp, descriptor);
    pins.release(interp);
    let unit_object = match allocated {
        Ok(oop) => oop,
        Err(mt_interp::VmError::Allocation(_)) => {
            let _ = interp.authority.unseal(region, unit);
            return fail();
        }
        Err(e) => return Err(e),
    };
    if heap.len(unit_object) < tu::SLOT_COUNT {
        return Err(mt_interp::VmError::Layout("TransferUnit slots"));
    }
    rt_set_slot(heap, unit_object, tu::REGION, descriptor)?;
    rt_set_slot(heap, unit_object, tu::UNIT, small(unit.0 as i64))?;
    // A read-only identity descriptor: it grants nothing and passes every boundary.
    heap.set_tag(unit_object, Tag::VALUE);
    // Whoever owns the region finds it through the region's control (§4.17.5).
    interp.authority.set_region_unit(region, unit, unit_object);
    ret(unit_object)
}

/// `TransferUnit >> unseal` (§4.17.3): the owner of the region dissolves the unit while it is
/// neither in escrow nor being accepted. Fails (the body signals `TransferStateError` or
/// `OwnershipError`) otherwise.
pub fn unit_unseal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let unit_object = call.receiver(process);
    let Some((region, unit)) = interp.transfer_unit_parts(heap, unit_object) else {
        return fail();
    };
    if !interp.authority.owns(&process.authority, region) {
        return fail();
    }
    if interp
        .authority
        .region(region)
        .is_some_and(|r| r.escrow.is_some())
    {
        return fail();
    }
    match interp.authority.unseal(region, unit) {
        Ok(()) => ret(unit_object),
        Err(_) => fail(),
    }
}
