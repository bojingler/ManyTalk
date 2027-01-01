//! Transfer units (§4.17; ADR-011 C.4): `transferUnitDefine` seals an owned region into a unit
//! and answers its read-only `TransferUnit` descriptor, `transferUnitUnseal` dissolves it while
//! nothing is in escrow. Endpoints, claim and abandonment (§4.18–4.20) arrive with the second
//! round of this crate, once the ledger holds endpoint records.
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): these two rows are `Forbidden` inside a
//! transaction (§16.6: transfer-unit definition and dissolution), refused by the effect gate
//! before their functions run.
//!
//! The argument by which a message hands a unit to an actor (§15.11.2) is here as well:
//! `transferArgumentCreate`, `transferArgumentPart` and `transferArgumentIsAccepted`. A transaction permits
//! the first two, which change no authority and nothing that is older than the attempt. The acceptance is
//! `mt_interp`'s (`actors.rs`).

use mt_authority::{Principal, RegionId, UnitId};
use mt_core::layout::{transfer_argument as ta, transfer_unit as tu, well_known_classes as w};
use mt_core::{Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall, TransferArgumentParts};
use mt_process::Process;

use crate::support::{Out, Pins, fail, is_well_known, ret, rt_set_slot, rt_slot, small};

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
/// neither in escrow nor being accepted. `OwnershipError` for everybody else. Fails otherwise (the body
/// signals `TransferStateError`).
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
    // Who doesn't own the region learns nothing else about its unit, not even whether it is there still
    // (§4.17.5, §15.11.3).
    if !interp.authority.owns(&process.authority, region) {
        return crate::support::signal_named(
            interp,
            heap,
            process,
            call,
            "OwnershipError",
            "only the owner of the region may unseal it",
        );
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

/// The `TransferArgument` that the runtime made and that the receiver of `call` is, with what it holds.
fn argument_of(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> Option<(Oop, TransferArgumentParts)> {
    let argument = call.receiver(process);
    let parts = interp.transfer_argument_parts(heap, argument)?;
    Some((argument, parts))
}

/// `TransferArgument class >> root: anObject unit: aTransferUnit` (`transferArgumentCreate`; §15.11.2): the
/// argument by which a message hands the unit to an actor. Fails into the body for anything but a sealed
/// `TransferUnit` whose region the current process or its actor owns; a root that is neither storage in the
/// unit nor a value, a shared or a protocol object signals `BoundaryViolation` here. The unit's members
/// are judged when a message is accepted. It changes no authority, and a transaction permits it.
///
/// Who doesn't own the region learns nothing else about its unit ([`unit_in_hand`]).
pub fn argument_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (root, unit_object) = (call.arg(process, 0), call.arg(process, 1));
    let Some((region, unit)) = interp.transfer_unit_parts(heap, unit_object) else {
        return fail();
    };
    if let Some(out) = unit_in_hand(interp, heap, process, call, region, unit) {
        return out;
    }
    let Some(class) = interp.global_class(heap, "TransferArgument") else {
        return fail();
    };
    if !is_root_of(interp, heap, region, root) {
        return crate::support::signal_named(
            interp,
            heap,
            process,
            call,
            "BoundaryViolation",
            "the root of a transfer argument must be storage in the unit or a value",
        );
    }
    let request = AllocRequest::pointers(class, ta::SLOT_COUNT).with_tag(Tag::RUNTIME);
    let argument = interp.alloc(heap, process, request)?;
    let (root, unit_object) = (call.arg(process, 0), call.arg(process, 1));
    rt_set_slot(heap, argument, ta::UNIT, unit_object)?;
    rt_set_slot(heap, argument, ta::ROOT, root)?;
    rt_set_slot(heap, argument, ta::STATE, small(ta::PREPARED))?;
    ret(argument)
}

/// The refusal of `TransferArgument root:unit:` or `TransferResult root:unit:` unless `unit` seals `region` and the
/// current process or its actor owns that: `OwnershipError` first, and `TransferStateError` for its owner
/// alone, if the unit has been dissolved or another one seals the region now (§4.17.5, §15.11.3).
pub(crate) fn unit_in_hand(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
    unit: UnitId,
) -> Option<Out> {
    let record = interp.authority.region(region);
    let owned = record.filter(|r| Principal::of(&process.authority).holds(r.domain));
    let (class, why) = match owned {
        Some(record) if record.sealed == Some(unit) => return None,
        Some(_) => ("TransferStateError", "the unit has been dissolved"),
        None => (
            "OwnershipError",
            "only the owner of a unit may hand it over",
        ),
    };
    Some(crate::support::signal_named(
        interp, heap, process, call, class, why,
    ))
}

/// Whether `root` may be the root of the unit over `region` (§4.18.2, §15.11.2): storage in the unit, or a value,
/// a shared or a protocol object, whose references are judged at the transfer.
pub(crate) fn is_root_of(interp: &Interpreter, heap: &Heap, region: RegionId, root: Oop) -> bool {
    if !root.is_reference() {
        return true;
    }
    let tag = heap.tag(root);
    tag == Tag::VALUE
        || tag == Tag::RUNTIME
        || tag.0 == mt_core::layout::IMAGE_SHARED_TAG
        || interp.authority.region_of_tag(tag) == Some(region)
}

/// `TransferArgument >> isAccepted` (`transferArgumentIsAccepted`; §15.11.2): whether a message or a creation
/// has been accepted with the argument. For everybody who holds it.
pub fn argument_is_accepted(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match argument_of(interp, heap, process, call) {
        Some((_, parts)) => ret(interp.boolean(parts.accepted)),
        None => fail(),
    }
}

/// `TransferArgument >> root`, `unit` and `region` (`transferArgumentPart`, with 0, 1 and 2; §15.11.2): for the
/// domain that owns the unit's region, the sender's before the acceptance and the actor's after it. Fails
/// for every other execution; the body signals `OwnershipError`.
pub fn argument_part(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some((argument, parts)) = argument_of(interp, heap, process, call) else {
        return fail();
    };
    if !interp
        .authority
        .has_control_of(&process.authority, parts.region)
    {
        return fail();
    }
    match call.arg(process, 0).small_integer_value() {
        Some(0) => ret(parts.root),
        Some(1) => ret(rt_slot(heap, argument, ta::UNIT)?),
        Some(2) => ret(interp.region_handle(heap, process, parts.region)?),
        _ => fail(),
    }
}
