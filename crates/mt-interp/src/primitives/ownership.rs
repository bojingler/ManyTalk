//! Owned regions, the allocation domain, footprint registration and the structural mutation
//! `basicResize:` (`corpus/PRIMITIVES.md` "Ownership", §4.12–4.13).
//!
//! Registrations are records in the authority tables (`FootprintId`); each is described to
//! Smalltalk by a read-only `FootprintDescriptor` object carrying the id in a hidden slot. The
//! region's `RegionControl` (a root of the tables) lists its descriptors in registration order,
//! which is how `basicResize:` finds the ranges a shrink cannot preserve.
//!
//! **Transactions** (ADR-019 C.11). Inside an attempt only the readers run (H.2):
//! `regionControlDescriptor`, `regionIsSealed`, `regionRegisteredFootprints`,
//! `footprintIsValid`, `allocationDomainCurrent`, `allocationDomainAdmits`,
//! `allocationDomainSelect`, `allocationDomainDefaultLease`, `sharedRegionControl` and the
//! diagnostic `leasesSnapshot` — trusted loads of runtime-protected controls, read-only
//! descriptors and lease handles, and stores into the fresh Arrays, descriptors and handles they
//! answer, which the attempt allocated. Region creation, the registrations, `footprintUnion`,
//! `basicResize`, the leases' returns and observations, the whole-region and shared-storage
//! footprints, `regionGrants` and `sharedRegionCreate` are refused by the gate before their
//! functions run (`Forbidden` or `Staged`), and the acceptance and return of grants run only
//! outside an attempt (structured admission, settlement, `leaseReturn`), so their stores keep
//! `rt_set_slot`, which a debug build holds to that.
//!
//! **Shared regions of ordinary objects** (ADR-019 J; §4.14.5; slice WS-A9.4). `sharedRegionCreate`
//! creates an empty region of `Domain::Shared` whose record names the creating principal — the
//! process, or the actor a turn runs for — as its manager; `sharedRegionControl` answers its
//! `RegionControl` to the manager alone, and the registrations, the whole-region footprint, the
//! grants and their inspection run through the owned region's primitives with
//! `AuthorityTables::manages` in place of ownership. `allocationDomainSelect` accepts a
//! `SharedRegion`, which any holder selects (J.2). A registration's retagging and every grant
//! over a shared region are installed inside one quiescence round that flushes every cache
//! (`Interpreter::install_in_round`, J.6), because the region's objects are open to every
//! execution and a cached shared verdict must not outlive the install; `basicResize:` refuses a
//! shared region's object, and `transferUnitDefine` (`mt-facilities`) the region itself.

use std::collections::{HashMap, HashSet};

use mt_authority::precedence::Mark;
use mt_authority::shared::{self as cells, CellRange};
use mt_authority::tm::Decided;
use mt_authority::{
    Access, AccessFault, AuthorityContext, Coverage, Domain, FootprintId, FootprintKind,
    GrantRefusal, GrantRequest, Ground, Principal, RegionId, RetryWaiters, Selection,
    SubdivisionId,
};
use mt_core::layout::{IMAGE_SHARED_TAG, well_known_classes};
use mt_core::{
    AllocationClass, Branch, ClassIndex, FaultOperation, InjectionPoint, LeaseIdx, NoAllocZone,
    Oop, Pid, Tag,
};
use mt_heap::{AllocRequest, Heap, SharedHeap};
use mt_ledger::{GrantClass, Holder, Issuer, LeaseInit, Reservation, ReturnStep};
use mt_process::{FaultCompletion, FrameKind, Marker, NativeKind, Process, WaitReason};

use super::objects::{indexed_size, instance_size};
use super::{PrimCall, PrimResult, fault, int_arg, read_arguments};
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
    // itself (§4.3). The region's tag comes from the budget: a spent budget is
    // `ResourceExhausted` before any effect (ADR-018 G.3; the exception is allocated in the home
    // region, which a child without one creates from its admission's credit).
    let principal = Principal::of(&process.authority);
    let created = (interp.authority).try_create_selectable_region(principal.domain());
    let Ok(region) = created else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "too many regions and loans at once: let some end first",
        );
    };
    if let Some(actor) = principal.actor {
        interp.ledger.add_actor_region(actor, region.0);
    }
    // The descriptor and the owner-bound handle are the region's capability objects, which the
    // runtime creates for the execution itself (ADR-018 C.2, A9.1): in the process's default
    // domain whatever allocation domain is selected, never charged to a quota.
    let mark = interp.scratch.len();
    let descriptor = interp.alloc_runtime_instance(heap, process, descriptor_class, 0)?;
    if heap.len(descriptor) < region_descriptor_object::PLACEHOLDER_REGION_ID + 1 {
        return Err(VmError::Layout("RegionDescriptor regionId"));
    }
    rt_set_slot(
        heap,
        descriptor,
        region_descriptor_object::PLACEHOLDER_REGION_ID,
        small(region.0 as i64),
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
        small(region.0 as i64),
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
    let owned = interp.alloc_runtime_instance(heap, process, owned_class, 0)?;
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
    // Slice WS-K33: a control the runtime made — `region_create` and the shared region's
    // constructor allocate it runtime-protected —, never one forged by `basicNew:`, whose
    // `FOOTPRINTS` slot `append_registration` would otherwise write into, whatever it names.
    if !control.is_reference()
        || interp.global_class(heap, global_names::REGION_CONTROL) != heap.class_index_of(control)
        || heap.len(control) < rc::PLACEHOLDER_SLOT_COUNT
        || heap.tag(control) != Tag::RUNTIME
    {
        return Ok(None);
    }
    let id = rt_int(heap, control, rc::PLACEHOLDER_REGION_ID)?;
    Ok(u64::try_from(id).ok().map(RegionId))
}

impl Interpreter {
    /// The region a `RegionDescriptor` the runtime made names, `None` for anything else (slice
    /// WS-RG; §28.2). Its constructors leave a descriptor read-only (`Tag::VALUE`), which no
    /// program can give an instance of the class: a `RegionDescriptor basicNew` whose id its maker
    /// wrote — another region's, the home region's — is none.
    pub fn region_of_descriptor(&self, heap: &Heap, descriptor: Oop) -> Option<RegionId> {
        if !descriptor.is_reference()
            || heap.tag(descriptor) != Tag::VALUE
            || self.global_class(heap, global_names::REGION_DESCRIPTOR)
                != heap.class_index_of(descriptor)
            || heap.len(descriptor) < region_descriptor_object::PLACEHOLDER_REGION_ID + 1
        {
            return None;
        }
        let id = rt_int(
            heap,
            descriptor,
            region_descriptor_object::PLACEHOLDER_REGION_ID,
        );
        u64::try_from(id.ok()?).ok().map(RegionId)
    }

    /// The region an `OwnedRegion` stands for and its `RegionDescriptor`, both from the
    /// `RegionControl` it holds, `None` unless the runtime made that control and the descriptor
    /// beside it is the control's own (slice WS-RG; §4.17.1, §28.2). The handle itself is an
    /// ordinary object of its owner, whose slots the owner may write, so what it names is decided
    /// by the runtime-protected control (`control_region`): a handle made by `basicNew`, or a
    /// real one given another descriptor, names no region its control does not.
    pub fn owned_region_parts(&self, heap: &Heap, owned: Oop) -> Option<(RegionId, Oop)> {
        if !self.is_instance_of_well_known(heap, owned, well_known_classes::OWNED_REGION)
            || heap.len(owned) <= owned_region_object::PLACEHOLDER_CONTROL
        {
            return None;
        }
        let slot = |object, index| rt_slot(heap, object, index).ok();
        let control = slot(owned, owned_region_object::PLACEHOLDER_CONTROL)?;
        let region = control_region(self, heap, control).ok()??;
        let descriptor = slot(control, rc::PLACEHOLDER_DESCRIPTOR)?;
        (slot(owned, owned_region_object::PLACEHOLDER_DESCRIPTOR)? == descriptor)
            .then_some((region, descriptor))
    }
}

impl Interpreter {
    /// An `OwnedRegion` for `region` in the storage of `process`, which owns it: a handle with the region's
    /// descriptor and control, as `OwnedRegion create` answers one. The control is the region's only one, in
    /// storage of the runtime, and asks the tables who owns the region at every use. So nothing has to be
    /// prepared when a unit changes its owner (§4.17.5). A GC point.
    pub fn region_handle(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        region: RegionId,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::OWNED_REGION)?;
        let owned = self.alloc_runtime_instance(heap, process, class, 0)?;
        if heap.len(owned) <= owned_region_object::PLACEHOLDER_CONTROL {
            return Err(VmError::Layout("OwnedRegion slots"));
        }
        let control = self.authority.region_control(region);
        let descriptor = rt_slot(heap, control, rc::PLACEHOLDER_DESCRIPTOR)?;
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
        Ok(owned)
    }

    /// The `RegionDescriptor` of `region`, `nil` if it has retired.
    pub fn descriptor_of_region(&self, heap: &Heap, region: RegionId) -> Result<Oop, VmError> {
        match self.authority.region_control(region) {
            Oop::NULL => Ok(self.nil),
            control => rt_slot(heap, control, rc::PLACEHOLDER_DESCRIPTOR),
        }
    }
}

/// `OwnedRegion class >> containing:` (`ownedRegionContaining`; §4.17.5): a handle on the explicitly created
/// region of which the argument is a member, for the process or the actor that owns it. Reads only the
/// object's tag and the tables, so that no grant suspends it. Fails for everybody else, and for what
/// lies in no such region; the body signals `OwnershipError`.
pub fn owned_region_containing(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let object = call.arg(process, 0);
    if !object.is_reference() {
        return Ok(PrimResult::Fail);
    }
    let found = (interp.authority).owned_region_containing(&process.authority, heap.tag(object));
    let Some(region) = found else {
        return Ok(PrimResult::Fail);
    };
    (interp.region_handle(heap, process, region)).map(PrimResult::Return)
}

/// `RegionControl >> unit` (`regionUnit`; §4.17.5): the descriptor of the unit that seals the region, or `nil`.
/// For the owner; the body signals `OwnershipError` for everybody else.
pub fn region_unit(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if !interp.authority.has_control_of(&process.authority, region) {
        return Ok(PrimResult::Fail);
    }
    let unit = interp.authority.region_unit(region);
    Ok(PrimResult::Return(if unit.is_null() {
        interp.nil
    } else {
        unit
    }))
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
    let Some(id) = interp.region_of_descriptor(heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    // A retired region (ADR-018 G.3) answers what it answered when it retired — sealed or not
    // (WS-A7, slice A7.4) —, whenever the batch ran.
    match interp.authority.region_is_sealed(id) {
        Some(sealed) => Ok(PrimResult::Return(interp.boolean(sealed))),
        None => Ok(PrimResult::Fail),
    }
}

/// `AllocationDomain class >> current`: the selected authority object, or `nil` for the default domain, which for a
/// child under direct shared allocation is the shared region (§4.21.2): the region as a capability isn't handed to
/// it. `isWorkingDomain`, the same primitive, tells whether that is the process's working domain (§4.14.5), so that
/// what the process makes now is its own.
pub fn allocation_domain_current(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if crate::runtime::symbol_is(heap, call.selector(interp), b"isWorkingDomain") {
        let authority = &process.authority;
        let working = match authority.shared_default {
            None => !authority.has_selection(),
            Some(_) => authority.has_home() && authority.current_selection() == authority.home,
        };
        return Ok(PrimResult::Return(interp.boolean(working)));
    }
    Ok(PrimResult::Return(
        process
            .alloc_authorities
            .last()
            .copied()
            .unwrap_or(interp.nil),
    ))
}

/// `AllocationDomain class >> admitsAllocation` (`allocationDomainAdmits`; slice WS-RG): whether
/// an allocation the program made now would be admitted (§4.12.2), by the decision each allocation
/// takes ([`Interpreter::selected_target`]): `true` without a selection, `false` while the
/// selected region is sealed, no longer the process's, or lent as a whole. A lease's quota is no
/// part of it. Allocates and changes nothing. For a region of the process's own the answer holds
/// until the process's own next step: nobody else seals it, gives it away or lends it. A shared
/// region may be lent by its manager, and that loan return, at any time; a transaction's answer
/// holds where the transaction is placed (§4.14.2). An answer that is not the program's to see
/// waits or begins the attempt again, as the allocation itself would
/// (`Interpreter::allocation_waits`). A question waits for no ordinary grant: where the allocation would, inside a
/// waiting-access selection (§4.14.5), the answer is false, so that a report (`AllocationDomain reporting:`) goes
/// elsewhere at once.
pub fn allocation_domain_admits(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let selection = process.authority.alloc_stack.last().copied();
    let awaits = process.authority.awaits.take();
    let decided = selection.map(|s| interp.selected_target(heap, process, s));
    process.authority.awaits = awaits;
    let admits = match decided {
        None | Some(Ok(_)) => true,
        Some(Err(
            fault @ crate::AllocFault::RegionLent(
                AccessFault::Conflict(_) | AccessFault::Turn | AccessFault::Coordinate(_),
            ),
        )) => return Err(fault.into()),
        Some(Err(_)) => false,
    };
    Ok(PrimResult::Return(interp.boolean(admits)))
}

/// `AllocationDomain class >> defaultLease` (`allocationDomainDefaultLease`; ADR-018 A9.4,
/// §4.21.4, §4.23.2): a handle of the active process's default allocation lease — an
/// `AllocationLease` whose `KIND` and `NAME` are `#default`, whose `LEASE` is nil and whose
/// holder is the process, with a new `RegionDescriptor` of its destination. `OwnershipError` for a
/// process that holds none (§4.21.4, F-34.3-550): a child with private allocation, and alike a
/// root, an independent child and a turn, which allocate in a region of their own (§4.3). Each
/// call makes a new handle: a handle grants nothing by possession, and only its holder may use it
/// (§7.5).
pub fn allocation_domain_default_lease(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    use mt_core::layout::allocation_lease as al;
    let Some(default) = process.authority.default else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            match process.authority.shared_default {
                None => {
                    "the process holds no default allocation lease: it allocates in its own region"
                }
                Some(_) => {
                    "the process holds no default allocation lease: it allocates in the shared region that its invoker has selected"
                }
            },
        );
    };
    let Some(descriptor_class) = interp.global_class(heap, global_names::REGION_DESCRIPTOR) else {
        return Ok(PrimResult::Fail);
    };
    let lease_class = interp.require_class(well_known_classes::ALLOCATION_LEASE)?;
    let mark = interp.scratch.len();
    let made = (|| -> Result<Oop, VmError> {
        for name in [&b"default"[..], b"active"] {
            let symbol = interp.intern(heap, process, name)?;
            interp.scratch.push(symbol);
        }
        let descriptor = interp.alloc_runtime_instance(heap, process, descriptor_class, 0)?;
        if heap.len(descriptor) < region_descriptor_object::PLACEHOLDER_REGION_ID + 1 {
            return Err(VmError::Layout("RegionDescriptor regionId"));
        }
        rt_set_slot(
            heap,
            descriptor,
            region_descriptor_object::PLACEHOLDER_REGION_ID,
            small(default.region.0 as i64),
        )?;
        // A descriptor grants nothing and never changes (as `OwnedRegion create` makes it).
        heap.set_tag(descriptor, Tag::VALUE);
        interp.scratch.push(descriptor);
        let handle = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(lease_class, al::SLOT_COUNT)
                .with_tag(Tag::RUNTIME)
                .for_runtime(),
        )?;
        let (name, active, descriptor) = (
            interp.scratch[mark],
            interp.scratch[mark + 1],
            interp.scratch[mark + 2],
        );
        let holder = small(mt_core::Pid(process.pid).as_small());
        let nil = interp.nil;
        for (slot, value) in [
            (al::LEASE, nil),
            (al::HOLDER, holder),
            (al::DESTINATION, descriptor),
            (al::NAME, name),
            (al::KIND, name),
            (al::STATE, active),
        ] {
            rt_set_slot(heap, handle, slot, value)?;
        }
        Ok(handle)
    })();
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(made?))
}

/// Whether the `AllocationLease` handle `handle` is a default allocation lease's (its `KIND` is
/// `#default`, ADR-018 A9.4).
fn is_default_handle(heap: &Heap, handle: Oop) -> bool {
    rt_slot(heap, handle, mt_core::layout::allocation_lease::KIND)
        .is_ok_and(|kind| crate::runtime::symbol_is(heap, kind, b"default"))
}

/// `AllocationDomain class >> privateSelect:` (§4.12.2): `nil` restores the process's default
/// domain, and `#working` its working domain (§4.14.5), which is another one only for a child under direct
/// shared allocation: its own region. A `RegionControl` of a region the process owns becomes the default allocation domain,
/// sealed or lent as well: the binding needs the allocation authority alone, and each allocation
/// under it asks for itself (`Interpreter::selected_target`). So does a live `AllocationLease` for
/// its designated holder (ADR-018 C.2, §4.21.4; WS-A8): every allocation the program makes then
/// carries the lease's fresh tag, `OwnershipError` for anyone else and for a returned lease,
/// `RegionSealed` for a sealed destination. Other authorities fail into `OwnershipError`.
///
/// `privateRestore:`, the same primitive in `select:during:`'s cleanup, takes a region back that
/// was selected before, whatever became of it in the block (§4.12.2 "Exit": every exit restores
/// the previous domain; slice WS-RG): a region sealed or handed over meanwhile is selected again,
/// and each allocation into it is refused (`Interpreter::selected_target`), as it is when nothing
/// was selected in between. A control that names no region of the process gains nothing by it.
pub fn allocation_domain_select(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let authority = call.arg(process, 0);
    let working = crate::runtime::symbol_is(heap, authority, b"working");
    if working && process.authority.shared_default.is_some() {
        interp.home_tag(process)?;
        let home = process.authority.home;
        process.authority.set_selection(Some(home));
        match process.alloc_authorities.last_mut() {
            Some(top) => *top = authority,
            None => process.alloc_authorities.push(authority),
        }
        return Ok(PrimResult::Return(call.receiver(process)));
    }
    if working || authority.is_null() || authority == interp.nil {
        process.authority.set_selection(None);
        process.alloc_authorities.clear();
        return Ok(PrimResult::Return(call.receiver(process)));
    }
    if let Some(handle) = interp.allocation_lease_of(heap, authority) {
        return crate::allocation::select_lease(interp, heap, process, call, handle);
    }
    // ADR-019 J.2: a `SharedRegion`, for any holder.
    if let Some(region) = shared_region_of(interp, heap, authority)? {
        return select_shared_region(interp, process, call, authority, region);
    }
    let Some(region) = control_region(interp, heap, authority)? else {
        return Ok(PrimResult::Fail);
    };
    let restores = crate::runtime::symbol_is(heap, call.selector(interp), b"privateRestore:");
    let root = match interp.authority.region(region) {
        Some(record)
            if (restores && record.domain != Domain::Shared)
                || Principal::of(&process.authority).holds(record.domain) =>
        {
            record.root_sub
        }
        // The region retired with its new owner: a selection that admits no allocation.
        None if restores => SubdivisionId(Tag::RUNTIME.0),
        _ => return Ok(PrimResult::Fail),
    };
    let selection = Selection::region(region, root);
    process.authority.set_selection(Some(selection));
    match process.alloc_authorities.last_mut() {
        Some(top) => *top = authority,
        None => process.alloc_authorities.push(authority),
    }
    Ok(PrimResult::Return(call.receiver(process)))
}

/// `SharedRegion class >> privateAwaitAccess: aBooleanOrNil` (`sharedRegionAwaitAccess`; §4.14.5): whether the
/// current process waits for the ordinary grants that suspend its accesses to the objects of shared
/// regions. Answers it as it has been, and with a Boolean sets it. Execution state of the process, which a
/// transaction's retry and its abort restore (§4.11.5, §17.3). It confers nothing: who waits may make the
/// access in any case. A process that its host steps outside the scheduler can't wait, and selects nothing.
pub fn shared_region_await_access(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let selected = call.arg(process, 0);
    let before = process.authority.awaits.is_some();
    if selected == interp.boolean(true) {
        if !before && interp.sched.slot(Pid(process.pid)).is_some() {
            interp.select_awaiting(process, true);
        }
    } else if selected == interp.boolean(false) {
        interp.select_awaiting(process, false);
    } else if selected != interp.nil {
        return Ok(PrimResult::Fail);
    }
    Ok(PrimResult::Return(interp.boolean(before)))
}

// ---------------------------------------------------------------------------------------------
// Registration (§4.13)
// ---------------------------------------------------------------------------------------------

/// Signals `OwnershipError` unless the current process owns `region` — or manages it, a shared
/// region of ordinary objects whose management capability it holds (§4.14.5 "Management";
/// ADR-019 J.1, J.6).
fn owner_or_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
) -> Option<PrimResult> {
    if interp.authority.manages(&process.authority, region) {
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
///
/// When only transaction-local grants of other attempts lend the storage (ADR-019 F.3; §4.16.6:
/// "registration, unregistration, or structural modification"; slice WS-A9.3), a principal that
/// could otherwise perform the operation waits for their return instead — the primitive parks
/// before any effect and validates everything again when it is re-issued
/// (`Interpreter::park_on_local_grant`); anyone else has no authority, an independent reason.
///
/// Inside a transaction the answer is placed in the attempt's view (§3.4.1, §4.14.2): a refusal
/// with what it rests on (`Interpreter::place_refusal`), and `None` after the return that made it
/// so (`Tx::extend_past`).
pub(super) fn lent_storage_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: Oop,
) -> Option<PrimResult> {
    let every = (0, u32::MAX);
    let message =
        "a live grant covers the storage: its membership and layout are stable while it is lent";
    lent_slots_conflict(interp, heap, process, call, target, every, message)
}

/// The refusal of a range that is registered while a live borrow covers one of its slots
/// (§4.13.3: a range "contains no location that a live ordinary borrow covers when it is
/// registered; otherwise the registration fails with `BorrowConflict`"); a transaction-local
/// grant over one is waited for (§4.16.6). `first` counts from 1. What is lent beside the range is
/// no obstacle.
fn lent_range_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: Oop,
    (first, len): (i64, i64),
) -> Option<PrimResult> {
    let slots = ((first - 1) as u32, len as u32);
    lent_slots_conflict(interp, heap, process, call, target, slots, RANGE_IS_LENT)
}

/// Why a range that a live borrow covers is not registered.
const RANGE_IS_LENT: &str = "a live borrow covers a slot of the range";

