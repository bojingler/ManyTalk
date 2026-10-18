//! Owned regions, the allocation domain, footprint registration and the structural mutation
//! `basicResize:` (`corpus/PRIMITIVES.md` "Ownership", §4.12–4.13).
//!
//! Registrations are records in the authority tables (`FootprintId`); each is described to
//! Smalltalk by a read-only `FootprintDescriptor` object carrying the id in a hidden slot. The
//! region's `RegionControl` (a root of the tables) lists its descriptors in registration order,
//! which is how `basicResize:` finds the ranges a shrink cannot preserve.

use mt_authority::shared as cells;
use mt_authority::{
    AccessFault, AuthorityContext, Coverage, FootprintId, FootprintKind, GrantRefusal,
    GrantRequest, Principal, RegionId, Selection, SubdivisionId, resolve_object,
};
use mt_core::layout::{IMAGE_SHARED_TAG, well_known_classes};
use mt_core::{
    AllocationClass, Branch, FaultOperation, InjectionPoint, LeaseIdx, NoAllocZone, Oop, Pid, Tag,
};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{Holder, Issuer, LeaseInit, Reservation, ReturnStep};
use mt_process::{FaultCompletion, Process};

use super::objects::{indexed_size, instance_size};
use super::{PrimCall, PrimResult, fault, int_arg};
use crate::placeholders::{
    footprint_descriptor_object as fd, global_names, owned_region_object,
    region_control_object as rc, region_descriptor_object,
};
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// `OwnedRegion class >> create` (§4.12.1): a fresh region owned by the current process, its
/// descriptor and its runtime-protected control (with an empty registration list), established
/// together.
pub fn region_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(descriptor_class), Some(control_class)) = (
        interp.global_class(heap, global_names::REGION_DESCRIPTOR),
        interp.global_class(heap, global_names::REGION_CONTROL),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let Some(owned_class) = interp.well_known_class(well_known_classes::OWNED_REGION) else {
        return Ok(PrimResult::Fail);
    };
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    if process.txn.is_some() {
        return Ok(PrimResult::Fail);
    }
    // The admission hook before anything is established (ADR-011 G; X-27.6.10 row 1): a denied
    // allocation leaves no region, no descriptor and no control behind.
    if interp
        .ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::RegionCreate,
        )
        .is_err()
    {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "region bookkeeping could not be allocated",
        );
    }
    // The runtime-internal checkpoint before acceptance (ADR-011 A.1; F-34.3-013): a hold here
    // has established nothing, and the re-executed send repeats the checks above.
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "regionCreateBeforeAcceptance", true)
    {
        return out;
    }
    // A turn's regions belong to its actor (ADR-017 A.3; §14.1), every other process's to
    // itself (§4.3).
    let principal = Principal::of(&process.authority);
    let region = interp.authority.create_region(principal.domain());
    if let Some(actor) = principal.actor {
        interp.ledger.add_actor_region(actor, region.0);
    }
    let tag = interp.alloc_tag(process)?;
    let mark = interp.scratch.len();
    let descriptor = interp.alloc_instance(heap, process, descriptor_class, 0, tag)?;
    if heap.len(descriptor) < region_descriptor_object::PLACEHOLDER_REGION_ID + 1 {
        return Err(VmError::Layout("RegionDescriptor regionId"));
    }
    rt_set_slot(
        heap,
        descriptor,
        region_descriptor_object::PLACEHOLDER_REGION_ID,
        small(i64::from(region.0)),
    )?;
    // A descriptor grants nothing and never changes: a read-only identity object (tag 1), which
    // passes every boundary (ADR-011 C.5) and is immutable to every writer (§4.13.1).
    heap.set_tag(descriptor, Tag::VALUE);
    interp.scratch.push(descriptor);
    let registrations = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(array_class, 4).with_tag(Tag::RUNTIME),
    )?;
    interp.scratch.push(registrations);
    let control = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(control_class, rc::PLACEHOLDER_SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_REGION_ID,
        small(i64::from(region.0)),
    )?;
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_DESCRIPTOR,
        interp.scratch[mark],
    )?;
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_FOOTPRINTS,
        interp.scratch[mark + 1],
    )?;
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT, small(0))?;
    interp.scratch.push(control);
    let owned = interp.alloc_instance(heap, process, owned_class, 0, tag)?;
    let (descriptor, control) = (interp.scratch[mark], interp.scratch[mark + 2]);
    interp.scratch.truncate(mark);
    if heap.len(owned) <= owned_region_object::PLACEHOLDER_CONTROL {
        return Err(VmError::Layout("OwnedRegion slots"));
    }
    rt_set_slot(
        heap,
        owned,
        owned_region_object::PLACEHOLDER_DESCRIPTOR,
        descriptor,
    )?;
    rt_set_slot(
        heap,
        owned,
        owned_region_object::PLACEHOLDER_CONTROL,
        control,
    )?;
    interp.authority.set_region_control(region, control);
    Ok(PrimResult::Return(owned))
}

/// The region a `RegionControl` object controls, `None` for anything else.
fn control_region(
    interp: &Interpreter,
    heap: &Heap,
    control: Oop,
) -> Result<Option<RegionId>, VmError> {
    if !control.is_reference()
        || interp.global_class(heap, global_names::REGION_CONTROL) != heap.class_index_of(control)
        || heap.len(control) < rc::PLACEHOLDER_SLOT_COUNT
    {
        return Ok(None);
    }
    let id = rt_int(heap, control, rc::PLACEHOLDER_REGION_ID)?;
    Ok(u32::try_from(id).ok().map(RegionId))
}

/// `RegionControl >> descriptor`.
pub fn region_control_descriptor(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    if control_region(interp, heap, control)?.is_none() {
        return Ok(PrimResult::Fail);
    }
    Ok(PrimResult::Return(rt_slot(
        heap,
        control,
        rc::PLACEHOLDER_DESCRIPTOR,
    )?))
}

/// `RegionDescriptor >> isSealed`.
pub fn region_is_sealed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let descriptor = call.receiver(process);
    if interp.global_class(heap, global_names::REGION_DESCRIPTOR) != heap.class_index_of(descriptor)
    {
        return Ok(PrimResult::Fail);
    }
    let id = rt_int(
        heap,
        descriptor,
        region_descriptor_object::PLACEHOLDER_REGION_ID,
    )?;
    let Some(region) = u32::try_from(id)
        .ok()
        .map(RegionId)
        .and_then(|r| interp.authority.region(r))
    else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Return(interp.boolean(region.sealed.is_some())))
}

