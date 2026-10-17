//! Owned regions and the allocation domain (`corpus/PRIMITIVES.md` "Ownership", §4.12).

use mt_authority::{Domain, RegionId, Selection, SubdivisionId};
use mt_core::layout::well_known_classes;
use mt_core::{Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_process::Process;

use super::{PrimCall, PrimResult};
use crate::placeholders::{
    global_names, owned_region_object, region_control_object, region_descriptor_object,
};
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// `OwnedRegion class >> create` (§4.12.1): a fresh region owned by the current process, its
/// descriptor and its runtime-protected control, established together.
pub fn region_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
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
    if process.txn.is_some() {
        return Ok(PrimResult::Fail);
    }
    let region = interp.authority.create_region(Domain::Process(process.pid));
    let tag = interp.alloc_tag(process);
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
    interp.scratch.push(descriptor);
    let control = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(control_class, region_control_object::PLACEHOLDER_SLOT_COUNT)
            .with_tag(Tag::RUNTIME),
    )?;
    rt_set_slot(
        heap,
        control,
        region_control_object::PLACEHOLDER_REGION_ID,
        small(i64::from(region.0)),
    )?;
    let descriptor = interp.scratch[mark];
    rt_set_slot(
        heap,
        control,
        region_control_object::PLACEHOLDER_DESCRIPTOR,
        descriptor,
    )?;
    interp.scratch.push(control);
    let owned = interp.alloc_instance(heap, process, owned_class, 0, tag)?;
    let (descriptor, control) = (interp.scratch[mark], interp.scratch[mark + 1]);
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
    Ok(PrimResult::Return(owned))
}

fn control_region(
    interp: &Interpreter,
    heap: &Heap,
    control: Oop,
) -> Result<Option<RegionId>, VmError> {
    if interp.global_class(heap, global_names::REGION_CONTROL) != heap.class_index_of(control)
        || heap.len(control) < region_control_object::PLACEHOLDER_SLOT_COUNT
    {
        return Ok(None);
    }
    let id = rt_int(heap, control, region_control_object::PLACEHOLDER_REGION_ID)?;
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
        region_control_object::PLACEHOLDER_DESCRIPTOR,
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
    if record.domain != Domain::Process(process.pid) || record.sealed.is_some() {
        return Ok(PrimResult::Fail);
    }
    let selection = Selection {
        region,
        subdivision: SubdivisionId(interp.authority.root_tag(region).0),
    };
    process.authority.set_selection(Some(selection));
    match process.alloc_authorities.last_mut() {
        Some(top) => *top = authority,
        None => process.alloc_authorities.push(authority),
    }
    interp.epoch_store_hook(0);
    Ok(PrimResult::Return(call.receiver(process)))
}