/// [`lent_storage_conflict`] for the indexed slots `slots`, `(first, length)` from 0, with the text
/// of the `BorrowConflict`.
fn lent_slots_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: Oop,
    slots: (u32, u32),
    message: &str,
) -> Option<PrimResult> {
    if !target.is_reference() {
        return None;
    }
    let tag = heap.tag(target);
    let hash = heap.ident_hash(target);
    let (lent, entitled, ground, returned) = {
        let tables = interp.authority.read();
        let lent = tables.slots_lent_by(tag, target, hash, slots, Some(&process.authority));
        let returned = match (lent, &process.attempt) {
            (mt_authority::Lent::No, Some(_)) => tables.returned_since(tag, Access::Write),
            _ => 0,
        };
        let owner = tables
            .region_of_tag(tag)
            .is_some_and(|r| tables.manages(&process.authority, r));
        let ground = match lent {
            mt_authority::Lent::Ordinary => {
                tables.ground_of_tag(interp.authority.stripes(), heap, tag, Access::Write)
            }
            _ => Ground::default(),
        };
        (
            lent,
            owner || tables.context_leases_cover(&process.authority, tag, target, hash),
            ground,
            returned,
        )
    };
    match lent {
        mt_authority::Lent::No => {
            let attempt = process.attempt.as_deref_mut()?;
            let tables = &interp.authority;
            return crate::transactions::extended_past(attempt, tables, heap, returned)
                .err()
                .map(|conflict| interp.retry_for(heap, process, conflict));
        }
        mt_authority::Lent::Local(lease) if entitled => {
            return Some(interp.park_on_local_grant(heap, process, lease));
        }
        // ADR-020 I.1: within its transaction the accepted plan rules — `OwnershipError`.
        mt_authority::Lent::Family(_) => {
            return Some(fault(interp, heap, process, call, AccessFault::Ownership));
        }
        mt_authority::Lent::Local(_) | mt_authority::Lent::Ordinary => {}
    }
    if let Some(retry) = interp.place_refusal(heap, process, &ground) {
        return Some(retry);
    }
    if entitled {
        return Some(signal_borrow_conflict(interp, heap, process, call, message));
    }
    Some(fault(interp, heap, process, call, AccessFault::Ownership))
}

/// The elements of `array`, an Array or an array literal that the caller hands to a registration or a
/// union, `size` of them where it has to have a size. They are read once, by the caller's authority
/// ([`read_arguments`]: `AccessSuspended` where the Array is lent, `OwnershipError` where it is
/// another process's): somebody else may write it while the primitive runs, the borrower of a slot or
/// anyone in a shared region, so what this answers is what is checked and used. `Err` is the
/// primitive's answer, a failure for anything that is no such Array.
fn argument_elements(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    array: Oop,
    size: Option<usize>,
) -> Result<Vec<Oop>, PrimResult> {
    if !interp.is_array(heap, array) {
        return Err(PrimResult::Fail);
    }
    let count = interp.logical_len(heap, array);
    if size.is_some_and(|size| size != count) {
        return Err(PrimResult::Fail);
    }
    match read_arguments(interp, heap, process, array, count) {
        Ok(elements) => Ok(elements),
        // Its owner has shrunk it since it was counted.
        Err(AccessFault::NoSuchSlot) => Err(PrimResult::Fail),
        Err(f) => Err(fault(interp, heap, process, call, f)),
    }
}

/// The refusal of a registration that names `target`, by the manager of its region: `BorrowConflict`
/// while a live ordinary allocation lease covers the object (§4.13.2, §4.13.3), an explicit one or
/// a child's default lease, which has no grant that [`lent_storage_conflict`] could find; then what
/// that answers for the live borrows, and for the leases of another execution's open transaction,
/// which the registration waits for. A registration of a `range`, `(first, length)` from 1, asks for
/// the borrows of its own slots alone ([`lent_range_conflict`]); a lease covers the object whatever
/// the range, an empty one too. Before any effect.
fn registration_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: Oop,
    range: Option<(i64, i64)>,
) -> Option<PrimResult> {
    let tag = heap.tag(target);
    let leased = (interp.authority.read()).ordinary_lease_over(&process.authority, tag);
    if leased {
        return Some(signal_borrow_conflict(
            interp,
            heap,
            process,
            call,
            "a live allocation lease covers the object: it is registered once the outermost lease over it has returned",
        ));
    }
    match range {
        Some(range) => lent_range_conflict(interp, heap, process, call, target, range),
        None => lent_storage_conflict(interp, heap, process, call, target),
    }
}

/// What a structural operation of the owner answers that would invalidate a registration lent as
/// `lent` says (§4.13.4: the registration stays valid until the grant returns), or that would
/// register what is lent so, before any effect: `BorrowConflict` with `message` for an ordinary
/// grant, the wait for another transaction's (§4.16.6), `OwnershipError` for the own transaction's
/// (ADR-020 I.1); `None` where nothing lends it.
fn lent_registration_conflict(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    lent: mt_authority::Lent,
    message: &str,
) -> Option<PrimResult> {
    match lent {
        mt_authority::Lent::No => None,
        mt_authority::Lent::Local(lease) => Some(interp.park_on_local_grant(heap, process, lease)),
        mt_authority::Lent::Family(_) => {
            Some(fault(interp, heap, process, call, AccessFault::Ownership))
        }
        mt_authority::Lent::Ordinary => {
            Some(signal_borrow_conflict(interp, heap, process, call, message))
        }
    }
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
///
/// Slice WS-RG: a descriptor the runtime made. Every constructor leaves it read-only
/// (`Tag::VALUE`), so a `FootprintDescriptor basicNew:` naming a real footprint's id beside a
/// target, a region or parts of its maker's choice describes nothing (§4.11.2, §28.2).
fn footprint_of(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<FootprintId> {
    if !oop.is_reference() || heap.tag(oop) != Tag::VALUE {
        return None;
    }
    let class = interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)?;
    descriptor_footprint(heap, oop, class)
}

/// [`footprint_of`] with the `FootprintDescriptor` class's index given: a caller that reads many
/// descriptors asks `Interpreter::global_class` once (ADR-021 E.4 (e), slice A11.1).
fn descriptor_footprint(
    heap: &Heap,
    oop: Oop,
    descriptor_class: ClassIndex,
) -> Option<FootprintId> {
    // A shorter one is not the runtime's but a program's, by `basicNew`.
    if !oop.is_reference()
        || heap.class_index_of(oop) != Some(descriptor_class)
        || heap.len(oop) < fd::PLACEHOLDER_SLOT_COUNT
    {
        return None;
    }
    let id = rt_int(heap, oop, fd::PLACEHOLDER_FOOTPRINT_ID).ok()?;
    u64::try_from(id).ok().map(FootprintId)
}

/// The object whose slots `descriptor` describes, a range: a temporary footprint's in its named slot, a
/// registration's as long as it stands ([`covered`]).
fn range_target(heap: &Heap, descriptor: Oop) -> Option<Oop> {
    let target = rt_slot(heap, descriptor, fd::PLACEHOLDER_TARGET).ok()?;
    if target != heap.nil() {
        return Some(target);
    }
    covered(heap, descriptor)
}

/// `(target, first, length)` of a range descriptor (1-based `first`); `None` once what it covered is
/// gone from it.
fn range_of(heap: &Heap, descriptor: Oop) -> Result<Option<(Oop, i64, i64)>, VmError> {
    let (Some(first), Some(length)) = (
        rt_slot(heap, descriptor, fd::PLACEHOLDER_FIRST)?.small_integer_value(),
        rt_slot(heap, descriptor, fd::PLACEHOLDER_LENGTH)?.small_integer_value(),
    ) else {
        return Ok(None);
    };
    Ok(range_target(heap, descriptor).map(|target| (target, first, length)))
}

/// Takes from the descriptor of a registration that has ended what it covered: whoever keeps it holds
/// nothing by it (§4.12.4, §19.12.3). Runtime bookkeeping, outside every attempt: the registrations end
/// where a transaction can't be (`unregister:`, `basicResize:`), or with their owner.
pub(crate) fn release_covered(heap: &SharedHeap, descriptor: Oop) {
    heap.set_slot(descriptor, fd::PLACEHOLDER_COVERED, heap.nil());
}

/// The same for an instance of the class in an opened image. One that a program has made by `basicNew` is
/// left alone (`Tag::VALUE`): it is shorter and has no such slot.
pub(crate) fn release_saved(heap: &SharedHeap, descriptor: Oop) {
    if heap.tag(descriptor) == Tag::VALUE && heap.len(descriptor) >= fd::PLACEHOLDER_SLOT_COUNT {
        release_covered(heap, descriptor);
    }
}

/// The same for every registration in the list of `control`, the control of a region.
pub(crate) fn release_all_covered(heap: &SharedHeap, control: Oop) {
    let list = heap.slot(control, rc::PLACEHOLDER_FOOTPRINTS);
    let count = heap.slot(control, rc::PLACEHOLDER_FOOTPRINT_COUNT);
    for i in 0..count.small_integer_value().unwrap_or(0) as usize {
        release_covered(heap, heap.slot(list, i));
    }
}

/// A registration of a region, for a transfer (`crate::unit_members`; §4.17.4): what could still yield an object
/// that the transfer leaves behind.
pub(crate) enum Registered {
    /// The descriptor of a range.
    Range(Oop),
    /// The runtime's Array of the members of a subregion.
    Members(Oop),
}

/// The registrations of `region` that are valid.
pub(crate) fn registered(interp: &Interpreter, heap: &Heap, region: RegionId) -> Vec<Registered> {
    let control = interp.authority.region_control(region);
    let Some(class) = interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR) else {
        return Vec::new();
    };
    if !control.is_reference() {
        return Vec::new();
    }
    let tables = interp.authority.read();
    (registrations(heap, control).unwrap_or_default().into_iter())
        .filter_map(|descriptor| {
            let id = descriptor_footprint(heap, descriptor, class)?;
            let members = covered(heap, descriptor)?;
            match tables.footprint(id).filter(|f| f.valid)?.kind {
                FootprintKind::Range { .. } => Some(Registered::Range(descriptor)),
                FootprintKind::Subregion(_) => Some(Registered::Members(members)),
                _ => None,
            }
        })
        .collect()
}

/// The object of the range that `descriptor` registers.
pub(crate) fn covered_by_range(heap: &Heap, descriptor: Oop) -> Option<Oop> {
    covered(heap, descriptor)
}

/// Ends the registration of the range that `descriptor` describes: its object was left behind by a transfer.
pub(crate) fn end_range(interp: &Interpreter, heap: &Heap, descriptor: Oop) {
    if let Some(id) = footprint_of(interp, heap, descriptor) {
        interp.authority.invalidate(id);
    }
    release_covered(heap.shared(), descriptor);
}

/// Whether two ranges of one object have a common slot (§4.13.4). A zero-length range has none,
/// and overlaps nothing whatever contains its position ("Empty footprints").
fn ranges_overlap(first_a: i64, len_a: i64, first_b: i64, len_b: i64) -> bool {
    len_a > 0 && len_b > 0 && first_a < first_b + len_b && first_b < first_a + len_a
}

/// The descriptors in the list of `control`, a region's or a shared storage's, in registration order:
/// every valid registration, and of those that have ended the ones since the list was last full
/// ([`make_registration_room`]).
fn registrations(heap: &Heap, control: Oop) -> Result<Vec<Oop>, VmError> {
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)? as usize;
    (0..count).map(|i| rt_slot(heap, list, i)).collect()
}

/// The descriptor registered in `control`'s region under the footprint `id`, if any: a binary
/// search over the control's registration list, whose footprint ids increase in registration
/// order: every registration appends the descriptor of the id it has just been issued, and a list
/// that was full has the others in their order without the ended ones
/// ([`make_registration_room`]).
/// `descriptor_class` is the `FootprintDescriptor` class's index, looked up once by the caller
/// ([`descriptor_footprint`]).
fn registration_with_id(
    heap: &Heap,
    control: Oop,
    id: FootprintId,
    descriptor_class: ClassIndex,
) -> Option<Oop> {
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS).ok()?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT).ok()? as usize;
    let (mut low, mut high) = (0usize, count);
    while low < high {
        let mid = (low + high) / 2;
        let d = rt_slot(heap, list, mid).ok()?;
        let found = descriptor_footprint(heap, d, descriptor_class)?;
        match found.0.cmp(&id.0) {
            std::cmp::Ordering::Less => low = mid + 1,
            std::cmp::Ordering::Greater => high = mid,
            std::cmp::Ordering::Equal => return Some(d),
        }
    }
    None
}

/// Whether a valid registered range of `target` (a member of `region`) overlaps `first..first +
/// len` (`first` 1-based): §4.13.4's disjointness test in O(log n) (ADR-021 E.4 (e), slice
/// A11.1) over the tables' sorted index of the region's valid ranges, keyed by the target's
/// identity hash, where M4 walked every registration of the region on the heap (3.5 s for 2 000
/// footprints, over 80 s for 10 000). Two live objects may share an identity hash, so each
/// candidate the index names is confirmed against its descriptor's target
/// ([`registration_with_id`], O(log n) in the control's list) before it counts: the answer is
/// exactly the one the walk gave.
fn overlaps_registration(
    interp: &Interpreter,
    heap: &Heap,
    control: Oop,
    region: RegionId,
    target: Oop,
    first: i64,
    len: i64,
) -> Result<bool, VmError> {
    let (Ok(first0), Ok(len)) = (u32::try_from(first - 1), u32::try_from(len)) else {
        return Ok(false);
    };
    // The descriptor class, looked up at the first candidate only (most registrations of a
    // fresh object have none).
    let mut descriptor_class: Option<Option<ClassIndex>> = None;
    let mut same_object = |id: FootprintId| -> bool {
        let class = *descriptor_class
            .get_or_insert_with(|| interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR));
        class
            .and_then(|class| registration_with_id(heap, control, id, class))
            .and_then(|d| range_of(heap, d).ok().flatten())
            .is_some_and(|(t, _, _)| t == target)
    };
    Ok(interp
        .authority
        .range_conflict(
            region,
            heap.ident_hash(target),
            first0,
            len,
            &mut same_object,
        )
        .is_some())
}

/// What a new descriptor describes.
struct Spec {
    kind: &'static [u8],
    control: Oop,
    /// What it covers: a range's object, a subregion's Array of members, a storage; else null.
    covered: Oop,
    first: Option<i64>,
    length: Option<i64>,
    /// A union's Array of descriptors, else null.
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
        .extend([spec.control, spec.covered, spec.parts]);
    let kind = interp.intern(heap, process, spec.kind)?;
    interp.scratch.push(kind);
    let descriptor = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, fd::PLACEHOLDER_SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    let (control, covered, parts, kind) = (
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
    rt_set_slot(heap, descriptor, fd::PLACEHOLDER_TARGET, nil)?;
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
        small(spec.id.0 as i64),
    )?;
    // A registration has no issuing lease (ADR-018 A.2; temporary footprints are WS-A8's).
    rt_set_slot(heap, descriptor, fd::PLACEHOLDER_LEASE, nil)?;
    rt_set_slot(
        heap,
        descriptor,
        fd::PLACEHOLDER_COVERED,
        if covered.is_null() { nil } else { covered },
    )?;
    // Immutable-content identity object (the corpus accessors are plain slot reads).
    heap.set_tag(descriptor, Tag::VALUE);
    Ok(descriptor)
}

/// An Array of what is rooted at `interp.scratch[mark..mark + count]`, tagged `tag`: read-only for the
/// `PARTS` of a union, which crosses a boundary with its descriptor, the runtime's own for the members of a
/// subregion. `FootprintDescriptor >> parts` answers copies.
fn parts_array(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    (mark, count): (usize, usize),
    tag: Tag,
) -> Result<Oop, VmError> {
    let parts = interp.new_runtime_array(heap, process, count)?;
    for i in 0..count {
        rt_set_slot(heap, parts, i, interp.scratch[mark + i])?;
    }
    heap.set_tag(parts, tag);
    Ok(parts)
}

/// The parts of the union `descriptor`, whose record names `ids`: the descriptors its `PARTS`
/// holds, if each is the one the record names there, else `None`. The record says what a union
/// is; the descriptor adds the objects, which the tables do not hold. A part's record is older
/// than the union's, so no union lies within itself.
fn union_parts(
    interp: &Interpreter,
    heap: &Heap,
    descriptor: Oop,
    ids: &[FootprintId],
) -> Option<Vec<Oop>> {
    let parts = rt_slot(heap, descriptor, fd::PLACEHOLDER_PARTS).ok()?;
    if !interp.is_array(heap, parts) || heap.len(parts) != ids.len() {
        return None;
    }
    ids.iter()
        .enumerate()
        .map(|(i, &id)| {
            let part = rt_slot(heap, parts, i).ok()?;
            (footprint_of(interp, heap, part) == Some(id)).then_some(part)
        })
        .collect()
}

/// Appends `descriptor` to the list of registrations of the receiver, a region's control.
fn append_registration(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    descriptor: Oop,
) -> Result<(), VmError> {
    interp.scratch.push(descriptor);
    let room = make_registration_room(interp, heap, process, call, 1);
    let descriptor = interp.scratch.pop().expect("pushed above");
    room?;
    let control = call.receiver(process);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)?;
    rt_set_slot(heap, list, count as usize, descriptor)?;
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_FOOTPRINT_COUNT,
        small(count + 1),
    )
}

/// Makes room for `more` registrations in the list of the receiver, a region's or a shared storage's
/// control. A list that is full leaves out the registrations that have ended, so that it grows with
/// what is registered at once and not with what ever was. The others keep their order, by which
/// [`registration_with_id`] searches. A registration whose end the list does not tell any more has given
/// up what it covered when it ended ([`release_covered`]).
fn make_registration_room(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    more: usize,
) -> Result<(), VmError> {
    let control = call.receiver(process);
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)? as usize;
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    // A storage's control begins without a list.
    if list != interp.nil && count + more <= heap.len(list) {
        return Ok(());
    }
    let valid = valid_registrations(interp, heap, control)?;
    let array = interp.require_class(well_known_classes::ARRAY)?;
    let room = ((valid.len() + more) * 2).max(4);
    let request = AllocRequest::pointers(array, room).with_tag(Tag::RUNTIME);
    let roomy = interp.alloc(heap, process, request)?;
    let control = call.receiver(process);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    for (to, &from) in valid.iter().enumerate() {
        rt_set_slot(heap, roomy, to, rt_slot(heap, list, from)?)?;
    }
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS, roomy)?;
    let count = small(valid.len() as i64);
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT, count)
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

/// `RegionControl >> registerRangeOf:from:length:` (§4.13.3). A borrow of one of its slots is the
/// reason before an overlap with a registration, as what is lent is registered itself.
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
    if !range_spec_ok(interp, heap, region, target, first, len) {
        return Ok(PrimResult::Fail);
    }
    let range = Some((first, len));
    if let Some(out) = registration_conflict(interp, heap, process, call, target, range) {
        return Ok(out);
    }
    if overlaps_registration(interp, heap, control, region, target, first, len)? {
        return Ok(PrimResult::Fail);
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
            covered: target,
            first: Some(first),
            length: Some(len),
            parts: Oop::NULL,
            id,
        },
    )?;
    let mark = interp.scratch.len();
    interp.scratch.push(descriptor);
    append_registration(interp, heap, process, call, descriptor)?;
    let descriptor = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(descriptor))
}

/// `RegionControl >> registerDisjointRanges:` (§4.13.3): every `{object. first. count}`
/// specification is validated (kinds, membership, bounds, a lease over its object or a borrow of
/// one of its slots, overlap with existing registrations and pairwise disjointness) before anything
/// is registered; then all are, in order.
///
/// The argument and each specification are read once, by the caller's authority
/// ([`argument_elements`]). What was read is what is validated and registered.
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
    let specs = match argument_elements(interp, heap, process, call, specs, None) {
        Ok(specs) => specs,
        Err(out) => return Ok(out),
    };
    let mut parsed: Vec<(Oop, i64, i64)> = Vec::with_capacity(specs.len());
    for spec in specs {
        let spec = match argument_elements(interp, heap, process, call, spec, Some(3)) {
            Ok(spec) => spec,
            Err(out) => return Ok(out),
        };
        let target = spec[0];
        let (Some(first), Some(len)) =
            (spec[1].small_integer_value(), spec[2].small_integer_value())
        else {
            return Ok(PrimResult::Fail);
        };
        if !range_spec_ok(interp, heap, region, target, first, len) {
            return Ok(PrimResult::Fail);
        }
        parsed.push((target, first, len));
    }
    for &(target, first, len) in &parsed {
        let range = Some((first, len));
        if let Some(out) = registration_conflict(interp, heap, process, call, target, range) {
            return Ok(out);
        }
    }
    for (i, &(target, first, len)) in parsed.iter().enumerate() {
        if overlaps_registration(interp, heap, control, region, target, first, len)?
            || parsed[..i]
                .iter()
                .any(|&(t, f, l)| t == target && ranges_overlap(first, len, f, l))
        {
            return Ok(PrimResult::Fail);
        }
    }
    // The targets as they were validated, rooted across the allocations of the registration.
    let mark = interp.scratch.len();
    interp
        .scratch
        .extend(parsed.iter().map(|&(target, ..)| target));
    let spans: Vec<(i64, i64)> = parsed.iter().map(|&(_, first, len)| (first, len)).collect();
    let out = register_ranges(interp, heap, process, call, region, mark, &spans);
    interp.scratch.truncate(mark);
    out
}

/// The registration of the validated ranges of [`region_register_disjoint_ranges`], in order: range
/// `i` is `spans[i]`, `(first, count)`, of the object rooted at `interp.scratch[targets + i]`. The
/// caller takes the targets off the holder, and what an allocation that fails leaves above them.
fn register_ranges(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
    targets: usize,
    spans: &[(i64, i64)],
) -> Out {
    // The answer holds descriptors of the caller's own storage: a runtime-made result of the
    // registration protocol, in the home region whatever is selected (ADR-018 C.2), so that a
    // registration under an allocation lease never fails after its effect.
    let results = interp.new_runtime_array(heap, process, spans.len())?;
    let mark = interp.scratch.len();
    interp.scratch.push(results);
    for (i, &(first, len)) in spans.iter().enumerate() {
        let target = interp.scratch[targets + i];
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
                covered: target,
                first: Some(first),
                length: Some(len),
                parts: Oop::NULL,
                id,
            },
        )?;
        interp.scratch.push(descriptor);
        append_registration(interp, heap, process, call, descriptor)?;
        let descriptor = interp.scratch.pop().expect("pushed above");
        let results = interp.scratch[mark];
        rt_set_slot(heap, results, i, descriptor)?;
    }
    Ok(PrimResult::Return(interp.scratch[mark]))
}