/// `AllocationDomain class >> current`: the selected authority object, or `nil`.
pub fn allocation_domain_current(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    Ok(PrimResult::Return(
        process
            .alloc_authorities
            .last()
            .copied()
            .unwrap_or(interp.nil),
    ))
}

/// `AllocationDomain class >> privateSelect:` (§4.12.2): `nil` restores the process's own
/// region; a `RegionControl` of a region the process owns (and that is not sealed) becomes the
/// default allocation domain. Other authorities fail into `OwnershipError`.
pub fn allocation_domain_select(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let authority = call.arg(process, 0);
    if authority.is_null() || authority == interp.nil {
        process.authority.set_selection(None);
        process.alloc_authorities.clear();
        return Ok(PrimResult::Return(call.receiver(process)));
    }
    let Some(region) = control_region(interp, heap, authority)? else {
        return Ok(PrimResult::Fail);
    };
    let Some(record) = interp.authority.region(region) else {
        return Ok(PrimResult::Fail);
    };
    if !Principal::of(&process.authority).holds(record.domain) || record.sealed.is_some() {
        return Ok(PrimResult::Fail);
    }
    let selection = Selection::region(region, SubdivisionId(interp.authority.root_tag(region).0));
    process.authority.set_selection(Some(selection));
    match process.alloc_authorities.last_mut() {
        Some(top) => *top = authority,
        None => process.alloc_authorities.push(authority),
    }
    interp.epoch_store_hook(0);
    Ok(PrimResult::Return(call.receiver(process)))
}

// ---------------------------------------------------------------------------------------------
// Registration (§4.13)
// ---------------------------------------------------------------------------------------------

/// Signals `OwnershipError` unless the current process owns `region`.
fn owner_or_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
) -> Option<PrimResult> {
    if interp.authority.owns(&process.authority, region) {
        return None;
    }
    process.stack.truncate(call.base - 1);
    Some(PrimResult::Control(interp.signal_well_known(
        heap,
        process,
        well_known_classes::OWNERSHIP_ERROR,
        "only the owner of a region may change its registrations",
        FaultCompletion::PushValue,
    )))
}

/// Signals `BorrowConflict` (§4.11.4) from a primitive, before any effect.
fn signal_borrow_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    message: &str,
) -> PrimResult {
    process.stack.truncate(call.base - 1);
    match interp.signal_named(
        heap,
        process,
        global_names::BORROW_CONFLICT,
        message,
        FaultCompletion::PushValue,
    ) {
        Some(step) => PrimResult::Control(step),
        None => PrimResult::Fail,
    }
}

/// The structural refusal of ADR-018 C.8 (§4.13.4: while a footprint is borrowed its membership
/// and layout are stable): when a live grant covers some of `target`'s storage, a structural
/// operation on it — a resize, a completion, a registration — answers `BorrowConflict` before
/// any effect to a principal that could otherwise perform it (the owner, or a holder of a lease
/// over it, which has no structural authority, §4.22.10) and `OwnershipError` to anyone else.
/// `None` when nothing lent covers `target`.
pub(super) fn lent_storage_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: Oop,
) -> Option<PrimResult> {
    if !target.is_reference() {
        return None;
    }
    let tag = heap.tag(target);
    let hash = heap.ident_hash(target);
    let (lent, entitled) = {
        let tables = interp.authority.read();
        let lent = tables.storage_is_lent(tag, target, hash);
        let owner = tables
            .region_of_tag(tag)
            .is_some_and(|r| tables.owns(&process.authority, r));
        (
            lent,
            owner || tables.context_leases_cover(&process.authority, tag, target, hash),
        )
    };
    if !lent {
        return None;
    }
    if entitled {
        return Some(signal_borrow_conflict(
            interp,
            heap,
            process,
            call,
            "a live grant covers the storage: its membership and layout are stable while it is lent (§4.13.4)",
        ));
    }
    Some(fault(interp, heap, process, call, AccessFault::Ownership))
}

/// Signals `RegionSealed` (or fails when the image lacks the class) for a sealed region.
fn unsealed_or_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
) -> Option<PrimResult> {
    if !interp
        .authority
        .is_sealed(interp.authority.root_tag(region))
    {
        return None;
    }
    process.stack.truncate(call.base - 1);
    Some(
        match interp.signal_named(
            heap,
            process,
            global_names::REGION_SEALED,
            "a transfer unit seals the region",
            FaultCompletion::PushValue,
        ) {
            Some(step) => PrimResult::Control(step),
            None => PrimResult::Fail,
        },
    )
}

/// The footprint id a `FootprintDescriptor` carries, `None` for anything else.
fn footprint_of(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<FootprintId> {
    if !oop.is_reference()
        || interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR) != heap.class_index_of(oop)
        || heap.len(oop) <= fd::PLACEHOLDER_FOOTPRINT_ID
    {
        return None;
    }
    let id = rt_int(heap, oop, fd::PLACEHOLDER_FOOTPRINT_ID).ok()?;
    u32::try_from(id).ok().map(FootprintId)
}

/// `(target, first, length)` of a range descriptor (1-based `first`).
fn range_of(heap: &Heap, descriptor: Oop) -> Result<Option<(Oop, i64, i64)>, VmError> {
    let (Some(first), Some(length)) = (
        rt_slot(heap, descriptor, fd::PLACEHOLDER_FIRST)?.small_integer_value(),
        rt_slot(heap, descriptor, fd::PLACEHOLDER_LENGTH)?.small_integer_value(),
    ) else {
        return Ok(None);
    };
    Ok(Some((
        rt_slot(heap, descriptor, fd::PLACEHOLDER_TARGET)?,
        first,
        length,
    )))
}

fn ranges_overlap(first_a: i64, len_a: i64, first_b: i64, len_b: i64) -> bool {
    first_a < first_b + len_b && first_b < first_a + len_a
}

/// The descriptors registered in `control`'s region, in registration order (valid or not).
fn registrations(heap: &Heap, control: Oop) -> Result<Vec<Oop>, VmError> {
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)? as usize;
    (0..count).map(|i| rt_slot(heap, list, i)).collect()
}

