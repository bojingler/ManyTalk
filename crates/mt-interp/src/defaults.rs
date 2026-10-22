//! Default allocation leases (ADR-018 amendment A9.1–A9.4; spec §4.3, §4.21.2, §4.22.1): a
//! structured child allocates, unless its operation's plan asks for private allocation, as fresh
//! storage of the allocation domain its invoker had selected when the operation was accepted.
//!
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
use mt_ledger::DefaultAllocation;
use mt_process::Process;

use crate::Interpreter;
use crate::runtime::AllocFault;

/// What the children an operation accepts receive as their default allocation domain (§4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildDefault {
    /// Private allocation (§4.21.2): each child allocates in its own process-owned region.
    Private,
    /// A default allocation lease, not yet materialised.
    Lease(DefaultLease),
}

impl ChildDefault {
    /// The default lease, if any.
    pub fn lease(self) -> Option<DefaultLease> {
        match self {
            ChildDefault::Private => None,
            ChildDefault::Lease(lease) => Some(lease),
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

    /// The default allocation domain of the children an operation of `process` accepts now
    /// (§4.3, §4.21.2, §4.22.1; ADR-018 A9.1): nothing with private allocation (`private`, the
    /// plan's `AllocationRequest private`), and nothing either under a selected nondelegable
    /// lease (§4.22.2); otherwise a default lease under the innermost selection — an explicit
    /// lease's fresh subdivision, which it descends from and whose quota it charges, or an
    /// explicit region's root —, or under `process`'s own default lease's subdivision (created
    /// now if it does not exist yet, so the children's hang beneath it), or under its home
    /// region's root.
    pub(crate) fn children_default(
        &self,
        process: &mut Process,
        private: bool,
    ) -> Result<ChildDefault, AllocFault> {
        if private {
            return Ok(ChildDefault::Private);
        }
        // A selected shared region of ordinary objects is no allocation domain a child's default
        // lease can be established in (§4.3: "a region of the invoking execution's ownership
        // domain, or an allocation lease the invoking execution holds"; ADR-019 J.2): its
        // objects are open to every execution, never fresh storage one child alone accesses. The
        // children get what they would get with nothing selected — the invoker's own default
        // lease or home region —; a child allocates into the shared region by selecting it
        // itself, with the `SharedRegion` its block captures.
        let selection = process
            .authority
            .alloc_stack
            .last()
            .copied()
            .filter(|&selection| !self.selects_shared_region(selection));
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
    /// own `borrows`, for the `children`.
    pub(crate) fn validate_children_default(
        &self,
        default: ChildDefault,
        children: &[Pid],
        borrows: &[mt_authority::GrantRequest],
    ) -> Result<(), mt_authority::AllocationRefusal> {
        match default {
            ChildDefault::Private => Ok(()),
            ChildDefault::Lease(lease) => {
                self.authority
                    .read()
                    .validate_default_destination(lease.region, children, borrows)
            }
        }
    }

    /// Counts `n` default allocation leases of `lease`'s group at their acceptance (A9.1): with
    /// the destination region and with the explicit lease they descend from.
    pub(crate) fn begin_default_group(&self, lease: DefaultLease, n: u32) {
        if n == 0 {
            return;
        }
        self.authority.read().add_default_leases(lease.region, n);
        if let Some(parent) = lease.lease {
            self.ledger.add_default_children(parent, n);
        }
    }

    /// Discounts one default allocation lease of `lease`'s group (A9.1; allocation-free): its
    /// child settled, or its operation ended. A returner of the explicit lease it descends from
    /// is woken once nothing lives beneath it.
    pub(crate) fn end_default_group(
        &self,
        region: mt_authority::RegionId,
        parent: Option<LeaseIdx>,
    ) {
        self.authority.read().end_default_lease_of(region);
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
    /// settlement's or the operation's to discount.
    pub(crate) fn end_default_lease(&self, process: &Process) {
        if let Some(DefaultLease { sub: Some(_), .. }) = process.authority.default {
            let pid = Pid(process.pid);
            if self.authority.read().end_default_shared(pid).is_none() {
                self.authority.write().end_default(pid);
            }
        }
    }
}
