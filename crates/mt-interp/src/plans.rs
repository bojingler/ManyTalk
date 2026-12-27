//! The plans of structured operations (ADR-018 B.1, B.3, B.7, C.1, E.1; WS-F3.6): the borrow and
//! allocation requests of a fork's, a `forkAll:`'s, a collection's or a reduction's plan resolved
//! and validated for the operation's children or positions before any effect, reserved and
//! accepted with the operation all or none (§4.15.3, §4.21.3), and the lease handles of a
//! structured child's `ChildAuthority`.
//!
//! **The plan is read once** ([`own_plan`]; the amendment to B.3 of 2026-12-27). What a program hands
//! in may be changed by others while the operation runs. The operation begins by making it the
//! runtime's own; everything below reads that.
//!
//! **Resolution** ([`resolve_requests`], B.3 step 1). The plan's `borrowing` facet goes through
//! WS-A6's `Interpreter::resolve_borrows` with the operation's assignment (B.7's table), its
//! `allocating` facet through WS-A8's `Interpreter::resolve_allocation_request` once per child or
//! position and request (a lease per child, a lease per invocation: distinct fresh footprints,
//! §4.21.6), and the allocation requests are validated against the plan's borrows
//! (`validate_allocations`). A read-only footprint lent to every invocation of a collection or
//! reduction is one grant the operation holds — its pid block, `base .. base + n`, holds it
//! (`mt_authority::Grant::span`; the integrator's decision on WS-A6's first owner question) — so
//! a collection of any width takes one lease record for it; its invocations read under it but
//! hold no lease of their own, and it returns when the operation ends.
//!
//! **Order of the reservation's leases** (B.3 step 2): the operation's own grants, the per-child
//! or per-position borrows (request by request, holder by holder), the allocation requests, and
//! last the one record a sequential lending reuses (B.7). The acceptance installs and accepts
//! them in that order, so the reservation's pre-assigned indices name them.
//!
//! **Installation** ([`install_requests`], B.3 step 4, B.5): WS-A8's `install_plan`, all or none
//! under one write lock of the tables; when a grant covers shared storage, inside a world stop
//! that sets the storage's marks, so every other `SharedReference` writer is suspended.
//!
//! **The coverage** of a child's captures and inputs ([`Requests::coverage_of`], B.4): the
//! footprints the plan grants that child, the operation's read-only ones and a sequential
//! lending's footprint, each as `mt_authority::boundary::CoveredFootprint`s.
//!
//! **Handles** ([`Interpreter::plan_child_authority`], E.1): a `BorrowLease` per borrow and an
//! `AllocationLease` per allocation lease, made when the child materialises, after the
//! acceptance, so a heap that cannot hold them is the materialisation failure of row 2.
//!
//! **Transactions** (ADR-020 H.2, I.1, I.5, I.7, D.3; slice WS-A10.2). A collection's or a
//! reduction's plan admitted inside a transaction's attempt — the issuer's
//! `AuthorityContext::family` set — **grants transaction-locally**: every borrow and allocation
//! request is of class `GrantClass::TransactionLocal` of the issuer's transaction
//! ([`resolve_requests`]), held by its invocations (`Holder::Invocation(scope, i)`), so its
//! validation meets the pending counts the transaction does not outrank ([`Refusal::Pending`]: the
//! admitting attempt retries and waits for the count) and another transaction's grants
//! ([`Refusal::Coordinate`]: it retries and waits for the return). A closed child's admission
//! records the plan's verdict in its witness ([`resolve_requests_of`]). [`install_requests`]
//! installs the grants as outside, inside the quiescence round that advances the shared epoch and
//! flushes every cache for a shared region's footprint (I.7), and keeps the parent's frozen view
//! rooted across that round (it is the family's only once the family is founded); after the
//! acceptance each per-position grant records the position it is held for
//! ([`hold_for_positions`], the decider `Position` of D.3). Task scopes stay refused inside a
//! transaction (H.7). Children and positions materialise with no attempt attached to the worker
//! (B.8), so the trusted stores into a `ChildAuthority` and its lease handles keep `rt_set_slot`,
//! which a debug build holds to that.