/// Whether a valid registered range of `target` overlaps `first..first + len`.
fn overlaps_registration(
    interp: &Interpreter,
    heap: &Heap,
    control: Oop,
    target: Oop,
    first: i64,
    len: i64,
) -> Result<bool, VmError> {
    for d in registrations(heap, control)? {
        let Some(id) = footprint_of(interp, heap, d) else {
            continue;
        };
        if !interp.authority.footprint_is_valid(id) {
            continue;
        }
        if let Some((t, f, l)) = range_of(heap, d)?
            && t == target
            && ranges_overlap(first, len, f, l)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What a new descriptor describes.
struct Spec {
    kind: &'static [u8],
    control: Oop,
    target: Oop,
    first: Option<i64>,
    length: Option<i64>,
    parts: Oop,
    id: FootprintId,
}

/// Allocates a read-only `FootprintDescriptor` for `spec` (the id in its hidden slot).
fn new_descriptor(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    spec: Spec,
) -> Result<Oop, VmError> {
    let class = interp
        .global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
        .ok_or(VmError::MissingClass("FootprintDescriptor"))?;
    let mark = interp.scratch.len();
    interp
        .scratch
        .extend([spec.control, spec.target, spec.parts]);
    let kind = interp.intern(heap, process, spec.kind)?;
    interp.scratch.push(kind);
    let descriptor = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, fd::PLACEHOLDER_SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    let (control, target, parts, kind) = (
        interp.scratch[mark],
        interp.scratch[mark + 1],
        interp.scratch[mark + 2],
        interp.scratch[mark + 3],
    );
    interp.scratch.truncate(mark);
    let nil = interp.nil;
    // A shared storage's footprint has no region (ADR-018 B.5): no control, `REGION` nil.
    let region = if control.is_null() {
        nil
    } else {
        rt_slot(heap, control, rc::PLACEHOLDER_DESCRIPTOR)?
    };
    rt_set_slot(heap, descriptor, fd::PLACEHOLDER_KIND, kind)?;
    rt_set_slot(heap, descriptor, fd::PLACEHOLDER_REGION, region)?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_TARGET,
        if target.is_null() { nil } else { target },
    )?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_FIRST,
        spec.first.map_or(nil, small),
    )?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_LENGTH,
        spec.length.map_or(nil, small),
    )?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_PARTS,
        if parts.is_null() { nil } else { parts },
    )?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_FOOTPRINT_ID,
        small(i64::from(spec.id.0)),
    )?;
    // A registration has no issuing lease (ADR-018 A.2; temporary footprints are WS-A8's).
    rt_set_slot(heap, descriptor, fd::PLACEHOLDER_LEASE, nil)?;
    // Immutable-content identity object (the corpus accessors are plain slot reads).
    heap.set_tag(descriptor, Tag::VALUE);
    Ok(descriptor)
}

/// Appends `descriptor` to `control`'s registration list.
fn append_registration(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    control: Oop,
    descriptor: Oop,
) -> Result<(), VmError> {
    let mark = interp.scratch.len();
    interp.scratch.extend([control, descriptor]);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)? as usize;
    if count >= heap.len(list) {
        let grown = interp.grow_array(heap, process, list, (count * 2).max(4))?;
        let control = interp.scratch[mark];
        rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS, grown)?;
    }
    let (control, descriptor) = (interp.scratch[mark], interp.scratch[mark + 1]);
    interp.scratch.truncate(mark);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    rt_set_slot(heap, list, count, descriptor)?;
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_FOOTPRINT_COUNT,
        small(count as i64 + 1),
    )?;
    Ok(())
}

/// Why a range specification is rejected (all map to `InvalidFootprint` in the body).
fn range_spec_ok(
    interp: &Interpreter,
    heap: &Heap,
    region: RegionId,
    target: Oop,
    first: i64,
    len: i64,
) -> bool {
    if !target.is_reference() || first < 1 || len < 0 {
        return false;
    }
    if interp.authority.region_of_tag(heap.tag(target)) != Some(region) {
        return false;
    }
    let size = indexed_size(interp, heap, target) as i64;
    first - 1 + len <= size
}

/// `RegionControl >> registerRangeOf:from:length:` (§4.13.3).
pub fn region_register_range(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    if let Some(r) = unsealed_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    let target = call.arg(process, 0);
    let (Some(first), Some(len)) = (int_arg(call, process, 1), int_arg(call, process, 2)) else {
        return Ok(PrimResult::Fail);
    };
    if !range_spec_ok(interp, heap, region, target, first, len)
        || overlaps_registration(interp, heap, control, target, first, len)?
    {
        return Ok(PrimResult::Fail);
    }
    if let Some(out) = lent_storage_conflict(interp, heap, process, call, target) {
        return Ok(out);
    }
    let size = indexed_size(interp, heap, target) as u32;
    let Ok(id) = interp.authority.register_range(
        &process.authority,
        region,
        heap.ident_hash(target),
        size,
        (first - 1) as u32,
        len as u32,
    ) else {
        return Ok(PrimResult::Fail);
    };
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"range",
            control,
            target,
            first: Some(first),
            length: Some(len),
            parts: Oop::NULL,
            id,
        },
    )?;
    let mark = interp.scratch.len();
    interp.scratch.push(descriptor);
    append_registration(interp, heap, process, call.receiver(process), descriptor)?;
    let descriptor = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(descriptor))
}

