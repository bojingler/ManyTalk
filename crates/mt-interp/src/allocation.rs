//! Allocation leases on the interpreter's side (ADR-018 C; §4.21–4.23; WS-A8): the compound
//! acceptance of a plan's allocation requests beside its borrows, the `AllocationLease` handle,
//! the selection of a lease as the allocation domain, and the rules of the allocation path.
//!
//! **Acceptance** (B.3, C.1). [`Interpreter::validate_allocations`] is step 1 for allocation
//! requests (under the tables' read lock, after the borrows' `validate_borrows`);
//! [`Interpreter::reserve_allocations`] secures their tag credits and the tables' capacity
//! (step 2, beside the ledger's `reserve` with one lease per request, borrows first);
//! [`Interpreter::install_plan`] is the acceptance point for the whole plan — under one write lock
//! the allocation requests are validated once more, the borrows installed (`install_grants`,
//! which validates them again) and then the allocation leases, so a plan's grants are established
//! all or none — and [`Interpreter::accept_allocations`] fills the ledger records once the holders'
//! records exist. [`Interpreter::allocation_lease_handle`] materialises the holder-bound handle.
//!
//! **Selection** (C.2). `AllocationDomain select: aLease during:` selects a live lease for its
//! holder ([`Interpreter::allocation_lease_selection`]): every allocation the program makes in the
//! block carries the lease's fresh tag (`Interpreter::alloc_tag`'s lease branch). The objects the
//! runtime creates for the execution itself — closures, contexts, `Process` objects, the
//! exceptions it signals, the arguments of a reflective send, capture templates, the capability
//! objects of a region, and values it completes at once — take [`Interpreter::runtime_tag`], the
//! home region's, whatever is selected, so nothing that holds the process's private state ever
//! becomes destination-owned.
//!
//! **Fills** (C.3, the amendment of ADR-002's trusted-write rule). Storage allocated under a live
//! fresh subdivision is the destination's from allocation on, so a primitive that fills an object
//! it allocated with `alloc_tag` validates each reference it stores while a lease is selected
//! ([`Interpreter::fill_rule`], [`Interpreter::fill_slot`]); a refused reference ends the primitive
//! with `BoundaryViolation` ([`crate::VmError::FillRefused`]) before the store.

use mt_authority::{
    AllocationGrantRequest, AllocationRefusal, AuthorityContext, GrantRefusal, GrantRequest,
    Resolution, Selection, TagSpaceExhausted, validate_store,
};
use mt_core::layout::{allocation_lease as al, well_known_classes};
use mt_core::{LeaseIdx, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{GrantClass, Holder, Issuer, LeaseInit, LeaseKind, Reservation};
use mt_process::Process;

use crate::primitives::GrantSet;
use crate::runtime::{AllocFault, rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

/// Why a plan's compound acceptance refused (ADR-018 B.3 step 4): one of its borrows, or one of
/// its allocation requests. Nothing was established.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanRefusal {
    /// A borrow request (`validate_grants`' refusal, WS-A6).
    Borrow(GrantRefusal),
    /// An allocation request (C.1).
    Allocation(AllocationRefusal),
}

/// What an `AllocationLease` handle names (`mt_core::layout::allocation_lease`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaseHandle {
    /// The lease, or `None` once its holder returned it explicitly (`LEASE` is `nil`).
    pub lease: Option<LeaseIdx>,
    /// The designated holder's pid.
    pub holder: Pid,
}

impl Interpreter {
    /// Step 1 of a compound acceptance for a plan's allocation requests (ADR-018 B.3, C.1),
    /// without effect, under the tables' read lock: the destination's eligibility and the
    /// issuer's authority, the source lease and its depth for a redelegation, and the growth
    /// against the live grants and against `borrows`, the same plan's borrow requests. Fills each
    /// request's resolved fields. A refusal establishes nothing (§4.21.3).
    pub fn validate_allocations(
        &self,
        issuer: &AuthorityContext,
        allocations: &mut [AllocationGrantRequest],
        borrows: &[GrantRequest],
    ) -> Result<(), AllocationRefusal> {
        self.authority
            .read()
            .validate_allocations(issuer, allocations, borrows)
    }

