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
//! **A selected region** (§4.12.2; ADR-018's amendments for a region sealed, handed over or lent).
//! The process may seal the region it selected into a transfer unit, hand it over or lend it while
//! it is selected, and a shared region is lent by its manager, so each allocation the program
//! makes asks again, in one place (`Interpreter::selected_target`) and with one look at the tables:
//! refused before allocation while the region is sealed ([`AllocFault::RegionSealed`]), once it is no
//! longer the process's ([`AllocFault::RegionNotHeld`]) or while a grant over the whole region
//! excludes the process ([`AllocFault::RegionLent`]), the selection left in force, the exception
//! signalled at the send (`Interpreter::primitive_error`). An exception goes to the working domain
//! whatever is selected, and a value's construction storage does where the region refuses it, so a
//! refusal can be signalled and handled under the same selection.
//!
//! **Fills** (C.3, the amendment of ADR-002's trusted-write rule). Storage allocated under a live
//! fresh subdivision is the destination's from allocation on, so a primitive that fills an object
//! it allocated with `alloc_tag` validates each reference it stores while a lease is selected
//! ([`Interpreter::fill_rule`], [`Interpreter::fill_slot`]); a refused reference ends the primitive
//! with `BoundaryViolation` ([`crate::VmError::FillRefused`]) before the store.
//!
//! **Transactions** (ADR-019 C.11). Inside an attempt `allocationDomainSelect` runs (H.2:
//! transactional), reading a lease handle's runtime slots with trusted loads
//! ([`Interpreter::allocation_lease_of`]) and changing only the process's selection, which the
//! entry checkpoint restores (C.4); `basicNew` reads the class chain
//! ([`Interpreter::is_exception_class`]); and [`Interpreter::fill_slot`] stores into an object
//! the primitive has just allocated, which inside an attempt lies in its chunks. A plan's
//! allocation requests and their handles, `leaseState`, temporary footprints and their release
//! belong to operations refused inside an attempt (`Forbidden` or `Staged`) and run only outside
//! one.

use mt_authority::tm::{Decided, Decider, VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};
use mt_authority::{
    Access, AllocationGrantRequest, AllocationRefusal, AuthorityContext, Domain, FootprintId,
    FreshHolder, GrantRefusal, GrantRequest, Ground, Principal, RegionId, Resolution, Selection,
    TagSpaceExhausted, validate_store,
};
use mt_core::layout::{allocation_lease as al, well_known_classes};
use mt_core::{LeaseIdx, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{Holder, Issuer, LeaseInit, LeaseKind, Reservation};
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
    /// The lease, or `None` once its holder returned it explicitly (`LEASE` is `nil`) and for a
    /// default allocation lease.
    pub lease: Option<LeaseIdx>,
    /// The designated holder's pid.
    pub holder: Pid,
    /// Whether the handle is its holder's default allocation lease's (`KIND` `#default`,
    /// ADR-018 A9.4), which the tables know by its holder.
    pub default: bool,
}

/// Where an allocation the program makes goes ([`Interpreter::alloc_target`]; §4.12.2): the tag
/// the object carries, and what kind of storage that is, which decides how a primitive fills it
/// ([`Interpreter::fill_rule`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocTarget {
    /// The tag the object is allocated with.
    pub tag: Tag,
    /// What the storage is.
    domain: TargetDomain,
}

/// The kinds of storage an [`AllocTarget`] names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetDomain {
    /// The process's own: its default domain, or an owned region it holds.
    Own,
    /// A shared region of ordinary objects (ADR-019 J.2).
    Shared,
    /// Fresh storage of a selected allocation lease into this region (ADR-018 C.2).
    Lease(RegionId),
}

impl AllocTarget {
    /// Storage of the process's own, tagged `tag`.
    fn own(tag: Tag) -> AllocTarget {
        AllocTarget {
            tag,
            domain: TargetDomain::Own,
        }
    }

    /// Whether the storage is a shared region's of ordinary objects.
    pub(crate) fn is_shared(self) -> bool {
        self.domain == TargetDomain::Shared
    }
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

