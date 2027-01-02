//! Boundary validation (§7; ADR-011 D.2): whether a reference may cross a semantic boundary —
//! into an independent child, into shared storage or a globally accessible slot, into a future
//! result that every observer may read, or along with a transfer unit.
//!
//! The engine is an explicit-stack depth-first walk over the object graph reachable from the
//! validated root, which looks at each object once, however many paths reach it, and uses no native
//! stack for the nesting (§1.4: "examines each component once"). A completed value is therefore
//! judged whatever its size, depth and sharing; the cost is linear in its stored size. Only the
//! identity objects a walk descends into — read-only ones such as the Arrays of `asReadOnlyCopy` —
//! are bounded, by [`MAX_OBJECTS`]: beyond them, and where the walk's native storage cannot be had,
//! the answer is [`Violation::TooLarge`]. A transfer unit, which has no bound, is walked elsewhere
//! (`mt_interp::unit_members`): it is judged by all of its members and not by what its root reaches
//! (§4.17.4), and asks the rules below for one reference at a time ([`judge_member`]). The rules, in
//! the order they are applied to a reference (immediates always pass):
//!
//! 0. **A reference-free completed value** (FORMAT bit 14, written by completion: ADR-016 §2,
//!    the ADR-001 amendment) holds no identity reference at any depth, so it passes at once for
//!    every recipient — as the root, in O(1) whatever its size and depth, and as a part, without
//!    being visited or pushed. A failure summary alone looks into it, for a request (below).
//! 1. **Class rules** ([`BoundaryKinds`], the table of ADR-011 C.5), and before them **a stand-in**
//!    of a remote object, an object with H0's `REMOTE` (ADR-T01 D.1; the decision T10; slice
//!    tessera-hood-standin), which passes and stops the walk as an `ActorReference` does, whatever
//!    its class, and like one goes into no failure summary. A protocol object
//!    (`Future`, `CancellationCapability`, `Process`, `TransferReceiver`, `SharedReference`,
//!    `SafeCallable`, compiled code, metaclasses) that is runtime-protected, `Tag::RUNTIME`,
//!    passes and **stops the walk** — a protocol object is a boundary of its own (§7.2) and the
//!    engine never looks behind it, so it never needs another process's authority. The class
//!    alone passes nothing: what a program makes itself with it, by `basicNew`, bears its owner's
//!    tag and is judged by rule 5 (§28.2, §8.11.1), and a read-only descriptor, an
//!    `Outcome` or a `FailureDescription` is judged by rule 2, with what it holds. The refusals
//!    hold whatever the tag says: an owner-bound object (`Task`, `TaskScope`, `ScopedResult`,
//!    `ChildAuthority`, `ActorControl`, `SharedStorageControl`, `RegionControl`, `OwnedRegion`,
//!    `BorrowLease`, `AllocationLease`, `LiveOffer`) fails with [`Violation::OwnerBound`]; an ordinary
//!    `BlockClosure` fails with [`Violation::OrdinaryClosure`] (F-34.3-143), a `Context` with
//!    [`Violation::Context`]; a `TransferResult` fails with
//!    [`Violation::TransferDescriptorOutsidePublication`] unless the mode is [`Mode::Transfer`]
//!    (§7.5), where its tag decides.
//! 2. **`Tag::VALUE`** (completed values and read-only identity objects such as the Arrays of
//!    `asReadOnlyCopy`): the object passes and every pointer field is pushed — a value may embed
//!    restricted identity references (§1.6, §6.8.4), which are judged by their own rules. So an
//!    `AnswerPlan` passes when each of its arguments does (§19.12.6; ADR-041 F), its selectors
//!    being classes and schemas, and an `OfferDescription` everywhere, because the runtime puts
//!    nothing else into it (§19.12.3; ADR-041 H.1).
//! 3. **`Tag::RUNTIME`**: a class object (an instance of a metaclass) passes and stops the walk;
//!    any other runtime-protected object of a class the table does not list fails with
//!    [`Violation::Runtime`] — it is reached only through primitives and grants another process
//!    nothing.
//! 4. **`IMAGE_SHARED_TAG`** (region 0, the shared domain): passes and stops — globals and their
//!    instances are shared managed storage (§4.9) whose own slots are validated when they are
//!    written (ADR-011 E.3).
//! 5. **Any other tag**: the owning region's domain decides. `Process(_)` fails with
//!    [`Violation::ProcessOwned`] unless the mode is [`Mode::Transfer`] and the region is the
//!    unit being published — an internal reference moves with the unit (§7.5) and the walk
//!    **descends** into it, so every outgoing reference of what it reaches in the unit is
//!    validated at publication (§4.17.2, §4.18.3). An exception there fails with
//!    [`Violation::Exception`]: inside the unit too it belongs to the execution that created it, as
//!    a block and a `Context` do (§4.17.4). The class table's superclass chain tells it; no other
//!    recipient asks, because an exception elsewhere is what its storage is. `Actor(_)` fails
//!    with [`Violation::ActorOwned`] (F-34.3-146), but for what the receiving actor of a message owns
//!    already and the sender has kept a reference to (§15.11.4; [`MessageWalk::admit_kept`],
//!    [`Receiving::kept`]), which passes and stops the walk; `Escrow` and `Discarded` fail; `Shared`
//!    passes. [`Recipient::Assessment`] answers [`Violation::Indeterminate`] for a reference
//!    owned by another process and, in transfer mode, for the assessing process's own objects,
//!    because deciding would need authority or the publication itself (Companion §5: the
//!    assessment is never authority).
//!
//! A process-owned reference is rejected even when the recipient process owns it: a future
//! result must be admissible for *repeated* sharing (§9.4) and a child cannot own anything
//! before it exists. The engine allocates nothing on the heap, so the oops it holds stay valid
//! for the whole walk.
//!
//! **A retired tag classifies as its region did** (ADR-018 G.3): an object whose tag lies below
//! the tables' high-water mark without a record answers `ActorOwned` when its region belonged to
//! an actor and `ProcessOwned` (`Indeterminate` for an assessment) otherwise, as an unknown tag
//! always has, so retirement is never observable here.
//!
//! **Structured execution** (ADR-018 A.7, B.4; slice M4.0) adds three entry points whose
//! callers never change while WS-A6 and WS-A8 complete them: [`Recipient::Owner`], the store
//! validation under a lease — immediates, values, shared and protocol objects and identity
//! objects of that very domain pass, the last without the walk descending —; [`validate_result`],
//! the result of a structured child judged for its invoker — interim: the verdicts of
//! [`Recipient::Child`] plus the invoker's own domain; WS-A6 adds the invoker's borrow coverage,
//! WS-A8 the fresh-storage ancestry —; and [`validate_structured`], a structured child's
//! captures, arguments and bindings — interim: the verdicts of [`Recipient::Child`]; WS-A6 lets a
//! reference into a footprint the accepted plan grants the child pass and stop the walk.
//!
//! **Transactions** (ADR-019 A.5, L.3; slice M5.0, body WS-X1.1) add [`Recipient::AbortBoundary`],
//! the export of an exception crossing a transaction's abort boundary: the receiving domain's
//! verdicts plus "no reference into the attempt's chunks". Before every other rule an object the
//! aborted attempt allocated (`Heap::attempt_of`) fails with [`Violation::DiscardedAllocation`]
//! whatever its class — a safe callable, a block, a handle (§6.9.10, §19.5; F-34.3-156) —, unless
//! it is a completed value, which has no identity to lose: the walk descends into it, so an
//! identity reference embedded in it is judged by these rules too (F-34.3-056, F-34.3-180), and the
//! encoder copies the value out (`mt_facilities::failure`). Outside the chunks the rules are
//! [`Recipient::Owner`]'s for the receiving domain: values, shared and protocol objects pass, and
//! so does an identity object of the receiving domain — its own pre-attempt storage, whose
//! identity survives and whose contents the rollback restores (§19.4; F-34.3-181) — without the
//! walk descending and without marking an escape, since the reference stays with its owner.
//! `SharedRegion` (well-known class 75) is a protocol object of the class table: it passes and
//! stops the walk (§4.14.5).
//!
//! **A failure summary** (§19.12.3; ADR-041 H.2) is judged by [`Mode::Summary`], whoever receives
//! it: what it holds may only describe. After rule 0's abort boundary, completed values, read-only
//! objects and classes pass as above, and of the protocol objects a `Process`, which is an identity
//! and nothing more; region, whole-region and transfer-unit descriptors are read-only objects that
//! hold such parts only. Everything else fails: what gives access where repeated sharing admits it
//! ([`Violation::GivesAccess`]) — a shared reference, an actor reference, a future, a safe callable,
//! a cancellation capability, an object of the image's shared domain —, and what fails anyway. So
//! does a request (§4.11.2, §4.18.2): it describes an operation somebody intended, not the failure.
//! It is a completed value and may hold no reference at all, `AllocationRequest private`, or lie in
//! the attempt's chunks, so it is asked for before rule 0, and in reference-free values as well.
//!
//! **The decider** (ADR-020 D.3, A.3; slices M6.0 and WS-A10.1): the boundary checks —
//! [`validate`] (a shared store, a child's or an actor's arguments, an export's recipient checks),
//! [`validate_store_into`] (a store into lent storage, ADR-018 B.4 step 5), [`validate_result`] (a
//! structured child's result, F.4) and [`validate_structured`] (a structured child's captures) —
//! answer their verdict with the authority that decided it ([`Decided`]), which a closed child's
//! witness records (the barrier's store under a lease through its mode; WS-F4.1's result and
//! WS-X2.1's export through `mt_interp::local_grants::record_verdict`): `None` for a
//! reference-free value's admission and for a refusal by a class rule or the walk's bounds, which
//! nothing changes; `Own` for any other admission — what the evaluation passes — and for the
//! refusal of its own discarded allocations; `External` for a refusal by another domain's or
//! unit's state. No boundary verdict has a position's decider: a boundary check compares domains
//! no preceding establishment changes (ADR-020 D.3).

use std::cell::RefCell;
use std::collections::HashSet;

use mt_core::layout::{
    IMAGE_SHARED_TAG, footprint_descriptor_object as fd, well_known_classes as w,
};
use mt_core::{ActorId, AttemptId, Branch, ClassIndex, Oop, Pid, Tag};
use mt_heap::Heap;

use crate::grants::Coverage;
use crate::tables::{AuthorityTables, Domain, Principal, RegionId, RetiredKind, SubdivisionId};
use crate::tm::{Decided, Decider};

/// The decider of a boundary verdict (ADR-020 D.3, A.3; slices M6.0 and WS-A10.1): what the
/// evaluation passes decides an admission ([`Own`](Decider::Own)) and the refusal of its own
/// discarded allocations; a class rule or the walk's bounds, which nothing changes, decide their
/// refusal ([`None`](Decider::None)); another domain's or unit's state — another process's or an
/// actor's region, an escrowed or discarded unit, an assessment that would need another's
/// authority — decides its refusal ([`External`](Decider::External)). A boundary check compares the
/// domains of objects the evaluation reaches, which no establishment of a preceding position
/// changes for it (D.3), so no boundary verdict has a position's decider. A reference-free value is
/// admitted by nothing that can change ([`boundary_free`]).
fn boundary_decider(verdict: Result<(), Violation>) -> Decided<Result<(), Violation>> {
    let decider = match verdict {
        Ok(()) | Err(Violation::DiscardedAllocation) => Decider::Own,
        Err(
            Violation::ProcessOwned { .. }
            | Violation::ActorOwned
            | Violation::OwnedResult
            | Violation::Escrowed
            | Violation::Discarded
            | Violation::Indeterminate,
        ) => Decider::External,
        Err(
            Violation::OwnerBound(_)
            | Violation::Runtime(_)
            | Violation::OrdinaryClosure
            | Violation::Context
            | Violation::Exception
            | Violation::TransferDescriptorOutsidePublication
            | Violation::TransferArgumentOutsideMessage
            | Violation::GivesAccess
            | Violation::TooLarge
            | Violation::PlanUnderLease,
        ) => Decider::None,
    };
    Decided::new(verdict, decider)
}

/// The admission of a reference-free value, which holds no identity reference at any depth
/// (ADR-016 §2): decided by nothing that can change (ADR-020 D.3: "a value").
const fn boundary_free() -> Decided<Result<(), Violation>> {
    Decided::new(Ok(()), Decider::None)
}

/// The most identity objects one validation descends into before answering
/// [`Violation::TooLarge`]. The values it meets are not counted: a value has no limit here, and
/// neither has the nesting of either (§1.4).
pub const MAX_OBJECTS: usize = 1 << 16;

/// Who receives the validated reference (ADR-011 D.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Recipient {
    /// An independent child being created (`childCreate`): the captured bindings.
    Child(Pid),
    /// The arguments of a message to an actor (`actorSend`, `actorSpawn`; ADR-017 B.2 step 2):
    /// the verdicts of [`Recipient::Child`] — deeply shareable values, actor references and the
    /// protocol objects pass; process-owned and actor-owned identity objects, ordinary blocks, contexts
    /// and owner-bound handles fail (§15.1, §34.1). So does what the receiving actor owns, where the
    /// actor itself sends it (ADR-017, open question 2); a reference that somebody else has kept passes
    /// ([`MessageWalk::admit_kept`]; §15.11.4).
    Actor(ActorId),
    /// A shared-storage cell or a globally accessible slot (region 0).
    Shared,
    /// A future result: every observer may read it (§9.4).
    Repeated,
    /// Escrow publication of a transfer unit to one recipient domain (§4.17.2, §4.18.3).
    Transfer {
        /// The sealed region being published; references into it move with the unit.
        unit: RegionId,
        /// The receiving domain.
        recipient: Receiving,
    },
    /// A preliminary shareability assessment by the process `by` (`boundaryAssess`, Companion
    /// §5): no grant, no reservation, and [`Violation::Indeterminate`] wherever a verdict would
    /// need another process's authority.
    Assessment {
        /// The assessing process.
        by: Pid,
    },
    /// A store under a lease into storage of this domain (ADR-018 B.4 step 5, C.3): borrowed
    /// storage of the domain's owner, or fresh storage of an allocation lease whose destination
    /// the domain owns. What a lease installs belongs to the destination's graph, so the test is
    /// of the stored reference's domain: immediates, values whose identity references pass,
    /// shared and protocol objects, and identity objects of that very domain pass — the last
    /// without the walk descending, which is sound because every reference that ever enters such
    /// storage is validated so; a reference into the writer's own private region or any other
    /// domain fails before the store (§4.21.7; F-34.3-092, F-34.3-096).
    Owner(Domain),
    /// The export of an exception crossing a transaction's abort boundary (§18.2 step 4,
    /// §19.3–19.6; ADR-019 L.3): `receiving` is the domain the reconstruction is delivered in —
    /// the process's own, its actor's in a turn —, and the verdicts are the receiving domain's
    /// plus "no reference into the attempt's chunks": an identity reference passes only when the
    /// heap places it outside `attempt`'s chunks (`Heap::attempt_of`) and the receiving domain may
    /// hold it — its own pre-attempt storage, shared and protocol objects —, whatever its class,
    /// a safe callable included (§6.9.10, F-34.3-156); one inside fails with
    /// [`Violation::DiscardedAllocation`]. A completed value inside the chunks has no identity
    /// (§1.1): the walk descends into it and the encoder copies it out (L.3). The class rules of
    /// every recipient still apply outside the chunks — an ordinary block, a `Context` and an
    /// owner-bound handle never cross, a schema notwithstanding (§19.11.4) —, and an identity
    /// object of `receiving` passes as [`Recipient::Owner`]'s does, without the walk descending
    /// and without marking an escape. Slice M5.0 fixed the signature, WS-X1.1 built the body.
    AbortBoundary {
        /// The aborted attempt, whose chunks a crossing reference may not point into.
        attempt: AttemptId,
        /// The receiving domain.
        receiving: Domain,
    },
}

/// The admissibility mode (§7.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The reference must be admissible for repeated sharing: no process-owned storage at all.
    RepeatedSharing,
    /// The reference travels with a transfer unit: references into the unit's region pass.
    Transfer,
    /// The reference becomes part of a failure summary, which any process may hold (§19.12.3): it
    /// must only describe, and give nobody access to anything.
    Summary,
}