use mt_authority::boundary::CoveredFootprint;
use mt_authority::{
    AccessFault, AllocationGrantRequest, AllocationRefusal, AllocationRefusalKind,
    AuthorityContext, Coverage, GrantRefusal, GrantRequest, Ground, LocalConflict,
};
use mt_core::layout::{
    allocation_lease as al, allocation_request as ar, borrow_lease as bl, borrow_request as br,
    child_authority, well_known_classes as w,
};
use mt_core::{ErrorCategory, LeaseIdx, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_ledger::{GrantClass, LeaseKind, PlanLease, Reservation};
use mt_process::Process;
use mt_process::family::FrozenView;

use crate::allocation::PlanRefusal;
use crate::primitives::{
    BorrowAssignment, BorrowRefusal, PlanVerdict, PrimCall, PrimResult, fault, read_arguments,
};
use crate::runtime::{rt_set_slot, rt_slot, small, symbol_is};
use crate::{Interpreter, VmError};

/// Why a structured operation's plan is refused, before any effect (ADR-018 B.3 step 1, J): the
/// exception to signal and its message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A global class by name: `InvalidArgument`, `InvalidCapture`.
    Named(&'static str, &'static str),
    /// A category of §4.11.4: `OwnershipError`, `InvalidFootprint`, `BorrowConflict`,
    /// `RegionSealed`, `ResourceExhausted` (`ResourceFailure`).
    Category(ErrorCategory, &'static str),
    /// No refusal (ADR-019 F.3; §4.16.6, "establishment of another borrow"; slice WS-A9.3): only
    /// another attempt's transaction-local grant, this lease, stands in the plan's way, so the
    /// establishment parks before acceptance and validates again from B.3's step 1 when the
    /// grant has returned ([`signal_refusal`] parks it; inside an attempt the attempt retries and
    /// waits at its retry point for the return, ADR-020 I.4).
    Coordinate(LeaseIdx),
    /// No refusal either (ADR-020 I.5; D35, question 5; slice WS-A10.2): a transaction-local
    /// request — a plan admitted inside a transaction — meets the pending count of this key,
    /// which an ordinary waiter or an older transaction holds: an internal conflict of the
    /// admitting attempt, which retries and waits for the count (`RetryWait::Pending`); a member
    /// that would wait dooms its transaction instead (I.4).
    Pending(mt_authority::PendingKey, mt_authority::FootprintId),
    /// No refusal either (§4.14.2, §16.3; ADR-019's amendment "Refusals and grants in an attempt's
    /// view"): the admitting attempt has read something that no longer holds where the plan is
    /// refused, and begins again.
    Conflict(mt_authority::tm::Conflict),
    /// Nor is this (§16.8.2; [`crate::progress`]): a transaction that conflicts keep discarding holds
    /// the establishment back, which parks before acceptance until its pause ends.
    HeldBack(mt_authority::precedence::Mark),
}

impl From<BorrowRefusal> for Refusal {
    fn from(refusal: BorrowRefusal) -> Refusal {
        match refusal {
            BorrowRefusal::InvalidArgument(reason) => Refusal::Named("InvalidArgument", reason),
            BorrowRefusal::InvalidCapture(reason) => Refusal::Named("InvalidCapture", reason),
            BorrowRefusal::InvalidFootprint(reason) => {
                Refusal::Category(ErrorCategory::InvalidFootprint, reason)
            }
            BorrowRefusal::Grant(refusal) => refusal.into(),
            BorrowRefusal::HeldBack(mark) => Refusal::HeldBack(mark),
        }
    }
}

impl From<GrantRefusal> for Refusal {
    fn from(refusal: GrantRefusal) -> Refusal {
        match refusal.local {
            // F.3: a request meets the transaction-local grants of other transactions; a pending
            // count (ADR-020 I.5) holds a transaction-local request alone — a plan admitted
            // inside a transaction (slice WS-A10.2).
            Some(LocalConflict::Grant(lease)) => Refusal::Coordinate(lease),
            Some(LocalConflict::Pending(key, footprint)) => Refusal::Pending(key, footprint),
            None => Refusal::Category(refusal.category, refusal.reason),
        }
    }
}

impl From<AllocationRefusal> for Refusal {
    fn from(refusal: AllocationRefusal) -> Refusal {
        match refusal.kind {
            AllocationRefusalKind::Category(category) => {
                Refusal::Category(category, refusal.reason)
            }
            AllocationRefusalKind::InvalidArgument => {
                Refusal::Named("InvalidArgument", refusal.reason)
            }
        }
    }
}

impl From<PlanRefusal> for Refusal {
    fn from(refusal: PlanRefusal) -> Refusal {
        match refusal {
            PlanRefusal::Borrow(refusal) => refusal.into(),
            PlanRefusal::Allocation(refusal) => refusal.into(),
        }
    }
}

/// Signals `refusal` from a primitive: receiver and arguments dropped, the resumption value the
/// send's value. A [`Refusal::Coordinate`] is no refusal: the primitive parks before any effect,
/// receiver and arguments in place, and the send is re-issued from its start when the
/// transaction-local grant has returned (ADR-019 F.3; `Interpreter::park_on_local_grant`).
pub(crate) fn signal_refusal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    refusal: Refusal,
) -> Result<PrimResult, VmError> {
    match refusal {
        Refusal::Coordinate(lease) => Ok(interp.park_on_local_grant(heap, process, lease)),
        Refusal::Conflict(conflict) => Ok(interp.retry_for(heap, process, conflict)),
        Refusal::HeldBack(mark) => Ok(interp.park_held_back(process, mark)),
        // ADR-020 I.5: only a transaction-local request meets a count, and only inside an attempt,
        // which retries and waits for it — a member dooms its transaction (`retry_attempt_for`).
        Refusal::Pending(key, footprint) if process.attempt.is_some() => {
            let wait = mt_process::RetryWait::Pending { key, footprint };
            Ok(PrimResult::Control(
                interp.retry_attempt(heap, process, wait),
            ))
        }
        Refusal::Pending(..) => interp.signal_from_primitive(
            heap,
            process,
            call,
            ErrorCategory::BorrowConflict.name(),
            "a pending count holds the footprint back (§4.16.6, Progress)",
        ),
        Refusal::Named(class, message) => {
            interp.signal_from_primitive(heap, process, call, class, message)
        }
        Refusal::Category(ErrorCategory::OwnershipError, message) => interp
            .signal_well_known_from_primitive(heap, process, call, w::OWNERSHIP_ERROR, message),
        Refusal::Category(ErrorCategory::ResourceFailure, message) => interp
            .signal_well_known_from_primitive(heap, process, call, w::RESOURCE_EXHAUSTED, message),
        Refusal::Category(category, message) => {
            interp.signal_from_primitive(heap, process, call, category.name(), message)
        }
    }
}

/// What a place in a plan holds, as far as the runtime reads into it ([`own_plan`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The plan itself: an Array of names, or a `CapturePlan`.
    Plan,
    /// A facet: an Array of borrow or allocation requests.
    Requests,
    /// A `BorrowRequest` or an `AllocationRequest`.
    Request,
    /// An Array whose elements are taken as they are: names, or the footprints of an `exclusiveEach:`.
    Elements,
    /// Anything else. The runtime judges it by its identity or its tag, and only the runtime makes
    /// what it reads there: a descriptor, a lease handle, an answer plan.
    Taken,
}

/// What the slot of an index holds.
type Holds = fn(usize) -> Part;

