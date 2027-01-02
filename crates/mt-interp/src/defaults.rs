//! Default allocation leases (ADR-018 amendment A9.1–A9.4; spec §4.3, §4.21.2, §4.22.1): a
//! structured child allocates, unless its operation's plan asks for private allocation, as fresh
//! storage of the allocation domain its invoker had selected when the operation was accepted.
//!
//! - **No lease** has a child whose invoker had a shared region selected: it allocates in the region directly
//!   (§4.21.2, [`ChildDefault::Shared`]).
//! - **The destination** (`Interpreter::children_default`) is the invoker's innermost
//!   selection — an explicit region, or an explicit allocation lease, beneath which the children's
//!   leases are descendants; a nondelegable one gives them private allocation — or its own default
//!   lease, or its home region. It is validated with the operation's other requests, before any
//!   effect (`Interpreter::validate_children_default`).
//! - **Counting.** A default lease has no ledger record: the destination region counts the live
//!   ones (it neither retires nor becomes a unit nor is lent whole meanwhile), and so does an
//!   explicit lease they descend from (its return waits for them). One count per fork child, one
//!   per collection or reduction, from the acceptance until the child settles or the operation
//!   ends (`Interpreter::begin_default_group`, `Interpreter::end_default_group`).
//! - **The fresh storage** is created at the child's first allocation in its default domain from
//!   the tag credit its admission secured, as a home region is (G.3; [`Interpreter::default_tag`]),
//!   and ends with the child's settlement, allocation-free (`Interpreter::end_default_lease`).
//!   The objects the runtime creates for the child's execution are allocated there too, never
//!   charged to a quota ([`mt_heap::AllocRequest::for_runtime`]).

use mt_authority::{DefaultLease, Selection, SubdivisionId};
use mt_core::{LeaseIdx, Pid, Tag};
use mt_heap::Heap;
use mt_ledger::DefaultAllocation;
use mt_process::Process;

use crate::Interpreter;
use crate::runtime::AllocFault;

std::thread_local! {
    /// This worker's batch of reserved subdivision records (ADR-021 E.4 f, slice WS-A11.5;
    /// `mt_authority::batch`): a structured child's first allocation under its default lease
    /// takes its record here without the authority tables' lock
    /// ([`Interpreter::take_batched_default`]); the tables hold the batch too. Held by the worker's
    /// thread rather than by its interpreter, so that the interpreter's layout — the hot loop's —
    /// stays as it was: a field of the same size, unused, cost G.5's inline loop 2 % and C.1's
    /// dispatch-bound loop up to 9 % at one environment size (ADR-021's notes of slice A11.5).
    static WORKER_BATCH: std::cell::RefCell<Option<std::sync::Arc<mt_authority::SubdivisionBatch>>> =
        const { std::cell::RefCell::new(None) };
}

/// What the children an operation accepts receive as their default allocation domain (§4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildDefault {
    /// Private allocation (§4.21.2): each child allocates in its own process-owned region.
    Private,
    /// A default allocation lease, not yet materialised.
    Lease(DefaultLease),
    /// Direct shared allocation (§4.21.2): each child allocates in this shared region as its invoker does. There
    /// is no lease, nothing is counted, and nothing returns; each allocation is judged when it is made.
    Shared(Selection),
}

impl ChildDefault {
    /// The default lease, if any.
    pub fn lease(self) -> Option<DefaultLease> {
        match self {
            ChildDefault::Private | ChildDefault::Shared(_) => None,
            ChildDefault::Lease(lease) => Some(lease),
        }
    }

    /// The shared region in which the children allocate directly, if they do.
    pub fn shared(self) -> Option<Selection> {
        match self {
            ChildDefault::Private | ChildDefault::Lease(_) => None,
            ChildDefault::Shared(region) => Some(region),
        }
    }

    /// Gives `child`, a process that has run nothing yet, this default.
    pub(crate) fn give(self, child: &mut Process) {
        child.authority.default = self.lease();
        if let Some(region) = self.shared() {
            child.authority.allocate_directly_in(region);
        }
    }
}

/// The ledger's raw form of a default allocation lease (an operation's record keeps it, G.4).
pub fn to_raw(lease: DefaultLease) -> DefaultAllocation {
    DefaultAllocation {
        region: lease.region.0,
        parent: lease.parent.0,
        lease: lease.lease,
        quota: lease.quota,
    }
}