/// Why a reference may not cross (ADR-011 D.2; the corpus signals `BoundaryViolation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Violation {
    /// A reference into a process-owned region that does not move with the unit.
    ProcessOwned {
        /// The H1 tag (subdivision) of the offending object.
        tag: Tag,
    },
    /// A reference into an actor-owned region (M3; F-34.3-146).
    ActorOwned,
    /// An owned element of a result collection that lies in a shared region ([`validate_shared_result`];
    /// §4.21.2, §11.6): [`ProcessOwned`](Self::ProcessOwned) or [`ActorOwned`](Self::ActorOwned),
    /// reported so that it says what to do instead.
    OwnedResult,
    /// An owner-bound capability: an instance of a class of `OWNER_BOUND_WELL_KNOWN` — `Task`,
    /// `TaskScope`, `ScopedResult`, `ChildAuthority`, `ActorControl`, `SharedStorageControl`,
    /// `OwnedRegion`, `BorrowLease`, `AllocationLease`, `LiveOffer` — or of `RegionControl` (ADR-011 C.5).
    OwnerBound(ClassIndex),
    /// A runtime-protected object of a class the table does not list as a protocol object.
    Runtime(ClassIndex),
    /// An ordinary closure: unrestricted activation (F-34.3-143).
    OrdinaryClosure,
    /// A `Context`.
    Context,
    /// An exception in the unit being published (§4.17.4): it cannot change owner.
    Exception,
    /// A `TransferResult` outside the publication of its unit (§7.5).
    TransferDescriptorOutsidePublication,
    /// A `TransferArgument` at another boundary than that of a message to an actor (§15.11.1).
    TransferArgumentOutsideMessage,
    /// In a failure summary ([`Mode::Summary`]), a reference that does more than describe, or a
    /// request (§19.12.3).
    GivesAccess,
    /// A reference into a unit in escrow (§4.19).
    Escrowed,
    /// A reference into a discarded unit (§4.20.1).
    Discarded,
    /// The walk exceeded [`MAX_OBJECTS`], or its native storage could not be had.
    TooLarge,
    /// An assessment that would need another process's authority (`#requiresValidation`).
    Indeterminate,
    /// A store under a lease ([`Recipient::Owner`]) of a plan or one of its requests
    /// (`CapturePlan`, `BorrowRequest`, `AllocationRequest`) that the destination's graph may not
    /// hold — a request from a lease names a holder-bound handle, a disjoint plan an Array of the
    /// issuer's: the root's own violation, reported so that it says what to do instead (WS-C5;
    /// the integrator's decision on WS-F3.6's question 3). A plan is the runtime's input to its
    /// operation and the kernel makes it in the issuing process's own region whatever allocation
    /// domain is selected; only a container the program allocates itself under a lease (a brace
    /// Array, a collection) meets this refusal.
    PlanUnderLease,
    /// An identity object the aborted transaction allocated, at its abort boundary
    /// ([`Recipient::AbortBoundary`]; §19.5, §6.9.10; ADR-019 L.3): it is discarded with the
    /// attempt's chunks, so no reference to it may survive the rollback, whatever its class.
    DiscardedAllocation,
}

impl Violation {
    /// A short description for `BoundaryViolation` message texts.
    pub const fn describe(self) -> &'static str {
        match self {
            Violation::ProcessOwned { .. } => {
                "a process-owned object cannot cross the boundary: only values, shared objects and protocol objects may"
            }
            Violation::ActorOwned => "an actor-owned object cannot cross the boundary",
            Violation::OwnedResult => {
                "the result collection lies in a shared region, and this element belongs to a process or an actor: let the callback allocate it in the shared region, with allocateDuring:, or collect outside the region"
            }
            // Every class of `OWNER_BOUND_WELL_KNOWN` and `RegionControl`, which the interpreter
            // adds by name (slice WS-K39: the text named four, not `ActorControl` refused in a
            // capture; `owner_bound_text_names_every_owner_bound_class` keeps it whole).
            Violation::OwnerBound(_) => {
                "an owner-bound capability (Task, TaskScope, ScopedResult, ChildAuthority, ActorControl, SharedStorageControl, RegionControl, OwnedRegion, BorrowLease, AllocationLease, LiveOffer) cannot cross the boundary"
            }
            Violation::Runtime(_) => "a runtime-protected object cannot cross the boundary",
            Violation::OrdinaryClosure => {
                "an ordinary block cannot cross the boundary; convert it with asSafeCallable or asSafeCallableUnder:"
            }
            Violation::Context => "a Context cannot cross the boundary",
            Violation::Exception => {
                "an exception cannot change owner with its unit: it belongs to the execution that created it; FailureDescription of: answers a description that can cross"
            }
            Violation::TransferDescriptorOutsidePublication => {
                "a TransferResult crosses only as the result of a transfer-mode child"
            }
            Violation::TransferArgumentOutsideMessage => {
                "a TransferArgument hands a unit to an actor, in a message, and crosses no other boundary"
            }
            Violation::GivesAccess => {
                "a failure summary cannot hold a reference that gives its holder access"
            }
            Violation::Escrowed => "a reference into a unit in escrow cannot cross the boundary",
            Violation::Discarded => "a reference into a discarded unit cannot cross the boundary",
            Violation::TooLarge => "what the reference reaches is too large to validate",
            Violation::Indeterminate => "the assessment needs another process's authority",
            Violation::PlanUnderLease => {
                "a plan's requests name the issuer's leases and storage, which a lease's destination may not hold: assemble the plan outside the lease selection — compose it with , or CapturePlan build:, which make it in the process's own region — instead of in a container allocated under the lease"
            }
            Violation::DiscardedAllocation => {
                "an object allocated inside the aborted transaction cannot cross its abort boundary: it is discarded with the attempt"
            }
        }
    }
}

impl Violation {
    /// [`describe`](Self::describe) for an argument of a message or of an actor's creation: a
    /// `TransferResult` there says what takes its place (§15.11.1).
    pub const fn describe_argument(self) -> &'static str {
        match self {
            Violation::TransferDescriptorOutsidePublication => {
                "a TransferResult is what a producer answers, and no argument of a message: send TransferArgument root: aRoot unit: aUnit in its place"
            }
            other => other.describe(),
        }
    }
}

/// Who a transfer unit goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Receiving {
    /// The receiving domain.
    pub domain: Domain,
    /// Whether a member may refer to what that domain owns already: a reference that the sender of a
    /// message has kept, to something that is the receiving actor's by now (§15.11.4).
    pub kept: bool,
}

impl From<Domain> for Receiving {
    fn from(domain: Domain) -> Receiving {
        Receiving {
            domain,
            kept: false,
        }
    }
}

/// The regions of the units that change their owner in one event: one unit, or all those of a message or of the
/// creation of an actor (§15.11.3, §7.5). Whatever refers from one of them into another goes along with both, so that is an
/// internal reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Units(Box<[RegionId]>);

impl From<RegionId> for Units {
    fn from(region: RegionId) -> Units {
        Units(Box::new([region]))
    }
}

impl From<&[RegionId]> for Units {
    fn from(regions: &[RegionId]) -> Units {
        let mut regions = regions.to_vec();
        regions.sort_unstable();
        regions.dedup();
        Units(regions.into())
    }
}

impl Units {
    /// The place of `region` among them, in the order of [`regions`](Self::regions).
    pub fn position(&self, region: RegionId) -> Option<usize> {
        match &*self.0 {
            [one] => (*one == region).then_some(0),
            all => all.binary_search(&region).ok(),
        }
    }

    /// Whether the unit of `region` is one of them.
    pub fn contains(&self, region: RegionId) -> bool {
        self.position(region).is_some()
    }

    /// Their regions, each once.
    pub fn regions(&self) -> &[RegionId] {
        &self.0
    }
}

/// What the arguments of a message carry along (§15.11.2, §15.11.3), noted by [`validate_message`].
#[derive(Debug)]
pub struct MessageWalk {
    /// Who sends it.
    sender: Principal,
    /// The receiving actor, if references into its storage pass.
    kept: Option<ActorId>,
    carried: RefCell<Carried>,
}

/// The findings of a [`MessageWalk`].
#[derive(Debug, Default)]
pub struct Carried {
    /// The transfer arguments, each once: the same one reached again is one transfer. No roots: nothing may
    /// allocate before the caller has made them such.
    pub arguments: Vec<Oop>,
    /// The sealed regions of the sender into which something refers, with the violation that it is unless
    /// the region goes along with the message.
    pub into: Vec<(RegionId, Violation)>,
}

impl MessageWalk {
    /// For a message that `sender` sends.
    pub fn new(sender: impl Into<Principal>) -> MessageWalk {
        MessageWalk {
            sender: sender.into(),
            kept: None,
            carried: RefCell::default(),
        }
    }

    /// From now on a reference into the storage of `actor`, who receives the message, passes. For a sender that is
    /// neither the actor nor a structured child of its turn: such a one can have it only from the time before
    /// the actor became the owner, and it gives the actor nothing that it doesn't own (§15.11.4, §7.5).
    pub fn admit_kept(&mut self, actor: ActorId) {
        self.kept = Some(actor);
    }

    /// What has been found.
    pub fn carried(self) -> Carried {
        self.carried.into_inner()
    }

    fn note_argument(&self, argument: Oop) {
        let found = &mut self.carried.borrow_mut().arguments;
        if !found.contains(&argument) {
            found.push(argument);
        }
    }

    /// Whether the region `id` is a unit of the sender's, and if so notes that something refers into it.
    fn refers_into(&self, tables: &AuthorityTables, id: RegionId, otherwise: Violation) -> bool {
        let unit = (tables.region(id)).is_some_and(|region| {
            region.sealed.is_some() && region.escrow.is_none() && self.sender.holds(region.domain)
        });
        if unit {
            let into = &mut self.carried.borrow_mut().into;
            if into.iter().all(|&(noted, _)| noted != id) {
                into.push((id, otherwise));
            }
        }
        unit
    }
}

/// The well-known positions of the owner-bound classes (ADR-011 C.5), which fail with
/// [`Violation::OwnerBound`]; `RegionControl` is not well known and is added by name
/// ([`BoundaryKinds::add_owner_bound`]) — by the interpreter, `mt_interp::Interpreter::new`, the
/// second of the runtime's two lists (slice WS-K41). [`Violation::describe`] names every one.
const OWNER_BOUND_WELL_KNOWN: [usize; 10] = [
    w::TASK,
    w::SHARED_STORAGE_CONTROL,
    w::OWNED_REGION,
    w::ACTOR_CONTROL,
    // ADR-018 A.2: a task-scope handle is owner-bound (§8.11.2), and so are its results and the
    // authority handles of structured children; a lease is usable only by its designated
    // execution (§7.5).
    w::TASK_SCOPE,
    w::SCOPED_RESULT,
    w::CHILD_AUTHORITY,
    w::BORROW_LEASE,
    w::ALLOCATION_LEASE,
    // ADR-041 J.5 (§19.12.9): the right to answer an offer stays with the supervising process.
    w::LIVE_OFFER,
];

/// The class table of the engine (ADR-011 C.5), built from the well-known classes at start-up
/// with [`BoundaryKinds::from_well_known`]; classes that are not well known (`RegionControl`) are
/// added by name through [`BoundaryKinds::add_owner_bound`] and friends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoundaryKinds {
    /// Protocol objects: pass and stop the walk.
    pass: Vec<ClassIndex>,
    /// Owner-bound capabilities: fail with [`Violation::OwnerBound`].
    owner_bound: Vec<ClassIndex>,
    /// Never admissible: fail with [`Violation::Runtime`] (the storage object of a
    /// `SharedStorage`, which is never application-visible).
    reject: Vec<ClassIndex>,
    /// `BlockClosure`.
    closure: Option<ClassIndex>,
    /// `Context`.
    context: Option<ClassIndex>,
    /// `VariableEnvironment`: where an activation's variables lie, of which no program has one.
    environment: Option<ClassIndex>,
    /// `Exception`, for itself and its subclasses.
    exception: Option<ClassIndex>,
    /// `TransferResult`.
    transfer_result: Option<ClassIndex>,
    /// The classes whose instances the runtime makes and that are an identity and nothing more:
    /// `Process` (§8.11.7) and those of `true` and `false`.
    identities: Vec<ClassIndex>,
    /// `Metaclass`: the class of every class object's class, so that class objects are
    /// recognised structurally.
    metaclass: Option<ClassIndex>,
    /// The plan classes — `BorrowRequest`, `AllocationRequest`, and `CapturePlan` added by name:
    /// a store under a lease refused for one of them reports [`Violation::PlanUnderLease`].
    plan_elements: Vec<ClassIndex>,
    /// `BorrowRequest` and `AllocationRequest` (§4.11.2): in no failure summary. A `CapturePlan`
    /// counts by what it holds.
    requests: Vec<ClassIndex>,
    /// `FootprintDescriptor`, added by name: what a registered footprint covers lies in the last slot, which
    /// no recipient reads (`FootprintDescriptor >> target` asks who may), so a descriptor crosses without
    /// a question for it (§4.11.2: it grants nothing).
    descriptor: Option<ClassIndex>,
    /// `TransferArgument`, added by name: it crosses with a message to an actor alone (§15.11.1).
    transfer_argument: Option<ClassIndex>,
}

impl BoundaryKinds {
    /// Builds the table from the image's well-known classes: `lookup(position)` answers the
    /// class index at a position of `mt_core::layout::well_known_classes`, or `None` when the
    /// image lacks the class.
    pub fn from_well_known(lookup: &dyn Fn(usize) -> Option<ClassIndex>) -> BoundaryKinds {
        let collect = |positions: &[usize]| positions.iter().filter_map(|&p| lookup(p)).collect();
        BoundaryKinds {
            pass: collect(&[
                w::FUTURE,
                w::CANCELLATION_CAPABILITY,
                w::PROCESS,
                w::TRANSFER_RECEIVER,
                w::SHARED_REFERENCE,
                w::SAFE_CALLABLE,
                w::COMPILED_METHOD,
                w::COMPILED_BLOCK,
                w::CAPTURE_MANIFEST,
                w::VALUE_DESCRIPTOR,
                w::METACLASS,
                w::CLASS,
                w::OUTCOME,
                w::FAILURE_DESCRIPTION,
                w::CANCELLATION_DESCRIPTION,
                w::TRANSFER_UNIT,
                // ADR-017 A.1: an actor reference crosses every boundary and stops the walk.
                w::ACTOR_REFERENCE,
                // ADR-019 A.2, J.1: a SharedRegion is a protocol object, boundary-shareable (§4.14.5:
                // "a boundary-shareable capability to allocate into it"); the RegionControl it
                // holds is owner-bound and answered to the manager only.
                w::SHARED_REGION,
            ]),
            owner_bound: collect(&OWNER_BOUND_WELL_KNOWN),
            // An accepted message never leaves the runtime (ADR-017 A.1).
            reject: collect(&[w::SHARED_STORAGE, w::ACTOR_MESSAGE]),
            closure: lookup(w::BLOCK_CLOSURE),
            context: lookup(w::CONTEXT),
            environment: lookup(w::VARIABLE_ENVIRONMENT),
            exception: lookup(w::EXCEPTION),
            transfer_result: lookup(w::TRANSFER_RESULT),
            identities: collect(&[w::PROCESS, w::TRUE_CLASS, w::FALSE_CLASS]),
            metaclass: lookup(w::METACLASS),
            plan_elements: collect(&[w::BORROW_REQUEST, w::ALLOCATION_REQUEST]),
            requests: collect(&[w::BORROW_REQUEST, w::ALLOCATION_REQUEST]),
            descriptor: None,
            transfer_argument: None,
        }
    }

    /// Names the class of the transfer arguments.
    pub fn set_transfer_argument(&mut self, class: ClassIndex) {
        self.transfer_argument = Some(class);
    }

    /// Names the class of the footprint descriptors.
    pub fn set_descriptor(&mut self, class: ClassIndex) {
        self.descriptor = Some(class);
    }