impl Part {
    /// How many slots of `oop`, which is in this place, are read, and what each holds; `None` where
    /// `oop` is not read into.
    fn inside(self, interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<(usize, Holds)> {
        use crate::capture::capture_plan::{ALLOCATING, BORROWING, SNAPSHOTTING, SUPERVISED};
        let of_class = |k| interp.is_instance_of_well_known(heap, oop, k);
        if interp.is_array(heap, oop) {
            let elements: Holds = match self {
                Part::Plan | Part::Elements => |_| Part::Taken,
                Part::Requests => |_| Part::Request,
                Part::Request | Part::Taken => return None,
            };
            return Some((interp.logical_len(heap, oop), elements));
        }
        let fields: Holds = match self {
            Part::Plan
                if oop.is_reference()
                    && heap.class_index_of(oop).is_some()
                    && heap.class_index_of(oop) == interp.global_class(heap, "CapturePlan")
                    && heap.len(oop) > SUPERVISED =>
            {
                |i| match i {
                    SNAPSHOTTING => Part::Elements,
                    BORROWING | ALLOCATING => Part::Requests,
                    _ => Part::Taken,
                }
            }
            Part::Request if of_class(w::BORROW_REQUEST) => |i| match i {
                br::FOOTPRINT => Part::Elements,
                _ => Part::Taken,
            },
            Part::Request if of_class(w::ALLOCATION_REQUEST) => |_| Part::Taken,
            _ => return None,
        };
        Some((heap.len(oop), fields))
    }

    /// Whether nobody can change what the runtime reads of `oop` in this place: it is a completed value
    /// or a read-only Array, and so is everything it reads inside.
    fn is_fixed(self, interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
        self.inside(interp, heap, oop).is_none_or(|(n, holds)| {
            heap.tag(oop) == Tag::VALUE
                && (0..n).all(|i| {
                    holds(i) == Part::Taken || holds(i).is_fixed(interp, heap, heap.slot(oop, i))
                })
        })
    }

    /// Reads `oop` in this place once, by `process`'s authority, and answers its index in `read`: each
    /// object after what it holds, with the indices of that where it is to be copied.
    fn read(
        self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        oop: Oop,
        read: &mut Vec<(Oop, Option<Vec<usize>>)>,
    ) -> Result<usize, AccessFault> {
        let holds = match self.inside(interp, heap, oop) {
            Some((n, holds)) if !self.is_fixed(interp, heap, oop) => {
                let slots = read_arguments(interp, heap, process, oop, n)?;
                let slots = slots.into_iter().enumerate();
                Some(
                    slots
                        .map(|(i, slot)| holds(i).read(interp, heap, process, slot, read))
                        .collect::<Result<Vec<_>, _>>()?,
                )
            }
            _ => None,
        };
        read.push((oop, holds));
        Ok(read.len() - 1)
    }
}

/// Makes the plan that argument `plan_arg` of `call` hands in the runtime's own, before anything is
/// judged of it: every operation that takes a plan begins with this, and whatever reads the argument
/// afterwards, before the acceptance or long after it, reads what was judged (§4.15.3, §6.8.4).
///
/// A plan that nobody can change stays as it is; nothing is allocated for it. Of any other the parts
/// that can be changed are read once, through the barrier by the caller's authority, down to the Array
/// of footprints of an `exclusiveEach:`, into read-only copies that take the argument's place: a plan
/// that was never completed is ordinary storage, whose borrower may write it while the operation runs,
/// and anyone may write an Array in a shared region. `Err` is the primitive's answer, before any effect:
/// `AccessSuspended` where a part is lent, `OwnershipError` where it is another process's. What is
/// no plan or no request is left for the judgement to refuse. A GC point.
pub(crate) fn own_plan(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    plan_arg: usize,
) -> Result<(), Result<PrimResult, VmError>> {
    let plan = call.arg(process, plan_arg);
    if Part::Plan.is_fixed(interp, heap, plan) {
        return Ok(());
    }
    let mut read = Vec::new();
    match Part::Plan.read(interp, heap, process, plan, &mut read) {
        Ok(_) => {}
        // Its owner has shrunk an Array since it was counted.
        Err(AccessFault::NoSuchSlot) => return Err(Ok(PrimResult::Fail)),
        Err(f) => return Err(Ok(fault(interp, heap, process, call, f))),
    }
    let mark = interp.scratch.len();
    interp.scratch.extend(read.iter().map(|&(oop, _)| oop));
    let copied = (|| -> Result<(), VmError> {
        for (at, (_, holds)) in read.iter().enumerate() {
            let Some(holds) = holds else { continue };
            let of = interp.scratch[mark + at];
            let class = heap.class_index_of(of).ok_or(VmError::Layout("a class"))?;
            let tag = interp.runtime_tag(process)?;
            let request = AllocRequest::pointers(class, holds.len())
                .with_tag(tag)
                .for_runtime();
            let copy = interp.alloc(heap, process, request)?;
            for (i, &held) in holds.iter().enumerate() {
                rt_set_slot(heap, copy, i, interp.scratch[mark + held])?;
            }
            heap.set_tag(copy, Tag::VALUE);
            interp.scratch[mark + at] = copy;
        }
        Ok(())
    })();
    let own = interp.scratch[mark + read.len() - 1];
    interp.scratch.truncate(mark);
    copied.map_err(Err)?;
    process.stack[call.base + plan_arg] = own;
    Ok(())
}

/// The slots `wanted` (`capture::capture_plan`) of a plan, each `nil` when absent or when `plan` is no
/// `CapturePlan` (an Array of Symbols, `nil`).
pub(crate) fn facets<const N: usize>(
    interp: &Interpreter,
    heap: &Heap,
    plan: Oop,
    wanted: [usize; N],
) -> [Oop; N] {
    let nil = interp.nil();
    if plan == nil || !plan.is_reference() {
        return [nil; N];
    }
    let class = interp.global_class(heap, "CapturePlan");
    if class.is_none()
        || heap.class_index_of(plan) != class
        || heap.len(plan) <= crate::capture::capture_plan::SUPERVISED
    {
        return [nil; N];
    }
    wanted.map(|i| rt_slot(heap, plan, i).unwrap_or(nil))
}

/// The request facets of a plan (ADR-013, ADR-018 B.1): its `borrowing` and `allocating`
/// Arrays, `nil` when absent or when `plan` is no `CapturePlan` (an Array of Symbols, `nil`).
pub(crate) fn request_facets(interp: &Interpreter, heap: &Heap, plan: Oop) -> (Oop, Oop) {
    use crate::capture::capture_plan::{ALLOCATING, BORROWING};
    let [borrowing, allocating] = facets(interp, heap, plan, [BORROWING, ALLOCATING]);
    (borrowing, allocating)
}

/// Whether `plan` carries a borrow or allocation request (a `CapturePlan` with a non-empty
/// `borrowing` or `allocating` facet). Allocates nothing.
pub(crate) fn has_requests(interp: &Interpreter, heap: &Heap, plan: Oop) -> bool {
    let (borrowing, allocating) = request_facets(interp, heap, plan);
    [borrowing, allocating]
        .iter()
        .any(|&facet| interp.is_array(heap, facet) && heap.len(facet) > 0)
}

/// Whether `plan` asks its operation to supervise the children (§19.12.8; ADR-041 G). Allocates
/// nothing.
pub(crate) fn supervises(interp: &Interpreter, heap: &Heap, plan: Oop) -> bool {
    let [supervised] = facets(
        interp,
        heap,
        plan,
        [crate::capture::capture_plan::SUPERVISED],
    );
    supervised == interp.true_object()
}

/// The index of `plan`'s sequential borrow request in its borrowing facet (B.7), if any.
pub(crate) fn sequential_request(interp: &Interpreter, heap: &Heap, plan: Oop) -> Option<u32> {
    let (borrowing, _) = request_facets(interp, heap, plan);
    elements(interp, heap, borrowing)
        .iter()
        .position(|&request| {
            request.is_reference()
                && heap.len(request) > br::ASSIGNMENT
                && rt_slot(heap, request, br::ASSIGNMENT)
                    .is_ok_and(|assigned| symbol_is(heap, assigned, b"sequential"))
        })
        .map(|index| index as u32)
}

/// The elements of an Array facet (none for `nil` or anything that is not an Array).
fn elements(interp: &Interpreter, heap: &Heap, facet: Oop) -> Vec<Oop> {
    if !interp.is_array(heap, facet) {
        return Vec::new();
    }
    (0..heap.len(facet))
        .map(|i| rt_slot(heap, facet, i).unwrap_or(Oop::NULL))
        .collect()
}

/// Whether `request` is `AllocationRequest private` (ADR-018 A9.2): an `AllocationRequest` value
/// whose `mode` is `#private`.
fn is_private_request(interp: &Interpreter, heap: &Heap, request: Oop) -> bool {
    request.is_reference()
        && interp.is_instance_of_well_known(heap, request, w::ALLOCATION_REQUEST)
        && heap.len(request) > ar::MODE
        && rt_slot(heap, request, ar::MODE).is_ok_and(|mode| symbol_is(heap, mode, b"private"))
}

/// A structured operation's requests resolved for its `width` children or positions (ADR-018
/// B.3 step 1, B.7, C.1), in the order of the reservation's leases (see the module
/// documentation). The borrows hold oops (a range's target, a shared storage): a caller roots
/// them across its allocations ([`root`](Self::root), [`refresh`](Self::refresh)).
#[derive(Debug, Default)]
pub(crate) struct Requests {
    /// The borrows to install: the operation's own grants first (`operation` of them), then the
    /// per-child or per-position ones.
    pub borrows: Vec<GrantRequest>,
    /// How many of `borrows` the operation holds itself (B.7: a collection's read-only footprint
    /// lent to every invocation, held by its pid block).
    pub operation: usize,
    /// For each per-holder borrow (`borrows[operation..]`): its holder's position and what it is.
    pub borrow_holders: Vec<(u32, PlanLease)>,
    /// The allocation requests, one per request and child or position, request by request.
    pub allocations: Vec<AllocationGrantRequest>,
    /// For each allocation request: its holder's position and what it is.
    pub allocation_holders: Vec<(u32, PlanLease)>,
    /// A sequential lending (§4.16.4; a collection or reduction only), validated with the
    /// operation and granted to each invocation as it starts.
    pub sequential: Option<GrantRequest>,
    /// What the sequential lending's lease is for each invocation (its `ChildAuthority` entry).
    pub sequential_lease: Option<PlanLease>,
    /// Whether the plan carries `AllocationRequest private` (§4.21.2; ADR-018 A9.2): the
    /// operation's children receive no default allocation lease.
    pub private: bool,
    /// How many children or positions the requests are resolved for: the operation's, or one for
    /// an operation over empty input.
    pub width: u32,
    /// An operation over empty input whose plan lends one footprint to each position
    /// (`exclusiveEach:`), hence none: which storage it would lend a position is not known.
    pub lends_to_no_position: bool,
}

impl Requests {
    /// Whether the plan requests nothing (snapshots only).
    pub fn is_empty(&self) -> bool {
        self.borrows.is_empty() && self.allocations.is_empty() && self.sequential.is_none()
    }

