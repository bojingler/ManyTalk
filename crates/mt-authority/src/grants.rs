//! The grant table (ADR-018 B.2–B.4, B.6; ADR-002's "grant tree"): what the access barrier
//! consults about borrows — the authority of an accepted lease, under the `LeaseIdx` its ledger
//! record shares (`mt_ledger::LeaseRecord`, the bookkeeping half).
//!
//! **Acceptance** (B.3): [`AuthorityTables::validate_grants`] checks a plan's requests without
//! effect under the read lock — the issuer's authority over each footprint's region first, then
//! the footprint's validity, the requests' pairwise compatibility and their compatibility with
//! the live grants —; [`AuthorityTables::reserve_grants`] secures the table's capacity outside
//! acceptance; [`AuthorityTables::install_grants`] validates once more under the write lock and
//! installs every grant or none, without allocating: the acceptance point. **Return** (B.6):
//! [`AuthorityTables::remove_grant`] removes one, without allocating; it only restores authority,
//! so it needs no quiescence.
//!
//! **Verdicts** (B.4): [`AuthorityTables::verdict`] is the barrier's slow path. The owner of a
//! region, or the active turn of its actor, is admitted unless a live grant covering the
//! subdivision suspends it — an exclusive grant to another holder, or any read-only grant for a
//! write (§4.15.4–4.15.6); a non-owner is admitted when a lease in its context covers the
//! subdivision with the operation's mode, unless a sub-lease delegated from that lease covers it
//! too and suspends the holder (§4.15.2: lending a part suspends the lender's own access to it).
//! An owner's verdict is cached as before; a lease's read verdict too, but a write under a lease
//! is never cached: the barrier validates the stored value against the domain that owns the
//! target ([`Verdict::Lease`], B.4 step 5).
//!
//! **Overlap** (§4.13.4): two coverages overlap when they share a logical location — an ancestor
//! subtree overlaps its descendants, a subtree every range of an object in it, two ranges of one
//! object (identity-confirmed) when their intervals meet; a zero-length range overlaps nothing.
//! A delegated request must lie inside the lease it is delegated from (§4.15.2: delegation cannot
//! enlarge a footprint).
//!
//! **Suspended or missing authority** (ADR-019 I.1, slice WS-A9.1; §4.11.4, §4.15.6): a refusal
//! is [`Suspended`](crate::AccessFault::Suspended) — the interpreter signals `AccessSuspended`,
//! the refinement of `OwnershipError` that every handler of `OwnershipError` receives
//! (F-34.3-215) — exactly when the access would be admitted were the live ordinary grants that
//! exclude the context removed: the owner's alias into a footprint lent exclusively to another
//! holder, or into another holder's fresh storage (a live allocation lease or default allocation
//! lease); a holder's alias into a part it lent on; anybody's write under a read-only grant over
//! storage it may otherwise write; every refused access to a `SharedStorage`, whose authority is
//! the `SharedReference` the primitive checked before ([`AuthorityTables::shared_access`]).
//! Everything else stays [`Ownership`](crate::AccessFault::Ownership): no ownership and no lease
//! of the context that covers the access in its mode — a stranger, a sibling or a descendant, a
//! write under one's own read-only lease, a retired tag, an escrowed or discarded unit. The
//! leases through which the context itself holds its authority are kept when the rule removes the
//! others: removing the builder's own allocation lease too would make its alias into a range it
//! lent (F-34.3-136) missing authority, which I.1 counts as suspended. The slow path decides as
//! before and classifies a refusal only then ([`AuthorityTables::verdict_at`]), so an admitted
//! access pays nothing for it.
//!
//! **Transaction-local grants** (ADR-019 F.3, A.5; §4.11.6, §4.16.5–4.16.7; slice WS-A9.3): a
//! grant of class `GrantClass::TransactionLocal(age)` belongs to one transaction, named by its
//! age (ADR-020 A.1, I.1; slice WS-A10.1). It establishes real exclusion, and how it stands to an
//! execution is its [`Locality`] for the execution's context ([`Grant::locality`]): the context's
//! *family* — every execution of the transaction, `AuthorityContext::family` — or an *external*
//! execution, outside the transaction (§4.11.6). An external execution that the grant alone
//! refuses is *otherwise authorized* and coordinates instead of failing (§4.16.6): the slow path
//! answers [`Coordinate(lease)`](crate::AccessFault::Coordinate) for such an access
//! ([`AuthorityTables::verdict_at`]), a storage access gets [`SharedVerdict::Coordinate`]
//! ([`AuthorityTables::shared_verdict`]), an establishment a refusal with
//! [`GrantRefusal::local`] set ([`AuthorityTables::validate_grants`]), and a structural operation
//! [`Lent::Local`] ([`AuthorityTables::storage_lent_by`], [`AuthorityTables::footprint_lent_by`]).
//! Within the family the accepted plan rules (ADR-020 I.1; §20.13, §4.15.6): the holder and its
//! delegates hold the lease in their context and are admitted as any borrower is, and every other
//! execution of the transaction meets the verdict its own authority gives under the grant's
//! exclusion — `OwnershipError` ([`SharedVerdict::Family`], [`Lent::Family`], a refusal of
//! category `OwnershipError`), never `AccessSuspended`, which ADR-019 I.1 gives to authority an
//! *ordinary* grant suspends.
//!
//! **The order of the reasons** (ADR-020 D.3): every verdict path decides the independent reasons
//! first — the context's own authority, an ordinary grant's suspension or conflict —, then an
//! external transaction-local grant, and a family grant only when nothing else refuses, so each
//! verdict has one **decider** ([`Decider`], answered with the verdict in a [`Decided`]): `None`
//! (region 0, a class rule), `Own` (the context's home, its own leases and fresh storage), `Parent`
//! (an operation's lease held by its pid block, or a transaction-local grant held for no
//! position — the parent's), `Position { scope, position }` (a family grant held for that
//! position, [`Grant::held_for`]) or `External` (another execution's ordinary grant, another
//! transaction's grant, a registration, a region's state). A closed child's witness records the
//! verdicts with their deciders (the interpreter's `local_grants`), and its establishment needs
//! only those whose decider is a preceding position (ADR-020 D.2 item 3).
//!
//! **Fairness** (ADR-020 I.5; D35, question 5; slice WS-A10.1, which retires WS-A9.3's flags):
//! every wait for a transaction-local grant registers in the **pending count** of the grant's
//! footprint ([`PendingKey`]; [`AuthorityTables::register_local_wait`], `access_queues`'
//! documentation), and a transaction-local request over a footprint a count holds back — an
//! ordinary waiter's, or an older transaction's — is an internal conflict of the establishing
//! attempt ([`LocalConflict::Pending`]), which retries and waits for the count; the waits register
//! under the tables' lock, so a return or a release never misses one.
//!
//! Slice A6.1 accepts subtree coverages (a registered subregion, a whole region) and unions of
//! them; A6.2 adds ranges, A6.3 shared storage, WS-A8 fresh storage.

mod access_queues;

use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use mt_core::{AccessWaitIdx, AttemptId, ErrorCategory, LeaseIdx, Oop, Pid, ScopeIdx};
use mt_ledger::{GrantClass, LeaseKind};

pub use access_queues::{
    AccessQueues, AccessTicket, Left, PendingKey, PendingRegistration, PendingRegrant,
    PendingWaiter, Released, RetryWaiters, mark_pending_external,
};

use crate::context::{Access, AuthorityContext};
use crate::tables::{
    AuthorityTables, Domain, FootprintId, IdHasher, Principal, RegionId, SubdivisionId,
};
use crate::tm::{Decided, Decider};

/// How a live grant stands to an execution (ADR-020 I.1; ADR-019 F.3; §4.11.6): what
/// [`Grant::locality`] answers for an execution's pid and family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locality {
    /// An ordinary grant: its exclusion suspends (`AccessSuspended`) or conflicts
    /// (`BorrowConflict`), an independent reason.
    Ordinary,
    /// A transaction-local grant of the execution's own transaction — its family's —, or one the
    /// execution's pid holds: within the family the accepted plan rules, and an execution the
    /// grant excludes meets `OwnershipError` (ADR-020 I.1).
    Family,
    /// A transaction-local grant of another transaction: the execution is external to it and
    /// coordinates (§4.16.6) — an ordinary one waits, a transaction retries and waits (I.4).
    External,
}

/// What a borrow's holder may lend on (§4.15.2; ADR-018 B.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delegation {
    /// Nothing (the default).
    None,
    /// Read-only sub-borrows of registered footprints inside its own.
    ReadOnly,
    /// Disjoint exclusive sub-borrows (of an exclusive lease) or read-only ones, the holder's own
    /// access to each part suspended while it is lent.
    Partition,
}

/// What a grant covers (ADR-018 B.2). Built before acceptance, never inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// A registered subregion, or a whole region (its root subdivision), with every subdivision
    /// beneath it.
    Subtree(SubdivisionId),
    /// Logical slots `first..first + len` (0-based, indexed slots) of one object, confirmed by
    /// identity: `hash` finds the grant, `target` decides (an identity hash is not unique).
    Range {
        /// The target object (a root of the tables while the grant lives).
        target: Oop,
        /// Its identity hash.
        hash: u32,
        /// First logical slot.
        first: u32,
        /// Number of slots (a zero-length range covers nothing).
        len: u32,
        /// The layout version the registration recorded.
        layout: u32,
        /// The subdivision the target belongs to.
        sub: SubdivisionId,
    },
    /// A union of pairwise disjoint coverages.
    Union(Vec<Coverage>),
    /// An allocation lease's fresh storage (ADR-018 C.2; WS-A8).
    Fresh(SubdivisionId),
    /// Every cell of a `SharedStorage` (ADR-018 B.5): `storage` is its storage object.
    SharedCells {
        /// The storage object (a root of the tables while the grant lives).
        storage: Oop,
    },
}

impl Coverage {
    /// Visits the oops the coverage holds.
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Coverage::Range { target, .. } => visitor(target),
            Coverage::SharedCells { storage } => visitor(storage),
            Coverage::Union(parts) => parts.iter_mut().for_each(|p| p.trace(visitor)),
            Coverage::Subtree(_) | Coverage::Fresh(_) => {}
        }
    }

    /// Whether the coverage, or a part of it, is a range.
    pub fn has_ranges(&self) -> bool {
        match self {
            Coverage::Range { .. } => true,
            Coverage::Union(parts) => parts.iter().any(Coverage::has_ranges),
            _ => false,
        }
    }
}

/// One installed grant: what the barrier consults (ADR-018 B.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The lease (its ledger record has the same index).
    pub lease: LeaseIdx,
    /// Exclusive or read-only (allocation leases: WS-A8).
    pub kind: LeaseKind,
    /// Ordinary, or transaction-local (M5).
    pub class: GrantClass,
    /// The holder's pid — for a grant held by an operation's pid block, the block's first pid.
    pub holder: Pid,
    /// How many consecutive pids from `holder` hold the grant: 1 for one holder; the width of a
    /// parallel collection or reduction for a read-only footprint lent to every one of its
    /// invocations, which the operation holds as one grant (ADR-018 B.7; WS-F3.6), so that a
    /// collection of any width takes one lease record.
    pub span: u32,
    /// What the holder may lend on.
    pub delegation: Delegation,
    /// What it covers.
    pub coverage: Coverage,
    /// The lease it is delegated from, if any.
    pub parent: Option<LeaseIdx>,
    /// The region its footprint belongs to; `None` for shared storage.
    pub region: Option<RegionId>,
    /// The borrowed footprint.
    pub footprint: FootprintId,
    /// The highest version an exclusive shared-storage grant replaced in its cells' orecs, which
    /// its return resumes from (B.5); 0 otherwise — a transaction-local exclusive grant over a
    /// storage leaves its orecs alone (ADR-020 I.3).
    pub saved_version: u64,
    /// The position of a transaction-compatible operation a transaction-local grant is held for
    /// (ADR-020 D.3: "position j", decided from the grant's holder): the decider of a verdict the
    /// grant gives another execution of its transaction ([`Grant::family_decider`]). `None` for an
    /// ordinary grant, for an operation's own grant held by its pid block and for the grant API's
    /// grant held by an attempt itself — the parent's, which do not change while the operation
    /// runs. Set by [`AuthorityTables::set_grant_position`] under the write lock of the
    /// acceptance that installs the grant (WS-A10.2's plans inside attempts).
    pub held_for: Option<(ScopeIdx, u32)>,
}

impl Grant {
    /// How this grant stands to an execution of process `pid` in the transaction `family`
    /// (`AuthorityContext::family`; ADR-020 I.1; ADR-019 F.3; §4.11.6: "An external execution,
    /// relative to a transaction-local grant, is an execution outside the outer transaction
    /// attempt containing that grant"): [`Locality::Ordinary`] for an ordinary grant;
    /// [`Locality::Family`] for a transaction-local grant of the execution's own transaction, or
    /// one `pid` holds — the holder is in its grant's family whatever its context says —;
    /// [`Locality::External`] for another transaction's.
    pub fn locality(&self, pid: u64, family: Option<AttemptId>) -> Locality {
        match self.class {
            GrantClass::Ordinary => Locality::Ordinary,
            GrantClass::TransactionLocal(age) if Some(age) == family || self.holds(pid) => {
                Locality::Family
            }
            GrantClass::TransactionLocal(_) => Locality::External,
        }
    }

    /// Whether this is a transaction-local grant of another transaction than `family` that `pid`
    /// does not hold ([`Grant::locality`] answers [`Locality::External`]): an exclusion that the
    /// execution coordinates with instead of failing (ADR-019 F.3; §4.16.6).
    pub fn is_external_local(&self, pid: u64, family: Option<AttemptId>) -> bool {
        self.locality(pid, family) == Locality::External
    }

    /// The decider of a verdict this transaction-local grant gives another execution of its
    /// transaction (ADR-020 D.3): the position it is held for ([`held_for`](Self::held_for)) —
    /// which precedes the member when the position does in its family, or its family hangs under
    /// one that does —, else the parent's (an operation's own grant, the grant API's grant of an
    /// attempt).
    pub fn family_decider(&self) -> Decider {
        match self.held_for {
            Some((scope, position)) => Decider::Position { scope, position },
            None => Decider::Parent,
        }
    }

    /// The pending count a wait for this grant registers in (ADR-020 I.5): its storage's for a
    /// grant over a `SharedStorage`'s cells, its footprint's otherwise.
    pub fn pending_key(&self) -> PendingKey {
        match self.coverage {
            Coverage::SharedCells { storage } => PendingKey::Storage(storage),
            _ => PendingKey::Footprint(self.footprint),
        }
    }

    /// Whether the process `pid` holds this grant: its holder, or a pid of the block a grant held
    /// by an operation spans (ADR-018 B.7).
    pub fn holds(&self, pid: u64) -> bool {
        pid.wrapping_sub(self.holder.0) < u64::from(self.span.max(1))
    }
}

/// One request of a plan, resolved for acceptance (ADR-018 B.3 step 1): the borrow request's
/// mode and delegation, the footprint with its region and coverage, the designated holder.
///
/// A coverage holds oops (a range's target, a shared storage), which a collection moves: a
/// caller resolves its requests after the operation's last allocation before acceptance — the
/// descriptors they come from are rooted in the plan — or traces them ([`GrantRequest::trace`])
/// across its allocations. Once installed, a grant's oops are roots of the tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantRequest {
    /// Exclusive or read-only.
    pub kind: LeaseKind,
    /// Ordinary (transaction-local grants are M5's).
    pub class: GrantClass,
    /// What the holder may lend on.
    pub delegation: Delegation,
    /// The footprint the request names.
    pub footprint: FootprintId,
    /// The region the footprint's descriptor names (`REGION`); `None` for shared storage.
    pub region: Option<RegionId>,
    /// What the footprint covers.
    pub coverage: Coverage,
    /// The designated holder's pid.
    pub holder: Pid,
    /// The lease of the issuer's this request is delegated from: filled by validation (`None`
    /// when the issuer is the owner or the manager).
    pub parent: Option<LeaseIdx>,
    /// Whether the issuer is the manager of the shared storage the request covers (checked by
    /// the caller, which reads the storage object).
    pub manager: bool,
}

impl GrantRequest {
    /// Visits the oops the request's coverage holds (for a caller that keeps requests across an
    /// allocation).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.coverage.trace(visitor);
    }
}

/// Why a plan's requests were refused (B.3: before any effect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantRefusal {
    /// `OwnershipError`, `InvalidFootprint` or `BorrowConflict` (§4.11.4).
    pub category: ErrorCategory,
    /// The position of the refused request in the plan.
    pub request: usize,
    /// Why, for the message text.
    pub reason: &'static str,
    /// Set when no independent reason refuses the plan and only transaction-local grants of other
    /// transactions — or, for a transaction-local request, a pending count (ADR-020 I.5) — stand
    /// in its way (ADR-019 F.3; §4.16.6; slice WS-A9.3): the establishment coordinates instead of
    /// failing — an external one parks before acceptance and validates again from step 1 when
    /// woken, an attempt retries — and `category` (`BorrowConflict`) is only what a caller that
    /// cannot wait would report. `None` for every other refusal, a family grant's
    /// `OwnershipError` included (ADR-020 I.1).
    pub local: Option<LocalConflict>,
}

impl GrantRefusal {
    pub(crate) const fn new(
        category: ErrorCategory,
        request: usize,
        reason: &'static str,
    ) -> GrantRefusal {
        GrantRefusal {
            category,
            request,
            reason,
            local: None,
        }
    }

    /// The refusal of request `request` by transaction-local grants or a pending count alone
    /// (`local`).
    const fn coordinating(request: usize, local: LocalConflict) -> GrantRefusal {
        GrantRefusal {
            category: ErrorCategory::BorrowConflict,
            request,
            reason: match local {
                LocalConflict::Grant(_) => {
                    "a transaction-local grant of another transaction is live over the footprint (§4.16.6)"
                }
                LocalConflict::Pending(_) => {
                    "an external execution or an older transaction waits for a transaction-local grant over the footprint: no younger transaction-local grant over it until it has its verdict (§4.16.6, Progress)"
                }
            },
            local: Some(local),
        }
    }

    /// The refusal of request `request` by a transaction-local grant of the issuer's own
    /// transaction alone (ADR-020 I.1; §20.13, §4.15.6): `OwnershipError`, the verdict the
    /// issuer's own authority gives under the family grant's exclusion — never a coordination.
    const fn family(request: usize) -> GrantRefusal {
        GrantRefusal::new(
            ErrorCategory::OwnershipError,
            request,
            "a transaction-local grant of the same transaction excludes the footprint: within a transaction the accepted plan rules (§20.13, §4.15.6)",
        )
    }
}

/// What an establishment met when only transaction-local grants of other transactions, or a
/// pending count, refuse it (ADR-019 F.3; ADR-020 I.5; §4.16.6), and so what it waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalConflict {
    /// A live transaction-local grant of another transaction that the request overlaps
    /// incompatibly: an external establishment waits for its return (the lease's wait,
    /// `WaitReason::Access`); an establishing attempt retries and waits for it at its retry
    /// point (§4.16.6 option 3, "ordinary internal conflict handling").
    Grant(LeaseIdx),
    /// Fairness (ADR-020 I.5; D35, question 5), a transaction-local request only: it overlaps the
    /// pending count of this key, which an ordinary waiter or an older transaction holds; the
    /// establishing attempt retries, returning its grants, and its retry waits for the count
    /// (`RetryWait::Pending`). A storage's key is used at once, before any allocation moves it.
    Pending(PendingKey),
}

/// The transaction-local conflicts a plan's requests met beside the independent reasons, each the
/// first of its kind with its request (ADR-020 D.3's order: another transaction's grant, then a
/// family grant, then a pending count).
#[derive(Debug, Default)]
struct Met {
    /// Another transaction's grant (§4.16.6): the establishment coordinates.
    external: Option<(usize, LeaseIdx)>,
    /// A grant of the establishing transaction itself, with its decider (ADR-020 I.1).
    family: Option<(usize, Decider)>,
    /// A pending count holding a transaction-local request back (ADR-020 I.5).
    pending: Option<(usize, PendingKey)>,
}