    /// How many slots of `oop` the walk judges: all of them, but for a descriptor's last.
    pub fn judged_slots(&self, heap: &Heap, oop: Oop) -> usize {
        let len = heap.len(oop);
        if len == fd::SLOT_COUNT
            && self.descriptor.is_some()
            && heap.class_index_of(oop) == self.descriptor
        {
            fd::READABLE_SLOTS
        } else {
            len
        }
    }

    /// Adds a protocol class (passes, stops the walk).
    pub fn add_pass(&mut self, class: ClassIndex) {
        if !self.pass.contains(&class) {
            self.pass.push(class);
        }
    }

    /// Adds an owner-bound class (fails with [`Violation::OwnerBound`]).
    pub fn add_owner_bound(&mut self, class: ClassIndex) {
        if !self.owner_bound.contains(&class) {
            self.owner_bound.push(class);
        }
    }

    /// Adds a class that never crosses (fails with [`Violation::Runtime`]).
    pub fn add_reject(&mut self, class: ClassIndex) {
        if !self.reject.contains(&class) {
            self.reject.push(class);
        }
    }

    /// Adds a plan class (`CapturePlan`, which is not well known): a refused store of one of its
    /// instances under a lease reports [`Violation::PlanUnderLease`].
    pub fn add_plan_element(&mut self, class: ClassIndex) {
        if !self.plan_elements.contains(&class) {
            self.plan_elements.push(class);
        }
    }

    /// Whether `oop` is a plan or a request (an instance of a class of `plan_elements`).
    fn is_plan_element(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap
                .class_index_of(oop)
                .is_some_and(|class| self.plan_elements.contains(&class))
    }

    /// Whether `class` is `Exception` or inherits from it, by the class table (§1.11). At most 256
    /// steps, as `Interpreter::is_exception_class` walks.
    fn is_exception_class(&self, heap: &Heap, class: ClassIndex) -> bool {
        self.exception.is_some()
            && std::iter::successors(Some(class), |&at| heap.classes().get(at)?.superclass)
                .take(256)
                .any(|at| Some(at) == self.exception)
    }

    /// The verdict for an object of class `class` inside the unit being published: an internal
    /// reference moves with the unit (§7.5), and its own fields are the unit's outgoing
    /// references, which transfer acceptance validates (§4.17.2). An exception cannot change owner
    /// (§4.17.4); a block and a `Context` have failed by their class before.
    fn unit_member(&self, heap: &Heap, class: Option<ClassIndex>) -> Result<Next, Violation> {
        if class.is_some_and(|class| self.is_exception_class(heap, class)) {
            return Err(Violation::Exception);
        }
        Ok(Next::Descend)
    }

    /// The verdict for `oop` in a failure summary ([`Mode::Summary`]): completed values and
    /// read-only identity objects by what they hold, classes, process identities, `nil` and the
    /// booleans as they are.
    fn described(&self, heap: &Heap, oop: Oop) -> Result<Next, Violation> {
        let class = heap.class_index_of(oop);
        let among = |classes: &[ClassIndex]| class.is_some_and(|class| classes.contains(&class));
        let tag = heap.tag(oop);
        let fixed = tag == Tag::RUNTIME || tag.0 == IMAGE_SHARED_TAG;
        if oop == heap.nil()
            || (fixed && among(&self.identities))
            || self.is_class_object(heap, oop)
        {
            return Ok(Next::Stop);
        }
        let refused = among(&self.owner_bound)
            || among(&self.reject)
            || (class.is_some() && class == self.transfer_result);
        if tag != Tag::VALUE || refused {
            return Err(Violation::GivesAccess);
        }
        Ok(Next::Descend)
    }

    /// Whether `oop` is a class object: an instance of a metaclass.
    pub fn is_class_object(&self, heap: &Heap, oop: Oop) -> bool {
        let Some(metaclass) = self.metaclass else {
            return false;
        };
        let Some(class) = heap.class_index_of(oop) else {
            return false;
        };
        heap.classes()
            .get(class)
            .is_some_and(|record| heap.class_index_of(record.class_object) == Some(metaclass))
    }
}

/// What a structured validation admits beyond its recipient's verdicts (ADR-018 B.4), and where
/// an admitted reference goes (A9.1: the default allocation leases it escapes from are marked).
#[derive(Clone, Copy)]
enum Extra<'a> {
    /// Nothing more.
    None,
    /// [`validate_result`]: storage a live grant held by this pid covers, or its own default
    /// allocation lease's storage; the reference goes to that invoker.
    Borrowed(u64),
    /// [`validate_receiver`]: nothing more, and no exception.
    Receiver,
    /// [`validate_structured`]: storage in a footprint of the accepted plan.
    Plan(&'a [&'a LentStorage]),
    /// [`validate_store_into`]: nothing more; the reference goes into storage of this
    /// subdivision.
    Store(SubdivisionId),
    /// [`validate_message`]: transfer arguments, and references into the sender's units, which the caller
    /// has to find among those that go along.
    Message(&'a MessageWalk),
}

/// Whether `extra` admits the identity object `oop` (tagged `tag`): its storage lies in what the
/// invoker borrows, or in a footprint the plan grants the child. Such an object passes and the
/// walk stops there, as for an identity object of [`Recipient::Owner`]'s domain: what enters
/// borrowed storage is validated for its owner's graph (B.4 step 5).
fn extra_admits(
    heap: &Heap,
    tables: &AuthorityTables,
    oop: Oop,
    tag: Tag,
    extra: Extra<'_>,
) -> bool {
    match extra {
        Extra::None | Extra::Receiver | Extra::Store(_) => false,
        Extra::Message(walk) => tables.region_of_tag(tag).is_some_and(|region| {
            let owner = tables.region(region).map(|r| r.domain);
            if walk
                .kept
                .is_some_and(|actor| owner == Some(Domain::Actor(actor)))
            {
                return true;
            }
            let otherwise = match owner {
                Some(Domain::Actor(_)) => Violation::ActorOwned,
                _ => Violation::ProcessOwned { tag },
            };
            walk.refers_into(tables, region, otherwise)
        }),
        Extra::Borrowed(pid) => {
            let hash = heap.ident_hash(oop);
            tables
                .grants_held_by(pid)
                .any(|g| tables.grant_covers_object(g, tag, oop, hash))
                || tables.default_covers(mt_core::Pid(pid), SubdivisionId(tag.0))
        }
        Extra::Plan(lent) => lent.iter().any(|lent| lent.holds(tables, oop, tag)),
    }
}

/// Marks the default allocation leases an admitted identity object tagged `tag` escapes from
/// (ADR-018 A9.1): for a result, those beneath the invoker's own default storage — or every one
/// on the object's chain when the invoker has none —; for a store, those beneath the target
/// storage's chain. A plan's coverage passes storage to a structured child, which settles before
/// the storage's holder: no escape.
fn note_escape(tables: &AuthorityTables, tag: Tag, extra: Extra<'_>) {
    let target = match extra {
        // What lies in a unit that goes along stays where it is.
        Extra::Plan(_) | Extra::Message(_) => return,
        Extra::None | Extra::Receiver => None,
        Extra::Borrowed(pid) => tables.default_sub_of(mt_core::Pid(pid)),
        Extra::Store(target) => Some(target),
    };
    tables.note_escape(tag, target);
}

/// What the classification of one reference tells the walk to do next.
enum Next {
    /// Admissible as a whole; do not look inside.
    Stop,
    /// Admissible itself; judge every pointer field.
    Descend,
}

fn classify(
    heap: &Heap,
    tables: &AuthorityTables,
    kinds: &BoundaryKinds,
    oop: Oop,
    recipient: Recipient,
    mode: Mode,
    extra: Extra<'_>,
) -> Result<Next, Violation> {
    // A failure summary has no request, wherever it lies; any other value without references is
    // looked into for one (§19.12.3).
    if mode == Mode::Summary {
        let class = heap.class_index_of(oop);
        if class.is_some_and(|class| kinds.requests.contains(&class)) {
            return Err(Violation::GivesAccess);
        }
        if heap.is_reference_free(oop) {
            return Ok(Next::Descend);
        }
    }
    // 0. The abort boundary (ADR-019 L.3; §19.5): an object the aborted attempt allocated is
    // discarded with its chunks. An identity object fails whatever its class — a protocol object
    // included: a safe callable's shareable template does not save it (§6.9.10, F-34.3-156) —;
    // a completed value has no identity (§1.1), so the walk judges its references and the encoder
    // copies it out.
    if let Recipient::AbortBoundary { attempt, .. } = recipient
        && heap.attempt_of(oop) == Some(attempt)
    {
        return if heap.branch(oop) == Branch::Value && heap.is_completed(oop) {
            Ok(Next::Descend)
        } else {
            Err(Violation::DiscardedAllocation)
        };
    }
    // `classify` sees references only (`walk` passes no immediate), so H0 is read once here.
    let h0 = heap.header0(oop);
    // 1a. A stand-in of a remote object (ADR-T01 D.1; the decision T10): passes and stops the
    // walk wherever a protocol object such as an `ActorReference` does — its body is its OID and
    // its timeline, immutable bytes that grant nothing (TESSERA §6.3: an OID is no capability). A
    // summary holds neither: what is sent to a stand-in reaches its home (§19.12.3).
    if h0.remote() {
        return match mode {
            Mode::Summary => Err(Violation::GivesAccess),
            _ => Ok(Next::Stop),
        };
    }
    if mode == Mode::Summary {
        return kinds.described(heap, oop);
    }
    let class = Some(h0.class_index());
    let tag = heap.tag(oop);
    // 1. Class rules. Only the runtime makes a runtime-protected object, so the class says what it
    // is; an instance a program made itself has its owner's tag and hides nothing (§28.2).
    if let Some(class) = class {
        if tag == Tag::RUNTIME && kinds.pass.contains(&class) {
            return Ok(Next::Stop);
        }
        if tag == Tag::RUNTIME && Some(class) == kinds.transfer_argument {
            let Extra::Message(walk) = extra else {
                return Err(Violation::TransferArgumentOutsideMessage);
            };
            walk.note_argument(oop);
            return Ok(Next::Stop);
        }
        if kinds.owner_bound.contains(&class) {
            return Err(Violation::OwnerBound(class));
        }
        if kinds.reject.contains(&class) {
            return Err(Violation::Runtime(class));
        }
        if Some(class) == kinds.closure {
            return Err(Violation::OrdinaryClosure);
        }
        if Some(class) == kinds.context || Some(class) == kinds.environment {
            return Err(Violation::Context);
        }
        if Some(class) == kinds.transfer_result && mode == Mode::RepeatedSharing {
            return Err(Violation::TransferDescriptorOutsidePublication);
        }
    }
    // 2. Completed values and read-only identity objects: look inside.
    if tag == Tag::VALUE {
        return Ok(Next::Descend);
    }
    // 3. Runtime-protected objects: classes pass, everything else is reached by primitives only.
    if tag == Tag::RUNTIME {
        if kinds.is_class_object(heap, oop) {
            return Ok(Next::Stop);
        }
        return Err(match class {
            Some(class) => Violation::Runtime(class),
            None => Violation::Indeterminate,
        });
    }
    // 4. The image's shared domain.
    if tag.0 == IMAGE_SHARED_TAG {
        return Ok(Next::Stop);
    }
    // A structured validation's coverage (ADR-018 B.4): borrowed storage, plan footprints.
    if extra_admits(heap, tables, oop, tag, extra) {
        note_escape(tables, tag, extra);
        return Ok(Next::Stop);
    }
    // 5. The owning domain decides.
    let region = tables.region_of_tag(tag);
    let domain = region.and_then(|r| tables.region(r)).map(|r| r.domain);
    // A store under a lease (ADR-018 B.4 step 5): an identity object of the destination's very
    // domain passes and stops the walk.
    if let (Recipient::Owner(owner), Some(d)) = (recipient, domain)
        && owner == d
        && matches!(d, Domain::Process(_) | Domain::Actor(_))
    {
        if matches!(extra, Extra::Receiver) {
            kinds.unit_member(heap, class)?;
        }
        note_escape(tables, tag, extra);
        return Ok(Next::Stop);
    }
    // The abort boundary's receiving domain (ADR-019 L.3; §19.4): its own storage from before the
    // attempt keeps its identity — the rollback restores its contents — and the reference stays
    // with its owner, so no escape is marked.
    if let (Recipient::AbortBoundary { receiving, .. }, Some(d)) = (recipient, domain)
        && receiving == d
        && matches!(d, Domain::Process(_) | Domain::Actor(_))
    {
        return Ok(Next::Stop);
    }
    // What the receiving actor owns already, and the sender of the unit has kept a reference to (§15.11.4).
    if let Recipient::Transfer { recipient, .. } = recipient
        && recipient.kept
        && domain == Some(recipient.domain)
    {
        return Ok(Next::Stop);
    }
    match domain {
        Some(Domain::Shared) => Ok(Next::Stop),
        Some(Domain::Process(owner)) => {
            if let Recipient::Transfer { unit, .. } = recipient
                && mode == Mode::Transfer
                && region == Some(unit)
            {
                return kinds.unit_member(heap, class);
            }
            match recipient {
                Recipient::Assessment { by } if owner != by.0 || mode == Mode::Transfer => {
                    Err(Violation::Indeterminate)
                }
                _ => Err(Violation::ProcessOwned { tag }),
            }
        }
        Some(Domain::Actor(_)) => {
            // A unit an actor's turn publishes (a request in transfer mode, ADR-017 D.1): its
            // internal references move with it, as for a process's unit.
            if let Recipient::Transfer { unit, .. } = recipient
                && mode == Mode::Transfer
                && region == Some(unit)
            {
                return kinds.unit_member(heap, class);
            }
            Err(Violation::ActorOwned)
        }
        Some(Domain::Escrow) => Err(Violation::Escrowed),
        Some(Domain::Discarded) => Err(Violation::Discarded),
        Some(Domain::Runtime) => Err(match class {
            Some(class) => Violation::Runtime(class),
            None => Violation::Indeterminate,
        }),
        // An unknown or retired tag (ADR-018 G.3): a retired actor tag classifies as its region
        // did, actor-owned, a retired discard's as discarded (WS-A7, slice A7.4); anything else as
        // an unknown tag always has.
        None => match tables.retired_tag_kind(tag) {
            Some(RetiredKind::Actor) => Err(Violation::ActorOwned),
            Some(RetiredKind::Discarded) => Err(Violation::Discarded),
            Some(RetiredKind::Process) | None => match recipient {
                Recipient::Assessment { .. } => Err(Violation::Indeterminate),
                _ => Err(Violation::ProcessOwned { tag }),
            },
        },
    }
}

/// What the walk over a transfer unit does with a reference that may go along ([`judge_member`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    /// It may go along as a whole: a shared or a protocol object, which holds nothing of the unit.
    Whole,
    /// An object that the recipient owns already ([`Receiving::kept`]). Nothing behind it is judged, but it may hold
    /// something of the unit, from the time when the unit was the recipient's.
    Theirs,
    /// An object of the unit, a completed value or a read-only object: what it refers to is judged too.
    Inside,
}

/// The verdict on one reference that a member of `units` holds, or that designates one, as they go to `to`
/// together (§4.17.4, §15.11.3): [`Recipient::Transfer`]'s of the walk, one reference at a time, for the
/// walk that lets others go on in between (`mt_interp::unit_members`). `oop` is a reference.
pub fn judge_member(
    heap: &Heap,
    tables: &AuthorityTables,
    oop: Oop,
    units: &Units,
    to: Receiving,
) -> Result<Member, Violation> {
    // The unit in which the object lies, if it lies in one of them, and otherwise any: then it makes no difference.
    let unit = match units.regions() {
        [one] => *one,
        all => (tables.region_of_tag(heap.tag(oop)))
            .filter(|&region| units.contains(region))
            .unwrap_or(all[0]),
    };
    let recipient = Recipient::Transfer {
        unit,
        recipient: to,
    };
    let kinds = tables.boundary_kinds();
    match classify(
        heap,
        tables,
        kinds,
        oop,
        recipient,
        Mode::Transfer,
        Extra::None,
    )? {
        Next::Descend => Ok(Member::Inside),
        Next::Stop if to.kept => {
            let region = tables.region_of_tag(heap.tag(oop));
            let owner = region.and_then(|id| tables.region(id)).map(|r| r.domain);
            Ok(match owner == Some(to.domain) {
                true => Member::Theirs,
                false => Member::Whole,
            })
        }
        Next::Stop => Ok(Member::Whole),
    }
}