/// `RegionControl >> registerSubregionContaining:` (§4.13.2): distinct direct members of the
/// region's root subdivision move to a fresh child subdivision (their H1 tag is rewritten under
/// the quiescence handshake, a no-op with one worker). What was allocated under an allocation lease
/// into the region is such a member too, whichever fresh subdivision it carries, and so is a member of
/// a subregion that has been unregistered (`AuthorityTables::is_direct_member`). Either is refused only
/// while a lease or a loan covers it ([`registration_conflict`]).
///
/// The argument is read once, by the caller's authority, as in
/// [`region_register_disjoint_ranges`]; the members that were checked are the ones that move, across
/// a quiescence round too.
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
    let members = match argument_elements(interp, heap, process, call, members, None) {
        Ok(members) => members,
        Err(out) => return Ok(out),
    };
    let count = members.len();
    if !members.iter().all(|member| member.is_reference())
        || named_twice(&members)
        || !are_direct_members(interp, heap, region, &members)
    {
        return Ok(PrimResult::Fail);
    }
    // Moving members into a subregion relocates their logical membership (§4.13.2, §4.13.4).
    for &member in &members {
        if let Some(out) = registration_conflict(interp, heap, process, call, member, None) {
            return Ok(out);
        }
    }
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&members);
    let out = register_subregion(interp, heap, process, call, region, mark, count);
    interp.scratch.truncate(mark);
    out
}

/// Whether `members` name an object more than once. A program may register any number of them, so they are
/// sorted and not compared each with each. No collection may move them meanwhile: it allocates nothing in
/// the heap.
fn named_twice(members: &[Oop]) -> bool {
    let mut sorted = members.to_vec();
    sorted.sort_unstable();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

/// The tags of `members`, sorted.
fn sorted_tags(heap: &Heap, members: &[Oop]) -> Vec<u32> {
    let mut tags: Vec<u32> = members.iter().map(|&member| heap.tag(member).0).collect();
    tags.sort_unstable();
    tags
}

/// Whether all of `members` are direct members of `region` (`AuthorityTables::is_direct_member`). The
/// tables are asked for each tag once, since every other process waits for them meanwhile.
fn are_direct_members(
    interp: &Interpreter,
    heap: &Heap,
    region: RegionId,
    members: &[Oop],
) -> bool {
    let mut tags = sorted_tags(heap, members);
    tags.dedup();
    let tables = interp.authority.read();
    (tags.iter()).all(|&tag| tables.is_direct_member(region, Tag(tag)))
}

/// The registration of the validated members of [`region_register_subregion`], rooted at
/// `interp.scratch[mark..mark + count]`, and its descriptor. The caller takes the members off the
/// holder, and what an allocation that fails leaves above them.
fn register_subregion(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    region: RegionId,
    mark: usize,
    count: usize,
) -> Out {
    // The registration and the retag of its members as one step. Over a shared region of ordinary
    // objects any process may be accessing the members under a verdict cached for the root's tag,
    // so both happen inside a quiescence round that flushes every authority cache in it (ADR-019
    // J.6): the round is a GC point, after which the members, rooted meanwhile, are checked again.
    let registered = if interp.authority.is_shared_region(region) {
        interp.install_in_round(heap, process, |interp, heap, process| {
            register_members(
                interp,
                heap,
                &interp.scratch[mark..mark + count],
                region,
                process,
            )
        })
    } else {
        register_members(
            interp,
            heap,
            &interp.scratch[mark..mark + count],
            region,
            process,
        )
    };
    let id = match registered {
        Some(Ok((_, id))) => id,
        // The subregion's tag: a spent budget is a resource failure before any effect (ADR-018
        // G.3).
        Some(Err(mt_core::ErrorCategory::ResourceFailure)) => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::RESOURCE_EXHAUSTED,
                "too many regions and loans at once: let some end first",
            );
        }
        Some(Err(_)) | None => return Ok(PrimResult::Fail),
    };
    let members = parts_array(interp, heap, process, (mark, count), Tag::RUNTIME)?;
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"subregion",
            control: call.receiver(process),
            covered: members,
            first: None,
            length: None,
            parts: Oop::NULL,
            id,
        },
    )?;
    let mark = interp.scratch.len();
    interp.scratch.push(descriptor);
    append_registration(interp, heap, process, call, descriptor)?;
    let descriptor = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(descriptor))
}

/// What the tables answer a subregion's registration: the subregion and its footprint, or the
/// refusal.
type Registration = Result<(SubdivisionId, FootprintId), mt_core::ErrorCategory>;

/// The registration of `registerSubregionContaining:` (§4.13.2): `members` — still direct members
/// of the root subdivision of `region` — move into a fresh child subregion, the tables' record and
/// every member's H1 tag in one step. `None` when a member no longer is one (checked again after a
/// quiescence round's GC point); the tables' refusal otherwise (`ResourceFailure` for a spent tag
/// budget). `members` is the primitive's own copy, which nobody else writes.
fn register_members(
    interp: &Interpreter,
    heap: &Heap,
    members: &[Oop],
    region: RegionId,
    process: &Process,
) -> Option<Registration> {
    if !are_direct_members(interp, heap, region, members) {
        return None;
    }
    let root = interp.authority.root_tag(region);
    let registered = interp
        .authority
        .register_subregion(&process.authority, SubdivisionId(root.0));
    if let Ok((subdivision, _)) = registered {
        interp
            .authority
            .note_members(subdivision, members.len() as u32);
        let left = sorted_tags(heap, members);
        for &member in members {
            heap.set_tag(member, subdivision.tag());
        }
        for same in left.chunk_by(|a, b| a == b) {
            interp
                .authority
                .members_leave(Tag(same[0]), same.len() as u32);
        }
    }
    Some(registered)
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
    let descriptor = call.arg(process, 0);
    let Some(id) = footprint_of(interp, heap, descriptor) else {
        return Ok(PrimResult::Fail);
    };
    if interp
        .authority
        .footprint(id)
        .is_none_or(|f| f.region != region)
    {
        return Ok(PrimResult::Fail);
    }
    unregister_footprint(interp, heap, process, call, descriptor, id)
}

/// The end of the registration `id` of `descriptor` for `unregister:` of a region's or a shared
/// storage's control (§4.13.5), whose caller the primitive has checked: the control, or
/// `BorrowConflict` while a live lease depends on the registration, itself or through a union.
fn unregister_footprint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    descriptor: Oop,
    id: FootprintId,
) -> Out {
    // ADR-019 F.3 (WS-A9.3; §4.16.6): a registration only transaction-local grants of other
    // attempts depend on is waited for — the owner is otherwise authorized —, then unregistered
    // after everything is validated again.
    let lent = interp
        .authority
        .read()
        .footprint_lent_by(id, Some(&process.authority));
    match lent {
        mt_authority::Lent::Local(lease) => {
            return Ok(interp.park_on_local_grant(heap, process, lease));
        }
        // ADR-020 I.1: within its transaction the accepted plan rules — `OwnershipError`.
        mt_authority::Lent::Family(_) => {
            return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
        }
        mt_authority::Lent::No | mt_authority::Lent::Ordinary => {}
    }
    match interp.authority.unregister(&process.authority, id) {
        Ok(()) => {
            release_covered(heap.shared(), descriptor);
            Ok(PrimResult::Return(call.receiver(process)))
        }
        // §4.13.5: unregistration does not revoke an accepted borrow (ADR-018 C.8).
        Err(mt_core::ErrorCategory::BorrowConflict) => Ok(signal_borrow_conflict(
            interp,
            heap,
            process,
            call,
            "a live lease depends on the registration",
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
    if !interp.authority.manages(&process.authority, region) {
        return Ok(PrimResult::Fail);
    }
    answer_registrations(interp, heap, process, call)
}

/// Where the list of `control`, a region's or a shared storage's, has the valid registrations, in
/// registration order.
fn valid_registrations(
    interp: &Interpreter,
    heap: &Heap,
    control: Oop,
) -> Result<Vec<usize>, VmError> {
    let valid = |d: Oop| {
        footprint_of(interp, heap, d).is_some_and(|id| interp.authority.footprint_is_valid(id))
    };
    Ok(registrations(heap, control)?
        .into_iter()
        .enumerate()
        .filter_map(|(i, d)| valid(d).then_some(i))
        .collect())
}

/// A new Array of the valid registrations of the receiver, a region's or a shared storage's
/// control, in registration order.
fn answer_registrations(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let valid = valid_registrations(interp, heap, call.receiver(process))?;
    // Descriptors of the owner's own storage: in the home region (ADR-018 C.2).
    let result = interp.new_runtime_array(heap, process, valid.len())?;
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
    let receiver = call.receiver(process);
    let valid = match footprint_of(interp, heap, receiver) {
        Some(id) => interp.authority.footprint_is_valid(id),
        None => return Ok(PrimResult::Fail),
    };
    Ok(PrimResult::Return(interp.boolean(valid)))
}

/// Why `target` and `parts` refuse a stranger.
const NOT_REACHED: &str = "a footprint's descriptor grants no access: its object or its members are answered to the owner or manager, and to the holder of a live loan that covers it";

/// What a descriptor is asked for ([`told`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// `target`: a range's object, or a whole shared storage.
    Target,
    /// `parts`: a subregion's members.
    Members,
}

/// What a descriptor tells the process that asks ([`told`]).
enum Told {
    /// Nothing, whoever asks: the footprint is of another kind, or its registration has ended.
    Nothing,
    /// The process may not reach the footprint.
    Refused,
    /// A range's object, or the runtime's Array of a subregion's members.
    Object(Oop),
    /// The object of a whole shared storage, which no program may get hold of.
    Storage(Oop),
}

/// What `descriptor` tells `process`: what the footprint covers, to the owner of the region or the manager
/// of the storage, also while it is lent, and to the holder of a live loan that covers it.
///
/// The owner may end the registration on another worker at any point in here, and the slot is empty
/// then. So the slot is read once, and the question is asked about the very object that is answered: a
/// coverage read after the end is another one, and tells nothing. What the end leaves is contained in
/// no loan ([`Coverage::ENDED`]), so it lets nobody in either.
fn told(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    descriptor: Oop,
    asked: Asked,
) -> Told {
    let Some(object) = covered(heap, descriptor) else {
        return Told::Nothing;
    };
    let Some(footprint) = interp.footprint_coverage(heap, descriptor) else {
        return Told::Nothing;
    };
    let told = match (&footprint.coverage, asked) {
        (Coverage::Range { target, .. }, Asked::Target) if *target == object => {
            Told::Object(object)
        }
        (Coverage::SharedCells { storage, cells, .. }, Asked::Target)
            if *storage == object && cells.whole =>
        {
            Told::Storage(object)
        }
        (Coverage::Subtree(_), Asked::Members) => Told::Object(object),
        _ => return Told::Nothing,
    };
    let reached = footprint.managed_by(&process.authority)
        || (interp.authority.read()).reaches_footprint(
            &process.authority,
            footprint.region,
            &footprint.coverage,
        );
    if reached { told } else { Told::Refused }
}

/// `FootprintDescriptor >> target` (`footprintTarget`; ADR-018's amendment on what a descriptor
/// holds): the indexed object of a range; for the footprint of a whole shared storage a read-only
/// `SharedReference` to it. `OwnershipError` for whoever may not reach the footprint ([`told`]);
/// nil for every other footprint, a range of a shared storage among them, whose reference would lead
/// to the slots beside it, and once the registration has ended. Fails into the body for anything
/// that is no descriptor the runtime made.
pub fn footprint_target(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    use mt_core::layout::shared_reference as sr;
    let descriptor = call.receiver(process);
    if footprint_of(interp, heap, descriptor).is_none() {
        return Ok(PrimResult::Fail);
    }
    let covered = match told(interp, heap, process, descriptor, Asked::Target) {
        Told::Storage(storage) => storage,
        Told::Object(object) => return Ok(PrimResult::Return(object)),
        Told::Refused => return refuse_stranger(interp, heap, process, call),
        Told::Nothing => {
            // A temporary footprint's object, or nil.
            let target = rt_slot(heap, descriptor, fd::PLACEHOLDER_TARGET)?;
            return Ok(PrimResult::Return(target));
        }
    };
    let Some(reference_class) = interp.well_known_class(well_known_classes::SHARED_REFERENCE)
    else {
        return Ok(PrimResult::Fail);
    };
    let mark = interp.scratch.len();
    interp.scratch.push(covered);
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
    Ok(PrimResult::Return(reference))
}

/// `FootprintDescriptor >> parts` of a subregion (`footprintMembers`): a fresh Array of its members as
/// they were registered, in the process's own region. `OwnershipError` for whoever may not reach the
/// footprint ([`told`]); nil once the registration has ended, and for every other footprint. Fails
/// into the body for anything that is no descriptor the runtime made.
pub fn footprint_members(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let descriptor = call.receiver(process);
    if footprint_of(interp, heap, descriptor).is_none() {
        return Ok(PrimResult::Fail);
    }
    let members = match told(interp, heap, process, descriptor, Asked::Members) {
        Told::Object(members) => members,
        Told::Refused => return refuse_stranger(interp, heap, process, call),
        Told::Nothing | Told::Storage(_) => return Ok(PrimResult::Return(interp.nil)),
    };
    // Held across the allocation: the descriptor may have lost them by then. A member that a transfer has left
    // out is none any more.
    let mark = interp.scratch.len();
    for i in 0..heap.len(members) {
        let member = rt_slot(heap, members, i)?;
        if member != interp.nil {
            interp.scratch.push(member);
        }
    }
    let answer = interp.new_runtime_array(heap, process, interp.scratch.len() - mark)?;
    for (i, member) in interp.scratch.split_off(mark).into_iter().enumerate() {
        rt_set_slot(heap, answer, i, member)?;
    }
    Ok(PrimResult::Return(answer))
}

/// The refusal of [`footprint_target`] and [`footprint_members`].
fn refuse_stranger(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.signal_well_known_from_primitive(
        heap,
        process,
        call,
        well_known_classes::OWNERSHIP_ERROR,
        NOT_REACHED,
    )
}

/// A leaf of a footprint tree, for disjointness checks. An empty footprint — a zero-length range,
/// a subregion without a member — is none: it is disjoint from every footprint (§4.13.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaf {
    /// Slots of an object, or cells of a shared storage, which lies in no region: the first, and one
    /// past the last.
    Slots(Oop, i64, i64),
    Subregion(Tag),
    /// The whole region (`wholeRegionFootprint`): it overlaps every footprint of its region.
    Whole,
}

/// The shared storage that `descriptor` names and the cells of it that its record `kind` covers: a
/// storage's footprint or a registered range of it (§4.14.1). `None` for any other footprint.
fn storage_cells(heap: &Heap, descriptor: Oop, kind: &FootprintKind) -> Option<(Oop, CellRange)> {
    let (hash, range) = match *kind {
        FootprintKind::SharedStorage { storage_hash, .. } => (storage_hash, None),
        FootprintKind::StorageRange {
            storage_hash,
            first,
            len,
            ..
        } => (storage_hash, Some(CellRange::part(first, len))),
        _ => return None,
    };
    let storage = descriptor_storage(heap, descriptor).filter(|&s| heap.ident_hash(s) == hash)?;
    let cells = match range {
        Some(range) => range,
        None => CellRange::whole(cells::cell_count(heap, storage)?),
    };
    Some((storage, cells))
}

/// Who manages the shared storage `storage` (§4.14.4), as the storage itself records it.
fn storage_manager(heap: &Heap, storage: Oop) -> Option<Domain> {
    use mt_core::layout::shared_storage_object as so;
    (rt_int(heap, storage, so::MANAGER).ok()).and_then(Domain::from_manager_payload)
}

/// What `descriptor` covers as long as it is registered (`footprint_descriptor_object::COVERED`).
fn covered(heap: &Heap, descriptor: Oop) -> Option<Oop> {
    (rt_slot(heap, descriptor, fd::PLACEHOLDER_COVERED).ok())
        .filter(|&s| s.is_reference() && s != heap.nil())
}

/// The shared storage that `descriptor` covers cells of, whole, a range of it, or a union by its first
/// part, whose storage the others share. `None` for a footprint of a region, and for one of a storage
/// whose registration or whose manager has ended.
fn descriptor_storage(heap: &Heap, descriptor: Oop) -> Option<Oop> {
    let mut descriptor = descriptor;
    loop {
        // A storage lies in no region.
        if rt_slot(heap, descriptor, fd::PLACEHOLDER_REGION).ok()? != heap.nil() {
            return None;
        }
        let parts = rt_slot(heap, descriptor, fd::PLACEHOLDER_PARTS).ok()?;
        if parts == heap.nil() {
            return covered(heap, descriptor);
        }
        descriptor = rt_slot(heap, parts, 0).ok()?;
    }
}

/// What a union to be is made of: every footprint that its parts name, through the unions among them.
#[derive(Default)]
struct Leaves {
    /// The leaves, each with the number of the part that names it.
    found: Vec<(u32, Leaf)>,
    /// Every footprint met: the first part that names it, and whether it is a leaf of `found`.
    met: HashMap<FootprintId, (u32, bool)>,
    /// Those that a later part names again.
    again: HashSet<FootprintId>,
}

impl Leaves {
    /// Adds what `descriptor` names, a union's by the parts its record has ([`union_parts`]), as the
    /// part `part`; `false` for anything that is no footprint, and where the part names something that is
    /// not empty and that an earlier part names too: it overlaps itself.
    ///
    /// A union may lie within unions as deep as a program has nested them, one more with each footprint
    /// it collects, so the walk keeps the parts it has still to look at in a list of its own. It looks at
    /// each once, and a second time where a later part names it again: what may be named twice are empty
    /// registrations or unions of these, and following each path to them would take twice as long with
    /// every union around it.
    fn add(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        part: u32,
        descriptor: Oop,
    ) -> Result<bool, VmError> {
        let mut pending = vec![descriptor];
        while let Some(descriptor) = pending.pop() {
            let Some(id) = footprint_of(interp, heap, descriptor) else {
                return Ok(false);
            };
            let first = match self.met.get(&id) {
                None => true,
                Some(&(by, _)) if by == part => continue,
                Some((_, true)) => return Ok(false),
                Some((_, false)) if !self.again.insert(id) => continue,
                Some((_, false)) => false,
            };
            let Some(record) = interp.authority.footprint(id) else {
                return Ok(false);
            };
            if let FootprintKind::Union(ids) = &record.kind {
                let Some(parts) = union_parts(interp, heap, descriptor, ids) else {
                    return Ok(false);
                };
                pending.extend(parts);
            }
            if !first {
                continue;
            }
            let leaf = match &record.kind {
                FootprintKind::Range { .. } => range_of(heap, descriptor)?
                    .filter(|&(_, _, len)| len > 0)
                    .map(|(target, first, len)| Leaf::Slots(target, first, first + len)),
                FootprintKind::Subregion(sub) => (!interp.authority.read().is_memberless(*sub))
                    .then_some(Leaf::Subregion(sub.tag())),
                FootprintKind::WholeRegion(_) => Some(Leaf::Whole),
                FootprintKind::SharedStorage { .. } | FootprintKind::StorageRange { .. } => {
                    let Some((storage, cells)) = storage_cells(heap, descriptor, &record.kind)
                    else {
                        return Ok(false);
                    };
                    let first = i64::from(cells.first);
                    (cells.len > 0)
                        .then(|| Leaf::Slots(storage, first, first + i64::from(cells.len)))
                }
                FootprintKind::Union(_) => None,
            };
            self.met.insert(id, (part, leaf.is_some()));
            self.found.extend(leaf.map(|leaf| (part, leaf)));
        }
        Ok(true)
    }
}

/// Whether no two leaves of different parts overlap (§4.13.4), each given with the number of its part;
/// `tag_of` is an object's tag. By sorting, since a program may name as many footprints as it has
/// registered: a comparison of each with each would hold up every stop of the world for as long.
fn parts_are_disjoint(leaves: &[(u32, Leaf)], tag_of: impl Fn(Oop) -> Tag) -> bool {
    let whole = leaves.iter().find(|(_, leaf)| *leaf == Leaf::Whole);
    if let Some((whole, _)) = whole {
        return leaves.iter().all(|(part, _)| part == whole);
    }
    let mut subregions = Vec::new();
    let mut slots = Vec::new();
    for &(part, leaf) in leaves {
        match leaf {
            Leaf::Slots(object, first, end) => slots.push((object, first, end, part)),
            Leaf::Subregion(tag) => subregions.push((tag.0, part)),
            Leaf::Whole => {}
        }
    }
    subregions.sort_unstable();
    slots.sort_unstable();
    if (subregions.windows(2)).any(|two| two[0].0 == two[1].0 && two[0].1 != two[1].1) {
        return false;
    }
    // Of the object at hand: how far the slots before reach, and the part that does. Whatever else reaches
    // over a slot from another part has overlapped that one.
    let mut reached: Option<(Oop, u32, i64)> = None;
    for &(object, first, end, part) in &slots {
        let tag = tag_of(object).0;
        let at = subregions.partition_point(|&(sub, _)| sub < tag);
        if (subregions.get(at)).is_some_and(|&(sub, by)| sub == tag && by != part) {
            return false;
        }
        reached = match reached.filter(|r| r.0 == object) {
            Some((_, by, furthest)) if first < furthest && by != part => return false,
            Some(before) if before.2 >= end => Some(before),
            _ => Some((object, part, end)),
        };
    }
    true
}

/// `FootprintDescriptor class >> unionOf:` (§4.13.1): a union over valid, pairwise disjoint
/// footprints of one region, or of one shared storage (§4.14.1), which lies in no region. Unions are
/// descriptors, not registrations. The argument is read once, by the caller's authority, as in
/// [`region_register_disjoint_ranges`].
pub fn footprint_union(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let footprints = call.arg(process, 0);
    let footprints = match argument_elements(interp, heap, process, call, footprints, None) {
        Ok(footprints) if footprints.is_empty() => return Ok(PrimResult::Fail),
        Ok(footprints) => footprints,
        Err(out) => return Ok(out),
    };
    let count = footprints.len();
    let mut ids = Vec::new();
    let mut leaves = Leaves::default();
    // The region and the storage of the first one, which the others share.
    let mut within = None;
    for (part, &d) in (0..).zip(&footprints) {
        let Some(id) = footprint_of(interp, heap, d) else {
            return Ok(PrimResult::Fail);
        };
        let Some(record) = interp.authority.footprint(id) else {
            return Ok(PrimResult::Fail);
        };
        let lies_in = (record.region, descriptor_storage(heap, d));
        if !interp.authority.footprint_is_valid(id) || within.is_some_and(|w| w != lies_in) {
            return Ok(PrimResult::Fail);
        }
        within = Some(lies_in);
        if !leaves.add(interp, heap, part, d)? {
            return Ok(PrimResult::Fail);
        }
        ids.push(id);
    }
    if !parts_are_disjoint(&leaves.found, |object| heap.tag(object)) {
        return Ok(PrimResult::Fail);
    }
    let Some((region, storage)) = within else {
        return Ok(PrimResult::Fail);
    };
    let control = interp.authority.region_control(region);
    let manager = storage.and_then(|storage| storage_manager(heap, storage));
    let id = match (storage, manager) {
        (Some(_), Some(manager)) => (interp.authority.write()).create_storage_union(manager, &ids),
        (None, _) if !control.is_null() => interp.authority.create_union(region, &ids),
        _ => return Ok(PrimResult::Fail),
    };
    let Ok(id) = id else {
        return Ok(PrimResult::Fail);
    };
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&footprints);
    let descriptor = union_descriptor(interp, heap, process, region, id, mark, count);
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(descriptor?))
}