    /// The tables' part of step 2 for allocation requests (ADR-018 B.3, D.2): a tag credit per
    /// lease — its fresh subdivision's — and the capacity the installation needs. The ledger's
    /// part is the caller's `ledger.reserve(plan)`, whose lease count covers the borrows first and
    /// the allocation requests after them. `TagSpaceExhausted` is a `ResourceExhausted` before
    /// acceptance (G.3).
    pub fn reserve_allocations(
        &self,
        allocations: &[AllocationGrantRequest],
    ) -> Result<(), TagSpaceExhausted> {
        self.authority.write().reserve_allocations(allocations)
    }

    /// Hands back the tag credits of allocation requests whose plan was not accepted.
    pub fn release_allocations(&self, allocations: &[AllocationGrantRequest]) {
        self.authority.read().release_allocations(allocations);
    }

    /// Step 4, the acceptance point of a plan (ADR-018 B.3; §4.21.3: "child or operation
    /// acceptance, borrow establishment, and allocation-lease establishment are one all-or-none
    /// event"): under one write lock of the tables the allocation requests are validated once
    /// more — another acceptance may have installed a grant since step 1 —, the borrows are
    /// installed under the reservation's first lease indices (`install_grants`, which validates
    /// them once more) and the allocation leases under the next ones. The issuer's caches are
    /// flushed. On a refusal nothing is installed and the allocation requests' tag credits are
    /// handed back. The ledger records follow with `accept_borrows` and
    /// [`accept_allocations`](Self::accept_allocations), in that order, once the holders' records
    /// exist.
    pub fn install_plan(
        &self,
        issuer: &mut AuthorityContext,
        borrows: &mut [GrantRequest],
        allocations: &mut [AllocationGrantRequest],
        reservation: &Reservation<'_>,
    ) -> Result<(), PlanRefusal> {
        let indices = reservation.lease_indices();
        let (borrow_leases, rest) = indices.split_at(borrows.len());
        let allocation_leases = &rest[..allocations.len()];
        let refused = {
            let mut tables = self.authority.write();
            match tables.validate_allocations(issuer, allocations, borrows) {
                Err(refusal) => Some(PlanRefusal::Allocation(refusal)),
                Ok(()) => match tables.install_grants(issuer, borrows, borrow_leases) {
                    Err(refusal) => Some(PlanRefusal::Borrow(refusal)),
                    Ok(()) => {
                        tables.install_allocations(allocations, allocation_leases);
                        None
                    }
                },
            }
        };
        if let Some(refusal) = refused {
            self.release_allocations(allocations);
            return Err(refusal);
        }
        issuer.flush();
        Ok(())
    }

    /// The ledger's half of step 4 for allocation requests (ADR-018 B.3), after
    /// [`install_plan`](Self::install_plan) and the borrows' `accept_borrows`: one lease record
    /// per request — request `i` held by `holder(i)`, issued by the issuer or, for a redelegation,
    /// by its source lease, whose child it becomes in the lease tree (§4.22.6: returned
    /// descendant-first) — with the accepted depth and, for an owner-issued request with a quota,
    /// the quota counter (C.6). Answers the leases. Cannot fail.
    pub fn accept_allocations(
        &self,
        issuer: &AuthorityContext,
        allocations: &[AllocationGrantRequest],
        reservation: &mut Reservation<'_>,
        holder: impl Fn(usize) -> Holder,
    ) -> GrantSet {
        let mut set = GrantSet {
            leases: Vec::with_capacity(allocations.len()),
        };
        for (i, request) in allocations.iter().enumerate() {
            let issued_by = match request.source {
                Some(source) => Issuer::Lease(source),
                None => Issuer::Owner {
                    pid: Pid(issuer.pid),
                    actor: issuer.actor,
                },
            };
            let lease = self.ledger.accept_lease(
                reservation,
                LeaseInit {
                    kind: LeaseKind::Allocation,
                    class: GrantClass::Ordinary,
                    holder: holder(i),
                    holder_pid: request.holder,
                    issuer: issued_by,
                    footprint: request.fresh.map_or(u32::MAX, |f| f.0),
                    destination: request.region.map_or(u32::MAX, |r| r.0),
                    depth: request.accepted_depth,
                    parent: request.source,
                    sequential: false,
                },
            );
            // The tree's quota (C.6): the counter in the root, a reference to it in the others.
            self.ledger
                .set_lease_quota(lease, request.quota_root, request.quota.unwrap_or(0));
            set.leases.push((lease, request.holder));
        }
        set
    }