    /// [`validate_allocations`](Self::validate_allocations) for a plan an execution submits: inside
    /// a transaction `ground` takes what the verdict rests on (§3.4.1, §4.14.2;
    /// `mt_authority::Ground`), under the lock of the verdict: for the refused request, and for every
    /// one of an admitted plan, which the return of a borrow of its destination may have made
    /// possible. The grants that decide it come and go under the write lock, so the verdict stands.
    pub(crate) fn validate_allocations_on(
        &self,
        heap: &Heap,
        issuer: &AuthorityContext,
        allocations: &mut [AllocationGrantRequest],
        borrows: &[GrantRequest],
        ground: &mut Ground,
    ) -> Result<(), AllocationRefusal> {
        let tables = self.authority.read();
        let validated = tables.validate_allocations(issuer, allocations, borrows);
        if issuer.family.is_some() {
            let decided = match &validated {
                Ok(()) => &*allocations,
                Err(refusal) => allocations
                    .get(refusal.request)
                    .map_or(&[][..], std::slice::from_ref),
            };
            for request in decided {
                ground.join(tables.ground_of_allocation(self.authority.stripes(), heap, request));
            }
        }
        validated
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
    /// descendant-first) — whether it is delegable (A9.3) and, for an owner-issued request with
    /// a quota, the quota counter (C.6). Answers the leases. Cannot fail.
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
                    // ADR-020 H.2: transaction-local for a plan admitted inside a transaction.
                    class: request.class,
                    holder: holder(i),
                    holder_pid: request.holder,
                    issuer: issued_by,
                    footprint: request.fresh.map_or(u64::MAX, |f| u64::from(f.0)),
                    destination: request.region.map_or(u64::MAX, |r| r.0),
                    delegable: request.delegable,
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
    /// redelegation), the plan's `name` for it and its kind, `#explicit` or `#nondelegable`
    /// (A9.3). The handle becomes the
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
        let (holder, delegable) = {
            let tables = self.authority.read();
            let record = tables
                .allocation_lease(lease)
                .ok_or(VmError::Layout("a live allocation lease"))?;
            (record.holder, record.delegable)
        };
        let packed = lease
            .pack()
            .ok_or(VmError::Layout("a packable lease index"))?;
        let mark = self.scratch.len();
        self.scratch.push(name);
        self.scratch.push(destination);
        let active = self.intern(heap, process, b"active")?;
        self.scratch.push(active);
        let kind = self.intern(
            heap,
            process,
            if delegable {
                b"explicit"
            } else {
                b"nondelegable"
            },
        )?;
        self.scratch.push(kind);
        let handle = self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, al::SLOT_COUNT).with_tag(Tag::RUNTIME),
        );
        let (name, destination, active, kind) = (
            self.scratch[mark],
            self.scratch[mark + 1],
            self.scratch[mark + 2],
            self.scratch[mark + 3],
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
        rt_set_slot(heap, handle, al::KIND, kind)?;
        rt_set_slot(heap, handle, al::STATE, active)?;
        self.ledger.set_lease_handle(lease, handle);
        Ok(handle)
    }

    /// Resolves the corpus `AllocationRequest` value `request` (`mt_core::layout::
    /// allocation_request`, read by position as the plan resolver reads a `CapturePlan`; ADR-018
    /// B.1) for the designated holder `holder`: the tables' request — a destination region from
    /// its `RegionDescriptor`, or a source lease from its `AllocationLease` handle, with its
    /// restriction (`#nondelegable`, A9.3) and quota — and the Symbol naming the lease in the plan,
    /// which the caller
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
        use mt_core::layout::allocation_request as ar;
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
        let mode = field(ar::MODE);
        let nondelegable = crate::runtime::symbol_is(heap, mode, b"nondelegable");
        if mode != nil && !mode.is_null() && !nondelegable {
            return Err(malformed(
                "an allocation request's mode is nil or #nondelegable (#private requests no lease)",
            ));
        }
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
                _ => Err(malformed("a quota is a non-negative Integer or nil")),
            }
        };
        let quota = number(field(ar::QUOTA))?;
        let destination = field(ar::DESTINATION);
        let source = field(ar::SOURCE);
        let mut resolved = if destination != nil && !destination.is_null() {
            // Slice WS-RG: a descriptor the runtime made. Before it any object of one slot was
            // read as one, and an Integer ended the run with a panic. A `SharedRegion` names its
            // region, which the acceptance refuses (`OwnershipError`) as it does its descriptor's.
            let shared = || crate::primitives::ownership::shared_region_of(self, heap, destination);
            let region = self
                .region_of_descriptor(heap, destination)
                .or_else(|| shared().ok().flatten())
                .ok_or(malformed("the destination is a RegionDescriptor"))?;
            AllocationGrantRequest::into(holder, region)
        } else {
            let handle = self.allocation_lease_of(heap, source).ok_or(malformed(
                "a request names a destination or a source AllocationLease",
            ))?;
            let lease = handle.lease.ok_or(AllocationRefusal {
                kind: K::Category(mt_core::ErrorCategory::OwnershipError),
                request: 0,
                reason: "the source allocation lease has returned",
            })?;
            AllocationGrantRequest::from_lease(holder, lease)
        };
        if nondelegable {
            resolved = resolved.nondelegable();
        }
        resolved.quota = quota.map(|q| q as u64);
        Ok((resolved, name))
    }

    /// What `oop` names as an `AllocationLease` handle, or `None` when it is not one.
    pub fn allocation_lease_of(&self, heap: &Heap, oop: Oop) -> Option<LeaseHandle> {
        // Slice WS-K34: the runtime's own handle (runtime-protected), never a look-alike.
        if !oop.is_reference()
            || !self.is_instance_of_well_known(heap, oop, well_known_classes::ALLOCATION_LEASE)
            || heap.len(oop) < al::SLOT_COUNT
            || heap.tag(oop) != Tag::RUNTIME
        {
            return None;
        }
        let lease = rt_slot(heap, oop, al::LEASE)
            .ok()?
            .small_integer_value()
            .and_then(LeaseIdx::unpack);
        let holder = Pid::from_small(rt_int(heap, oop, al::HOLDER).ok()?)?;
        let default = rt_slot(heap, oop, al::KIND)
            .is_ok_and(|kind| crate::runtime::symbol_is(heap, kind, b"default"));
        Some(LeaseHandle {
            lease,
            holder,
            default,
        })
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

    /// The tag of an object the runtime creates for the execution itself (ADR-018 C.2, A9.1): a
    /// closure, an exception it signals, the `Message` of a `doesNotUnderstand:`, a capture
    /// template, a region's capability objects, a value it completes at once. Always the
    /// process's default allocation domain's ([`default_tag`](Self::default_tag): a structured
    /// child's default allocation lease, the home region otherwise), whatever allocation domain
    /// is selected, so that nothing holding the process's private state becomes an explicit
    /// lease's destination's; the requests are marked
    /// ([`mt_heap::AllocRequest::for_runtime`]), so no such object is charged to a quota.
    pub fn runtime_tag(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        self.default_tag(process)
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

    /// Where an allocation the program makes now goes (§4.12.2; ADR-018 A.7): `process`'s default
    /// domain without a selection, and what `selected_target` decides under one.
    pub fn alloc_target(
        &self,
        heap: &Heap,
        process: &mut Process,
    ) -> Result<AllocTarget, AllocFault> {
        match process.authority.alloc_stack.last().copied() {
            None => Ok(AllocTarget::own(self.default_tag(process)?)),
            Some(selection) => self.selected_target(heap, process, selection),
        }
    }

    /// The one place that admits an allocation under a selection (§4.12.2, §4.17.1; ADR-018 A.7's
    /// amendment of slice WS-RG): every allocation the program makes asks it — [`alloc_tag`] and
    /// [`alloc_target`], [`instance_target`], the children's default domain
    /// (`children_default`) — and a refusal precedes the allocation and leaves the selection in
    /// force.
    ///
    /// - An explicit region: refused with [`AllocFault::RegionNotHeld`] unless it is still the
    ///   process's, or its actor's during a turn — the process may have sealed it and handed it
    ///   over while it was selected —, with [`AllocFault::RegionSealed`] while a transfer unit
    ///   seals it, and with [`AllocFault::RegionLent`] while a grant over the whole region excludes
    ///   it. One look at the tables, under their read lock. Nobody but the holder seals a region,
    ///   gives it away or lends it.
    /// - A shared region of ordinary objects (ADR-019 J.2): any holder allocates into it, and it is
    ///   never sealed; a grant over the whole region excludes an allocation whoever makes it. The
    ///   same one look.
    /// - An allocation lease, and the holder's own default lease selected again (A9.4): its fresh
    ///   subdivision's tag without a look — the lease was validated when it was selected, cannot
    ///   return while it is (B.6), and no seal reaches its destination while it lives (C.8). The
    ///   quota is charged where the size is known, in [`Interpreter::alloc`].
    ///
    /// [`alloc_tag`]: Self::alloc_tag
    /// [`alloc_target`]: Self::alloc_target
    /// [`instance_target`]: Self::instance_target
    pub(crate) fn selected_target(
        &self,
        heap: &Heap,
        process: &mut Process,
        selection: Selection,
    ) -> Result<AllocTarget, AllocFault> {
        let (target, lent) = self.selected_domain(process, selection)?;
        if target.is_shared()
            && process.attempt.is_none()
            && let Some(lease) = mt_authority::growth_asks_again()
        {
            return Err(AllocFault::RegionLent(
                mt_authority::AccessFault::Coordinate(lease),
            ));
        }
        if lent {
            self.growth_admitted(heap, process, selection.region)?;
        }
        if process.attempt.is_some() && selection.lease.is_none() {
            self.growth_in_view(heap, process, target)?;
        }
        Ok(target)
    }

    /// `selected_target` before the question of a grant: the domain the selection names, held and
    /// unsealed, and whether a live grant covers the whole region (`Region::lent_whole`, read from
    /// the record this looks at). What the children's default domain asks (`children_default`): a
    /// region lent as a whole is refused there by the acceptance's own check of the default lease
    /// against the live grants (`BorrowConflict`, §4.21.6), and children under a selected shared
    /// region allocate in their invoker's domain.
    pub(crate) fn selected_domain(
        &self,
        process: &Process,
        selection: Selection,
    ) -> Result<(AllocTarget, bool), AllocFault> {
        let tag = selection.tag();
        if selection.lease.is_some() {
            let domain = TargetDomain::Lease(selection.region);
            return Ok((AllocTarget { tag, domain }, false));
        }
        if process.authority.is_own_default(selection) {
            return Ok((AllocTarget::own(tag), false));
        }
        let tables = self.authority.read();
        let Some((record, stretches)) = tables.region_to_allocate_in(selection.region) else {
            return Err(AllocFault::RegionNotHeld);
        };
        let lent = record.lent_whole > 0;
        if record.domain == Domain::Shared {
            let domain = TargetDomain::Shared;
            return Ok((AllocTarget { tag, domain }, lent));
        }
        if !Principal::of(&process.authority).holds(record.domain) {
            return Err(AllocFault::RegionNotHeld);
        }
        if record.sealed.is_some() {
            return Err(AllocFault::RegionSealed);
        }
        // A region's number is never given again, and its stretches are never replaced.
        if self.stretches_of.get() != selection.region.0 {
            self.stretches_of.set(selection.region.0);
            *self.stretches.borrow_mut() = stretches.cloned();
        }
        Ok((AllocTarget::own(tag), lent))
    }

    /// Notes where `oop` lies, which the program has just allocated in the selected `region` by `request`. If that is
    /// an owned region, [`selected_domain`](Self::selected_domain) has answered the request's tag just before, and
    /// put the region's stretches at hand. What an attempt allocates may be discarded, so there nothing is
    /// noted from then on.
    #[inline]
    pub(crate) fn note_allocation(
        &mut self,
        heap: &Heap,
        process: &Process,
        region: RegionId,
        request: &AllocRequest,
        oop: Oop,
    ) {
        if self.stretches_of.get() != region.0 {
            return;
        }
        let Some(stretches) = self.stretches.get_mut() else {
            return;
        };
        if process.attempt.is_some() {
            stretches.give_up();
        } else {
            heap.note_in(stretches, oop, request_words(request) as usize);
        }
    }

    /// Whether the live grants over the whole of the selected `region` admit `process`'s
    /// allocation (§4.12.2 "Allocation into a lent region";
    /// [`mt_authority::AuthorityTables::growth_verdict`]), asked while there is such a grant. A
    /// closed child's verdict goes the way of an access's (ADR-020 D.3, J.3): one that a position
    /// preceding a candidate decides is its `Turn`, any other enters its witness.
    ///
    /// Inside a waiting-access selection an ordinary grant over a shared region is waited for and refuses
    /// nothing, unless the process or a structured ancestor holds one (§4.14.5 "Waiting allocation"): the
    /// answer is that of another transaction's grant, `Coordinate`, and
    /// [`allocation_waits`](Self::allocation_waits) has the primitive wait and begin again.
    #[cold]
    #[inline(never)]
    fn growth_admitted(
        &self,
        heap: &Heap,
        process: &mut Process,
        region: mt_authority::RegionId,
    ) -> Result<(), AllocFault> {
        use mt_authority::AccessFault;
        use mt_authority::tm::{VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};
        let (decided, root, ground) = {
            let tables = self.authority.read();
            let mut decided = tables.growth_verdict(&process.authority, region);
            if decided.verdict == Err(AccessFault::Suspended)
                && let Some(ancestry) = &process.authority.awaits
                && let Some(lease) = tables.growth_awaited(&process.authority, region, ancestry)
            {
                decided = Decided::new(Err(AccessFault::Coordinate(lease)), Decider::External);
            }
            let root = tables.region(region).map(|r| r.root_sub.tag());
            let ground = match (decided.verdict, decided.decider, root) {
                (
                    Err(AccessFault::Suspended | AccessFault::Ownership),
                    Decider::Own | Decider::External,
                    Some(root),
                ) if process.attempt.is_some() => {
                    tables.ground_of_tag(self.authority.stripes(), heap, root, Access::Write)
                }
                _ => Ground::default(),
            };
            (decided, root, ground)
        };
        if crate::local_grants::process_awaits_turn(process, decided.decider) {
            return Err(AllocFault::RegionLent(AccessFault::Turn));
        }
        if let Some(root) = root {
            crate::local_grants::record_verdict_of(
                process,
                VerdictEntry {
                    subject: VerdictSubject::Tag(root),
                    op: VerdictOp::Write,
                    verdict: match decided.verdict {
                        Ok(()) => VerdictOutcome::Admitted,
                        Err(fault) => VerdictOutcome::Fault(fault),
                    },
                    decider: decided.decider,
                },
            );
        }
        // §4.14.2: a transaction's refusal holds where the transaction is placed.
        crate::local_grants::place(self, heap, process, &ground)
            .map_err(|conflict| AllocFault::RegionLent(AccessFault::Conflict(conflict)))?;
        decided.verdict.map_err(AllocFault::RegionLent)
    }

    /// An attempt's allocation into the selected `target` was admitted (§3.4.1, §4.12.2, §4.14.2;
    /// ADR-019's amendment "Refusals and grants in an attempt's view").
    ///
    /// - Into a shared region: the object joins it when the attempt commits, so no grant over the
    ///   whole region may exclude it there. The state of the grants over the root is read with it.
    /// - Into an owned region: its owner alone lends it, and has no attempt open then, so only the
    ///   return of what was lent before can have admitted it. The view is extended past that
    ///   return, as for an access.
    #[cold]
    #[inline(never)]
    fn growth_in_view(
        &self,
        heap: &Heap,
        process: &mut Process,
        target: AllocTarget,
    ) -> Result<(), AllocFault> {
        let returned = match target.is_shared() {
            true => None,
            false => Some(
                self.authority
                    .read()
                    .returned_since(target.tag, Access::Write),
            ),
        };
        let Some(attempt) = process.attempt.as_deref_mut() else {
            return Ok(());
        };
        let tables = &self.authority;
        match returned {
            None => crate::transactions::admitted_growth(attempt, tables, heap, target.tag),
            Some(position) => crate::transactions::extended_past(attempt, tables, heap, position),
        }
        .map_err(|conflict| AllocFault::RegionLent(mt_authority::AccessFault::Conflict(conflict)))
    }

    /// Where a new instance of the class object `class` the program asks for goes (`basicNew`,
    /// `basicNew:`): [`alloc_target`](Self::alloc_target)'s answer — an owned region that admits
    /// it, a shared region, or fresh storage under a selected lease (§4.21.4: constructors
    /// included, F-34.3-094) —, but the working domain ([`runtime_tag`](Self::runtime_tag)) in two
    /// cases:
    ///
    /// - An exception, whatever is selected (§4.12.2, §4.14.5 "Execution-bound objects", §4.21.4):
    ///   its class decides, not who creates it, and the selected domain is not even asked. It
    ///   serves the execution that signals it: signalling records the signalling `Context` in it
    ///   (§19.11.1), which is never admissible in a shared region's object (ADR-019 J.4) nor in
    ///   fresh storage (ADR-018 B.4 step 5).
    /// - A value class's construction storage where the selected region is a shared one (ADR-019
    ///   J.2) or refuses the allocation: a completed value leaves the region anyway (§4.14.5:
    ///   "Values completed from construction storage in the region are deeply immutable and leave
    ///   it"), the binding does not override the rules of value construction (§4.12.2), and
    ///   construction storage that every holder of a reference could write while its completion
    ///   reads the fields and rewrites the header would be no construction storage.
    pub fn instance_target(
        &self,
        heap: &Heap,
        process: &mut Process,
        class: Oop,
    ) -> Result<AllocTarget, AllocFault> {
        let Some(selection) = process.authority.alloc_stack.last().copied() else {
            return Ok(AllocTarget::own(self.default_tag(process)?));
        };
        if self.is_exception_class(heap, class) {
            return Ok(AllocTarget::own(self.runtime_tag(process)?));
        }
        let refusal = match self.selected_target(heap, process, selection) {
            Ok(target) if !target.is_shared() => return Ok(target),
            admitted => admitted,
        };
        if self.is_value_class(heap, class) {
            return Ok(AllocTarget::own(self.runtime_tag(process)?));
        }
        refusal
    }

    /// Where a copy of `original` goes (`shallowCopy`): where a new instance of its class goes
    /// ([`instance_target`](Self::instance_target); §28.2), a copy of an exception being an
    /// exception (§4.14.5).
    pub fn copy_target(
        &self,
        heap: &Heap,
        process: &mut Process,
        original: Oop,
    ) -> Result<AllocTarget, VmError> {
        if !process.authority.has_selection() {
            return Ok(self.alloc_target(heap, process)?);
        }
        let class = self.class_object(heap, heap.class_index(original))?;
        Ok(self.instance_target(heap, process, class)?)
    }

    /// The destination of a copy that it has admitted already and whose read has waited since (§28.2, step 1;
    /// [`mt_process::CopyBegun::Admitted`]): the selected shared region, without the question of a grant, which
    /// comes once more at the acceptance.
    #[cold]
    pub(crate) fn destination_of_begun_copy(
        &self,
        process: &mut Process,
    ) -> Result<AllocTarget, AllocFault> {
        let selection = (process.authority.alloc_stack.last().copied())
            .expect("a copy that remembers its destination has one selected");
        Ok(self.selected_domain(process, selection)?.0)
    }

    /// Whether the class object `class` declares values (§1.7): its instances are construction
    /// storage until completed.
    fn is_value_class(&self, heap: &Heap, class: Oop) -> bool {
        self.class_index_of_class(heap, class)
            .ok()
            .and_then(|index| heap.classes().get(index))
            .is_some_and(|record| record.branch == mt_core::Branch::Value)
    }

    /// How a primitive fills an object it allocates into `target`
    /// ([`alloc_target`](Self::alloc_target); ADR-018 C.3): [`Resolution::Plain`] unless an
    /// allocation lease is selected, in which case the object is fresh storage the destination owns
    /// from allocation on and every reference stored into it must pass `Recipient::Owner` of the
    /// destination's domain ([`Resolution::ValidateStores`]), as a bytecode store under a lease
    /// does (B.4 step 5).
    ///
    /// Under a selected shared region of ordinary objects (ADR-019 J.2, J.4) the object belongs to
    /// the region from allocation on, so every reference stored into it must be admissible for
    /// repeated sharing ([`Resolution::Shared`], `Recipient::Shared`), as every store into one of
    /// the region's objects is. The fill itself stays the trusted store: the object is fresh, no
    /// other process can reach it before a later shared write publishes a reference to it, and
    /// inside an attempt it is the attempt's own allocation (J.7).
    pub fn fill_rule(&self, target: AllocTarget) -> Resolution {
        match target.domain {
            TargetDomain::Own => Resolution::Plain,
            TargetDomain::Shared => Resolution::Shared,
            TargetDomain::Lease(region) => match self.authority.read().region(region) {
                Some(record) => Resolution::ValidateStores(record.domain),
                None => Resolution::Plain,
            },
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
        if let Resolution::ValidateStores(_) | Resolution::Shared = rule
            && let Err(mt_authority::AccessFault::Boundary(violation)) =
                validate_store(&self.authority, heap, rule, heap.tag(object), value)
        {
            return Err(VmError::FillRefused(violation));
        }
        rt_set_slot(heap, object, index, value)
    }

    /// [`fill_slot`](Self::fill_slot) with the store's post-write half in form `F` (ADR-037 F.3;
    /// slice WS-Y4, the review RV-Y4's N3): `shallowCopy`'s fill in its mode's form —
    /// `Unengaged` [`fill_slot_unengaged`](Self::fill_slot_unengaged), `Engaged` the engaged
    /// store, `ByFlag` [`fill_slot`](Self::fill_slot).
    #[inline(always)]
    pub(crate) fn fill_slot_as<F: mt_heap::StoreForm>(
        &self,
        heap: &mut Heap,
        rule: Resolution,
        object: Oop,
        index: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => self.fill_slot_unengaged(heap, rule, object, index, value),
            mt_heap::LocalForm::Flag => self.fill_slot(heap, rule, object, index, value),
            mt_heap::LocalForm::On => {
                if let Resolution::ValidateStores(_) | Resolution::Shared = rule
                    && let Err(mt_authority::AccessFault::Boundary(violation)) =
                        validate_store(&self.authority, heap, rule, heap.tag(object), value)
                {
                    return Err(VmError::FillRefused(violation));
                }
                crate::runtime::rt_set_slot_as::<F>(heap, object, index, value)
            }
        }
    }

    /// [`fill_slot`](Self::fill_slot) with no test of the switch (`mt_heap::Unengaged`): the
    /// function `fill_slot` was before it, under the name of its form as WS-Y2's
    /// `materialise_unengaged`, so that `shallowCopy::<Plain>`'s listing is main's.
    #[doc(hidden)]
    pub fn fill_slot_unengaged(
        &self,
        heap: &mut Heap,
        rule: Resolution,
        object: Oop,
        index: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        if let Resolution::ValidateStores(_) | Resolution::Shared = rule
            && let Err(mt_authority::AccessFault::Boundary(violation)) =
                validate_store(&self.authority, heap, rule, heap.tag(object), value)
        {
            return Err(VmError::FillRefused(violation));
        }
        crate::runtime::rt_set_slot_as::<mt_heap::Unengaged>(heap, object, index, value)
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
    // The holder's own default allocation lease (A9.4): selected again inside another selection,
    // its fresh storage created now if it does not exist yet.
    if handle.default {
        let Some(default) = process
            .authority
            .default
            .filter(|_| handle.holder.0 == process.pid)
        else {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::OWNERSHIP_ERROR,
                "only the holder of a default allocation lease may select it",
            );
        };
        let tag = interp.default_tag(process)?;
        let selection = Selection {
            region: default.region,
            subdivision: mt_authority::SubdivisionId(tag.0),
            lease: None,
            quota: default.quota,
        };
        process.authority.set_selection(Some(selection));
        let authority = call.arg(process, 0);
        match process.alloc_authorities.last_mut() {
            Some(top) => *top = authority,
            None => process.alloc_authorities.push(authority),
        }
        return Ok(crate::PrimResult::Return(call.receiver(process)));
    }
    let selection = match interp.allocation_lease_selection(process, handle) {
        Ok(selection) => selection,
        Err(mt_core::ErrorCategory::RegionSealed) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::REGION_SEALED,
                "a transfer unit seals the lease's destination: no allocation into it",
            );
        }
        Err(_) => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::OWNERSHIP_ERROR,
                "only the designated holder of a live allocation lease may select it",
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
    Ok(crate::PrimResult::Return(call.receiver(process)))
}