/// The descriptor of the union `id` over the footprints rooted at
/// `interp.scratch[mark..mark + count]`; the caller takes them off the holder.
fn union_descriptor(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    region: RegionId,
    id: FootprintId,
    mark: usize,
    count: usize,
) -> Result<Oop, VmError> {
    let parts = parts_array(interp, heap, process, (mark, count), Tag::VALUE)?;
    // A shared storage's parts have no region, whose descriptor the union would name.
    let control = match descriptor_storage(heap, interp.scratch[mark]) {
        Some(_) => Oop::NULL,
        None => interp.authority.region_control(region),
    };
    new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"union",
            control,
            covered: Oop::NULL,
            first: None,
            length: None,
            parts,
            id,
        },
    )
}

/// `Object >> basicResize:` (§4.13.4): shrinks an owned, writable indexed identity object to
/// `n` indexed slots. The heap cannot shrink an object in place, so the object carries its
/// logical size (`Interpreter::logical_len`; H0's RESIZED and the dropped tail, the
/// administrator's decision D205): identity, hash, class and membership are unchanged, the
/// dropped slots are `nil` or zero and unreachable through every primitive, and the registered
/// ranges a shrink cannot preserve are invalidated atomically. A growth back within the physical
/// size is performed in place, its slots `nil` or zero; a growth beyond it fails into the body.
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
    if n < 0 || !(receiver.is_reference() || receiver.is_small_float()) {
        return Ok(PrimResult::Fail);
    }
    // A Float has a slot for its datum, whether or not it is an object.
    if receiver.is_small_float() {
        return Ok(fault(interp, heap, process, call, AccessFault::Immutable));
    }
    let tag = heap.tag(receiver);
    if tag == Tag::VALUE || heap.branch(receiver) == Branch::Value {
        return Ok(fault(interp, heap, process, call, AccessFault::Immutable));
    }
    if tag == Tag::RUNTIME {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    // Slice WS-PF6's review (RV-PF6, finding 1): a closure's slots are the runtime's alone
    // (`Interpreter::is_closure`; slice WS-K40, §6.8.1, §28.2), as `basicAt:put:` refuses them —
    // its tag is its creator's, so the tag test above does not reach it, and a shrink would clear
    // its outer context and receiver. Every other object whose slots the runtime alone writes is
    // tag 0 (contexts, processes, compiled code, the runtime's tables and weak tables, storage
    // controls) or a value; the runtime's protocol objects of a process's tag (exceptions,
    // descriptions, outcomes, a `doesNotUnderstand:` message) keep it in named slots, which a
    // resize never drops (`fixed` below).
    if interp.is_closure(heap, receiver) {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    // RV-PF6's finding 2: region 0 (`IMAGE_SHARED_TAG`) is no owned storage either — every
    // process may read and write its slots, an attempt's buffered stores among them — so its
    // objects are refused before effect, as a shared region's are below; §4.13.4's "owned,
    // writable" and the method's contract say so, and before the slice nothing enforced it. A
    // stored length is then written only by the object's one owner, outside every attempt
    // (TxClass Forbidden), so no two processes meet on it: lent storage refuses below, a sealed or
    // transfer unit's region refuses below (a transferred unit's objects have one owner at a
    // time), a shared region's refuses below; Level 0 runs the primitive as a barrier, the chain
    // resolved first, never inside a speculative attempt (ADR-028 B.5); failure export copies
    // completed values only, which a resize never makes; and an image's save and load keep every
    // object's tag (the review's re-check), so no resized object becomes region 0's — the loader
    // refuses a RESIZED region-0 object and the heap asserts it where the bit is set
    // (`SharedHeap::set_logical_len`), so a shared read of an object's bytes reads every byte.
    if tag.0 == IMAGE_SHARED_TAG {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    // A resize of lent storage is a layout change no grant permits (ADR-018 C.8, §4.13.4).
    if let Some(out) = lent_storage_conflict(interp, heap, process, call, receiver) {
        return Ok(out);
    }
    // A shared region's object is no owned storage (§4.14.5: the region and its objects never
    // become owned storage; ADR-019 J.3): every execution may be accessing its slots, and a
    // structural change of it is no part of the minimum protocol — refused before effect.
    if interp.authority.has_shared_regions()
        && interp.authority.read().shared_region_of_tag(tag).is_some()
    {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    if let Err(f) = crate::local_grants::resolve_object_of(
        interp,
        heap,
        process,
        receiver,
        mt_authority::Access::Write,
    ) {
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
    // A growth within the physical count — back over slots an earlier shrink dropped, which read
    // `nil` or zero — is performed in place; beyond it the body runs (D205; slice WS-PF6).
    let fixed = if heap.format(receiver).holds_oops() {
        instance_size(heap, receiver)
    } else {
        0
    };
    if n as usize > heap.len(receiver).saturating_sub(fixed) {
        return Ok(PrimResult::Fail);
    }
    // The registered ranges of the receiver that reach past the new size are invalid from now on
    // (§4.13.4): found through the tables' sorted index by the receiver's identity hash (ADR-021
    // E.4 (e)), each confirmed against its descriptor's target, since another live object may share
    // the hash.
    let control = interp
        .authority
        .region_of_tag(tag)
        .map(|region| (region, interp.authority.region_control(region)))
        .filter(|(_, control)| !control.is_null());
    let mut cut: Vec<(FootprintId, Oop)> = Vec::new();
    if let Some((region, control)) = control {
        let hash = heap.ident_hash(receiver);
        let descriptor_class = interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR);
        for (id, first0, len) in interp.authority.ranges_of_object(region, hash) {
            if i64::from(first0) + i64::from(len) <= n {
                continue;
            }
            let Some(descriptor) = descriptor_class
                .and_then(|class| registration_with_id(heap, control, id, class))
                .filter(|&d| covered(heap, d) == Some(receiver))
            else {
                continue;
            };
            // A lent zero-length range covers no storage, so the storage check above passed it by.
            // Its registration stays valid until the grant returns all the same.
            if len == 0 {
                let lent = interp
                    .authority
                    .read()
                    .footprint_lent_by(id, Some(&process.authority));
                let message =
                    "a live grant depends on a registration the operation would invalidate";
                if let Some(out) =
                    lent_registration_conflict(interp, heap, process, call, lent, message)
                {
                    return Ok(out);
                }
            }
            cut.push((id, descriptor));
        }
    }
    interp.set_logical_len(receiver, fixed + n as usize);
    for (id, descriptor) in cut {
        interp.authority.invalidate(id);
        release_covered(heap.shared(), descriptor);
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

/// A plan's validation with its decider (ADR-020 D.3): what
/// [`Interpreter::resolve_borrows_decided`] hands its caller for a closed child's witness.
pub type PlanVerdict = Decided<Result<(), GrantRefusal>>;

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
    /// For a shared storage's footprint, the storage's manager — the process or the actor that alone
    /// may lend it (§4.14.4, §4.15.2); `None` otherwise.
    pub manager: Option<Domain>,
}

impl FootprintCoverage {
    /// Whether the execution of `issuer` manages the shared storage the footprint covers.
    pub fn managed_by(&self, issuer: &AuthorityContext) -> bool {
        self.manager
            .is_some_and(|manager| Principal::of(issuer).holds(manager))
    }
}

impl Interpreter {
    /// Resolves `descriptor`, a `FootprintDescriptor`, into what a grant would cover (ADR-018
    /// B.2–B.3): a subregion or the whole region as a subtree, a range as identity-confirmed
    /// slots of its target (the descriptor holds the target, the record its identity hash), a
    /// union part by part, a shared storage or a range of it as its cells (§4.14.1). A footprint whose
    /// record is gone (a retired region's, G.3) covers nothing; the issuer check refuses it first.
    /// `None` for anything that is not a descriptor, and for the footprint of a shared storage whose
    /// registration has ended: the descriptor names no storage any more, whose manager could lend it.
    pub fn footprint_coverage(&self, heap: &Heap, descriptor: Oop) -> Option<FootprintCoverage> {
        let footprint = footprint_of(self, heap, descriptor)?;
        let region = rt_slot(heap, descriptor, fd::PLACEHOLDER_REGION)
            .ok()
            .filter(|r| {
                r.is_reference() && heap.len(*r) > region_descriptor_object::PLACEHOLDER_REGION_ID
            })
            .and_then(|r| rt_int(heap, r, region_descriptor_object::PLACEHOLDER_REGION_ID).ok())
            .and_then(|id| u64::try_from(id).ok())
            .map(RegionId);
        let mut parts = self.covered_parts(heap, descriptor)?;
        let coverage = match self
            .authority
            .footprint(footprint)
            .map(|record| record.kind)
        {
            Some(FootprintKind::Union(_)) => Coverage::Union(parts),
            _ => parts.pop()?,
        };
        let manager = descriptor_storage(heap, descriptor).and_then(|s| storage_manager(heap, s));
        if region.is_none() && manager.is_none() {
            return None;
        }
        Some(FootprintCoverage {
            footprint,
            region,
            coverage,
            manager,
        })
    }

    /// What `descriptor` covers, a union's parts in the order in which it names them, through the unions
    /// among them, however deep these lie. What has been met already is passed over: no two parts of a
    /// union overlap, so a footprint named again covers nothing.
    fn covered_parts(&self, heap: &Heap, descriptor: Oop) -> Option<Vec<Coverage>> {
        let mut parts = Vec::new();
        let mut seen = HashSet::new();
        let mut pending = vec![descriptor];
        while let Some(descriptor) = pending.pop() {
            let id = footprint_of(self, heap, descriptor)?;
            if !seen.insert(id) {
                continue;
            }
            let Some(record) = self.authority.footprint(id) else {
                parts.push(Coverage::ENDED);
                continue;
            };
            parts.push(match record.kind {
                FootprintKind::Subregion(sub) | FootprintKind::WholeRegion(sub) => {
                    Coverage::Subtree(sub)
                }
                FootprintKind::Range {
                    first,
                    len,
                    layout_ver,
                    ..
                } => match range_target(heap, descriptor) {
                    Some(target) => Coverage::Range {
                        target,
                        hash: heap.ident_hash(target),
                        first,
                        len,
                        layout: layout_ver,
                        sub: SubdivisionId(heap.tag(target).0),
                    },
                    None => Coverage::ENDED,
                },
                FootprintKind::StorageRange { .. } | FootprintKind::SharedStorage { .. } => {
                    match storage_cells(heap, descriptor, &record.kind) {
                        Some((storage, cells)) => Coverage::SharedCells {
                            storage,
                            hash: heap.ident_hash(storage),
                            cells,
                        },
                        None => Coverage::ENDED,
                    }
                }
                FootprintKind::Union(ids) => {
                    let within = union_parts(self, heap, descriptor, &ids)?;
                    pending.extend(within.into_iter().rev());
                    continue;
                }
            });
        }
        Some(parts)
    }

    /// Step 1 of a compound acceptance (ADR-018 B.3): validates a plan's resolved borrow
    /// requests for `issuer` without effect, under the tables' read lock, in §4.15.3's order —
    /// issuer authority, footprint validity, the plan's own overlaps, the live grants. Fills each
    /// delegated request's `parent`. A refusal establishes nothing (F-34.3-021). The verdict
    /// comes with its decider (ADR-020 D.3; `mt_authority::tm::Decided`), which a member's
    /// witness records for a nested admission from WS-A10.1.
    pub fn validate_borrows(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> mt_authority::tm::Decided<Result<(), GrantRefusal>> {
        self.authority.read().validate_grants(issuer, requests)
    }

    /// The tables' part of step 2 (ADR-018 B.3): secures their capacity for `requests`, so that
    /// the acceptance allocates nothing. The ledger's part is the caller's `ledger.reserve(plan)`
    /// with one lease per request (`Plan::leases`), whose pre-assigned indices the grants take.
    pub fn reserve_borrows(&self, issuer: &AuthorityContext, requests: &[GrantRequest]) {
        self.authority.write().reserve_grants_of(issuer, requests);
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
    ///
    /// A grant over a shared region of ordinary objects is accepted inside a quiescence round that
    /// flushes every authority cache in the same round (ADR-019 J.6;
    /// [`Interpreter::install_in_round`]): any process may hold a `Verdict::Shared` for the
    /// region's tags, and no stripe can stop its write the way a cell's `Granted` orec does.
    pub fn install_borrows(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        requests: &mut [GrantRequest],
        reservation: &Reservation<'_>,
    ) -> Result<(), GrantRefusal> {
        let leases = &reservation.lease_indices()[..requests.len()];
        let cells = requests.iter().any(|r| r.coverage.storage().is_some());
        let region = {
            let tables = self.authority.read();
            requests.iter().any(|r| {
                r.region
                    .is_some_and(|region| tables.is_shared_region(region))
            })
        };
        if !cells && !region {
            self.authority
                .write()
                .install_grants(&process.authority, requests, leases)?;
            process.authority.flush();
            return Ok(());
        }
        // The world stop is a GC point: the requests' oops ride in the scratch holder across it.
        let mark = self.scratch.len();
        for request in requests.iter_mut() {
            request.trace(&mut |oop| self.scratch.push(*oop));
        }
        let installed = if region {
            self.install_in_round(heap, process, |interp, heap, process| {
                interp.restore_request_oops(requests, mark);
                interp.install_grants_stopped(heap, &process.authority, requests, leases)
            })
        } else {
            let stop = self.stop_world(heap, process);
            self.restore_request_oops(requests, mark);
            let installed =
                self.install_grants_stopped(&stop, &process.authority, requests, leases);
            drop(stop);
            installed
        };
        installed?;
        process.authority.flush();
        Ok(())
    }

    /// The requests' oops back from the scratch holder at `mark`, where [`install_borrows`]
    /// rooted them across its world stop, which may have moved them; the holder truncated.
    ///
    /// [`install_borrows`]: Self::install_borrows
    fn restore_request_oops(&mut self, requests: &mut [GrantRequest], mark: usize) {
        let mut at = mark;
        for request in requests.iter_mut() {
            request.trace(&mut |oop| {
                *oop = self.scratch[at];
                at += 1;
            });
        }
        self.scratch.truncate(mark);
    }

    /// The acceptance of [`install_borrows`] with the world stopped (B.3 step 4, B.5): the grants
    /// installed under the tables' write lock, all or none, and — for a `SharedStorage`'s cells —
    /// the storage's marks set in the same locked step, no `shared*` primitive in flight.
    ///
    /// [`install_borrows`]: Self::install_borrows
    fn install_grants_stopped(
        &self,
        heap: &Heap,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
        leases: &[LeaseIdx],
    ) -> Result<(), GrantRefusal> {
        let mut tables = self.authority.write();
        let installed = tables.install_grants(issuer, requests, leases);
        if installed.is_ok() {
            for &lease in leases {
                tables.mark_cells(heap, lease);
            }
        }
        installed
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
                    destination: request.region.map_or(u64::MAX, |r| r.0),
                    delegable: true,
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
    ///
    /// The return of a grant over a `SharedStorage` restores the storage's marks — the orecs and
    /// the `STATE` word an exclusive grant set, the read-only count — **in the same step, under
    /// the tables' write lock, that removes the grant** (ADR-018 B.5–B.6 as amended; WS-A9.2b):
    /// every access to the cells is admitted under that lock (`AuthorityTables::shared_access`),
    /// so for every accessor the removal and the restoration are one step. An access admitted
    /// once the lock is released finds the marks restored and takes the versioned path; one that
    /// read the marks set before takes the lock and finds both done. Restored later, the marks
    /// would admit a non-holder that still sees the grant's `STATE`, whose write `sharedAtPut`
    /// then stores in place like the holder's — no orec lock and no version, a tentative value
    /// visible inside an attempt and undone over later commits (§17.2), and inside an attempt
    /// an untracked read of a `Granted` cell (§16.3). The restoration takes no other lock and no
    /// world stop: the holder, the only one who reached the cells in place, has stopped
    /// accessing them — it settled or returns the lease itself.
    ///
    /// It wakes, for each slot the grant covered that accesses wait for, the access whose turn it is:
    /// the first one to that slot whose wait the return has ended (`AuthorityTables::turns`;
    /// ADR-019 I.2; ADR-018 B.6 as amended). They are found under the same lock — the lock a
    /// waiting access holds while it checks the grants and queues, so no wake is lost — and woken
    /// once the lock is released: each revalidates and performs, fails for an independent reason,
    /// or waits on for a grant accepted meanwhile. Where the grants that the accesses to a slot
    /// wait for still suspend them all, as a stranger's under the grant this one was lent on from,
    /// none of them is woken. Those of more slots than `Turns` holds are found under a new lock, a
    /// number of slots at a time. Beside them the return wakes every transaction waiting at its
    /// retry point for the storage's grants (I.3, WS-A9.2b), taken out of the queue under the same
    /// lock, under which each registered with its grant check: each re-executes its attempt, or
    /// registers again while another grant suspends it. For a transaction-local grant of any
    /// coverage it also takes, under the same lock, the processes waiting for its return in the
    /// grant's lease queue (ADR-019 F.3, WS-A9.3: parked bytecodes, primitives and establishments,
    /// attempts at their retry point), each registered under that lock while the grant lived, and
    /// wakes them after it: no wake is lost. Allocation-free: the restoration stores atomically,
    /// the accesses' tickets were secured when they queued, `Turns` has its room in itself, and the
    /// retry waiters' and the lease queue's lists move out whole.
    pub fn return_lease(&self, lease: LeaseIdx) -> LeaseReturn {
        self.return_lease_with(lease, |_, _| {})
    }

    /// [`return_lease`](Self::return_lease) with `released` called with the storage of a
    /// returned `SharedStorage` grant at the first moment another accessor can be admitted to its
    /// cells — just after the tables' write lock is released, before the wakes —: the test-only
    /// hook of the invariant that the grant's removal and the marks' restoration are one step
    /// (`return_lease` passes a closure that does nothing). It runs inside the return's
    /// `NoAllocZone`.
    fn return_lease_with(
        &self,
        lease: LeaseIdx,
        mut released: impl FnMut(&Self, Oop),
    ) -> LeaseReturn {
        let _zone = NoAllocZone::enter();
        match self.ledger.begin_lease_return(lease) {
            ReturnStep::Returned => return LeaseReturn::AlreadyReturned,
            ReturnStep::Wait(child) => return LeaseReturn::Wait(child),
            ReturnStep::Ready => {}
        }
        let (storage, mut turns, mut retrying, mut local) = {
            let mut tables = self.authority.write();
            // ADR-019 F.3 (WS-A9.3): the processes waiting for this grant's return — external
            // executions excluded only by it, attempts at their retry point — are taken under the
            // lock that removes it, under which each registered while it lived: no wake is lost.
            let local = tables.take_local_waiters(lease);
            let removed = tables.remove_grant(lease);
            let lent = removed.and_then(|g| Some((g.coverage.storage()?, g)));
            let (storage, turns, retrying) = match lent {
                Some((storage, grant)) => {
                    // The marks go in the step that removes the grant: no access is admitted
                    // between the two (see the documentation above). What is left of them the
                    // grants still live say: a part lent on from an exclusive grant goes back to
                    // that one's holder alone (§4.15.4, §4.16.1).
                    tables.unmark_cells(&self.shared_heap, &grant);
                    (
                        Some(storage),
                        Some(tables.turns(&grant.coverage)),
                        tables.take_retry_waiters(storage),
                    )
                }
                None => (None, None, RetryWaiters::default()),
            };
            (storage, turns, retrying, local)
        };
        if let Some(storage) = storage {
            released(self, storage);
        }
        while let Some(woken) = &mut turns {
            self.sched.wake_each(woken.as_mut_slice(), |&pid| pid);
            turns = self.authority.read().further_turns(woken);
        }
        self.sched
            .wake_each(retrying.as_mut_slice(), |waiter| waiter.pid);
        self.sched.wake_all(&mut local);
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
    pub(crate) fn return_lease_tree(&self, lease: LeaseIdx) -> usize {
        let mut returned = 0;
        loop {
            // Row 5 of §27.6.10 (ADR-018 D.4; WS-A8): the probe at each step of a nested return,
            // where a naive return would allocate a traversal stack. A governor fires here, so
            // an injection test never passes vacuously, and a fired probe changes nothing: the
            // walk below follows first children through the records and allocates nothing.
            let _ = mt_ledger::check(
                mt_core::InjectionPoint::DuringNestedLeaseReturn,
                mt_core::AllocationClass::Admission,
                mt_core::FaultOperation::LeaseReturn,
            );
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
    /// its settlement finishes; an invocation's from its operation's pid block in the scope
    /// record (`Ledger::invocation_pid`, WS-F3), which lives until the operation's outcome is
    /// delivered.
    fn holder_pid(&self, holder: Holder) -> Option<Pid> {
        match holder {
            Holder::Child(idx) => self.ledger.producer_of(idx),
            Holder::Invocation(scope, position) => self.ledger.invocation_pid(scope, position),
            // ADR-019 F.3: an attempt's transaction-local grants return through its record
            // (`return_local_grants`) and, at a fatal end, by its process's pid; no settlement
            // names the attempt as the holder.
            Holder::Attempt(_) => self.ledger.lease_holder_pid(holder),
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
        let Some(pid) = self.holder_pid(holder) else {
            return 0;
        };
        self.return_all_leases_of(pid)
    }

    /// [`return_all_leases`](Self::return_all_leases) of the holder whose pid the caller knows
    /// — the settling process itself (ADR-018 G.4: an invocation's settlement need not look its
    /// pid up in its operation's record). One atomic load while no lease lives anywhere, a
    /// lock-free look at the lease table's holders while `pid` holds none.
    pub(crate) fn return_all_leases_of(&self, pid: Pid) -> usize {
        if !self.ledger.has_leases() {
            return 0;
        }
        let _zone = NoAllocZone::enter();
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

// --- Plans with borrow requests: assignment, disjoint plans, sequential lending (ADR-018 B.1,
// B.7, B.8; WS-A6, slice A6.4) ---

/// How an operation assigns a plan's borrow requests (ADR-018 B.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowAssignment {
    /// `fork:under:`: one child, at position 0.
    Fork,
    /// `forkAll:under:`: `n` children, block `i` at position `i`.
    ForkAll(u32),
    /// A parallel collection or reduction of `n` positions. `Collection(0)`, an operation over
    /// empty input, lends nothing, and its requests are judged all the same, for the one holder
    /// `judged` counts (§11.2 "Empty input").
    Collection(u32),
}

impl BorrowAssignment {
    /// The children or invocations of the operation.
    fn positions(self) -> u32 {
        match self {
            BorrowAssignment::Fork => 1,
            BorrowAssignment::ForkAll(n) | BorrowAssignment::Collection(n) => n,
        }
    }

    /// The children or invocations the plan's requests are judged for: the operation's, or one
    /// that an operation over empty input does not have (§11.2: what every other input rejects,
    /// an empty one rejects). Its grants are validated and never installed.
    pub(crate) fn judged(self) -> u32 {
        match self {
            BorrowAssignment::Collection(0) => 1,
            _ => self.positions(),
        }
    }
}

/// Why a plan's borrow requests cannot be accepted (ADR-018 B.3 step 1, B.7): before any effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowRefusal {
    /// The plan does not fit the operation (`InvalidArgument`): an element that is not a
    /// `BorrowRequest`, an unknown mode, delegation or assignment, `exclusiveEach:` footprints
    /// that do not match the children or positions in number, an assignment the operation does
    /// not take, two sequential lendings.
    InvalidArgument(&'static str),
    /// A borrowed binding (`InvalidCapture`, ADR-018 B.9, §6.8.5): a Symbol in the borrowing
    /// facet, or a request whose footprint is one or holds one, names a lexical cell, which M4
    /// never lends.
    InvalidCapture(&'static str),
    /// A footprint that is not a `FootprintDescriptor`, or an exclusive footprint lent to every
    /// one of several children or positions (`InvalidFootprint`, §4.16.3).
    InvalidFootprint(&'static str),
    /// The authority tables refused, in §4.15.3 step 1's order.
    Grant(GrantRefusal),
    /// No refusal (§16.8.2; `crate::progress`): the grants are admitted, and a transaction that
    /// conflicts keep discarding holds changes of what they cover back. The establishment waits for
    /// the end of its pause and is validated again.
    HeldBack(Mark),
}

/// A plan's borrow requests resolved and validated for one operation (ADR-018 B.3 step 1, B.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BorrowPlan {
    /// The grants accepted with the operation, in plan order — `exclusive:`/`readOnly:` for the
    /// one child or every position, `exclusiveEach:` footprint `i` to position `i` — each with
    /// its holder's position and the index of its request in the plan.
    pub grants: Vec<(GrantRequest, u32, usize)>,
    /// A `sequential:` request (§4.16.4): validated with the operation, granted to each
    /// invocation in input order as it starts ([`Interpreter::grant_sequential`]); its holder is
    /// the first position's.
    pub sequential: Option<(GrantRequest, usize)>,
}

impl BorrowPlan {
    /// The lease records the operation reserves (`Plan::leases`): one per grant, and one reused
    /// for every sequential grant (B.7).
    pub fn leases(&self) -> u32 {
        self.grants.len() as u32 + u32::from(self.sequential.is_some())
    }
}

/// One operation's sequential lending (ADR-018 B.7, §4.16.4): its validated request, the
/// issuer's authority as it was admitted, and the one lease record every grant reuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequentialLending {
    /// The request (its holder rewritten at each grant).
    pub request: GrantRequest,
    /// The issuer's authority at admission: every grant is validated against it.
    pub issuer: AuthorityContext,
    /// The reused record, under its current generation.
    pub lease: LeaseIdx,
}

/// The Symbol `name`, answered by the interpreter's symbol table without allocating.
fn symbol_named(interp: &Interpreter, heap: &Heap, name: &[u8], oop: Oop) -> bool {
    crate::runtime::symbol_is(heap, oop, name) && !interp.nil.is_null()
}

impl Interpreter {
    /// Resolves the borrow requests of a plan (`requests`, the `borrowing` Array of a
    /// `CapturePlan`) for an operation issued by `issuer` (ADR-018 B.1, B.3 step 1, B.7, B.8):
    /// each request's fields by position (`mt_core::layout::borrow_request`), its descriptors
    /// through [`footprint_coverage`](Self::footprint_coverage), its assignment by B.7's table —
    /// `#single` exclusive to one child or position only (`InvalidFootprint` otherwise),
    /// read-only to every one; `#each` footprint `i` to position `i`, as many as there are
    /// (`InvalidArgument` otherwise, and for a single fork); `#sequential` for a collection only
    /// —, the holder of position `i` being `holder(i)`; an entry naming a lexical cell is
    /// `InvalidCapture` (B.9). An operation over empty input (`BorrowAssignment::Collection(0)`)
    /// lends nothing, and its plan is judged as for an input of one element (§11.2 "Empty
    /// input"): `#single` and `#sequential` for that element's `holder(0)`, `#each` with exactly
    /// no footprint, since the input has no position to give one to. The caller drops the
    /// answer. Then the whole plan is validated against
    /// the tables (issuer authority, validity, the plan's overlaps — a disjoint plan's mutable
    /// footprints may not overlap, §4.16.3 —, the live grants), the sequential request with it.
    /// No effect; a refusal leaves nothing behind. The answer holds oops (see [`GrantRequest`]).
    ///
    /// **Inside a transaction** (the issuer's `AuthorityContext::family` set; ADR-020 H.2, I.1;
    /// slice WS-A10.2) every request is of class `GrantClass::TransactionLocal` of the issuer's
    /// transaction: a plan admitted there grants transaction-locally, and its validation meets
    /// the pending counts its transaction does not outrank (I.5).
    pub fn resolve_borrows(
        &self,
        heap: &Heap,
        issuer: &AuthorityContext,
        requests: Oop,
        assignment: BorrowAssignment,
        holder: impl Fn(u32) -> Pid,
    ) -> Result<BorrowPlan, BorrowRefusal> {
        self.resolve_borrows_decided(
            heap,
            issuer,
            requests,
            assignment,
            holder,
            &mut |_, _, _| {},
        )
    }

    /// [`resolve_borrows`](Self::resolve_borrows) handing the whole plan's validation, with its
    /// decider, to `decided` — the requests as validated and the verdict —, for a closed child's
    /// witness to record (ADR-020 D.3: "a nested admission's plan checks"; slice WS-A10.2), and
    /// what a refusal rests on, for an attempt's view (§4.14.2; `mt_authority::Ground`). Not
    /// called when the plan fails before its validation (its form) or lends nothing.
    pub fn resolve_borrows_decided(
        &self,
        heap: &Heap,
        issuer: &AuthorityContext,
        requests: Oop,
        assignment: BorrowAssignment,
        holder: impl Fn(u32) -> Pid,
        decided: &mut dyn FnMut(&[GrantRequest], PlanVerdict, Ground),
    ) -> Result<BorrowPlan, BorrowRefusal> {
        use mt_core::layout::borrow_request as br;
        // ADR-020 H.2: inside a transaction the plan's grants are transaction-local.
        let class = match issuer.family {
            Some(age) => GrantClass::TransactionLocal(age),
            None => GrantClass::Ordinary,
        };
        let mut plan = BorrowPlan::default();
        if requests.is_null() || requests == self.nil {
            return Ok(plan);
        }
        if !self.is_array(heap, requests) {
            return Err(BorrowRefusal::InvalidArgument(
                "a plan's borrow requests are an Array of BorrowRequests",
            ));
        }
        let request_class = self.well_known_class(well_known_classes::BORROW_REQUEST);
        let positions = assignment.positions();
        let judged = assignment.judged();
        let field = |request: Oop, i: usize| rt_slot(heap, request, i).unwrap_or(Oop::NULL);
        // B.9: a Symbol names a binding; a lexical cell is never borrowed (§6.8.5 permits it).
        let is_symbol =
            |oop: Oop| self.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL);
        // ADR-018 B.9.
        const BORROWED_BINDING: &str = "a variable itself cannot be lent: keep the state in an object of a region and lend that, or take a copy of the variable along (snapshotting:)";
        let mut sequential_named = false;
        for index in 0..self.logical_len(heap, requests) {
            let request = rt_slot(heap, requests, index).unwrap_or(Oop::NULL);
            if is_symbol(request) {
                return Err(BorrowRefusal::InvalidCapture(BORROWED_BINDING));
            }
            if request_class.is_none()
                || heap.class_index_of(request) != request_class
                || heap.len(request) < br::SLOT_COUNT
            {
                return Err(BorrowRefusal::InvalidArgument(
                    "a plan's borrow request must be a BorrowRequest",
                ));
            }
            let mode = field(request, br::MODE);
            let kind = if symbol_named(self, heap, b"exclusive", mode) {
                mt_ledger::LeaseKind::Exclusive
            } else if symbol_named(self, heap, b"readOnly", mode) {
                mt_ledger::LeaseKind::ReadOnly
            } else {
                return Err(BorrowRefusal::InvalidArgument(
                    "a borrow's mode is #exclusive or #readOnly",
                ));
            };
            let delegation = field(request, br::DELEGATION);
            let delegation = if symbol_named(self, heap, b"none", delegation) {
                mt_authority::Delegation::None
            } else if symbol_named(self, heap, b"readOnly", delegation) {
                mt_authority::Delegation::ReadOnly
            } else if symbol_named(self, heap, b"partition", delegation) {
                mt_authority::Delegation::Partition
            } else {
                return Err(BorrowRefusal::InvalidArgument(
                    "a borrow's delegation is #none, #readOnly or #partition",
                ));
            };
            let assigned = field(request, br::ASSIGNMENT);
            let footprint = field(request, br::FOOTPRINT);
            let names_binding = is_symbol(footprint)
                || (self.is_array(heap, footprint)
                    && (0..heap.len(footprint))
                        .any(|i| is_symbol(rt_slot(heap, footprint, i).unwrap_or(Oop::NULL))));
            if names_binding {
                return Err(BorrowRefusal::InvalidCapture(BORROWED_BINDING));
            }
            let grant = |descriptor: Oop, pid: Pid| -> Result<GrantRequest, BorrowRefusal> {
                let resolved = self.footprint_coverage(heap, descriptor).ok_or(
                    BorrowRefusal::InvalidFootprint(
                        "a borrow lends the FootprintDescriptor of a footprint that is registered",
                    ),
                )?;
                Ok(GrantRequest {
                    kind,
                    class,
                    delegation,
                    footprint: resolved.footprint,
                    region: resolved.region,
                    manager: resolved.managed_by(issuer),
                    coverage: resolved.coverage,
                    holder: pid,
                    parent: None,
                })
            };
            if symbol_named(self, heap, b"single", assigned) {
                if kind == mt_ledger::LeaseKind::Exclusive && judged != 1 {
                    return Err(BorrowRefusal::InvalidFootprint(
                        "an exclusive footprint cannot be lent to every one of several children: lend one to each with exclusiveEach:",
                    ));
                }
                // A collection's read-only footprint is one grant its pid block holds (B.7): one
                // request, validated once, stands for every position (ADR-018 G.5, WS-A7: the
                // per-position copies made admission quadratic in the positions, each validated
                // against every earlier one, for the same verdict).
                let lent = if matches!(assignment, BorrowAssignment::Collection(_))
                    && kind == mt_ledger::LeaseKind::ReadOnly
                {
                    judged.min(1)
                } else {
                    judged
                };
                for position in 0..lent {
                    plan.grants
                        .push((grant(footprint, holder(position))?, position, index));
                }
            } else if symbol_named(self, heap, b"each", assigned) {
                if assignment == BorrowAssignment::Fork {
                    return Err(BorrowRefusal::InvalidArgument(
                        "exclusiveEach: lends one footprint per child: use forkAll:under: or a parallel collection",
                    ));
                }
                if !self.is_array(heap, footprint) || heap.len(footprint) != positions as usize {
                    return Err(BorrowRefusal::InvalidArgument(
                        "exclusiveEach: needs exactly one footprint per child or position",
                    ));
                }
                for position in 0..positions {
                    let descriptor =
                        rt_slot(heap, footprint, position as usize).unwrap_or(Oop::NULL);
                    plan.grants
                        .push((grant(descriptor, holder(position))?, position, index));
                }
            } else if symbol_named(self, heap, b"sequential", assigned) {
                if !matches!(assignment, BorrowAssignment::Collection(_)) {
                    return Err(BorrowRefusal::InvalidArgument(
                        "sequential: lends to the invocations of a parallel collection or reduction in input order",
                    ));
                }
                if sequential_named {
                    return Err(BorrowRefusal::InvalidArgument(
                        "a plan lends sequentially at most once",
                    ));
                }
                sequential_named = true;
                plan.sequential = Some((grant(footprint, holder(0))?, index));
            } else {
                return Err(BorrowRefusal::InvalidArgument(
                    "a borrow's assignment is #single, #each or #sequential",
                ));
            }
        }
        // The whole plan at once (§4.16.3): the sequential request is validated with it, as
        // if its first grant were made with the others.
        let mut all: Vec<GrantRequest> = plan.grants.iter().map(|(r, ..)| r.clone()).collect();
        if let Some((request, _)) = &plan.sequential {
            all.push(request.clone());
        }
        let (verdict, ground) = {
            let tables = self.authority.read();
            // Only a transaction's verdict is placed in a view.
            match issuer.family {
                Some(_) => {
                    tables.validate_grants_on(self.authority.stripes(), heap, issuer, &mut all)
                }
                None => (tables.validate_grants(issuer, &mut all), Ground::default()),
            }
        };
        if !all.is_empty() {
            decided(&all, verdict, ground);
        }
        verdict.verdict.map_err(BorrowRefusal::Grant)?;
        if issuer.family.is_none()
            && self.authority.precedence().pauses().holds()
            && let Some(mark) = self.authority.grants_held_back(heap, &all)
        {
            return Err(BorrowRefusal::HeldBack(mark));
        }
        let mut validated = all.into_iter();
        for (request, ..) in plan.grants.iter_mut() {
            *request = validated.next().expect("one validated request per grant");
        }
        if let Some((request, _)) = plan.sequential.as_mut() {
            *request = validated
                .next()
                .expect("the sequential request was validated");
        }
        Ok(plan)
    }

    /// Admits a sequential lending (ADR-018 B.7): its record is filled from the operation's
    /// `reservation` — `Returned`, under its parent lease, in no holder's chain — and the
    /// issuer's caches are flushed, since its access to the footprint stays suspended from here
    /// until the operation ends (it waits in the operation's join meanwhile). Call after the
    /// operation's other leases were accepted from the same reservation.
    pub fn admit_sequential(
        &self,
        issuer: &mut AuthorityContext,
        request: GrantRequest,
        reservation: &mut Reservation<'_>,
    ) -> SequentialLending {
        let lease = self.ledger.accept_lease(
            reservation,
            LeaseInit {
                kind: request.kind,
                class: request.class,
                holder: Holder::Child(mt_core::ChildIdx::new(0, 0)),
                holder_pid: request.holder,
                issuer: match request.parent {
                    Some(parent) => Issuer::Lease(parent),
                    None => Issuer::Owner {
                        pid: Pid(issuer.pid),
                        actor: issuer.actor,
                    },
                },
                footprint: request.footprint.0,
                destination: request.region.map_or(u64::MAX, |r| r.0),
                delegable: true,
                parent: request.parent,
                sequential: true,
            },
        );
        issuer.flush();
        SequentialLending {
            request,
            issuer: issuer.clone(),
            lease,
        }
    }

    /// The grant of a sequential lending to the invocation about to start (ADR-018 B.7,
    /// §4.16.4: each grant has its own acceptance point): after the predecessor's lease
    /// returned, the reused record is granted again under its slot's next generation — so a
    /// predecessor's `BorrowLease` reads as returned — and the grant installed under the tables'
    /// write lock. Only the injected row 1, `(BeforeCompoundAcceptance, Application,
    /// LeaseGrant)`, can refuse it (everything else was secured at admission) — and a grant
    /// asked for while the predecessor's has not returned —: an operation-level failure for the
    /// caller, which cancels the unstarted invocations. The invocation then arrives at
    /// `#leaseGranted` (the caller's, WS-F3). Answers the lease for the invocation's context;
    /// the invocation's settlement returns it (`return_all`), which keeps the record for the
    /// next grant.
    pub fn grant_sequential(
        &self,
        lending: &mut SequentialLending,
        holder: Holder,
        holder_pid: Pid,
    ) -> Result<LeaseIdx, GrantRefusal> {
        let lease = self.regrant_sequential_record(lending, holder, holder_pid)?;
        if let Err(refusal) = self.install_sequential(lending) {
            // Back to returned, kept for the operation's end.
            self.ledger.begin_lease_return(lease);
            self.ledger
                .finish_lease_return(lease, |w| self.sched.wake_all(w));
            return Err(refusal);
        }
        Ok(lease)
    }

    /// The ledger's half of [`grant_sequential`](Self::grant_sequential): the fault hook, then the
    /// reused record granted again to `holder` under its slot's next generation, the lending's
    /// lease and holder updated. A transactional operation's member installs the grant itself at
    /// its start (ADR-020 H.5, I.5; slice WS-A10.2: `Interpreter::begin_sequential_grant`), so its
    /// materialisation stops here: the member's context and its `ChildAuthority` name the lease.
    pub fn regrant_sequential_record(
        &self,
        lending: &mut SequentialLending,
        holder: Holder,
        holder_pid: Pid,
    ) -> Result<LeaseIdx, GrantRefusal> {
        let refused = GrantRefusal {
            category: mt_core::ErrorCategory::ResourceFailure,
            request: 0,
            reason: "the sequential grant could not be made",
            local: None,
        };
        if self
            .ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Application,
                FaultOperation::LeaseGrant,
            )
            .is_err()
        {
            return Err(refused);
        }
        let Some(lease) = self.ledger.regrant_lease(lending.lease, holder, holder_pid) else {
            return Err(refused);
        };
        lending.lease = lease;
        lending.request.holder = holder_pid;
        Ok(lease)
    }

    /// The tables' half of [`grant_sequential`](Self::grant_sequential): the lending's grant
    /// installed under its current lease, validated once more under the write lock — the
    /// acceptance point of this grant (§4.16.4: "the grant to each invocation has its own
    /// acceptance point"). The caller sets a storage's marks in its world stop.
    pub fn install_sequential(&self, lending: &mut SequentialLending) -> Result<(), GrantRefusal> {
        let lease = lending.lease;
        (self.authority.write()).install_regrant(&lending.issuer, &mut lending.request, lease)
    }

    /// The end of the operation (ADR-018 B.7): a grant still live returns (a no-op when its
    /// invocation's settlement returned it), the reused record is freed. Cancellation or failure
    /// of the operation stops further lending; the active lease still returns.
    pub fn end_sequential(&self, lending: SequentialLending) {
        let _ = self.return_lease(lending.lease);
        self.ledger.free_lease(lending.lease);
    }

    /// A `BorrowLease` handle (ADR-018 A.2, B.2) for `lease`, held by `holder`, over `footprint`
    /// (its `FootprintDescriptor`) in `kind`'s mode, recorded as the lease record's handle (a
    /// ledger root). Runtime-protected and holder-bound: a boundary rejects it (§7.5). Allocates
    /// in `process`'s context: `footprint` is read afresh after each allocation from where the
    /// caller keeps it rooted (here, the scratch holder).
    pub fn new_borrow_lease(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
        holder: Pid,
        footprint: Oop,
        kind: mt_ledger::LeaseKind,
    ) -> Result<Oop, VmError> {
        use mt_core::layout::borrow_lease as bl;
        let class = self.require_class(well_known_classes::BORROW_LEASE)?;
        let mark = self.scratch.len();
        self.scratch.push(footprint);
        let mode = self.intern(
            heap,
            process,
            if kind == mt_ledger::LeaseKind::Exclusive {
                b"exclusive"
            } else {
                b"readOnly"
            },
        )?;
        self.scratch.push(mode);
        let state = self.intern(heap, process, b"active")?;
        self.scratch.push(state);
        let handle = self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, bl::SLOT_COUNT).with_tag(Tag::RUNTIME),
        )?;
        let (footprint, mode, state) = (
            self.scratch[mark],
            self.scratch[mark + 1],
            self.scratch[mark + 2],
        );
        self.scratch.truncate(mark);
        let packed = lease
            .pack()
            .ok_or(VmError::Layout("a lease index too large to pack"))?;
        rt_set_slot(heap, handle, bl::LEASE, small(packed))?;
        rt_set_slot(heap, handle, bl::HOLDER, small(holder.as_small()))?;
        rt_set_slot(heap, handle, bl::FOOTPRINT, footprint)?;
        rt_set_slot(heap, handle, bl::MODE, mode)?;
        rt_set_slot(heap, handle, bl::STATE, state)?;
        self.ledger.set_lease_handle(lease, handle);
        Ok(handle)
    }
}

// --- Leases, footprints and grants of structured execution (ADR-018 B, C, K; slice M4.0) ---
//
// Registered by `mt_facilities::structured` (ADR-018 J) and failing into their method bodies
// until WS-A6 (borrows, returns, whole-region and shared-storage footprints, grants) and WS-A8
// (allocation leases, temporary footprints) fill them; the corpus already sends them.

/// The slots of a lease handle: `(LEASE, HOLDER, STATE)` of a `BorrowLease` or an
/// `AllocationLease` (ADR-018 A.2), and whether it is the latter; `None` for anything else.
fn lease_handle_slots(
    interp: &Interpreter,
    heap: &Heap,
    handle: Oop,
) -> Option<(usize, usize, usize, bool)> {
    use mt_core::layout::{allocation_lease as al, borrow_lease as bl};
    // Slice WS-K34: the runtime's own handle (runtime-protected, as every constructor allocates
    // it), never a `basicNew` look-alike whose HOLDER names the caller and whose LEASE names
    // another's lease, which `leaseReturn` returned.
    if !handle.is_reference() || heap.tag(handle) != Tag::RUNTIME {
        return None;
    }
    if interp.is_instance_of_well_known(heap, handle, well_known_classes::BORROW_LEASE)
        && heap.len(handle) >= bl::SLOT_COUNT
    {
        return Some((bl::LEASE, bl::HOLDER, bl::STATE, false));
    }
    if interp.is_instance_of_well_known(heap, handle, well_known_classes::ALLOCATION_LEASE)
        && heap.len(handle) >= al::SLOT_COUNT
    {
        return Some((al::LEASE, al::HOLDER, al::STATE, true));
    }
    None
}

/// Signals `OwnershipError` unless the running process is the handle's holder (§7.5: a lease
/// is usable only by its designated execution).
fn holder_or_signal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    handle: Oop,
    holder_slot: usize,
) -> Result<Option<PrimResult>, VmError> {
    if rt_int(heap, handle, holder_slot)? == Pid(process.pid).as_small() {
        return Ok(None);
    }
    process.stack.truncate(call.base - 1);
    Ok(Some(PrimResult::Control(interp.signal_well_known(
        heap,
        process,
        well_known_classes::OWNERSHIP_ERROR,
        "a lease is usable only by its holder",
        FaultCompletion::PushValue,
    ))))
}

/// Why the running process may not return its explicit allocation lease `lease` now: it is running
/// on it (§4.21.9; ADR-018 B.6 as amended). `None` when the lease is not **in use**, which it is
/// while the process has
/// - an `allocateDuring:` body of the lease, from its entry until its binding is restored, whatever
///   an inner binding selects meanwhile. `AuthorityContext::alloc_stack` holds the innermost
///   selection alone — `select:during:` keeps the outer ones in its activations —, so the
///   activations of `AllocationDomain class >> select:during:` are what is asked;
/// - an activation of a block in the lease's fresh storage;
/// - an active signal of an exception in it: its handler searched for or running, or its default
///   action running (`Marker::DefaultAction`).
///
/// The process's own blocks lie in its default domain (C.2), so the last two arise for a settled
/// descendant's, whose storage consolidated into the lease (§4.22.6). One walk of the frames at an
/// explicit return of an allocation lease and nowhere else; it changes nothing.
fn allocation_lease_in_use(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    lease: LeaseIdx,
) -> Result<Option<&'static str>, VmError> {
    const SELECTED: &str =
        "the allocation lease is selected: an allocateDuring: of it has not ended";
    const EVALUATING: &str = "the process evaluates a block in the lease's fresh storage";
    const SIGNALLING: &str =
        "the process signals or handles an exception in the lease's fresh storage";
    let selected = process.authority.alloc_stack.last();
    if selected.is_some_and(|s| s.lease == Some(lease)) {
        return Ok(Some(SELECTED));
    }
    let domain = interp.global_class_object(heap, global_names::ALLOCATION_DOMAIN);
    let in_fresh_storage = |object: Oop| {
        object.is_reference()
            && interp
                .authority
                .read()
                .live_fresh_lease(SubdivisionId(heap.tag(object).0))
                == Some(lease)
    };
    for (index, frame) in process.frames.iter().enumerate() {
        match frame.kind {
            FrameKind::Block if in_fresh_storage(frame.closure) => return Ok(Some(EVALUATING)),
            FrameKind::Native(
                NativeKind::HandlerSearch { exception, .. }
                | NativeKind::HandlerRun { exception, .. },
            ) if in_fresh_storage(exception) => return Ok(Some(SIGNALLING)),
            FrameKind::Method
                if matches!(frame.marker, Marker::DefaultAction { .. })
                    && in_fresh_storage(frame.receiver) =>
            {
                return Ok(Some(SIGNALLING));
            }
            FrameKind::Method if domain == Some(frame.receiver) => {
                let selector = rt_slot(heap, frame.code, mt_bytecode::layout::method::SELECTOR)?;
                if crate::runtime::symbol_is(heap, selector, b"select:during:") {
                    let selected = interp.read_temp(heap, process, index, 0)?;
                    let handle = interp.allocation_lease_of(heap, selected);
                    if handle.is_some_and(|handle| handle.lease == Some(lease)) {
                        return Ok(Some(SELECTED));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// `BorrowLease >> return`, `AllocationLease >> return` (`leaseReturn`, ADR-018 B.6; §4.16.1):
/// the holder's explicit return. The holder only (`OwnershipError`); a returned lease answers at
/// once (a second return is a no-op). A default allocation lease is never returned explicitly, and
/// an explicit one not while its holder runs on it (`allocation_lease_in_use`): both signal
/// `OwnershipError` before effect (§4.21.9). The return waits — a managed wait on
/// `WaitReason::Lease` with the cancellation mask raised, so that cancellation cannot abandon
/// it — while a lease issued beneath it lives; then the grant goes, the record is freed, the
/// handle reads as returned and the holder's caches are flushed. `#leaseReturnBeforeAcceptance`
/// before, `#leaseReturned` after (either may hold; a hold after the return re-executes into the
/// no-op). Answers the receiver. Inside a transaction the effect gate refuses every return before
/// this function runs, a returned lease's too (§4.16.1; `TxClass::Forbidden`).
pub fn lease_return(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // Resuming the masked wait of an earlier attempt.
    if let Some(WaitReason::Lease(_)) = process.last_wait {
        process.last_wait = None;
        process.cancel.mask_depth = process.cancel.mask_depth.saturating_sub(1);
    }
    let handle = call.receiver(process);
    let Some((lease_slot, holder_slot, state_slot, allocation)) =
        lease_handle_slots(interp, heap, handle)
    else {
        return Ok(PrimResult::Fail);
    };
    if let Some(out) = holder_or_signal(interp, heap, process, call, handle, holder_slot)? {
        return Ok(out);
    }
    if allocation && is_default_handle(heap, handle) {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            "a default allocation lease returns when its child settles, never explicitly",
        );
    }
    let Some(lease) = rt_slot(heap, handle, lease_slot)?
        .small_integer_value()
        .and_then(LeaseIdx::unpack)
    else {
        return Ok(PrimResult::Return(handle));
    };
    if allocation && let Some(reason) = allocation_lease_in_use(interp, heap, process, lease)? {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            reason,
        );
    }
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "leaseReturnBeforeAcceptance", true)
    {
        return out;
    }
    match interp.return_lease(lease) {
        LeaseReturn::Wait(_) => {
            if interp.ledger.push_lease_waiter(lease, Pid(process.pid)) {
                process.cancel.mask_depth += 1;
                return Ok(PrimResult::Park(WaitReason::Lease(lease)));
            }
            // The sub-leases returned meanwhile: try again at once.
            return lease_return(interp, heap, process, call);
        }
        LeaseReturn::Returned | LeaseReturn::AlreadyReturned => {}
    }
    // An allocation lease's index stays: it admits nothing, and `in_returned_lease` tells by it
    // that the process gave the storage back (§4.21.9; the evaluation of a settled descendant's
    // block, `Interpreter::admit_foreign`).
    if !allocation {
        process.authority.leases.retain(|&l| l != lease);
    }
    process.authority.flush();
    let returned = interp.intern(heap, process, b"returned")?;
    let handle = call.receiver(process);
    rt_set_slot(heap, handle, lease_slot, interp.nil)?;
    rt_set_slot(heap, handle, state_slot, returned)?;
    if let Some(out) = interp.runtime_checkpoint(heap, process, call, "leaseReturned", true) {
        return out;
    }
    Ok(PrimResult::Return(call.receiver(process)))
}

/// Whether the running code is a write-once rule outside a transaction whose process held its
/// leases before the evaluation (§4.9.5): it may do with them what a transaction may. A
/// structured child that is part of the evaluation holds leases of the evaluation instead, as a
/// member of a transaction's family does, and uses them as outside.
fn holds_outer_lease_in_rule(process: &Process) -> bool {
    !process.rules.iter().any(|&(_, restricts)| restricts) && process.rule_restricts()
}

/// `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`
/// inside an attempt (`leaseTemporaryFootprints`; ADR-020 H.5, O; §4.23.8: "available only as
/// part of transaction-compatible collection authority setup"; D35, question 8; slice WS-A10.2):
/// over an allocation lease of the current transaction — a member's explicit transaction-local
/// lease or its default allocation lease, whose fresh storage it lends to its nested members —
/// the ordinary function, the footprints attempt-local bookkeeping (`Attempt::temporaries`),
/// invalidated at their lease's return and at the discard of the attempt or layer that
/// established them (F-34.3-135); over an ordinary lease, held from outside the transaction, the
/// holder meets `TransactionEffectError` before effect. Another process's lease is the ordinary
/// function's `OwnershipError`. Without an attempt record the ordinary function.
pub fn lease_temporary_footprints_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(handle) = interp.allocation_lease_of(heap, call.receiver(process)) else {
        return Ok(PrimResult::Fail);
    };
    let in_attempt = process.attempt.is_some() || holds_outer_lease_in_rule(process);
    if !in_attempt || handle.holder.0 != process.pid {
        return crate::allocation::temporary_footprints(interp, heap, process, call, handle);
    }
    let current = match process.authority.family {
        Some(age) => {
            let class = GrantClass::TransactionLocal(age);
            match (handle.default, handle.lease) {
                (true, _) => interp
                    .authority
                    .read()
                    .default_lease(Pid(process.pid))
                    .is_some_and(|record| record.class == class),
                (false, Some(lease)) => interp
                    .ledger
                    .lease(lease)
                    .is_some_and(|info| info.class == class),
                // A returned lease: the ordinary function's `OwnershipError`.
                (false, None) => true,
            }
        }
        None => false,
    };
    if !current {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            // ADR-020 H.5.
            "temporary footprints over an allocation lease held from outside the transaction, inside a transaction or the initialization rule of a write-once binding: available only over the transaction's own leases, as part of a transaction-compatible collection's authority setup",
        );
    }
    crate::allocation::temporary_footprints(interp, heap, process, call, handle)
}

/// `BorrowLease >> isReturned`, `footprint`; `AllocationLease >> isReturned` (`leaseState`,
/// ADR-018 B.2): the holder only (`OwnershipError`). A lease reads as returned once its handle
/// says so or its record is gone (a stale index: an earlier sequential grant, B.7). The
/// allocation lease's `destination` and `isDelegable` are WS-A8's (A9.3,
/// `crate::allocation::lease_state`).
pub fn lease_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    use mt_core::layout::borrow_lease as bl;
    let handle = call.receiver(process);
    let Some((lease_slot, holder_slot, _, allocation)) = lease_handle_slots(interp, heap, handle)
    else {
        return Ok(PrimResult::Fail);
    };
    if let Some(out) = holder_or_signal(interp, heap, process, call, handle, holder_slot)? {
        return Ok(out);
    }
    let selector = call.selector(interp);
    let default = allocation && is_default_handle(heap, handle);
    if crate::runtime::symbol_is(heap, selector, b"isDefault") && allocation {
        return Ok(PrimResult::Return(interp.boolean(default)));
    }
    if default && crate::runtime::symbol_is(heap, selector, b"isReturned") {
        // Only its holder asks, and it returns at its holder's settlement (A9.4).
        return Ok(PrimResult::Return(interp.false_object));
    }
    if crate::runtime::symbol_is(heap, selector, b"isReturned") {
        let returned = rt_slot(heap, handle, lease_slot)?
            .small_integer_value()
            .and_then(LeaseIdx::unpack)
            .is_none_or(|lease| {
                interp
                    .ledger
                    .lease(lease)
                    .is_none_or(|info| info.state == mt_ledger::LeaseState::Returned)
            });
        return Ok(PrimResult::Return(interp.boolean(returned)));
    }
    if !allocation && crate::runtime::symbol_is(heap, selector, b"footprint") {
        return Ok(PrimResult::Return(rt_slot(heap, handle, bl::FOOTPRINT)?));
    }
    // `destination` and `isDelegable` (A9.3; WS-A8).
    if allocation && let Some(lease) = interp.allocation_lease_of(heap, handle) {
        return crate::allocation::lease_state(interp, heap, process, call, lease);
    }
    Ok(PrimResult::Fail)
}

/// `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`
/// (`leaseTemporaryFootprints`, ADR-018 C.7): WS-A8's `crate::allocation::temporary_footprints`.
pub fn lease_temporary_footprints(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match interp.allocation_lease_of(heap, call.receiver(process)) {
        Some(handle) => {
            crate::allocation::temporary_footprints(interp, heap, process, call, handle)
        }
        None => Ok(PrimResult::Fail),
    }
}

/// `FootprintDescriptor >> release` (`footprintRelease`, ADR-018 C.7): WS-A8's
/// `crate::allocation::footprint_release`.
pub fn footprint_release(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    crate::allocation::footprint_release(interp, heap, process, call)
}

/// `RegionControl >> wholeRegionFootprint` (`regionWholeFootprint`, ADR-018 B.3; §4.13.4
/// whole-region grants): a fresh read-only `FootprintDescriptor` of kind `#region` covering the
/// region's root subdivision and everything beneath it, for the owner only (`OwnershipError`).
/// It grants nothing (§4.11.2); it is not a registration. Every descriptor of a region names the one
/// record of its whole.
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
            covered: Oop::NULL,
            first: None,
            length: None,
            parts: Oop::NULL,
            id,
        },
    )?;
    Ok(PrimResult::Return(descriptor))
}

// ---------------------------------------------------------------------------------------------
// The management of a shared storage (§4.14.1, §4.14.4)
// ---------------------------------------------------------------------------------------------

/// What a `SharedStorageControl` stands for ([`Interpreter::storage_control`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageControl {
    /// The storage object, which no program sees.
    pub storage: Oop,
    /// The process or the actor that manages the storage (§4.14.4).
    pub manager: Domain,
}

impl StorageControl {
    /// Whether the execution of `ctx` manages the storage: the process that made it, or any turn of
    /// the actor in whose turn it was made (§4.14.4: "The creating process or actor domain owns the
    /// management capability").
    pub fn managed_by(&self, ctx: &AuthorityContext) -> bool {
        Principal::of(ctx).holds(self.manager)
    }
}

impl Interpreter {
    /// What `control` stands for: the runtime's own control (runtime-protected), never a look-alike
    /// whose slots would name any object as a shared storage. `None` for anything else.
    pub fn storage_control(&self, heap: &Heap, control: Oop) -> Option<StorageControl> {
        use mt_core::layout::shared_storage_control as sc;
        if !self.is_instance_of_well_known(
            heap,
            control,
            well_known_classes::SHARED_STORAGE_CONTROL,
        ) || heap.len(control) < sc::SLOT_COUNT
            || heap.tag(control) != Tag::RUNTIME
        {
            return None;
        }
        Some(StorageControl {
            storage: rt_slot(heap, control, sc::STORAGE).ok()?,
            manager: Domain::from_manager_payload(rt_int(heap, control, sc::PRINCIPAL).ok()?)?,
        })
    }
}

/// The receiver's [`StorageControl`] for its manager, or the answer to anyone else: `OwnershipError`
/// with `refusal`, and a failure for a receiver the runtime did not make.
fn managed_storage(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    refusal: &str,
) -> Result<StorageControl, PrimResult> {
    let Some(control) = interp.storage_control(heap, call.receiver(process)) else {
        return Err(PrimResult::Fail);
    };
    if control.managed_by(&process.authority) {
        return Ok(control);
    }
    process.stack.truncate(call.base - 1);
    Err(PrimResult::Control(interp.signal_well_known(
        heap,
        process,
        well_known_classes::OWNERSHIP_ERROR,
        refusal,
        FaultCompletion::PushValue,
    )))
}

/// Why the registrations of a shared storage are refused to whoever does not manage it.
const NOT_THE_MANAGER: &str =
    "only the manager of a shared storage registers and unregisters its ranges";

/// `SharedStorageControl >> footprint` (`sharedStorageFootprint`, ADR-018 B.5): a fresh
/// read-only `FootprintDescriptor` of kind `#sharedStorage` covering every cell, for the
/// storage's manager only (`OwnershipError`). Its `region` is nil. It grants nothing (§4.11.2);
/// `target` answers a reference to the storage to whoever may have one (`footprint_target`).
///
/// A storage has one such footprint, as a region has, which stands for it however often it is asked for
/// (`whole_storage_id`).
pub fn shared_storage_footprint(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let refusal = "only the manager of a shared storage may lend it";
    let StorageControl {
        storage, manager, ..
    } = match managed_storage(interp, heap, process, call, refusal) {
        Ok(control) => control,
        Err(out) => return Ok(out),
    };
    let (id, storage) = whole_storage_id(interp, heap, process, storage, manager)?;
    let descriptor = new_descriptor(
        interp,
        heap,
        process,
        Spec {
            kind: b"sharedStorage",
            control: Oop::NULL,
            covered: storage,
            first: None,
            length: None,
            parts: Oop::NULL,
            id,
        },
    )?;
    let descriptor = record_storage_descriptor(interp, heap, process, descriptor, manager)?;
    Ok(PrimResult::Return(descriptor))
}

/// The footprint of the whole of `storage`, which `manager` manages, and the storage's current oop: a GC
/// point. The one that the tables keep, once it has been asked for; else a new one, which they keep from
/// then on.
///
/// They keep it by the identity hash, which two storages may share. So the session knows the storage
/// itself for which one is kept, weakly (`World::whole_storages`). While that one lives, a second
/// storage of the same manager with its hash gets a new number at each question, and no two storages
/// ever have the same. Once it has died, a collection forgets it, and the next such storage takes its
/// place in the tables. One manager asks at a time: a process, or an actor in its turn. A storage without
/// a cell gets a new one each time too: nothing it is lent for overlaps, but one footprint named twice
/// would be refused (§4.13.4, §4.16.3).
fn whole_storage_id(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    storage: Oop,
    manager: Domain,
) -> Result<(FootprintId, Oop), VmError> {
    use mt_core::layout::shared_storage_object as so;
    let hash = heap.ident_hash(storage);
    if interp.world.whole_storages.contains(heap, storage)
        && let Some(id) = interp.authority.read().whole_storage(hash, manager)
    {
        return Ok((id, storage));
    }
    let id = interp.authority.shared_storage_footprint(hash, manager);
    let managed_alike = |other| heap.slot(other, so::MANAGER) == heap.slot(storage, so::MANAGER);
    let twin = (interp.world.whole_storages).has_twin(heap, storage, managed_alike);
    if twin || cells::cell_count(heap, storage) == Some(0) {
        return Ok((id, storage));
    }
    let storage = interp.record_weakly(
        heap,
        process,
        storage,
        |interp, storage| (interp.world.whole_storages).insert(&interp.shared_heap, storage),
        |interp, table| (interp.world.whole_storages).replace(&interp.shared_heap, table),
    )?;
    (interp.authority.write()).keep_whole_storage(hash, manager, id);
    Ok((id, storage))
}

/// Records the descriptor of a shared storage's footprint, whole or a range, for the end of `manager`, the
/// storage's (`World::storage_descriptors`), and answers its current oop: a GC point.
fn record_storage_descriptor(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    descriptor: Oop,
    manager: Domain,
) -> Result<Oop, VmError> {
    interp.record_weakly(
        heap,
        process,
        descriptor,
        |interp, descriptor| {
            (interp.world.storage_descriptors).insert(&interp.shared_heap, descriptor, manager)
        },
        |interp, table| (interp.world.storage_descriptors).replace(&interp.shared_heap, table),
    )
}

/// `SharedStorageControl >> registerRangeFrom:length:` (`sharedStorageRegisterRange`; §4.14.1 under
/// the rules of §4.13.3): a batch of one (`register_storage_ranges`); answers its descriptor.
pub fn shared_storage_register_range(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = match managed_storage(interp, heap, process, call, NOT_THE_MANAGER) {
        Ok(control) => control,
        Err(out) => return Ok(out),
    };
    let (Some(first), Some(len)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    match register_storage_ranges(interp, heap, process, call, control, &[(first, len)])? {
        Ok(descriptors) => Ok(PrimResult::Return(rt_slot(heap, descriptors, 0)?)),
        Err(out) => Ok(out),
    }
}

/// `SharedStorageControl >> registerDisjointRanges:` (`sharedStorageRegisterDisjointRanges`;
/// §4.14.1, §4.13.3): every `{first. count}` specification is validated, then all are registered in
/// one step or none; answers their descriptors in the order of the specifications.
///
/// The argument and each specification are read once, with the caller's authority
/// (`argument_elements`): whoever may write them meanwhile, a child to whom one is lent or another
/// process in a shared region, changes nothing of what was validated.
pub fn shared_storage_register_disjoint_ranges(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = match managed_storage(interp, heap, process, call, NOT_THE_MANAGER) {
        Ok(control) => control,
        Err(out) => return Ok(out),
    };
    let specs = call.arg(process, 0);
    let specs = match argument_elements(interp, heap, process, call, specs, None) {
        Ok(specs) => specs,
        Err(out) => return Ok(out),
    };
    let mut ranges = Vec::with_capacity(specs.len());
    for spec in specs {
        let pair = match argument_elements(interp, heap, process, call, spec, Some(2)) {
            Ok(pair) => pair,
            Err(out) => return Ok(out),
        };
        let (Some(first), Some(len)) =
            (pair[0].small_integer_value(), pair[1].small_integer_value())
        else {
            return Ok(PrimResult::Fail);
        };
        ranges.push((first, len));
    }
    match register_storage_ranges(interp, heap, process, call, control, &ranges)? {
        Ok(descriptors) => Ok(PrimResult::Return(descriptors)),
        Err(out) => Ok(out),
    }
}

/// Registers `ranges`, each `(first, length)` with `first` from 1, of the storage that the receiver
/// controls, all of them or none (§4.13.3): an Array of their descriptors in this order, or the
/// refusal before any effect. The reasons in their order: a range outside the storage
/// (`InvalidFootprint`); a live borrow of one of the slots (`BorrowConflict`, or the wait for a
/// transaction-local one, §4.16.6), before an overlap, as what is lent is registered itself; an
/// overlap with a registration or within the batch (`InvalidFootprint`); no room for the records
/// (`ResourceExhausted`). An empty range has no slot, so that only the first concerns it (§4.13.4).
///
/// Everything is allocated before the registration, which makes no object and cannot fail: the
/// descriptors, the answer, and the room in the control's list. In between nobody else changes the
/// verdicts: only the manager registers and lends, and it is here.
fn register_storage_ranges(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    control: StorageControl,
    ranges: &[(i64, i64)],
) -> Result<Result<Oop, PrimResult>, VmError> {
    use mt_core::layout::shared_storage_object as so;
    let StorageControl {
        storage, manager, ..
    } = control;
    // The tables count cells in 32 bits, and the last number is the length of a whole storage.
    let size = rt_int(heap, storage, so::SIZE)?.min(i64::from(u32::MAX - 1));
    let inside = |&(first, len): &(i64, i64)| first >= 1 && len >= 0 && first - 1 + len <= size;
    if !ranges.iter().all(inside) {
        return Ok(Err(PrimResult::Fail));
    }
    let cells: Vec<(u32, u32)> = ranges
        .iter()
        .map(|&(first, len)| ((first - 1) as u32, len as u32))
        .collect();
    let hash = heap.ident_hash(storage);
    let lent = {
        let tables = interp.authority.read();
        (cells.iter())
            .map(|&range| tables.cells_lent_by((storage, hash), range, &process.authority))
            .max_by_key(|lent| match lent {
                mt_authority::Lent::No => 0,
                mt_authority::Lent::Family(_) => 1,
                mt_authority::Lent::Local(_) => 2,
                mt_authority::Lent::Ordinary => 3,
            })
    };
    if let Some(lent) = lent
        && let Some(out) =
            lent_registration_conflict(interp, heap, process, call, lent, RANGE_IS_LENT)
    {
        return Ok(Err(out));
    }
    let class = interp
        .global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
        .ok_or(VmError::MissingClass("FootprintDescriptor"))?;
    let receiver = call.receiver(process);
    let overlaps = {
        let mut sorted: Vec<(u32, u32)> = cells.iter().copied().filter(|&(_, l)| l > 0).collect();
        sorted.sort_unstable();
        let tables = interp.authority.read();
        // The list has this storage's registrations alone; another storage may have the same hash.
        let mut same = |id| registration_with_id(heap, receiver, id, class).is_some();
        sorted.windows(2).any(|w| w[0].0 + w[0].1 > w[1].0)
            || (cells.iter()).any(|&range| {
                tables
                    .storage_range_conflict(hash, range, &mut same)
                    .is_some()
            })
    };
    if overlaps {
        return Ok(Err(PrimResult::Fail));
    }
    let admitted = interp.ledger.check(
        InjectionPoint::BeforeCompoundAcceptance,
        AllocationClass::Admission,
        FaultOperation::RangeRegister,
    );
    if admitted.is_err() {
        let signal = interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the records of the ranges could not be allocated",
        );
        return signal.map(Err);
    }
    let mark = interp.scratch.len();
    let made = make_storage_ranges(interp, heap, process, call, control, ranges);
    if let Err(e) = made {
        interp.scratch.truncate(mark);
        return Err(e);
    }
    // The acceptance point (§4.13.3): the ids, their descriptors and the control's list in one
    // step, which no collection and no other operation of the manager interrupts.
    let first = (interp.authority.write()).register_storage_ranges(hash, manager, &cells);
    let results = interp.scratch[mark];
    let control = call.receiver(process);
    let list = rt_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS)?;
    let count = rt_int(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT)? as usize;
    for i in 0..ranges.len() {
        let descriptor = interp.scratch[mark + 1 + i];
        let id = small(first.0 as i64 + i as i64);
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_FOOTPRINT_ID, id)?;
        heap.set_tag(descriptor, Tag::VALUE);
        rt_set_slot(heap, results, i, descriptor)?;
        rt_set_slot(heap, list, count + i, descriptor)?;
    }
    let registered = small((count + ranges.len()) as i64);
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT, registered)?;
    interp.scratch.truncate(mark);
    Ok(Ok(results))
}