/// The default allocation lease of an operation's record (G.4), not yet materialised.
pub fn from_raw(raw: DefaultAllocation) -> DefaultLease {
    DefaultLease::under(
        mt_authority::RegionId(raw.region),
        SubdivisionId(raw.parent),
        raw.lease,
        raw.quota,
    )
}

impl Interpreter {
    /// The tag of `process`'s default allocation domain (§4.3; ADR-018 A9.1, G.3): its default
    /// allocation lease's fresh subdivision when it is a structured child with one — created at
    /// the first need from its tag credit —, its home region otherwise. One predictable branch
    /// on the allocation path once the subdivision exists.
    #[inline]
    pub fn default_tag(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        match process.authority.default {
            Some(DefaultLease { sub: Some(sub), .. }) => Ok(sub.tag()),
            Some(_) => self.create_default(process),
            None => self.home_tag(process),
        }
    }

    /// Creates `process`'s default allocation lease's fresh subdivision (ADR-018 A9.1): from its
    /// tag credit when its admission secured one — a collection's or reduction's invocation spends
    /// one of its operation's (D.2) —, from the budget otherwise
    /// ([`AllocFault::TagSpaceExhausted`] when nothing is left).
    ///
    /// Since slice WS-A11.5 (ADR-021 E.4 f) the record comes from this worker's batch of reserved
    /// subdivision records ([`Interpreter::take_batched_default`]) without the authority tables'
    /// lock, the credit becoming the slot's tag; the write lock is taken once per batch. A member
    /// of a transaction-compatible operation — whose transaction-local lease the role holder ends
    /// by its pid at the member's establishment — still creates its record in the tables, as does
    /// every child when the budget has no tag to spare for a batch.
    #[cold]
    fn create_default(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        let Some(lease) = process.authority.default else {
            return self.home_tag(process);
        };
        let pid = Pid(process.pid);
        let credited = std::mem::take(&mut process.tag_credit)
            || process
                .invocation
                .is_some_and(|(scope, _)| self.ledger.spend_scope_credit(scope));
        // ADR-020 H.2, H.5 (slice WS-A10.2): a member of a transaction-compatible operation
        // creates its default lease inside its attempt; the lease then excludes
        // transaction-locally, held for the member's position (D.3), as an explicit lease of a
        // plan admitted there does. It keeps no lease record (A9.1): the class is the record's.
        let local = match (process.authority.family, &process.attempt) {
            (Some(age), Some(attempt)) if attempt.member.is_some() => Some((
                mt_ledger::GrantClass::TransactionLocal(age),
                process.invocation,
            )),
            _ => None,
        };
        if local.is_none()
            && let Some(sub) = self.take_batched_default(pid, lease, credited)
        {
            process.authority.default = Some(DefaultLease {
                sub: Some(sub),
                ..lease
            });
            // The verdict the slow path would answer at the first access, admitted now (ADR-021
            // E.4 f): the holder's own live default storage is owner storage (A9.1) — no grant
            // can cover a subdivision created this instant, and none over its destination while
            // the lease lives (`validate_default_destination`). Inside an attempt the access mode
            // records the slow path's verdicts (ADR-020 D.3), so the first access there takes it;
            // broader Level 0's chain record is no attempt's here (ADR-028 B.6; the review of
            // slice WS-L2.1, finding 2's sweep).
            if process
                .attempt
                .as_deref()
                .is_none_or(|record| record.kind == mt_process::AttemptKind::Level0Chain)
            {
                process
                    .authority
                    .admit(sub.tag(), mt_authority::Access::Write);
            }
            return Ok(sub.tag());
        }
        let sub = {
            let mut tables = self.authority.write();
            let sub = if credited {
                tables.create_default_from_credit(pid, lease.region, lease.parent)
            } else {
                tables
                    .try_create_default(pid, lease.region, lease.parent)
                    .map_err(|_| AllocFault::TagSpaceExhausted)?
            };
            if let Some((class, held_for)) = local {
                tables.set_default_class(pid, class, held_for);
            }
            sub
        };
        process.authority.default = Some(DefaultLease {
            sub: Some(sub),
            ..lease
        });
        Ok(sub.tag())
    }

