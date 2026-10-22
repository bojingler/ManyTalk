//! Transaction-local grants and the external executions that meet them (ADR-019 F.3, A.5, I.4,
//! I.5; Foundation §4.11.5–4.11.6, §4.16.5–4.16.7, §16.1, §16.6; slice WS-A9.3).
//!
//! A transaction-local grant is a borrow of class `GrantClass::TransactionLocal(attempt)`: it
//! belongs to one attempt, establishes real access exclusion for its lifetime, and is no
//! externally published authority operation (§4.11.6). M5 builds the mechanism around it — what
//! an external operation does when it meets one — and M6's closed children establish such grants
//! (F.2(a): their rows are stage 6); until then the grant API of this module gives them to a live
//! attempt for the Rust harness (`mt-conformance/tests/tx_grants.rs`).
//!
//! - **Granting** ([`Interpreter::establish_local_grant`]): the compound acceptance of ADR-018
//!   B.3 for one request of class `TransactionLocal(attempt)` held by the attempt's process
//!   (`Holder::Attempt`): validated in §4.15.3's order — an independent reason refuses first —,
//!   then against the transaction-local grants of other attempts and F.3's fairness flags
//!   ([`LocalGrantRefusal`], [`LocalConflict`]), reserved, installed inside a world stop that
//!   sets a storage's marks and flushes every cache in the same round, accepted, and recorded in
//!   the attempt (`Attempt::local_grants`). The grant is not added to the holder's authority
//!   context: the family's own accesses under its transaction-local grants are M6's (F.3: "the
//!   accepted plan rules").
//! - **Returning** (`Interpreter::return_local_grants`): at every end of the attempt — the
//!   commit returns them before it locks anything (B.5 step 1), the rollback of a retry, an
//!   abort, a cancellation and a fatal end returns them (B.6 step 2) — each through
//!   `Interpreter::return_lease`, allocation-free, waking the processes that wait for it.
//! - **The verdict and the wait**: an external operation that is otherwise authorized and meets
//!   only another attempt's transaction-local grant gets `Coordinate(lease)` from the authority
//!   tables (`mt_authority::AccessFault::Coordinate`, `Denied::Wait`, `SharedVerdict::Coordinate`,
//!   `Lent::Local`, `GrantRefusal::local`) and waits — never `OwnershipError`,
//!   `AccessSuspended` or `BorrowConflict` (§4.16.6). A bytecode access parks under a
//!   `NativeKind::ReExecute` frame (`Interpreter::wait_for_local_grant`,
//!   `Interpreter::step_re_execute`), a primitive and an establishment through their `Resend`
//!   frame (`Interpreter::park_on_local_grant`) — each on the grant's lease queue
//!   (`WaitReason::Access`, a managed wait and a cancellation point) —, and a `SharedStorage`
//!   access in the storage's FIFO (`mt_facilities::shared`), whose baton rule applies. A woken
//!   operation executes again from its start, so nothing validated before the suspension is
//!   reused ("Revalidation after suspension").
//! - **Another attempt** that meets a transaction-local grant retries through its own conflict
//!   handling (§4.16.6 option 3; B.9): rolled back, it waits at its retry point for the grant's
//!   return (`RetryWait::Lease`, `Interpreter::retry_wait_local`), holding nothing.
//! - **Fairness** (§4.16.6 "Progress"): an external waiter sets the grant entry's
//!   `pending_external` flag, and a storage's waiters its `PENDING_EXTERNAL` bit, which outlives
//!   the grant until they have performed; establishing a conflicting transaction-local grant then
//!   fails inside the establishing attempt as an internal conflict — the attempt retries,
//!   returning its grants, and its retry waits until the flag clears (`RetryWait::Lease` or
//!   `RetryWait::Pending`). No attempt waits while it holds a grant, so the coordination forms
//!   no wait cycle.
//! - **Diagnostics** (I.4; §4.16.7): such a wait is an `#access` edge to the granting attempt's
//!   process (`mt_authority::AuthorityTables::access_dependency`), reported only as
//!   implementation diagnostics; the ordinary inspection (`OwnedRegion grants`) omits
//!   transaction-local grants.
//!
//! [`SessionQueues`] is the session's `mt_process::AccessExit`, through which every wait frame's
//! drop hook leaves its registration: an `AccessWait` frame's ticket (I.2, the baton), a boundary
//! frame's retry registration (I.3, F.3) and a `ReExecute` frame's lease registration.

use std::sync::Arc;