/// The slow path's admission (ADR-018 B.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Ownership (the owner or the active turn of the owning actor), or the shared domain: the
    /// barrier caches it for the operation as before.
    Owner,
    /// A lease of the context admits the access to storage of `domain`: a read verdict is
    /// cached; a write is never cached, and its stored value must pass
    /// `boundary::validate(.., Recipient::Owner(domain), ..)` before the store (B.4 step 5).
    Lease(Domain),
    /// The subdivision has live range grants (B.4 step 4): this one access is admitted, decided
    /// for its object and slots, and nothing is cached. `Some(domain)` when a lease of the
    /// context admitted it — a write then validates its stored value as under [`Verdict::Lease`].
    RangeChecked(Option<Domain>),
    /// An object of a shared region of ordinary objects (§4.14.5; ADR-019 J.3, J.6): every slot
    /// is a shared location, so the barrier performs the access through the mode's shared
    /// accessors (`AccessMode::read_shared`, `write_shared`) and validates a stored reference for
    /// repeated sharing first (`Recipient::Shared`, J.4). `cached`: no live grant covers the
    /// subdivision, so the barrier keeps the verdict in its third set
    /// (`AuthorityContext::cache_sh`), never in the other two; otherwise a grant covers it and
    /// this one access is admitted, decided per access and never cached (J.6) — the holder of a
    /// covering lease, or any execution the covering grants do not suspend.
    Shared {
        /// Whether the barrier may cache the verdict in `cache_sh`.
        cached: bool,
    },
}

impl Verdict {
    /// The domain a write under this verdict stores into when a lease admitted it (B.4 step 5),
    /// `None` under ownership and for a shared region's object, whose stores are validated for
    /// repeated sharing instead (ADR-019 J.4).
    pub fn lease_domain(self) -> Option<Domain> {
        match self {
            Verdict::Owner | Verdict::Shared { .. } => None,
            Verdict::Lease(domain) => Some(domain),
            Verdict::RangeChecked(domain) => domain,
        }
    }
}

/// Who lends storage that a structural operation — a registration, an unregistration, a resize,
/// a completion — would change ([`AuthorityTables::storage_lent_by`],
/// [`AuthorityTables::footprint_lent_by`]; ADR-018 C.8, ADR-019 F.3; §4.16.6, "registration,
/// unregistration, or structural modification").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lent {
    /// Nothing lends it.
    No,
    /// An ordinary grant: the operation refuses with `BorrowConflict`, an independent reason.
    Ordinary,
    /// Only transaction-local grants of other transactions, this one among them: the operation is
    /// otherwise authorized and waits for its return (§4.16.6).
    Local(LeaseIdx),
    /// Only transaction-local grants of the operating execution's own transaction, this one
    /// among them — its family's (ADR-020 I.1): `OwnershipError`, decided after every other
    /// reason (D.3).
    Family(LeaseIdx),
}

impl Lent {
    /// The classification of `grants` for the context `ctx` (every grant ordinary for `None`), in
    /// ADR-020 D.3's order: an ordinary grant first, then another transaction's, then the
    /// family's.
    fn of<'a>(grants: impl Iterator<Item = &'a Grant>, ctx: Option<&AuthorityContext>) -> Lent {
        let (mut external, mut family) = (None, None);
        for g in grants {
            match ctx.map(|ctx| g.locality(ctx.pid, ctx.family)) {
                Some(Locality::External) => {
                    external.get_or_insert(g.lease);
                }
                Some(Locality::Family) => {
                    family.get_or_insert(g.lease);
                }
                Some(Locality::Ordinary) | None => return Lent::Ordinary,
            }
        }
        match (external, family) {
            (Some(lease), _) => Lent::Local(lease),
            (None, Some(lease)) => Lent::Family(lease),
            (None, None) => Lent::No,
        }
    }
}

/// How the live grants over a `SharedStorage` treat one access to its cells
/// ([`AuthorityTables::shared_verdict`]; ADR-018 B.5, ADR-019 I.1, F.3; ADR-020 I.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedVerdict {
    /// No grant suspends it.
    Admitted,
    /// A live ordinary grant suspends it: `AccessSuspended`, or the waiting forms' FIFO wait
    /// (I.1–I.2).
    Suspended,
    /// Only the transaction-local grants of other transactions exclude it, `lease` among them
    /// (§4.16.6; F.3, WS-A9.3): an external access waits in the storage's FIFO, an attempt
    /// retries and waits at its retry point.
    Coordinate(LeaseIdx),
    /// Only transaction-local grants of the accessor's own transaction exclude it, `lease` among
    /// them (ADR-020 I.1; §20.13, §4.15.6): `OwnershipError`, the verdict the accessor's own
    /// authority gives under the family grant's exclusion — never `AccessSuspended`, which is an
    /// ordinary grant's (ADR-019 I.1). An M6b candidate meeting a preceding position's grant waits
    /// for its turn instead (J.3, WS-F4.2).
    Family(LeaseIdx),
}

/// What a queued waiting access depends on (ADR-019 I.4; Foundation §31), as
/// [`AuthorityTables::access_dependency`] answers it for the wait-chain diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDependency {
    /// The holders of the ordinary grants that suspend the access (for a grant held by an
    /// operation's pid block, its first pid), in grant order: a known edge to each.
    Holders(Vec<Pid>),
    /// No grant suspends the access itself; it waits for its turn behind the queue's head,
    /// this process (FIFO, §4.14.2): a known edge to it.
    Behind(Pid),
    /// Nothing known: the access is about to proceed, or no longer queued.
    Unknown,
}

/// The slots of one object an access touches (ADR-018 B.4 step 4), asked for only when its
/// subdivision has live range grants: the object, confirmed by identity, the logical indexed
/// slots `first..first + len` (0-based) and whether named slots are touched too — ranges cover
/// indexed slots only, so a named slot is governed by the subdivision's verdict alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotProbe {
    /// The object.
    pub target: Oop,
    /// Its identity hash.
    pub hash: u32,
    /// The first logical indexed slot.
    pub first: u32,
    /// How many indexed slots (0: none).
    pub len: u32,
    /// Whether named slots are touched.
    pub named: bool,
}

/// The [`SlotProbe`] of one access, computed at most once: the decision and, for a refusal, its
/// classification (ADR-019 I.1) both ask for it, and the barrier's probe reads the class table.
struct LazyProbe<F> {
    make: Option<F>,
    value: Option<Option<SlotProbe>>,
}

impl<F: FnOnce() -> Option<SlotProbe>> LazyProbe<F> {
    fn new(make: F) -> LazyProbe<F> {
        LazyProbe {
            make: Some(make),
            value: None,
        }
    }

    /// The probe, computed at the first call.
    fn get(&mut self) -> Option<SlotProbe> {
        if let Some(value) = self.value {
            return value;
        }
        let value = self.make.take().and_then(|make| make());
        self.value = Some(value);
        value
    }
}

type GrantMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;

/// The grants of the authority tables: by lease, the active ones per region (the "grant tree"
/// of ADR-002, a short list per region), the range grants per target identity hash (confirmed by
/// the target the grant holds: a hash alone is not unique) and the grants per holder. Grant
/// entries hold oops (range targets, shared storages): roots of the tables.
#[derive(Debug, Default)]
pub(crate) struct GrantTable {
    by_lease: GrantMap<LeaseIdx, Grant>,
    by_region: GrantMap<u32, Vec<LeaseIdx>>,
    /// One entry per range part of a live grant, by the target's identity hash (B.2).
    ranges: GrantMap<u32, Vec<LeaseIdx>>,
    /// The live grants of each holder, by pid (`validate_result`'s borrow coverage, B.4).
    by_holder: GrantMap<u64, Vec<LeaseIdx>>,
    /// The live grants over shared storages (B.5): they have no region.
    shared: Vec<LeaseIdx>,
    /// The live grants held by an operation's pid block (`span > 1`, B.7): found for any pid of
    /// the block by [`AuthorityTables::grants_held_by`].
    blocks: Vec<LeaseIdx>,
    /// How many live grants are transaction-local (ADR-019 F.3; slice WS-A9.3): a refusal looks
    /// for a transaction-local exclusion, and an establishment for a transaction-local
    /// conflict, only while one lives, so ordinary execution pays one load per refusal.
    local: usize,
}

impl GrantTable {
    /// Whether a transaction-local grant lives (ADR-019 F.3).
    pub(crate) fn has_local(&self) -> bool {
        self.local > 0
    }

    /// The grant of `lease`, if it is installed.
    pub(crate) fn get(&self, lease: LeaseIdx) -> Option<&Grant> {
        self.by_lease.get(&lease)
    }

    /// The grant of `lease`, mutably, if it is installed.
    pub(crate) fn get_mut(&mut self, lease: LeaseIdx) -> Option<&mut Grant> {
        self.by_lease.get_mut(&lease)
    }

    /// The live grants over `region`'s storage.
    pub(crate) fn of_region(&self, region: RegionId) -> &[LeaseIdx] {
        self.by_region.get(&region.0).map_or(&[], Vec::as_slice)
    }

    /// The live grants with a range over an object of identity hash `hash`.
    pub(crate) fn ranges_of(&self, hash: u32) -> &[LeaseIdx] {
        self.ranges.get(&hash).map_or(&[], Vec::as_slice)
    }

    /// The live grants over shared storages.
    pub(crate) fn of_shared(&self) -> &[LeaseIdx] {
        &self.shared
    }

    /// The live grants held by `pid`.
    pub(crate) fn held_by(&self, pid: u64) -> &[LeaseIdx] {
        self.by_holder.get(&pid).map_or(&[], Vec::as_slice)
    }

    /// Whether no grant lives.
    pub(crate) fn is_empty(&self) -> bool {
        self.by_lease.is_empty()
    }

    /// Secures room for `n` more grants of `holder` over `region` (an allocation lease's grant,
    /// ADR-018 C.1; WS-A8), so that [`insert`](Self::insert) allocates nothing.
    pub(crate) fn reserve_entries(&mut self, n: usize, region: Option<RegionId>, holder: Pid) {
        self.by_lease.reserve(n);
        if let Some(region) = region {
            self.by_region.entry(region.0).or_default().reserve(n);
        }
        self.by_holder.entry(holder.0).or_default().reserve(n);
    }

    /// Installs a grant that covers no range (an allocation lease's fresh storage, ADR-018 C.1;
    /// WS-A8) under its lease, region and holder. Allocates nothing after
    /// [`reserve_entries`](Self::reserve_entries).
    pub(crate) fn insert(&mut self, grant: Grant) {
        debug_assert!(!grant.coverage.has_ranges(), "ranges are install_grants'");
        if matches!(grant.class, GrantClass::TransactionLocal(_)) {
            self.local += 1;
        }
        if let Some(region) = grant.region {
            self.by_region
                .entry(region.0)
                .or_default()
                .push(grant.lease);
        }
        self.by_holder
            .entry(grant.holder.0)
            .or_default()
            .push(grant.lease);
        self.by_lease.insert(grant.lease, grant);
    }

    /// Visits every oop the grants hold.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for grant in self.by_lease.values_mut() {
            grant.coverage.trace(visitor);
        }
    }
}

/// Calls `f` for every range part of `coverage`.
fn for_each_range(coverage: &Coverage, f: &mut dyn FnMut(&Coverage)) {
    match coverage {
        Coverage::Range { .. } => f(coverage),
        Coverage::Union(parts) => parts.iter().for_each(|p| for_each_range(p, f)),
        _ => {}
    }
}

/// Whether a range part of `coverage` contains every slot `probe` touches (none of them named).
fn range_contains(coverage: &Coverage, probe: &SlotProbe) -> bool {
    let mut found = false;
    for_each_range(coverage, &mut |part| {
        if let Coverage::Range {
            target, first, len, ..
        } = part
            && *target == probe.target
            && *first <= probe.first
            && u64::from(probe.first) + u64::from(probe.len) <= u64::from(*first) + u64::from(*len)
        {
            found = true;
        }
    });
    found && probe.len > 0 && !probe.named
}

/// Whether a range part of `coverage` shares a slot with `probe` (identity-confirmed).
fn range_overlaps(coverage: &Coverage, probe: &SlotProbe) -> bool {
    let mut found = false;
    for_each_range(coverage, &mut |part| {
        if let Coverage::Range {
            target, first, len, ..
        } = part
            && *target == probe.target
            && *len > 0
            && ((probe.len > 0
                && u64::from(*first) < u64::from(probe.first) + u64::from(probe.len)
                && u64::from(probe.first) < u64::from(*first) + u64::from(*len))
                // An access to the whole object touches every named slot, which a temporary
                // footprint over named slots covers from `NAMED_SLOTS` on (C.7; WS-A8).
                || (probe.named && *first >= crate::fresh::NAMED_SLOTS))
        {
            found = true;
        }
    });
    found
}

/// Whether `kind` permits `op` to its holder.
fn mode_permits(kind: LeaseKind, op: Access) -> bool {
    match kind {
        LeaseKind::Exclusive | LeaseKind::Allocation => true,
        LeaseKind::ReadOnly => op == Access::Read,
    }
}

/// Whether grant `g` suspends `op` by `pid` over the storage it covers (§4.15.4–4.15.5): an
/// exclusive grant to another holder suspends everything, a read-only grant every write.
fn suspends(g: &Grant, pid: u64, op: Access) -> bool {
    match g.kind {
        LeaseKind::Exclusive | LeaseKind::Allocation => !g.holds(pid),
        LeaseKind::ReadOnly => op == Access::Write,
    }
}

/// Which live grants a decision of the slow path consults (ADR-019 F.3, slice WS-A9.3; ADR-020
/// I.1, D.3, slice WS-A10.1): the classification of a refusal asks the decision again over fewer
/// grants, in D.3's order of the reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Consulted {
    /// Every live grant: the verdict itself.
    All,
    /// The ordinary grants only: whether the access is *otherwise authorized* (§4.16.6, "with the
    /// transaction-local exclusions removed") — refused here, an independent reason decides.
    Ordinary,
    /// Every live grant but the context's family's ([`Locality::Family`]): refused here and
    /// admitted over the ordinary grants, another transaction's grant excludes the access;
    /// admitted here, a family grant does (ADR-020 I.1).
    WithoutFamily,
}

impl Consulted {
    /// Whether this decision consults `g` for an execution of `ctx`.
    fn consults(self, g: &Grant, ctx: &AuthorityContext) -> bool {
        self.consults_locality(g.locality(ctx.pid, ctx.family))
    }

    /// Whether this decision consults an exclusion of `locality` — a grant's, or a live
    /// fresh-storage holder's (`AuthorityTables::fresh_locality`; ADR-020 H.2, slice WS-A10.2).
    pub(crate) fn consults_locality(self, locality: Locality) -> bool {
        match self {
            Consulted::All => true,
            Consulted::Ordinary => locality == Locality::Ordinary,
            Consulted::WithoutFamily => locality != Locality::Family,
        }
    }

    /// Whether `g`, if consulted, suspends `op` by `ctx` ([`suspends`]).
    fn suspends(self, g: &Grant, ctx: &AuthorityContext, op: Access) -> bool {
        self.consults(g, ctx) && suspends(g, ctx.pid, op)
    }
}

impl AuthorityTables {
    /// Whether `sub` is `ancestor` or lies beneath it in its region's subdivision tree.
    pub fn sub_within(&self, sub: SubdivisionId, ancestor: SubdivisionId) -> bool {
        let mut at = Some(sub);
        while let Some(s) = at {
            if s == ancestor {
                return true;
            }
            at = self.subdivision(s.tag()).and_then(|r| r.parent);
        }
        false
    }

    /// Whether some of `object`'s storage (tagged `tag`, identity hash `hash`) lies in what
    /// grant `g` covers: a subtree containing its subdivision, or a range of it (the borrow
    /// coverage of `validate_result`, ADR-018 B.4).
    pub(crate) fn grant_covers_object(
        &self,
        g: &Grant,
        tag: mt_core::Tag,
        object: Oop,
        hash: u32,
    ) -> bool {
        let probe = SlotProbe {
            target: object,
            hash,
            first: 0,
            len: u32::MAX,
            named: false,
        };
        self.covers_sub(&g.coverage, SubdivisionId(tag.0)) || range_overlaps(&g.coverage, &probe)
    }

    /// Whether `coverage` covers every object of subdivision `sub` (a subtree containing it).
    fn covers_sub(&self, coverage: &Coverage, sub: SubdivisionId) -> bool {
        match coverage {
            Coverage::Subtree(s) | Coverage::Fresh(s) => self.sub_within(sub, *s),
            Coverage::Union(parts) => parts.iter().any(|p| self.covers_sub(p, sub)),
            Coverage::Range { .. } | Coverage::SharedCells { .. } => false,
        }
    }

    /// Whether two coverages share a logical location (§4.13.4).
    pub fn coverages_overlap(&self, a: &Coverage, b: &Coverage) -> bool {
        match (a, b) {
            (Coverage::Union(parts), other) | (other, Coverage::Union(parts)) => {
                parts.iter().any(|p| self.coverages_overlap(p, other))
            }
            (
                Coverage::Subtree(x) | Coverage::Fresh(x),
                Coverage::Subtree(y) | Coverage::Fresh(y),
            ) => self.sub_within(*x, *y) || self.sub_within(*y, *x),
            (Coverage::Subtree(x) | Coverage::Fresh(x), Coverage::Range { sub, len, .. })
            | (Coverage::Range { sub, len, .. }, Coverage::Subtree(x) | Coverage::Fresh(x)) => {
                *len > 0 && self.sub_within(*sub, *x)
            }
            (
                Coverage::Range {
                    target: t1,
                    first: f1,
                    len: l1,
                    ..
                },
                Coverage::Range {
                    target: t2,
                    first: f2,
                    len: l2,
                    ..
                },
            ) => {
                t1 == t2
                    && *l1 > 0
                    && *l2 > 0
                    && u64::from(*f1) < u64::from(*f2) + u64::from(*l2)
                    && u64::from(*f2) < u64::from(*f1) + u64::from(*l1)
            }
            (Coverage::SharedCells { storage: s1 }, Coverage::SharedCells { storage: s2 }) => {
                s1 == s2
            }
            (Coverage::SharedCells { .. }, _) | (_, Coverage::SharedCells { .. }) => false,
        }
    }

    /// Whether `inner` lies inside `outer` (§4.15.2: delegation cannot enlarge a footprint). A
    /// part of `inner` must lie inside one part of `outer` (conservative for a range that spans
    /// two parts of a union).
    pub fn coverage_contains(&self, outer: &Coverage, inner: &Coverage) -> bool {
        match (outer, inner) {
            (_, Coverage::Union(parts)) => parts.iter().all(|p| self.coverage_contains(outer, p)),
            (Coverage::Union(parts), _) => parts.iter().any(|p| self.coverage_contains(p, inner)),
            (
                Coverage::Subtree(o) | Coverage::Fresh(o),
                Coverage::Subtree(i) | Coverage::Fresh(i),
            ) => self.sub_within(*i, *o),
            (Coverage::Subtree(o) | Coverage::Fresh(o), Coverage::Range { sub, .. }) => {
                self.sub_within(*sub, *o)
            }
            (
                Coverage::Range {
                    target: t1,
                    first: f1,
                    len: l1,
                    ..
                },
                Coverage::Range {
                    target: t2,
                    first: f2,
                    len: l2,
                    ..
                },
            ) => {
                t1 == t2
                    && f1 <= f2
                    && u64::from(*f2) + u64::from(*l2) <= u64::from(*f1) + u64::from(*l1)
            }
            (Coverage::SharedCells { storage: s1 }, Coverage::SharedCells { storage: s2 }) => {
                s1 == s2
            }
            _ => false,
        }
    }

    /// The live grant of `lease`, if installed.
    pub fn grant(&self, lease: LeaseIdx) -> Option<&Grant> {
        self.grants.get(lease)
    }

    /// Whether a transaction-local exclusion lives (ADR-019 F.3; ADR-020 H.2): a
    /// transaction-local grant — a borrow's or an explicit allocation lease's — or a member's
    /// transaction-local default allocation lease. A refusal looks for one only then, so
    /// ordinary execution pays two loads per refusal.
    pub fn has_local_exclusions(&self) -> bool {
        self.grants.has_local() || self.has_local_defaults()
    }

    /// The live grants over `region`'s storage, in installation order up to removals.
    pub fn grants_of_region(&self, region: RegionId) -> Vec<Grant> {
        self.grants
            .of_region(region)
            .iter()
            .filter_map(|&l| self.grants.get(l).cloned())
            .collect()
    }

    /// Whether a live grant names `region`, or a structured child's default allocation lease
    /// lives with it as its destination (ADR-018 G.3, A9.1: such a region never retires, nor
    /// becomes a transfer unit).
    pub fn region_has_grants(&self, region: RegionId) -> bool {
        !self.grants.of_region(region).is_empty() || self.default_lease_count(region) > 0
    }

    /// Whether a live grant's footprint is `footprint` or a union containing it (§4.13.5:
    /// unregistration of a registration a live lease depends on is `BorrowConflict`).
    pub fn footprint_is_lent(&self, footprint: FootprintId) -> bool {
        let Some(record) = self.footprint(footprint) else {
            return false;
        };
        self.grants.of_region(record.region).iter().any(|&l| {
            self.grants.get(l).is_some_and(|g| {
                g.footprint == footprint
                    || self.footprint(g.footprint).is_some_and(|f| match &f.kind {
                        crate::tables::FootprintKind::Union(parts) => parts.contains(&footprint),
                        _ => false,
                    })
            })
        })
    }