/// What a reference is that the owner of a transfer unit holds ([`AuthorityTables::holding`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    /// Nothing behind it is the owner's, so it leads to no object of the unit: every store that could have
    /// put one there is validated for its recipient.
    Foreign,
    /// An object of the unit.
    Member,
    /// An ordinary block of the owner: it holds what it has captured.
    Closure,
    /// An activation's environment. It holds its receiver and its variables while the activation runs or a block
    /// of it is there. Its `Context` holds nothing (§28.1) and is [`Foreign`](Self::Foreign).
    Environment,
    /// Any other storage of the owner, or an object that the runtime keeps for it: it holds what it refers to.
    Storage,
    /// A completed value or a read-only object. It holds what it refers to, and others may hold it too.
    Value,
}

impl Holding {
    /// Whether nobody but the owner and the unit can hold the object, so that it is decided here whether
    /// anybody does.
    pub const fn is_exclusive(self) -> bool {
        !matches!(self, Holding::Foreign | Holding::Value)
    }
}

/// Whose storage is looked through for an object of a unit ([`AuthorityTables::holding`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holders {
    /// The owner's alone: nobody else can hold one.
    Owner {
        /// The process, or the actor.
        domain: Domain,
        /// The fresh storage of a structured child's default allocation lease: its region is the invoker's, and
        /// what the child has put there it holds itself (§4.21.5).
        default: Option<SubdivisionId>,
    },
    /// That of every process and actor.
    Everybody,
}

impl AuthorityTables {
    /// What the reference `oop` is for the one of `holders` who holds it, as `units` go (§4.12.4).
    pub fn holding(&self, heap: &Heap, oop: Oop, units: &Units, holders: Holders) -> Holding {
        if heap.is_reference_free(oop) {
            return Holding::Foreign;
        }
        let h0 = heap.header0(oop);
        if h0.remote() {
            return Holding::Foreign;
        }
        let kinds = self.boundary_kinds();
        let class = Some(h0.class_index());
        let among = |classes: &[ClassIndex]| class.is_some_and(|class| classes.contains(&class));
        let tag = heap.tag(oop);
        if tag == Tag::RUNTIME {
            return if class == kinds.environment {
                Holding::Environment
            } else if class == kinds.context
                || among(&kinds.pass)
                || among(&kinds.reject)
                || kinds.is_class_object(heap, oop)
            {
                Holding::Foreign
            } else {
                Holding::Storage
            };
        }
        if tag == Tag::VALUE {
            return Holding::Value;
        }
        if tag.0 == IMAGE_SHARED_TAG {
            return Holding::Foreign;
        }
        let Some(region) = self.region_of_tag(tag) else {
            return Holding::Foreign;
        };
        if units.contains(region) {
            return Holding::Member;
        }
        let owned = match holders {
            Holders::Owner { domain, default } => {
                self.region(region).is_some_and(|r| r.domain == domain)
                    || default.is_some_and(|sub| self.lies_beneath(tag, sub))
            }
            Holders::Everybody => self
                .region(region)
                .is_some_and(|r| r.domain != Domain::Shared),
        };
        match owned {
            false => Holding::Foreign,
            true if class == kinds.closure => Holding::Closure,
            true => Holding::Storage,
        }
    }

    /// The explicitly created regions of `holders` with a registered range or subregion, but `except`.
    pub fn registered_regions(&self, holders: Holders, except: &Units) -> Vec<RegionId> {
        let theirs = |domain| match holders {
            Holders::Owner { domain: owner, .. } => domain == owner,
            Holders::Everybody => domain != Domain::Shared,
        };
        let mut regions: Vec<RegionId> = self
            .registrations_by_region()
            .filter(|&region| !except.contains(region))
            .filter(|&region| self.region(region).is_some_and(|r| theirs(r.domain)))
            .collect();
        regions.sort_unstable_by_key(|region| region.0);
        regions.dedup();
        regions
    }

    /// Whether the storage tagged `tag` lies in `sub` or beneath it.
    fn lies_beneath(&self, tag: Tag, sub: SubdivisionId) -> bool {
        std::iter::successors(Some(SubdivisionId(tag.0)), |at| {
            self.subdivision(at.tag()).and_then(|r| r.parent)
        })
        .any(|at| at == sub)
    }
}

/// Validates that `root` may cross to `recipient` in `mode` (§7; ADR-011 D.2) against the tables
/// every worker shares (one read lock for the walk; the installed [`BoundaryKinds`] are the
/// tables'). Allocates nothing on the heap; looks at each object once and descends into
/// [`MAX_OBJECTS`] identity objects at most. Answers the verdict with its decider (ADR-020 D.3; the
/// module documentation).
pub fn validate(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    root: Oop,
    recipient: Recipient,
    mode: Mode,
) -> Decided<Result<(), Violation>> {
    // ADR-037 C.4 (slice WS-Y3): a crossing escapes the value's closure first — a reference-free
    // completed value, which rule 0 passes in O(1), as the one object it is (WS-Y1's amendment:
    // completion escapes nothing; the crossing does).
    heap.local_escape(root);
    // A reference-free value (ADR-016 §2) needs no table: admitted before the read lock.
    if !root.is_reference() || passes_unseen(heap, root, mode) {
        return boundary_free();
    }
    let tables = tables.read();
    boundary_decider(validate_in(
        heap,
        &tables,
        tables.boundary_kinds(),
        root,
        recipient,
        mode,
    ))
}

/// [`validate`] for one argument of a message to `actor` (§15.11.3; ADR-017 B.2): transfer arguments cross
/// with it, in a value or a read-only Array too, and so does a reference into a unit of the sender's.
/// `walk` notes both for all arguments of the message, and the caller decides once it has seen every
/// argument whether those units go along. Allocates nothing on the heap.
pub fn validate_message(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    argument: Oop,
    actor: ActorId,
    walk: &MessageWalk,
) -> Decided<Result<(), Violation>> {
    heap.local_escape(argument);
    if !argument.is_reference() || passes_unseen(heap, argument, Mode::RepeatedSharing) {
        return boundary_free();
    }
    let tables = tables.read();
    boundary_decider(self::walk(
        heap,
        &tables,
        tables.boundary_kinds(),
        argument,
        Recipient::Actor(actor),
        Mode::RepeatedSharing,
        Extra::Message(walk),
    ))
}

/// [`validate`] for a store under a lease into storage tagged `target` (ADR-018 B.4 step 5, F.4):
/// `Recipient::Owner(domain)`, and the default allocation leases an admitted identity object
/// escapes from are marked (A9.1). Allocates nothing on the heap. Answers the verdict with its
/// decider (ADR-020 D.3).
pub fn validate_store_into(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    value: Oop,
    domain: Domain,
    target: Tag,
) -> Decided<Result<(), Violation>> {
    // ADR-037 C.4 (slice WS-Y3): a crossing escapes the value's closure (rule 0's in O(1)).
    heap.local_escape(value);
    if !value.is_reference() || heap.is_reference_free(value) {
        return boundary_free();
    }
    let tables = tables.read();
    let kinds = tables.boundary_kinds();
    let recipient = Recipient::Owner(domain);
    boundary_decider(
        walk(
            heap,
            &tables,
            kinds,
            value,
            recipient,
            Mode::RepeatedSharing,
            Extra::Store(SubdivisionId(target.0)),
        )
        .map_err(|violation| {
            if kinds.is_plan_element(heap, value) {
                Violation::PlanUnderLease
            } else {
                violation
            }
        }),
    )
}

/// [`validate`] over plain tables and an explicit class table (the engine proper). A store
/// under a lease ([`Recipient::Owner`]) of a plan or a request that fails answers
/// [`Violation::PlanUnderLease`] in place of the violation the walk found, so that the
/// `BoundaryViolation` says to assemble the plan outside the lease selection; the verdict is the
/// same.
pub fn validate_in(
    heap: &Heap,
    tables: &AuthorityTables,
    kinds: &BoundaryKinds,
    root: Oop,
    recipient: Recipient,
    mode: Mode,
) -> Result<(), Violation> {
    walk(heap, tables, kinds, root, recipient, mode, Extra::None).map_err(|violation| {
        match recipient {
            Recipient::Owner(_) if kinds.is_plan_element(heap, root) => Violation::PlanUnderLease,
            _ => violation,
        }
    })
}

/// The walk of [`validate_in`] with a structured validation's coverage.
fn walk(
    heap: &Heap,
    tables: &AuthorityTables,
    kinds: &BoundaryKinds,
    root: Oop,
    recipient: Recipient,
    mode: Mode,
    extra: Extra<'_>,
) -> Result<(), Violation> {
    if !root.is_reference() {
        return Ok(());
    }
    // A reference-free completed value (ADR-016 §2, FORMAT bit 14) holds no identity reference
    // at any depth: admissible at once for every recipient, whatever its size and depth, without
    // the walk and without allocating its stack.
    if passes_unseen(heap, root, mode) {
        return Ok(());
    }
    // The common cases — a shared object, a protocol object, an owned object — need no stack.
    match classify(heap, tables, kinds, root, recipient, mode, extra)? {
        Next::Stop => return Ok(()),
        Next::Descend => {}
    }
    if !heap.format(root).holds_oops() {
        return Ok(());
    }
    let mut stack: Vec<Oop> = Vec::new();
    let mut visited: HashSet<u64> = HashSet::new();
    visited.insert(root.raw());
    let mut objects = 0;
    descend(heap, kinds, root, mode, &mut stack, &mut objects)?;
    while let Some(oop) = stack.pop() {
        if visited.try_reserve(1).is_err() {
            return Err(Violation::TooLarge);
        }
        if !visited.insert(oop.raw()) {
            continue;
        }
        match classify(heap, tables, kinds, oop, recipient, mode, extra)? {
            Next::Stop => {}
            Next::Descend => descend(heap, kinds, oop, mode, &mut stack, &mut objects)?,
        }
    }
    Ok(())
}

/// What an accepted plan lends a structured child, as [`validate_structured`] asks about it (ADR-018
/// B.4, A.7): the objects of which it lends ranges and the subdivisions that it lends whole, each once
/// and in order, so that a captured object is looked up, however many parts the plan names. Made
/// before the acceptance from the coverage of the plan's requests, in which an object is confirmed by
/// identity (B.2). Its oops are no roots: nothing may allocate between its making and the last verdict.
#[derive(Clone, Debug, Default)]
pub struct LentStorage {
    objects: Vec<Oop>,
    subdivisions: Vec<SubdivisionId>,
}

impl LentStorage {
    /// What `coverages` cover together.
    pub fn of<'a>(coverages: impl Iterator<Item = &'a Coverage>) -> LentStorage {
        let mut lent = LentStorage::default();
        coverages.for_each(|coverage| lent.add(coverage));
        lent.objects.sort_unstable();
        lent.objects.dedup();
        lent.subdivisions.sort_unstable();
        lent.subdivisions.dedup();
        lent
    }

    fn add(&mut self, coverage: &Coverage) {
        match coverage {
            Coverage::Range { target, .. } => self.objects.push(*target),
            Coverage::Subtree(sub) => self.subdivisions.push(*sub),
            Coverage::Union(parts) => parts.iter().for_each(|part| self.add(part)),
            // A shared storage's cells are no identity object's storage, and no borrow is of fresh one.
            Coverage::SharedCells { .. } | Coverage::Fresh(_) => {}
        }
    }

    /// Whether the storage of `oop` (tagged `tag`) lies in it (§4.13.1): a range of the object, or a
    /// subdivision around its own.
    fn holds(&self, tables: &AuthorityTables, oop: Oop, tag: Tag) -> bool {
        self.objects.binary_search(&oop).is_ok()
            || !self.subdivisions.is_empty()
                && (tables.subdivisions_around(Some(SubdivisionId(tag.0))))
                    .any(|sub| self.subdivisions.binary_search(&sub).is_ok())
    }
}

/// Validates the result of a structured child for its `invoker` (ADR-018 B.4, E.7, F.4): judged
/// by the invoker's authority as it will be once the child's grants are returned. Values,
/// shareable and protocol objects pass, and so does an identity object whose storage the invoker
/// may then access: one of its own domain — its process's, or its actor's during a turn — or
/// one whose storage a live grant the invoker holds covers (a subtree containing its
/// subdivision, or a range of it; WS-A6), each without the walk descending. That covers fresh
/// storage too (WS-A8): an allocation lease's grant covers its fresh subdivision with everything
/// beneath it, and a descendant lease's fresh subdivision hangs under its issuer's (C.1), so the
/// ancestry walk over subdivision parents admits the nodes a redelegated descendant built — live
/// or consolidated — for the builder at any depth (§4.22.7, §11.4). A child-private object fails.
/// Answers the verdict with its decider (ADR-020 D.3).
pub fn validate_result(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    root: Oop,
    invoker: Principal,
) -> Decided<Result<(), Violation>> {
    // ADR-037 C.4 (slice WS-Y3): a crossing escapes the value's closure (rule 0's in O(1)).
    heap.local_escape(root);
    if !root.is_reference() || heap.is_reference_free(root) {
        return boundary_free();
    }
    let tables = tables.read();
    boundary_decider(walk(
        heap,
        &tables,
        tables.boundary_kinds(),
        root,
        Recipient::Owner(invoker.domain()),
        Mode::RepeatedSharing,
        Extra::Borrowed(invoker.pid),
    ))
}

/// Judges what an initializer has answered as the receiver of the turns of `actor` (§15.12.3): storage of the
/// actor, data admissible for repeated sharing, or a value that refers to these two alone. A block, a context
/// and an exception belong to the execution that made them, and are none.
pub fn validate_receiver(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    root: Oop,
    actor: ActorId,
) -> Decided<Result<(), Violation>> {
    heap.local_escape(root);
    if !root.is_reference() || heap.is_reference_free(root) {
        return boundary_free();
    }
    let tables = tables.read();
    boundary_decider(walk(
        heap,
        &tables,
        tables.boundary_kinds(),
        root,
        Recipient::Owner(Domain::Actor(actor)),
        Mode::RepeatedSharing,
        Extra::Receiver,
    ))
}

/// Validates an element of a parallel collection's result collection that lies in a shared region
/// (§4.21.2: "Its slots hold only data admissible for repeated sharing, and that requirement is then
/// part of the operation's result protocol"; §11.6): the verdicts of [`Recipient::Repeated`], an owned
/// object's as [`Violation::OwnedResult`]. The runtime writes the element itself, past the check of an
/// ordinary store.
pub fn validate_shared_result(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    element: Oop,
) -> Decided<Result<(), Violation>> {
    let mut decided = validate(
        heap,
        tables,
        element,
        Recipient::Repeated,
        Mode::RepeatedSharing,
    );
    decided.verdict = decided.verdict.map_err(|violation| match violation {
        Violation::ProcessOwned { .. } | Violation::ActorOwned => Violation::OwnedResult,
        other => other,
    });
    decided
}

/// Validates a structured child's captures, arguments and dynamic bindings (ADR-018 B.4, F.2,
/// E.9): the verdicts of [`Recipient::Child`], except that a reference whose storage lies in
/// one of `lent` — what the accepted plan grants that child, read-only footprints
/// granted to every invocation included — passes and stops the walk (§6.8.7: "an accepted
/// authority plan may authorize captures of storage within its borrowed footprints"; §7.2
/// "scoped borrow"). Answers the verdict with its decider (ADR-020 D.3).
pub fn validate_structured(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    root: Oop,
    child: Pid,
    lent: &[&LentStorage],
) -> Decided<Result<(), Violation>> {
    // ADR-037 C.4 (slice WS-Y3): a crossing escapes the value's closure (rule 0's in O(1)).
    heap.local_escape(root);
    if !root.is_reference() || heap.is_reference_free(root) {
        return boundary_free();
    }
    let tables = tables.read();
    boundary_decider(walk(
        heap,
        &tables,
        tables.boundary_kinds(),
        root,
        Recipient::Child(child),
        Mode::RepeatedSharing,
        Extra::Plan(lent),
    ))
}