use mt_authority::shared as cells;
use mt_authority::{
    AuthorityContext, Coverage, GrantRefusal, GrantRequest, LocalConflict, SharedTables,
    mark_pending_external,
};
use mt_core::{AccessWaitIdx, LeaseIdx, Oop, Pid};
use mt_heap::{Heap, SharedHeap};
use mt_ledger::{GrantClass, Holder, Issuer, LeaseInit, LeaseKind, Plan};
use mt_process::{
    Attempt, Marker, NativeKind, PendingKey, Process, ReExecuteWait, RetryWait, WaitReason,
};
use mt_sched::Scheduler;

use crate::primitives::PrimResult;
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

/// The queue index of a park whose grant returned before the wait could be registered (ADR-019
/// F.3): it names no queue, so the diagnostics find no dependency; the process woke itself
/// before parking, and the scheduler's `wake_pending` re-runs it at once.
const NO_QUEUE: AccessWaitIdx = AccessWaitIdx::new(u32::MAX, u32::MAX);

/// Why [`Interpreter::establish_local_grant`] established nothing (ADR-019 F.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalGrantRefusal {
    /// The holder runs in no attempt: a transaction-local grant belongs to one.
    NotInAttempt,
    /// The footprint argument is no `FootprintDescriptor`.
    NotAFootprint,
    /// The ledger has no lease record left (`--ledger-leases`).
    Exhausted,
    /// The authority tables refused, in §4.15.3's order: an independent reason (`OwnershipError`,
    /// `InvalidFootprint`, `BorrowConflict`), or — `GrantRefusal::local` set — only
    /// transaction-local grants of other attempts or F.3's fairness flags stand in the way, an
    /// internal conflict of the establishing attempt ([`LocalGrantRefusal::retry_wait`]).
    Refused(GrantRefusal),
}

impl LocalGrantRefusal {
    /// The retry an internal conflict asks of the establishing attempt (ADR-019 F.3; §4.16.6
    /// option 3): what its retry point waits for — the conflicting or flagged grant's return, or
    /// the storage's pending external state to clear —; `None` for a refusal that is no internal
    /// conflict.
    pub fn retry_wait(self) -> Option<RetryWait> {
        match self {
            LocalGrantRefusal::Refused(GrantRefusal {
                local: Some(conflict),
                ..
            }) => Some(retry_wait_for(conflict)),
            _ => None,
        }
    }
}

/// What the retry point of an attempt that met `conflict` waits for (ADR-019 F.3).
pub fn retry_wait_for(conflict: LocalConflict) -> RetryWait {
    match conflict {
        LocalConflict::Grant(lease) | LocalConflict::Pending(lease) => RetryWait::Lease { lease },
        LocalConflict::PendingStorage(storage) => RetryWait::Pending {
            key: PendingKey::Storage(storage),
        },
    }
}