/// The allocations of [`register_storage_ranges`], left on the scratch holder: the answer's Array,
/// then a descriptor for each range, complete but for its id and still the runtime's. The
/// control's list has room for them afterwards ([`make_registration_room`]).
fn make_storage_ranges(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    control: StorageControl,
    ranges: &[(i64, i64)],
) -> Result<(), VmError> {
    let class = interp
        .global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
        .ok_or(VmError::MissingClass("FootprintDescriptor"))?;
    let base = interp.scratch.len();
    interp.scratch.push(control.storage);
    let kind = interp.intern(heap, process, b"range")?;
    interp.scratch.push(kind);
    // A runtime-made result of the registration protocol, in the home region whatever is selected
    // (ADR-018 C.2), as a region's.
    let results = interp.new_runtime_array(heap, process, ranges.len())?;
    interp.scratch.push(results);
    for &(first, len) in ranges {
        let request =
            AllocRequest::pointers(class, fd::PLACEHOLDER_SLOT_COUNT).with_tag(Tag::RUNTIME);
        let descriptor = interp.alloc(heap, process, request)?;
        let (storage, kind, nil) = (interp.scratch[base], interp.scratch[base + 1], interp.nil);
        for (slot, value) in [
            (fd::PLACEHOLDER_KIND, kind),
            // No region and no target: the storage is no program's to see.
            (fd::PLACEHOLDER_REGION, nil),
            (fd::PLACEHOLDER_TARGET, nil),
            (fd::PLACEHOLDER_FIRST, small(first)),
            (fd::PLACEHOLDER_LENGTH, small(len)),
            (fd::PLACEHOLDER_PARTS, nil),
            (fd::PLACEHOLDER_FOOTPRINT_ID, nil),
            (fd::PLACEHOLDER_LEASE, nil),
            (fd::PLACEHOLDER_COVERED, storage),
        ] {
            rt_set_slot(heap, descriptor, slot, value)?;
        }
        let descriptor =
            record_storage_descriptor(interp, heap, process, descriptor, control.manager)?;
        interp.scratch.push(descriptor);
    }
    interp.scratch.drain(base..base + 2);
    make_registration_room(interp, heap, process, call, ranges.len())
}