    /// The lease records the operation reserves (`Plan::leases`): one per grant and per
    /// allocation lease, and one a sequential lending reuses for every grant (B.7).
    pub fn leases(&self) -> u32 {
        (self.borrows.len() + self.allocations.len()) as u32 + u32::from(self.sequential.is_some())
    }

    /// The per-holder borrows of `position`: indices into `borrow_holders`. The resolver lays
    /// them out request by request, each request's for every position in order — B.7 gives a
    /// per-holder request one grant per child or position, `exclusive:` only to a single one — so
    /// position `p`'s of request group `g` is `g * width + p`, found without a search.
    fn borrows_of(&self, position: u32) -> impl Iterator<Item = usize> + '_ {
        let width = self.width.max(1) as usize;
        (0..self.borrow_holders.len() / width).map(move |g| g * width + position as usize)
    }

    /// The allocation requests of `position`: indices into `allocations`, laid out as the
    /// borrows are ([`borrows_of`](Self::borrows_of)).
    fn allocations_of(&self, position: u32) -> impl Iterator<Item = usize> + '_ {
        let width = self.width.max(1) as usize;
        (0..self.allocation_holders.len() / width).map(move |g| g * width + position as usize)
    }

    /// The leases of child or position `position`, in its `ChildAuthority`'s order — its borrows
    /// in plan order, then its allocation leases —, their indices taken from `indices`, the
    /// reservation's pre-assigned ones. The operation's own grants and a sequential lending's
    /// grant are not among them.
    pub fn leases_of(&self, position: u32, indices: &[LeaseIdx]) -> Vec<(LeaseIdx, PlanLease)> {
        let mut out = Vec::new();
        for j in self.borrows_of(position) {
            debug_assert_eq!(self.borrow_holders[j].0, position, "grouped borrows");
            out.push((indices[self.operation + j], self.borrow_holders[j].1));
        }
        for k in self.allocations_of(position) {
            debug_assert_eq!(
                self.allocation_holders[k].0, position,
                "grouped allocations"
            );
            out.push((
                indices[self.borrows.len() + k],
                self.allocation_holders[k].1,
            ));
        }
        out
    }

    /// The index of the sequential lending's record among the reservation's leases.
    pub fn sequential_index(&self) -> usize {
        self.borrows.len() + self.allocations.len()
    }

    /// The footprints the captures and inputs of child or position `position` may lie in
    /// (ADR-018 B.4, `validate_structured`): its own borrows, the operation's read-only ones and
    /// a sequential lending's footprint, which every invocation borrows in turn. `None` asks for
    /// the common template of a collection, which every invocation shares: the operation's and
    /// the sequential lending's footprints only.
    pub fn coverage_of(&self, position: Option<u32>) -> Vec<CoveredFootprint> {
        let mut out = Vec::new();
        for request in &self.borrows[..self.operation] {
            covered(request, &mut out);
        }
        if let Some(position) = position {
            for j in self.borrows_of(position) {
                covered(&self.borrows[self.operation + j], &mut out);
            }
        }
        if let Some(request) = &self.sequential {
            covered(request, &mut out);
        }
        out
    }

    /// Pushes every oop the requests hold onto the interpreter's scratch holder (a root) and
    /// answers where they start; [`refresh`](Self::refresh) reads them back after an allocation.
    pub fn root(&mut self, interp: &mut Interpreter) -> usize {
        let mark = interp.scratch.len();
        for request in self.borrows.iter_mut().chain(self.sequential.as_mut()) {
            request.trace(&mut |oop| interp.scratch.push(*oop));
        }
        mark
    }

    /// Reads the oops [`root`](Self::root) pushed at `mark` back into the requests.
    pub fn refresh(&mut self, interp: &Interpreter, mark: usize) {
        let mut at = mark;
        for request in self.borrows.iter_mut().chain(self.sequential.as_mut()) {
            request.trace(&mut |oop| {
                *oop = interp.scratch[at];
                at += 1;
            });
        }
    }
}