impl Interpreter {
    /// **The grant API for a live attempt** (ADR-019 F.3, F.2(a); ADR-018 B.3; §4.16.5; slice
    /// WS-A9.3): establishes a transaction-local grant of `kind` — exclusive or read-only — over
    /// the footprint `footprint` (a `FootprintDescriptor`) for the attempt `holder` runs, which
    /// holds it (`Holder::Attempt`, `holder_pid` its process), issued by `issuer` — the holder's
    /// own context when `None`, as M6's collection machinery will issue its children's grants;
    /// M5's Rust harness names the footprint's owner or manager when the attempt is not it.
    ///
    /// The steps are B.3's for one request: the validation of `validate_grants` without effect —
    /// the issuer's authority, the footprint's validity, the live grants: an ordinary grant or a
    /// grant of the attempt's own that conflicts is `BorrowConflict`, an independent reason;
    /// another attempt's conflicting transaction-local grant, another attempt's flagged grant
    /// over the footprint or a storage pending external is an internal conflict
    /// ([`LocalGrantRefusal::Refused`] with `GrantRefusal::local` set, whose
    /// [`retry_wait`](LocalGrantRefusal::retry_wait) the caller hands to `retry_attempt`) —, the
    /// reservation of a lease record and of the tables' capacity, then the acceptance inside a
    /// world stop, with `holder` and this interpreter lent: validated once more under the write
    /// lock and installed, a storage's marks set (ADR-018 B.5), and the caches of every parked
    /// process flushed in the same round — every running one flushed at its safepoint as the
    /// world stopped —, so no verdict cached before the grant survives it. The ledger record is
    /// accepted afterwards, the lease recorded in `Attempt::local_grants` and the holder's caches
    /// flushed. The holder's own authority context does not gain the lease: the family's
    /// accesses under it are M6's.
    ///
    /// `holder` is the attempt's process in hand: in M6 the attempt's own step; in the harness a
    /// process its host took out of its slot while it waits inside its attempt. The world stop is
    /// a GC point: the request's oops are rooted across it. Allocates (outside settlement).
    pub fn establish_local_grant(
        &mut self,
        heap: &mut Heap,
        holder: &mut Process,
        issuer: Option<&AuthorityContext>,
        kind: LeaseKind,
        footprint: Oop,
    ) -> Result<LeaseIdx, LocalGrantRefusal> {
        let Some(attempt) = holder.attempt.as_ref().map(|a| a.id) else {
            return Err(LocalGrantRefusal::NotInAttempt);
        };
        let Some(coverage) = self.footprint_coverage(heap, footprint) else {
            return Err(LocalGrantRefusal::NotAFootprint);
        };
        let issuer = issuer.cloned().unwrap_or_else(|| holder.authority.clone());
        let class = GrantClass::TransactionLocal(attempt);
        let mut requests = [GrantRequest {
            kind,
            class,
            delegation: mt_authority::Delegation::None,
            footprint: coverage.footprint,
            region: coverage.region,
            coverage: coverage.coverage,
            holder: Pid(holder.pid),
            parent: None,
            manager: coverage.manager == Some(issuer.pid),
        }];
        self.validate_borrows(&issuer, &mut requests)
            .verdict
            .map_err(LocalGrantRefusal::Refused)?;
        let ledger = Arc::clone(&self.ledger);
        let Ok(mut reservation) = ledger.reserve(Plan {
            leases: 1,
            ..Plan::default()
        }) else {
            return Err(LocalGrantRefusal::Exhausted);
        };
        self.reserve_borrows(&requests);
        let leases = &reservation.lease_indices()[..1];
        let lease = leases[0];
        // The acceptance inside a world stop (B.3 step 4, B.5; J.6's in-round flush): the
        // request's oops ride in the scratch holder across the wait to lead it.
        let mark = self.scratch.len();
        for request in requests.iter_mut() {
            request.trace(&mut |oop| self.scratch.push(*oop));
        }
        let stop = self.stop_world(heap, holder);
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
            let installed = tables.install_grants(&issuer, &mut requests, leases);
            if installed.is_ok()
                && let Coverage::SharedCells { storage } = requests[0].coverage
            {
                if kind == LeaseKind::Exclusive {
                    let saved = cells::grant_exclusive(&stop, storage, lease.slot);
                    tables.set_saved_version(lease, saved);
                } else {
                    cells::grant_read_only(&stop, storage);
                }
            }
            installed
        };
        if installed.is_ok() {
            self.sched.flush_parked_caches();
        }
        drop(stop);
        installed.map_err(LocalGrantRefusal::Refused)?;
        let request = &requests[0];
        let accepted = ledger.accept_lease(
            &mut reservation,
            LeaseInit {
                kind,
                class,
                holder: Holder::Attempt(attempt),
                holder_pid: Pid(holder.pid),
                issuer: match request.parent {
                    Some(parent) => Issuer::Lease(parent),
                    None => Issuer::Owner {
                        pid: Pid(issuer.pid),
                        actor: issuer.actor,
                    },
                },
                footprint: request.footprint.0,
                destination: request.region.map_or(u32::MAX, |r| r.0),
                delegable: true,
                parent: request.parent,
                sequential: false,
            },
        );
        drop(reservation);
        debug_assert_eq!(accepted, lease, "the reservation's pre-assigned index");
        if let Some(record) = holder.attempt.as_deref_mut() {
            record.local_grants.push(accepted);
        }
        holder.authority.flush();
        Ok(accepted)
    }

    /// Returns every transaction-local grant `attempt` holds (ADR-019 F.3, B.5 step 1, B.6 step
    /// 2; §4.11.6: "Every such grant must end before the enclosing outer transaction publishes
    /// successfully or delivers an outcome across its abort boundary"): each with the leases
    /// delegated beneath it, descendant-first, through `return_lease` — the grant removed and a
    /// storage's marks restored in one step under the tables' lock, the processes waiting for it
    /// woken (its lease queue's, a storage's FIFO head and retry waiters) —, allocation-free and
    /// without a world stop, so the rollback and the commit may call it. The executions that use
    /// the grants have settled first: in M5 the attempt's own frames, which a retry and an abort
    /// drop before the rollback (M6's closed children before their parent's return). Answers how
    /// many leases returned.
    pub(crate) fn return_local_grants(&self, attempt: &mut Attempt) -> usize {
        if attempt.local_grants.is_empty() {
            return 0;
        }
        let leases = std::mem::take(&mut attempt.local_grants);
        leases
            .iter()
            .map(|&lease| self.return_lease_tree(lease))
            .sum()
    }

    /// A bytecode access of `process` excluded only by another attempt's transaction-local grant
    /// `lease` (ADR-019 F.3, A.5; §4.16.6; the barrier's `Denied::Wait`), its frame's `pc` left at
    /// the instruction. Inside an attempt (`M::IN_ATTEMPT`) the attempt retries and waits at its
    /// retry point for the grant's return (`RetryWait::Lease`; §4.16.6 option 3). Outside one the
    /// process registers in the grant's lease queue — setting the grant's fairness flag — under
    /// the write lock a return takes, pushes a `ReExecute` frame over a fresh `nil` receiver slot
    /// and parks on `WaitReason::Access`, a managed wait and a cancellation point; when the grant
    /// returned meanwhile there is nothing to wait for and the instruction executes again at once
    /// (`Step::Continue`). Never a refusal: the external execution sees no `OwnershipError`.
    #[cold]
    #[inline(never)]
    pub(crate) fn wait_for_local_grant<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
    ) -> Step {
        if M::IN_ATTEMPT && process.attempt.is_some() {
            return self.retry_attempt(heap, process, RetryWait::Lease { lease });
        }
        let registered = self
            .authority
            .write()
            .register_local_wait(lease, Pid(process.pid), true);
        let Some(queue) = registered else {
            return Step::Continue;
        };
        SessionQueues::install(self, heap, process);
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Lease(lease),
            },
            Marker::RuntimeCleanup,
            nil,
        );
        Step::Parked(WaitReason::Access(queue))
    }

    /// The step of a `ReExecute` frame at `index`, on top (ADR-019 F.3, A.4): the safepoint
    /// first — a cancellation requested while the access waited is delivered here, and the
    /// unwind's pass over the frame leaves its registration (its drop hook), so the access stays
    /// unperformed (§4.16.6: "cancellation accepted before the operation's acceptance or
    /// linearization leaves that operation unperformed") —; then the frame goes with its fresh
    /// receiver slot and its registration, and the instruction below, whose `pc` was left at it,
    /// executes again from its start in the next step: every check it makes is made afresh
    /// ("Revalidation after suspension"), and it waits again should a transaction-local grant
    /// still exclude it.
    #[cold]
    #[inline(never)]
    pub(crate) fn step_re_execute(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Step {
        if let Some(step) = crate::exec::safepoint(self, heap, process) {
            process.last_wait = None;
            return step;
        }
        let frame = process.frames[index];
        if process.pop_frame().is_none() {
            return Step::Error(VmError::NotRunnable);
        }
        process.stack.truncate(frame.receiver_slot());
        Step::Continue
    }

    /// A primitive's or an establishment's operation excluded only by another attempt's
    /// transaction-local grant `lease` (ADR-019 F.3; §4.16.6: "ordinary managed reads and
    /// writes", "reflective and managed native accesses", "establishment of another borrow",
    /// "registration, unregistration, or structural modification"): before any effect, with its
    /// receiver and arguments in place. Inside an attempt the attempt retries and waits at its
    /// retry point for the grant's return. Outside one the process registers in the grant's lease
    /// queue — setting the grant's fairness flag — under the write lock a return takes, and the
    /// primitive parks (`PrimResult::Park(WaitReason::Access)`, a managed wait and a cancellation
    /// point): the send's `Resend` frame re-issues it when the grant returns, so it validates
    /// everything again (an establishment from B.3's step 1). When the grant returned meanwhile
    /// the process wakes itself before it parks, so the re-issue follows at once. A cancellation
    /// delivered at the `Resend` frame leaves the registration behind until the grant's return
    /// takes it, a harmless spurious wake (ADR-011 B.2).
    #[cold]
    #[inline(never)]
    pub(crate) fn park_on_local_grant(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
    ) -> PrimResult {
        if process.attempt.is_some() {
            return PrimResult::Control(self.retry_attempt(
                heap,
                process,
                RetryWait::Lease { lease },
            ));
        }
        let registered = self
            .authority
            .write()
            .register_local_wait(lease, Pid(process.pid), true);
        let queue = registered.unwrap_or_else(|| {
            self.sched.wake(Pid(process.pid));
            NO_QUEUE
        });
        PrimResult::Park(WaitReason::Access(queue))
    }

    /// The retry point's wait of a transaction that met a transaction-local grant (ADR-019 F.3,
    /// B.6 step 3; `RetryWait::Lease` and `RetryWait::Pending`), outside any attempt, each time
    /// the boundary frame is stepped in its `Retry` phase after the backoff: `Some(reason)` to park
    /// on — registered in the grant's lease queue while the grant lives, or among the storage's
    /// pending waiters while it is pending external, under the write lock the end of the wait
    /// takes, so no wake is lost —, `None` when there is nothing left to wait for and the next
    /// attempt begins. An attempt's registration sets no fairness flag. A cancellation request
    /// wakes the parked process too: the retry point delivers it, and the frame's drop hook
    /// leaves the registration.
    pub(crate) fn retry_wait_local(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        wait: RetryWait,
    ) -> Option<WaitReason> {
        let pid = Pid(process.pid);
        let queue = match wait {
            RetryWait::Lease { lease } => self
                .authority
                .write()
                .register_local_wait(lease, pid, false),
            RetryWait::Pending {
                key: PendingKey::Storage(storage),
            } => self.authority.write().register_pending_wait(storage, pid),
            // ADR-020 I.5: a footprint's pending count arrives with WS-A10.1; nothing waits on
            // one before it.
            RetryWait::Pending {
                key: PendingKey::Footprint(_),
            }
            | RetryWait::None
            | RetryWait::Grants { .. } => None,
        }?;
        SessionQueues::install(self, heap, process);
        Some(WaitReason::Access(queue))
    }
}