    /// Whether `lease` is `start` or one of its ancestors in the lease tree.
    fn is_lease_ancestor(&self, lease: LeaseIdx, start: Option<LeaseIdx>) -> bool {
        let mut at = start;
        while let Some(l) = at {
            if l == lease {
                return true;
            }
            at = self.grants.get(l).and_then(|g| g.parent);
        }
        false
    }

    /// Step 1 of B.3 for `requests`, without effect (§4.15.3 step 1–2, §4.16.3): for each
    /// request in order, first whether a temporary descriptor it names still lives
    /// (`InvalidFootprint` once its allocation lease returned or it was released, whoever asks;
    /// WS-A8, slice A8.5), then the issuer's authority over the footprint's region — its owner, the
    /// active turn of its actor, the holder of a live lease whose delegation permits the request
    /// and which contains it (that lease becomes the request's `parent`), or the manager of the
    /// shared storage — else `OwnershipError`; then the footprint's validity in that region
    /// (`InvalidFootprint`); then its compatibility with the requests before it (overlapping
    /// footprints of which one is exclusive: `InvalidFootprint`) and with the live grants (an
    /// overlapping live grant is compatible only when both are read-only or it is the lease the
    /// request is delegated from or one of that lease's ancestors: `BorrowConflict` otherwise; an
    /// ordinary grant is never waited for, §4.11.3).
    ///
    /// **Transaction-local grants** (ADR-019 F.3; ADR-020 I.1, I.5, D.3; §4.16.6): a live
    /// transaction-local grant that a request overlaps incompatibly is no independent reason, so
    /// it answers no `BorrowConflict` of its own: every request is checked to the end first, and
    /// only when no independent reason refuses any of them does the first such conflict answer —
    /// another transaction's grant a refusal with [`GrantRefusal::local`] set, on which the
    /// establishment coordinates (§4.16.6: "It does not require an operation to wait when an
    /// independent reason already requires rejection"); else a grant of the issuer's own
    /// transaction, its family's, `OwnershipError` (§20.13; ADR-020 I.1); else, for a
    /// transaction-local request, a pending count the establishing transaction does not outrank
    /// ([`AuthorityTables::pending_conflict`]; I.5), a refusal with [`LocalConflict::Pending`],
    /// on which the establishing attempt retries and waits for the count. The family is the
    /// request's transaction for a transaction-local request, the issuer's otherwise
    /// (`AuthorityContext::family`), and a grant the designated holder holds is its own.
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): the verdict comes with the authority
    /// that decided it, which a member's witness records for a nested admission's plan: `Own`
    /// for an admission — the issuer's authority — and for a refusal by the issuer's missing
    /// authority or the plan's own form, `External` for a registration's validity, a live
    /// ordinary grant or another transaction's, a pending count and a default lease's growth,
    /// and a family grant's ([`Grant::family_decider`]: its position, or the parent's).
    pub fn validate_grants(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> Decided<Result<(), GrantRefusal>> {
        match self.validate_plan(issuer, requests) {
            Ok(()) => Decided::new(Ok(()), Decider::Own),
            Err((refusal, decider)) => Decided::new(Err(refusal), decider),
        }
    }

    /// The verdict of [`validate_grants`](Self::validate_grants) with the decider of a refusal.
    fn validate_plan(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> Result<(), (GrantRefusal, Decider)> {
        let principal = Principal::of(issuer);
        let mut met = Met::default();
        for i in 0..requests.len() {
            // A dead temporary descriptor is `InvalidFootprint` before the issuer's authority
            // (§4.23.6–4.23.7; WS-A8, slice A8.5): its death is fixed at its lease's return.
            self.temporary_alive_for(&requests[i], i)
                .map_err(|refusal| (refusal, Decider::External))?;
            let parent = self
                .issuer_authority(issuer, principal, &requests[i], i)
                .map_err(|refusal| {
                    let decider = match refusal.category {
                        ErrorCategory::BorrowConflict => Decider::External,
                        _ => Decider::Own,
                    };
                    (refusal, decider)
                })?;
            requests[i].parent = parent;
            let request = &requests[i];
            self.footprint_valid_for(request, i)
                .map_err(|refusal| (refusal, Decider::External))?;
            for earlier in &requests[..i] {
                if self.coverages_overlap(&earlier.coverage, &request.coverage)
                    && (earlier.kind != LeaseKind::ReadOnly || request.kind != LeaseKind::ReadOnly)
                {
                    return Err((
                        GrantRefusal::new(
                            ErrorCategory::InvalidFootprint,
                            i,
                            "the plan's footprints overlap and one of them is lent exclusively",
                        ),
                        Decider::Own,
                    ));
                }
            }
            self.compatible_with_live(issuer, request, i, &mut met)?;
        }
        // ADR-020 D.3's order: another transaction's grant, then a family grant, then a count.
        if let Some((i, lease)) = met.external {
            return Err((
                GrantRefusal::coordinating(i, LocalConflict::Grant(lease)),
                Decider::External,
            ));
        }
        if let Some((i, decider)) = met.family {
            return Err((GrantRefusal::family(i), decider));
        }
        if let Some((i, key)) = met.pending {
            return Err((
                GrantRefusal::coordinating(i, LocalConflict::Pending(key)),
                Decider::External,
            ));
        }
        Ok(())
    }

    /// The issuer's authority over request `i` (B.3 step 1): `Ok(None)` for the owner, the
    /// active turn of the owning actor or the manager, `Ok(Some(lease))` for the holder of a
    /// lease that may delegate it.
    fn issuer_authority(
        &self,
        issuer: &AuthorityContext,
        principal: Principal,
        request: &GrantRequest,
        i: usize,
    ) -> Result<Option<LeaseIdx>, GrantRefusal> {
        let refused = GrantRefusal::new(
            ErrorCategory::OwnershipError,
            i,
            "only the owner of the footprint's region, the manager of the shared storage or shared region or the holder of a lease that may delegate it can lend it",
        );
        if !matches!(request.kind, LeaseKind::Exclusive | LeaseKind::ReadOnly) {
            // Allocation requests are validated by C.1 (WS-A8), never as a borrow.
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "a borrow is exclusive or read-only",
            ));
        }
        // A temporary footprint a default allocation lease issued (ADR-018 A9.4, C.7): its holder
        // lends it, as the holder of an explicit lease lends its own (below) — owner-issued in the
        // lease tree, since the default lease has no record —; the destination's owner may not
        // while the lease lives (its storage is excluded from the owner, §4.21.5), anyone else
        // has no authority.
        if let Some(crate::fresh::FreshHolder::Default(holder)) =
            self.temporary_issuer_of(request.footprint)
        {
            return if holder.0 == issuer.pid {
                Ok(None)
            } else if request
                .region
                .and_then(|r| self.region(r))
                .is_some_and(|r| principal.holds(r.domain))
            {
                Err(GrantRefusal::new(
                    ErrorCategory::BorrowConflict,
                    i,
                    "the footprint lies in a live default allocation lease's fresh storage (§4.21.5)",
                ))
            } else {
                Err(refused)
            };
        }
        match request.region {
            Some(region) => {
                if self.region(region).is_none() {
                    return Err(refused);
                }
                // The owner — or a shared region's manager, who lends it through its management
                // capability (§4.14.5 "Management"; ADR-019 J.6).
                if self.manages(principal, region) {
                    return Ok(None);
                }
            }
            None => {
                if request.manager {
                    return Ok(None);
                }
            }
        }
        for &lease in &issuer.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if !g.holds(issuer.pid) || g.region != request.region {
                continue;
            }
            let permitted = match (g.delegation, g.kind, request.kind) {
                // The holder of an allocation lease lends the temporary footprints it issued
                // (C.7, §4.23.2; WS-A8), exclusively or read-only.
                (_, LeaseKind::Allocation, _) => {
                    self.temporary_lease_of(request.footprint) == Some(lease)
                }
                (Delegation::None, _, _) => false,
                (_, _, LeaseKind::ReadOnly) => true,
                (Delegation::Partition, LeaseKind::Exclusive, LeaseKind::Exclusive) => true,
                _ => false,
            };
            if permitted && self.coverage_contains(&g.coverage, &request.coverage) {
                return Ok(Some(lease));
            }
        }
        Err(refused)
    }

    /// The footprint of request `i` is a valid registration of its region (B.3 step 1).
    fn footprint_valid_for(&self, request: &GrantRequest, i: usize) -> Result<(), GrantRefusal> {
        let in_region = self
            .footprint(request.footprint)
            .is_some_and(|f| Some(f.region) == request.region || request.region.is_none());
        if !in_region || !self.footprint_is_valid(request.footprint) {
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "the footprint is not a valid registration of its region",
            ));
        }
        // A range's target must still be the registered object of that region (identity
        // confirmed: the caller resolved it from the descriptor, whose hash the record keeps).
        let mut ranges_ok = true;
        for_each_range(&request.coverage, &mut |part| {
            if let Coverage::Range { sub, .. } = part {
                ranges_ok &= self.subdivision(sub.tag()).map(|s| s.region) == request.region;
            }
        });
        if !ranges_ok {
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "a range's object is not a member of the footprint's region",
            ));
        }
        Ok(())
    }

    /// Request `i` against the live grants and the pending counts (B.3 step 1, §4.11.3): `Err`
    /// for an independent refusal with its decider; otherwise the first transaction-local
    /// conflict of each kind is noted in `met` — another transaction's grant, a family grant with
    /// its decider (ADR-020 I.1, D.3), and for a transaction-local request a pending count that
    /// holds it back (I.5) — for [`validate_plan`](Self::validate_plan) to answer once every
    /// request passed every independent check.
    fn compatible_with_live(
        &self,
        issuer: &AuthorityContext,
        request: &GrantRequest,
        i: usize,
        met: &mut Met,
    ) -> Result<(), (GrantRefusal, Decider)> {
        // A whole-region borrow would cover the fresh storage of the default allocation leases
        // that live with the region as their destination (§4.21.6; ADR-018 A9.1), which have no
        // grant entry: they are counted with the region instead.
        if let Some(region) = request.region
            && self.default_lease_count(region) > 0
            && self.covers_whole_region(&request.coverage, region)
        {
            return Err((
                GrantRefusal::new(
                    ErrorCategory::BorrowConflict,
                    i,
                    "a structured child's default allocation lease grows the region (§4.21.6)",
                ),
                Decider::External,
            ));
        }
        let live = match request.region {
            Some(region) => self.grants.of_region(region),
            None => self.grants.of_shared(),
        };
        // The establishing transaction (ADR-020 I.1): the request's for a transaction-local
        // request, the issuer's otherwise.
        let family = request.class.age().or(issuer.family);
        for &lease in live {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if !self.coverages_overlap(&g.coverage, &request.coverage)
                || self.is_lease_ancestor(lease, request.parent)
                || (g.kind == LeaseKind::ReadOnly && request.kind == LeaseKind::ReadOnly)
            {
                continue;
            }
            match g.locality(request.holder.0, family) {
                // §4.16.6: another transaction's exclusion is coordinated with, never a conflict.
                Locality::External => {
                    met.external.get_or_insert((i, lease));
                }
                // ADR-020 I.1: within the transaction the accepted plan rules.
                Locality::Family => {
                    met.family.get_or_insert((i, g.family_decider()));
                }
                Locality::Ordinary => {
                    return Err((
                        GrantRefusal::new(
                            ErrorCategory::BorrowConflict,
                            i,
                            "an incompatible grant is live over the footprint",
                        ),
                        Decider::External,
                    ));
                }
            }
        }
        // Fairness (ADR-020 I.5): a count outlives the grant its waiters waited for, so a
        // transaction-local request meets it whether or not a grant still covers the footprint.
        if met.pending.is_none()
            && let Some(age) = request.class.age()
            && let Some(key) = self.pending_conflict(&request.coverage, age)
        {
            met.pending = Some((i, key));
        }
        Ok(())
    }

    /// Records the position `position` of the operation `scope` as what the transaction-local
    /// grant of `lease` is held for (ADR-020 D.3: "position j", decided from the grant's holder;
    /// [`Grant::held_for`]), so that a verdict the grant gives another execution of its
    /// transaction answers `Decider::Position`. Called under the write lock of the acceptance
    /// that installed the grant, before any other execution can meet it (WS-A10.2's plans inside
    /// attempts; a test). `false` for an unknown lease or an ordinary grant. Allocates nothing.
    pub fn set_grant_position(&mut self, lease: LeaseIdx, scope: ScopeIdx, position: u32) -> bool {
        match self.grants.get_mut(lease) {
            Some(grant) if grant.class != GrantClass::Ordinary => {
                grant.held_for = Some((scope, position));
                true
            }
            _ => false,
        }
    }

    /// Step 2 of B.3 for the table: secures the capacity `requests` will take, so that
    /// [`install_grants`](Self::install_grants) allocates nothing.
    pub fn reserve_grants(&mut self, requests: &[GrantRequest]) {
        let n = requests.len();
        self.grants.by_lease.reserve(n);
        self.grants.shared.reserve(n);
        // The per-region, per-holder and per-target lists are created here, so acceptance only
        // pushes onto lists whose capacity this secured.
        for request in requests {
            if let Some(region) = request.region {
                self.grants
                    .by_region
                    .entry(region.0)
                    .or_default()
                    .reserve(n);
            }
            self.grants
                .by_holder
                .entry(request.holder.0)
                .or_default()
                .reserve(n);
            for_each_range(&request.coverage, &mut |part| {
                if let Coverage::Range { hash, .. } = part {
                    self.grants.ranges.entry(*hash).or_default().reserve(n * 4);
                }
            });
        }
    }

    /// Step 4 of B.3, the acceptance point: validates `requests` once more — another holder may
    /// have installed a grant since step 1 — and installs one grant per request under `leases`
    /// (the indices the ledger reservation pre-assigned, in request order), all or none. Allocates
    /// nothing after [`reserve_grants`](Self::reserve_grants) for the same requests. The caller
    /// flushes the issuer's caches afterwards; under ownership no other principal can hold a
    /// verdict the new grants suspend (B.3).
    pub fn install_grants(
        &mut self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
        leases: &[LeaseIdx],
    ) -> Result<(), GrantRefusal> {
        assert_eq!(
            requests.len(),
            leases.len(),
            "one pre-assigned lease index per request"
        );
        self.validate_grants(issuer, requests).verdict?;
        // Nothing grows when step 2 reserved for these requests; an acceptance over the same
        // region that ran in between may have taken that capacity, which this tops up.
        self.reserve_grants(requests);
        for (request, &lease) in requests.iter().zip(leases) {
            let grant = Grant {
                lease,
                kind: request.kind,
                class: request.class,
                holder: request.holder,
                span: 1,
                delegation: request.delegation,
                coverage: request.coverage.clone(),
                parent: request.parent,
                region: request.region,
                footprint: request.footprint,
                saved_version: 0,
                held_for: None,
            };
            if matches!(request.class, GrantClass::TransactionLocal(_)) {
                self.grants.local += 1;
            }
            match request.region {
                Some(region) => self
                    .grants
                    .by_region
                    .entry(region.0)
                    .or_default()
                    .push(lease),
                None => self.grants.shared.push(lease),
            }
            self.grants
                .by_holder
                .entry(request.holder.0)
                .or_default()
                .push(lease);
            // A range takes its object's subdivision off the cached path (B.4 step 4).
            for_each_range(&request.coverage, &mut |part| {
                if let Coverage::Range { hash, sub, .. } = part {
                    self.grants.ranges.entry(*hash).or_default().push(lease);
                    if let Some(s) = self.subdivision_entry(*sub) {
                        s.range_grants += 1;
                    }
                }
            });
            self.grants.by_lease.insert(lease, grant);
        }
        Ok(())
    }

    /// Removes the grant of `lease` (B.6: the second step of a return, after the ledger record
    /// became `Returning`) and answers it. Allocates nothing; it restores authority only, so no
    /// verdict anyone cached becomes wrong and no quiescence is needed — a returning holder
    /// flushes its own caches. A subdivision whose last range grant goes returns to the cached
    /// path.
    pub fn remove_grant(&mut self, lease: LeaseIdx) -> Option<Grant> {
        let grant = self.grants.by_lease.remove(&lease)?;
        if matches!(grant.class, GrantClass::TransactionLocal(_)) {
            self.grants.local = self.grants.local.saturating_sub(1);
        }
        if let Some(region) = grant.region
            && let Some(list) = self.grants.by_region.get_mut(&region.0)
            && let Some(at) = list.iter().position(|&l| l == lease)
        {
            list.swap_remove(at);
        }
        if grant.region.is_none()
            && let Some(at) = self.grants.shared.iter().position(|&l| l == lease)
        {
            self.grants.shared.swap_remove(at);
        }
        if let Some(list) = self.grants.by_holder.get_mut(&grant.holder.0)
            && let Some(at) = list.iter().position(|&l| l == lease)
        {
            list.swap_remove(at);
        }
        if grant.span > 1
            && let Some(at) = self.grants.blocks.iter().position(|&l| l == lease)
        {
            self.grants.blocks.swap_remove(at);
        }
        for_each_range(&grant.coverage, &mut |part| {
            if let Coverage::Range { hash, sub, .. } = part {
                if let Some(list) = self.grants.ranges.get_mut(hash)
                    && let Some(at) = list.iter().position(|&l| l == lease)
                {
                    list.swap_remove(at);
                }
                if let Some(s) = self.subdivision_entry(*sub) {
                    s.range_grants = s.range_grants.saturating_sub(1);
                }
            }
        });
        // An allocation lease ends with its grant: its fresh storage consolidates (C.4; WS-A8).
        if grant.kind == LeaseKind::Allocation {
            self.end_allocation_lease(lease);
        }
        Some(grant)
    }

    /// Whether a lease of `ctx` covers some of the storage of `target` (tagged `tag`, identity
    /// hash `hash`): a subtree containing its subdivision or a range of it.
    pub fn context_leases_cover(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        target: Oop,
        hash: u32,
    ) -> bool {
        let sub = SubdivisionId(tag.0);
        let probe = SlotProbe {
            target,
            hash,
            first: 0,
            len: u32::MAX,
            named: false,
        };
        ctx.leases.iter().any(|&l| {
            self.grants.get(l).is_some_and(|g| {
                g.holds(ctx.pid)
                    && (self.covers_sub(&g.coverage, sub) || range_overlaps(&g.coverage, &probe))
            })
        })
    }

    /// Records the version an exclusive shared-storage grant replaced (B.5), set inside the
    /// acceptance's world stop when the grant's marks are made.
    pub fn set_saved_version(&mut self, lease: LeaseIdx, version: u64) {
        if let Some(grant) = self.grants.by_lease.get_mut(&lease) {
            grant.saved_version = version;
        }
    }

    /// Whether `ctx` may perform `op` on the cells of shared storage `storage` while grants live
    /// over it (ADR-018 B.5; §4.15.4–4.15.6, F-34.3-018): with an exclusive grant only its holder
    /// reaches the cells — the manager included, everyone else is refused — and a holder of a
    /// read-only sub-lease of it may read; with read-only grants everyone reads and nobody
    /// writes. A refusal is [`Suspended`](crate::AccessFault::Suspended) (ADR-019 I.1,
    /// `AccessSuspended`) before any cell is touched: the authority to access the cells is the
    /// `SharedReference`, a bearer capability whose mode the primitive checked first, so a
    /// refusal here is always a live grant's suspension. The shared primitives ask only when the
    /// storage's `STATE` records a grant. A refusal by transaction-local grants alone is a
    /// suspension here too; [`shared_verdict`](Self::shared_verdict) tells it apart (ADR-019 F.3).
    pub fn shared_access(
        &self,
        ctx: &AuthorityContext,
        storage: Oop,
        op: Access,
    ) -> Result<(), crate::AccessFault> {
        if self.shared_admits(ctx, storage, op, Consulted::All) {
            Ok(())
        } else {
            Err(crate::AccessFault::Suspended)
        }
    }

    /// The verdict of [`shared_access`](Self::shared_access) classified in ADR-020 D.3's order of
    /// the reasons (ADR-019 F.3, I.1; ADR-020 I.1; §4.16.6): [`SharedVerdict::Suspended`] when an
    /// ordinary grant suspends it, an independent reason (`AccessSuspended`);
    /// [`SharedVerdict::Coordinate`] when the access would be admitted were the transaction-local
    /// grants removed and another transaction's excludes it — the external access waits for the
    /// grant it names, in the storage's FIFO —; [`SharedVerdict::Family`] when only a grant of the
    /// context's own transaction excludes it (`OwnershipError`).
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): every `SharedStorage` verdict comes
    /// with the authority that decided it, which a member's witness records: `Own` for an
    /// admission — the `SharedReference`, or a lease the context holds over the storage —, the
    /// parent's for one by a lease an operation's pid block holds, `External` for a suspension
    /// or a coordination, a family grant's ([`Grant::family_decider`]) for its exclusion. The
    /// shared primitives ask only when the storage's `STATE` records a grant, so the decider is
    /// computed on that slow path alone.
    pub fn shared_verdict(
        &self,
        ctx: &AuthorityContext,
        storage: Oop,
        op: Access,
    ) -> Decided<SharedVerdict> {
        if self.shared_admits(ctx, storage, op, Consulted::All) {
            let by_block = self.grants.of_shared().iter().any(|&l| {
                self.grants.get(l).is_some_and(|g| {
                    matches!(g.coverage, Coverage::SharedCells { storage: s } if s == storage)
                        && g.span > 1
                        && g.holds(ctx.pid)
                        && ctx.leases.contains(&g.lease)
                })
            });
            let decider = if by_block {
                Decider::Parent
            } else {
                Decider::Own
            };
            return Decided::new(SharedVerdict::Admitted, decider);
        }
        if self.grants.has_local() && self.shared_admits(ctx, storage, op, Consulted::Ordinary) {
            let excluding = |locality: Locality| {
                self.suspending_grants(ctx, storage, op)
                    .into_iter()
                    .find(|g| g.locality(ctx.pid, ctx.family) == locality)
            };
            if !self.shared_admits(ctx, storage, op, Consulted::WithoutFamily) {
                if let Some(g) = excluding(Locality::External) {
                    return Decided::new(SharedVerdict::Coordinate(g.lease), Decider::External);
                }
            } else if let Some(g) = excluding(Locality::Family) {
                return Decided::new(SharedVerdict::Family(g.lease), g.family_decider());
            }
        }
        Decided::new(SharedVerdict::Suspended, Decider::External)
    }

    /// Whether the grants over `storage` that `consulted` names admit `op` by `ctx`: the rule of
    /// [`shared_access`](Self::shared_access).
    fn shared_admits(
        &self,
        ctx: &AuthorityContext,
        storage: Oop,
        op: Access,
        consulted: Consulted,
    ) -> bool {
        let over =
            |g: &&Grant| matches!(g.coverage, Coverage::SharedCells { storage: s } if s == storage);
        let live: Vec<&Grant> = self
            .grants
            .of_shared()
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .filter(over)
            .filter(|g| consulted.consults(g, ctx))
            .collect();
        let held = |g: &Grant| g.holds(ctx.pid) && ctx.leases.contains(&g.lease);
        match live.iter().find(|g| g.kind == LeaseKind::Exclusive) {
            Some(exclusive) => {
                let lent_on = live
                    .iter()
                    .any(|g| g.parent == Some(exclusive.lease) && suspends(g, ctx.pid, op));
                if held(exclusive) && !lent_on {
                    return true;
                }
                // A read-only sub-lease of the exclusive grant reads.
                let reader = live
                    .iter()
                    .any(|g| g.kind == LeaseKind::ReadOnly && g.parent.is_some() && held(g));
                op == Access::Read && reader
            }
            None => !(op == Access::Write && !live.is_empty()),
        }
    }

    /// The live grants over `storage` that suspend `op` by `ctx` (ADR-018 B.5; ADR-019 I.2,
    /// I.4): empty exactly when [`shared_access`](Self::shared_access) admits the access. Under
    /// an exclusive grant: for its holder, the sub-leases of it that suspend the holder; for
    /// anyone else the grant itself — and every read-only grant for a write —, unless a
    /// read-only sub-lease of it held by `ctx` admits a read. Without one: every read-only grant
    /// for a write, nothing for a read. Allocates the answer (the waiting forms and the
    /// diagnostics ask, never a settlement).
    pub fn suspending_grants(
        &self,
        ctx: &AuthorityContext,
        storage: Oop,
        op: Access,
    ) -> Vec<&Grant> {
        let live: Vec<&Grant> = self
            .grants
            .of_shared()
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .filter(|g| matches!(g.coverage, Coverage::SharedCells { storage: s } if s == storage))
            .collect();
        let held = |g: &Grant| g.holds(ctx.pid) && ctx.leases.contains(&g.lease);
        match live
            .iter()
            .copied()
            .find(|g| g.kind == LeaseKind::Exclusive)
        {
            Some(exclusive) if held(exclusive) => live
                .iter()
                .copied()
                .filter(|g| g.parent == Some(exclusive.lease) && suspends(g, ctx.pid, op))
                .collect(),
            Some(exclusive) => {
                let reader = live
                    .iter()
                    .any(|g| g.kind == LeaseKind::ReadOnly && g.parent.is_some() && held(g));
                if op == Access::Read && reader {
                    return Vec::new();
                }
                live.iter()
                    .copied()
                    .filter(|g| {
                        g.lease == exclusive.lease
                            || (op == Access::Write && g.kind == LeaseKind::ReadOnly)
                    })
                    .collect()
            }
            None if op == Access::Write => live,
            None => Vec::new(),
        }
    }

    /// The at-once rule of a waiting access (ADR-019 I.2, F-34.3-217; §4.14.2): whether an
    /// ordinary grant that suspends `op` by `ctx` on `storage` is held by an execution of
    /// `ancestry` — the waiter and its structured ancestors, nearest first, as
    /// `mt_ledger::Ledger::structured_ancestry` answers them —, a grant that cannot return
    /// before the waiter settles; the access then signals `AccessSuspended` at once instead of
    /// queueing. A grant held by an operation's pid block is held by each of its pids (B.7).
    pub fn suspended_by_ancestry(
        &self,
        ctx: &AuthorityContext,
        storage: Oop,
        op: Access,
        ancestry: &[Pid],
    ) -> bool {
        self.suspending_grants(ctx, storage, op)
            .into_iter()
            .filter(|g| g.class == GrantClass::Ordinary)
            .any(|g| ancestry.iter().any(|a| g.holds(a.0)))
    }

    /// What the queued waiting access of `pid` in `queue` depends on (ADR-019 I.4; Foundation
    /// §31: "a waiting shared-storage access … as a known dependency on the holders of the
    /// ordinary grants that suspend it"): the holders of the ordinary grants that suspend it —
    /// judged with the leases over the storage that `pid` holds, as its own context would —;
    /// when none suspends it and it waits for its turn behind the queue's head, the head;
    /// [`AccessDependency::Unknown`] otherwise (about to proceed, or no longer queued). A
    /// transaction waiting at its retry point among the queue's retry waiters (I.3, WS-A9.2b)
    /// depends on the holders alike, and never on the head: it holds no place in the FIFO.
    /// Diagnostics only: allocates.
    pub fn access_dependency(&self, queue: AccessWaitIdx, pid: Pid) -> AccessDependency {
        let queues = &self.access_queues;
        // ADR-019 F.3, I.4 (WS-A9.3): a wait for a transaction-local grant's return depends on the
        // grant's holder, the granting attempt's process — implementation diagnostics only
        // (§4.16.7).
        if let Some(lease) = queues.lease(queue) {
            return match self.grants.get(lease) {
                Some(g) if queues.lease_waiters(queue).contains(&pid) => {
                    AccessDependency::Holders(vec![g.holder])
                }
                _ => AccessDependency::Unknown,
            };
        }
        // ADR-020 I.5: a transaction waiting at its retry point for a pending count waits behind
        // the waiters registered in it — an ordinary waiter, or an older transaction.
        if queues.count_key(queue).is_some() {
            return match queues.first_blocking(queue, None) {
                Some(first) if queues.is_count_waiter(queue, pid) => {
                    AccessDependency::Behind(first)
                }
                _ => AccessDependency::Unknown,
            };
        }
        let Some(storage) = queues.storage(queue) else {
            return AccessDependency::Unknown;
        };
        let (op, ticketed) = match (queues.ticket_of(queue, pid), queues.retry_op(queue, pid)) {
            (Some(ticket), _) => (ticket.op, true),
            (None, Some(op)) => (op, false),
            (None, None) => return AccessDependency::Unknown,
        };
        let mut ctx = AuthorityContext::unbound(pid.0);
        ctx.leases = self
            .grants_held_by(pid.0)
            .filter(|g| matches!(g.coverage, Coverage::SharedCells { storage: s } if s == storage))
            .map(|g| g.lease)
            .collect();
        let suspending = self.suspending_grants(&ctx, storage, op);
        let mut holders: Vec<Pid> = Vec::new();
        for g in &suspending {
            if g.class == GrantClass::Ordinary && !holders.contains(&g.holder) {
                holders.push(g.holder);
            }
        }
        // Only transaction-local grants of other attempts suspend it (F.3, I.4): an edge to their
        // holders, the granting attempts' processes.
        if holders.is_empty() {
            for g in &suspending {
                if g.is_external_local(pid.0, None) && !holders.contains(&g.holder) {
                    holders.push(g.holder);
                }
            }
        }
        if !holders.is_empty() {
            return AccessDependency::Holders(holders);
        }
        match queues.head(queue) {
            Some(head) if ticketed && head.pid != pid => AccessDependency::Behind(head.pid),
            _ => AccessDependency::Unknown,
        }
    }

    /// The live grants `pid` holds (ADR-018 B.4: the borrow coverage of `validate_result`),
    /// those of an operation's pid block that spans it included (B.7).
    pub fn grants_held_by(&self, pid: u64) -> impl Iterator<Item = &Grant> {
        let blocks = self
            .grants
            .blocks
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .filter(move |g| g.holder.0 != pid && g.holds(pid));
        self.grants
            .held_by(pid)
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .chain(blocks)
    }

    /// Makes the installed grant of `lease` one held by an operation's pid block: the `span`
    /// pids from its holder's (ADR-018 B.7; WS-F3.6) — a read-only footprint lent to every
    /// invocation of a parallel collection or reduction, which the operation holds as one grant
    /// whatever its width. Called right after the acceptance installed it, before any invocation
    /// starts; `false` for an unknown lease or an exclusive grant (only a read-only footprint is
    /// lent to many at once).
    pub fn set_holder_span(&mut self, lease: LeaseIdx, span: u32) -> bool {
        let Some(grant) = self.grants.by_lease.get_mut(&lease) else {
            return false;
        };
        if grant.kind != LeaseKind::ReadOnly {
            return false;
        }
        grant.span = span.max(1);
        if grant.span > 1 && !self.grants.blocks.contains(&lease) {
            self.grants.blocks.push(lease);
        }
        true
    }

    /// Whether a live grant covers the storage of `target`, an object tagged `tag` whose identity
    /// hash is `hash`: a subtree containing its subdivision, or a range of it (ADR-018 C.8: the
    /// structural operations a grant forbids — registration, a resize, a layout change — refuse
    /// with `BorrowConflict` while one does).
    pub fn storage_is_lent(&self, tag: mt_core::Tag, target: Oop, hash: u32) -> bool {
        self.storage_lent_by(tag, target, hash, None) != Lent::No
    }

    /// Who lends some of the storage of `target` (tagged `tag`, identity hash `hash`), for a
    /// structural operation by the execution of `ctx` (ADR-018 C.8; ADR-019 F.3, slice WS-A9.3;
    /// ADR-020 I.1; §4.16.6: "registration, unregistration, or structural modification"), in
    /// ADR-020 D.3's order: [`Lent::Ordinary`] when an ordinary grant covers it, an independent
    /// reason for `BorrowConflict`; [`Lent::Local`] when only transaction-local grants do and one
    /// is another transaction's, which the operation waits for; [`Lent::Family`] when only grants
    /// of the execution's own transaction do (`OwnershipError`); [`Lent::No`] otherwise. With
    /// `ctx` `None` every grant counts as ordinary.
    pub fn storage_lent_by(
        &self,
        tag: mt_core::Tag,
        target: Oop,
        hash: u32,
        ctx: Option<&AuthorityContext>,
    ) -> Lent {
        if self.grants.is_empty() {
            return Lent::No;
        }
        let Some(region) = self.region_of_tag(tag) else {
            return Lent::No;
        };
        let sub = SubdivisionId(tag.0);
        let probe = SlotProbe {
            target,
            hash,
            first: 0,
            len: u32::MAX,
            named: false,
        };
        let covering = self
            .grants
            .of_region(region)
            .iter()
            .filter(|&&l| {
                self.grants
                    .get(l)
                    .is_some_and(|g| self.covers_sub(&g.coverage, sub))
            })
            .chain(self.grants.ranges_of(hash).iter().filter(|&&l| {
                self.grants
                    .get(l)
                    .is_some_and(|g| range_overlaps(&g.coverage, &probe))
            }));
        Lent::of(covering.filter_map(|&l| self.grants.get(l)), ctx)
    }

    /// Who lends footprint `footprint` (ADR-018 C.8, §4.13.5; ADR-019 F.3): the grants whose
    /// footprint is `footprint` or a union containing it, classified for the unregistering
    /// execution of `ctx` as [`storage_lent_by`](Self::storage_lent_by) does.
    pub fn footprint_lent_by(
        &self,
        footprint: FootprintId,
        ctx: Option<&AuthorityContext>,
    ) -> Lent {
        let Some(record) = self.footprint(footprint) else {
            return Lent::No;
        };
        let lending = self
            .grants
            .of_region(record.region)
            .iter()
            .filter_map(|&l| {
                self.grants.get(l).filter(|g| {
                    g.footprint == footprint
                        || self.footprint(g.footprint).is_some_and(|f| match &f.kind {
                            crate::tables::FootprintKind::Union(parts) => {
                                parts.contains(&footprint)
                            }
                            _ => false,
                        })
                })
            });
        Lent::of(lending, ctx)
    }

    /// The slow path of the barrier with grants (ADR-018 B.4 steps 1 and 3; ADR-002 (a)–(c)):
    /// the verdict for `ctx`'s `op` on objects tagged `tag`, or the refusal. Unknown and retired
    /// tags, escrowed, discarded and runtime regions refuse; the shared domain admits; the owner
    /// (or the active turn of the owning actor) is admitted unless a live grant covering the
    /// subdivision suspends it; a non-owner is admitted by a lease of its context that covers
    /// the subdivision with the operation's mode and whose own sub-leases do not suspend it there.
    /// A subdivision with live range grants answers per object and slot: without them (a check
    /// by tag alone) it refuses — use [`verdict_at`](Self::verdict_at).
    ///
    /// The verdict alone: [`verdict_at`](Self::verdict_at) answers it with its decider (ADR-020
    /// D.3), which a check by tag — the tables' `check`, the tests — does not record.
    pub fn verdict(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
    ) -> Result<Verdict, crate::AccessFault> {
        self.verdict_at(ctx, tag, op, || None).verdict
    }

    /// [`verdict`](Self::verdict) for one access to known slots (ADR-018 B.4 step 4): when the
    /// subdivision has live range grants, `probe` names the object and the slots, and the access
    /// is decided for them, never cached ([`Verdict::RangeChecked`]): a lease of the context
    /// whose range contains every slot touched admits it (unless a sub-lease it issued covers
    /// one of them); otherwise the subdivision's verdict admits it unless a range grant over one
    /// of those slots suspends the context there — an exclusive range lent to another holder,
    /// or any read-only range for a write. A bulk access is thereby admitted only when the whole
    /// interval is. `probe` runs only for such a subdivision; `None` refuses.
    ///
    /// A refusal is classified by ADR-019 I.1's rule (the module documentation):
    /// [`Suspended`](crate::AccessFault::Suspended) when the context's authority is present and
    /// only the live grants that exclude it refuse the access,
    /// [`Ownership`](crate::AccessFault::Ownership) otherwise. Admitted accesses never reach the
    /// classification.
    ///
    /// **Transaction-local exclusions** (ADR-019 F.3; ADR-020 I.1, D.3; §4.16.6) are told apart in
    /// D.3's order of the reasons, each by deciding again over fewer grants: a refusal that the
    /// ordinary grants alone give — missing authority or an ordinary grant's suspension — is an
    /// independent reason, classified by ADR-019 I.1's rule as above; otherwise the access is
    /// *otherwise authorized*, and when another transaction's grant excludes it the verdict is
    /// [`Coordinate(lease)`](crate::AccessFault::Coordinate), naming one such grant, never a
    /// refusal; when only a grant of the context's own transaction excludes it — its family's,
    /// `AuthorityContext::family` — the verdict is [`Ownership`](crate::AccessFault::Ownership),
    /// what its own authority gives under the exclusion, never `AccessSuspended` (§20.13; ADR-020
    /// I.1). While no transaction-local grant lives a refusal pays one load for it.
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): the verdict comes with the authority
    /// that decided it, which a member's witness records at a refill and for every verdict the
    /// barrier never caches. An admission: region 0's `None`, the context's ownership or own lease
    /// or fresh storage `Own`, a lease an operation's pid block holds the parent's, a shared
    /// region's openness `External`. A refusal: missing authority `Own` (an escrowed or discarded
    /// unit's region `External`), an ordinary grant's suspension and another transaction's
    /// exclusion `External`, a family grant's exclusion its position or the parent's
    /// ([`Grant::family_decider`]). This is the slow path: a cache hit computes no decider.
    pub fn verdict_at(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: impl FnOnce() -> Option<SlotProbe>,
    ) -> Decided<Result<Verdict, crate::AccessFault>> {
        let mut probe = LazyProbe::new(probe);
        match self.decide(ctx, tag, op, &mut probe, Consulted::All) {
            Ok(verdict) => Decided::new(Ok(verdict), self.admission_decider(ctx, tag, op, verdict)),
            Err(_) => self.classify_refusal(ctx, tag, op, &mut probe),
        }
    }

    /// The classification of a refused access in ADR-020 D.3's order (see
    /// [`verdict_at`](Self::verdict_at)), with its decider. Called for refusals only, so it may
    /// walk.
    fn classify_refusal<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
    ) -> Decided<Result<Verdict, crate::AccessFault>> {
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        if self.has_local_exclusions()
            && self
                .decide(ctx, tag, op, probe, Consulted::Ordinary)
                .is_ok()
        {
            // Otherwise authorized (§4.16.6): only transaction-local grants refuse it — another
            // transaction's first, the family's only when nothing else does (D.3).
            if self
                .decide(ctx, tag, op, probe, Consulted::WithoutFamily)
                .is_err()
            {
                if let Some(g) = self.local_exclusion(ctx, tag, op, probe, Locality::External) {
                    return Decided::new(Err(Coordinate(g.lease)), Decider::External);
                }
            } else if let Some(g) = self.local_exclusion(ctx, tag, op, probe, Locality::Family) {
                return Decided::new(Err(Ownership), g.family_decider());
            } else if let Some(decider) = self.fresh_family_default(ctx, SubdivisionId(tag.0)) {
                // A member's transaction-local default allocation lease, which has no grant
                // entry (ADR-018 A9.1; ADR-020 H.2, slice WS-A10.2): the family's verdict too.
                return Decided::new(Err(Ownership), decider);
            }
        }
        if self.authority_present(ctx, tag, op, probe) {
            Decided::new(Err(Suspended), Decider::External)
        } else {
            Decided::new(Err(Ownership), self.missing_authority_decider(tag))
        }
    }

    /// The decider of an access a context lacks the authority for (ADR-020 D.3): the context's
    /// own authority (`Own`), but for an escrowed or discarded unit's region, a region's state
    /// (`External`), and the runtime's own storage, which nothing changes (`None`).
    fn missing_authority_decider(&self, tag: mt_core::Tag) -> Decider {
        match self
            .subdivision(tag)
            .and_then(|s| self.region(s.region))
            .map(|r| r.domain)
        {
            Some(Domain::Escrow | Domain::Discarded) => Decider::External,
            Some(Domain::Runtime) => Decider::None,
            _ => Decider::Own,
        }
    }

    /// The decider of an admitted access (ADR-020 D.3): region 0 `None`; ownership, the
    /// context's own fresh storage and its own leases `Own`; a lease an operation's pid block
    /// holds (`Grant::span` above 1: the operation's, ADR-018 B.7) the parent's; a shared region's
    /// openness, which another execution's grant would change, `External`.
    fn admission_decider(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        verdict: Verdict,
    ) -> Decider {
        let Some(sub) = self.subdivision(tag) else {
            return Decider::Own;
        };
        let sub_id = SubdivisionId(tag.0);
        // The leases of the context that cover the subdivision in the operation's mode, by span.
        let lease_decider = || {
            let mut decider = None;
            for g in ctx.leases.iter().filter_map(|&l| self.grants.get(l)) {
                if g.holds(ctx.pid)
                    && g.region == Some(sub.region)
                    && mode_permits(g.kind, op)
                    && (self.covers_sub(&g.coverage, sub_id) || g.coverage.has_ranges())
                {
                    if g.span <= 1 {
                        return Some(Decider::Own);
                    }
                    decider = Some(Decider::Parent);
                }
            }
            decider
        };
        match verdict {
            Verdict::Owner if sub.region == self.shared_region() => Decider::None,
            Verdict::Owner | Verdict::RangeChecked(None) => Decider::Own,
            Verdict::Lease(_) | Verdict::RangeChecked(Some(_)) => {
                lease_decider().unwrap_or(Decider::Own)
            }
            Verdict::Shared { .. } => lease_decider().unwrap_or(Decider::External),
        }
    }

    /// The live transaction-local grant of `locality` for `ctx` — another transaction's
    /// ([`Locality::External`]) or the context's own transaction's ([`Locality::Family`]) — over
    /// the accessed storage that excludes the access (ADR-019 F.3; ADR-020 I.1): the grant the
    /// access coordinates with, or whose exclusion decides its `OwnershipError`. Called for
    /// refusals only, so it may walk.
    fn local_exclusion<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
        locality: Locality,
    ) -> Option<&Grant> {
        let region = self.subdivision(tag)?.region;
        let sub = SubdivisionId(tag.0);
        let probed = probe.get();
        let excluding = |g: &&Grant| {
            g.locality(ctx.pid, ctx.family) == locality
                && suspends(g, ctx.pid, op)
                && (self.covers_sub(&g.coverage, sub)
                    || probed.is_some_and(|p| range_overlaps(&g.coverage, &p)))
        };
        self.grants
            .of_region(region)
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .find(excluding)
    }

    /// The decision of [`verdict_at`](Self::verdict_at) before a refusal is classified, over the
    /// live grants `consulted` names (ADR-019 F.3).
    fn decide<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        use crate::AccessFault::Ownership;
        let Some(sub) = self.subdivision(tag) else {
            return Err(Ownership);
        };
        if sub.range_grants == 0 {
            return self.subtree_verdict(ctx, tag, op, consulted);
        }
        let Some(probe) = probe.get() else {
            return Err(Ownership);
        };
        let domain = self.region(sub.region).map(|r| r.domain);
        // A shared region's object stays a shared access, decided per access and never cached
        // while a range grant lives over its subdivision (ADR-019 J.3, J.6).
        let shared = self.is_shared_region(sub.region);
        // A range lease of the context containing every slot touched.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if !g.holds(ctx.pid)
                || g.region != Some(sub.region)
                || !mode_permits(g.kind, op)
                || !range_contains(&g.coverage, &probe)
            {
                continue;
            }
            let lent_on = self.grants.ranges_of(probe.hash).iter().any(|&l| {
                self.grants.get(l).is_some_and(|h| {
                    h.parent == Some(lease)
                        && range_overlaps(&h.coverage, &probe)
                        && consulted.suspends(h, ctx, op)
                })
            });
            if !lent_on && let Some(domain) = domain {
                return Ok(if shared {
                    Verdict::Shared { cached: false }
                } else {
                    Verdict::RangeChecked(Some(domain))
                });
            }
        }
        // The subdivision's verdict, unless a range over a slot touched suspends the context.
        let verdict = self.subtree_verdict(ctx, tag, op, consulted)?;
        let suspended = self.grants.ranges_of(probe.hash).iter().any(|&l| {
            self.grants.get(l).is_some_and(|g| {
                range_overlaps(&g.coverage, &probe) && consulted.suspends(g, ctx, op)
            })
        });
        if suspended {
            return Err(Ownership);
        }
        Ok(match verdict {
            Verdict::Shared { .. } => Verdict::Shared { cached: false },
            _ => Verdict::RangeChecked(verdict.lease_domain()),
        })
    }

    /// The verdict by subdivision alone (steps 1 and 3 of B.4), ranges aside, over the live
    /// grants `consulted` names (ADR-019 F.3).
    fn subtree_verdict(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        use crate::AccessFault::Ownership;
        let Some(sub) = self.subdivision(tag) else {
            return Err(Ownership);
        };
        // A retired tag belongs to no region (ADR-017 H, ADR-018 G.3).
        let region_id = sub.region;
        let Some(region) = self.region(region_id) else {
            return Err(Ownership);
        };
        let sub_id = SubdivisionId(tag.0);
        match region.domain {
            // Region 0, which the barrier dispatches by its constant tag before any table.
            Domain::Shared if region_id == self.shared_region() => return Ok(Verdict::Owner),
            // A shared region of ordinary objects (ADR-019 J.3, J.6).
            Domain::Shared => {
                return self.shared_region_verdict(ctx, region_id, sub_id, op, consulted);
            }
            // An alias into an escrowed or discarded unit fails before touching contents
            // (§4.19, §4.20.1; F-34.3-033; ADR-011 E.3).
            Domain::Escrow | Domain::Discarded | Domain::Runtime => return Err(Ownership),
            Domain::Process(_) | Domain::Actor(_) => {}
        }
        // Fresh storage (B.4 step 2; WS-A8): a live allocation lease's holder alone — its
        // transaction-local holders passed over as `consulted` says (ADR-020 H.2, I.1).
        if let Some(verdict) = self.fresh_verdict(ctx, sub_id, region.domain, consulted) {
            return verdict;
        }
        let grants: &[LeaseIdx] = if self.grants.is_empty() {
            &[]
        } else {
            self.grants.of_region(region_id)
        };
        // Ownership (§4.2; turn authority §14.1, ADR-017 A.3), suspended by a covering grant.
        if Principal::of(ctx).holds(region.domain) {
            let suspended = grants.iter().any(|&l| {
                self.grants.get(l).is_some_and(|g| {
                    self.covers_sub(&g.coverage, sub_id) && consulted.suspends(g, ctx, op)
                })
            });
            return if suspended {
                Err(Ownership)
            } else {
                Ok(Verdict::Owner)
            };
        }
        // A lease of the context (§4.15.4–4.15.5), unless one of its sub-leases suspends it here.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if g.region != Some(region_id)
                || !g.holds(ctx.pid)
                || !mode_permits(g.kind, op)
                || !self.covers_sub(&g.coverage, sub_id)
            {
                continue;
            }
            let lent_on = grants.iter().any(|&l| {
                self.grants.get(l).is_some_and(|h| {
                    h.parent == Some(lease)
                        && self.covers_sub(&h.coverage, sub_id)
                        && consulted.suspends(h, ctx, op)
                })
            });
            if !lent_on {
                return Ok(Verdict::Lease(region.domain));
            }
        }
        Err(Ownership)
    }

    /// The verdict by subdivision over an object of the shared region of ordinary objects
    /// `region` (§4.14.5 "Access", §4.15.4–4.15.6; ADR-019 J.3, J.6), ranges aside, over the live
    /// grants `consulted` names. The region is open: every execution may read and write its
    /// objects' slots unless an accepted borrow suspends the access. So:
    ///
    /// - no live grant covers the subdivision: [`Verdict::Shared`] with `cached` — the barrier
    ///   keeps it in `cache_sh`, which every grant's or registration's acceptance over a shared
    ///   region flushes inside its quiescence round (J.6);
    /// - a grant covers it: the access is decided per access and never cached — admitted for the
    ///   holder of a covering lease of the context whose mode permits it (an exclusive borrower,
    ///   or a read-only one reading) unless a sub-lease it delegated suspends it there, and for
    ///   everyone else unless a covering grant suspends the operation (an exclusive grant held by
    ///   another, any read-only grant before a write); a refusal is `OwnershipError` here, which
    ///   [`verdict_at`](Self::verdict_at) classifies `AccessSuspended`, since the region's
    ///   openness is authority every context has ([`authority_present`](Self::authority_present)),
    ///   or `Coordinate` when only another attempt's transaction-local grant refuses it (F.3).
    fn shared_region_verdict(
        &self,
        ctx: &AuthorityContext,
        region: RegionId,
        sub: SubdivisionId,
        op: Access,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        let grants: &[LeaseIdx] = if self.grants.is_empty() {
            &[]
        } else {
            self.grants.of_region(region)
        };
        let covering = || {
            grants
                .iter()
                .filter_map(|&l| self.grants.get(l))
                .filter(move |g| self.covers_sub(&g.coverage, sub))
        };
        if covering().next().is_none() {
            return Ok(Verdict::Shared { cached: true });
        }
        // A lease of the context (§4.15.4–4.15.5), unless one of its sub-leases suspends it here.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if g.region != Some(region)
                || !g.holds(ctx.pid)
                || !mode_permits(g.kind, op)
                || !self.covers_sub(&g.coverage, sub)
            {
                continue;
            }
            let lent_on =
                covering().any(|h| h.parent == Some(lease) && consulted.suspends(h, ctx, op));
            if !lent_on {
                return Ok(Verdict::Shared { cached: false });
            }
        }
        // The region's openness, suspended by a covering grant (§4.15.6).
        if covering().any(|g| consulted.suspends(g, ctx, op)) {
            return Err(crate::AccessFault::Ownership);
        }
        Ok(Verdict::Shared { cached: false })
    }

    /// ADR-019 I.1's rule for a refused access (§4.11.4, §4.15.6): whether `ctx` has the
    /// authority `op` needs on objects tagged `tag` — the slots `probe` names when the
    /// subdivision has live range grants — once the live grants that exclude it are removed:
    /// ownership of a process or actor region (or the active turn of its actor, ADR-017 A.3);
    /// a lease of its context whose mode permits `op` and which covers the subdivision, or every
    /// slot touched; or a live fresh-storage holder at the subdivision or above it that the
    /// context is ([`holds_fresh_in_chain`](Self::holds_fresh_in_chain)), the others' leases
    /// having ended and consolidated (ADR-018 C.4). No suspension is consulted: an exclusive
    /// grant to another holder, a sub-lease delegated from the context's own lease, a read-only
    /// grant before a write and another holder's fresh storage are what the rule removes, while
    /// the leases the context holds stay. Unknown and retired tags, and escrowed, discarded and
    /// runtime regions, have no such authority. Called for refusals only, so it may walk.
    ///
    /// The rule removes ordinary grants; a transaction-local grant's exclusion is §4.16.6's
    /// coordination or the family's `OwnershipError`, which [`verdict_at`](Self::verdict_at) tells
    /// apart before it asks this (ADR-019 F.3, WS-A9.3; ADR-020 I.1, D.3, WS-A10.1): a refusal
    /// reaches this walk only when something besides transaction-local grants refuses it — an
    /// independent reason, decided first —, so the walk need not tell the classes apart.
    fn authority_present<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
    ) -> bool {
        let Some(sub) = self.subdivision(tag) else {
            return false;
        };
        let region_id = sub.region;
        let Some(region) = self.region(region_id) else {
            return false;
        };
        // A shared region of ordinary objects is open to every execution (§4.14.5 "Access";
        // ADR-019 J.3): only a live grant can refuse an access to it, so every refusal there is
        // a suspension (`AccessSuspended`, F-34.3-226) — the borrower's own write under its
        // read-only lease included, which the region's openness would otherwise admit.
        if self.is_shared_region(region_id) {
            return true;
        }
        if !matches!(region.domain, Domain::Process(_) | Domain::Actor(_)) {
            return false;
        }
        let sub_id = SubdivisionId(tag.0);
        let permitting = || {
            ctx.leases
                .iter()
                .filter_map(|&l| self.grants.get(l))
                .filter(|g| {
                    g.holds(ctx.pid) && g.region == Some(region_id) && mode_permits(g.kind, op)
                })
        };
        if sub.range_grants > 0
            && let Some(p) = probe.get()
            && permitting().any(|g| range_contains(&g.coverage, &p))
        {
            return true;
        }
        self.holds_fresh_in_chain(ctx, sub_id)
            || Principal::of(ctx).holds(region.domain)
            || permitting().any(|g| self.covers_sub(&g.coverage, sub_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::FootprintKind;
    use mt_core::{ActorId, Tag};

    struct World {
        t: AuthorityTables,
        region: RegionId,
        root: SubdivisionId,
        whole: FootprintId,
        a: (SubdivisionId, FootprintId),
        a1: (SubdivisionId, FootprintId),
        b: (SubdivisionId, FootprintId),
        owner: AuthorityContext,
    }

    /// A region of process 1 with subregions `a` (and `a1` inside it) and `b`, and a footprint
    /// of the whole region.
    fn world() -> World {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(region).0);
        let a = t.register_subregion(1, root).unwrap();
        let a1 = t.register_subregion(1, a.0).unwrap();
        let b = t.register_subregion(1, root).unwrap();
        let whole = t.whole_region_footprint(1, region).unwrap();
        let owner = AuthorityContext::new(1, region, root);
        World {
            t,
            region,
            root,
            whole,
            a,
            a1,
            b,
            owner,
        }
    }

    fn request(
        w: &World,
        kind: LeaseKind,
        (sub, footprint): (SubdivisionId, FootprintId),
        holder: u64,
    ) -> GrantRequest {
        GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(w.region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(holder),
            parent: None,
            manager: false,
        }
    }

    fn lease(slot: u32) -> LeaseIdx {
        LeaseIdx::new(slot, 0)
    }

    fn holder(pid: u64, w: &World, leases: &[LeaseIdx]) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, w.region, w.root);
        ctx.leases = leases.to_vec();
        ctx
    }

    impl World {
        /// Installs `requests` under leases `first..`, the acceptance under the allocation
        /// guard (B.3: allocation-free on the reserved capacity).
        fn install(
            &mut self,
            issuer: &AuthorityContext,
            mut requests: Vec<GrantRequest>,
            first: u32,
        ) -> Result<Vec<LeaseIdx>, GrantRefusal> {
            let leases: Vec<LeaseIdx> = (0..requests.len() as u32)
                .map(|i| lease(first + i))
                .collect();
            self.t.reserve_grants(&requests);
            let _zone = mt_core::NoAllocZone::enter();
            self.t.install_grants(issuer, &mut requests, &leases)?;
            Ok(leases)
        }
    }

    #[test]
    fn an_exclusive_subtree_grant_suspends_the_owner_and_admits_the_holder() {
        // §4.15.4, B.4 step 3: the owner's retained aliases fault while the holder works — their
        // authority suspended (ADR-019 I.1: AccessSuspended), while a context without the lease
        // has none (OwnershipError); the owner's other subdivisions are untouched; the return
        // restores the owner.
        let mut w = world();
        let owner = w.owner.clone();
        let r = request(&w, LeaseKind::Exclusive, w.a, 7);
        let leases = w.install(&owner, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&w.owner, w.a.0.tag(), op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.verdict(&w.owner, w.a1.0.tag(), op),
                Err(crate::AccessFault::Suspended),
                "a descendant subregion is covered"
            );
            assert_eq!(w.t.verdict(&w.owner, w.b.0.tag(), op), Ok(Verdict::Owner));
            assert_eq!(w.t.verdict(&w.owner, w.root.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&child, w.a.0.tag(), op),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            assert_eq!(
                w.t.verdict(&child, w.b.0.tag(), op),
                Err(crate::AccessFault::Ownership),
                "outside the footprint"
            );
            let stranger = holder(8, &w, &leases);
            assert_eq!(
                w.t.verdict(&stranger, w.a.0.tag(), op),
                Err(crate::AccessFault::Ownership),
                "a lease index in another process's context grants nothing"
            );
        }
        assert!(w.t.region_has_grants(w.region));
        assert!(w.t.footprint_is_lent(w.a.1));
        assert!(!w.t.footprint_is_lent(w.b.1));
        let removed = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(leases[0]).unwrap()
        };
        assert_eq!((removed.holder, removed.footprint), (Pid(7), w.a.1));
        assert_eq!(
            w.t.verdict(&w.owner, w.a.0.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&child, w.a.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership)
        );
        assert!(!w.t.region_has_grants(w.region));
        assert_eq!(w.t.remove_grant(leases[0]), None, "once");
    }

    #[test]
    fn a_read_only_grant_stops_every_writer_and_admits_every_reader() {
        // §4.15.5: no alias writes while a read-only lease lives — not the owner's, whose write
        // is suspended (ADR-019 I.1), not the borrower's, which a read-only lease never
        // authorized (OwnershipError, §4.15.6: its permitted mode); reads proceed; compatible
        // read-only grants coexist.
        let mut w = world();
        let owner = w.owner.clone();
        let leases = w
            .install(
                &owner,
                vec![
                    request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7),
                    request(&w, LeaseKind::ReadOnly, w.a, 8),
                ],
                0,
            )
            .unwrap();
        let first = holder(7, &w, &leases[..1]);
        let second = holder(8, &w, &leases[1..]);
        for tag in [w.root.tag(), w.a.0.tag(), w.b.0.tag()] {
            assert_eq!(w.t.verdict(&w.owner, tag, Access::Read), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&w.owner, tag, Access::Write),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.verdict(&first, tag, Access::Read),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            assert_eq!(
                w.t.verdict(&first, tag, Access::Write),
                Err(crate::AccessFault::Ownership)
            );
        }
        assert_eq!(
            w.t.verdict(&second, w.a1.0.tag(), Access::Read),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&second, w.b.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership)
        );
        // A further exclusive grant over any overlapping part conflicts; a disjoint read-only
        // one is fine.
        let refusal = w
            .install(&owner, vec![request(&w, LeaseKind::Exclusive, w.b, 9)], 5)
            .unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request),
            (ErrorCategory::BorrowConflict, 0)
        );
        assert!(
            w.install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 5)
                .is_ok()
        );
    }

    #[test]
    fn a_refusal_is_suspended_exactly_when_the_authority_is_present() {
        // ADR-019 I.1, §4.11.4, §4.15.6 (F-34.3-215's distinction): AccessSuspended for authority
        // present but suspended by a live grant — the owner's, the actor's turn's, a holder's over
        // a part it lent on —, OwnershipError for authority missing — a stranger's, a holder's
        // write under its own read-only lease (its permitted mode), an unknown or escrowed
        // region's —; an admitted access is untouched.
        let mut w = world();
        let owner = w.owner.clone();
        let mut lent = request(&w, LeaseKind::Exclusive, w.a, 7);
        lent.delegation = Delegation::Partition;
        let leases = w
            .install(
                &owner,
                vec![lent, request(&w, LeaseKind::ReadOnly, w.b, 8)],
                0,
            )
            .unwrap();
        let lender = holder(7, &w, &leases[..1]);
        let sub = w
            .install(&lender, vec![request(&w, LeaseKind::Exclusive, w.a1, 9)], 2)
            .unwrap();
        let reader = holder(8, &w, &leases[1..]);
        let stranger = holder(5, &w, &[]);
        use crate::AccessFault::{Ownership, Suspended};
        let cases = [
            (&owner, w.a.0, Access::Read, Err(Suspended)),
            (&owner, w.b.0, Access::Write, Err(Suspended)),
            (&owner, w.b.0, Access::Read, Ok(Verdict::Owner)),
            (&lender, w.a1.0, Access::Write, Err(Suspended)),
            (&lender, w.b.0, Access::Write, Err(Ownership)),
            (&reader, w.b.0, Access::Write, Err(Ownership)),
            (
                &reader,
                w.b.0,
                Access::Read,
                Ok(Verdict::Lease(Domain::Process(1))),
            ),
            (&stranger, w.a.0, Access::Read, Err(Ownership)),
            (&stranger, w.root, Access::Read, Err(Ownership)),
        ];
        for (ctx, at, op, expected) in cases {
            assert_eq!(
                w.t.verdict(ctx, at.tag(), op),
                expected,
                "pid {} {op:?} {at:?}",
                ctx.pid
            );
        }
        assert_eq!(
            w.t.verdict(&holder(9, &w, &sub), w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&owner, Tag(0x7FFF_FFFF), Access::Read),
            Err(Ownership),
            "an unknown tag"
        );
        let escrowed = w.t.create_region(Domain::Escrow);
        assert_eq!(
            w.t.verdict(&owner, w.t.root_tag(escrowed), Access::Read),
            Err(Ownership),
            "an escrowed unit"
        );
        // A turn over its actor's region: suspended, not missing, while a grant covers it.
        let actor = ActorId::new(4, 0);
        let home = w.t.create_region(Domain::Actor(actor));
        let root = SubdivisionId(w.t.root_tag(home).0);
        let turn = AuthorityContext::for_turn(6, home, root, actor);
        let part =
            w.t.register_subregion(
                Principal {
                    pid: 6,
                    actor: Some(actor),
                },
                root,
            )
            .unwrap();
        let mut turns = request(&w, LeaseKind::Exclusive, part, 10);
        turns.region = Some(home);
        w.install(&turn, vec![turns], 3).unwrap();
        assert_eq!(
            w.t.verdict(&turn, part.0.tag(), Access::Read),
            Err(Suspended)
        );
        assert_eq!(
            w.t.verdict(
                &AuthorityContext::new(6, home, root),
                part.0.tag(),
                Access::Read
            ),
            Err(Ownership),
            "the turn's pid outside the turn"
        );
    }

    #[test]
    fn the_suspending_grants_are_what_shared_access_refuses_for() {
        // ADR-019 I.2, I.4: for every context and operation the suspending grants are empty
        // exactly when shared_access admits the access; the at-once rule finds a suspending grant
        // held by the waiter or a structured ancestor; a queued access depends on the holders of
        // what suspends it, and once nothing does on the head it waits behind.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let footprint = w.t.shared_storage_footprint(0x55);
        let cells = |kind, holder, manager| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::SharedCells { storage },
            holder: Pid(holder),
            parent: None,
            manager,
        };
        let manager = w.owner.clone();
        let exclusive = w
            .install(&manager, vec![cells(LeaseKind::Exclusive, 7, true)], 0)
            .unwrap()[0];
        let holder7 = holder(7, &w, &[exclusive]);
        let sub = w
            .install(&holder7, vec![cells(LeaseKind::ReadOnly, 8, false)], 1)
            .unwrap()[0];
        let holder8 = holder(8, &w, &[sub]);
        let stranger = holder(9, &w, &[]);
        for ctx in [&manager, &holder7, &holder8, &stranger] {
            for op in [Access::Read, Access::Write] {
                assert_eq!(
                    w.t.suspending_grants(ctx, storage, op).is_empty(),
                    w.t.shared_access(ctx, storage, op).is_ok(),
                    "pid {} {op:?}",
                    ctx.pid
                );
            }
        }
        let leases = |w: &World, ctx: &AuthorityContext, op| {
            w.t.suspending_grants(ctx, storage, op)
                .iter()
                .map(|g| g.lease)
                .collect::<Vec<_>>()
        };
        assert_eq!(leases(&w, &stranger, Access::Read), vec![exclusive]);
        assert_eq!(leases(&w, &stranger, Access::Write), vec![exclusive, sub]);
        assert_eq!(
            leases(&w, &holder7, Access::Write),
            vec![sub],
            "the read-only sub-lease it lent suspends the holder's writes"
        );
        // The at-once rule (F-34.3-217): a grant of the waiter or of a structured ancestor.
        assert!(w.t.suspended_by_ancestry(&holder8, storage, Access::Write, &[Pid(8), Pid(7)]));
        assert!(
            w.t.suspended_by_ancestry(&stranger, storage, Access::Read, &[Pid(9), Pid(7)]),
            "a fork of the exclusive grant's holder"
        );
        assert!(!w.t.suspended_by_ancestry(&stranger, storage, Access::Read, &[Pid(9), Pid(1)]));
        // The diagnostics' dependency of a queued access (I.4).
        let (queue, _) = w.t.enqueue_access(storage, Pid(9), Access::Read, false);
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        let (same, _) = w.t.enqueue_access(storage, Pid(10), Access::Write, false);
        assert_eq!(same, queue);
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Holders(vec![Pid(7), Pid(8)])
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(11)),
            AccessDependency::Unknown,
            "not queued"
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(sub);
            w.t.remove_grant(exclusive);
            assert_eq!(
                w.t.access_queue_head(storage),
                Some(Pid(9)),
                "what a return wakes, read without allocating"
            );
        }
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Behind(Pid(9))
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Unknown,
            "the head proceeds"
        );
    }

    /// One ordinary grant of `kind` over every cell of `storage` held by `holder`.
    fn cells_request(
        w: &mut World,
        storage: Oop,
        kind: LeaseKind,
        holder: u64,
    ) -> Vec<GrantRequest> {
        let footprint = w.t.shared_storage_footprint(0x77);
        vec![GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::SharedCells { storage },
            holder: Pid(holder),
            parent: None,
            manager: true,
        }]
    }

    #[test]
    fn a_retry_waiter_depends_on_the_suspending_holders_and_never_on_the_head() {
        // ADR-019 I.3, I.4 (WS-A9.2b): a transaction waiting at its retry point is registered in
        // the storage's queue beside the FIFO, with no ticket — the FIFO's head and order are
        // its tickets' alone —, once however often it registers; its wait-chain edge goes to the
        // holders of the grants that suspend its operation (a read-only grant suspends a write
        // and no read), and never to the FIFO's head; a return takes the retry waiters whole,
        // allocation-free, while the FIFO keeps its tickets and the queue lives on for them.
        let mut w = world();
        let storage = Oop::small_integer(600).unwrap();
        let manager = w.owner.clone();
        let requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 7);
        let read_only = w.install(&manager, requests, 0).unwrap()[0];
        let (queue, ticket) = w.t.enqueue_access(storage, Pid(9), Access::Write, false);
        assert_eq!(
            w.t.register_retry_wait(storage, Pid(12), Access::Write),
            queue,
            "the storage's queue"
        );
        assert_eq!(
            w.t.register_retry_wait(storage, Pid(12), Access::Write),
            queue
        );
        w.t.register_retry_wait(storage, Pid(13), Access::Read);
        let (_, behind) = w.t.enqueue_access(storage, Pid(10), Access::Write, false);
        let queues = w.t.access_queues();
        assert!(
            queues.is_head(queue, ticket),
            "no ticket goes before the FIFO's head"
        );
        assert_eq!(
            queues
                .tickets(queue)
                .iter()
                .map(|t| t.pid)
                .collect::<Vec<_>>(),
            [Pid(9), Pid(10)],
            "the tickets are the FIFO's waiters' alone"
        );
        assert_eq!(
            queues.retry_waiters(queue),
            [(Pid(13), Access::Read), (Pid(12), Access::Write)],
            "each registered once"
        );
        assert_eq!((queues.waiting(), queues.retrying()), (2, 2));
        assert_eq!(
            queues.retry_op(queue, Pid(9)),
            None,
            "a ticket is no retry wait"
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(12)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(13)),
            AccessDependency::Unknown,
            "a read-only grant suspends no read: the read is about to proceed"
        );
        // A return: the grant goes and the retry waiters are taken, under one write lock and
        // without allocating; the FIFO's head is what the return wakes beside them.
        let taken = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(read_only);
            let head = w.t.access_queue_head(storage);
            let taken = w.t.take_retry_waiters(storage);
            assert_eq!(head, Some(Pid(9)));
            taken
        };
        assert_eq!(
            taken.entries(),
            [(Pid(13), Access::Read), (Pid(12), Access::Write)]
        );
        let queues = w.t.access_queues();
        assert_eq!((queues.waiting(), queues.retrying()), (2, 0));
        assert_eq!(queues.queue_count(), 1, "the FIFO's tickets keep the queue");
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Behind(Pid(9))
        );
        // A retry waiter that registers again behind a ticket waits for no turn: once nothing
        // suspends it, it proceeds, whoever heads the FIFO.
        w.t.register_retry_wait(storage, Pid(12), Access::Write);
        assert_eq!(
            w.t.access_dependency(queue, Pid(12)),
            AccessDependency::Unknown
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert!(w.t.leave_retry_wait(storage, Pid(12)));
            assert!(!w.t.leave_retry_wait(storage, Pid(12)), "once");
            assert_eq!(w.t.leave_access_queue(queue, ticket).next, Some(Pid(10)));
            assert_eq!(w.t.leave_access_queue(queue, behind).next, None);
        }
        assert_eq!(w.t.access_queues().queue_count(), 0, "freed when idle");
    }

    #[test]
    fn a_return_never_misses_a_retry_wait_registered_under_the_lock() {
        // ADR-019 I.3 (WS-A9.2b), "it checks the grants and registers … under the lock a return
        // takes to wake them, so no wake is lost": over many rounds, waiters on their own
        // threads check the storage's grants and register under the tables' write lock while a
        // returner removes the grant and takes the storage's retry waiters under it. Every waiter
        // that registered is in the returner's take — it is woken — and every other one found
        // the grant gone, so it waits for nothing; no registration is left behind. The take, as
        // a return makes it, allocates nothing (the guard of `mt_heap::guard` is armed in debug
        // builds).
        use std::sync::{Arc, Barrier};
        const WAITERS: u64 = 3;
        for round in 0..500 {
            let mut w = world();
            let storage = Oop::small_integer(601).unwrap();
            let manager = w.owner.clone();
            let requests = cells_request(&mut w, storage, LeaseKind::Exclusive, 7);
            let exclusive = w.install(&manager, requests, 0).unwrap()[0];
            let tables = Arc::new(crate::SharedTables::from_tables(w.t));
            let start = Arc::new(Barrier::new(WAITERS as usize + 1));
            let waiters: Vec<_> = (0..WAITERS)
                .map(|k| {
                    let (tables, start) = (Arc::clone(&tables), Arc::clone(&start));
                    std::thread::spawn(move || {
                        let pid = Pid(20 + k);
                        let ctx = AuthorityContext::unbound(pid.0);
                        start.wait();
                        let mut t = tables.write();
                        let suspended = t.shared_access(&ctx, storage, Access::Read).is_err();
                        if suspended {
                            t.register_retry_wait(storage, pid, Access::Read);
                        }
                        (pid, suspended)
                    })
                })
                .collect();
            start.wait();
            let taken = {
                let mut t = tables.write();
                let _zone = mt_core::NoAllocZone::enter();
                t.remove_grant(exclusive);
                t.take_retry_waiters(storage)
            };
            let mut registered: Vec<Pid> = waiters
                .into_iter()
                .map(|h| h.join().unwrap())
                .filter(|&(_, suspended)| suspended)
                .map(|(pid, _)| pid)
                .collect();
            let mut woken: Vec<Pid> = taken.reads.as_slice().to_vec();
            registered.sort_by_key(|p| p.0);
            woken.sort_by_key(|p| p.0);
            assert_eq!(
                woken, registered,
                "round {round}: every registered waiter is woken"
            );
            assert!(taken.writes.is_empty());
            let t = tables.read();
            assert_eq!(
                (
                    t.access_queues().retrying(),
                    t.access_queues().queue_count()
                ),
                (0, 0),
                "round {round}: nothing is left registered"
            );
        }
    }

    #[test]
    fn a_block_grant_is_held_by_every_pid_of_its_span() {
        // ADR-018 B.7 (WS-F3.6): a read-only footprint lent to every invocation of a collection is
        // one grant held by the operation's pid block — `span` pids from its holder's — whatever
        // the width; an exclusive grant is never a block; the block leaves with the grant.
        let mut w = world();
        let owner = w.owner.clone();
        let leases = w
            .install(
                &owner,
                vec![
                    request(&w, LeaseKind::ReadOnly, w.a, 100),
                    request(&w, LeaseKind::Exclusive, w.b, 7),
                ],
                0,
            )
            .unwrap();
        assert!(w.t.set_holder_span(leases[0], 50));
        assert!(!w.t.set_holder_span(leases[1], 50), "exclusive");
        assert!(!w.t.set_holder_span(lease(9), 50), "unknown");
        for (pid, held) in [
            (99, false),
            (100, true),
            (120, true),
            (149, true),
            (150, false),
        ] {
            let invocation = holder(pid, &w, &leases[..1]);
            let verdict = w.t.verdict(&invocation, w.a.0.tag(), Access::Read);
            assert_eq!(verdict.is_ok(), held, "pid {pid}");
            assert_eq!(
                w.t.grants_held_by(pid).any(|g| g.footprint == w.a.1),
                held,
                "pid {pid}"
            );
            assert_eq!(
                w.t.verdict(&invocation, w.a.0.tag(), Access::Write),
                Err(crate::AccessFault::Ownership),
                "read-only"
            );
        }
        assert_eq!(w.t.grants_held_by(100).count(), 1, "the holder's own, once");
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(leases[0]).unwrap();
        }
        assert_eq!(w.t.grants_held_by(120).count(), 0);
        assert!(!w.t.set_holder_span(leases[0], 50), "returned");
    }

    #[test]
    fn validation_checks_authority_first_then_validity_then_overlap_and_conflicts() {
        // B.3 step 1 in §4.15.3's order; a refusal installs nothing (F-34.3-021).
        let mut w = world();
        let owner = w.owner.clone();
        let stranger = AuthorityContext::new(5, w.region, w.root);
        let mut stolen = vec![request(&w, LeaseKind::Exclusive, w.a, 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut stolen)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "a non-owner without a lease"
        );
        // An invalid footprint: OwnershipError still comes first for a stranger.
        w.t.unregister(1, w.b.1).unwrap();
        let mut invalid = vec![request(&w, LeaseKind::Exclusive, w.b, 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut invalid)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        assert_eq!(
            w.t.validate_grants(&owner, &mut invalid)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::InvalidFootprint
        );
        // Overlapping requests of one plan, one of them exclusive (§4.16.3).
        let mut overlapping = vec![
            request(&w, LeaseKind::ReadOnly, w.a1, 7),
            request(&w, LeaseKind::Exclusive, w.a, 8),
        ];
        let refusal =
            w.t.validate_grants(&owner, &mut overlapping)
                .verdict
                .unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request),
            (ErrorCategory::InvalidFootprint, 1)
        );
        let mut readers = vec![
            request(&w, LeaseKind::ReadOnly, w.a1, 7),
            request(&w, LeaseKind::ReadOnly, w.a, 8),
        ];
        assert_eq!(w.t.validate_grants(&owner, &mut readers).verdict, Ok(()));
        // A live exclusive grant conflicts with every overlapping request, an ancestor's or a
        // descendant's (§4.13.4).
        w.install(&owner, vec![request(&w, LeaseKind::Exclusive, w.a1, 7)], 0)
            .unwrap();
        for target in [w.a, w.a1, (w.root, w.whole)] {
            let mut later = vec![request(&w, LeaseKind::ReadOnly, target, 9)];
            assert_eq!(
                w.t.validate_grants(&owner, &mut later)
                    .verdict
                    .unwrap_err()
                    .category,
                ErrorCategory::BorrowConflict
            );
        }
        // Nothing was installed by the refusals: one grant lives.
        assert_eq!(w.t.grants_of_region(w.region).len(), 1);
        // A turn issues over its actor's regions (ADR-018 H).
        let mut t = AuthorityTables::new();
        let actor = ActorId::new(3, 0);
        let home = t.create_region(Domain::Actor(actor));
        let root = SubdivisionId(t.root_tag(home).0);
        let part = t
            .register_subregion(
                Principal {
                    pid: 4,
                    actor: Some(actor),
                },
                root,
            )
            .unwrap();
        let turn = AuthorityContext::for_turn(4, home, root, actor);
        let mut lent = vec![GrantRequest {
            region: Some(home),
            ..request(&w, LeaseKind::Exclusive, part, 6)
        }];
        assert_eq!(t.validate_grants(&turn, &mut lent).verdict, Ok(()));
        assert_eq!(lent[0].parent, None);
        let plain = AuthorityContext::new(4, home, root);
        assert_eq!(
            t.validate_grants(&plain, &mut lent)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "the turn's pid outside the turn"
        );
    }

    #[test]
    fn delegation_partitions_and_suspends_the_lenders_part() {
        // §4.15.2, B.8: an exclusive #partition lease lends disjoint parts on; the lender loses
        // its own access to a lent part while it is lent, keeps the rest; #none lends nothing,
        // #readOnly only read-only; a delegation cannot enlarge the footprint.
        let mut w = world();
        let owner = w.owner.clone();
        let mut top = request(&w, LeaseKind::Exclusive, w.a, 7);
        top.delegation = Delegation::Partition;
        let parent = w.install(&owner, vec![top], 0).unwrap()[0];
        let lender = holder(7, &w, &[parent]);
        let sub = request(&w, LeaseKind::Exclusive, w.a1, 8);
        let mut checked = vec![sub.clone()];
        assert_eq!(w.t.validate_grants(&lender, &mut checked).verdict, Ok(()));
        assert_eq!(
            checked[0].parent,
            Some(parent),
            "delegated from the lender's lease"
        );
        let leases = w.install(&lender, vec![sub], 1).unwrap();
        let borrower = holder(8, &w, &leases);
        assert_eq!(
            w.t.verdict(&lender, w.a1.0.tag(), Access::Read),
            Err(crate::AccessFault::Suspended),
            "the lent part is suspended for the lender: its own lease is its authority (ADR-019 I.1)"
        );
        assert_eq!(
            w.t.verdict(&lender, w.a.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1))),
            "the rest of its footprint is not"
        );
        assert_eq!(
            w.t.verdict(&borrower, w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&w.owner, w.a.0.tag(), Access::Read),
            Err(crate::AccessFault::Suspended)
        );
        assert_eq!(
            w.t.verdict(&borrower, w.b.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership),
            "outside every lease of the borrower's"
        );
        // Enlarging, or lending what another holder holds, is refused.
        let mut wider = vec![request(&w, LeaseKind::Exclusive, w.b, 9)];
        assert_eq!(
            w.t.validate_grants(&lender, &mut wider)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        let mut again = vec![request(&w, LeaseKind::ReadOnly, w.a1, 9)];
        assert_eq!(
            w.t.validate_grants(&lender, &mut again)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::BorrowConflict,
            "the part is lent exclusively already"
        );
        // #none and #readOnly.
        let mut plain = request(&w, LeaseKind::Exclusive, w.b, 10);
        plain.delegation = Delegation::None;
        let none = w.install(&owner, vec![plain], 2).unwrap()[0];
        let mut reader = request(&w, LeaseKind::ReadOnly, w.b, 11);
        assert_eq!(
            w.t.validate_grants(&holder(10, &w, &[none]), &mut [reader.clone()])
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        let mut shared = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 12);
        shared.delegation = Delegation::ReadOnly;
        let mut t2 = world();
        let o2 = t2.owner.clone();
        shared.footprint = t2.whole;
        shared.region = Some(t2.region);
        shared.coverage = Coverage::Subtree(t2.root);
        let ro = t2.install(&o2, vec![shared], 0).unwrap()[0];
        let ro_holder = holder(12, &t2, &[ro]);
        reader.region = Some(t2.region);
        reader.footprint = t2.a.1;
        reader.coverage = Coverage::Subtree(t2.a.0);
        let mut exclusive = reader.clone();
        exclusive.kind = LeaseKind::Exclusive;
        assert_eq!(
            t2.t.validate_grants(&ro_holder, &mut [reader]).verdict,
            Ok(())
        );
        assert_eq!(
            t2.t.validate_grants(&ro_holder, &mut [exclusive])
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "a read-only lease delegates read-only access only"
        );
    }

    #[test]
    fn coverages_overlap_and_contain_by_the_rules_of_4_13_4() {
        let w = world();
        let t = &w.t;
        let sub = |s: SubdivisionId| Coverage::Subtree(s);
        assert!(
            t.coverages_overlap(&sub(w.root), &sub(w.a1.0)),
            "an ancestor overlaps"
        );
        assert!(t.coverages_overlap(&sub(w.a1.0), &sub(w.a.0)));
        assert!(!t.coverages_overlap(&sub(w.a.0), &sub(w.b.0)));
        let union = Coverage::Union(vec![sub(w.a1.0), sub(w.b.0)]);
        assert!(t.coverages_overlap(&union, &sub(w.b.0)));
        assert!(!t.coverages_overlap(&union, &Coverage::Union(vec![])));
        let range = |first, len| Coverage::Range {
            target: Oop::small_integer(1).unwrap(),
            hash: 1,
            first,
            len,
            layout: 0,
            sub: w.a1.0,
        };
        assert!(t.coverages_overlap(&range(0, 2), &range(1, 3)));
        assert!(!t.coverages_overlap(&range(0, 2), &range(2, 3)));
        assert!(
            !t.coverages_overlap(&range(0, 0), &range(0, 3)),
            "an empty range"
        );
        assert!(
            t.coverages_overlap(&range(0, 1), &sub(w.a.0)),
            "a range in a subtree"
        );
        assert!(!t.coverages_overlap(&range(0, 1), &sub(w.b.0)));
        assert!(t.coverage_contains(&sub(w.a.0), &sub(w.a1.0)));
        assert!(!t.coverage_contains(&sub(w.a1.0), &sub(w.a.0)));
        assert!(t.coverage_contains(&sub(w.root), &union));
        assert!(!t.coverage_contains(&sub(w.a.0), &union));
        assert!(t.coverage_contains(&range(0, 4), &range(1, 2)));
        assert!(!t.coverage_contains(&range(1, 2), &range(0, 4)));
        let storage = Coverage::SharedCells {
            storage: Oop::small_integer(9).unwrap(),
        };
        assert!(t.coverages_overlap(&storage, &storage.clone()));
        assert!(!t.coverages_overlap(&storage, &sub(w.root)));
        assert!(matches!(
            t.footprint(w.whole).unwrap().kind,
            FootprintKind::WholeRegion(_)
        ));
        assert!(!union.has_ranges() && range(0, 1).has_ranges());
        assert_eq!(Tag(w.root.0), w.root.tag());
    }

    #[test]
    fn grants_hold_their_oops_as_roots() {
        let mut t = AuthorityTables::new();
        let target = Oop::small_integer(41).unwrap();
        let lease = lease(3);
        t.grants.by_lease.insert(
            lease,
            Grant {
                lease,
                kind: LeaseKind::Exclusive,
                class: GrantClass::Ordinary,
                holder: Pid(2),
                span: 1,
                delegation: Delegation::None,
                coverage: Coverage::Union(vec![
                    Coverage::Range {
                        target,
                        hash: 0,
                        first: 0,
                        len: 1,
                        layout: 0,
                        sub: SubdivisionId(2),
                    },
                    Coverage::SharedCells { storage: target },
                ]),
                parent: None,
                region: None,
                footprint: FootprintId(0),
                saved_version: 0,
                held_for: None,
            },
        );
        let mut seen = 0;
        mt_heap::Roots::trace(&mut t, &mut |oop| {
            if *oop == target {
                seen += 1;
            }
        });
        assert_eq!(seen, 2);
        assert!(!t.grants.is_empty());
    }

    /// A range of `target` (identity hash `hash`) in subdivision `sub`, as a request of `w`.
    fn range_request(
        w: &World,
        kind: LeaseKind,
        footprint: FootprintId,
        (target, hash, first, len): (Oop, u32, u32, u32),
        sub: SubdivisionId,
        holder: u64,
    ) -> GrantRequest {
        GrantRequest {
            coverage: Coverage::Range {
                target,
                hash,
                first,
                len,
                layout: 0,
                sub,
            },
            ..request(w, kind, (sub, footprint), holder)
        }
    }

    fn probe(target: Oop, hash: u32, first: u32, len: u32) -> SlotProbe {
        SlotProbe {
            target,
            hash,
            first,
            len,
            named: false,
        }
    }

    #[test]
    fn range_grants_are_decided_per_object_and_slot_and_never_by_tag() {
        // ADR-018 B.4 step 4, §4.13.4: an exclusive range lent to a holder suspends the owner
        // over those slots only; the holder reaches those slots only; a bulk access is admitted
        // only when the whole interval is; another object of the same identity hash is not
        // covered (identity confirmed, B.2); the return puts the subdivision back on the
        // cached path.
        let mut w = world();
        let owner = w.owner.clone();
        let (array, twin) = (
            Oop::small_integer(77).unwrap(),
            Oop::small_integer(78).unwrap(),
        );
        let hash = 0xAB;
        let lent = w.t.register_range(1, w.region, hash, 10, 2, 3).unwrap();
        let rest = w.t.register_range(1, w.region, hash, 10, 6, 2).unwrap();
        let r = range_request(
            &w,
            LeaseKind::Exclusive,
            lent,
            (array, hash, 2, 3),
            w.root,
            7,
        );
        let leases = w.install(&owner, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        let tag = w.root.tag();
        assert_eq!(w.t.subdivision(tag).unwrap().range_grants, 1);
        let at = |t: &AuthorityTables, ctx: &AuthorityContext, p: SlotProbe, op| {
            t.verdict_at(ctx, tag, op, || Some(p)).verdict
        };
        assert_eq!(
            w.t.verdict(&w.owner, tag, Access::Read),
            Err(crate::AccessFault::Suspended),
            "never decided by tag alone: refused, the owner's authority suspended (ADR-019 I.1)"
        );
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 0, 2), op),
                Ok(Verdict::RangeChecked(None)),
                "the owner outside the range"
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 3, 1), op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 0, 10), op),
                Err(crate::AccessFault::Suspended),
                "a bulk access over the lent slots"
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(twin, hash, 3, 1), op),
                Ok(Verdict::RangeChecked(None)),
                "another object of the same identity hash"
            );
            let named = SlotProbe {
                named: true,
                ..probe(array, hash, 0, 0)
            };
            assert_eq!(
                at(&w.t, &w.owner, named, op),
                Ok(Verdict::RangeChecked(None))
            );
            assert_eq!(
                at(&w.t, &child, probe(array, hash, 2, 3), op),
                Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
            );
            assert_eq!(
                at(&w.t, &child, probe(array, hash, 1, 2), op),
                Err(crate::AccessFault::Ownership),
                "partly outside the holder's range"
            );
            assert_eq!(
                at(&w.t, &child, named, op),
                Err(crate::AccessFault::Ownership)
            );
        }
        assert!(w.t.storage_is_lent(tag, array, hash));
        assert!(!w.t.storage_is_lent(tag, twin, hash));
        assert!(w.t.context_leases_cover(&child, tag, array, hash));
        assert!(!w.t.context_leases_cover(&w.owner, tag, array, hash));
        assert!(w.t.footprint_is_lent(lent) && !w.t.footprint_is_lent(rest));
        // Overlapping requests conflict; the disjoint range and the twin's slots do not.
        let refused = |w: &World, r: GrantRequest| {
            w.t.validate_grants(&w.owner, &mut [r])
                .verdict
                .map_err(|e| e.category)
        };
        let again = range_request(
            &w,
            LeaseKind::ReadOnly,
            lent,
            (array, hash, 2, 3),
            w.root,
            8,
        );
        assert_eq!(refused(&w, again), Err(ErrorCategory::BorrowConflict));
        let whole = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 8);
        assert_eq!(
            refused(&w, whole),
            Err(ErrorCategory::BorrowConflict),
            "the whole region contains the range"
        );
        let other = range_request(
            &w,
            LeaseKind::Exclusive,
            rest,
            (array, hash, 6, 2),
            w.root,
            8,
        );
        assert_eq!(refused(&w, other), Ok(()));
        let mut plan = vec![
            range_request(
                &w,
                LeaseKind::Exclusive,
                rest,
                (array, hash, 6, 2),
                w.root,
                8,
            ),
            range_request(
                &w,
                LeaseKind::Exclusive,
                rest,
                (array, hash, 7, 1),
                w.root,
                9,
            ),
        ];
        assert_eq!(
            w.t.validate_grants(&w.owner, &mut plan)
                .verdict
                .map_err(|e| (e.category, e.request)),
            Err((ErrorCategory::InvalidFootprint, 1))
        );
        // The return restores the cached path.
        let _zone = mt_core::NoAllocZone::enter();
        assert!(w.t.remove_grant(leases[0]).is_some());
        drop(_zone);
        assert_eq!(w.t.subdivision(tag).unwrap().range_grants, 0);
        assert_eq!(
            w.t.verdict(&w.owner, tag, Access::Write),
            Ok(Verdict::Owner)
        );
        assert!(!w.t.storage_is_lent(tag, array, hash));
    }

    #[test]
    fn a_range_lent_on_from_a_subtree_lease_suspends_its_lender_there_only() {
        // B.8 with ranges: the holder of a #partition subtree lease lends a range of an object
        // in it; the lender keeps the rest of the object and of its subtree.
        let mut w = world();
        let owner = w.owner.clone();
        let mut top = request(&w, LeaseKind::Exclusive, w.a, 7);
        top.delegation = Delegation::Partition;
        let parent = w.install(&owner, vec![top], 0).unwrap()[0];
        let lender = holder(7, &w, &[parent]);
        let (array, hash) = (Oop::small_integer(90).unwrap(), 0xCD);
        let range = w.t.register_range(1, w.region, hash, 4, 1, 2).unwrap();
        let sub = range_request(
            &w,
            LeaseKind::Exclusive,
            range,
            (array, hash, 1, 2),
            w.a.0,
            8,
        );
        let leases = w.install(&lender, vec![sub], 1).unwrap();
        let borrower = holder(8, &w, &leases);
        let tag = w.a.0.tag();
        let at = |ctx: &AuthorityContext, p: SlotProbe| {
            w.t.verdict_at(ctx, tag, Access::Write, || Some(p)).verdict
        };
        assert_eq!(
            at(&lender, probe(array, hash, 1, 1)),
            Err(crate::AccessFault::Suspended),
            "the lent slots: the lender's alias into a part it lent on (ADR-019 I.1)"
        );
        assert_eq!(
            at(&lender, probe(array, hash, 3, 1)),
            Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
        );
        assert_eq!(
            at(&borrower, probe(array, hash, 1, 2)),
            Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
        );
        assert_eq!(
            at(&borrower, probe(array, hash, 0, 1)),
            Err(crate::AccessFault::Ownership)
        );
        assert_eq!(
            w.t.verdict(&lender, w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1))),
            "the lender's other subdivisions stay on the cached path"
        );
    }

    #[test]
    fn shared_storage_is_lent_by_its_manager_and_suspends_every_other_access() {
        // ADR-018 B.5; §4.15.2, §4.15.4–4.15.5, F-34.3-018: only the manager lends; an
        // exclusive grant admits its holder alone (a read-only sub-lease of it reads), read-only
        // grants coexist and stop every writer; another storage is untouched. Every refusal is a
        // suspension (ADR-019 I.1): the SharedReference is the authority to the cells.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let other = Oop::small_integer(501).unwrap();
        let footprint = w.t.shared_storage_footprint(0x55);
        assert!(w.t.footprint_is_valid(footprint));
        assert_eq!(
            w.t.unregister(1, footprint),
            Err(ErrorCategory::OwnershipError),
            "not a registration of anybody's region"
        );
        let cells = |kind, holder, manager| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::SharedCells { storage },
            holder: Pid(holder),
            parent: None,
            manager,
        };
        let manager = w.owner.clone();
        assert_eq!(
            w.t.validate_grants(&manager, &mut [cells(LeaseKind::Exclusive, 7, false)])
                .verdict
                .map_err(|e| e.category),
            Err(ErrorCategory::OwnershipError),
            "not the manager"
        );
        let exclusive = w
            .install(&manager, vec![cells(LeaseKind::Exclusive, 7, true)], 0)
            .unwrap()[0];
        let holder7 = holder(7, &w, &[exclusive]);
        let reader = |w: &World, pid| holder(pid, w, &[]);
        assert_eq!(w.t.shared_access(&holder7, storage, Access::Write), Ok(()));
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.shared_access(&manager, storage, op),
                Err(crate::AccessFault::Suspended),
                "the manager too"
            );
            assert_eq!(
                w.t.shared_access(&reader(&w, 9), storage, op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.shared_access(&manager, other, op),
                Ok(()),
                "another storage"
            );
        }
        assert_eq!(
            w.t.validate_grants(&manager, &mut [cells(LeaseKind::ReadOnly, 8, true)])
                .verdict
                .map_err(|e| e.category),
            Err(ErrorCategory::BorrowConflict)
        );
        // The holder lends read-only on (its delegation permits it).
        let sub = w
            .install(&holder7, vec![cells(LeaseKind::ReadOnly, 8, false)], 1)
            .unwrap()[0];
        let holder8 = holder(8, &w, &[sub]);
        assert_eq!(w.t.shared_access(&holder8, storage, Access::Read), Ok(()));
        assert_eq!(
            w.t.shared_access(&holder8, storage, Access::Write),
            Err(crate::AccessFault::Suspended),
            "a reference writes unless a grant suspends it: no grant is write authority here"
        );
        assert_eq!(
            w.t.shared_access(&holder7, storage, Access::Write),
            Err(crate::AccessFault::Suspended),
            "lent read-only: its holder's writes are suspended"
        );
        assert_eq!(w.t.shared_access(&holder7, storage, Access::Read), Ok(()));
        w.t.remove_grant(sub);
        w.t.remove_grant(exclusive);
        // Read-only grants coexist; every writer stops, every reader reads.
        let readers = w
            .install(
                &manager,
                vec![
                    cells(LeaseKind::ReadOnly, 7, true),
                    cells(LeaseKind::ReadOnly, 8, true),
                ],
                2,
            )
            .unwrap();
        for ctx in [&manager, &holder(7, &w, &readers)] {
            assert_eq!(w.t.shared_access(ctx, storage, Access::Read), Ok(()));
            assert_eq!(
                w.t.shared_access(ctx, storage, Access::Write),
                Err(crate::AccessFault::Suspended)
            );
        }
        w.t.set_saved_version(readers[0], 9);
        assert_eq!(w.t.grant(readers[0]).unwrap().saved_version, 9);
        // ADR-019 I.2: what suspends a writer under read-only grants is every one of them.
        assert_eq!(
            w.t.suspending_grants(&manager, storage, Access::Write)
                .len(),
            2
        );
        assert!(
            w.t.suspending_grants(&manager, storage, Access::Read)
                .is_empty()
        );
        let mut seen = 0;
        mt_heap::Roots::trace(&mut w.t, &mut |oop| {
            if *oop == storage {
                seen += 1;
            }
        });
        assert_eq!(seen, 2, "the storage is a root while lent");
    }

    /// A transaction-local request of attempt `attempt` (ADR-019 F.3).
    fn local(
        w: &World,
        kind: LeaseKind,
        at: (SubdivisionId, FootprintId),
        holder: u64,
        attempt: u64,
    ) -> GrantRequest {
        GrantRequest {
            class: GrantClass::TransactionLocal(mt_core::AttemptId(attempt)),
            ..request(w, kind, at, holder)
        }
    }

    #[test]
    fn a_transaction_local_grant_answers_coordinate_to_an_otherwise_authorized_access() {
        // ADR-019 F.3, A.5 (§4.16.6 "Governing distinction"): an access that only another
        // attempt's transaction-local grant refuses — admitted with the transaction-local
        // exclusions removed — is `Coordinate(lease)`, never a refusal: the owner's read and write
        // under an exclusive one, its write under a read-only one (its reads proceed). An
        // independent reason refuses first: a stranger's missing authority (`OwnershipError`),
        // an ordinary read-only grant beside the transaction-local one (`AccessSuspended`). The
        // holder of the grant is the attempt's family: never told to coordinate with itself.
        let mut w = world();
        let owner = w.owner.clone();
        let exclusive = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&owner, w.a.0.tag(), op),
                Err(Coordinate(exclusive))
            );
            assert_eq!(
                w.t.verdict(&owner, w.a1.0.tag(), op),
                Err(Coordinate(exclusive)),
                "a descendant subregion is covered"
            );
            assert_eq!(w.t.verdict(&owner, w.b.0.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&holder(5, &w, &[]), w.a.0.tag(), op),
                Err(Ownership),
                "a stranger has no authority to coordinate"
            );
            assert_eq!(
                w.t.verdict(&holder(7, &w, &[]), w.a.0.tag(), op),
                Err(Ownership),
                "the holder is the family: its own accesses are M6's"
            );
        }
        let read_only = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 8, 31)], 1)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Read),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Coordinate(read_only))
        );
        // An ordinary read-only grant beside it: the write's suspension is independent.
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 2)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Suspended)
        );
        w.t.remove_grant(ordinary);
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Coordinate(read_only))
        );
        // Every return restores the owner; no transaction-local grant lives afterwards.
        w.t.remove_grant(exclusive);
        w.t.remove_grant(read_only);
        assert!(!w.t.grants.has_local());
        for tag in [w.a.0.tag(), w.b.0.tag()] {
            assert_eq!(w.t.verdict(&owner, tag, Access::Write), Ok(Verdict::Owner));
        }
    }

    /// The context of process `pid` holding `leases`, in the transaction aged `age` (ADR-020
    /// I.1: its family).
    fn member(pid: u64, w: &World, leases: &[LeaseIdx], age: u64) -> AuthorityContext {
        let mut ctx = holder(pid, w, leases);
        ctx.enter_transaction(mt_core::AttemptId(age));
        ctx
    }

    #[test]
    fn the_family_meets_ownership_error_and_an_external_execution_coordinates() {
        // ADR-020 I.1 (§20.13, §4.15.6, §4.16.6; D.3's order): a transaction-local grant of the
        // transaction aged 30 admits its holder and delegates — the lease in their context —;
        // another execution of the same transaction, the owner among them, meets the verdict its
        // own authority gives under the exclusion, `OwnershipError`, never `AccessSuspended`;
        // an external ordinary execution and another transaction coordinate. An ordinary grant
        // refuses first (independent), another transaction's grant before a family one.
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        let mut w = world();
        let owner = w.owner.clone();
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        let parent = {
            let mut ctx = owner.clone();
            ctx.enter_transaction(mt_core::AttemptId(30));
            ctx
        };
        let other = {
            let mut ctx = owner.clone();
            ctx.enter_transaction(mt_core::AttemptId(31));
            ctx
        };
        for op in [Access::Read, Access::Write] {
            let verdict = |ctx: &AuthorityContext| w.t.verdict_at(ctx, w.a1.0.tag(), op, || None);
            assert_eq!(
                verdict(&member(7, &w, &[tl], 30)),
                Decided::new(Ok(Verdict::Lease(Domain::Process(1))), Decider::Own),
                "the holder, its lease in its context"
            );
            assert_eq!(
                verdict(&parent),
                Decided::new(Err(Ownership), Decider::Parent),
                "the owner inside the transaction: the family's own grant, no suspension"
            );
            assert_eq!(
                verdict(&member(8, &w, &[], 30)).verdict,
                Err(Ownership),
                "a sibling without authority"
            );
            assert_eq!(
                verdict(&owner),
                Decided::new(Err(Coordinate(tl)), Decider::External),
                "an external ordinary execution"
            );
            assert_eq!(
                verdict(&other),
                Decided::new(Err(Coordinate(tl)), Decider::External),
                "another transaction"
            );
        }
        // The grant held for position 2 of an operation: its decider (D.3, "position j").
        let scope = mt_core::ScopeIdx::new(4, 1);
        assert!(w.t.set_grant_position(tl, scope, 2));
        assert_eq!(
            w.t.verdict_at(&parent, w.a.0.tag(), Access::Write, || None)
                .decider,
            Decider::Position { scope, position: 2 }
        );
        // Over `b`: an ordinary read-only grant beside the family's exclusive one is independent.
        let family_b = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.b, 9, 30)], 1)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&parent, w.b.0.tag(), Access::Read),
            Err(Ownership)
        );
        w.t.remove_grant(family_b);
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 2)
            .unwrap()[0];
        let family_b = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 10, 30)], 3)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None),
            Decided::new(Err(Suspended), Decider::External),
            "an ordinary grant decides first"
        );
        w.t.remove_grant(ordinary);
        // Another transaction's grant beside the family's: the external one decides (D.3).
        let external_b = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 11, 32)], 4)
            .unwrap()[0];
        let decided = w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None);
        assert_eq!(
            decided,
            Decided::new(Err(Coordinate(external_b)), Decider::External)
        );
        w.t.remove_grant(external_b);
        assert_eq!(
            w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None),
            Decided::new(Err(Ownership), Decider::Parent),
            "the family's alone"
        );
        assert_eq!(
            w.t.verdict(&parent, w.b.0.tag(), Access::Read),
            Ok(Verdict::Owner),
            "a read-only grant admits every read"
        );
        w.t.remove_grant(family_b);
        w.t.remove_grant(tl);
        assert!(!w.t.grants.has_local());
    }

    #[test]
    fn an_establishment_coordinates_only_when_no_independent_reason_refuses() {
        // ADR-019 F.3 (§4.16.6: "establishment of another borrow"; "It does not require an
        // operation to wait when an independent reason already requires rejection"); ADR-020
        // I.1, I.5, D.3: an ordinary request that only another transaction's grant conflicts with
        // is refused with `local` set — the establishment waits —; a later request's invalid
        // footprint refuses independently first; an ordinary grant's conflict is
        // `BorrowConflict`. A transaction-local request meets another transaction's grant as an
        // internal conflict, and its own transaction's grant as the family's: `OwnershipError`,
        // decided by the grant's position or the parent's. Compatible read-only grants coexist;
        // an ordinary waiter's registration in the footprint's pending count holds back every
        // transaction-local request over it — past the grant's return — and no ordinary one.
        let mut w = world();
        let owner = w.owner.clone();
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        let refused =
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::Exclusive, w.a1, 8)]);
        let refusal = refused.verdict.unwrap_err();
        assert_eq!(refusal.local, Some(LocalConflict::Grant(tl)));
        assert_eq!(refusal.category, ErrorCategory::BorrowConflict);
        assert_eq!(refused.decider, Decider::External);
        let mut stale = request(&w, LeaseKind::ReadOnly, w.b, 9);
        stale.footprint = FootprintId(999);
        let refused = w.t.validate_grants(
            &owner,
            &mut [request(&w, LeaseKind::Exclusive, w.a1, 8), stale],
        );
        let refusal = refused.verdict.unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request, refusal.local),
            (ErrorCategory::InvalidFootprint, 1, None),
            "an independent reason in a later request refuses first"
        );
        assert_eq!(
            refused.decider,
            Decider::External,
            "a registration's validity"
        );
        // Another transaction's transaction-local request: an internal conflict.
        let refusal =
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 31)])
                .verdict
                .unwrap_err();
        assert_eq!(refusal.local, Some(LocalConflict::Grant(tl)));
        // The same transaction's: the family's grant, `OwnershipError` (ADR-020 I.1).
        let refused =
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 30)]);
        assert_eq!(
            (
                refused.verdict.map_err(|r| (r.category, r.local)),
                refused.decider
            ),
            (Err((ErrorCategory::OwnershipError, None)), Decider::Parent)
        );
        let scope = mt_core::ScopeIdx::new(5, 1);
        assert!(w.t.set_grant_position(tl, scope, 0));
        assert_eq!(
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 30)])
                .decider,
            Decider::Position { scope, position: 0 }
        );
        // An ordinary grant's conflict is independent.
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 1)
            .unwrap()[0];
        let refusal =
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::Exclusive, w.b, 10)])
                .verdict
                .unwrap_err();
        assert_eq!(refusal.local, None, "an ordinary grant conflicts");
        // Read-only grants coexist: a transaction-local read-only grant beside the ordinary one.
        let ro = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 11, 32)], 2)
            .unwrap()[0];
        assert!(
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.b, 12, 33)])
                .verdict
                .is_ok()
        );
        // An ordinary waiter registers in the footprint's pending count (I.5): another
        // transaction's read-only request is held back, an ordinary one is not.
        let (_, key) =
            w.t.register_local_wait(ro, Pid(1), PendingWaiter::Ordinary)
                .expect("the grant lives");
        assert_eq!(key, PendingKey::Footprint(w.b.1));
        let refused = |w: &World| {
            w.t.validate_grants(&owner, &mut [local(w, LeaseKind::ReadOnly, w.b, 12, 33)])
                .verdict
        };
        assert_eq!(
            refused(&w).unwrap_err().local,
            Some(LocalConflict::Pending(key))
        );
        assert!(
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::ReadOnly, w.b, 12)])
                .verdict
                .is_ok()
        );
        // The return takes the lease waiter; the count outlives the grant until the waiter's
        // access has its verdict.
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.take_local_waiters(ro).as_slice(), [Pid(1)]);
            assert!(w.t.remove_grant(ro).is_some());
            assert!(w.t.remove_grant(ordinary).is_some());
        }
        assert!(
            w.t.register_local_wait(ro, Pid(1), PendingWaiter::Ordinary)
                .is_none(),
            "no grant, no wait"
        );
        assert_eq!(
            refused(&w).unwrap_err().local,
            Some(LocalConflict::Pending(key))
        );
        let released = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.release_pending_of(Pid(1)).expect("registered")
        };
        assert_eq!(released.key, Some(key));
        assert!(w.t.release_pending_of(Pid(1)).is_none(), "once");
        assert!(refused(&w).is_ok());
    }

    #[test]
    fn the_pending_count_holds_back_younger_transactions_in_age_order() {
        // ADR-020 I.5 (D35, question 5): a doomed transaction registers with its age in the
        // pending count of the footprint whose grant it waits for; an establishment over an
        // overlapping footprint by a younger transaction meets it — past the grant's return — and
        // waits for the count (registered among its waiters, behind the registration), while an
        // older transaction's ignores it and the transaction ignores its own. A sequential regrant
        // is doomed by an older registration and waits out an ordinary one. A release wakes the
        // count's waiters, which re-check.
        let mut w = world();
        let owner = w.owner.clone();
        let g = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 50)], 0)
            .unwrap()[0];
        let (_, key) =
            w.t.register_local_wait(
                g,
                Pid(20),
                PendingWaiter::Transaction {
                    age: mt_core::AttemptId(40),
                },
            )
            .expect("the grant lives");
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.take_local_waiters(g).as_slice(), [Pid(20)]);
            assert!(w.t.remove_grant(g).is_some());
        }
        let establish = |w: &World, age: u64, at: (SubdivisionId, FootprintId)| {
            w.t.validate_grants(&owner, &mut [local(w, LeaseKind::Exclusive, at, 8, age)])
                .verdict
                .map_err(|r| r.local)
        };
        assert_eq!(
            establish(&w, 45, w.a1),
            Err(Some(LocalConflict::Pending(key))),
            "a younger transaction over an overlapping footprint"
        );
        assert_eq!(establish(&w, 35, w.a1), Ok(()), "an older one ignores it");
        assert_eq!(establish(&w, 40, w.a), Ok(()), "its own");
        assert_eq!(establish(&w, 45, w.b), Ok(()), "a disjoint footprint");
        // The younger transaction waits for the count, behind the registration; an older one has
        // nothing to wait for.
        let waiting =
            w.t.register_pending_wait(key, Pid(21), mt_core::AttemptId(45))
                .expect("held back");
        assert_eq!(
            w.t.access_dependency(waiting, Pid(21)),
            AccessDependency::Behind(Pid(20))
        );
        assert!(
            w.t.register_pending_wait(key, Pid(22), mt_core::AttemptId(35))
                .is_none()
        );
        // The sequential regrant (WS-F4.1 calls it): doomed by the older registration.
        let a = Coverage::Subtree(w.a.0);
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(45)),
            PendingRegrant::Doom(key)
        );
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(35)),
            PendingRegrant::Proceed
        );
        assert_eq!(
            w.t.pending_regrant(&Coverage::Subtree(w.b.0), mt_core::AttemptId(45)),
            PendingRegrant::Proceed
        );
        // The transaction ends: its registration goes and the count's waiter is woken; the
        // re-check finds nothing holding it back and leaves.
        let released = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.release_pending_of(Pid(20)).expect("registered")
        };
        assert_eq!(released.waiters.as_slice(), [Pid(21)]);
        assert!(
            w.t.register_pending_wait(key, Pid(21), mt_core::AttemptId(45))
                .is_none()
        );
        assert_eq!(establish(&w, 45, w.a1), Ok(()));
        assert_eq!(w.t.access_queues().queue_count(), 0, "the count is freed");
        // An ordinary waiter's count is waited out by a regrant, whatever its age.
        let g = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 50)], 1)
            .unwrap()[0];
        let (_, key) =
            w.t.register_local_wait(g, Pid(23), PendingWaiter::Ordinary)
                .expect("the grant lives");
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(1)),
            PendingRegrant::Wait(key)
        );
        w.t.release_pending_of(Pid(23));
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(1)),
            PendingRegrant::Proceed
        );
        w.t.take_local_waiters(g);
        w.t.remove_grant(g);
    }

    #[test]
    fn every_verdict_answers_its_decider() {
        // ADR-020 D.3, A.3 (slice WS-A10.1): the barrier's slow path, a storage's verdict and a
        // plan's validation answer the authority that decided them: `None` for region 0, `Own`
        // for the context's own authority — admitting (ownership, its own lease) or missing —,
        // `Parent` for a lease an operation's pid block holds, `External` for another
        // execution's grant, a registration's validity and a shared region's openness; a family
        // grant's position or the parent's (the test above).
        let mut w = world();
        let owner = w.owner.clone();
        w.install(&owner, vec![request(&w, LeaseKind::Exclusive, w.a, 5)], 0)
            .unwrap();
        let child = holder(5, &w, &[lease(0)]);
        let stranger = holder(9, &w, &[]);
        assert_eq!(
            w.t.verdict_at(
                &owner,
                mt_core::Tag(mt_core::layout::IMAGE_SHARED_TAG),
                Access::Read,
                || None
            ),
            Decided::new(Ok(Verdict::Owner), Decider::None),
            "region 0"
        );
        assert_eq!(
            w.t.verdict_at(&owner, w.b.0.tag(), Access::Write, || None),
            Decided::new(Ok(Verdict::Owner), Decider::Own),
            "the owner's own subregion"
        );
        assert_eq!(
            w.t.verdict_at(&owner, w.a.0.tag(), Access::Write, || None),
            Decided::new(Err(crate::AccessFault::Suspended), Decider::External),
            "the owner's alias into storage lent to 5"
        );
        assert_eq!(
            w.t.verdict_at(&stranger, w.b.0.tag(), Access::Read, || None),
            Decided::new(Err(crate::AccessFault::Ownership), Decider::Own),
            "authority the stranger lacks"
        );
        assert_eq!(
            w.t.verdict_at(&child, w.a.0.tag(), Access::Read, || None)
                .decider,
            Decider::Own,
            "the holder, admitted by its own lease"
        );
        // A read-only footprint lent to an operation's pid block: the operation's, the parent's.
        let block = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 100)], 1)
            .unwrap()[0];
        assert!(w.t.set_holder_span(block, 4));
        assert_eq!(
            w.t.verdict_at(
                &holder(102, &w, &[block]),
                w.b.0.tag(),
                Access::Read,
                || None
            ),
            Decided::new(Ok(Verdict::Lease(Domain::Process(1))), Decider::Parent)
        );
        w.t.remove_grant(block);
        let mut over_b = [request(&w, LeaseKind::Exclusive, w.b, 6)];
        assert_eq!(
            w.t.validate_grants(&owner, &mut over_b),
            Decided::new(Ok(()), Decider::Own)
        );
        let mut over_a = [request(&w, LeaseKind::Exclusive, w.a, 6)];
        let conflict = w.t.validate_grants(&owner, &mut over_a);
        assert_eq!(
            (conflict.verdict.map_err(|r| r.category), conflict.decider),
            (Err(ErrorCategory::BorrowConflict), Decider::External),
            "a live grant of another holder"
        );
        let refused = w.t.validate_grants(&stranger, &mut over_b);
        assert_eq!(
            (refused.verdict.map_err(|r| r.category), refused.decider),
            (Err(ErrorCategory::OwnershipError), Decider::Own),
            "the issuer's missing authority"
        );
        // A shared region's openness is external authority (a region's state).
        let mut s = shared_world();
        let open =
            s.t.verdict_at(&holder(9, &s, &[]), s.a.0.tag(), Access::Read, || None);
        assert_eq!(
            open,
            Decided::new(Ok(Verdict::Shared { cached: true }), Decider::External)
        );
        let manager = s.owner.clone();
        s.install(&manager, vec![request(&s, LeaseKind::Exclusive, s.a, 7)], 0)
            .unwrap();
        assert_eq!(
            s.t.verdict_at(
                &holder(7, &s, &[lease(0)]),
                s.a.0.tag(),
                Access::Write,
                || None
            ),
            Decided::new(Ok(Verdict::Shared { cached: false }), Decider::Own),
            "the borrower, by its lease"
        );
    }

    #[test]
    fn a_structural_operation_tells_a_transaction_local_lender_apart() {
        // ADR-019 F.3; ADR-018 C.8; ADR-020 I.1 (§4.16.6: "registration, unregistration, or
        // structural modification"): storage another transaction's grant alone lends is
        // `Lent::Local` for the owner's structural operation, which waits; an ordinary lender is
        // `Lent::Ordinary`, a `BorrowConflict`; a lender of the operator's own transaction is
        // `Lent::Family`, `OwnershipError`. A footprint's lenders are classified alike for an
        // unregistration.
        let mut w = world();
        let owner = w.owner.clone();
        let target = Oop::small_integer(77).unwrap();
        assert_eq!(
            w.t.storage_lent_by(w.a.0.tag(), target, 3, Some(&owner)),
            Lent::No
        );
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&owner)),
            Lent::Local(tl)
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&holder(7, &w, &[]))),
            Lent::Family(tl),
            "the holder's own"
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&member(1, &w, &[], 30))),
            Lent::Family(tl),
            "the owner inside the grant's transaction"
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, None),
            Lent::Ordinary
        );
        assert!(w.t.storage_is_lent(w.a1.0.tag(), target, 3));
        assert_eq!(w.t.footprint_lent_by(w.a.1, Some(&owner)), Lent::Local(tl));
        assert_eq!(w.t.footprint_lent_by(w.b.1, Some(&owner)), Lent::No);
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 8)], 1)
            .unwrap()[0];
        assert_eq!(w.t.footprint_lent_by(w.b.1, Some(&owner)), Lent::Ordinary);
        assert_eq!(
            w.t.storage_lent_by(w.b.0.tag(), target, 3, Some(&owner)),
            Lent::Ordinary
        );
        w.t.remove_grant(ordinary);
        w.t.remove_grant(tl);
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&owner)),
            Lent::No
        );
    }

    #[test]
    fn a_shared_access_coordinates_with_another_transactions_grant_only() {
        // ADR-019 F.3, I.1 (§4.16.6: "accesses through shared references"); ADR-020 I.1, I.5:
        // over a storage, an access only another transaction's grant refuses is
        // `SharedVerdict::Coordinate` — a reader and a writer under an exclusive one, a writer
        // under a read-only one —; one only its own transaction's grant refuses is
        // `SharedVerdict::Family` (`OwnershipError`); an ordinary grant beside it suspends
        // independently. The diagnostics' dependency of a waiting access goes to the granting
        // attempt's process (I.4). A local ticket registers in the storage's pending count, which
        // holds back every transaction-local request over the storage until it leaves.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let manager = w.owner.clone();
        let mut requests = cells_request(&mut w, storage, LeaseKind::Exclusive, 7);
        requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(30));
        let tl = w.install(&manager, requests, 0).unwrap()[0];
        let reader = holder(9, &w, &[]);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.shared_verdict(&reader, storage, op),
                Decided::new(SharedVerdict::Coordinate(tl), Decider::External)
            );
            assert_eq!(
                w.t.shared_access(&reader, storage, op),
                Err(crate::AccessFault::Suspended),
                "shared_access refuses any suspension, as the retry point asks"
            );
            assert_eq!(
                w.t.shared_verdict(&member(9, &w, &[], 30), storage, op),
                Decided::new(SharedVerdict::Family(tl), Decider::Parent),
                "a sibling"
            );
            assert_eq!(
                w.t.shared_verdict(&member(7, &w, &[tl], 30), storage, op),
                Decided::new(SharedVerdict::Admitted, Decider::Own),
                "the holder, its lease in its context"
            );
        }
        assert_eq!(
            w.t.shared_verdict(&holder(7, &w, &[]), storage, Access::Read)
                .verdict,
            SharedVerdict::Family(tl),
            "the grant API's holder without the lease in its context: its family's grant"
        );
        let (queue, ticket) = w.t.enqueue_access(storage, Pid(9), Access::Write, true);
        assert!(w.t.access_queues().pending_external(storage));
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        assert!(w.t.remove_grant(tl).is_some());
        // While the write waits — registered in the storage's pending count — another
        // transaction's transaction-local request over the storage is held back, however
        // compatible; a transaction waiting for the count is woken when the last local ticket
        // leaves.
        let key = PendingKey::Storage(storage);
        let mut requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 7);
        requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(31));
        assert_eq!(
            w.t.validate_grants(&manager, &mut requests.clone())
                .verdict
                .unwrap_err()
                .local,
            Some(LocalConflict::Pending(key))
        );
        let waiting =
            w.t.register_pending_wait(key, Pid(20), mt_core::AttemptId(31))
                .expect("held back");
        assert_eq!(
            w.t.access_dependency(waiting, Pid(20)),
            AccessDependency::Behind(Pid(9)),
            "the count's waiter waits behind the external access"
        );
        let left = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.leave_access_queue(queue, ticket)
        };
        let released = left.released.expect("the local ticket's registration");
        assert_eq!(released.cleared, Some(storage));
        assert_eq!(released.waiters.as_slice(), [Pid(20)]);
        assert!(!w.t.access_queues().pending_external(storage));
        assert!(
            w.t.register_pending_wait(key, Pid(20), mt_core::AttemptId(31))
                .is_none(),
            "nothing pends"
        );
        let ro = w.install(&manager, requests, 1).unwrap()[0];
        assert_eq!(
            w.t.shared_verdict(&reader, storage, Access::Read).verdict,
            SharedVerdict::Admitted
        );
        assert_eq!(
            w.t.shared_verdict(&reader, storage, Access::Write).verdict,
            SharedVerdict::Coordinate(ro)
        );
        let requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 8);
        let ordinary = w.install(&manager, requests, 2).unwrap()[0];
        assert_eq!(
            w.t.shared_verdict(&reader, storage, Access::Write).verdict,
            SharedVerdict::Suspended,
            "an ordinary read-only grant beside it"
        );
        w.t.remove_grant(ordinary);
        w.t.remove_grant(ro);
        assert_eq!(
            w.t.shared_verdict(&reader, storage, Access::Write).verdict,
            SharedVerdict::Admitted
        );
    }

    /// A shared region of ordinary objects managed by process 1 (ADR-019 J), with subregions `a`
    /// (and `a1` inside it) and `b`, and a footprint of the whole region.
    fn shared_world() -> World {
        let mut t = AuthorityTables::new();
        let region = t.try_create_shared_region(Principal::process(1)).unwrap();
        let root = SubdivisionId(t.root_tag(region).0);
        let a = t.register_subregion(1, root).unwrap();
        let a1 = t.register_subregion(1, a.0).unwrap();
        let b = t.register_subregion(1, root).unwrap();
        let whole = t.whole_region_footprint(1, region).unwrap();
        let owner = AuthorityContext::new(1, RegionId(99), root);
        World {
            t,
            region,
            root,
            whole,
            a,
            a1,
            b,
            owner,
        }
    }

    #[test]
    fn a_shared_region_is_open_and_its_grants_are_decided_per_access() {
        // ADR-019 J.3, J.6 (§4.14.5 "Access", "Management"; §4.15.4–4.15.6): every execution
        // reads and writes a shared region's objects — a verdict the barrier caches in its third
        // set — until a grant covers them; then each access is decided anew: a read-only grant
        // admits every read and suspends every write, the borrower's own included
        // (F-34.3-226); an exclusive grant admits its holder and suspends everyone else, the
        // manager included; a sub-lease suspends its lender there. Every refusal is
        // `AccessSuspended`: the region's openness is everyone's authority (I.1). Only the
        // manager lends.
        let mut w = shared_world();
        let manager = w.owner.clone();
        let stranger = holder(9, &w, &[]);
        let tag = |sub: SubdivisionId| sub.tag();
        for op in [Access::Read, Access::Write] {
            for ctx in [&manager, &stranger] {
                assert_eq!(
                    w.t.verdict(ctx, tag(w.a.0), op),
                    Ok(Verdict::Shared { cached: true })
                );
            }
        }
        assert!(!w.t.owns(1, w.region), "nobody owns a shared region");
        assert!(w.t.manages(1, w.region) && !w.t.manages(9, w.region));
        // Only the manager lends (B.3 step 1).
        let mut by_stranger = vec![request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut by_stranger)
                .verdict
                .map_err(|r| r.category),
            Err(ErrorCategory::OwnershipError)
        );
        // A read-only borrow of the whole region.
        let r = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7);
        let leases = w.install(&manager, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        for ctx in [&manager, &stranger, &child] {
            assert_eq!(
                w.t.verdict(ctx, tag(w.b.0), Access::Read),
                Ok(Verdict::Shared { cached: false }),
                "reads proceed, never cached while the grant lives"
            );
            assert_eq!(
                w.t.verdict(ctx, tag(w.b.0), Access::Write),
                Err(crate::AccessFault::Suspended),
                "every write is suspended, the borrower's own included"
            );
        }
        w.t.remove_grant(leases[0]).unwrap();
        assert_eq!(
            w.t.verdict(&stranger, tag(w.b.0), Access::Write),
            Ok(Verdict::Shared { cached: true }),
            "the return restores the openness"
        );
        // An exclusive borrow of `a`, lent on in part (`a1`) by its holder.
        let mut r = request(&w, LeaseKind::Exclusive, w.a, 7);
        r.delegation = Delegation::Partition;
        let leases = w.install(&manager, vec![r], 1).unwrap();
        let lender = holder(7, &w, &leases);
        let sub_lease = w
            .install(&lender, vec![request(&w, LeaseKind::Exclusive, w.a1, 8)], 2)
            .unwrap();
        let borrower = holder(8, &w, &sub_lease);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&lender, tag(w.a.0), op),
                Ok(Verdict::Shared { cached: false })
            );
            assert_eq!(
                w.t.verdict(&lender, tag(w.a1.0), op),
                Err(crate::AccessFault::Suspended),
                "lending a part suspends the lender there (§4.15.2)"
            );
            assert_eq!(
                w.t.verdict(&borrower, tag(w.a1.0), op),
                Ok(Verdict::Shared { cached: false })
            );
            for ctx in [&manager, &stranger] {
                assert_eq!(
                    w.t.verdict(ctx, tag(w.a.0), op),
                    Err(crate::AccessFault::Suspended)
                );
                assert_eq!(
                    w.t.verdict(ctx, tag(w.b.0), op),
                    Ok(Verdict::Shared { cached: true }),
                    "an uncovered subdivision stays open and cached"
                );
            }
        }
        // A transaction-local grant of another attempt over `b`: an otherwise authorized access
        // coordinates (F.3), never an error.
        let local_lease = w
            .install(
                &manager,
                vec![GrantRequest {
                    class: GrantClass::TransactionLocal(mt_core::AttemptId(5)),
                    ..request(&w, LeaseKind::Exclusive, w.b, 3)
                }],
                4,
            )
            .unwrap();
        assert_eq!(
            w.t.verdict(&stranger, tag(w.b.0), Access::Read),
            Err(crate::AccessFault::Coordinate(local_lease[0]))
        );
    }
}