/// The footprint entries of `request` for `validate_structured`: one per range part of its
/// coverage (the target confirming the object), else one for the footprint.
fn covered(request: &GrantRequest, out: &mut Vec<CoveredFootprint>) {
    let read_only = request.kind == LeaseKind::ReadOnly;
    let mut targets = Vec::new();
    collect_targets(&request.coverage, &mut targets);
    if targets.is_empty() {
        out.push(CoveredFootprint {
            footprint: request.footprint,
            target: Oop::NULL,
            read_only,
        });
    }
    for target in targets {
        out.push(CoveredFootprint {
            footprint: request.footprint,
            target,
            read_only,
        });
    }
}

fn collect_targets(coverage: &Coverage, out: &mut Vec<Oop>) {
    match coverage {
        Coverage::Range { target, .. } => out.push(*target),
        Coverage::Union(parts) => parts.iter().for_each(|p| collect_targets(p, out)),
        _ => {}
    }
}

/// Resolves and validates the requests of `plan` for an operation of `assignment` issued by
/// `issuer`, the holder of child or position `i` being `pid_of(i)` (ADR-018 B.3 step 1, B.7, C.1):
/// the borrows by WS-A6's resolver, a collection's read-only `#single` footprint kept as one grant
/// of the operation, the allocation requests resolved per holder and validated against the
/// borrows. No effect; a refusal leaves nothing behind. `BorrowAssignment::Collection(0)`, an
/// operation over empty input, lends and issues nothing: its requests are resolved and validated
/// for one position it does not have, held by `pid_of(0)`, and the answer is never installed
/// (§11.2 "Empty input"; `BorrowAssignment::judged`). `AllocationRequest private` requests no
/// lease: it marks the plan [`Requests::private`] (A9.2), once at most (`InvalidArgument`).
///
/// Inside a transaction — `issuer.family` set — every request is of class
/// `GrantClass::TransactionLocal` of the issuer's transaction (ADR-020 H.2; slice WS-A10.2): the
/// borrows by `resolve_borrows`, the allocation leases here.
pub(crate) fn resolve_requests(
    interp: &Interpreter,
    heap: &Heap,
    issuer: &AuthorityContext,
    plan: Oop,
    assignment: BorrowAssignment,
    pid_of: impl Fn(u32) -> Pid,
) -> Result<Requests, Refusal> {
    resolve_requests_with(
        interp,
        heap,
        issuer,
        plan,
        assignment,
        pid_of,
        &mut |_, _, _| {},
        &mut Ground::default(),
    )
}

/// [`resolve_requests`] by the process `process` itself, the issuer (ADR-020 D.3; slice
/// WS-A10.2): when it runs a closed child's attempt — a member admitting a nested operation —
/// the validation of the plan's borrows enters its witness, one entry per admitted request or
/// the refused request's, each with the plan's decider (`local_grants::record_plan_verdict`, as
/// `Interpreter::validate_borrows_recorded` records an establishment's). What an attempt's plan was
/// decided by is placed in its view before the program learns of it (§3.4.1, §4.14.2;
/// `mt_authority::Ground`): a refusal, and an admission that a return made possible.
pub(crate) fn resolve_requests_of(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    plan: Oop,
    assignment: BorrowAssignment,
    pid_of: impl Fn(u32) -> Pid,
) -> Result<Requests, Refusal> {
    let Some(attempt) = process.attempt.as_deref() else {
        return resolve_requests(interp, heap, &process.authority, plan, assignment, pid_of);
    };
    let member = attempt.member.is_some();
    let mut verdict: Option<(Vec<GrantRequest>, PlanVerdict)> = None;
    let mut ground = Ground::default();
    let mut ground_of_allocations = Ground::default();
    let resolved = resolve_requests_with(
        interp,
        heap,
        &process.authority,
        plan,
        assignment,
        pid_of,
        &mut |requests, decided, refused_on| {
            if member {
                verdict = Some((requests.to_vec(), decided));
            }
            ground = refused_on;
        },
        &mut ground_of_allocations,
    );
    if let Some((requests, decided)) = verdict {
        crate::local_grants::record_plan_verdict(process, &requests, decided);
    }
    for ground in [&ground, &ground_of_allocations] {
        crate::local_grants::place(interp, heap, process, ground).map_err(Refusal::Conflict)?;
    }
    resolved
}