/// The session's access queues as a waiting process's frames reach them when they leave the
/// stack (ADR-019 I.2, I.3, F.3; `mt_process::AccessExit`): the authority tables, whose lock the
/// queues are behind, the scheduler that wakes the next head and the attempts waiting for a
/// storage's pending external state to clear, and the shared heap, whose storage `STATE` word
/// mirrors that state (`PENDING_EXTERNAL`). Installed in a process by the first wait that
/// registers it — a queued access (`mt_facilities::shared`), a retry point's wait, a bytecode's
/// park — and kept until its process settles.
pub struct SessionQueues {
    tables: Arc<SharedTables>,
    sched: Arc<Scheduler>,
    heap: Arc<SharedHeap>,
}

impl SessionQueues {
    /// Installs the session's queues as `process`'s `AccessExit`, unless one is installed
    /// already.
    pub fn install(interp: &Interpreter, heap: &Heap, process: &mut Process) {
        if process.access_exit.is_none() {
            process.access_exit = Some(Arc::new(SessionQueues {
                tables: Arc::clone(&interp.authority),
                sched: Arc::clone(&interp.sched),
                heap: Arc::clone(heap.shared()),
            }));
        }
    }
}

impl std::fmt::Debug for SessionQueues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionQueues").finish_non_exhaustive()
    }
}