/// The words an allocation takes in the heap — its header and its body — which a lease's quota
/// counts (ADR-018 C.6).
fn request_words(request: &AllocRequest) -> u64 {
    object_words(request.format, request.len)
}

/// The words of an object of `format` with `len` slots, bytes or words, its header included.
fn object_words(format: mt_core::Format, len: usize) -> u64 {
    let body = match format {
        mt_core::Format::Bytes => len.div_ceil(8),
        _ => len,
    };
    (mt_heap::HEADER_WORDS + body) as u64
}

/// The lease whose quota an allocation the program makes now with `tag` charges
/// (`Interpreter::alloc_unengaged`): the selection's, or without one the default lease's.
fn charged_quota(process: &Process, tag: Tag) -> Option<LeaseIdx> {
    match process.authority.alloc_stack.last() {
        Some(selection) if tag == selection.tag() => selection.quota,
        Some(_) => None,
        None => match process.authority.default {
            Some(mt_authority::DefaultLease {
                sub: Some(sub),
                quota,
                ..
            }) if tag == sub.tag() => quota,
            _ => None,
        },
    }
}

impl Interpreter {
    /// How the send waits when `error` is no refusal but an allocation into a selected region that
    /// only another transaction's grant over the whole region excludes (§4.16.6), or, inside a
    /// waiting-access selection, an ordinary one over a shared region (§4.14.5), or that a
    /// position preceding a candidate decides (ADR-020 J.3): the primitive parks or its attempt
    /// retries, as for an access (`primitives::fault`), its receiver and arguments in place, and
    /// is issued again from its start. `None` for every other error, which
    /// [`primitive_error`](Self::primitive_error) ends, and for a primitive that pushed frames
    /// (`frames` is the count it started with), which could not start again.
    #[cold]
    #[inline(never)]
    pub(crate) fn allocation_waits(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        frames: usize,
        error: VmError,
    ) -> Option<crate::PrimResult> {
        use mt_authority::AccessFault;
        let VmError::AllocFault(AllocFault::RegionLent(excluded)) = error else {
            return None;
        };
        if process.frames.len() != frames {
            return None;
        }
        match excluded {
            AccessFault::Coordinate(lease) => Some(self.park_on_local_grant(heap, process, lease)),
            AccessFault::Turn => Some(self.park_for_turn(process)),
            // The attempt could not be given a view that holds the allocation, or its refusal,
            // beside what it has read (§4.14.2, §16.3): it begins again.
            AccessFault::Conflict(conflict) => Some(self.retry_for(heap, process, conflict)),
            _ => None,
        }
    }