/// [`resolve_requests`] handing the borrows' validation to `decided` (see
/// `Interpreter::resolve_borrows_decided`), and what a refusal of the allocation requests rests on
/// to `ground`.
#[allow(clippy::too_many_arguments)]
fn resolve_requests_with(
    interp: &Interpreter,
    heap: &Heap,
    issuer: &AuthorityContext,
    plan: Oop,
    assignment: BorrowAssignment,
    pid_of: impl Fn(u32) -> Pid,
    decided: &mut dyn FnMut(&[GrantRequest], PlanVerdict, Ground),
    ground: &mut Ground,
) -> Result<Requests, Refusal> {
    let width = assignment.judged();
    let mut requests = Requests {
        width,
        ..Requests::default()
    };
    let (borrowing, allocating) = request_facets(interp, heap, plan);
    let borrow_requests = elements(interp, heap, borrowing);
    let allocation_requests = elements(interp, heap, allocating);
    if borrow_requests.is_empty() && allocation_requests.is_empty() {
        return Ok(requests);
    }
    let resolved =
        interp.resolve_borrows_decided(heap, issuer, borrowing, assignment, &pid_of, decided)?;
    // ADR-020 H.2: a plan admitted inside a transaction gives transaction-local leases.
    let class = match issuer.family {
        Some(age) => GrantClass::TransactionLocal(age),
        None => GrantClass::Ordinary,
    };
    let collection = matches!(assignment, BorrowAssignment::Collection(_));
    let each = |index: usize| {
        borrow_requests.get(index).is_some_and(|&request| {
            let assigned = rt_slot(heap, request, br::ASSIGNMENT).unwrap_or(Oop::NULL);
            symbol_is(heap, assigned, b"each")
        })
    };
    requests.lends_to_no_position =
        assignment == BorrowAssignment::Collection(0) && (0..borrow_requests.len()).any(each);
    // The operation's own grants first: a collection's read-only `#single` footprint, one grant
    // for every position, held by the pid block from its first pid (B.7).
    let mut per_holder = Vec::new();
    let mut operation_requests: Vec<usize> = Vec::new();
    for (request, position, index) in resolved.grants {
        let lease = PlanLease::Borrow {
            request: index as u32,
            each: each(index),
            kind: request.kind,
        };
        let block = collection && request.kind == LeaseKind::ReadOnly && !each(index);
        if block {
            if !operation_requests.contains(&index) {
                operation_requests.push(index);
                let mut request = request;
                request.holder = pid_of(0);
                requests.borrows.push(request);
            }
        } else {
            per_holder.push((request, position, lease));
        }
    }
    requests.operation = requests.borrows.len();
    for (request, position, lease) in per_holder {
        requests.borrows.push(request);
        requests.borrow_holders.push((position, lease));
    }
    if let Some((request, index)) = resolved.sequential {
        requests.sequential_lease = Some(PlanLease::Borrow {
            request: index as u32,
            each: false,
            kind: request.kind,
        });
        requests.sequential = Some(request);
    }
    // The allocation requests: a lease per child or invocation (§4.21.6), request by request;
    // the private element requests none (A9.2).
    for (index, &request) in allocation_requests.iter().enumerate() {
        if is_private_request(interp, heap, request) {
            if requests.private {
                return Err(Refusal::Named(
                    "InvalidArgument",
                    "a plan names AllocationRequest private at most once (§4.21.2)",
                ));
            }
            requests.private = true;
            continue;
        }
        for position in 0..width {
            let (resolved, _name) =
                interp.resolve_allocation_request(heap, pid_of(position), request)?;
            requests.allocations.push(resolved.of_class(class));
            requests.allocation_holders.push((
                position,
                PlanLease::Allocation {
                    request: index as u32,
                },
            ));
        }
    }
    if !requests.allocations.is_empty() {
        let mut borrows = requests.borrows.clone();
        borrows.extend(requests.sequential.iter().cloned());
        interp.validate_allocations_on(
            heap,
            issuer,
            &mut requests.allocations,
            &borrows,
            ground,
        )?;
    }
    Ok(requests)
}