impl mt_process::AccessExit for SessionQueues {
    /// The ticket leaves under the tables' write lock — when it was the storage's last local
    /// ticket the storage's `PENDING_EXTERNAL` bit clears in the same step (F.3) —, and the next
    /// head, if the leaving ticket was the head, and the attempts that waited for the pending
    /// state to clear are woken after the lock is released. Allocation-free: a settlement runs
    /// it.
    fn leave(&self, queue: AccessWaitIdx, ticket: u64) {
        let _zone = mt_core::NoAllocZone::enter();
        let mut left = {
            let mut tables = self.tables.write();
            let left = tables.leave_access_queue(queue, ticket);
            if let Some((storage, _)) = &left.cleared {
                mark_pending_external(&self.heap, *storage, false);
            }
            left
        };
        if let Some(pid) = left.next {
            self.sched.wake(pid);
        }
        if let Some((_, waiters)) = left.cleared.as_mut() {
            self.sched.wake_all(waiters);
        }
    }

    /// The registration leaves under the tables' write lock; nobody is woken, a retry waiter
    /// holding no turn (ADR-019 I.3). Allocation-free.
    fn leave_retry(&self, storage: Oop, pid: Pid) {
        let _zone = mt_core::NoAllocZone::enter();
        self.tables.write().leave_retry_wait(storage, pid);
    }

    /// The registration in a lease queue leaves under the tables' write lock (ADR-019 F.3);
    /// nobody is woken. Allocation-free.
    fn leave_lease(&self, lease: LeaseIdx, pid: Pid) {
        let _zone = mt_core::NoAllocZone::enter();
        self.tables.write().leave_local_wait(lease, pid);
    }
}