    /// Materialises the `AllocationLease` handle of the live lease `lease` (ADR-018 A.2, C):
    /// runtime-protected and holder-bound (§7.5), naming the lease, its holder, the destination's
    /// `RegionDescriptor` (`destination`, the request's, or the source handle's for a
    /// redelegation), the plan's `name` for it and its accepted depth. The handle becomes the
    /// ledger record's (a root). Allocates (a GC point): the caller re-reads its oops afterwards.
    pub fn allocation_lease_handle(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
        name: Oop,
        destination: Oop,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::ALLOCATION_LEASE)?;
        let (holder, depth) = {
            let tables = self.authority.read();
            let record = tables
                .allocation_lease(lease)
                .ok_or(VmError::Layout("a live allocation lease"))?;
            (record.holder, record.depth)
        };
        let packed = lease
            .pack()
            .ok_or(VmError::Layout("a packable lease index"))?;
        let mark = self.scratch.len();
        self.scratch.push(name);
        self.scratch.push(destination);
        let active = self.intern(heap, process, b"active")?;
        self.scratch.push(active);
        let handle = self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, al::SLOT_COUNT).with_tag(Tag::RUNTIME),
        );
        let (name, destination, active) = (
            self.scratch[mark],
            self.scratch[mark + 1],
            self.scratch[mark + 2],
        );
        self.scratch.truncate(mark);
        let handle = handle?;
        rt_set_slot(heap, handle, al::LEASE, small(packed))?;
        rt_set_slot(
            heap,
            handle,
            al::HOLDER,
            Oop::small_integer(holder.as_small()).unwrap_or(self.nil),
        )?;
        rt_set_slot(heap, handle, al::DESTINATION, destination)?;
        rt_set_slot(heap, handle, al::NAME, name)?;
        rt_set_slot(heap, handle, al::DEPTH, small(i64::from(depth)))?;
        rt_set_slot(heap, handle, al::STATE, active)?;
        self.ledger.set_lease_handle(lease, handle);
        Ok(handle)
    }

    /// Resolves the corpus `AllocationRequest` value `request` (`mt_core::layout::
    /// allocation_request`, read by position as the plan resolver reads a `CapturePlan`; ADR-018
    /// B.1) for the designated holder `holder`: the tables' request — a destination region from
    /// its `RegionDescriptor`, or a source lease from its `AllocationLease` handle, with the
    /// requested depth and quota — and the Symbol naming the lease in the plan, which the caller
    /// keeps rooted (names are unique within a plan, C.1: the caller's check). A malformed request
    /// is `InvalidArgument`; a source handle whose lease its holder returned is `OwnershipError`.
    /// Reads only the request's own fields (a value) and the handle's runtime slots; validates
    /// nothing about authority, which acceptance does (C.1).
    pub fn resolve_allocation_request(
        &self,
        heap: &Heap,
        holder: Pid,
        request: Oop,
    ) -> Result<(AllocationGrantRequest, Oop), AllocationRefusal> {
        use mt_authority::AllocationRefusalKind as K;
        use mt_core::layout::{allocation_request as ar, region_descriptor_object as rd};
        let malformed = |reason| AllocationRefusal {
            kind: K::InvalidArgument,
            request: 0,
            reason,
        };
        if !self.is_instance_of_well_known(heap, request, well_known_classes::ALLOCATION_REQUEST)
            || heap.len(request) < ar::SLOT_COUNT
        {
            return Err(malformed(
                "an allocation plan entry is an AllocationRequest",
            ));
        }
        let field = |i| rt_slot(heap, request, i).unwrap_or(Oop::NULL);
        let nil = self.nil;
        let name = field(ar::NAME);
        if !self.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL) {
            return Err(malformed("an allocation request is named by a Symbol"));
        }
        let number = |oop: Oop| -> Result<Option<i64>, AllocationRefusal> {
            if oop == nil || oop.is_null() {
                return Ok(None);
            }
            match oop.small_integer_value() {
                Some(n) if n >= 0 => Ok(Some(n)),
                _ => Err(malformed(
                    "a depth or a quota is a non-negative Integer or nil",
                )),
            }
        };
        let depth = number(field(ar::DEPTH))?;
        let quota = number(field(ar::QUOTA))?;
        let destination = field(ar::DESTINATION);
        let source = field(ar::SOURCE);
        let mut resolved = if destination != nil && !destination.is_null() {
            let id = (heap.len(destination) > rd::REGION_ID)
                .then(|| rt_slot(heap, destination, rd::REGION_ID).ok())
                .flatten()
                .and_then(|id| id.small_integer_value())
                .and_then(|id| u32::try_from(id).ok())
                .ok_or(malformed("the destination is a RegionDescriptor"))?;
            AllocationGrantRequest::into(holder, mt_authority::RegionId(id))
        } else {
            let handle = self.allocation_lease_of(heap, source).ok_or(malformed(
                "a request names a destination or a source AllocationLease",
            ))?;
            let lease = handle.lease.ok_or(AllocationRefusal {
                kind: K::Category(mt_core::ErrorCategory::OwnershipError),
                request: 0,
                reason: "the source allocation lease has returned (§4.22.3)",
            })?;
            AllocationGrantRequest::from_lease(holder, lease)
        };
        resolved.depth = depth.map(|d| u32::try_from(d).unwrap_or(u32::MAX));
        resolved.quota = quota.map(|q| q as u64);
        Ok((resolved, name))
    }

    /// What `oop` names as an `AllocationLease` handle, or `None` when it is not one.
    pub fn allocation_lease_of(&self, heap: &Heap, oop: Oop) -> Option<LeaseHandle> {
        if !oop.is_reference()
            || !self.is_instance_of_well_known(heap, oop, well_known_classes::ALLOCATION_LEASE)
            || heap.len(oop) < al::SLOT_COUNT
        {
            return None;
        }
        let lease = rt_slot(heap, oop, al::LEASE)
            .ok()?
            .small_integer_value()
            .and_then(LeaseIdx::unpack);
        let holder = Pid::from_small(rt_int(heap, oop, al::HOLDER).ok()?)?;
        Some(LeaseHandle { lease, holder })
    }

    /// The selection of the allocation lease `handle` names for `process` (ADR-018 C.2;
    /// §4.21.4: "the lease must remain live and authorize the invoking execution"): its fresh
    /// subdivision of the destination, the lease and the lease carrying its tree's quota. `Err`
    /// with the category to signal: `OwnershipError` unless the lease lives and the process is
    /// its designated holder holding it in its context (a copied or retained lease is unusable
    /// by anyone else, F-34.3-160), `RegionSealed` for a sealed destination (§4.22.10,
    /// F-34.3-172).
    pub fn allocation_lease_selection(
        &self,
        process: &Process,
        handle: LeaseHandle,
    ) -> Result<Selection, mt_core::ErrorCategory> {
        use mt_core::ErrorCategory::{OwnershipError, RegionSealed};
        let Some(lease) = handle.lease else {
            return Err(OwnershipError);
        };
        let tables = self.authority.read();
        let Some(record) = tables.allocation_lease(lease) else {
            return Err(OwnershipError);
        };
        if record.holder.0 != process.pid
            || handle.holder.0 != process.pid
            || !process.authority.leases.contains(&lease)
        {
            return Err(OwnershipError);
        }
        if tables
            .region(record.region)
            .is_none_or(|r| r.sealed.is_some())
        {
            return Err(RegionSealed);
        }
        Ok(Selection {
            region: record.region,
            subdivision: record.fresh,
            lease: Some(lease),
            quota: record.quota,
        })
    }

    /// The tag of an object the runtime creates for the execution itself (ADR-018 C.2): a
    /// closure, an exception it signals, the `Message` of a `doesNotUnderstand:`, a capture
    /// template, a region's capability objects, a value it completes at once. Always the home
    /// region's ([`home_tag`](Self::home_tag)), whatever allocation domain is selected, so that
    /// nothing holding the process's private state becomes destination-owned under a lease and
    /// no such object is charged to a lease's quota.
    pub fn runtime_tag(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        self.home_tag(process)
    }

    /// Whether the class object `class` is `Exception` or one of its subclasses.
    pub fn is_exception_class(&self, heap: &Heap, class: Oop) -> bool {
        let Some(exception) = self
            .well_known_class(well_known_classes::EXCEPTION)
            .and_then(|index| self.class_object(heap, index).ok())
        else {
            return false;
        };
        let mut at = class;
        for _ in 0..256 {
            if at == exception {
                return true;
            }
            match rt_slot(heap, at, mt_core::layout::class_object::SUPERCLASS) {
                Ok(superclass) if superclass.is_reference() && superclass != self.nil => {
                    at = superclass;
                }
                _ => return false,
            }
        }
        false
    }

    /// The tag of a new instance of the class object `class` the program asks for (`basicNew`,
    /// `basicNew:`): [`alloc_tag`](Self::alloc_tag)'s — fresh storage under a selected lease
    /// (§4.21.4: constructors included, F-34.3-094) — except for an exception, which takes the
    /// home region's under a lease ([`runtime_tag`](Self::runtime_tag)): signalling records the
    /// signalling `Context` in it (§19.11.1), process-private state that must never become
    /// destination-owned (ADR-018 C.2), and whose store into fresh storage the barrier refuses
    /// (B.4 step 5) — so an exception created inside `allocateDuring:` signals as any other.
    pub fn instance_tag(
        &self,
        heap: &Heap,
        process: &mut Process,
        class: Oop,
    ) -> Result<Tag, AllocFault> {
        if process
            .authority
            .alloc_stack
            .last()
            .is_some_and(|s| s.lease.is_some())
            && self.is_exception_class(heap, class)
        {
            return self.runtime_tag(process);
        }
        self.alloc_tag(process)
    }

    /// How a primitive fills an object it allocates now with [`alloc_tag`](Self::alloc_tag)
    /// (ADR-018 C.3): [`Resolution::Plain`] unless an allocation lease is selected, in which case
    /// the object is fresh storage the destination owns from allocation on and every reference
    /// stored into it must pass `Recipient::Owner` of the destination's domain
    /// ([`Resolution::ValidateStores`]), as a bytecode store under a lease does (B.4 step 5).
    pub fn fill_rule(&self, process: &Process) -> Resolution {
        match process.authority.alloc_stack.last() {
            Some(Selection {
                lease: Some(_),
                region,
                ..
            }) => match self.authority.read().region(*region) {
                Some(record) => Resolution::ValidateStores(record.domain),
                None => Resolution::Plain,
            },
            _ => Resolution::Plain,
        }
    }

    /// Stores `value` into slot `index` of `object`, an object the primitive allocated under
    /// `rule` ([`fill_rule`](Self::fill_rule)), with the trusted accessor after validating the
    /// reference when the rule says so (ADR-018 C.3): an inadmissible reference ends the
    /// primitive with [`VmError::FillRefused`], which the send signals as `BoundaryViolation`,
    /// before the store.
    pub fn fill_slot(
        &self,
        heap: &mut Heap,
        rule: Resolution,
        object: Oop,
        index: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        if let Resolution::ValidateStores(_) = rule
            && let Err(mt_authority::AccessFault::Boundary(violation)) =
                validate_store(&self.authority, heap, rule, value)
        {
            return Err(VmError::FillRefused(violation));
        }
        rt_set_slot(heap, object, index, value)
    }
}