/// `RegionControl >> registerDisjointRanges:` (§4.13.3): every `{object. first. count}`
/// specification is validated (kinds, membership, bounds, overlap with existing registrations
/// and pairwise disjointness) before anything is registered; then all are, in order.
pub fn region_register_disjoint_ranges(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    if let Some(r) = unsealed_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    let specs = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, specs, well_known_classes::ARRAY) {
        return Ok(PrimResult::Fail);
    }
    let count = heap.len(specs);
    let mut parsed: Vec<(Oop, i64, i64)> = Vec::with_capacity(count);
    for i in 0..count {
        let spec = rt_slot(heap, specs, i)?;
        if !interp.is_instance_of_well_known(heap, spec, well_known_classes::ARRAY)
            || heap.len(spec) != 3
        {
            return Ok(PrimResult::Fail);
        }
        let target = rt_slot(heap, spec, 0)?;
        let (Some(first), Some(len)) = (
            rt_slot(heap, spec, 1)?.small_integer_value(),
            rt_slot(heap, spec, 2)?.small_integer_value(),
        ) else {
            return Ok(PrimResult::Fail);
        };
        if !range_spec_ok(interp, heap, region, target, first, len)
            || overlaps_registration(interp, heap, control, target, first, len)?
            || parsed
                .iter()
                .any(|&(t, f, l)| t == target && ranges_overlap(first, len, f, l))
        {
            return Ok(PrimResult::Fail);
        }
        parsed.push((target, first, len));
    }
    for &(target, _, _) in &parsed {
        if let Some(out) = lent_storage_conflict(interp, heap, process, call, target) {
            return Ok(out);
        }
    }
    let results = interp.new_array(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(results);
    for (i, &(_, first, len)) in parsed.iter().enumerate() {
        let specs = call.arg(process, 0);
        let spec = rt_slot(heap, specs, i)?;
        let target = rt_slot(heap, spec, 0)?;
        let size = indexed_size(interp, heap, target) as u32;
        let id = interp
            .authority
            .register_range(
                &process.authority,
                region,
                heap.ident_hash(target),
                size,
                (first - 1) as u32,
                len as u32,
            )
            .map_err(|_| VmError::Layout("range registration refused after validation"))?;
        let descriptor = new_descriptor(
            interp,
            heap,
            process,
            Spec {
                kind: b"range",
                control: call.receiver(process),
                target,
                first: Some(first),
                length: Some(len),
                parts: Oop::NULL,
                id,
            },
        )?;
        interp.scratch.push(descriptor);
        append_registration(interp, heap, process, call.receiver(process), descriptor)?;
        let descriptor = interp.scratch.pop().expect("pushed above");
        let results = interp.scratch[mark];
        rt_set_slot(heap, results, i, descriptor)?;
    }
    let results = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(results))
}

/// `RegionControl >> registerSubregionContaining:` (§4.13.2): distinct direct members of the
/// region's root subdivision move to a fresh child subdivision (their H1 tag is rewritten under
/// the quiescence handshake, a no-op with one worker).
pub fn region_register_subregion(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    if let Some(r) = unsealed_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    let members = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, members, well_known_classes::ARRAY) {
        return Ok(PrimResult::Fail);
    }
    let root = interp.authority.root_tag(region);
    let count = heap.len(members);
    let mut seen: Vec<Oop> = Vec::with_capacity(count);
    for i in 0..count {
        let member = rt_slot(heap, members, i)?;
        if !member.is_reference() || heap.tag(member) != root || seen.contains(&member) {
            return Ok(PrimResult::Fail);
        }
        seen.push(member);
    }
    // Moving members into a subregion relocates their logical membership (§4.13.2, §4.13.4).
    for member in seen {
        if let Some(out) = lent_storage_conflict(interp, heap, process, call, member) {
            return Ok(out);
        }
    }
    let Ok((subdivision, id)) = interp
        .authority
        .register_subregion(&process.authority, SubdivisionId(root.0))
    else {
        return Ok(PrimResult::Fail);
    };
    for i in 0..count {
        let member = rt_slot(heap, members, i)?;
        heap.set_tag(member, subdivision.tag());
    }
    let parts = interp.copy_array(heap, process, members, count)?;
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"subregion",
            control: call.receiver(process),
            target: Oop::NULL,
            first: None,
            length: None,
            parts,
            id,
        },
    )?;
    let mark = interp.scratch.len();
    interp.scratch.push(descriptor);
    append_registration(interp, heap, process, call.receiver(process), descriptor)?;
    let descriptor = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(descriptor))
}

/// `RegionControl >> unregister:` (§4.13.5).
pub fn region_unregister(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    let Some(id) = footprint_of(interp, heap, call.arg(process, 0)) else {
        return Ok(PrimResult::Fail);
    };
    if interp
        .authority
        .footprint(id)
        .is_none_or(|f| f.region != region)
    {
        return Ok(PrimResult::Fail);
    }
    match interp.authority.unregister(&process.authority, id) {
        Ok(()) => Ok(PrimResult::Return(control)),
        // §4.13.5: unregistration does not revoke an accepted borrow (ADR-018 C.8).
        Err(mt_core::ErrorCategory::BorrowConflict) => Ok(signal_borrow_conflict(
            interp,
            heap,
            process,
            call,
            "a live lease depends on the registration (§4.13.5)",
        )),
        Err(_) => Ok(PrimResult::Fail),
    }
}

/// `RegionControl >> registeredFootprints`: the valid registrations, in registration order
/// (owner only; the body signals `OwnershipError` otherwise).
pub fn region_registered_footprints(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if !interp.authority.owns(&process.authority, region) {
        return Ok(PrimResult::Fail);
    }
    let valid: Vec<usize> = registrations(heap, control)?
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            footprint_of(interp, heap, **d)
                .is_some_and(|id| interp.authority.footprint_is_valid(id))
        })
        .map(|(i, _)| i)
        .collect();
    let result = interp.new_array(heap, process, valid.len())?;
    let control = call.receiver(process);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    for (k, &i) in valid.iter().enumerate() {
        let d = rt_slot(heap, list, i)?;
        rt_set_slot(heap, result, k, d)?;
    }
    Ok(PrimResult::Return(result))
}

/// `FootprintDescriptor >> isValid` (§4.13.4).
pub fn footprint_is_valid(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(id) = footprint_of(interp, heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    Ok(PrimResult::Return(
        interp.boolean(interp.authority.footprint_is_valid(id)),
    ))
}

/// A leaf of a footprint tree, for disjointness checks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaf {
    Range(Oop, i64, i64),
    Subregion(Tag),
    /// The whole region (`wholeRegionFootprint`): it overlaps every footprint of its region.
    Whole,
}