    /// How a primitive's `Err` ends the send (ADR-018 C.3, C.6): an error the allocation path
    /// makes an exception of the allocating process — a fill of fresh storage that refused a
    /// reference ([`VmError::FillRefused`], `BoundaryViolation`), a text of bytes that are none
    /// ([`VmError::NotText`], `ValueConstructionError`) — is signalled at the send, the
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
            // §1.9.1: the bytes come from an object that the program may still write. The process that
            // asks for a text or a Symbol of them gets what completing them itself would signal.
            VmError::NotText => {
                process.stack.truncate(base - 1);
                self.signal_named(
                    heap,
                    process,
                    crate::placeholders::global_names::VALUE_CONSTRUCTION_ERROR,
                    crate::NOT_TEXT,
                    mt_process::FaultCompletion::PushValue,
                )
                .unwrap_or(crate::Step::Error(error))
            }
            // §6.8.1, §6.8.11 (ADR-018 A9.1): a closure's representation grants no authority
            // over its creator's mutable cells.
            VmError::ForeignEnvironment => {
                process.stack.truncate(base - 1);
                self.signal_well_known(
                    heap,
                    process,
                    well_known_classes::OWNERSHIP_ERROR,
                    "a block created by another process whose environment holds a mutable cell cannot be evaluated here",
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // §6.8.11: its home belongs to another process, so no return could be legal (§5.4).
            VmError::ForeignReturn => {
                process.stack.truncate(base - 1);
                self.signal_well_known(
                    heap,
                    process,
                    well_known_classes::CANNOT_RETURN,
                    "a block created by another process that contains a non-local return cannot be evaluated here",
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // §4.21.9: the lease's grant ended with its return, over a settled descendant's block
            // in its storage as over every other survivor.
            VmError::ReturnedStorage => {
                process.stack.truncate(base - 1);
                self.signal_well_known(
                    heap,
                    process,
                    well_known_classes::OWNERSHIP_ERROR,
                    "the block lies in the fresh storage of an allocation lease this process has returned",
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // §4.12.2, §4.17.1 (slice WS-RG): an allocation into the selected region while a unit
            // seals it, or once it is no longer the execution's, is refused before allocation; the
            // selection stays. The runtime signals it, not the primitive's method body, whose own
            // exception and message text would be instantiated under the same selection. The
            // exception goes to the default domain (C.2).
            VmError::AllocFault(fault @ AllocFault::RegionSealed) => {
                process.stack.truncate(base - 1);
                self.signal_named(
                    heap,
                    process,
                    crate::placeholders::global_names::REGION_SEALED,
                    fault.message(),
                    mt_process::FaultCompletion::PushValue,
                )
                .unwrap_or(crate::Step::Error(error))
            }
            VmError::AllocFault(fault @ AllocFault::RegionNotHeld) => {
                process.stack.truncate(base - 1);
                self.signal_well_known(
                    heap,
                    process,
                    well_known_classes::OWNERSHIP_ERROR,
                    fault.message(),
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // §4.12.2, §4.15.6: an allocation a live grant over the whole selected region
            // excludes is a suspended access: `AccessSuspended` before allocation, the selection
            // left in force. A grant of the execution's own transaction excludes it as an access
            // (`OwnershipError`); another transaction's never gets here
            // ([`allocation_waits`](Self::allocation_waits)).
            VmError::AllocFault(fault @ AllocFault::RegionLent(excluded)) => {
                process.stack.truncate(base - 1);
                let class = if excluded == mt_authority::AccessFault::Suspended {
                    well_known_classes::ACCESS_SUSPENDED
                } else {
                    well_known_classes::OWNERSHIP_ERROR
                };
                self.signal_well_known(
                    heap,
                    process,
                    class,
                    fault.message(),
                    mt_process::FaultCompletion::PushValue,
                )
            }
            // C.6: exhaustion under a lease is an exception of the allocating process, which
            // unwinds, runs its cleanups and settles as for any failure (§27.6.1).
            VmError::AllocFault(fault) => {
                process.stack.truncate(base - 1);
                // A quota leaves the heap free: the exception is allocated in the home region
                // (C.2), which the runtime's exceptions always are.
                let reserved = if fault == AllocFault::HeapExhausted {
                    std::mem::replace(&mut process.reserved_exhaustion, Oop::NULL)
                } else {
                    Oop::NULL
                };
                if reserved.is_null() {
                    return self.signal_well_known(
                        heap,
                        process,
                        well_known_classes::RESOURCE_EXHAUSTED,
                        fault.message(),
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
            Err(error) => {
                if let Some(root) = selection.quota {
                    self.ledger.refund_quota(root, words);
                }
                // Nothing in the attempt may handle that the run is at its limit.
                return Err(match error {
                    mt_heap::AllocError::RunLimit => error.into(),
                    _ => AllocFault::HeapExhausted.into(),
                });
            }
        };
        // ADR-019 C.6: inside an attempt the charge is tentative too — the record keeps it, and a
        // discard credits it back, so internal retries and aborts never wear the lease down.
        if let Some(root) = selection.quota
            && let Some(attempt) = process.attempt.as_deref_mut()
            && !request.outside_attempt
        {
            attempt.quota.charge(root, words);
        }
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

    /// Gives back what allocating `object` charged to a lease's quota: the primitive that
    /// allocated it for the program refuses after the allocation — a store of or into the fresh
    /// storage is refused, or a read of what it copies meets a fault — and answers no object, and
    /// a refused allocation charges nothing (ADR-018 C.6; §28.2). Called before anything else is
    /// allocated or selected, so the quota is the one the allocation charged; inside an attempt
    /// the record of its charges gives the words back too, so that a discard does not credit them
    /// again. Nothing for an object that charged no quota. Allocates nothing.
    #[cold]
    pub(crate) fn refund_refused(&self, heap: &Heap, process: &mut Process, object: Oop) {
        let Some(root) = charged_quota(process, heap.tag(object)) else {
            return;
        };
        let words = object_words(heap.format(object), heap.len(object));
        self.ledger.refund_quota(root, words);
        if let Some(attempt) = process.attempt.as_deref_mut() {
            attempt.quota.take_back(root, words);
        }
    }

    /// Invalidates the temporary footprints `ids` a discarded attempt or layer established (ADR-020
    /// H.5; F-34.3-135; §4.23.8: "child or parent rollback invalidates affected temporary
    /// descriptors"; slice WS-A10.2): a family member's re-execution or abandonment, an
    /// `atomicNested:` layer's discard. Their records are freed, their ids answer invalid from
    /// then on and their issuing lease's return finds them gone. One write lock of the tables
    /// while there are any; allocation-free (a discard's `NoAllocZone`).
    pub(crate) fn invalidate_temporaries(&self, ids: &[FootprintId]) {
        if ids.is_empty() {
            return;
        }
        let mut tables = self.authority.write();
        for &id in ids {
            tables.forget_temporary(id);
        }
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
            "the heap refused an allocation under an allocation lease",
        )?;
        process.reserved_exhaustion = exception;
        Ok(())
    }
}

/// The `leaseState` primitive's selectors of an `AllocationLease` WS-A6's dispatch leaves to
/// WS-A8, after its holder check and its `isReturned`: `destination` — the destination region's
/// `RegionDescriptor` — and `isDelegable` — whether the lease may be redelegated (§4.22.2;
/// ADR-018 A9.3, which replaced `remainingRedelegationDepth`). Anything else fails into the method
/// body.
pub(crate) fn lease_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    handle: LeaseHandle,
) -> Result<crate::PrimResult, VmError> {
    use crate::runtime::symbol_is;
    let selector = call.selector(interp);
    if symbol_is(heap, selector, b"destination") {
        return Ok(crate::PrimResult::Return(rt_slot(
            heap,
            call.receiver(process),
            al::DESTINATION,
        )?));
    }
    if symbol_is(heap, selector, b"isDelegable") {
        // The handle's kind, which never changes (A9.3): a default lease is delegable.
        let kind = rt_slot(heap, call.receiver(process), al::KIND)?;
        let _ = handle;
        return Ok(crate::PrimResult::Return(interp.boolean(!symbol_is(
            heap,
            kind,
            b"nondelegable",
        ))));
    }
    Ok(crate::PrimResult::Fail)
}

/// Signals the exception of `category` from a primitive (receiver and arguments dropped, the
/// resumption value the send's value).
fn signal_category(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    category: mt_core::ErrorCategory,
    message: &str,
) -> Result<crate::PrimResult, VmError> {
    use mt_core::ErrorCategory as C;
    match category {
        C::OwnershipError => interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::OWNERSHIP_ERROR,
            message,
        ),
        C::ResourceFailure => interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            message,
        ),
        other => interp.signal_from_primitive(heap, process, call, other.name(), message),
    }
}

/// One parsed temporary-footprint specification: the first slot and the length in the grant
/// table's numbering (a named slot from `NAMED_SLOTS`), then the descriptor's 1-based `first` and
/// its `length`.
type TemporarySpan = (u32, u32, i64, i64);

/// Why the specifications of temporary footprints were not taken.
enum SpecificationRefusal {
    /// Refused: the category signalled and the exception's reason.
    Category(mt_core::ErrorCategory, &'static str),
    /// Reading them met a fault with an answer of its own ([`unread_specification`]), which
    /// `primitives::fault` gives.
    Fault(mt_authority::AccessFault),
}

/// The refusal of a specification that `fault` kept from being read: `OwnershipError` for want of
/// authority, the Array of specifications and a pair in it alike (§4.11.4: "missing or revoked
/// authority"), and `InvalidFootprint` with `malformed` where an element is not there. The other
/// faults say nothing about the specification. A conflict
/// is the attempt's own recovery and keeps its kind, never an exception a program can catch
/// (§16.5; ADR-019 B.6, ADR-020 E.1–E.3); another attempt's transaction-local grant, a transaction
/// that holds writes back (§16.8.2) and a candidate's turn are waited for (§4.16.6; ADR-020 J.3), a
/// guard ends a speculative attempt
/// (ADR-022 B.1), and an ordinary grant's suspension signals `AccessSuspended` (§4.15.6).
fn unread_specification(
    fault: mt_authority::AccessFault,
    malformed: &'static str,
) -> SpecificationRefusal {
    use mt_authority::AccessFault as F;
    use mt_core::ErrorCategory as C;
    match fault {
        F::Conflict(_) | F::Coordinate(_) | F::HeldBack(_) | F::Turn | F::Guard | F::Suspended => {
            SpecificationRefusal::Fault(fault)
        }
        F::NoSuchSlot => SpecificationRefusal::Category(C::InvalidFootprint, malformed),
        F::Ownership | F::Immutable | F::Boundary(_) | F::TransactionEffect(_) => {
            SpecificationRefusal::Category(C::OwnershipError, "the specifications cannot be read")
        }
    }
}

/// `AllocationLease >> temporaryDisjointRangesOf: anObject specifications: specs` and
/// `temporarySlotsOf: anObject indices: anArray` (`leaseTemporaryFootprints`, ADR-018 C.7;
/// §4.23.2–4.23.4): temporary footprints over an object of the lease's current fresh storage,
/// established all or none and answered as read-only `FootprintDescriptor`s — `#range`
/// descriptors for `{ first. count }` specifications (1-based indexed slots), `#slot`
/// descriptors for named reference slots (1-based, the `instVarAt:` numbering) — whose hidden
/// `LEASE` slot names the issuing lease. The specifications, and each pair, are an Array or an array
/// literal, asked by class: an Interval or a Point has slots too. The holder only, while the lease lives
/// (`OwnershipError`), and so is what the holder may not read of the specifications; a malformed
/// or out-of-range specification, overlapping ones, or an object
/// outside the lease's current fresh storage are `InvalidFootprint` (§4.23.3: a live descendant's
/// storage, a sibling's, the destination's members and private objects included); a live grant
/// over a requested slot `BorrowConflict`; reading the specifications in an attempt may retry it,
/// as any read does ([`unread_specification`]); exhaustion before establishment `ResourceExhausted`
/// (`(BeforeCompoundAcceptance, Admission | Application, TemporaryFootprint)`, row 1 of §27.6.10).
/// Creating descriptors lends nothing and suspends nothing (§4.23.4).
pub(crate) fn temporary_footprints(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
    handle: LeaseHandle,
) -> Result<crate::PrimResult, VmError> {
    use crate::placeholders::{footprint_descriptor_object as fd, global_names};
    use mt_core::ErrorCategory as C;
    use mt_core::{AllocationClass, FaultOperation, InjectionPoint};
    if handle.holder.0 != process.pid {
        return signal_category(
            interp,
            heap,
            process,
            call,
            C::OwnershipError,
            "only the designated holder of an allocation lease describes its fresh storage",
        );
    }
    let issuer = match (handle.default, handle.lease) {
        (true, _) => FreshHolder::Default(handle.holder),
        (false, Some(lease)) => FreshHolder::Lease(lease),
        (false, None) => {
            return signal_category(
                interp,
                heap,
                process,
                call,
                C::OwnershipError,
                "the allocation lease has returned",
            );
        }
    };
    let ranges = crate::runtime::symbol_is(
        heap,
        call.selector(interp),
        b"temporaryDisjointRangesOf:specifications:",
    );
    let object = call.arg(process, 0);
    let specs = call.arg(process, 1);
    let invalid =
        |reason: &'static str| SpecificationRefusal::Category(C::InvalidFootprint, reason);
    let parsed: Result<Vec<TemporarySpan>, SpecificationRefusal> = (|| {
        if !object.is_reference() || !heap.format(object).holds_oops() {
            return Err(invalid(
                "a temporary footprint describes reference slots of an object",
            ));
        }
        if !interp.is_array(heap, specs) {
            return Err(invalid("the specifications are an Array"));
        }
        let fixed = crate::primitives::declared_size(interp, heap, object);
        let named = crate::primitives::instance_size(heap, object);
        let indexed = interp.logical_len(heap, object).saturating_sub(named);
        let n = interp.logical_len(heap, specs);
        let elements = crate::primitives::read_arguments(interp, heap, process, specs, n)
            .map_err(|fault| unread_specification(fault, "the specifications are an Array"))?;
        let mut spans = Vec::with_capacity(n);
        for element in elements {
            if ranges {
                const PAIR: &str = "a range specification is { first. count }";
                if !interp.is_array(heap, element) {
                    return Err(invalid(PAIR));
                }
                // The authority over the pair is asked before its size; a third element is one too
                // many.
                let n = interp.logical_len(heap, element).min(3);
                let pair = crate::primitives::read_arguments(interp, heap, process, element, n)
                    .map_err(|fault| unread_specification(fault, PAIR))?;
                let &[first, count] = pair.as_slice() else {
                    return Err(invalid(PAIR));
                };
                let (Some(first), Some(count)) =
                    (first.small_integer_value(), count.small_integer_value())
                else {
                    return Err(invalid(PAIR));
                };
                if first < 1 || count < 0 || (first - 1 + count) as usize > indexed {
                    return Err(invalid("a range lies outside the object's indexed slots"));
                }
                spans.push(((first - 1) as u32, count as u32, first, count));
            } else {
                let Some(k) = element.small_integer_value() else {
                    return Err(invalid("a slot is named by its Integer index"));
                };
                if k < 1 || k as usize > fixed {
                    return Err(invalid("no such named slot (every location exists)"));
                }
                let class = heap.class_index(object);
                let slot = interp.slot_of_number(heap, class, (k - 1) as usize);
                spans.push((NAMED_SLOTS_U32 + slot as u32, 1, k, 1));
            }
        }
        Ok(spans)
    })();
    let parsed = match parsed {
        Ok(parsed) => parsed,
        Err(SpecificationRefusal::Category(category, reason)) => {
            return signal_category(interp, heap, process, call, category, reason);
        }
        Err(SpecificationRefusal::Fault(fault)) => {
            return Ok(crate::primitives::fault(interp, heap, process, call, fault));
        }
    };
    let spans: Vec<(u32, u32)> = parsed.iter().map(|&(f, l, _, _)| (f, l)).collect();
    let (tag, hash) = (heap.tag(object), heap.ident_hash(object));
    let checked = interp.authority.read().check_temporaries(
        &process.authority,
        issuer,
        object,
        tag,
        hash,
        &spans,
    );
    // ADR-020 D.3 (slice WS-A10.2): a lease operation's verdict, decided by the member's own
    // authority, enters a closed child's witness.
    crate::local_grants::record_verdict_of(
        process,
        VerdictEntry {
            subject: VerdictSubject::Tag(tag),
            op: VerdictOp::Lease,
            verdict: match checked {
                Ok(_) => VerdictOutcome::Admitted,
                Err(category) => VerdictOutcome::Refused(category),
            },
            decider: Decider::Own,
        },
    );
    if let Err(category) = checked {
        let reason = match category {
            C::InvalidFootprint => {
                "the object or the slots lie outside the lease's current fresh storage, or the slots overlap"
            }
            C::BorrowConflict => "a live grant covers a requested slot",
            _ => {
                "only the designated holder of a live allocation lease describes its fresh storage"
            }
        };
        return signal_category(interp, heap, process, call, category, reason);
    }
    // Row 1 of §27.6.10: nothing is established when the bookkeeping or the descriptors cannot be
    // secured.
    for class in [AllocationClass::Admission, AllocationClass::Application] {
        if interp
            .ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                class,
                FaultOperation::TemporaryFootprint,
            )
            .is_err()
        {
            return signal_category(
                interp,
                heap,
                process,
                call,
                C::ResourceFailure,
                "temporary footprint bookkeeping could not be allocated",
            );
        }
    }
    // The descriptors and the answer first — establishment cannot fail for want of them —,
    // rooted in the scratch holder across the allocations.
    let class = interp
        .global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
        .ok_or(VmError::MissingClass("FootprintDescriptor"))?;
    let mark = interp.scratch.len();
    let built = (|| -> Result<Resolution, VmError> {
        let kind = interp.intern(heap, process, if ranges { b"range" } else { b"slot" })?;
        interp.scratch.push(kind);
        let (answer, rule) = interp.new_array_to_fill(heap, process, parsed.len())?;
        interp.scratch.push(answer);
        for _ in 0..parsed.len() {
            let descriptor = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(class, fd::PLACEHOLDER_SLOT_COUNT).with_tag(Tag::RUNTIME),
            )?;
            interp.scratch.push(descriptor);
        }
        Ok(rule)
    })();
    let rule = match built {
        Ok(rule) => rule,
        Err(e) => {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    };
    // The acceptance point (§4.23.4): every descriptor established together, or none.
    let object = call.arg(process, 0);
    let established = interp.authority.write().establish_temporaries(
        &process.authority,
        issuer,
        object,
        tag,
        hash,
        &spans,
    );
    let ids = match established {
        Ok(ids) => ids,
        Err(category) => {
            interp.scratch.truncate(mark);
            return signal_category(
                interp,
                heap,
                process,
                call,
                category,
                "the temporary footprints could not be established",
            );
        }
    };
    // ADR-020 H.5 (F-34.3-135; slice WS-A10.2): inside a member's attempt the footprints are
    // attempt-local bookkeeping, invalidated at the discard of the attempt or layer that
    // established them (`Interpreter::invalidate_temporaries`) as well as at their lease's return.
    if let Some(attempt) = process.attempt.as_deref_mut() {
        attempt.temporaries.extend_from_slice(&ids);
    }
    // The hidden `LEASE` slot names the issuer: the packed lease index, or the holder's pid
    // negated for a default allocation lease (A9.4).
    let packed = small(match issuer {
        FreshHolder::Lease(lease) => lease
            .pack()
            .ok_or(VmError::Layout("a packable lease index"))?,
        FreshHolder::Default(holder) => -holder.as_small(),
    });
    let region = rt_slot(heap, call.receiver(process), al::DESTINATION)?;
    let nil = interp.nil;
    let (kind, answer) = (interp.scratch[mark], interp.scratch[mark + 1]);
    for (i, (&(_, _, first, length), id)) in parsed.iter().zip(&ids).enumerate() {
        let descriptor = interp.scratch[mark + 2 + i];
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_KIND, kind)?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_REGION, region)?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_TARGET, object)?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_FIRST, small(first))?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_LENGTH, small(length))?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_PARTS, nil)?;
        rt_set_slot(
            heap,
            descriptor,
            fd::PLACEHOLDER_FOOTPRINT_ID,
            small(id.0 as i64),
        )?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_LEASE, packed)?;
        rt_set_slot(heap, descriptor, fd::PLACEHOLDER_COVERED, nil)?;
        // A read-only identity object that grants nothing (§4.11.2, §4.23.4).
        heap.set_tag(descriptor, Tag::VALUE);
        if let Err(e) = interp.fill_slot(heap, rule, answer, i, descriptor) {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    interp.scratch.truncate(mark);
    Ok(crate::PrimResult::Return(answer))
}

/// `FootprintDescriptor >> release` (`footprintRelease`, ADR-018 C.7; §4.23.6): invalidates an
/// unused temporary footprint and frees its record, for the holder of its issuing lease.
/// `InvalidFootprint` for a registration or an invalid footprint, `OwnershipError` for anyone but
/// the holder, `BorrowConflict` while it is lent — a release never revokes an active borrow.
/// Answers the receiver.
pub(crate) fn footprint_release(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &crate::PrimCall,
) -> Result<crate::PrimResult, VmError> {
    use crate::placeholders::{footprint_descriptor_object as fd, global_names};
    let descriptor = call.receiver(process);
    if !descriptor.is_reference()
        || interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
            != heap.class_index_of(descriptor)
        || heap.len(descriptor) < fd::PLACEHOLDER_SLOT_COUNT
        // Slice WS-RG: a descriptor the runtime made (read-only), as `footprint_of` takes it.
        || heap.tag(descriptor) != mt_core::Tag::VALUE
    {
        return Ok(crate::PrimResult::Fail);
    }
    let Some(id) = rt_slot(heap, descriptor, fd::PLACEHOLDER_FOOTPRINT_ID)?
        .small_integer_value()
        .and_then(|id| u64::try_from(id).ok())
        .map(mt_authority::FootprintId)
    else {
        return Ok(crate::PrimResult::Fail);
    };
    let released = interp
        .authority
        .write()
        .release_temporary(&process.authority, id);
    match released {
        Ok(()) => Ok(crate::PrimResult::Return(call.receiver(process))),
        Err(category) => {
            let reason = match category {
                mt_core::ErrorCategory::BorrowConflict => {
                    "a lent temporary footprint cannot be released: a release never revokes an active borrow"
                }
                mt_core::ErrorCategory::OwnershipError => {
                    "only the holder of the issuing allocation lease releases a temporary footprint"
                }
                _ => "only a valid temporary footprint is released; a registration is unregistered",
            };
            signal_category(interp, heap, process, call, category, reason)
        }
    }
}

/// [`mt_authority::NAMED_SLOTS`]: where named slots begin in a range's slot numbers.
const NAMED_SLOTS_U32: u32 = mt_authority::NAMED_SLOTS;