/// `AllocationDomain class >> privateSelect:` with an `AllocationLease` (ADR-018 C.2; §4.21.4):
/// the lease becomes the process's default allocation domain when it lives and the process is
/// its designated holder; `OwnershipError` otherwise (§7.5, F-34.3-160), `RegionSealed` for a
/// sealed destination (F-34.3-172), both before any effect.
pub(crate) fn select_lease(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    handle: LeaseHandle,
) -> Result<crate::PrimResult, VmError> {
    use crate::placeholders::global_names;
    let selection = match interp.allocation_lease_selection(process, handle) {
        Ok(selection) => selection,
        Err(mt_core::ErrorCategory::RegionSealed) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::REGION_SEALED,
                "a transfer unit seals the lease's destination: no allocation into it (§4.22.10)",
            );
        }
        Err(_) => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::OWNERSHIP_ERROR,
                "only the designated holder of a live allocation lease may select it (§4.21.4)",
            );
        }
    };
    // The holder keeps a ResourceExhausted reserved while it allocates under a lease (C.6): one
    // allocation now, in its home region, before anything it allocates can fail. A heap too full
    // for it does not refuse the selection: the reserve is retried after the next allocation.
    let _ = interp.reserve_exhaustion(heap, process);
    process.authority.set_selection(Some(selection));
    let authority = call.arg(process, 0);
    match process.alloc_authorities.last_mut() {
        Some(top) => *top = authority,
        None => process.alloc_authorities.push(authority),
    }
    interp.epoch_store_hook(0);
    Ok(crate::PrimResult::Return(call.receiver(process)))
}