/// `SharedStorageControl >> unregister:` (`sharedStorageUnregister`; §4.14.1, §4.13.5): the manager's
/// alone; the footprint has to be a valid registration of this storage (`InvalidFootprint`). Nothing
/// else ends one.
pub fn shared_storage_unregister(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = match managed_storage(interp, heap, process, call, NOT_THE_MANAGER) {
        Ok(control) => control,
        Err(out) => return Ok(out),
    };
    let descriptor = call.arg(process, 0);
    let Some(id) = footprint_of(interp, heap, descriptor) else {
        return Ok(PrimResult::Fail);
    };
    let registered = matches!(
        interp.authority.footprint(id).map(|record| record.kind),
        Some(FootprintKind::StorageRange { .. })
    );
    if !registered || covered(heap, descriptor) != Some(control.storage) {
        return Ok(PrimResult::Fail);
    }
    unregister_footprint(interp, heap, process, call, descriptor, id)
}

/// `SharedStorageControl >> registeredFootprints` (`sharedStorageRegisteredFootprints`): the valid
/// registrations of the storage's ranges in the order they were made, for its manager (the body
/// signals `OwnershipError` for anyone else).
pub fn shared_storage_registered_footprints(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match interp.storage_control(heap, call.receiver(process)) {
        Some(control) if control.managed_by(&process.authority) => {
            answer_registrations(interp, heap, process, call)
        }
        _ => Ok(PrimResult::Fail),
    }
}