/// Whether `value` is admissible as a whole without a look at it: a reference-free value (ADR-016
/// §2), but not for a failure summary, which may hold no request.
fn passes_unseen(heap: &Heap, value: Oop, mode: Mode) -> bool {
    mode != Mode::Summary && heap.is_reference_free(value)
}

/// Pushes the fields of `oop` that the walk must judge, and counts it among `objects` unless it is
/// a completed value. A part that [`passes_unseen`] is never pushed.
fn descend(
    heap: &Heap,
    kinds: &BoundaryKinds,
    oop: Oop,
    mode: Mode,
    stack: &mut Vec<Oop>,
    objects: &mut usize,
) -> Result<(), Violation> {
    if !heap.format(oop).holds_oops() {
        return Ok(());
    }
    if heap.branch(oop) != Branch::Value || !heap.is_completed(oop) {
        *objects += 1;
        if *objects > MAX_OBJECTS {
            return Err(Violation::TooLarge);
        }
    }
    for i in 0..kinds.judged_slots(heap, oop) {
        let field = heap.slot(oop, i);
        if field.is_reference() && !passes_unseen(heap, field, mode) {
            if stack.try_reserve(1).is_err() {
                return Err(Violation::TooLarge);
            }
            stack.push(field);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;
    use mt_core::{AllocationClass, Branch, Format, WorkerId};
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    const OBJECT: usize = 1;
    const METACLASS: usize = 2;
    const META_OF_THING: usize = 3;
    const THING: usize = 4;
    const FUTURE: usize = 5;
    const TASK: usize = 6;
    const CLOSURE: usize = 7;
    const CONTEXT: usize = 8;
    const RESULT: usize = 9;
    const PROCESS: usize = 10;
    const ARRAY: usize = 11;
    const SHARED_STORAGE: usize = 12;
    const EXCEPTION: usize = 13;
    const ERROR: usize = 14;
    const ANSWER_PLAN: usize = 15;
    const LIVE_OFFER: usize = 16;
    const REQUEST: usize = 17;
    const DESCRIPTOR: usize = 18;
    const ENVIRONMENT: usize = 19;

    struct World {
        heap: Heap,
        roots: RootSet,
        tables: AuthorityTables,
        kinds: BoundaryKinds,
        a: RegionId,
        b: RegionId,
        class_objects: Vec<Oop>,
    }

    fn class(i: usize) -> ClassIndex {
        ClassIndex::new(i as u32).unwrap()
    }

    impl World {
        fn new() -> World {
            World::with_words(1 << 14, 1 << 18)
        }

        /// A world whose heap collects only above `initial_words` (the tests that build large
        /// graphs keep their oops in locals, so they size the heap to never collect).
        fn with_words(initial_words: usize, max_words: usize) -> World {
            let mut heap = Heap::new(HeapConfig {
                initial_words,
                max_words,
                ..HeapConfig::default()
            });
            let mut roots = RootSet::new();
            for i in 0..=ENVIRONMENT {
                let record = ClassRecord {
                    name_symbol: Oop::NULL,
                    class_object: Oop::NULL,
                    format: Format::Pointers,
                    branch: Branch::Identity,
                    instance_size: 0,
                    superclass: (i == ERROR).then(|| class(EXCEPTION)),
                    descriptor: None,
                };
                let index = heap.classes_mut().define(record).unwrap();
                assert_eq!(index, class(i));
            }
            // Class objects: `Thing`'s class object is an instance of META_OF_THING, whose class
            // object is an instance of METACLASS.
            let mut class_objects = vec![Oop::NULL; ENVIRONMENT + 1];
            for (i, meta) in [(THING, META_OF_THING), (META_OF_THING, METACLASS)] {
                let req = AllocRequest::pointers(class(meta), 1).with_tag(Tag::RUNTIME);
                let oop = heap.alloc(WorkerId(0), &mut roots, req).unwrap();
                roots.push(oop);
                class_objects[i] = oop;
                let mut record = heap.classes().get(class(i)).unwrap();
                record.class_object = oop;
                heap.classes_mut().set(class(i), record).unwrap();
            }
            // `nil` lives in the image's shared region like every boot-created instance.
            let nil = {
                let req = AllocRequest::pointers(class(OBJECT), 0).with_tag(Tag(IMAGE_SHARED_TAG));
                heap.alloc(WorkerId(0), &mut roots, req).unwrap()
            };
            roots.push(nil);
            heap.set_nil(nil);
            let mut tables = AuthorityTables::new();
            let a = tables.create_region(Domain::Process(1));
            let b = tables.create_region(Domain::Process(2));
            let lookup = |position: usize| -> Option<ClassIndex> {
                match position {
                    w::FUTURE => Some(class(FUTURE)),
                    w::TASK => Some(class(TASK)),
                    w::BLOCK_CLOSURE => Some(class(CLOSURE)),
                    w::CONTEXT => Some(class(CONTEXT)),
                    w::VARIABLE_ENVIRONMENT => Some(class(ENVIRONMENT)),
                    w::EXCEPTION => Some(class(EXCEPTION)),
                    w::TRANSFER_RESULT => Some(class(RESULT)),
                    w::PROCESS => Some(class(PROCESS)),
                    w::METACLASS => Some(class(METACLASS)),
                    w::SHARED_STORAGE => Some(class(SHARED_STORAGE)),
                    w::ANSWER_PLAN => Some(class(ANSWER_PLAN)),
                    w::LIVE_OFFER => Some(class(LIVE_OFFER)),
                    _ => None,
                }
            };
            let kinds = BoundaryKinds::from_well_known(&lookup);
            World {
                heap,
                roots,
                tables,
                kinds,
                a,
                b,
                class_objects,
            }
        }

        fn object(&mut self, class_index: usize, tag: Tag, fields: &[Oop]) -> Oop {
            let req = AllocRequest::pointers(class(class_index), fields.len()).with_tag(tag);
            let oop = self.heap.alloc(WorkerId(0), &mut self.roots, req).unwrap();
            for (i, &f) in fields.iter().enumerate() {
                self.heap.set_slot(oop, i, f);
            }
            self.roots.push(oop);
            oop
        }

        fn value(&mut self, fields: &[Oop]) -> Oop {
            self.value_of(ARRAY, fields)
        }

        fn value_of(&mut self, kind: usize, fields: &[Oop]) -> Oop {
            let req = AllocRequest::pointers(class(kind), fields.len())
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application);
            let oop = self.heap.alloc(WorkerId(0), &mut self.roots, req).unwrap();
            for (i, &f) in fields.iter().enumerate() {
                self.heap.set_slot(oop, i, f);
            }
            self.heap.complete_value(oop, 7).unwrap();
            self.roots.push(oop);
            oop
        }

        fn tag_a(&self) -> Tag {
            self.tables.root_tag(self.a)
        }

        fn tag_b(&self) -> Tag {
            self.tables.root_tag(self.b)
        }

        fn check(&self, root: Oop, recipient: Recipient, mode: Mode) -> Result<(), Violation> {
            validate_in(&self.heap, &self.tables, &self.kinds, root, recipient, mode)
        }

        fn shared(&self, root: Oop) -> Result<(), Violation> {
            self.check(root, Recipient::Shared, Mode::RepeatedSharing)
        }
    }

    #[test]
    fn immediates_values_and_shared_objects_pass() {
        let mut w = World::new();
        assert_eq!(w.shared(Oop::small_integer(42).unwrap()), Ok(()));
        assert_eq!(w.shared(Oop::character(65).unwrap()), Ok(()));
        assert_eq!(w.shared(Oop::NULL), Ok(()));
        let nil = w.heap.nil();
        assert_eq!(w.shared(nil), Ok(()), "nil is a shared object");
        let one = Oop::small_integer(1).unwrap();
        let value = w.value(&[one, one]);
        assert_eq!(w.shared(value), Ok(()));
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        assert_eq!(w.shared(shared), Ok(()));
        // A read-only Array of literals and nested values.
        let inner = w.value(&[one]);
        let literal = w.object(ARRAY, Tag::VALUE, &[one, inner, shared]);
        assert_eq!(w.shared(literal), Ok(()));
        for recipient in [
            Recipient::Child(Pid(1)),
            Recipient::Repeated,
            Recipient::Assessment { by: Pid(1) },
        ] {
            assert_eq!(w.check(value, recipient, Mode::RepeatedSharing), Ok(()));
            assert_eq!(w.check(literal, recipient, Mode::RepeatedSharing), Ok(()));
        }
    }

    #[test]
    fn process_owned_objects_fail_even_for_their_owner() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        assert_eq!(w.shared(owned), Err(Violation::ProcessOwned { tag: tag_a }));
        assert_eq!(
            w.check(owned, Recipient::Child(Pid(1)), Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a }),
            "the creator's own objects do not cross into a child"
        );
        assert_eq!(
            w.check(owned, Recipient::Repeated, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // A value embedding an owned identity reference fails through the value (§6.8.4).
        let embedding = w.value(&[owned]);
        assert_eq!(
            w.shared(embedding),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        let literal = w.object(ARRAY, Tag::VALUE, &[Oop::small_integer(3).unwrap(), owned]);
        assert_eq!(
            w.shared(literal),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // An unknown tag is an owned object the tables do not know.
        let stray = w.object(THING, Tag(99), &[]);
        assert_eq!(
            w.shared(stray),
            Err(Violation::ProcessOwned { tag: Tag(99) })
        );
    }

    #[test]
    fn owner_bound_text_names_every_owner_bound_class() {
        // Slice WS-K39: the refusal named four classes, not the `ActorControl` it refused in a
        // capture. Every well-known owner-bound class, and `RegionControl`, added by name.
        // Slice WS-K41 (the K39 review's n1): the runtime builds its owner-bound classes from two
        // lists, so the test cannot derive the whole list from one: `OWNER_BOUND_WELL_KNOWN`
        // here, which `BoundaryKinds::from_well_known` reads, and the classes the interpreter
        // resolves by name and adds with `add_owner_bound` — `RegionControl` alone, in
        // `mt_interp::Interpreter::new` (`crates/mt-interp/src/lib.rs`), which this crate, below
        // `mt-interp`, cannot read. A class added there is added to the text and here.
        let text = Violation::OwnerBound(class(TASK)).describe();
        assert!(text.starts_with("an owner-bound capability ("));
        let listed = text["an owner-bound capability (".len()..]
            .split(')')
            .next()
            .unwrap_or_default();
        let mut names: Vec<&str> = OWNER_BOUND_WELL_KNOWN
            .iter()
            .map(|&p| w::NAMES[p])
            .collect();
        names.push("RegionControl");
        for name in &names {
            assert!(
                listed.split(", ").any(|n| n == *name),
                "{name} missing from {text:?}"
            );
        }
        assert_eq!(listed.split(", ").count(), names.len(), "{text:?}");
    }

    #[test]
    fn protocol_objects_stop_the_walk_and_capabilities_fail() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        // A Future holding an owned payload passes: the engine never looks behind it.
        let future = w.object(FUTURE, Tag::RUNTIME, &[owned]);
        assert_eq!(w.shared(future), Ok(()));
        let value = w.value(&[future]);
        assert_eq!(w.shared(value), Ok(()));
        // A Process object is a non-authorising reference.
        let process = w.object(PROCESS, Tag::RUNTIME, &[owned]);
        assert_eq!(w.shared(process), Ok(()));
        // Owner-bound: the class decides whatever the tag.
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(task), Err(Violation::OwnerBound(class(TASK))));
        let task_in_value = w.value(&[task]);
        assert_eq!(
            w.shared(task_in_value),
            Err(Violation::OwnerBound(class(TASK)))
        );
        // Reject list: the storage object itself.
        let storage = w.object(SHARED_STORAGE, Tag::RUNTIME, &[]);
        assert_eq!(
            w.shared(storage),
            Err(Violation::Runtime(class(SHARED_STORAGE)))
        );
        // Closures and contexts, whatever their tag.
        let closure = w.object(CLOSURE, tag_a, &[]);
        assert_eq!(w.shared(closure), Err(Violation::OrdinaryClosure));
        let shared_closure = w.object(CLOSURE, Tag(IMAGE_SHARED_TAG), &[]);
        assert_eq!(w.shared(shared_closure), Err(Violation::OrdinaryClosure));
        let context = w.object(CONTEXT, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(context), Err(Violation::Context));
        // Unknown runtime-protected objects never cross; class objects do.
        let runtime = w.object(THING, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(runtime), Err(Violation::Runtime(class(THING))));
        let thing_class = w.class_objects[THING];
        assert_eq!(w.shared(thing_class), Ok(()), "a class object passes");
        let thing_metaclass = w.class_objects[META_OF_THING];
        assert_eq!(w.shared(thing_metaclass), Ok(()), "a metaclass passes");
    }

    #[test]
    fn a_stand_in_passes_and_stops_the_walk_wherever_an_actor_reference_does() {
        // ADR-T01 D.1 (T10; slice tessera-hood-standin): an object with H0's REMOTE passes for
        // every recipient as a protocol object, whatever its class and tag, and the walk does not
        // look behind it; the same object without the bit is judged by its tag.
        let mut w = World::new();
        let tag_a = w.tag_a();
        let make = |w: &mut World, remote: bool| -> Oop {
            let req =
                AllocRequest::bytes(class(THING), mt_core::layout::stand_in::SIZE).with_tag(tag_a);
            let oop = w.heap.alloc(WorkerId(0), &mut w.roots, req).unwrap();
            w.heap.set_bytes(oop, &[7; mt_core::layout::stand_in::SIZE]);
            if remote {
                w.heap.seal_stand_in(oop, 3);
            }
            w.roots.push(oop);
            oop
        };
        let stand_in = make(&mut w, true);
        let resident = make(&mut w, false);
        assert!(w.heap.is_remote(stand_in) && !w.heap.is_remote(resident));
        let recipients = [
            Recipient::Shared,
            Recipient::Repeated,
            Recipient::Child(Pid(2)),
            Recipient::Actor(ActorId::new(1, 0)),
            Recipient::Owner(Domain::Process(2)),
        ];
        for recipient in recipients {
            assert_eq!(
                w.check(stand_in, recipient, Mode::RepeatedSharing),
                Ok(()),
                "{recipient:?}"
            );
        }
        assert_eq!(
            w.shared(resident),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // A summary tells, and what is sent to a stand-in reaches its home.
        assert_eq!(
            w.check(stand_in, Recipient::Repeated, Mode::Summary),
            Err(Violation::GivesAccess)
        );
        // Inside a value and beside an owned object: the stand-in itself is never refused.
        let value = w.value(&[stand_in, stand_in]);
        assert_eq!(w.shared(value), Ok(()));
        let owned = w.object(THING, tag_a, &[]);
        let mixed = w.value(&[stand_in, owned]);
        assert_eq!(w.shared(mixed), Err(Violation::ProcessOwned { tag: tag_a }));
        // `validate`'s entry: through the shared tables, decided by what the evaluation passes.
        let shared = crate::shared_tables::SharedTables::new();
        shared.set_boundary_kinds(w.kinds.clone());
        let decided = validate(
            &w.heap,
            &shared,
            stand_in,
            Recipient::Shared,
            Mode::RepeatedSharing,
        );
        assert_eq!((decided.verdict, decided.decider), (Ok(()), Decider::Own));
    }

    #[test]
    fn a_descriptor_crosses_without_the_storage_it_notes() {
        // §4.11.2: a `FootprintDescriptor` grants nothing. The shared storage in its last slot,
        // which no program reads, keeps it from no boundary. In any other slot, in an object of
        // another class and in a longer one it does.
        let mut w = World::new();
        w.kinds.set_descriptor(class(DESCRIPTOR));
        let storage = w.object(SHARED_STORAGE, Tag::RUNTIME, &[]);
        let nil = w.heap.nil();
        let mut fields = vec![nil; fd::SLOT_COUNT];
        fields[fd::COVERED] = storage;
        let descriptor = w.object(DESCRIPTOR, Tag::VALUE, &fields);
        let held = w.value(&[descriptor]);
        for root in [descriptor, held] {
            assert_eq!(w.shared(root), Ok(()));
            let summary = w.check(root, Recipient::Repeated, Mode::Summary);
            assert_eq!(summary, Ok(()));
        }
        let refused = Err(Violation::Runtime(class(SHARED_STORAGE)));
        let array = w.object(ARRAY, Tag::VALUE, &fields);
        fields.swap(fd::COVERED, fd::TARGET);
        let shown = w.object(DESCRIPTOR, Tag::VALUE, &fields);
        fields.swap(fd::COVERED, fd::TARGET);
        fields.push(nil);
        let longer = w.object(DESCRIPTOR, Tag::VALUE, &fields);
        for root in [array, shown, longer] {
            assert_eq!(w.shared(root), refused);
        }
    }

    #[test]
    fn a_summary_holds_what_gives_no_access() {
        // §19.12.3; ADR-041 H.2. Whoever receives it, the owner of the storage too.
        let mut w = World::new();
        let summary = |w: &World, root| w.check(root, Recipient::Repeated, Mode::Summary);
        let refused = Err(Violation::GivesAccess);
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        let process = w.object(PROCESS, Tag::RUNTIME, &[owned]);
        let nil = w.heap.nil();
        let class_object = w.class_objects[THING];
        let descriptor = w.object(ARRAY, Tag::VALUE, &[class_object, nil]);
        let value = w.value(&[process, class_object, descriptor, nil]);
        for described in [process, class_object, descriptor, value, nil] {
            assert_eq!(summary(&w, described), Ok(()));
        }
        // What repeated sharing admits and what gives access: a capability, shared storage.
        let future = w.object(FUTURE, Tag::RUNTIME, &[]);
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        for capability in [future, shared] {
            assert_eq!(w.shared(capability), Ok(()));
            let held = w.value(&[capability]);
            assert_eq!(summary(&w, capability), refused);
            assert_eq!(summary(&w, held), refused);
        }
        // What no boundary admits, the read-only descriptor of a transfer's result among it.
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        let closure = w.object(CLOSURE, tag_a, &[]);
        let result = w.object(RESULT, Tag::VALUE, &[]);
        for other in [owned, task, closure, result] {
            assert_eq!(summary(&w, other), refused);
        }
        let own = Recipient::Owner(Domain::Process(1));
        assert_eq!(w.check(owned, own, Mode::Summary), refused);
    }

    #[test]
    fn a_summary_holds_no_request() {
        // §19.12.3, §4.11.2; ADR-041 H.2: with a reference or without, by itself or in what holds it.
        let mut w = World::new();
        w.kinds.requests.push(class(REQUEST));
        let summary = |w: &World, root| w.check(root, Recipient::Repeated, Mode::Summary);
        let (one, nil) = (Oop::small_integer(1).unwrap(), w.heap.nil());
        let descriptor = w.object(ARRAY, Tag::VALUE, &[nil]);
        let private = w.value_of(REQUEST, &[one, nil]);
        let into = w.value_of(REQUEST, &[descriptor, nil]);
        assert!(w.heap.is_reference_free(private));
        assert!(!w.heap.is_reference_free(into));
        for request in [private, into] {
            let held = w.value(&[one, request]);
            let deep = w.value(&[held, held]);
            let listed = w.object(ARRAY, Tag::VALUE, &[held]);
            for root in [request, held, deep, listed] {
                assert_eq!(w.shared(root), Ok(()));
                assert_eq!(summary(&w, root), Err(Violation::GivesAccess));
            }
        }
        // Any other value without references passes; each part is looked at once.
        let mut shared = w.value(&[one]);
        for _ in 0..64 {
            shared = w.value(&[shared, shared]);
        }
        assert!(w.heap.is_reference_free(shared));
        assert_eq!(summary(&w, shared), Ok(()));
    }

    #[test]
    fn transfer_mode_admits_references_into_the_unit() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let tag_b = w.tag_b();
        let unit = w.a;
        let inside = w.object(THING, tag_a, &[]);
        let outside = w.object(THING, tag_b, &[]);
        let transfer = Recipient::Transfer {
            unit,
            recipient: Domain::Process(2).into(),
        };
        assert_eq!(w.check(inside, transfer, Mode::Transfer), Ok(()));
        assert_eq!(
            w.check(outside, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        // A root inside the unit referring (through a value) to an outside object fails.
        let bridge = w.value(&[outside]);
        assert_eq!(
            w.check(bridge, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        // The walk descends into the unit: an outgoing reference from a unit object to
        // storage outside the unit is the unit's outgoing reference (§4.17.2) and fails,
        // while a chain of unit objects passes.
        let leaking = w.object(THING, tag_a, &[outside]);
        assert_eq!(
            w.check(leaking, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        let chained = w.object(THING, tag_a, &[inside]);
        assert_eq!(w.check(chained, transfer, Mode::Transfer), Ok(()));
        // The TransferResult descriptor is admissible only in transfer mode.
        let result = w.object(RESULT, Tag::VALUE, &[inside]);
        assert_eq!(w.check(result, transfer, Mode::Transfer), Ok(()));
        assert_eq!(
            w.shared(result),
            Err(Violation::TransferDescriptorOutsidePublication)
        );
        assert_eq!(
            w.check(result, Recipient::Repeated, Mode::RepeatedSharing),
            Err(Violation::TransferDescriptorOutsidePublication)
        );
        // Repeated sharing never admits owned storage, unit or not.
        assert_eq!(
            w.check(inside, transfer, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
    }

    #[test]
    fn what_belongs_to_an_execution_does_not_move_with_a_unit() {
        let mut w = World::new();
        let of_actor = w.tables.create_region(Domain::Actor(ActorId::new(2, 0)));
        for unit in [w.a, of_actor] {
            let tag = w.tables.root_tag(unit);
            let transfer = Recipient::Transfer {
                unit,
                recipient: Domain::Process(2).into(),
            };
            for (kind, violation) in [
                (CLOSURE, Violation::OrdinaryClosure),
                (CONTEXT, Violation::Context),
                (ENVIRONMENT, Violation::Context),
                (EXCEPTION, Violation::Exception),
                (ERROR, Violation::Exception),
            ] {
                // As the root, behind an object of the unit and in a value (§4.17.4).
                let member = w.object(kind, tag, &[]);
                let holder = w.object(THING, tag, &[member]);
                let value = w.value(&[member]);
                for root in [member, holder, value] {
                    assert_eq!(w.check(root, transfer, Mode::Transfer), Err(violation));
                }
            }
        }
        // For another recipient an exception is what its storage is: the owner's.
        let tag_a = w.tag_a();
        let error = w.object(ERROR, tag_a, &[]);
        assert_eq!(w.shared(error), Err(Violation::ProcessOwned { tag: tag_a }));
        let owner = Recipient::Owner(Domain::Process(1));
        assert_eq!(w.check(error, owner, Mode::RepeatedSharing), Ok(()));
    }

    #[test]
    fn escrowed_discarded_and_actor_domains_fail() {
        let mut w = World::new();
        let escrow = w.tables.create_region(Domain::Escrow);
        let discarded = w.tables.create_region(Domain::Discarded);
        let actor = w.tables.create_region(Domain::Actor(ActorId::new(7, 0)));
        let shared = w.tables.create_region(Domain::Shared);
        let in_escrow = w.object(THING, w.tables.root_tag(escrow), &[]);
        let in_discard = w.object(THING, w.tables.root_tag(discarded), &[]);
        let in_actor = w.object(THING, w.tables.root_tag(actor), &[]);
        let in_shared = w.object(THING, w.tables.root_tag(shared), &[]);
        assert_eq!(w.shared(in_escrow), Err(Violation::Escrowed));
        assert_eq!(w.shared(in_discard), Err(Violation::Discarded));
        assert_eq!(w.shared(in_actor), Err(Violation::ActorOwned));
        assert_eq!(w.shared(in_shared), Ok(()));
        assert_eq!(
            w.check(
                in_escrow,
                Recipient::Assessment { by: Pid(1) },
                Mode::Transfer
            ),
            Err(Violation::Escrowed)
        );
    }

    #[test]
    fn assessment_is_indeterminate_where_it_would_need_authority() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let tag_b = w.tag_b();
        let mine = w.object(THING, tag_a, &[]);
        let theirs = w.object(THING, tag_b, &[]);
        let by_one = Recipient::Assessment { by: Pid(1) };
        assert_eq!(
            w.check(mine, by_one, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a }),
            "the assessing process knows its own objects are inadmissible"
        );
        assert_eq!(
            w.check(theirs, by_one, Mode::RepeatedSharing),
            Err(Violation::Indeterminate)
        );
        assert_eq!(
            w.check(mine, by_one, Mode::Transfer),
            Err(Violation::Indeterminate),
            "whether an owned object travels with a unit is decided at publication"
        );
        let stray = w.object(THING, Tag(77), &[]);
        assert_eq!(
            w.check(stray, by_one, Mode::RepeatedSharing),
            Err(Violation::Indeterminate)
        );
        let future = w.object(FUTURE, Tag::RUNTIME, &[theirs]);
        assert_eq!(w.check(future, by_one, Mode::RepeatedSharing), Ok(()));
    }

    #[test]
    fn a_value_with_identity_references_has_no_limit() {
        // §1.4: neither the nesting of a value nor the number of its parts refuses it, nor the
        // paths that reach them; each part is looked at once (F-34.3-360). Every value here embeds
        // an identity reference at its bottom, so that none is reference-free and the walk judges
        // it.
        let mut w = World::with_words(1 << 22, 1 << 23);
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        let refused = Err(Violation::ProcessOwned { tag: tag_a });
        for (bottom, verdict) in [(shared, Ok(())), (owned, refused)] {
            let mut chain = w.value(&[bottom]);
            for _ in 0..100_000 {
                chain = w.value(&[chain]);
            }
            assert!(!w.heap.is_reference_free(chain));
            assert_eq!(w.shared(chain), verdict);
            // 200 levels of eight parts each, every one the level below: 8^200 paths.
            let mut level = vec![w.value(&[bottom]); 8];
            for _ in 0..200 {
                level = (0..8).map(|_| w.value(&level)).collect();
            }
            let root = w.value(&level);
            assert_eq!(w.shared(root), verdict);
            let wide: Vec<Oop> = (0..100)
                .map(|_| {
                    let row: Vec<Oop> = (0..1000).map(|_| w.value(&[bottom])).collect();
                    w.value(&row)
                })
                .collect();
            let root = w.value(&wide);
            assert_eq!(w.shared(root), verdict);
        }
    }

    #[test]
    fn the_read_only_objects_of_a_walk_are_bounded_not_their_nesting() {
        let mut w = World::with_words(1 << 21, 1 << 22);
        // A linked list of read-only identity objects, each holding the one before in a value.
        let mut list = w.object(THING, Tag::VALUE, &[]);
        for _ in 1..MAX_OBJECTS {
            let link = w.value(&[list]);
            list = w.object(THING, Tag::VALUE, &[link]);
        }
        assert_eq!(w.shared(list), Ok(()));
        let longer = w.object(THING, Tag::VALUE, &[list]);
        assert_eq!(w.shared(longer), Err(Violation::TooLarge));
    }

    #[test]
    fn what_the_owner_of_a_unit_holds_is_told_by_its_tag_and_its_class() {
        // §4.12.4, `mt_interp::unit_members`: only the owner's storage, and what the runtime keeps for it, can
        // lead into the unit, or the storage of anybody where others can hold something of it. Shared storage never.
        let mut w = World::new();
        let (unit, home) = (w.a, w.tables.create_region(Domain::Process(1)));
        let home_tag = w.tables.root_tag(home);
        let owner = Holders::Owner {
            domain: Domain::Process(1),
            default: None,
        };
        let shared = w.tables.create_region(Domain::Shared);
        let shared_tag = w.tables.root_tag(shared);
        let inside = w.object(THING, w.tag_a(), &[]);
        let plain = w.object(THING, home_tag, &[inside]);
        let block = w.object(CLOSURE, home_tag, &[]);
        let environment = w.object(ENVIRONMENT, Tag::RUNTIME, &[inside]);
        let view = w.object(CONTEXT, Tag::RUNTIME, &[]);
        let future = w.object(FUTURE, Tag::RUNTIME, &[inside]);
        let task = w.object(TASK, Tag::RUNTIME, &[inside]);
        let value = w.value(&[inside]);
        let strangers = w.object(THING, w.tag_b(), &[]);
        let of_all = w.object(THING, shared_tag, &[]);
        let number = w.value(&[]);
        for (oop, expected, of_anybody) in [
            (inside, Holding::Member, Holding::Member),
            (plain, Holding::Storage, Holding::Storage),
            (block, Holding::Closure, Holding::Closure),
            (environment, Holding::Environment, Holding::Environment),
            (view, Holding::Foreign, Holding::Foreign),
            (future, Holding::Foreign, Holding::Foreign),
            (task, Holding::Storage, Holding::Storage),
            (value, Holding::Value, Holding::Value),
            (strangers, Holding::Foreign, Holding::Storage),
            (of_all, Holding::Foreign, Holding::Foreign),
            (number, Holding::Foreign, Holding::Foreign),
        ] {
            let tag = w.heap.tag(oop);
            w.tables.set_boundary_kinds(w.kinds.clone());
            let holding = |holders| w.tables.holding(&w.heap, oop, &unit.into(), holders);
            assert_eq!(holding(owner), expected, "{tag:?}");
            assert_eq!(holding(Holders::Everybody), of_anybody, "{tag:?}");
        }
    }

    /// §15.11.3, §7.5: what lies in any of the units that go together is a member, for each of them, in whichever order they
    /// were named. Everything else of the sender stays where it is.
    #[test]
    fn units_that_go_together_may_refer_to_each_other() {
        let mut w = World::new();
        let sender = Domain::Process(1);
        let regions = [0; 4].map(|_| w.tables.create_region(sender));
        let tags = regions.map(|region| w.tables.root_tag(region));
        let objects = tags.map(|tag| w.object(THING, tag, &[]));
        w.tables.set_boundary_kinds(w.kinds.clone());
        let to = Receiving::from(Domain::Actor(ActorId {
            slot: 7,
            generation: 0,
        }));
        let owner = Holders::Owner {
            domain: sender,
            default: None,
        };
        let all = regions[..3].to_vec();
        for named in [
            vec![all[0], all[1], all[2]],
            vec![all[2], all[0], all[1]],
            vec![all[1], all[1], all[0], all[2], all[2]],
        ] {
            let units = Units::from(&named[..]);
            assert_eq!(units.regions(), all);
            for (i, &oop) in objects.iter().enumerate() {
                let judged = judge_member(&w.heap, &w.tables, oop, &units, to);
                let held = w.tables.holding(&w.heap, oop, &units, owner);
                let place = units.position(regions[i]);
                if i < 3 {
                    assert_eq!((judged, held), (Ok(Member::Inside), Holding::Member));
                    assert_eq!(place, Some(i));
                } else {
                    let stays = Violation::ProcessOwned { tag: tags[3] };
                    assert_eq!((judged, held), (Err(stays), Holding::Storage));
                    assert_eq!(place, None);
                }
            }
        }
        // By itself, each has the others outside.
        for (i, &region) in regions.iter().enumerate() {
            for (k, &oop) in objects.iter().enumerate() {
                let judged = judge_member(&w.heap, &w.tables, oop, &region.into(), to);
                assert_eq!(judged.is_ok(), i == k, "{i} {k}");
            }
        }
    }

    #[test]
    fn reference_free_values_pass_without_the_walk() {
        // ADR-016 §2: a completed value marked reference-free (FORMAT bit 14) is admitted at
        // once for every recipient and mode, however deep or wide it is.
        let mut w = World::with_words(1 << 22, 1 << 23);
        let one = Oop::small_integer(1).unwrap();
        let nil = w.heap.nil();
        let mut deep = w.value(&[one, nil]);
        for _ in 0..6400 {
            deep = w.value(&[deep, one]);
        }
        assert!(
            w.heap.is_reference_free(deep),
            "completion marked every link"
        );
        let mut wide_parts = Vec::new();
        for _ in 0..66 {
            let row: Vec<Oop> = (0..1000)
                .map(|i| w.value(&[Oop::small_integer(i).unwrap()]))
                .collect();
            wide_parts.push(w.value(&row));
        }
        let wide = w.value(&wide_parts);
        assert!(w.heap.is_reference_free(wide));
        let unit = w.a;
        for root in [deep, wide] {
            for (recipient, mode) in [
                (Recipient::Shared, Mode::RepeatedSharing),
                (Recipient::Child(Pid(1)), Mode::RepeatedSharing),
                (Recipient::Repeated, Mode::RepeatedSharing),
                (Recipient::Assessment { by: Pid(1) }, Mode::RepeatedSharing),
                (Recipient::Assessment { by: Pid(1) }, Mode::Transfer),
                (
                    Recipient::Transfer {
                        unit,
                        recipient: Domain::Process(2).into(),
                    },
                    Mode::Transfer,
                ),
            ] {
                assert_eq!(w.check(root, recipient, mode), Ok(()), "{recipient:?}");
            }
        }
        // As a part of a value with identity references, a reference-free value is neither
        // walked nor counted: the shallow identity-bearing root passes, its reference-free
        // parts, without being visited.
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        let mixed = w.value(&[shared, deep, wide]);
        assert!(!w.heap.is_reference_free(mixed));
        assert_eq!(w.shared(mixed), Ok(()));
        // The walk still judges every identity reference beside them.
        let owned = w.object(THING, w.tag_a(), &[]);
        let leaking = w.value(&[deep, owned]);
        assert!(!w.heap.is_reference_free(leaking));
        assert_eq!(
            w.shared(leaking),
            Err(Violation::ProcessOwned { tag: w.tag_a() })
        );
        // Read-only identity objects are identity references: never marked, always walked.
        let literal = w.object(ARRAY, Tag::VALUE, &[one, owned]);
        let over_literal = w.value(&[literal]);
        assert!(!w.heap.is_reference_free(over_literal));
        assert_eq!(
            w.shared(over_literal),
            Err(Violation::ProcessOwned { tag: w.tag_a() })
        );
    }

    #[test]
    fn kinds_can_be_extended_by_class() {
        let mut w = World::new();
        let runtime = w.object(THING, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(runtime), Err(Violation::Runtime(class(THING))));
        w.kinds.add_owner_bound(class(THING));
        assert_eq!(w.shared(runtime), Err(Violation::OwnerBound(class(THING))));
        let mut kinds = BoundaryKinds::default();
        kinds.add_pass(class(THING));
        kinds.add_pass(class(THING));
        kinds.add_reject(class(ARRAY));
        kinds.add_reject(class(ARRAY));
        assert_eq!(kinds.pass, vec![class(THING)]);
        assert_eq!(kinds.reject, vec![class(ARRAY)]);
        assert_eq!(
            validate_in(
                &w.heap,
                &w.tables,
                &kinds,
                runtime,
                Recipient::Shared,
                Mode::RepeatedSharing
            ),
            Ok(())
        );
        assert!(
            Violation::OrdinaryClosure
                .describe()
                .contains("asSafeCallable or asSafeCallableUnder:")
        );
        assert_eq!(w.tag_a(), Tag(FIRST_DYNAMIC_TAG));
    }

    #[test]
    fn stores_under_a_lease_admit_the_destination_domain_only() {
        // ADR-018 B.4 step 5, A.7: Recipient::Owner tests the stored reference's domain; an
        // identity object of that very domain passes without the walk descending.
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let in_b = w.object(THING, tag_b, &[]);
        let in_a = w.object(THING, tag_a, &[in_b]);
        let owner_a = Recipient::Owner(Domain::Process(1));
        let check = |w: &World, root| w.check(root, owner_a, Mode::RepeatedSharing);
        assert_eq!(check(&w, Oop::small_integer(7).unwrap()), Ok(()));
        assert_eq!(
            check(&w, in_a),
            Ok(()),
            "the destination's own object stops"
        );
        assert_eq!(
            check(&w, in_b),
            Err(Violation::ProcessOwned { tag: tag_b }),
            "a private object of another process, the writer's own included"
        );
        let leaking_value = w.value(&[in_b]);
        assert_eq!(
            check(&w, leaking_value),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        let value = w.value(&[in_a]);
        assert_eq!(
            check(&w, value),
            Ok(()),
            "a value of the destination's objects"
        );
        let future = w.object(FUTURE, Tag::RUNTIME, &[]);
        assert_eq!(check(&w, future), Ok(()), "a protocol object");
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        assert_eq!(check(&w, task), Err(Violation::OwnerBound(class(TASK))));
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[in_b]);
        assert_eq!(check(&w, shared), Ok(()), "shared storage stops the walk");
        let (old, new) = (ActorId::new(3, 0), ActorId::new(3, 1));
        let actor = w.tables.create_region(Domain::Actor(old));
        let in_actor = w.object(THING, w.tables.root_tag(actor), &[in_b]);
        assert_eq!(
            w.check(
                in_actor,
                Recipient::Owner(Domain::Actor(old)),
                Mode::RepeatedSharing
            ),
            Ok(()),
            "a turn's lease into its actor's region"
        );
        for other in [Domain::Actor(new), Domain::Process(1)] {
            assert_eq!(
                w.check(in_actor, Recipient::Owner(other), Mode::RepeatedSharing),
                Err(Violation::ActorOwned)
            );
        }
        let escrow = w.tables.create_region(Domain::Escrow);
        let in_escrow = w.object(THING, w.tables.root_tag(escrow), &[]);
        assert_eq!(
            w.check(
                in_escrow,
                Recipient::Owner(Domain::Escrow),
                Mode::RepeatedSharing
            ),
            Err(Violation::Escrowed),
            "only a process or actor domain is ever a destination"
        );
    }

    #[test]
    fn a_refused_plan_under_a_lease_says_where_to_assemble_it() {
        // WS-C5 (the integrator's decision on WS-F3.6's question 3): a request or a plan that a
        // lease's destination may not hold is refused as before, with a violation that says to
        // assemble the plan outside the lease selection; an admissible one is stored, and the
        // other recipients keep their violations.
        let mut w = World::new();
        w.kinds.add_plan_element(class(ARRAY));
        w.kinds.add_plan_element(class(ARRAY));
        assert_eq!(w.kinds.plan_elements, vec![class(ARRAY)]);
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        let in_b = w.object(THING, w.tag_b(), &[]);
        let in_a = w.object(THING, w.tag_a(), &[]);
        let owner_a = Recipient::Owner(Domain::Process(1));
        // A request holding an owner-bound handle (a lease), and one holding another domain's
        // private object (an Array of the issuer's), are refused for the destination.
        for held in [task, in_b] {
            let request = w.object(ARRAY, Tag::VALUE, &[held]);
            assert_eq!(
                w.check(request, owner_a, Mode::RepeatedSharing),
                Err(Violation::PlanUnderLease)
            );
            assert_ne!(
                w.check(request, Recipient::Child(Pid(3)), Mode::RepeatedSharing),
                Err(Violation::PlanUnderLease),
                "only a store under a lease reports it"
            );
        }
        // A request of the destination's own objects is stored; a non-plan root keeps its
        // own violation.
        let admissible = w.object(ARRAY, Tag::VALUE, &[in_a]);
        assert_eq!(w.check(admissible, owner_a, Mode::RepeatedSharing), Ok(()));
        let thing = w.object(THING, Tag::VALUE, &[task]);
        assert_eq!(
            w.check(thing, owner_a, Mode::RepeatedSharing),
            Err(Violation::OwnerBound(class(TASK)))
        );
        assert!(
            Violation::PlanUnderLease
                .describe()
                .contains("assemble the plan outside the lease selection")
        );
    }

    #[test]
    fn retired_tags_classify_as_their_regions_did() {
        // ADR-018 G.3: retirement keeps the kind of each tag's region, so every recipient but the
        // gone owner itself gets the verdict it got before — a managed discard's too, and a
        // sealed region's (WS-A7, slice A7.4).
        let mut w = World::new();
        let actor = w.tables.create_region(Domain::Actor(ActorId::new(5, 0)));
        let in_actor = w.object(THING, w.tables.root_tag(actor), &[]);
        let in_b = w.object(THING, w.tag_b(), &[]);
        let discard = w.tables.create_region(Domain::Process(3));
        let unit = w.tables.seal(3, discard).unwrap();
        w.tables.discard(discard, unit).unwrap();
        let in_discard = w.object(THING, w.tables.root_tag(discard), &[]);
        let sealed = w.tables.create_region(Domain::Process(4));
        w.tables.seal(4, sealed).unwrap();
        let in_sealed = w.object(THING, w.tables.root_tag(sealed), &[]);
        let recipients = [
            (Recipient::Shared, Mode::RepeatedSharing),
            (Recipient::Repeated, Mode::RepeatedSharing),
            (Recipient::Child(Pid(9)), Mode::RepeatedSharing),
            (Recipient::Actor(ActorId::new(1, 0)), Mode::RepeatedSharing),
            (Recipient::Owner(Domain::Process(1)), Mode::RepeatedSharing),
            (Recipient::Assessment { by: Pid(1) }, Mode::RepeatedSharing),
            (Recipient::Assessment { by: Pid(1) }, Mode::Transfer),
        ];
        let verdicts = |w: &World| {
            recipients.map(|(recipient, mode)| {
                (
                    w.check(in_actor, recipient, mode),
                    w.check(in_b, recipient, mode),
                    w.check(in_discard, recipient, mode),
                    w.check(in_sealed, recipient, mode),
                )
            })
        };
        let before = verdicts(&w);
        assert_eq!(before[0].2, Err(Violation::Discarded));
        assert!(w.tables.retire_region(actor) && w.tables.retire_region(w.b));
        assert!(w.tables.retire_region(discard) && w.tables.retire_region(sealed));
        assert_eq!(verdicts(&w), before);
    }

    #[test]
    fn structured_entry_points_without_coverage_answer_the_child_verdicts() {
        // ADR-018 A.7, B.4: without grants validate_result is Recipient::Child plus the
        // invoker's own domain; validate_structured is Recipient::Child when no footprint of its
        // coverage holds the object (here one that has ended).
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let in_a = w.object(THING, tag_a, &[]);
        let in_b = w.object(THING, tag_b, &[]);
        let value_a = w.value(&[in_a]);
        let closure = w.object(CLOSURE, tag_a, &[]);
        let actor = w.tables.create_region(Domain::Actor(ActorId::new(2, 0)));
        let in_actor = w.object(THING, w.tables.root_tag(actor), &[]);
        let child_verdicts = [in_a, in_b, value_a, closure, in_actor]
            .map(|root| w.check(root, Recipient::Child(Pid(9)), Mode::RepeatedSharing));
        let World {
            heap,
            mut tables,
            kinds,
            ..
        } = w;
        tables.set_boundary_kinds(kinds);
        let tables = crate::shared_tables::SharedTables::from_tables(tables);
        let invoker = Principal::process(1);
        assert_eq!(
            validate_result(&heap, &tables, in_a, invoker).verdict,
            Ok(())
        );
        assert_eq!(
            validate_result(&heap, &tables, value_a, invoker).verdict,
            Ok(())
        );
        assert_eq!(
            validate_result(&heap, &tables, in_b, invoker).verdict,
            Err(Violation::ProcessOwned { tag: tag_b }),
            "a child-private result"
        );
        assert_eq!(
            validate_result(&heap, &tables, closure, invoker).verdict,
            Err(Violation::OrdinaryClosure)
        );
        let turn = Principal {
            pid: 4,
            actor: Some(ActorId::new(2, 0)),
        };
        assert_eq!(
            validate_result(&heap, &tables, in_actor, turn).verdict,
            Ok(())
        );
        assert_eq!(
            validate_result(&heap, &tables, in_a, turn).verdict,
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // ADR-020 D.3 (slices M6.0, WS-A10.1): admitted by what the evaluation passes — `Own`; a
        // reference-free value's admission and a class rule's refusal — `None`, nothing changes
        // them; refused by another domain's state — `External`.
        for (root, decider) in [
            (in_a, Decider::Own),
            (Oop::small_integer(1).unwrap(), Decider::None),
            (closure, Decider::None),
            (in_b, Decider::External),
        ] {
            assert_eq!(
                validate_result(&heap, &tables, root, invoker).decider,
                decider
            );
        }
        let lent = LentStorage::of([Coverage::ENDED].iter());
        let structured = [in_a, in_b, value_a, closure, in_actor]
            .map(|root| validate_structured(&heap, &tables, root, Pid(9), &[&lent]).verdict);
        assert_eq!(structured, child_verdicts);
        assert_eq!(
            validate_structured(&heap, &tables, Oop::small_integer(1).unwrap(), Pid(9), &[])
                .verdict,
            Ok(())
        );
    }

    #[test]
    fn structured_handles_are_owner_bound() {
        // ADR-018 A.2: TaskScope, ScopedResult, ChildAuthority, BorrowLease and AllocationLease.
        let positions = [
            w::TASK_SCOPE,
            w::SCOPED_RESULT,
            w::CHILD_AUTHORITY,
            w::BORROW_LEASE,
            w::ALLOCATION_LEASE,
        ];
        let lookup = |position: usize| -> Option<ClassIndex> {
            positions
                .iter()
                .position(|&p| p == position)
                .map(|i| class(i + 20))
        };
        let kinds = BoundaryKinds::from_well_known(&lookup);
        assert_eq!(
            kinds.owner_bound,
            (20..25).map(class).collect::<Vec<_>>(),
            "every one of them, and nothing else"
        );
        assert!(kinds.pass.is_empty() && kinds.reject.is_empty());
    }

    #[test]
    fn results_pass_through_what_the_invoker_borrows() {
        // ADR-018 B.4, E.7: a structured child's result is judged by its invoker's authority —
        // its own domain and the storage its borrow leases cover (a subtree, or a range of an
        // object), the walk stopping there; anything else of the lender's stays refused.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use mt_core::LeaseIdx;
        use mt_ledger::{GrantClass, LeaseKind};
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let root_b = crate::tables::SubdivisionId(tag_b.0);
        let (lent_sub, lent_fp) = w.tables.register_subregion(2, root_b).unwrap();
        let in_lent = w.object(THING, lent_sub.tag(), &[]);
        let ranged = w.object(ARRAY, tag_b, &[Oop::NULL, Oop::NULL]);
        let other_b = w.object(THING, tag_b, &[]);
        let hash = w.heap.ident_hash(ranged);
        let range_fp = w.tables.register_range(2, w.b, hash, 2, 0, 1).unwrap();
        let in_a = w.object(THING, tag_a, &[in_lent]);
        let invoker = Principal::process(1);
        let lender = crate::AuthorityContext::new(2, w.b, root_b);
        let mut requests = vec![
            GrantRequest {
                kind: LeaseKind::Exclusive,
                class: GrantClass::Ordinary,
                delegation: Delegation::None,
                footprint: lent_fp,
                region: Some(w.b),
                coverage: Coverage::Subtree(lent_sub),
                holder: Pid(1),
                parent: None,
                manager: false,
            },
            GrantRequest {
                kind: LeaseKind::ReadOnly,
                class: GrantClass::Ordinary,
                delegation: Delegation::None,
                footprint: range_fp,
                region: Some(w.b),
                coverage: Coverage::Range {
                    target: ranged,
                    hash,
                    first: 0,
                    len: 1,
                    layout: 0,
                    sub: root_b,
                },
                holder: Pid(1),
                parent: None,
                manager: false,
            },
        ];
        w.tables.reserve_grants(&requests);
        w.tables
            .install_grants(
                &lender,
                &mut requests,
                &[LeaseIdx::new(0, 0), LeaseIdx::new(1, 0)],
            )
            .unwrap();
        let World {
            heap,
            mut tables,
            kinds,
            ..
        } = w;
        tables.set_boundary_kinds(kinds);
        let tables = crate::shared_tables::SharedTables::from_tables(tables);
        let result = |root| validate_result(&heap, &tables, root, invoker).verdict;
        assert_eq!(
            result(in_a),
            Ok(()),
            "the invoker's own object stops the walk"
        );
        assert_eq!(result(in_lent), Ok(()), "a subregion the invoker borrows");
        assert_eq!(
            result(ranged),
            Ok(()),
            "an object a range of which it borrows"
        );
        assert_eq!(
            result(other_b),
            Err(Violation::ProcessOwned { tag: tag_b }),
            "the lender's other storage"
        );
        assert_eq!(
            validate_result(&heap, &tables, in_lent, Principal::process(3)).verdict,
            Err(Violation::ProcessOwned {
                tag: lent_sub.tag()
            }),
            "for nobody else"
        );
        // The return ends the coverage.
        tables.write().remove_grant(LeaseIdx::new(0, 0));
        assert_eq!(
            result(in_lent),
            Err(Violation::ProcessOwned {
                tag: lent_sub.tag()
            })
        );
    }

    #[test]
    fn structured_captures_pass_inside_the_plans_footprints() {
        // ADR-018 B.4, F.2; §6.8.7: a reference into a footprint the accepted plan grants the
        // child passes and stops the walk — a subregion, the whole region, a range's object
        // confirmed by identity, a union's part — and nothing else of the owner's does.
        let mut w = World::new();
        let tag_a = w.tag_a();
        let root_a = crate::tables::SubdivisionId(tag_a.0);
        let (sub, _) = w.tables.register_subregion(1, root_a).unwrap();
        let (inner, _) = w.tables.register_subregion(1, sub).unwrap();
        let (beside, _) = w.tables.register_subregion(1, root_a).unwrap();
        let in_sub = w.object(THING, sub.tag(), &[]);
        let in_inner = w.object(THING, inner.tag(), &[]);
        let in_beside = w.object(THING, beside.tag(), &[]);
        let target = w.object(ARRAY, tag_a, &[Oop::NULL, Oop::NULL]);
        let twin = w.object(ARRAY, tag_a, &[Oop::NULL, Oop::NULL]);
        let range = |target, first| Coverage::Range {
            target,
            hash: 0x44,
            first,
            len: 1,
            layout: 0,
            sub: root_a,
        };
        let of_target = [range(target, 0), range(target, 1)];
        let of_twin = range(twin, 0);
        let plain = w.object(THING, tag_a, &[]);
        let wrapped = w.value(&[in_sub]);
        // Many of both, lent in the order opposite to the one in which they were made.
        let ranged: Vec<_> = (0..9)
            .map(|_| w.object(ARRAY, tag_a, &[Oop::NULL]))
            .collect();
        let inside: Vec<_> = (0..9)
            .map(|_| {
                let (sub, _) = w.tables.register_subregion(1, root_a).unwrap();
                (sub, w.object(THING, sub.tag(), &[]))
            })
            .collect();
        let ranges = ranged.iter().map(|&object| range(object, 0));
        let subregions = inside.iter().map(|&(sub, _)| Coverage::Subtree(sub));
        let many = Coverage::Union(ranges.chain(subregions).rev().collect());
        let World {
            heap,
            mut tables,
            kinds,
            ..
        } = w;
        tables.set_boundary_kinds(kinds);
        let tables = crate::shared_tables::SharedTables::from_tables(tables);
        let check = |root, lent: &[&Coverage]| {
            let each: Vec<_> = (lent.iter())
                .map(|&coverage| LentStorage::of(std::iter::once(coverage)))
                .collect();
            let apart: Vec<_> = each.iter().collect();
            let apart = validate_structured(&heap, &tables, root, Pid(9), &apart).verdict;
            let together = LentStorage::of(lent.iter().copied());
            let verdict = validate_structured(&heap, &tables, root, Pid(9), &[&together]).verdict;
            assert_eq!(verdict, apart, "in one or in several");
            verdict
        };
        let refused = Err(Violation::ProcessOwned { tag: tag_a });
        let subregion = Coverage::Subtree(sub);
        assert_eq!(check(in_sub, &[&subregion]), Ok(()));
        assert_eq!(check(in_inner, &[&subregion]), Ok(()), "beneath it");
        assert_eq!(check(wrapped, &[&subregion]), Ok(()), "inside a value");
        assert_eq!(check(plain, &[&subregion]), refused);
        assert!(check(in_beside, &[&subregion]).is_err(), "beside it");
        assert!(
            check(in_sub, &[&Coverage::Subtree(inner)]).is_err(),
            "around it"
        );
        assert_eq!(check(target, &[&of_target[0]]), Ok(()));
        assert_eq!(
            check(twin, &[&of_target[0]]),
            refused,
            "another object is not the range's"
        );
        assert_eq!(check(target, &[&of_twin]), refused, "confirmed by identity");
        let [first, second] = of_target;
        let union = Coverage::Union(vec![second, Coverage::Subtree(sub), first]);
        for lent in [&[&union][..], &[&of_twin, &union]] {
            assert_eq!(
                [in_sub, in_inner, target].map(|o| check(o, lent)),
                [Ok(()); 3]
            );
            assert!([plain, in_beside].iter().all(|&o| check(o, lent).is_err()));
        }
        assert_eq!(check(twin, &[&union]), refused);
        let mut lent = (ranged.into_iter()).chain(inside.into_iter().map(|(_, object)| object));
        assert!(lent.all(|object| check(object, &[&many]).is_ok()));
        assert_eq!([target, plain].map(|o| check(o, &[&many])), [refused; 2]);
        assert_eq!(
            check(plain, &[&Coverage::Subtree(root_a)]),
            Ok(()),
            "the whole region"
        );
        assert_eq!(check(plain, &[]), refused);
    }

    #[test]
    fn a_protocol_class_passes_nothing_the_runtime_did_not_protect() {
        // ADR-011 C.5, D.2 (§28.2, §8.11.1): an instance of a protocol class that a program made
        // itself bears its owner's tag and crosses as any object of the owner's does; a read-only
        // one is judged with what it holds.
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let owned = w.object(THING, tag_a, &[]);
        let refused = Err(Violation::ProcessOwned { tag: tag_a });
        for protocol in [FUTURE, PROCESS] {
            let imitation = w.object(protocol, tag_a, &[owned]);
            let value = w.value(&[imitation]);
            for recipient in [
                Recipient::Child(Pid(9)),
                Recipient::Actor(ActorId::new(2, 0)),
                Recipient::Shared,
                Recipient::Repeated,
                Recipient::Owner(Domain::Process(2)),
            ] {
                assert_eq!(
                    w.check(imitation, recipient, Mode::RepeatedSharing),
                    refused
                );
                assert_eq!(w.check(value, recipient, Mode::RepeatedSharing), refused);
            }
            let own = Recipient::Owner(Domain::Process(1));
            assert_eq!(w.check(imitation, own, Mode::RepeatedSharing), Ok(()));
            let read_only = w.object(protocol, Tag::VALUE, &[owned]);
            assert_eq!(w.shared(read_only), refused, "what it holds is judged");
            let holds_nothing = w.object(protocol, Tag::VALUE, &[]);
            assert_eq!(w.shared(holds_nothing), Ok(()));
        }
        // An envelope outside the unit stays behind with its owner; the runtime's own is read-only.
        let publication = Recipient::Transfer {
            unit: w.b,
            recipient: Domain::Process(9).into(),
        };
        let in_unit = w.object(THING, tag_b, &[]);
        let envelope = w.object(RESULT, Tag::VALUE, &[in_unit]);
        assert_eq!(w.check(envelope, publication, Mode::Transfer), Ok(()));
        let imitation = w.object(RESULT, tag_a, &[in_unit]);
        assert_eq!(w.check(imitation, publication, Mode::Transfer), refused);
    }

    #[test]
    fn plans_and_offer_descriptions_pass_with_what_they_hold_and_live_offers_never() {
        // ADR-041 F, H.1, J.5 (§19.12.6, §19.12.3, §19.12.9). The runtime makes a plan and a
        // description read-only, so rule 2 judges each argument and lets the classes and schemas of
        // the selectors pass; a program's own object of the class bears its owner's tag.
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let one = Oop::small_integer(1).unwrap();
        let owned = w.object(THING, tag_a, &[]);
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        let future = w.object(FUTURE, Tag::RUNTIME, &[owned]);
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        let class_object = w.class_objects[THING];
        let schema = w.object(THING, Tag::VALUE, &[class_object, one]);
        let plan = |w: &mut World, arguments: &[Oop]| {
            let classes = w.object(ARRAY, Tag::VALUE, &[class_object, class_object]);
            let arguments = w.object(ARRAY, Tag::VALUE, arguments);
            let rows = [classes, class_object, schema, w.heap.nil()]
                .map(|selector| w.object(ARRAY, Tag::VALUE, &[one, selector, one, arguments, one]));
            let rows = w.object(ARRAY, Tag::VALUE, &rows);
            w.object(ANSWER_PLAN, Tag::VALUE, &[rows])
        };
        let value = w.value(&[one, shared]);
        let admissible = plan(&mut w, &[one, value, shared, future, class_object]);
        let with_owned = plan(&mut w, &[one, owned]);
        let with_task = plan(&mut w, &[task]);
        let embedding = w.value(&[owned]);
        let with_embedded = plan(&mut w, &[embedding]);
        // Identity, summary, rows: read-only objects over values and class objects.
        let identity = w.object(THING, Tag::VALUE, &[]);
        let summary = w.object(THING, Tag::VALUE, &[class_object, one]);
        let offered = w.object(ARRAY, Tag::VALUE, &[one, value]);
        let description = w.object(THING, Tag::VALUE, &[identity, summary, offered]);
        let live = w.object(LIVE_OFFER, Tag::RUNTIME, &[one, description]);
        let live_in_value = w.value(&[live]);
        let live_in_plan = plan(&mut w, &[live]);
        let imitated_plan = w.object(ANSWER_PLAN, tag_a, &[one]);
        let imitated_live = w.object(LIVE_OFFER, tag_a, &[one, description]);

        let refused = Err(Violation::ProcessOwned { tag: tag_a });
        let owner_bound = |i| Err(Violation::OwnerBound(class(i)));
        let transfer = Recipient::Transfer {
            unit: w.b,
            recipient: Domain::Process(9).into(),
        };
        for (recipient, mode) in [
            (Recipient::Child(Pid(9)), Mode::RepeatedSharing),
            (Recipient::Child(Pid(1)), Mode::RepeatedSharing),
            (Recipient::Actor(ActorId::new(2, 0)), Mode::RepeatedSharing),
            (Recipient::Shared, Mode::RepeatedSharing),
            (Recipient::Repeated, Mode::RepeatedSharing),
            (Recipient::Owner(Domain::Process(2)), Mode::RepeatedSharing),
            (transfer, Mode::Transfer),
        ] {
            let check = |root| w.check(root, recipient, mode);
            assert_eq!(check(admissible), Ok(()), "{recipient:?}");
            assert_eq!(check(with_owned), refused, "{recipient:?}");
            assert_eq!(check(with_embedded), refused, "{recipient:?}");
            assert_eq!(check(with_task), owner_bound(TASK), "{recipient:?}");
            assert_eq!(check(imitated_plan), refused, "{recipient:?}");
            assert_eq!(check(description), Ok(()), "{recipient:?}");
            for root in [live, live_in_value, live_in_plan, imitated_live] {
                assert_eq!(check(root), owner_bound(LIVE_OFFER), "{recipient:?}");
            }
        }
        // An argument of the unit moves with it, as from every read-only object.
        let in_unit = w.object(THING, tag_b, &[]);
        let moving = plan(&mut w, &[in_unit]);
        assert_eq!(w.check(moving, transfer, Mode::Transfer), Ok(()));
        // At an abort boundary the receiving domain keeps its own argument (§19.4); a plan that
        // the attempt made is discarded with it (§19.5).
        let attempt = AttemptId(7);
        w.heap.begin_attempt(WorkerId(0), attempt);
        let made_inside = plan(&mut w, &[one]);
        w.heap.end_attempt(WorkerId(0), attempt).unwrap();
        let abort = Recipient::AbortBoundary {
            attempt,
            receiving: Domain::Process(1),
        };
        let check = |root| w.check(root, abort, Mode::RepeatedSharing);
        assert_eq!(check(with_owned), Ok(()));
        assert_eq!(check(description), Ok(()));
        assert_eq!(check(made_inside), Err(Violation::DiscardedAllocation));
        assert_eq!(check(live), owner_bound(LIVE_OFFER));
    }

    #[test]
    fn an_abort_boundary_refuses_the_attempts_allocations_and_admits_the_receivers_own() {
        // ADR-019 L.3 (§19.4–19.5, §6.9.10): against the chunks of the aborted attempt, an
        // identity object it allocated fails whatever its class — a protocol object, a read-only
        // Array (F-34.3-156, F-34.3-181) —, also embedded in a value (F-34.3-056, F-34.3-180); a
        // value it allocated is judged by its references (the encoder copies it out). Outside the
        // chunks, the receiving domain's own storage survives without the walk descending — a
        // tentative reference it holds is the rollback's to undo (§19.4) —, while another
        // process's storage, an ordinary block and a Context fail as for every recipient.
        let mut w = World::new();
        let (tag_a, tag_b) = (w.tag_a(), w.tag_b());
        let one = Oop::small_integer(1).unwrap();
        let before = w.object(THING, tag_a, &[Oop::NULL]);
        let theirs = w.object(THING, tag_b, &[]);
        let future_before = w.object(FUTURE, Tag::RUNTIME, &[]);
        let block_before = w.object(CLOSURE, tag_a, &[]);
        let context_before = w.object(CONTEXT, tag_a, &[]);
        let value_before = w.value(&[one, before]);
        let attempt = AttemptId(7);
        w.heap.begin_attempt(WorkerId(0), attempt);
        let inside = w.object(THING, tag_a, &[]);
        let future_inside = w.object(FUTURE, Tag::RUNTIME, &[]);
        let read_only_inside = w.object(ARRAY, Tag::VALUE, &[one]);
        let value_inside = w.value(&[one, one]);
        let embedding_inside = w.value(&[one, inside]);
        let embedding_before = w.value(&[value_inside, before]);
        // A tentative store of the attempt's object into older storage (the undo log's to undo).
        w.heap.set_slot(before, 0, inside);
        w.heap.end_attempt(WorkerId(0), attempt).unwrap();
        let recipient = Recipient::AbortBoundary {
            attempt,
            receiving: Domain::Process(1),
        };
        let check = |w: &World, root| w.check(root, recipient, Mode::RepeatedSharing);
        let discarded = Err(Violation::DiscardedAllocation);
        assert_eq!(check(&w, inside), discarded);
        assert_eq!(check(&w, future_inside), discarded, "a protocol object too");
        assert_eq!(check(&w, read_only_inside), discarded, "an identity object");
        assert_eq!(
            check(&w, embedding_inside),
            discarded,
            "embedded in a value"
        );
        assert_eq!(check(&w, value_inside), Ok(()));
        assert_eq!(check(&w, embedding_before), Ok(()));
        assert_eq!(check(&w, before), Ok(()), "its own storage survives");
        assert_eq!(check(&w, value_before), Ok(()));
        assert_eq!(check(&w, future_before), Ok(()));
        assert_eq!(
            check(&w, theirs),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        assert_eq!(check(&w, block_before), Err(Violation::OrdinaryClosure));
        assert_eq!(check(&w, context_before), Err(Violation::Context));
        // Another attempt's boundary does not discard these chunks; repeated sharing still
        // refuses the process's own storage.
        let other = Recipient::AbortBoundary {
            attempt: AttemptId(8),
            receiving: Domain::Process(1),
        };
        assert_eq!(w.check(inside, other, Mode::RepeatedSharing), Ok(()));
        assert_eq!(
            w.check(before, Recipient::Repeated, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        assert_eq!(
            w.check(future_inside, Recipient::Repeated, Mode::RepeatedSharing),
            Ok(())
        );
    }
}