/// The words an allocation takes in the heap — its header and its body — which a lease's quota
/// counts (ADR-018 C.6).
fn request_words(request: &AllocRequest) -> u64 {
    let body = match request.format {
        mt_core::Format::Bytes => request.len.div_ceil(8),
        _ => request.len,
    };
    (mt_heap::HEADER_WORDS + body) as u64
}

impl Interpreter {
    /// How a primitive's `Err` ends the send (ADR-018 C.3, C.6): an error the allocation path
    /// makes an exception of the allocating process — a fill of fresh storage that refused a
    /// reference ([`VmError::FillRefused`], `BoundaryViolation`) — is signalled at the send, the
    /// primitive's receiver and arguments dropped and the resumption value, if any, becoming the
    /// send's value, exactly as the primitive's own failure path signals; every other error stays
    /// fatal (`Step::Error`). A primitive that pushed frames before failing (`frames` is the count
    /// it started with) is not resumed from its middle: its error stays fatal.
    pub(crate) fn primitive_error(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        base: usize,
        frames: usize,
        error: VmError,
    ) -> crate::Step {
        if process.frames.len() != frames || base == 0 {
            return crate::Step::Error(error);
        }
        match error {
            VmError::FillRefused(violation) => {
                process.stack.truncate(base - 1);
                self.signal_well_known(
                    heap,
                    process,
                    well_known_classes::BOUNDARY_VIOLATION,
                    violation.describe(),
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // C.6: exhaustion under a lease is an exception of the allocating process, which
            // unwinds, runs its cleanups and settles as for any failure (§27.6.1).
            VmError::AllocFault(fault) => {
                process.stack.truncate(base - 1);
                let reserved = match fault {
                    AllocFault::HeapExhausted => {
                        std::mem::replace(&mut process.reserved_exhaustion, Oop::NULL)
                    }
                    AllocFault::QuotaExceeded | AllocFault::TagSpaceExhausted => Oop::NULL,
                };
                if reserved.is_null() {
                    // A quota leaves the heap free: the exception is allocated in the home
                    // region (C.2), which the runtime's exceptions always are.
                    let message = match fault {
                        AllocFault::QuotaExceeded => {
                            "the allocation lease tree's quota is spent (ADR-018 C.6)"
                        }
                        AllocFault::HeapExhausted => {
                            "the heap refused an allocation under an allocation lease (ADR-018 C.6)"
                        }
                        AllocFault::TagSpaceExhausted => "the tag space is exhausted (ADR-018 G.3)",
                    };
                    return self.signal_well_known(
                        heap,
                        process,
                        well_known_classes::RESOURCE_EXHAUSTED,
                        message,
                        mt_process::FaultCompletion::PushValue,
                    );
                }
                self.signal_existing(
                    heap,
                    process,
                    reserved,
                    mt_process::FaultCompletion::PushValue,
                )
            }
            other => crate::Step::Error(other),
        }
    }

    /// The lease branch of [`Interpreter::alloc`] (ADR-018 C.6): an allocation the program makes
    /// under the selected allocation lease `selection`. Its words — header and body — are charged
    /// to the tree's quota first, when the tree has one (`QuotaExceeded`, nothing charged and
    /// nothing allocated, when the counter cannot cover them); a refusal by the heap gives the
    /// charge back and is `HeapExhausted`. Both are exceptions of the allocating process
    /// ([`primitive_error`](Self::primitive_error)), never fatal. After a successful allocation a
    /// holder that has used its reserved `ResourceExhausted` gets a new one (C.6: "replenished
    /// after use"), allocated in the home region with the new object rooted meanwhile.
    pub(crate) fn alloc_under_lease(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: AllocRequest,
        selection: Selection,
    ) -> Result<Oop, VmError> {
        let words = request_words(&request);
        if let Some(root) = selection.quota
            && !self.ledger.charge_quota(root, words)
        {
            return Err(AllocFault::QuotaExceeded.into());
        }
        let worker = self.worker;
        let allocated = {
            let mut roots: [&mut dyn mt_heap::Roots; 2] = [process, self];
            heap.allocator(worker, &mut roots).alloc(request)
        };
        let object = match allocated {
            Ok(object) => object,
            Err(mt_heap::AllocError::NoSuchClass(class)) => {
                return Err(mt_heap::AllocError::NoSuchClass(class).into());
            }
            Err(_) => {
                if let Some(root) = selection.quota {
                    self.ledger.refund_quota(root, words);
                }
                return Err(AllocFault::HeapExhausted.into());
            }
        };
        if process.reserved_exhaustion.is_null() {
            let mark = self.scratch.len();
            self.scratch.push(object);
            // A failure to replenish leaves the holder without a reserved instance until a
            // later allocation succeeds; the exception is then allocated when it is signalled.
            let _ = self.reserve_exhaustion(heap, process);
            let object = self.scratch[mark];
            self.scratch.truncate(mark);
            return Ok(object);
        }
        Ok(object)
    }

    /// Gives `process` its reserved `ResourceExhausted` when it holds none (ADR-018 C.6,
    /// §27.6.5): allocated in its home region, before it can need it.
    pub fn reserve_exhaustion(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<(), VmError> {
        if !process.reserved_exhaustion.is_null() {
            return Ok(());
        }
        let class = self.require_class(well_known_classes::RESOURCE_EXHAUSTED)?;
        let exception = self.new_exception(
            heap,
            process,
            class,
            "the heap refused an allocation under an allocation lease (ADR-018 C.6)",
        )?;
        process.reserved_exhaustion = exception;
        Ok(())
    }
}

/// The `leaseState` primitive for an `AllocationLease` (ADR-018 B.2, C.5; §4.22.12.3), by
/// selector: `isReturned` — whether the lease's grant is gone —, `destination` — the destination
/// region's `RegionDescriptor` —, `remainingRedelegationDepth` — the accepted remaining depth of a
/// live lease. The designated holder only (`OwnershipError`, §7.5); a returned lease has no depth
/// to answer (`OwnershipError`).
pub(crate) fn lease_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    handle: LeaseHandle,
) -> Result<crate::PrimResult, VmError> {
    use crate::runtime::symbol_is;
    if handle.holder.0 != process.pid {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            "only the designated holder may use an allocation lease (§7.5)",
        );
    }
    let depth = handle.lease.and_then(|lease| {
        interp
            .authority
            .read()
            .allocation_lease(lease)
            .map(|record| record.depth)
    });
    let selector = call.selector(interp);
    if symbol_is(heap, selector, b"isReturned") {
        return Ok(crate::PrimResult::Return(interp.boolean(depth.is_none())));
    }
    if symbol_is(heap, selector, b"destination") {
        return Ok(crate::PrimResult::Return(rt_slot(
            heap,
            call.receiver(process),
            al::DESTINATION,
        )?));
    }
    if symbol_is(heap, selector, b"remainingRedelegationDepth") {
        return match depth {
            Some(depth) => Ok(crate::PrimResult::Return(small(i64::from(depth)))),
            None => interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::OWNERSHIP_ERROR,
                "the allocation lease has returned: it has no remaining depth (§4.22.12.3)",
            ),
        };
    }
    Ok(crate::PrimResult::Fail)
}