/// A read-only Array (tag 1) of `values` (immediates and Symbols), allocated in the process's
/// domain: the records of the diagnostics below.
pub(crate) fn read_only_record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    values: &[Oop],
) -> Result<Oop, VmError> {
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(values);
    let record = interp.new_array(heap, process, values.len())?;
    for i in 0..values.len() {
        rt_set_slot(heap, record, i, interp.scratch[mark + i])?;
    }
    interp.scratch.truncate(mark);
    heap.set_tag(record, Tag::VALUE);
    Ok(record)
}

/// The Symbol naming what a grant covers.
fn coverage_name(interp: &Interpreter, coverage: Option<&Coverage>) -> &'static [u8] {
    let _ = interp;
    match coverage {
        Some(Coverage::Subtree(_)) => b"subtree",
        Some(Coverage::Range { .. }) => b"range",
        Some(Coverage::Union(_)) => b"union",
        Some(Coverage::Fresh(_)) => b"fresh",
        Some(Coverage::SharedCells { cells, .. }) if !cells.whole => b"range",
        Some(Coverage::SharedCells { .. }) => b"sharedStorage",
        None => b"none",
    }
}

/// `RuntimeDiagnostics class >> leases` (`leasesSnapshot`, ADR-018 K; §31, §4.16.7: diagnostics,
/// not ordinary inspection): an Array of read-only records `{ kind. class. state. holderPid.
/// depth. coverage. transaction. regionKind. regionId }`, one per live lease in slot order — `kind` `#exclusive`,
/// `#readOnly` or `#allocation`; `class` `#ordinary` or `#transactionLocal` (ADR-020 I.8; slice
/// WS-A10.2: a grant of a plan admitted inside a transaction, or the grant API's); `state`
/// `#active`, `#returning` or `#returned` (a sequential lending's record between grants); `depth`
/// the lease's distance from the root of its lease tree; `coverage` `#subtree`, `#range` (of an
/// object or of a shared storage's slots), `#union`, `#fresh`, `#sharedStorage`, or `#none` without
/// a live grant; `transaction` the age of a transaction-local lease's transaction — the id of its
/// outermost attempt's first attempt (ADR-020 A.1) —, `nil` for an ordinary one; `regionKind` and
/// `regionId` (ADR-021 D.7, slice A11.1) the lease's region — the footprint's for a borrow, the
/// destination's for an allocation lease — as its domain's kind (`#process`, `#actor`, `#shared`,
/// `#image` for region 0, `#escrow`, `#discarded`, `#runtime`, or `#retired` when the region is
/// gone) and its diagnostic id, the number `RegionDescriptor >> regionId` answers and
/// `lifecycle.regions` shows as `id`, both `nil` for a borrow of shared storage, which has no
/// region. Counts, pids and ids only, never contents, addresses or another process's storage.
pub fn leases_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let leases = interp.ledger.live_leases();
    let mut rows: Vec<[Vec<u8>; 4]> = Vec::with_capacity(leases.len());
    let mut numbers: Vec<(i64, i64)> = Vec::with_capacity(leases.len());
    // ADR-021 D.7: the lease's region as its diagnostic id (`RegionDescriptor >> regionId`, what
    // `lifecycle.regions` shows as `id`) and its kind; `None` for a lease over shared storage,
    // which has no region.
    let mut regions: Vec<Option<i64>> = Vec::with_capacity(leases.len());
    // ADR-020 I.8: a transaction-local lease's class and transaction.
    let classes: Vec<Option<i64>> = leases
        .iter()
        .map(|(_, info)| match info.class {
            GrantClass::Ordinary => None,
            GrantClass::TransactionLocal(age) => Some(age.0 as i64),
        })
        .collect();
    {
        let tables = interp.authority.read();
        for (idx, info) in &leases {
            let kind: &[u8] = match info.kind {
                mt_ledger::LeaseKind::Exclusive => b"exclusive",
                mt_ledger::LeaseKind::ReadOnly => b"readOnly",
                mt_ledger::LeaseKind::Allocation => b"allocation",
            };
            let state: &[u8] = match info.state {
                mt_ledger::LeaseState::Active => b"active",
                mt_ledger::LeaseState::Returning => b"returning",
                mt_ledger::LeaseState::Returned | mt_ledger::LeaseState::Reserved => b"returned",
            };
            let coverage = coverage_name(interp, tables.grant(*idx).map(|g| &g.coverage));
            let (region_kind, region_id): (&[u8], Option<i64>) = if info.destination == u64::MAX {
                (b"", None)
            } else {
                let region = RegionId(info.destination);
                let kind: &[u8] = if region == RegionId(0) {
                    b"image"
                } else {
                    match tables.region(region).map(|r| r.domain) {
                        Some(mt_authority::Domain::Process(_)) => b"process",
                        Some(mt_authority::Domain::Actor(_)) => b"actor",
                        Some(mt_authority::Domain::Shared) => b"shared",
                        Some(mt_authority::Domain::Escrow) => b"escrow",
                        Some(mt_authority::Domain::Discarded) => b"discarded",
                        Some(mt_authority::Domain::Runtime) => b"runtime",
                        None => b"retired",
                    }
                };
                (kind, Some(info.destination as i64))
            };
            rows.push([
                kind.to_vec(),
                state.to_vec(),
                coverage.to_vec(),
                region_kind.to_vec(),
            ]);
            regions.push(region_id);
        }
    }
    // One lock at a time: the depths under the ledger's lock, after the tables' is released.
    for (idx, info) in &leases {
        let depth = interp.ledger.lease_depth(*idx).unwrap_or(0);
        numbers.push((info.holder_pid.as_small(), i64::from(depth)));
    }
    let outer = interp.new_array(heap, process, rows.len())?;
    let mark = interp.scratch.len();
    interp.scratch.push(outer);
    for (i, (((names, (holder, depth)), transaction), region_id)) in rows
        .iter()
        .zip(numbers)
        .zip(classes)
        .zip(regions)
        .enumerate()
    {
        let kind = interp.intern(heap, process, &names[0])?;
        interp.scratch.push(kind);
        let class: &[u8] = if transaction.is_some() {
            b"transactionLocal"
        } else {
            b"ordinary"
        };
        let class = interp.intern(heap, process, class)?;
        interp.scratch.push(class);
        let state = interp.intern(heap, process, &names[1])?;
        interp.scratch.push(state);
        let coverage = interp.intern(heap, process, &names[2])?;
        interp.scratch.push(coverage);
        let region_kind = if names[3].is_empty() {
            interp.nil
        } else {
            interp.intern(heap, process, &names[3])?
        };
        let values = [
            interp.scratch[mark + 1],
            interp.scratch[mark + 2],
            interp.scratch[mark + 3],
            small(holder),
            small(depth),
            interp.scratch[mark + 4],
            transaction.map_or(interp.nil, small),
            region_kind,
            region_id.map_or(interp.nil, small),
        ];
        interp.scratch.truncate(mark + 1);
        let record = read_only_record(interp, heap, process, &values)?;
        rt_set_slot(heap, interp.scratch[mark], i, record)?;
    }
    let outer = interp.scratch[mark];
    interp.scratch.truncate(mark);
    heap.set_tag(outer, Tag::VALUE);
    Ok(PrimResult::Return(outer))
}

/// `RuntimeDiagnostics class >> leasesIssued` (`leasesIssued`; §31): how many leases, borrows and
/// allocation leases, of what it owns the running process has lent and not got back. A count, taken
/// without allocating; what a holder lends on is within the lease that it holds and is not counted.
pub fn leases_issued(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let count = interp.ledger.leases_issued_by(Pid(process.pid));
    Ok(PrimResult::Return(small(count as i64)))
}

/// `OwnedRegion >> grants` (`regionGrants`, ADR-018 K; §4.16.7's ordinary inspection, which
/// reports the ordinary authority state without claiming immediate access availability): an
/// Array of read-only records `{ mode. footprintKind. holderPid. state }`, one per ordinary
/// grant the owner currently lends from the region — `mode` `#exclusive` or `#readOnly`,
/// `footprintKind` the lent descriptor's kind (`#subregion`, `#range`, `#union`, `#region`),
/// `state` `#active` or `#returning`. What a holder lends on from its lease is the holder's, not
/// listed here (`RuntimeDiagnostics leases` shows every lease). The owner only
/// (`OwnershipError`). `SharedRegion >> grants` is the same primitive for a shared region of
/// ordinary objects and its manager (ADR-019 J.9; the receiver's class tells them apart).
pub fn region_grants(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let owned = call.receiver(process);
    // A `SharedRegion`'s grants for its manager (ADR-019 J.9: the ordinary inspection of the
    // shared regions a task manages), else an `OwnedRegion`'s for its owner.
    let control = if let Some(region) = shared_region_of(interp, heap, owned)? {
        interp.authority.region_control(region)
    } else if interp.is_instance_of_well_known(heap, owned, well_known_classes::OWNED_REGION)
        && heap.len(owned) > owned_region_object::PLACEHOLDER_CONTROL
    {
        rt_slot(heap, owned, owned_region_object::PLACEHOLDER_CONTROL)?
    } else {
        return Ok(PrimResult::Fail);
    };
    let Some(region) = control_region(interp, heap, control)? else {
        return Ok(PrimResult::Fail);
    };
    if let Some(r) = owner_or_signal(interp, heap, process, call, region) {
        return Ok(r);
    }
    // The grants under the tables' lock, then their states under the ledger's: one lock at a
    // time.
    /// `(mode, footprint kind, holder pid, lease)` and `(.., state)` of one grant.
    type Lent = (&'static [u8], &'static [u8], i64, LeaseIdx);
    type GrantRow = (&'static [u8], &'static [u8], i64, &'static [u8]);
    let lent: Vec<Lent> = {
        let tables = interp.authority.read();
        tables
            .grants_of_region(region)
            .into_iter()
            .filter(|g| g.class == mt_ledger::GrantClass::Ordinary && g.parent.is_none())
            .map(|g| {
                let mode: &'static [u8] = if g.kind == mt_ledger::LeaseKind::ReadOnly {
                    b"readOnly"
                } else {
                    b"exclusive"
                };
                let kind: &'static [u8] = match tables.footprint(g.footprint).map(|f| &f.kind) {
                    Some(FootprintKind::Range { .. } | FootprintKind::StorageRange { .. }) => {
                        b"range"
                    }
                    Some(FootprintKind::Union(_)) => b"union",
                    Some(FootprintKind::WholeRegion(_)) => b"region",
                    Some(FootprintKind::SharedStorage { .. }) => b"sharedStorage",
                    Some(FootprintKind::Subregion(_)) | None => b"subregion",
                };
                (mode, kind, g.holder.as_small(), g.lease)
            })
            .collect()
    };
    let grants: Vec<GrantRow> = lent
        .into_iter()
        .map(|(mode, kind, holder, lease)| {
            let state: &'static [u8] = match interp.ledger.lease(lease).map(|i| i.state) {
                Some(mt_ledger::LeaseState::Returning) => b"returning",
                _ => b"active",
            };
            (mode, kind, holder, state)
        })
        .collect();
    let outer = interp.new_array(heap, process, grants.len())?;
    let mark = interp.scratch.len();
    interp.scratch.push(outer);
    for (i, (mode, kind, holder, state)) in grants.iter().enumerate() {
        let mode = interp.intern(heap, process, mode)?;
        interp.scratch.push(mode);
        let kind = interp.intern(heap, process, kind)?;
        interp.scratch.push(kind);
        let state = interp.intern(heap, process, state)?;
        let values = [
            interp.scratch[mark + 1],
            interp.scratch[mark + 2],
            small(*holder),
            state,
        ];
        interp.scratch.truncate(mark + 1);
        let record = read_only_record(interp, heap, process, &values)?;
        rt_set_slot(heap, interp.scratch[mark], i, record)?;
    }
    let outer = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(outer))
}

/// `SharedRegion class >> create` (`sharedRegionCreate`, ADR-019 J.1; §4.14.5): an empty region
/// of `Domain::Shared` with a fresh tag from the budget, managed by the invoking process — or, in
/// a turn, its actor (`AuthorityTables::manages`) —, answered as a runtime-protected,
/// boundary-shareable `SharedRegion` (`mt_core::layout::shared_region`: the region id, its
/// read-only `RegionDescriptor`, the manager's pid and its owner-bound `RegionControl`, whose
/// registration list starts empty). The fault hook `(BeforeCompoundAcceptance, Admission,
/// SharedRegionCreate)` and the runtime checkpoint `#sharedRegionCreateBeforeAcceptance` precede
/// the acceptance, which creates the region; `ResourceExhausted` before any effect for a denied
/// admission or a spent tag budget. Forbidden in a transaction (H.2: the gate refuses it with
/// `TransactionEffectError` before this function runs; the test below is the assertion). The
/// capability objects are the runtime's, made for the execution itself (ADR-018 C.2): in the
/// process's default domain whatever allocation domain is selected.
pub fn shared_region_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    use mt_core::layout::shared_region as sr;
    let (Some(descriptor_class), Some(control_class)) = (
        interp.global_class(heap, global_names::REGION_DESCRIPTOR),
        interp.global_class(heap, global_names::REGION_CONTROL),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let Some(shared_class) = interp.well_known_class(well_known_classes::SHARED_REGION) else {
        return Ok(PrimResult::Fail);
    };
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    if process.txn.is_some() {
        return Ok(PrimResult::Fail);
    }
    // The admission hook before anything is established (ADR-011 G; ADR-019 A.3): a denied
    // allocation leaves no region and no capability behind.
    if interp
        .ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::SharedRegionCreate,
        )
        .is_err()
    {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "shared region bookkeeping could not be allocated",
        );
    }
    // The runtime-internal checkpoint before acceptance (ADR-019 P): a hold here has established
    // nothing, and the re-executed send repeats the checks above.
    if let Some(out) = interp.runtime_checkpoint(
        heap,
        process,
        call,
        "sharedRegionCreateBeforeAcceptance",
        true,
    ) {
        return out;
    }
    // The acceptance: the region, managed by the invoking principal; its tag from the budget
    // (ADR-018 G.3).
    let principal = Principal::of(&process.authority);
    let Ok((region, _)) = interp.authority.try_create_shared_region(principal) else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "too many regions and loans at once: let some end first",
        );
    };
    let mark = interp.scratch.len();
    let descriptor = interp.alloc_runtime_instance(heap, process, descriptor_class, 0)?;
    if heap.len(descriptor) < region_descriptor_object::PLACEHOLDER_REGION_ID + 1 {
        return Err(VmError::Layout("RegionDescriptor regionId"));
    }
    rt_set_slot(
        heap,
        descriptor,
        region_descriptor_object::PLACEHOLDER_REGION_ID,
        small(region.0 as i64),
    )?;
    // A descriptor grants nothing and never changes (as `OwnedRegion create` makes it).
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
    let (descriptor, registrations) = (interp.scratch[mark], interp.scratch[mark + 1]);
    rt_set_slot(
        heap,
        control,
        rc::PLACEHOLDER_REGION_ID,
        small(region.0 as i64),
    )?;
    rt_set_slot(heap, control, rc::PLACEHOLDER_DESCRIPTOR, descriptor)?;
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINTS, registrations)?;
    rt_set_slot(heap, control, rc::PLACEHOLDER_FOOTPRINT_COUNT, small(0))?;
    interp.scratch.push(control);
    // The capability itself: runtime-protected (no program reads its slots, the control among
    // them), boundary-shareable by its class (A.2).
    let shared = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(shared_class, sr::SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    let (descriptor, control) = (interp.scratch[mark], interp.scratch[mark + 2]);
    interp.scratch.truncate(mark);
    for (slot, value) in [
        (sr::REGION, small(region.0 as i64)),
        (sr::DESCRIPTOR, descriptor),
        (sr::MANAGER, small(Pid(process.pid).as_small())),
        (sr::CONTROL, control),
    ] {
        rt_set_slot(heap, shared, slot, value)?;
    }
    interp.authority.set_region_control(region, control);
    Ok(PrimResult::Return(shared))
}