/// Step 4 of a plan's acceptance (ADR-018 B.3, B.5): WS-A8's `Interpreter::install_plan` — the
/// plan's grants and allocation leases under one write lock of the tables, all or none — and,
/// when a grant covers shared storage, inside a world stop, where the storage's marks are set
/// (`AuthorityTables::mark_cells`, with the saved version its return resumes from), as
/// WS-A6's `install_borrows` does for borrows alone: any holder of a `SharedReference` may be
/// writing a cell, so no `shared*` primitive may be in flight while the marks change. The world
/// stop is a GC point: the requests' oops are rooted across it.
///
/// A grant over a shared region of ordinary objects is accepted inside that round too, and every
/// process's authority caches are flushed in the same round, the parked and queued ones' by the
/// scheduler before the world is released (ADR-019 J.6; `Interpreter::install_in_round`'s
/// order): any process may hold a `Verdict::Shared` for the region's tags, which no stripe can
/// stop the way a cell's `Granted` orec stops a write.
///
/// Inside a transaction (ADR-020 H.2, I.3, I.7; slice WS-A10.2) the grants are transaction-local:
/// a storage takes its local mark (`mark_cells`: its orecs left alone), a shared region's
/// grants are installed in the same round as outside, so they have the flush by construction.
/// `frozen` is the parent's view the admission froze before the acceptance (C.1), which no root
/// holds before the family is founded: its oops ride in the scratch holder across the world stop
/// with the requests'.
pub(crate) fn install_requests(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    requests: &mut Requests,
    reservation: &Reservation<'_>,
    frozen: Option<&FrozenView>,
) -> Result<(), PlanRefusal> {
    let shared = requests
        .borrows
        .iter()
        .any(|r| r.coverage.storage().is_some());
    let region = interp.authority.has_shared_regions() && {
        let tables = interp.authority.read();
        requests.borrows.iter().any(|r| {
            r.region
                .is_some_and(|region| tables.is_shared_region(region))
        })
    };
    if !shared && !region {
        return interp.install_plan(
            &mut process.authority,
            &mut requests.borrows,
            &mut requests.allocations,
            reservation,
        );
    }
    let mark = requests.root(interp);
    let view = interp.scratch.len();
    if let Some(frozen) = frozen {
        frozen.trace(&mut |oop| interp.scratch.push(*oop));
    }
    let stop = interp.stop_world(heap, process);
    requests.refresh(interp, mark);
    if let Some(frozen) = frozen {
        let mut at = view;
        frozen.trace(&mut |oop| {
            *oop = interp.scratch[at];
            at += 1;
        });
    }
    interp.scratch.truncate(mark);
    let installed = interp.install_plan(
        &mut process.authority,
        &mut requests.borrows,
        &mut requests.allocations,
        reservation,
    );
    if installed.is_ok() {
        let leases = &reservation.lease_indices()[..requests.borrows.len()];
        let mut tables = interp.authority.write();
        for &lease in leases {
            // ADR-020 I.3: a transaction-local exclusive grant (WS-A10.2's plans inside attempts)
            // takes the storage's local form, which leaves its orecs their versions.
            tables.mark_cells(&stop, lease);
        }
    }
    if region && installed.is_ok() {
        // J.6: the shared epoch advanced and every process the scheduler holds flushed inside the
        // round, before its release.
        interp.flush_every_cache_in_round();
    }
    drop(stop);
    process.authority.flush();
    installed
}

/// Records, for each transaction-local grant of an accepted plan held for one position — a
/// per-position borrow, an allocation lease —, the position it is held for in the operation
/// `scope` (ADR-020 D.3's "position j"; `AuthorityTables::set_grant_position`; slice WS-A10.2), so
/// that a verdict it gives another execution of its transaction answers `Decider::Position`. One
/// write lock of the tables, right after the acceptance that installed the grants: the scope's
/// index exists only once its record is accepted, and no execution of the transaction runs
/// meanwhile — the parent is in its admission, and the operation's members have not started.
/// The operation's own grants keep `Decider::Parent`. Nothing for ordinary grants. Allocation-free.
pub(crate) fn hold_for_positions(
    interp: &Interpreter,
    scope: mt_core::ScopeIdx,
    requests: &Requests,
    indices: &[LeaseIdx],
) {
    let local = requests
        .borrows
        .iter()
        .any(|r| r.class != GrantClass::Ordinary)
        || requests
            .allocations
            .iter()
            .any(|r| r.class != GrantClass::Ordinary);
    if !local {
        return;
    }
    let mut tables = interp.authority.write();
    for (j, &(position, _)) in requests.borrow_holders.iter().enumerate() {
        if let Some(&lease) = indices.get(requests.operation + j) {
            tables.set_grant_position(lease, scope, position);
        }
    }
    for (k, &(position, _)) in requests.allocation_holders.iter().enumerate() {
        if let Some(&lease) = indices.get(requests.borrows.len() + k) {
            tables.set_grant_position(lease, scope, position);
        }
    }
}

/// Gives the frozen view `frozen` back to the parent `process`'s record (ADR-020 C.1, H.2) when
/// its admission establishes nothing after the freeze — a plan refused at its acceptance, which a
/// raced grant can cause (B.3 step 4): the redo buffer and the read set as they were before the
/// freeze, which left their capacity for this. Allocation-free.
pub(crate) fn thaw_view(process: &mut Process, frozen: &FrozenView) {
    if let Some(attempt) = process.attempt.as_deref_mut() {
        frozen.redo.thaw(&mut attempt.redo);
        let _ = frozen.reads.thaw(&mut attempt.reads, usize::MAX);
    }
}