fn leaves(
    interp: &Interpreter,
    heap: &Heap,
    descriptor: Oop,
    out: &mut Vec<Leaf>,
) -> Result<bool, VmError> {
    let Some(id) = footprint_of(interp, heap, descriptor) else {
        return Ok(false);
    };
    let Some(record) = interp.authority.footprint(id) else {
        return Ok(false);
    };
    match &record.kind {
        FootprintKind::Range { .. } => {
            if let Some((t, f, l)) = range_of(heap, descriptor)? {
                out.push(Leaf::Range(t, f, l));
            }
        }
        FootprintKind::Subregion(sub) => out.push(Leaf::Subregion(sub.tag())),
        FootprintKind::WholeRegion(_) => out.push(Leaf::Whole),
        FootprintKind::SharedStorage { .. } => return Ok(false),
        FootprintKind::Union(_) => {
            let parts = rt_slot(heap, descriptor, fd::PLACEHOLDER_PARTS)?;
            for i in 0..heap.len(parts) {
                let part = rt_slot(heap, parts, i)?;
                if !leaves(interp, heap, part, out)? {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

fn disjoint(heap: &Heap, a: Leaf, b: Leaf) -> bool {
    match (a, b) {
        (Leaf::Whole, _) | (_, Leaf::Whole) => false,
        (Leaf::Range(t1, f1, l1), Leaf::Range(t2, f2, l2)) => {
            t1 != t2 || !ranges_overlap(f1, l1, f2, l2)
        }
        (Leaf::Range(t, _, _), Leaf::Subregion(tag))
        | (Leaf::Subregion(tag), Leaf::Range(t, _, _)) => heap.tag(t) != tag,
        (Leaf::Subregion(x), Leaf::Subregion(y)) => x != y,
    }
}

/// `FootprintDescriptor class >> unionOf:` (§4.13.1): a union over valid, pairwise disjoint
/// footprints of one region. Unions are descriptors, not registrations.
pub fn footprint_union(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let footprints = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, footprints, well_known_classes::ARRAY)
        || heap.len(footprints) == 0
    {
        return Ok(PrimResult::Fail);
    }
    let mut ids = Vec::new();
    let mut all_leaves = Vec::new();
    let mut region = None;
    for i in 0..heap.len(footprints) {
        let d = rt_slot(heap, footprints, i)?;
        let Some(id) = footprint_of(interp, heap, d) else {
            return Ok(PrimResult::Fail);
        };
        let Some(record) = interp.authority.footprint(id) else {
            return Ok(PrimResult::Fail);
        };
        if !interp.authority.footprint_is_valid(id) || region.is_some_and(|r| r != record.region) {
            return Ok(PrimResult::Fail);
        }
        region = Some(record.region);
        let mut mine = Vec::new();
        if !leaves(interp, heap, d, &mut mine)? {
            return Ok(PrimResult::Fail);
        }
        if mine
            .iter()
            .any(|&m| all_leaves.iter().any(|&o| !disjoint(heap, m, o)))
        {
            return Ok(PrimResult::Fail);
        }
        all_leaves.extend(mine);
        ids.push(id);
    }
    let Some(region) = region else {
        return Ok(PrimResult::Fail);
    };
    let control = interp.authority.region_control(region);
    if control.is_null() {
        return Ok(PrimResult::Fail);
    }
    let Ok(id) = interp.authority.create_union(region, &ids) else {
        return Ok(PrimResult::Fail);
    };
    let parts = interp.copy_array(heap, process, footprints, heap.len(footprints))?;
    let control = interp.authority.region_control(region);
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"union",
            control,
            target: Oop::NULL,
            first: None,
            length: None,
            parts,
            id,
        },
    )?;
    Ok(PrimResult::Return(descriptor))
}

/// `Object >> basicResize:` (§4.13.4): shrinks an owned, writable indexed identity object to
/// `n` indexed slots. The heap cannot shrink an object in place, so the interpreter records the
/// logical size (`Interpreter::logical_len`): identity, hash, class and membership are unchanged,
/// the dropped slots are unreachable through every primitive, and the registered ranges a
/// shrink cannot preserve are invalidated atomically. Growth fails into the body.
pub fn basic_resize(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let Some(n) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    if n < 0 || !receiver.is_reference() {
        return Ok(PrimResult::Fail);
    }
    let tag = heap.tag(receiver);
    if tag == Tag::VALUE || heap.branch(receiver) == Branch::Value {
        return Ok(fault(interp, heap, process, call, AccessFault::Immutable));
    }
    if tag == Tag::RUNTIME {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    // A resize of lent storage is a layout change no grant permits (ADR-018 C.8, §4.13.4).
    if let Some(out) = lent_storage_conflict(interp, heap, process, call, receiver) {
        return Ok(out);
    }
    if tag.0 != IMAGE_SHARED_TAG
        && let Err(f) = resolve_object(
            &interp.authority,
            &mut process.authority,
            heap,
            receiver,
            mt_authority::Access::Write,
        )
    {
        return Ok(fault(interp, heap, process, call, f));
    }
    if interp.authority.is_sealed(tag) {
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                global_names::REGION_SEALED,
                "a transfer unit seals the region",
                FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    let current = indexed_size(interp, heap, receiver) as i64;
    if n > current {
        return Ok(PrimResult::Fail);
    }
    let total = if heap.format(receiver).holds_oops() {
        instance_size(heap, receiver) + n as usize
    } else {
        n as usize
    };
    interp.set_logical_len(receiver, total);
    if let Some(region) = interp.authority.region_of_tag(tag) {
        let control = interp.authority.region_control(region);
        if !control.is_null() {
            for d in registrations(heap, control)? {
                let Some(id) = footprint_of(interp, heap, d) else {
                    continue;
                };
                if let Some((t, f, l)) = range_of(heap, d)?
                    && t == receiver
                    && f - 1 + l > n
                {
                    interp.authority.invalidate(id);
                }
            }
        }
    }
    Ok(PrimResult::Return(receiver))
}

// --- The acceptance and return of grants (ADR-018 B.3, B.6; WS-A6) ---

/// The leases an accepted plan granted (ADR-018 B.3 step 4), in request order: each lease's
/// index — its ledger record and its grant share it — and its holder's pid.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrantSet {
    /// One entry per request: the lease and the pid of its designated execution.
    pub leases: Vec<(LeaseIdx, Pid)>,
}

impl GrantSet {
    /// The leases holder `pid` received, in request order: what its `AuthorityContext.leases`
    /// starts from when its process materialises.
    pub fn of(&self, pid: Pid) -> Vec<LeaseIdx> {
        self.leases
            .iter()
            .filter(|(_, holder)| *holder == pid)
            .map(|(lease, _)| *lease)
            .collect()
    }
}

/// How one return step ended (ADR-018 B.6; [`Interpreter::return_lease`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseReturn {
    /// The lease is returned now: its grant is gone, its record freed (or kept, for a
    /// sequential-lending record) and its waiters woken.
    Returned,
    /// The lease had returned before, or the index is stale: a no-op (§4.16.1).
    AlreadyReturned,
    /// The lease is `Returning`, but a lease delegated from it still lives: the returner waits
    /// for it (`WaitReason::Lease` on this lease, with the mask raised, §4.16.1) and tries again.
    Wait(LeaseIdx),
}

/// What a `FootprintDescriptor` names, for a borrow request (ADR-018 B.3 step 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootprintCoverage {
    /// The footprint id its hidden slot carries.
    pub footprint: FootprintId,
    /// The region its `REGION` descriptor names — read from the descriptor object, not from the
    /// footprint record, so that the issuer's authority is checked before the footprint's
    /// validity (B.3, G.3) — or `None` for a shared storage's footprint.
    pub region: Option<RegionId>,
    /// What it covers.
    pub coverage: Coverage,
    /// For a shared storage's footprint, the pid of the storage's manager — the one issuer
    /// that may lend it (§4.15.2); `None` otherwise.
    pub manager: Option<u64>,
}

impl Interpreter {
    /// Resolves `descriptor`, a `FootprintDescriptor`, into what a grant would cover (ADR-018
    /// B.2–B.3): a subregion or the whole region as a subtree, a range as identity-confirmed
    /// slots of its target (the descriptor holds the target, the record its identity hash), a
    /// union part by part. A footprint whose record is gone (a retired region's, G.3) covers
    /// nothing; the issuer check refuses it first. `None` for anything that is not a descriptor.
    pub fn footprint_coverage(&self, heap: &Heap, descriptor: Oop) -> Option<FootprintCoverage> {
        let footprint = footprint_of(self, heap, descriptor)?;
        let region = rt_slot(heap, descriptor, fd::PLACEHOLDER_REGION)
            .ok()
            .filter(|r| {
                r.is_reference() && heap.len(*r) > region_descriptor_object::PLACEHOLDER_REGION_ID
            })
            .and_then(|r| rt_int(heap, r, region_descriptor_object::PLACEHOLDER_REGION_ID).ok())
            .and_then(|id| u32::try_from(id).ok())
            .map(RegionId);
        let coverage = self.descriptor_coverage(heap, descriptor, 0)?;
        let manager = match coverage {
            Coverage::SharedCells { storage } => rt_int(
                heap,
                storage,
                mt_core::layout::shared_storage_object::MANAGER,
            )
            .ok()
            .and_then(|pid| u64::try_from(pid).ok()),
            _ => None,
        };
        Some(FootprintCoverage {
            footprint,
            region: if manager.is_some() { None } else { region },
            coverage,
            manager,
        })
    }

    /// The coverage of one descriptor (a union's parts recursively, to a bounded depth).
    fn descriptor_coverage(&self, heap: &Heap, descriptor: Oop, depth: usize) -> Option<Coverage> {
        let id = footprint_of(self, heap, descriptor)?;
        let Some(record) = self.authority.footprint(id) else {
            return Some(Coverage::Union(Vec::new()));
        };
        Some(match record.kind {
            FootprintKind::Subregion(sub) | FootprintKind::WholeRegion(sub) => {
                Coverage::Subtree(sub)
            }
            FootprintKind::Range {
                first,
                len,
                layout_ver,
                ..
            } => {
                let target = rt_slot(heap, descriptor, fd::PLACEHOLDER_TARGET).ok()?;
                if !target.is_reference() {
                    return Some(Coverage::Union(Vec::new()));
                }
                Coverage::Range {
                    target,
                    hash: heap.ident_hash(target),
                    first,
                    len,
                    layout: layout_ver,
                    sub: SubdivisionId(heap.tag(target).0),
                }
            }
            FootprintKind::SharedStorage { storage_hash } => {
                // The descriptor holds a read-only reference to the storage (B.5).
                let reference = rt_slot(heap, descriptor, fd::PLACEHOLDER_TARGET).ok()?;
                let storage = rt_slot(heap, reference, mt_core::layout::shared_reference::STORAGE)
                    .ok()
                    .filter(|s| s.is_reference() && heap.ident_hash(*s) == storage_hash);
                match storage {
                    Some(storage) => Coverage::SharedCells { storage },
                    None => Coverage::Union(Vec::new()),
                }
            }
            FootprintKind::Union(_) => {
                if depth > 8 {
                    return None;
                }
                let parts = rt_slot(heap, descriptor, fd::PLACEHOLDER_PARTS).ok()?;
                let mut coverages = Vec::with_capacity(heap.len(parts));
                for i in 0..heap.len(parts) {
                    let part = rt_slot(heap, parts, i).ok()?;
                    coverages.push(self.descriptor_coverage(heap, part, depth + 1)?);
                }
                Coverage::Union(coverages)
            }
        })
    }

    /// Step 1 of a compound acceptance (ADR-018 B.3): validates a plan's resolved borrow
    /// requests for `issuer` without effect, under the tables' read lock, in §4.15.3's order —
    /// issuer authority, footprint validity, the plan's own overlaps, the live grants. Fills each
    /// delegated request's `parent`. A refusal establishes nothing (F-34.3-021).
    pub fn validate_borrows(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> Result<(), GrantRefusal> {
        self.authority.read().validate_grants(issuer, requests)
    }

    /// The tables' part of step 2 (ADR-018 B.3): secures their capacity for `requests`, so that
    /// the acceptance allocates nothing. The ledger's part is the caller's `ledger.reserve(plan)`
    /// with one lease per request (`Plan::leases`), whose pre-assigned indices the grants take.
    pub fn reserve_borrows(&self, requests: &[GrantRequest]) {
        self.authority.write().reserve_grants(requests);
    }

    /// Step 4, the acceptance point (ADR-018 B.3): under the tables' write lock the requests
    /// are validated once more and every grant is installed under the lease index `reservation`
    /// pre-assigned to it (request `i` takes `reservation.lease_idx(i)`), all or none, for the
    /// issuer `process`; its caches are flushed — under ownership it is the one principal whose
    /// verdicts the grants may suspend. A grant over shared storage is the exception (B.3, B.5):
    /// any holder of a `SharedReference` may be writing a cell, so when a request covers shared
    /// cells the acceptance runs inside a world stop, where no `shared*` primitive is in flight
    /// while the storage's marks are set. The world stop is a GC point: the requests' oops are
    /// rooted across it. The ledger records follow with [`accept_borrows`](Self::accept_borrows)
    /// once the holders' own records exist; nothing can fail in between.
    pub fn install_borrows(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        requests: &mut [GrantRequest],
        reservation: &Reservation<'_>,
    ) -> Result<(), GrantRefusal> {
        let leases = &reservation.lease_indices()[..requests.len()];
        let shared = requests
            .iter()
            .any(|r| matches!(r.coverage, Coverage::SharedCells { .. }));
        if !shared {
            self.authority
                .write()
                .install_grants(&process.authority, requests, leases)?;
            process.authority.flush();
            return Ok(());
        }
        let mark = self.scratch.len();
        for request in requests.iter_mut() {
            request.trace(&mut |oop| self.scratch.push(*oop));
        }
        let stop = self.stop_world(heap, process);
        let mut at = mark;
        for request in requests.iter_mut() {
            request.trace(&mut |oop| {
                *oop = self.scratch[at];
                at += 1;
            });
        }
        self.scratch.truncate(mark);
        let installed = {
            let mut tables = self.authority.write();
            let installed = tables.install_grants(&process.authority, requests, leases);
            if installed.is_ok() {
                for (request, &lease) in requests.iter().zip(leases) {
                    let Coverage::SharedCells { storage } = request.coverage else {
                        continue;
                    };
                    if request.kind == mt_ledger::LeaseKind::Exclusive {
                        let saved = cells::grant_exclusive(&stop, storage, lease.slot);
                        tables.set_saved_version(lease, saved);
                    } else {
                        cells::grant_read_only(&stop, storage);
                    }
                }
            }
            installed
        };
        drop(stop);
        installed?;
        process.authority.flush();
        Ok(())
    }

    /// The ledger's half of step 4 (ADR-018 B.3), after [`install_borrows`](Self::install_borrows):
    /// fills one lease record per request from `reservation` — request `i` held by
    /// `holder(i)` — and answers the leases. Cannot fail and allocates nothing but the answer.
    pub fn accept_borrows(
        &self,
        issuer: &AuthorityContext,
        requests: &[GrantRequest],
        reservation: &mut Reservation<'_>,
        holder: impl Fn(usize) -> Holder,
    ) -> GrantSet {
        let mut set = GrantSet {
            leases: Vec::with_capacity(requests.len()),
        };
        for (i, request) in requests.iter().enumerate() {
            let issued_by = match request.parent {
                Some(parent) => Issuer::Lease(parent),
                None => Issuer::Owner {
                    pid: Pid(issuer.pid),
                    actor: issuer.actor,
                },
            };
            let lease = self.ledger.accept_lease(
                reservation,
                LeaseInit {
                    kind: request.kind,
                    class: request.class,
                    holder: holder(i),
                    holder_pid: request.holder,
                    issuer: issued_by,
                    footprint: request.footprint.0,
                    destination: request.region.map_or(u32::MAX, |r| r.0),
                    depth: 0,
                    parent: request.parent,
                    sequential: false,
                },
            );
            set.leases.push((lease, request.holder));
        }
        set
    }

    /// The whole of B.3 step 4 for holders whose records exist already (`holders[i]` holds
    /// request `i`): [`install_borrows`](Self::install_borrows), then
    /// [`accept_borrows`](Self::accept_borrows). The Rust-level `establish(plan, holder)` of
    /// ADR-018 N (A6.1); a fork accepts its child record between the two halves instead.
    pub fn establish(
        &mut self,
        heap: &mut Heap,
        issuer: &mut Process,
        requests: &mut [GrantRequest],
        holders: &[Holder],
        reservation: &mut Reservation<'_>,
    ) -> Result<GrantSet, GrantRefusal> {
        assert_eq!(requests.len(), holders.len(), "one holder per request");
        self.install_borrows(heap, issuer, requests, reservation)?;
        Ok(self.accept_borrows(&issuer.authority, requests, reservation, |i| holders[i]))
    }

    /// One step of a lease's return (ADR-018 B.6), each under its own lock and never nested
    /// (D.1): the ledger record becomes `Returning` (no new delegation); while a lease delegated
    /// from it lives the step answers [`LeaseReturn::Wait`]; otherwise the tables remove the
    /// grant and the record becomes `Returned`, leaves its chains, wakes its waiters and its
    /// parent's, and is freed. Allocates nothing and stops no world (§27.6.8): a return only
    /// restores authority, and a restored verdict was never cached as a denial. The returning
    /// holder flushes its own caches (an explicit return; a settled holder has none).
    pub fn return_lease(&self, lease: LeaseIdx) -> LeaseReturn {
        let _zone = NoAllocZone::enter();
        match self.ledger.begin_lease_return(lease) {
            ReturnStep::Returned => return LeaseReturn::AlreadyReturned,
            ReturnStep::Wait(child) => return LeaseReturn::Wait(child),
            ReturnStep::Ready => {}
        }
        let removed = self.authority.write().remove_grant(lease);
        // A shared storage's marks are restored without a stop: nobody else reached its cells
        // (B.5, B.6); the grant's storage is a root of the tables until here.
        if let Some(grant) = removed
            && let Coverage::SharedCells { storage } = grant.coverage
        {
            if grant.kind == mt_ledger::LeaseKind::Exclusive {
                cells::return_exclusive(&self.shared_heap, storage, grant.saved_version);
            } else {
                cells::return_read_only(&self.shared_heap, storage);
            }
        }
        if self
            .ledger
            .finish_lease_return(lease, |waiters| self.sched.wake_all(waiters))
        {
            LeaseReturn::Returned
        } else {
            LeaseReturn::AlreadyReturned
        }
    }

    /// Returns `lease` and everything delegated beneath it, descendant-first (ADR-018 B.6, D.3):
    /// the leaf reached by first children returns before its parent, without a traversal stack
    /// (§27.6.8; X-27.6.10-05's concern). Answers how many leases returned.
    fn return_lease_tree(&self, lease: LeaseIdx) -> usize {
        let mut returned = 0;
        loop {
            let leaf = self.ledger.deepest_first_descendant(lease);
            match self.return_lease(leaf) {
                LeaseReturn::Returned => returned += 1,
                // A leaf has no child: `Wait` cannot occur; a stale leaf ends the walk.
                LeaseReturn::AlreadyReturned | LeaseReturn::Wait(_) => return returned,
            }
            if leaf == lease {
                return returned;
            }
        }
    }

    /// The pid of a lease holder (ADR-018 B.2): a child's from its record, which lives until
    /// its settlement finishes; an invocation's from a lease it holds.
    fn holder_pid(&self, holder: Holder) -> Option<Pid> {
        match holder {
            Holder::Child(idx) => self.ledger.producer_of(idx),
            Holder::Invocation(..) => self.ledger.lease_holder_pid(holder),
        }
    }

    /// Whether the process `pid` holds a live lease (ADR-018 I: a settlement arrives at
    /// `#leaseReturnBeforeAcceptance` and records `#leaseReturned` only for such a holder). One
    /// atomic load while no lease lives anywhere.
    pub fn holds_leases(&self, pid: Pid) -> bool {
        self.ledger.first_lease_of(pid).is_some()
    }

    /// The mandatory return (ADR-018 B.6, D.3; §4.16.2) of every lease `holder` still holds,
    /// each with the leases delegated beneath it, descendant-first, allocation-free and without
    /// a world stop. Settlement calls it before the holder's outcome becomes visible
    /// (§4.22.7, §10.3), so no exit of a holder escapes it. Answers how many leases returned.
    pub(crate) fn return_all_leases(&self, holder: Holder) -> usize {
        if !self.ledger.has_leases() {
            return 0;
        }
        let _zone = NoAllocZone::enter();
        let Some(pid) = self.holder_pid(holder) else {
            return 0;
        };
        let mut returned = 0;
        while let Some(lease) = self.ledger.first_lease_of(pid) {
            let n = self.return_lease_tree(lease);
            if n == 0 {
                break;
            }
            returned += n;
        }
        returned
    }
}

// --- Leases, footprints and grants of structured execution (ADR-018 B, C, K; slice M4.0) ---
//
// Registered by `mt_facilities::structured` (ADR-018 J) and failing into their method bodies
// until WS-A6 (borrows, returns, whole-region and shared-storage footprints, grants) and WS-A8
// (allocation leases, temporary footprints) fill them; the corpus already sends them.

/// `BorrowLease >> return`, `AllocationLease >> return` (`leaseReturn`, ADR-018 B.6): the
/// holder's explicit return, after every lease issued beneath it. Fails into its body until
/// WS-A6.
pub fn lease_return(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    Ok(PrimResult::Fail)
}

/// `isReturned`, `footprint`, `destination`, `remainingRedelegationDepth` of a lease
/// (`leaseState`, ADR-018 B.2, C.5). Fails into its body until WS-A6 and WS-A8.
pub fn lease_state(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    Ok(PrimResult::Fail)
}

/// `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`
/// (`leaseTemporaryFootprints`, ADR-018 C.7). Fails into its body until WS-A8.
pub fn lease_temporary_footprints(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    Ok(PrimResult::Fail)
}

/// `FootprintDescriptor >> release` (`footprintRelease`, ADR-018 C.7). Fails into its body
/// until WS-A8.
pub fn footprint_release(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    Ok(PrimResult::Fail)
}

/// `RegionControl >> wholeRegionFootprint` (`regionWholeFootprint`, ADR-018 B.3; §4.13.4
/// whole-region grants): a fresh read-only `FootprintDescriptor` of kind `#region` covering the
/// region's root subdivision and everything beneath it, for the owner only (`OwnershipError`).
/// It grants nothing (§4.11.2); it is not a registration.
pub fn region_whole_footprint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    let Ok(id) = interp
        .authority
        .write()
        .whole_region_footprint(&process.authority, region)
    else {
        return Ok(PrimResult::Fail);
    };
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"region",
            control,
            target: Oop::NULL,
            first: None,
            length: None,
            parts: Oop::NULL,
            id,
        },
    )?;
    Ok(PrimResult::Return(descriptor))
}