/// The shared region a `SharedRegion` object names, `None` for anything else (ADR-019 A.2).
/// Slice WS-K34 (M4): the capability the runtime made — `shared_region_create` allocates it
/// runtime-protected —, never a `SharedRegion basicNew:` naming a region's id, which
/// `allocationDomainSelect` would otherwise take for the region's capability (§4.14.5, J.1–J.2).
pub(crate) fn shared_region_of(
    interp: &Interpreter,
    heap: &Heap,
    shared: Oop,
) -> Result<Option<RegionId>, VmError> {
    use mt_core::layout::shared_region as sr;
    if !interp.is_instance_of_well_known(heap, shared, well_known_classes::SHARED_REGION)
        || heap.len(shared) < sr::SLOT_COUNT
        || heap.tag(shared) != Tag::RUNTIME
    {
        return Ok(None);
    }
    let id = rt_int(heap, shared, sr::REGION)?;
    Ok(u64::try_from(id)
        .ok()
        .map(RegionId)
        .filter(|&region| interp.authority.is_shared_region(region)))
}

/// `SharedRegion >> control` (`sharedRegionControl`, ADR-019 J.1, J.6; §4.14.5 "Management"): the
/// region's owner-bound `RegionControl`, for the managing principal only — the creating process,
/// or any turn of its actor (`AuthorityTables::manages`) —; `OwnershipError` for anyone else, who
/// may still allocate into the region and access its objects (J.2, J.3). Possessing the control
/// grants nothing more: its every operation checks the manager again.
pub fn shared_region_control(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let shared = call.receiver(process);
    let Some(region) = shared_region_of(interp, heap, shared)? else {
        return Ok(PrimResult::Fail);
    };
    if !interp.authority.manages(&process.authority, region) {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            "only the managing principal of a shared region holds its control",
        );
    }
    Ok(PrimResult::Return(rt_slot(
        heap,
        shared,
        mt_core::layout::shared_region::CONTROL,
    )?))
}

/// `AllocationDomain class >> privateSelect:` with a `SharedRegion` (ADR-019 J.2; §4.14.5
/// "Allocation", §4.12.2): any holder selects it — holding the `SharedRegion` is the authority to
/// allocate into the region — and every allocation of the selecting execution, a constructor's
/// included, belongs to the region from allocation on, but for the objects the runtime creates
/// for the execution, an exception's and a value's construction storage
/// (`Interpreter::instance_target`). No existing object is converted (§4.5). Transactional (H.2):
/// inside an attempt the allocations are tentative, in the attempt's chunks under the region's
/// tag (J.7). A shared region is never sealed.
fn select_shared_region(
    interp: &mut Interpreter,
    process: &mut Process,
    call: &PrimCall,
    authority: Oop,
    region: RegionId,
) -> Out {
    let root = interp.authority.root_tag(region);
    process
        .authority
        .set_selection(Some(Selection::region(region, SubdivisionId(root.0))));
    match process.alloc_authorities.last_mut() {
        Some(top) => *top = authority,
        None => process.alloc_authorities.push(authority),
    }
    Ok(PrimResult::Return(call.receiver(process)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_authority::shared::Orec;
    use mt_authority::{Delegation, Domain, GrantClass};
    use mt_core::layout::shared_storage_object as so;
    use mt_core::{ChildIdx, ClassIndex, Format, WorkerId};
    use mt_heap::{HeapConfig, RootSet};
    use mt_ledger::LeaseKind;

    /// Whether two leaves of a region, or of a storage, overlap (§4.13.4).
    fn overlap(tag_of: impl Fn(Oop) -> Tag, a: Leaf, b: Leaf) -> bool {
        match (a, b) {
            (Leaf::Whole, _) | (_, Leaf::Whole) => true,
            (Leaf::Slots(t1, f1, e1), Leaf::Slots(t2, f2, e2)) => {
                t1 == t2 && ranges_overlap(f1, e1 - f1, f2, e2 - f2)
            }
            (Leaf::Slots(t, ..), Leaf::Subregion(tag))
            | (Leaf::Subregion(tag), Leaf::Slots(t, ..)) => tag_of(t) == tag,
            (Leaf::Subregion(x), Leaf::Subregion(y)) => x == y,
        }
    }

    #[test]
    fn the_parts_of_a_union_are_disjoint_where_a_comparison_of_each_with_each_says_so() {
        // §4.13.1, §4.13.4: over random parts of up to four leaves: ranges of six objects, two of which
        // lie in each of three subregions, the subregions themselves and rarely the whole region. What
        // one part names twice is no overlap, since it is one footprint or was empty.
        let tag_of = |object: Oop| Tag(40 + object.small_integer_value().unwrap() as u32 / 2);
        let mut state = 0x5EED_u64;
        let mut draw = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let mut said = [0; 2];
        for _ in 0..40_000 {
            let mut leaves = Vec::new();
            for part in 0..1 + draw(6) as u32 {
                for _ in 0..draw(5) {
                    let first = 1 + draw(40) as i64;
                    let object = Oop::small_integer(draw(6) as i64).unwrap();
                    leaves.push(match draw(60) {
                        0 => (part, Leaf::Whole),
                        1..=6 => (part, Leaf::Subregion(Tag(40 + draw(5) as u32))),
                        _ => (part, Leaf::Slots(object, first, first + 1 + draw(6) as i64)),
                    });
                }
            }
            let disjoint = leaves.iter().enumerate().all(|(i, &(part, leaf))| {
                (leaves[..i].iter()).all(|&(by, other)| by == part || !overlap(tag_of, leaf, other))
            });
            assert_eq!(parts_are_disjoint(&leaves, tag_of), disjoint, "{leaves:?}");
            said[usize::from(disjoint)] += 1;
        }
        assert!(said.iter().all(|&n| n > 8_000), "{said:?}");
    }

    /// The pid of the holder of the `i`-th grant [`lent_storage`] installs.
    fn holder(i: usize) -> u64 {
        7 + i as u64
    }

    /// An interpreter over a fresh heap holding one `SharedStorage` of two cells, lent by
    /// process 1 under one ordinary grant per `kinds` (the `i`-th held by [`holder`]`(i)`): the
    /// ledger records accepted and the grants installed with their marks, as `install_borrows`
    /// and `accept_borrows` install them. Answers the storage (rooted in the answered roots) and
    /// the leases.
    fn lent_storage(kinds: &[LeaseKind]) -> (Heap, Interpreter, RootSet, Oop, Vec<LeaseIdx>) {
        lent_storage_by(kinds, false)
    }

    /// [`lent_storage`], or, `nested`, each grant after the first lent on by the holder of the one
    /// before it.
    fn lent_storage_by(
        kinds: &[LeaseKind],
        nested: bool,
    ) -> (Heap, Interpreter, RootSet, Oop, Vec<LeaseIdx>) {
        let mut heap = Heap::new(HeapConfig::default());
        let interp = Interpreter::new(&heap);
        let mut roots = RootSet::new();
        let request = AllocRequest::new(
            ClassIndex::new(1).expect("a class index"),
            Format::Pointers,
            so::slot_count(2),
        )
        .with_tag(Tag::RUNTIME);
        let storage = heap
            .alloc(WorkerId(0), &mut roots, request)
            .expect("the storage");
        roots.oops.push(storage);
        cells::initialise(&heap, storage, 2, small(0), Oop::NULL);
        let mut reservation = interp
            .ledger
            .reserve(mt_ledger::Plan {
                leases: kinds.len() as u32,
                ..mt_ledger::Plan::default()
            })
            .expect("the lease records");
        let leases: Vec<LeaseIdx> = (0..kinds.len())
            .map(|i| reservation.lease_idx(i).expect("a reserved lease"))
            .collect();
        let footprint = {
            let mut tables = interp.authority.write();
            let region = tables.create_region(Domain::Process(1));
            let root = SubdivisionId(tables.root_tag(region).0);
            let owner = AuthorityContext::new(1, region, root);
            let footprint =
                tables.shared_storage_footprint(heap.ident_hash(storage), Domain::Process(1));
            for (i, (&kind, &lease)) in kinds.iter().zip(&leases).enumerate() {
                let mut request = [GrantRequest {
                    kind,
                    class: GrantClass::Ordinary,
                    delegation: if nested {
                        Delegation::Partition
                    } else {
                        Delegation::ReadOnly
                    },
                    footprint,
                    region: None,
                    coverage: Coverage::SharedCells {
                        storage,
                        hash: heap.ident_hash(storage),
                        cells: CellRange::whole(2),
                    },
                    holder: Pid(holder(i)),
                    parent: None,
                    manager: !nested || i == 0,
                }];
                let mut issuer = owner.clone();
                if nested && i > 0 {
                    issuer = AuthorityContext::new(holder(i - 1), region, root);
                    issuer.leases = vec![leases[i - 1]];
                }
                tables.reserve_grants(&request);
                tables
                    .install_grants(&issuer, &mut request, &[lease])
                    .expect("the grant is installed");
                tables.mark_cells(&heap, lease);
            }
            footprint
        };
        for (i, &kind) in kinds.iter().enumerate() {
            interp.ledger.accept_lease(
                &mut reservation,
                LeaseInit {
                    kind,
                    class: GrantClass::Ordinary,
                    holder: Holder::Child(ChildIdx::new(holder(i) as u32, 0)),
                    holder_pid: Pid(holder(i)),
                    issuer: Issuer::Owner {
                        pid: Pid(1),
                        actor: None,
                    },
                    footprint: footprint.0,
                    destination: u64::MAX,
                    delegable: true,
                    parent: (nested && i > 0).then(|| leases[i - 1]),
                    sequential: false,
                },
            );
        }
        drop(reservation);
        (heap, interp, roots, storage, leases)
    }

    /// What another accessor finds at the first moment it can be admitted to the cells after a
    /// return: whether a grant over the storage is left in the tables, whether the storage's
    /// `STATE` still records one, and the cells' orecs.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Released {
        granted: bool,
        marked: bool,
        orecs: [Option<Orec>; 2],
        /// For each holder of a grant left, the clock position since which it reads the cells
        /// again (`Grant::returned`).
        positions: [u64; 3],
    }

    /// Returns `lease` through `return_lease_with`, answering what its hook found.
    fn return_observed(
        heap: &Heap,
        interp: &Interpreter,
        holders: usize,
        lease: LeaseIdx,
    ) -> Released {
        let mut seen = None;
        let returned = interp.return_lease_with(lease, |interp, storage| {
            // Read without allocating: the hook runs inside the return's NoAllocZone.
            let tables = interp.authority.read();
            let granted = (0..holders).any(|i| {
                (tables.grants_held_by(holder(i))).any(|g| g.coverage.storage() == Some(storage))
            });
            let orec = |i| Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(i)));
            seen = Some(Released {
                granted,
                marked: cells::has_grants(heap, storage),
                orecs: [orec(0), orec(1)],
                positions: std::array::from_fn(|i| {
                    tables
                        .grants_held_by(holder(i))
                        .map(|g| g.returned.since(mt_authority::Access::Read))
                        .max()
                        .unwrap_or(0)
                }),
            });
        });
        assert_eq!(returned, LeaseReturn::Returned);
        seen.expect("the return released the tables' lock over a storage")
    }

    #[test]
    fn a_return_restores_the_marks_in_the_step_that_removes_the_grant() {
        // ADR-018 B.5–B.6 as amended, WS-A9.2b: every access to a `SharedStorage`'s cells is
        // admitted under the tables' lock, so the return must restore the storage's marks in
        // the step that removes the grant. At the first moment another accessor can be admitted
        // — the tables' write lock released — the marks agree with the tables: once no grant is
        // left, `STATE` records none and an exclusive grant's orecs are `Unlocked` above the
        // version it replaced. A mark left behind would send an admitted stranger's write down
        // the holder's in-place path (no orec lock, no version: §17.2, §16.3) and its read of a
        // `Granted` cell out of its read set; this test fails if the marks are restored after
        // the lock is released.
        let (heap, interp, _roots, storage, leases) = lent_storage(&[LeaseKind::Exclusive]);
        let granted = Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(0)));
        assert!(matches!(granted, Some(Orec::Granted(_))));
        assert!(cells::has_grants(&heap, storage));
        let released = return_observed(&heap, &interp, 1, leases[0]);
        assert_eq!(
            (released.granted, released.marked),
            (false, false),
            "the exclusive grant's marks are restored before the tables' lock is released: {released:?}"
        );
        assert!(
            released
                .orecs
                .iter()
                .all(|o| matches!(o, Some(Orec::Unlocked(v)) if *v >= 1)),
            "the cells are released above the version the grant replaced: {released:?}"
        );
        // Read-only grants: the count goes with each grant, so the marks record exactly the
        // grants left; with none left a writer is admitted and finds none.
        let (heap, interp, _roots, _, leases) =
            lent_storage(&[LeaseKind::ReadOnly, LeaseKind::ReadOnly]);
        let first = return_observed(&heap, &interp, 2, leases[0]);
        assert_eq!(
            (first.granted, first.marked),
            (true, true),
            "one read-only grant left: {first:?}"
        );
        let last = return_observed(&heap, &interp, 2, leases[1]);
        assert_eq!(
            (last.granted, last.marked),
            (false, false),
            "the last read-only grant's count is gone before the tables' lock is released: {last:?}"
        );
        assert!(
            last.orecs
                .iter()
                .all(|o| matches!(o, Some(Orec::Unlocked(0)))),
            "a read-only grant leaves the versions alone: {last:?}"
        );
    }

    #[test]
    fn a_sub_leases_return_restores_the_outer_grants_marks() {
        // §4.15.4, §4.16.1; ADR-018's amendment on sub-leases of a storage: three exclusive grants,
        // each lent on from the one before. Each return but the last leaves the storage marked and
        // its cells `Granted` to the next holder outside, in the step that removes the grant; the
        // last releases the cells above the version the first one replaced.
        let exclusive = [LeaseKind::Exclusive; 3];
        let (heap, interp, _roots, storage, leases) = lent_storage_by(&exclusive, true);
        let granted = |lease: LeaseIdx| Some(Orec::Granted(lease.slot));
        assert_eq!(
            Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(0))),
            granted(leases[2])
        );
        // The clock position of the return is there at that first moment too, for the outer holder's
        // open attempt (§3.4.1), and for no one else.
        for inner in [2, 1] {
            let released = return_observed(&heap, &interp, 3, leases[inner]);
            assert_eq!(
                (released.granted, released.marked, released.orecs),
                (true, true, [granted(leases[inner - 1]); 2]),
                "return of grant {inner}: {released:?}"
            );
            assert!(released.positions[inner - 1] > 0, "{released:?}");
            assert!(released.positions[..inner - 1].iter().all(|&p| p == 0));
        }
        let last = return_observed(&heap, &interp, 3, leases[0]);
        assert_eq!((last.granted, last.marked), (false, false), "{last:?}");
        assert!(
            last.orecs
                .iter()
                .all(|o| matches!(o, Some(Orec::Unlocked(v)) if *v >= 1)),
            "above the version the first grant replaced: {last:?}"
        );
    }

    /// A shared region of ordinary objects managed by process 1 with one registered subregion,
    /// and a process parked in the scheduler — pid 9 — that accessed the subregion's objects
    /// before: its `Verdict::Shared` cached in the third set (ADR-019 J.3). Answers the region,
    /// the subregion's subdivision and footprint, and the parked pid.
    fn shared_region_with_a_cached_reader(
        interp: &Interpreter,
    ) -> (RegionId, SubdivisionId, FootprintId, Pid) {
        let (region, root) = interp
            .authority
            .try_create_shared_region(Principal::process(1))
            .expect("a shared region");
        let (sub, footprint) = interp
            .authority
            .register_subregion(1, SubdivisionId(root.0))
            .expect("a subregion");
        let mut parked = Process::new(9, Oop::NULL, AuthorityContext::unbound(9));
        parked.authority.admit_shared(sub.tag());
        let pid = interp
            .sched
            .spawn(Box::new(parked), 1, mt_core::PoolId::DEFAULT);
        (region, sub, footprint, pid)
    }

    /// An exclusive ordinary grant of `footprint` of `region` to process 7.
    fn exclusive_to_seven(
        region: RegionId,
        sub: SubdivisionId,
        footprint: FootprintId,
    ) -> GrantRequest {
        GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(7),
            parent: None,
            manager: false,
        }
    }

    #[test]
    fn a_grant_over_a_shared_region_is_installed_inside_the_round_that_flushes_every_cache() {
        // ADR-019 J.6: a grant over a shared region and the flush of every process's authority
        // caches happen in one quiescence round — before it nothing is installed, inside it the
        // grant is installed and no process the scheduler holds keeps a verdict cached for the
        // lent subdivision, after its release the same holds. Installed before the round, the
        // grant would meet the parked process's cached verdict (`Before` would see both);
        // installed after it, the round would release with nothing installed (`Inside` would
        // not see the grant); flushed after the release, `Inside` would see the grant beside the
        // cached verdict. Every one of those orders fails this test, and so does a round that
        // leaves the shared epoch as it was (the verdicts of processes no flush reaches).
        let mut heap = Heap::new(HeapConfig::default());
        let mut interp = Interpreter::new(&heap);
        let (region, sub, footprint, pid) = shared_region_with_a_cached_reader(&interp);
        let mut manager = Process::new(1, Oop::NULL, AuthorityContext::unbound(1));
        manager.authority.admit_shared(sub.tag());
        let request = exclusive_to_seven(region, sub, footprint);
        let lease = LeaseIdx::new(0, 0);
        let mut phases = Vec::new();
        let epoch = interp.authority.shared_epoch();
        interp.install_in_round_observed(
            &mut heap,
            &mut manager,
            |interp, _, process| {
                let mut requests = vec![request.clone()];
                let mut tables = interp.authority.write();
                tables.reserve_grants(&requests);
                tables
                    .install_grants(&process.authority, &mut requests, &[lease])
                    .expect("the grant is installed");
            },
            |phase, interp, _| {
                let installed = interp.authority.read().grant(lease).is_some();
                let cached = interp
                    .sched
                    .with_process(pid, |p| p.authority.permits_shared(sub.tag()))
                    .expect("the parked process");
                let advanced = interp.authority.shared_epoch() - epoch;
                phases.push((phase, installed, cached, advanced));
            },
        );
        use crate::RoundPhase::{After, Before, Inside};
        assert_eq!(
            phases,
            [
                (Before, false, true, 0),
                (Inside, true, false, 1),
                (After, true, false, 1)
            ],
            "installed inside the round, every cache flushed and the shared epoch advanced in it \
             (J.6)"
        );
        assert!(!manager.authority.permits_shared(sub.tag()));
        // The parked process's next access takes the slow path and meets the grant: suspended.
        let verdict = interp
            .sched
            .with_process(pid, |p| {
                interp
                    .authority
                    .verdict(&p.authority, sub.tag(), mt_authority::Access::Write)
            })
            .expect("the parked process");
        assert_eq!(verdict, Err(AccessFault::Suspended));
    }

    #[test]
    fn install_borrows_installs_a_grant_over_a_shared_region_inside_the_round() {
        // ADR-019 J.6, ADR-018 B.3: the acceptance of a borrow over a shared region flushes every
        // parked process's caches in its round — a process that cached the region's verdict
        // before meets the grant at its next access —, while a borrow over an owned region keeps
        // B.3's order, the issuer alone flushed: no other principal can hold a verdict it
        // suspends.
        let mut heap = Heap::new(HeapConfig::default());
        let mut interp = Interpreter::new(&heap);
        let (region, sub, footprint, pid) = shared_region_with_a_cached_reader(&interp);
        let mut manager = Process::new(1, Oop::NULL, AuthorityContext::unbound(1));
        let mut requests = vec![exclusive_to_seven(region, sub, footprint)];
        let ledger = std::sync::Arc::clone(&interp.ledger);
        let reservation = ledger
            .reserve(mt_ledger::Plan {
                leases: 1,
                ..mt_ledger::Plan::default()
            })
            .expect("a lease record");
        interp.reserve_borrows(&manager.authority, &requests);
        interp
            .install_borrows(&mut heap, &mut manager, &mut requests, &reservation)
            .expect("the borrow is accepted");
        let lease = reservation.lease_indices()[0];
        assert!(interp.authority.read().grant(lease).is_some());
        assert_eq!(
            interp
                .sched
                .with_process(pid, |p| p.authority.permits_shared(sub.tag())),
            Some(false),
            "the parked process's cached verdict went in the round"
        );
        drop(reservation);
        // An owned region's borrow: the parked process keeps what it cached (B.3's order).
        let (owned, owned_root) = interp
            .authority
            .try_create_region(Domain::Process(1))
            .expect("an owned region");
        let (owned_sub, owned_footprint) = interp
            .authority
            .register_subregion(1, SubdivisionId(owned_root.0))
            .expect("a subregion");
        interp.sched.with_process(pid, |p| {
            p.authority
                .admit(owned_sub.tag(), mt_authority::Access::Read);
        });
        let mut owner = Process::new(
            1,
            Oop::NULL,
            AuthorityContext::new(1, owned, SubdivisionId(owned_root.0)),
        );
        let mut requests = vec![exclusive_to_seven(owned, owned_sub, owned_footprint)];
        let reservation = ledger
            .reserve(mt_ledger::Plan {
                leases: 1,
                ..mt_ledger::Plan::default()
            })
            .expect("a lease record");
        interp.reserve_borrows(&owner.authority, &requests);
        interp
            .install_borrows(&mut heap, &mut owner, &mut requests, &reservation)
            .expect("the borrow is accepted");
        assert_eq!(
            interp.sched.with_process(pid, |p| {
                p.authority
                    .permits(owned_sub.tag(), mt_authority::Access::Read)
            }),
            Some(true),
            "no round for an owned region's borrow"
        );
    }
}