    /// Takes the next record of this worker's batch of reserved subdivision records for
    /// `holder`'s default allocation lease `lease` (ADR-021 E.4 f; `mt_authority::batch`): the
    /// slot's record is written and published without the tables' lock, and `credited` — the
    /// holder's admission secured a tag credit — spends the credit on the slot's tag. A used-up
    /// batch is replaced under one write lock ([`mt_authority::SharedTables::open_batch`]).
    /// `None` when the budget has no tag to spare for a batch: the caller creates the record in
    /// the tables, from the credit.
    ///
    /// The worker's thread holds its batch ([`WORKER_BATCH`]): a worker runs one interpreter
    /// at a time, and a batch of another session's tables (a host that ran sessions one after
    /// the other on one thread) is left behind, never taken from.
    pub(crate) fn take_batched_default(
        &self,
        holder: Pid,
        lease: DefaultLease,
        credited: bool,
    ) -> Option<SubdivisionId> {
        WORKER_BATCH.with_borrow_mut(|current| {
            let mine = current
                .take()
                .filter(|batch| self.authority.holds_batch(batch));
            if let Some(batch) = mine.as_ref()
                && let Some(sub) = batch.take(holder, lease.region, lease.parent, credited)
            {
                *current = mine;
                return Some(sub);
            }
            let batch = self.authority.open_batch(mine, mt_authority::BATCH_TAGS)?;
            let sub = batch.take(holder, lease.region, lease.parent, credited);
            *current = Some(batch);
            sub
        })
    }

    /// The default allocation domain of the children an operation of `process` accepts now
    /// (§4.3, §4.21.2, §4.22.1; ADR-018 A9.1): nothing with private allocation (`private`, the
    /// plan's `AllocationRequest private`), and nothing either under a selected nondelegable
    /// lease (§4.22.2); otherwise a default lease under the innermost selection — an explicit
    /// lease's fresh subdivision, which it descends from and whose quota it charges, or an
    /// explicit region's root —, or under `process`'s own default lease's subdivision (created
    /// now if it does not exist yet, so the children's hang beneath it), or under its home
    /// region's root.
    ///
    /// `process`'s own default subdivision, when it exists, leaves its worker's batch for the
    /// tables' map (ADR-021 E.4 f; `SharedTables::promote_default`): a parent's record is the
    /// map's, and the result validation finds an invoker's record by its pid
    /// (`AuthorityTables::default_sub_of`). Once per invoker: a record of the map stays there.
    pub(crate) fn children_default(
        &self,
        process: &mut Process,
        private: bool,
    ) -> Result<ChildDefault, AllocFault> {
        let default = self.children_default_unpromoted(process, private)?;
        if let Some(sub) = process.authority.default.and_then(|d| d.sub) {
            self.authority.promote_default(sub);
        }
        Ok(default)
    }

    /// [`children_default`](Self::children_default) before the promotion of the invoker's own
    /// record.
    fn children_default_unpromoted(
        &self,
        process: &mut Process,
        private: bool,
    ) -> Result<ChildDefault, AllocFault> {
        if private {
            return Ok(ChildDefault::Private);
        }
        // A selected shared region of ordinary objects is no allocation domain a child's default
        // lease can be established in: its objects are open to every execution, never fresh storage
        // one child alone accesses. It needs none either, and the children allocate in it directly
        // (§4.21.2; ADR-019 J.2's amendment).
        //
        // A selected region that is sealed or no longer the invoker's is refused here as every
        // allocation into it is (§4.12.2; slice WS-RG): a default lease would let the children
        // allocate into another owner's region. One that a live grant covers is refused where the
        // default lease meets the live grants (`validate_children_default`, §4.21.6).
        let selection = process.authority.alloc_stack.last().copied();
        if let Some(selection) = selection
            && self.selected_domain(process, selection)?.0.is_shared()
        {
            return Ok(ChildDefault::Shared(selection));
        }
        Ok(match selection {
            Some(Selection {
                region,
                subdivision,
                lease: Some(lease),
                quota,
            }) => {
                let delegable = self
                    .authority
                    .read()
                    .allocation_lease(lease)
                    .is_some_and(|record| record.delegable);
                if !delegable {
                    return Ok(ChildDefault::Private);
                }
                ChildDefault::Lease(DefaultLease::under(region, subdivision, Some(lease), quota))
            }
            Some(selection) => ChildDefault::Lease(DefaultLease::under(
                selection.region,
                selection.subdivision,
                None,
                None,
            )),
            None => match process.authority.default {
                Some(own) => {
                    let tag = self.default_tag(process)?;
                    ChildDefault::Lease(DefaultLease::under(
                        own.region,
                        SubdivisionId(tag.0),
                        None,
                        own.quota,
                    ))
                }
                None => {
                    self.home_tag(process)?;
                    let home = process.authority.home;
                    ChildDefault::Lease(DefaultLease::under(
                        home.region,
                        home.subdivision,
                        None,
                        None,
                    ))
                }
            },
        })
    }