/// `SharedStorageControl >> footprint` (`sharedStorageFootprint`, ADR-018 B.5): a fresh
/// read-only `FootprintDescriptor` of kind `#sharedStorage` covering every cell, for the
/// storage's manager — the control's principal — only (`OwnershipError`). Its `target` is a
/// read-only `SharedReference` to the storage, its `region` nil. It grants nothing (§4.11.2).
pub fn shared_storage_footprint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    use mt_core::layout::{shared_reference as sr, shared_storage_control as sc};
    let control = call.receiver(process);
    if !interp.is_instance_of_well_known(heap, control, well_known_classes::SHARED_STORAGE_CONTROL)
        || heap.len(control) < sc::SLOT_COUNT
    {
        return Ok(PrimResult::Fail);
    }
    if rt_int(heap, control, sc::PRINCIPAL)? != Pid(process.pid).as_small() {
        process.stack.truncate(call.base - 1);
        return Ok(PrimResult::Control(interp.signal_well_known(
            heap,
            process,
            well_known_classes::OWNERSHIP_ERROR,
            "only the manager of a shared storage may lend it",
            FaultCompletion::PushValue,
        )));
    }
    let Some(reference_class) = interp.well_known_class(well_known_classes::SHARED_REFERENCE)
    else {
        return Ok(PrimResult::Fail);
    };
    let storage = rt_slot(heap, control, sc::STORAGE)?;
    let id = interp
        .authority
        .shared_storage_footprint(heap.ident_hash(storage));
    let mark = interp.scratch.len();
    interp.scratch.push(storage);
    let mode = interp.intern(heap, process, b"readOnly")?;
    interp.scratch.push(mode);
    let reference = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(reference_class, sr::SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    let (storage, mode) = (interp.scratch[mark], interp.scratch[mark + 1]);
    interp.scratch.truncate(mark);
    rt_set_slot(heap, reference, sr::STORAGE, storage)?;
    rt_set_slot(heap, reference, sr::MODE, mode)?;
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"sharedStorage",
            control: Oop::NULL,
            target: reference,
            first: None,
            length: None,
            parts: Oop::NULL,
            id,
        },
    )?;
    Ok(PrimResult::Return(descriptor))
}

/// `RuntimeDiagnostics class >> leases` (`leasesSnapshot`, ADR-018 K). Fails into its body
/// until WS-A6.
pub fn leases_snapshot(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    Ok(PrimResult::Fail)
}

/// `OwnedRegion >> grants` (`regionGrants`, ADR-018 K: ordinary authority inspection, §4.16.7).
/// Fails into its body until WS-A6.
pub fn region_grants(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    Ok(PrimResult::Fail)
}