/// The `leaseReturn` primitive for an `AllocationLease` (ADR-018 B.6; §4.16.1, §4.21.9): the
/// designated holder's explicit return (`OwnershipError` for anyone else). A lease the caller has
/// selected as its allocation domain is `BorrowConflict` — the binding ends first. The return
/// arrives at `#leaseReturnBeforeAcceptance`, makes the ledger record `Returning` (no new
/// redelegation) and, while a lease issued beneath it lives, waits for it (`WaitReason::Lease`)
/// with cancellation masked from the moment the return began until it ends (§4.16.1: "once return
/// begins, cancellation cannot abandon it"); then the grant goes and the lease consolidates into
/// its issuer's, or into the destination (C.4), allocation-free. The holder's caches are flushed,
/// the lease leaves its context and the handle reads returned (`LEASE` nil, `STATE`
/// `#returned`); the return arrives at `#leaseReturned`. A second return is a no-op.
pub(crate) fn lease_return(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    handle: LeaseHandle,
) -> Result<crate::PrimResult, VmError> {
    use crate::LeaseReturn;
    use crate::placeholders::global_names;
    if handle.holder.0 != process.pid {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            "only the designated holder may return an allocation lease (§4.16.1)",
        );
    }
    let receiver = call.receiver(process);
    let Some(lease) = handle.lease else {
        return Ok(crate::PrimResult::Return(receiver));
    };
    if process
        .authority
        .alloc_stack
        .iter()
        .any(|s| s.lease == Some(lease))
    {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::BORROW_CONFLICT,
            "an allocation lease selected as the allocation domain cannot return: the binding ends first (ADR-018 B.6)",
        );
    }
    let state = interp.ledger.lease(lease).map(|info| info.state);
    let resuming = state == Some(mt_ledger::LeaseState::Returning);
    if state == Some(mt_ledger::LeaseState::Active)
        && let Some(out) =
            interp.runtime_checkpoint(heap, process, call, "leaseReturnBeforeAcceptance", true)
    {
        return out;
    }
    // A step answers Wait while a lease issued beneath this one lives, Returned (or
    // AlreadyReturned, for a return another step completed) once it is done.
    while let LeaseReturn::Wait(_) = interp.return_lease(lease) {
        if !resuming {
            // Once the return began it cannot be abandoned (§4.16.1): the mask stays raised
            // across the wait and every re-execution until the return ends.
            process.cancel.mask_depth += 1;
        }
        if interp.ledger.push_lease_waiter(lease, Pid(process.pid)) {
            return Ok(crate::PrimResult::Park(mt_process::WaitReason::Lease(
                lease,
            )));
        }
        // Nothing lives beneath it any more: try again at once.
        if !resuming {
            process.cancel.mask_depth = process.cancel.mask_depth.saturating_sub(1);
        }
    }
    if resuming {
        process.cancel.mask_depth = process.cancel.mask_depth.saturating_sub(1);
    }
    // The holder's verdicts end with the lease (B.6: the returning holder flushes its caches).
    process.authority.flush();
    process.authority.leases.retain(|&l| l != lease);
    let receiver = call.receiver(process);
    rt_set_slot(heap, receiver, al::LEASE, interp.nil)?;
    if let Some(returned) = interp.symbol_named(heap, "returned") {
        rt_set_slot(heap, receiver, al::STATE, returned)?;
    }
    if let Some(out) = interp.runtime_checkpoint(heap, process, call, "leaseReturned", true) {
        return out;
    }
    Ok(crate::PrimResult::Return(call.receiver(process)))
}