    /// Step 1 of B.3 for the children's default allocation lease (ADR-018 A9.1; §4.21.2,
    /// §4.21.6), without effect: its destination, against the live grants and the operation's
    /// own `borrows`, for the `children` of `process`. The verdict is placed in the view of the
    /// attempt the process runs, if any (§3.4.1, §4.14.2; `mt_authority::Ground`).
    pub(crate) fn validate_children_default(
        &self,
        heap: &Heap,
        process: &mut Process,
        default: ChildDefault,
        children: &[Pid],
        borrows: &[mt_authority::GrantRequest],
    ) -> Result<(), crate::plans::Refusal> {
        let ChildDefault::Lease(lease) = default else {
            return Ok(());
        };
        let (validated, ground) = {
            let tables = self.authority.read();
            let validated = tables.validate_default_destination(lease.region, children, borrows);
            let ground = match process.attempt {
                Some(_) => {
                    let holder = Pid(process.pid);
                    let request = mt_authority::AllocationGrantRequest::into(holder, lease.region);
                    tables.ground_of_allocation(self.authority.stripes(), heap, &request)
                }
                None => mt_authority::Ground::default(),
            };
            (validated, ground)
        };
        crate::local_grants::place(self, heap, process, &ground)
            .map_err(crate::plans::Refusal::Conflict)?;
        validated.map_err(Into::into)
    }

    /// Counts `n` default allocation leases of `lease`'s group at their acceptance (A9.1): with
    /// the destination region and with the explicit lease they descend from. `local` for the group
    /// of a transaction's own operation.
    pub(crate) fn begin_default_group(&self, lease: DefaultLease, n: u32, local: bool) {
        if n == 0 {
            return;
        }
        self.authority
            .read()
            .add_default_leases(lease.region, n, local);
        if let Some(parent) = lease.lease {
            self.ledger.add_default_children(parent, n);
        }
    }

    /// Discounts one default allocation lease of `lease`'s group (A9.1; allocation-free): its
    /// child settled, or its operation ended; `local` as at its beginning. A returner of the
    /// explicit lease it descends from is woken once nothing lives beneath it.
    pub(crate) fn end_default_group(
        &self,
        region: mt_authority::RegionId,
        parent: Option<LeaseIdx>,
        local: bool,
    ) {
        self.authority.read().end_default_lease_of(region, local);
        if let Some(parent) = parent {
            let sched = std::sync::Arc::clone(&self.sched);
            self.ledger
                .end_default_child(parent, |waiters| sched.wake_all(waiters));
        }
    }

    /// The end of `process`'s default allocation lease at its settlement (ADR-018 A9.1, C.4,
    /// C.7; inside settlement proper, allocation-free): its fresh storage stops excluding everyone
    /// else and consolidates into its parent, and its temporary footprints are invalidated. Under
    /// the tables' read lock unless the lease issued temporary footprints, so that allocating
    /// children settle without contending for the write lock (A9.6). The group count is the
    /// settlement's or the operation's to discount. A record a worker's batch holds is ended in
    /// its slot (ADR-021 E.4 f), found by the subdivision the process knows.
    pub(crate) fn end_default_lease(&self, process: &Process) {
        if let Some(DefaultLease { sub: Some(sub), .. }) = process.authority.default {
            let pid = Pid(process.pid);
            if self
                .authority
                .read()
                .end_default_shared(pid, Some(sub))
                .is_none()
            {
                self.authority.write().end_default(pid);
            }
        }
    }
}