impl Interpreter {
    /// Interns the Symbols lease handles carry (`#exclusive`, `#readOnly`, `#active`,
    /// `#explicit`, `#nondelegable`), so that a materialisation, which has two processes to keep
    /// rooted, never interns one. They are kept in the interpreter's `KnownSelectors`, a traced
    /// root: the symbol table is weak on allocations (ADR-023 D.3; slice WS-W2.3), and a Symbol
    /// only the table held — `#explicit` is no literal of the corpus — would be dropped by a
    /// collection between this admission and a materialisation's lookup.
    pub(crate) fn intern_handle_symbols(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<(), VmError> {
        for (i, name) in crate::runtime::HANDLE_SYMBOLS.iter().enumerate() {
            if self.selectors.handle_symbols[i].is_null() {
                let symbol = self.intern(heap, process, name.as_bytes())?;
                self.selectors.handle_symbols[i] = symbol;
            }
        }
        Ok(())
    }

    /// The `ChildAuthority` of the structured child `holder` (ADR-018 E.1, B.2, C): the
    /// `BorrowLease` of each of its borrows and the `AllocationLease` of each of its allocation
    /// leases — `leases`, in plan order, child or position `position` of an operation admitted
    /// under the plan at `self.scratch[plan_slot]` — with the allocation leases' names, every
    /// handle runtime-protected, holder-bound and recorded as its lease record's handle (a
    /// ledger root). Every allocation keeps `roots` (the creating and the new process) rooted;
    /// nothing is filled before the last one, so the handles read the plan's current oops.
    pub(crate) fn plan_child_authority(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        holder: Pid,
        position: u32,
        leases: &[(LeaseIdx, PlanLease)],
        plan_slot: usize,
    ) -> Result<Oop, VmError> {
        let array = self.require_class(w::ARRAY)?;
        let authority_class = self.require_class(w::CHILD_AUTHORITY)?;
        let borrow_class = self.require_class(w::BORROW_LEASE)?;
        let allocation_class = self.require_class(w::ALLOCATION_LEASE)?;
        let borrows = leases
            .iter()
            .filter(|(_, l)| matches!(l, PlanLease::Borrow { .. }))
            .count();
        let allocations = leases.len() - borrows;
        let mark = self.scratch.len();
        let runtime = |class, len| AllocRequest::pointers(class, len).with_tag(Tag::RUNTIME);
        let built = (|| -> Result<(), VmError> {
            for request in [
                runtime(authority_class, child_authority::SLOT_COUNT),
                runtime(array, borrows),
                runtime(array, allocations),
                runtime(array, allocations),
            ] {
                let object = self.alloc_rooted(heap, roots, request)?;
                self.scratch.push(object);
            }
            for &(_, lease) in leases {
                let request = match lease {
                    PlanLease::Borrow { .. } => runtime(borrow_class, bl::SLOT_COUNT),
                    PlanLease::Allocation { .. } => runtime(allocation_class, al::SLOT_COUNT),
                };
                let object = self.alloc_rooted(heap, roots, request)?;
                self.scratch.push(object);
            }
            Ok(())
        })();
        if let Err(e) = built {
            self.scratch.truncate(mark);
            return Err(e);
        }
        // Nothing allocates below: the scratch holder's oops and the plan's are current.
        let filled = self.fill_child_authority(heap, holder, position, leases, plan_slot, mark);
        let authority = self.scratch[mark];
        self.scratch.truncate(mark);
        filled.map(|()| authority)
    }

    /// Fills the `ChildAuthority` at `self.scratch[mark]` — its three Arrays after it, then one
    /// handle per lease — without allocating.
    fn fill_child_authority(
        &mut self,
        heap: &mut Heap,
        holder: Pid,
        position: u32,
        leases: &[(LeaseIdx, PlanLease)],
        plan_slot: usize,
        mark: usize,
    ) -> Result<(), VmError> {
        let nil = self.nil;
        // ADR-023 D.3: this interpreter's traced copy when it interned or resolved the Symbol,
        // else the table's, which the admitting worker's `KnownSelectors` keeps interned (a
        // materialisation may run on another worker than the admission).
        let held = self.selectors.handle_symbols;
        let [exclusive, read_only, active, explicit, nondelegable] =
            std::array::from_fn(|i| match held[i] {
                symbol if !symbol.is_null() => symbol,
                _ => self
                    .symbol_named(heap, crate::runtime::HANDLE_SYMBOLS[i])
                    .unwrap_or(nil),
            });
        let plan = self.scratch[plan_slot];
        let (borrowing, allocating) = request_facets(self, heap, plan);
        let borrow_requests = elements(self, heap, borrowing);
        let allocation_requests = elements(self, heap, allocating);
        let (authority, borrows, allocations, names) = (
            self.scratch[mark],
            self.scratch[mark + 1],
            self.scratch[mark + 2],
            self.scratch[mark + 3],
        );
        let holder_small = small(holder.as_small());
        let (mut b, mut a) = (0usize, 0usize);
        for (k, &(lease, kind)) in leases.iter().enumerate() {
            let handle = self.scratch[mark + 4 + k];
            let packed = small(
                lease
                    .pack()
                    .ok_or(VmError::Layout("a lease index too large to pack"))?,
            );
            match kind {
                PlanLease::Borrow {
                    request,
                    each,
                    kind,
                } => {
                    let request = borrow_requests
                        .get(request as usize)
                        .copied()
                        .ok_or(VmError::Layout("a borrow lease without its request"))?;
                    let mut footprint = rt_slot(heap, request, br::FOOTPRINT)?;
                    if each {
                        footprint = rt_slot(heap, footprint, position as usize)?;
                    }
                    let mode = if kind == LeaseKind::Exclusive {
                        exclusive
                    } else {
                        read_only
                    };
                    for (slot, value) in [
                        (bl::LEASE, packed),
                        (bl::HOLDER, holder_small),
                        (bl::FOOTPRINT, footprint),
                        (bl::MODE, mode),
                        (bl::STATE, active),
                    ] {
                        rt_set_slot(heap, handle, slot, value)?;
                    }
                    rt_set_slot(heap, borrows, b, handle)?;
                    b += 1;
                }
                PlanLease::Allocation { request } => {
                    let request = allocation_requests
                        .get(request as usize)
                        .copied()
                        .ok_or(VmError::Layout("an allocation lease without its request"))?;
                    let name = rt_slot(heap, request, ar::NAME)?;
                    let mut destination = rt_slot(heap, request, ar::DESTINATION)?;
                    if destination == nil || destination.is_null() {
                        // A redelegation inherits its source lease's destination (§4.22.3).
                        let source = rt_slot(heap, request, ar::SOURCE)?;
                        destination = if source.is_reference() && heap.len(source) > al::DESTINATION
                        {
                            rt_slot(heap, source, al::DESTINATION)?
                        } else {
                            nil
                        };
                    }
                    let delegable = self
                        .authority
                        .read()
                        .allocation_lease(lease)
                        .is_none_or(|record| record.delegable);
                    for (slot, value) in [
                        (al::LEASE, packed),
                        (al::HOLDER, holder_small),
                        (al::DESTINATION, destination),
                        (al::NAME, name),
                        (al::KIND, if delegable { explicit } else { nondelegable }),
                        (al::STATE, active),
                    ] {
                        rt_set_slot(heap, handle, slot, value)?;
                    }
                    rt_set_slot(heap, allocations, a, handle)?;
                    rt_set_slot(heap, names, a, name)?;
                    a += 1;
                }
            }
            self.ledger.set_lease_handle(lease, handle);
        }
        rt_set_slot(heap, authority, child_authority::HOLDER, holder_small)?;
        rt_set_slot(heap, authority, child_authority::BORROWS, borrows)?;
        rt_set_slot(heap, authority, child_authority::ALLOCATIONS, allocations)?;
        rt_set_slot(heap, authority, child_authority::NAMES, names)?;
        Ok(())
    }
}
