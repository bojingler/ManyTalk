//! Transaction-local grants and the executions that meet them (ADR-019 F.3, A.5, I.4, I.5;
//! ADR-020 I.1, I.3–I.5, I.7, D.3; Foundation §4.11.5–4.11.6, §4.16.5–4.16.7, §16.1, §16.6, §20.13;
//! slices WS-A9.3, WS-A10.1 and WS-A10.2).
//!
//! A transaction-local grant is a borrow of class `GrantClass::TransactionLocal(age)`: it belongs
//! to one transaction, named by its age (ADR-020 A.1, I.1), establishes real access exclusion for
//! its lifetime, and is no externally published authority operation (§4.11.6). M5 built the
//! mechanism around it — what an external operation does when it meets one —; M6's closed children
//! establish such grants through their plans (WS-A10.2, `plans`' module documentation), held by
//! the invocations, and return them at the members' establishments
//! (`Interpreter::return_member_grants`, `Interpreter::return_operation_grants`; ADR-020 I.6);
//! the grant API of this module still gives them to a live attempt for the Rust harness
//! (`mt-conformance/tests/tx_grants.rs`).
//!
//! - **Granting** ([`Interpreter::establish_local_grant`]): the compound acceptance of ADR-018
//!   B.3 for one request of class `TransactionLocal(age)` held by the attempt's process
//!   (`Holder::Attempt`): validated in §4.15.3's order — an independent reason refuses first —,
//!   then against the transaction-local grants of other transactions, the family's own grants
//!   and the pending counts ([`LocalGrantRefusal`], [`LocalConflict`]), reserved, installed inside
//!   a world stop that sets a storage's mark — the local form, which leaves the orecs `Unlocked`
//!   (I.3) — and flushes every cache in the same round, advancing the shared epoch for a shared
//!   region's footprint (I.7), accepted, and recorded in the attempt (`Attempt::local_grants`).
//!   The grant is not added to the holder's authority context: a member's lease enters its
//!   context at materialisation (WS-F4.1); the harness's `Holder::Attempt` lease stays the
//!   harness's, and its holder meets its own grant as a family member does.
//! - **Returning** (`Interpreter::return_local_grants`): at every end of the attempt — the
//!   commit returns them before it locks anything (B.5 step 1), the rollback of a retry, an
//!   abort, a cancellation and a fatal end returns them (B.6 step 2) — each through
//!   `Interpreter::return_lease`, allocation-free, waking the processes that wait for it; a
//!   storage's local exclusive mark is cleared without a version change (I.3).
//! - **The verdicts** (ADR-020 I.1): the holder and its delegates are admitted by the lease in
//!   their context; another execution of the same transaction — the context's family,
//!   `AuthorityContext::family`, which an attempt's entry sets and its exit and rollback clear —
//!   meets `OwnershipError`, never `AccessSuspended`; an external execution that is otherwise
//!   authorized gets `Coordinate(lease)` from the authority tables
//!   (`mt_authority::AccessFault::Coordinate`, `Denied::Wait`, `SharedVerdict::Coordinate`,
//!   `Lent::Local`, `GrantRefusal::local`) and waits — never `OwnershipError`, `AccessSuspended`
//!   or `BorrowConflict` (§4.16.6). A bytecode access parks under a `NativeKind::ReExecute`
//!   frame (`Interpreter::wait_for_local_grant`, `Interpreter::step_re_execute`), a primitive and
//!   an establishment through their `Resend` frame (`Interpreter::park_on_local_grant`) — each on
//!   the grant's lease queue (`WaitReason::Access`, a managed wait and a cancellation point) —,
//!   and a `SharedStorage` access in the storage's queue (`mt_facilities::shared`), whose baton
//!   rule applies. A woken operation executes again from its start, so nothing validated before
//!   the suspension is reused ("Revalidation after suspension").
//! - **Another transaction** that meets a transaction-local grant retries through its own
//!   conflict handling (§4.16.6 option 3; B.9; ADR-020 I.4): rolled back, it waits at its retry
//!   point for the grant's return (`RetryWait::Lease`, `Interpreter::retry_wait_local`), holding
//!   nothing.
//! - **Fairness** (ADR-020 I.5; D35, question 5): every wait registers in the **pending count**
//!   of the grant's footprint (`mt_authority::PendingKey`) — an ordinary waiter
//!   ([`Process::pending`]) until its re-executed operation has its verdict — performed, or
//!   refused for an independent reason —, or it is cancelled or ends; a doomed transaction with
//!   its age until the transaction ends —, and a transaction-local establishment over a footprint
//!   a count holds back (an ordinary waiter's, an older transaction's) retries and waits for the
//!   count (`RetryWait::Pending`). The `ReExecute` frame pops before the instruction re-executes,
//!   so its exit would release a registration one step too early: `Interpreter::step_re_execute`
//!   runs the instruction itself, and the `Resend` frame's re-issued send ends the same way
//!   (`Interpreter::after_reissue`). An operation without a verdict after that keeps its
//!   registration and is issued once more: one that waits again, and one whose grant returned
//!   between its look and its registration. No transaction waits while it holds a grant, and a
//!   wait on a count goes from a younger transaction to an older one or to an ordinary waiter, so
//!   the coordination forms no wait cycle.
//! - **The witness** (ADR-020 D.3; D35, question 10): every verdict path answers its decider,
//!   and a closed child's record — a member's — records each verdict its evaluation depends on
//!   ([`record_verdict`]): the barrier's slow path through the attempt's mode
//!   (`transactions::AttemptAccess`) — a primitive's resolution too ([`resolve_object_of`]) —, a
//!   storage's verdicts (`mt_facilities::shared`), a plan's
//!   ([`Interpreter::validate_borrows_recorded`]). An outer attempt records nothing: it has no
//!   predecessors (§20.14).
//! - **Diagnostics** (I.4; §4.16.7): such a wait is an `#access` edge to the granting attempt's
//!   process (`mt_authority::AuthorityTables::access_dependency`), and a wait for a count one to
//!   the waiter it waits behind, reported only as implementation diagnostics; the ordinary
//!   inspection (`OwnedRegion grants`) omits transaction-local grants.
//!
//! [`SessionQueues`] is the session's `mt_process::AccessExit`, through which every wait frame's
//! drop hook leaves its registration: an `AccessWait` frame's ticket (I.2, the baton), a boundary
//! frame's retry registration (I.3, F.3) or count wait (ADR-020 I.5), a `ReExecute` frame's lease
//! registration, and a process's pending registrations.

use std::sync::Arc;

use mt_authority::tm::{VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};
use mt_authority::{
    AuthorityContext, AwaitGrant, AwaitedGrant, GrantRefusal, GrantRequest, LocalConflict,
    PendingKey, PendingRegrant, PendingWaiter, Released, SharedCell, SharedTables, SuspendedAccess,
    mark_pending_external,
};
use mt_core::{AccessWaitIdx, AttemptId, LeaseIdx, Oop, Pid};
use mt_heap::{Heap, SharedHeap};
use mt_ledger::{GrantClass, Holder, Issuer, LeaseInit, LeaseKind, Plan, WaitList};
use mt_process::{
    Attempt, FrameKind, Marker, NativeKind, Process, ReExecuteWait, RetryWait, WaitReason,
};
use mt_sched::Scheduler;

use crate::primitives::PrimResult;
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

/// The queue index of a park whose grant returned before the wait could be registered (ADR-019
/// F.3): it names no queue, so the diagnostics find no dependency; the process woke itself
/// before parking, and the scheduler's `wake_pending` re-runs it at once.
const NO_QUEUE: AccessWaitIdx = AccessWaitIdx::new(u32::MAX, u32::MAX);

/// Records `entry` in the witness of `attempt` when the record carries one (ADR-020 D.3; D35,
/// question 10): a closed child's — a family member's record (B.3), its open layers recording into
/// it —, whose establishment checks the verdicts a preceding position decided (D.2 item 3). An
/// outer attempt has no predecessors (§20.14) and keeps none: its witness stays one null word. A
/// duplicate is dropped by the log's filter. May allocate the log's box at its first record (the
/// slow path's, never a settlement's).
pub fn record_verdict(attempt: &mut Attempt, entry: VerdictEntry) {
    if attempt.member.is_some() {
        attempt.witness.record_verdict(entry);
    }
}

/// Whether a verdict decided by `decider` must wait for the turn of the candidate `attempt` runs
/// as (ADR-020 J.3, D.3; D35, question 10; slice WS-F4.2): the record is a family member's linked
/// as a `MemberMode::Candidate`, and `decider` is the transaction-local grant of a position that
/// precedes it in the transaction's logical order (`TxFamily::precedes`: earlier in its own
/// family, or in an enclosing one its family hangs under). Its actual entry state E_i has that
/// grant returned, so the verdict there would differ: the candidate parks for its turn before the
/// verdict reaches its evaluation and records none (`mt_authority::AccessMode::awaits_turn`, the
/// barrier's slow path; the `SharedStorage` accesses). A head never waits: its predecessors' grants
/// returned before it started. D.2's item 3 holds the rule honest at the establishment.
pub fn awaits_turn(attempt: &Attempt, decider: mt_authority::tm::Decider) -> bool {
    let mt_authority::tm::Decider::Position { scope, position } = decider else {
        return false;
    };
    attempt.member.as_ref().is_some_and(|link| {
        link.mode == mt_process::MemberMode::Candidate
            && link.family.precedes(scope, position, link.position)
    })
}

/// [`awaits_turn`] for the attempt `process` runs, if any.
pub fn process_awaits_turn(process: &Process, decider: mt_authority::tm::Decider) -> bool {
    process
        .attempt
        .as_deref()
        .is_some_and(|attempt| awaits_turn(attempt, decider))
}

/// [`record_verdict`] into the attempt `process` runs, if any.
pub fn record_verdict_of(process: &mut Process, entry: VerdictEntry) {
    if let Some(attempt) = process.attempt.as_deref_mut() {
        record_verdict(attempt, entry);
    }
}

/// `mt_authority::resolve_object` for a primitive `process` runs (ADR-020 D.3: the barrier's
/// slow path on a miss): through the mode of the attempt it runs, if any
/// (`transactions::AttemptAccess`), so the verdict a miss takes reaches a closed child's witness
/// ([`record_verdict`]); outside an attempt, and in an outer one, exactly `resolve_object`.
pub fn resolve_object_of(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
    op: mt_authority::Access,
) -> Result<mt_authority::Resolution, mt_authority::AccessFault> {
    // ADR-022 C.4 (slice WS-L1.1): a speculative attempt's shell resolves through the guarded
    // dispatch — tag 1 and its own chunks —, never the tables' slow path.
    let shell = process.kind.is_shell();
    let Process {
        attempt, authority, ..
    } = process;
    if shell {
        return mt_authority::resolve_object_in(
            &mut <crate::transactions::Speculative as Mode>::access(attempt),
            &interp.authority,
            authority,
            heap,
            oop,
            op,
        );
    }
    mt_authority::resolve_object_in(
        &mut <crate::transactions::InAttempt as Mode>::access(attempt),
        &interp.authority,
        authority,
        heap,
        oop,
        op,
    )
}

/// What [`resolve_object_of`] answers where the runtime describes a failure of `process`, or looks at an object of its own
/// for a report: access is judged at this moment (§19.11.5), inside a waiting-access selection as outside one (§4.14.5
/// "Limits"). So what a loan suspends is refused and not waited for, and an attempt records what the refusal rests on
/// as everywhere (§4.14.2).
pub fn resolve_at_once(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
    op: mt_authority::Access,
) -> Result<mt_authority::Resolution, mt_authority::AccessFault> {
    let awaits = process.authority.awaits.take();
    let answer = mt_authority::judged_at_once(|| resolve_object_of(interp, heap, process, oop, op));
    process.authority.awaits = awaits;
    answer
}

/// Asks once more for `oop`, to which `process` was admitted for `op` before a point at which its worker
/// may have stopped: an allocation, a wait, a stop of its own. `oop` is the object read anew, since a
/// collection may have moved it. A loan over a shared region appears in a stop of the world, so the
/// verdict before says nothing any more; what the object holds, its tag and its length too, is read after
/// this one (ADR-018's amendment "what a verdict rests on once the lock is released", point 2). A
/// refusal is answered as the first question's, after the primitive has given back what it has charged.
///
/// An object that is not shared is not asked for: its loans are the process's own, or keep others from
/// lending what it has borrowed.
pub fn resolve_again(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
    op: mt_authority::Access,
) -> Result<(), mt_authority::AccessFault> {
    if !mt_authority::shares(&interp.authority, heap, oop) {
        return Ok(());
    }
    resolve_object_of(interp, heap, process, oop, op).map(|_| ())
}

impl Interpreter {
    /// A refusal is about to reach the program (§4.14.2, §16.3; ADR-019's amendment "Refusals and
    /// grants in an attempt's view"): the attempt `process` runs records what it rests on, `ground`,
    /// taken with the verdict under one lock of the tables. `None` to signal it; otherwise the
    /// attempt's retry, when no view holds the refusal beside what the attempt has read. Nothing
    /// outside a transaction, whose refusals stand by themselves.
    pub fn place_refusal(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        ground: &mt_authority::Ground,
    ) -> Option<crate::PrimResult> {
        place(self, heap, process, ground)
            .err()
            .map(|conflict| self.retry_for(heap, process, conflict))
    }

    /// The retry of the attempt `process` runs, for `conflict`, as a primitive's answer.
    pub(crate) fn retry_for(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        conflict: mt_authority::tm::Conflict,
    ) -> crate::PrimResult {
        crate::PrimResult::Control(self.retry_attempt_for(
            heap,
            process,
            mt_process::RetryWait::None,
            Some(conflict),
        ))
    }
}

/// [`Interpreter::place_refusal`] answering the conflict, for a caller that makes no answer of a
/// primitive itself.
pub(crate) fn place(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    ground: &mt_authority::Ground,
) -> Result<(), mt_authority::tm::Conflict> {
    mt_authority::AccessMode::refused_on(
        &mut <crate::transactions::InAttempt as Mode>::access(&mut process.attempt),
        &interp.authority,
        heap,
        ground,
    )
}

/// Why [`Interpreter::establish_local_grant`] established nothing (ADR-019 F.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalGrantRefusal {
    /// The holder runs in no attempt: a transaction-local grant belongs to one.
    NotInAttempt,
    /// The footprint argument is no `FootprintDescriptor`, or that of a shared storage whose
    /// registration or manager has ended, so that it names no storage any more.
    NotAFootprint,
    /// The ledger has no lease record left (`--ledger-leases`).
    Exhausted,
    /// The authority tables refused, in §4.15.3's and ADR-020 D.3's order: an independent reason
    /// (`OwnershipError`, `InvalidFootprint`, `BorrowConflict`); — `GrantRefusal::local` set —
    /// only transaction-local grants of other transactions, an internal conflict of the
    /// establishing attempt ([`LocalGrantRefusal::retry_wait`]); a grant of its own transaction
    /// (`OwnershipError`, ADR-020 I.1); or — `GrantRefusal::local` set — a pending count the
    /// transaction does not outrank (I.5), an internal conflict too.
    Refused(GrantRefusal),
}

impl LocalGrantRefusal {
    /// The retry an internal conflict asks of the establishing attempt (ADR-019 F.3; ADR-020 I.5;
    /// §4.16.6 option 3): what its retry point waits for — the conflicting grant's return, or a
    /// pending count to stop holding it back —; `None` for a refusal that is no internal conflict.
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

/// What the retry point of an attempt that met `conflict` waits for (ADR-019 F.3; ADR-020 I.5).
pub fn retry_wait_for(conflict: LocalConflict) -> RetryWait {
    match conflict {
        LocalConflict::Grant(lease) => RetryWait::Lease { lease },
        LocalConflict::Pending(key, footprint) => RetryWait::Pending { key, footprint },
    }
}

/// Records the verdict `decided` of a plan's validation over `requests` in the witness of the
/// attempt `process` runs, when it is a closed child's (ADR-020 D.3: "a nested admission's plan
/// checks and establishments"): one entry per request admitted, or the refused request's, each
/// with the plan's decider ([`Interpreter::validate_borrows_recorded`]; a transactional admission's
/// validation, slice WS-A10.2). Nothing for an outer attempt or outside one.
pub fn record_plan_verdict(
    process: &mut Process,
    requests: &[GrantRequest],
    decided: mt_authority::tm::Decided<Result<(), GrantRefusal>>,
) {
    if process
        .attempt
        .as_deref()
        .is_some_and(|attempt| attempt.member.is_some())
    {
        for entry in plan_entries(requests, decided) {
            record_verdict_of(process, entry);
        }
    }
}

/// The verdict entries of a plan's validation (ADR-020 D.3): one per request admitted — an
/// establishment of its kind over its footprint —, or the refused request's with the refusal's
/// category, each with the plan's decider.
fn plan_entries(
    requests: &[GrantRequest],
    decided: mt_authority::tm::Decided<Result<(), GrantRefusal>>,
) -> impl Iterator<Item = VerdictEntry> + '_ {
    let refused = decided.verdict.err();
    requests
        .iter()
        .enumerate()
        .filter(move |(i, _)| refused.is_none_or(|r| r.request == *i))
        .map(move |(_, request)| VerdictEntry {
            subject: VerdictSubject::Footprint(request.footprint),
            op: VerdictOp::Establish(request.kind),
            verdict: match refused {
                None => VerdictOutcome::Admitted,
                Some(refusal) => VerdictOutcome::Refused(refusal.category),
            },
            decider: decided.decider,
        })
}

impl Interpreter {
    /// **The grant API for a live attempt** (ADR-019 F.3, F.2(a); ADR-018 B.3; ADR-020 I.1, I.3,
    /// I.7; §4.16.5; slices WS-A9.3, WS-A10.1): establishes a transaction-local grant of `kind` —
    /// exclusive or read-only — over the footprint `footprint` (a `FootprintDescriptor`) for the
    /// attempt `holder` runs, which holds it (`Holder::Attempt`, `holder_pid` its process), of the
    /// class `TransactionLocal(age)` of the attempt's transaction (ADR-020 A.1), issued by
    /// `issuer` — the holder's own context when `None`, as a member issues a nested plan; M5's
    /// Rust harness names the footprint's owner or manager when the attempt is not it.
    ///
    /// The steps are B.3's for one request: the validation of `validate_grants` without effect —
    /// the issuer's authority, the footprint's validity, the live grants and the pending counts:
    /// an ordinary grant that conflicts is `BorrowConflict`, an independent reason; another
    /// transaction's conflicting grant or a pending count that holds the transaction back
    /// ([`LocalConflict::Pending`], ADR-020 I.5) is an internal conflict
    /// ([`LocalGrantRefusal::Refused`] with `GrantRefusal::local` set, whose
    /// [`retry_wait`](LocalGrantRefusal::retry_wait) the caller hands to `retry_attempt`); a
    /// conflicting grant of the transaction's own is `OwnershipError` (I.1) —, its verdict
    /// recorded in the holder's witness when the holder is a closed child (D.3); the reservation
    /// of a lease record and of the tables' capacity, then the acceptance inside a world stop,
    /// with `holder` and this interpreter lent: validated once more under the write lock and
    /// installed, a storage's mark set in its transaction-local form — `EXCLUSIVE_ACTIVE` with
    /// the orecs left `Unlocked` for an exclusive grant, the holder's reads and writes going
    /// through TL2 (I.3) —, and the caches of every parked process flushed in the same round —
    /// every running one flushed at its safepoint as the world stopped —, the shared epoch
    /// advanced first for a footprint of a shared region of ordinary objects
    /// (`flush_every_cache_in_round`, I.7: a process whose worker parked through the round
    /// inside an allocation flushed nothing, and the epoch stales its cached shared verdicts),
    /// so no verdict cached before the grant survives it. The ledger record is accepted
    /// afterwards, the lease recorded in `Attempt::local_grants` and the holder's caches flushed.
    /// The holder's own authority context does not gain the lease (the module documentation).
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
        let Some(age) = holder.attempt.as_ref().map(|a| a.age) else {
            return Err(LocalGrantRefusal::NotInAttempt);
        };
        let Some(coverage) = self.footprint_coverage(heap, footprint) else {
            return Err(LocalGrantRefusal::NotAFootprint);
        };
        let issuer = issuer.cloned().unwrap_or_else(|| holder.authority.clone());
        let class = GrantClass::TransactionLocal(age);
        let mut requests = [GrantRequest {
            kind,
            class,
            delegation: mt_authority::Delegation::None,
            footprint: coverage.footprint,
            region: coverage.region,
            manager: coverage.managed_by(&issuer),
            coverage: coverage.coverage,
            holder: Pid(holder.pid),
            parent: None,
        }];
        self.validate_borrows_recorded(holder, &issuer, &mut requests)
            .map_err(LocalGrantRefusal::Refused)?;
        let ledger = Arc::clone(&self.ledger);
        let Ok(mut reservation) = ledger.reserve(Plan {
            leases: 1,
            ..Plan::default()
        }) else {
            return Err(LocalGrantRefusal::Exhausted);
        };
        self.reserve_borrows(&issuer, &requests);
        let leases = &reservation.lease_indices()[..1];
        let lease = leases[0];
        // I.7: a footprint of a shared region of ordinary objects is installed with the shared
        // epoch's advance, as `install_in_round` installs a plan's (ADR-019 J.6).
        let shared_region = coverage
            .region
            .is_some_and(|r| self.authority.read().is_shared_region(r));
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
            if installed.is_ok() {
                // I.3: the transaction-local forms — a storage keeps its class.
                tables.mark_cells(&stop, lease);
            }
            installed
        };
        if installed.is_ok() {
            if shared_region {
                self.flush_every_cache_in_round();
            } else {
                self.sched.flush_parked_caches();
            }
        }
        drop(stop);
        installed.map_err(LocalGrantRefusal::Refused)?;
        let request = &requests[0];
        let accepted = ledger.accept_lease(
            &mut reservation,
            LeaseInit {
                kind,
                class,
                holder: Holder::Attempt(age),
                holder_pid: Pid(holder.pid),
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

    /// Step 1 of a compound acceptance by `process` (ADR-018 B.3; ADR-020 D.3): `validate_borrows`
    /// for the issuer `issuer` — the process's own context, or the one it issues for — with the
    /// verdict recorded in the process's witness when it is a closed child's: one entry per
    /// request admitted, or the refused request's, each with the plan's decider (D.3: "a nested
    /// admission's plan checks and establishments"). Answers the verdict alone.
    pub fn validate_borrows_recorded(
        &self,
        process: &mut Process,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> Result<(), GrantRefusal> {
        let decided = self.validate_borrows(issuer, requests);
        record_plan_verdict(process, requests, decided);
        decided.verdict
    }

    /// Returns every transaction-local grant `attempt` holds (ADR-019 F.3, B.5 step 1, B.6 step
    /// 2; §4.11.6: "Every such grant must end before the enclosing outer transaction publishes
    /// successfully or delivers an outcome across its abort boundary"): each with the leases
    /// delegated beneath it, descendant-first, through `return_lease` — the grant removed and a
    /// storage's marks restored in one step under the tables' lock, the processes waiting for it
    /// woken (its lease queue's, a storage's next access and retry waiters) —, allocation-free and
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

    /// **A member's grants at its establishment** (ADR-020 I.6, D.4 condition 5, H.7; §4.16.5:
    /// "child failure or cancellation returns its grants after discarding its contribution";
    /// §4.21.10; slice WS-A10.2): every lease position `position` of the transactional operation
    /// `scope` holds — its borrows, its allocation leases with their temporary footprints, a
    /// sequential lending's grant; the member itself cannot return one (§4.16.5) —, each with the leases delegated beneath it, descendant-first, returned by the
    /// owner `owner` after the merge of a success or the discard of a failure or a cancellation
    /// and before the outcome is recorded, through `return_lease`: the grant removed and a
    /// storage's marks restored in the step, the processes waiting for it woken under the lock
    /// that removes it. `#leaseReturned` is passed in the owner's name as the return begins
    /// ([`pass_lease_returned`](Self::pass_lease_returned)), so it precedes whatever the woken
    /// waiters do on every executor. Not at a candidate's completion, not at a re-execution: a
    /// re-executed member runs under the plan accepted at admission (E.1). Allocation-free but
    /// for the pass's bookkeeping. Answers how many leases returned.
    pub(crate) fn return_member_grants(
        &self,
        heap: &Heap,
        owner: &Process,
        scope: mt_core::ScopeIdx,
        position: u32,
    ) -> usize {
        let Some(pid) = self.ledger.invocation_pid(scope, position) else {
            return 0;
        };
        if !self.holds_leases(pid) {
            return 0;
        }
        self.pass_lease_returned(heap, owner);
        self.return_all_of(pid)
    }

    /// **An operation's grants when it ends** (ADR-020 I.6; ADR-018 B.6, B.7; slice WS-A10.2) —
    /// its own grants, a sequential lending's record and the leases of the positions that never
    /// started or were abandoned (`Interpreter::end_operation_plan`) —, returned by its owner
    /// `owner` before its outcome is delivered (C.6, H.4), or once every member of an abandoned
    /// operation has stopped and discarded its contribution (E.3: "rollback restores authority
    /// only after discarded executions can no longer use it"), `#leaseReturned` passed in the
    /// owner's name as the return begins when anything is returned. Idempotent.
    pub(crate) fn return_operation_grants(
        &self,
        heap: &Heap,
        owner: &Process,
        scope: mt_core::ScopeIdx,
    ) {
        if self.operation_holds_grants(scope) {
            self.pass_lease_returned(heap, owner);
        }
        self.end_operation_plan(scope);
    }

    /// Whether the transactional operation `scope` or one of its positions still holds a lease
    /// ([`return_operation_grants`](Self::return_operation_grants)).
    fn operation_holds_grants(&self, scope: mt_core::ScopeIdx) -> bool {
        let Some((own, stride, count)) = self.ledger.with_scope(scope, |r| {
            (!r.operation_leases.is_empty(), r.lease_stride, r.count)
        }) else {
            return false;
        };
        let lending = self
            .world
            .with_sequential(scope, |lending| lending.lease)
            .and_then(|lease| self.ledger.lease(lease))
            .is_some_and(|info| info.state == mt_ledger::LeaseState::Active);
        own || lending
            || (stride > 0
                && (0..count).any(|position| {
                    self.ledger
                        .invocation_pid(scope, position)
                        .is_some_and(|pid| self.holds_leases(pid))
                }))
    }

    /// **A sequential lending's grant inside a transaction** (ADR-020 H.5, I.5; §4.16.5's sixth
    /// rule; §4.16.4: "the grant to each invocation has its own acceptance point"; D35, question
    /// 5; slice WS-A10.2): the member at a position of a transactional operation that lends
    /// sequentially installs its transaction-local grant at its start — its corpus entry's
    /// `privateLeaseGranted`, inside its attempt, before `#leaseGranted` —, its materialisation
    /// having granted the reused record again (`regrant_sequential_record`), so its context and its
    /// `ChildAuthority` name the lease. Position *i* + 1 starts only once position *i* is
    /// established and its grant returned (serial readiness, M6a), so the regrant meets no grant
    /// of its own operation; it asks the pending counts (`AuthorityTables::pending_regrant`):
    ///
    /// - an **older transaction** waits for the footprint: the member's transaction is doomed
    ///   (E.3) — `retry_attempt`, `RetryWait::Pending`: its outermost attempt rolls back,
    ///   returning every grant of its families, and waits for the count, so no cycle closes;
    /// - an **ordinary waiter** that no live transaction-local grant keeps waiting: the member
    ///   waits for it, registered among the count's waiters, its callback not begun; a release
    ///   wakes it and the re-issued primitive asks again. A waiter that such a grant keeps waiting
    ///   — one that encloses the operation, a sibling's, another transaction's — is not waited
    ///   for, since that grant's holder may be this transaction or wait, through others, for it;
    ///   its registration stays. A waiter that has not looked again since the predecessor's return
    ///   may still turn out to be such a one; it then wakes the member (`register_local_wait`);
    /// - otherwise the grant is installed — a storage's local mark set inside a world stop, a
    ///   shared region's grant inside the round that flushes every cache (ADR-019 J.6) — and
    ///   records the position it is held for (D.3).
    ///
    /// `None` to go on to `#leaseGranted`: nothing to install (no sequential lending, a grant
    /// installed already — a re-executed member's, kept across its re-execution, E.1 —), or
    /// installed now. `Some` answers the primitive: a doom's control step, or the park.
    pub(crate) fn begin_sequential_grant(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Option<Result<PrimResult, VmError>> {
        let (scope, position) = process.invocation?;
        if !self.world.lends_sequentially(scope) {
            return None;
        }
        let age = process.authority.family?;
        let pid = Pid(process.pid);
        let (lease, footprint, shared, region) = self.world.with_sequential(scope, |lending| {
            (
                lending.lease,
                lending.request.footprint,
                lending.request.coverage.storage().is_some(),
                lending.request.region,
            )
        })?;
        let holds = self.ledger.lease(lease).is_some_and(|info| {
            info.state == mt_ledger::LeaseState::Active
                && info.holder == Holder::Invocation(scope, position)
        });
        if !holds || self.authority.read().grant(lease).is_some() {
            return None;
        }
        let shared_region = region.is_some_and(|r| self.authority.is_shared_region(r));
        loop {
            // Read anew at each turn: it names objects, and the stop below is a GC point.
            let coverage =
                (self.world).with_sequential(scope, |lending| lending.request.coverage.clone())?;
            let regrant = self.authority.read().pending_regrant(&coverage, age);
            match regrant {
                PendingRegrant::Proceed => {}
                PendingRegrant::Doom(key) => {
                    return Some(Ok(PrimResult::Control(self.retry_attempt(
                        heap,
                        process,
                        RetryWait::Pending { key, footprint },
                    ))));
                }
                PendingRegrant::Wait(_) => {
                    // Asked again and registered in one step, so that no wake is lost.
                    let queue = (self.authority.write()).register_regrant_wait(&coverage, pid, age);
                    let Some(queue) = queue else {
                        continue;
                    };
                    SessionQueues::install(self, heap, process);
                    return Some(Ok(PrimResult::Park(WaitReason::Access(queue))));
                }
            }
            let stop = if shared || shared_region {
                Some(self.stop_world(heap, process))
            } else {
                None
            };
            let installed = self.world.with_sequential(scope, |lending| {
                let installed = self.install_sequential(lending);
                if installed.is_ok() {
                    let mut tables = self.authority.write();
                    tables.set_grant_position(lending.lease, scope, position);
                    if let Some(stop) = &stop {
                        tables.mark_cells(stop, lending.lease);
                    }
                }
                installed
            })?;
            if shared_region && installed.is_ok() {
                self.flush_every_cache_in_round();
            }
            drop(stop);
            process.authority.flush();
            let wait = match installed {
                Ok(()) => return None,
                // A waiter registered since the rule was asked: it is asked again.
                Err(refusal) => match refusal.local {
                    Some(LocalConflict::Pending(..)) => continue,
                    // Another transaction's grant: an internal conflict, which dooms the member's
                    // transaction (I.4); anything else the admission secured cannot fail but the
                    // same way.
                    Some(conflict) => retry_wait_for(conflict),
                    None => RetryWait::None,
                },
            };
            return Some(Ok(PrimResult::Control(
                self.retry_attempt(heap, process, wait),
            )));
        }
    }

    /// Passes `#leaseReturned` in the name and frame of `process` (ADR-018 I; ADR-020 I.6, P):
    /// a return by a family's owner — of a member's grants at its establishment, of an
    /// operation's at its end or abandonment —, recorded and never held (`Scheduler::pass`, as a
    /// settling holder's), since the owner is in the middle of its join step. A script error has
    /// nowhere to go from there and is dropped, as a settlement drops one.
    pub(crate) fn pass_lease_returned(&self, heap: &Heap, process: &Process) {
        let name = self.process_name(heap, process);
        let context = self.frame_context(heap, process);
        let _ = self
            .sched
            .pass(Pid(process.pid), "leaseReturned", name.as_deref(), &context);
    }

    /// The leases a member at `position` of the transactional operation `scope` holds in its
    /// `AuthorityContext` from its start (ADR-020 H.3, E.1; slice WS-A10.2): its position's by the
    /// plan's stride, a sequential lending's grant while it holds it, and the operation's own —
    /// what its materialisation gave it, and what a re-execution gives it again: `EntryCheckpoint`
    /// does not hold the context's leases.
    pub(crate) fn member_leases(&self, scope: mt_core::ScopeIdx, position: u32) -> Vec<LeaseIdx> {
        let mut leases = Vec::new();
        let operation = self.ledger.with_scope(scope, |r| {
            let stride = r.lease_stride as usize;
            let at = position as usize * stride;
            leases.extend_from_slice(r.position_leases.get(at..at + stride).unwrap_or(&[]));
            r.operation_leases.to_vec()
        });
        if let Some(lease) = self.world.with_sequential(scope, |lending| lending.lease)
            && self.ledger.lease(lease).is_some_and(|info| {
                info.state == mt_ledger::LeaseState::Active
                    && info.holder == Holder::Invocation(scope, position)
            })
        {
            leases.push(lease);
        }
        leases.extend(operation.unwrap_or_default());
        leases
    }

    /// Registers `process`, which is about to wait for the return of the transaction-local grant
    /// `lease`, in the grant's lease queue and as `waiter` in the pending count of its footprint
    /// (ADR-019 F.3; ADR-020 I.5), under the write lock the return takes — a storage's
    /// `PENDING_EXTERNAL` bit set in the same step for an ordinary waiter —, and remembers the
    /// count in [`Process::pending`]; `None` when the grant returned meanwhile. Notes the
    /// registration for the operation re-executing now ([`pending_renewed`]), which keeps it.
    ///
    /// An ordinary waiter that is registered already waits on, for another grant than before.
    /// Whoever waits for its count is woken and asks again: a member that is to be granted the
    /// footprint next does not wait for one that a grant keeps waiting
    /// (`AuthorityTables::pending_regrant`).
    ///
    /// [`pending_renewed`]: Interpreter::pending_renewed
    fn register_local_wait(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        lease: LeaseIdx,
        waiter: PendingWaiter,
    ) -> Option<AccessWaitIdx> {
        let pid = Pid(process.pid);
        if self.is_ordinary(lease) {
            // Whoever holds an ordinary grant may need, before it returns it, a transaction-local one over a
            // footprint that the process waited for before (ADR-020 I.5).
            self.release_counts(process);
        }
        #[cfg(debug_assertions)]
        if let Some(mut between) = BEFORE_LOCAL_WAITS.take() {
            between(self, lease);
            BEFORE_LOCAL_WAITS.set(Some(between));
        }
        let ((queue, key), mut behind) = {
            let mut tables = self.authority.write();
            let registered = tables.register_local_wait(lease, pid, waiter)?;
            let behind = match waiter {
                PendingWaiter::Ordinary if process.pending.is_some() => {
                    tables.take_waiters_behind(pid)
                }
                _ => WaitList::new(),
            };
            if waiter == PendingWaiter::Ordinary
                && let Some(PendingKey::Storage(storage)) = registered.1
            {
                mark_pending_external(heap.shared(), storage, true);
            }
            (registered, behind)
        };
        self.sched.wake_all(&mut behind);
        SessionQueues::install(self, heap, process);
        if key.is_some() {
            process.pending = key;
        }
        if let Some(ticket) = process.access_ticket {
            let next = self.authority.write().await_local_grant(ticket, lease);
            self.wake_next(next);
        }
        self.pending_renewed = true;
        Some(queue)
    }

    /// Selects that `process` waits for the ordinary grants that suspend its accesses to the objects of
    /// shared regions (§4.14.5), or that it doesn't. Asks the ledger, so the caller holds no lock of it.
    pub(crate) fn select_awaiting(&self, process: &mut Process, selected: bool) {
        let ancestry = || self.ledger.structured_ancestry(Pid(process.pid)).into();
        process.authority.awaits = selected.then(ancestry);
        process.authority.suspended = None;
    }

    /// Whether `lease` is a live ordinary grant.
    fn is_ordinary(&self, lease: LeaseIdx) -> bool {
        (self.authority.read().grant(lease)).is_some_and(|g| g.class == GrantClass::Ordinary)
    }

    /// Wakes the access that has the turn of a slot now, if there is one.
    fn wake_next(&self, next: Option<Pid>) {
        if let Some(pid) = next {
            self.sched.wake(pid);
        }
    }

    /// Has `process`, outside an attempt, wait for the ordinary grant `lease` that suspends its access
    /// `access` to an object of a shared region, inside a waiting-access selection (§4.14.5): with a ticket in
    /// the order of the slot (§4.14.2), and in the queue of the grant, whose return wakes everybody who waits
    /// for it. Each looks again then, and the first for each slot goes on
    /// ([`AuthorityTables::await_grant`](mt_authority::AuthorityTables::await_grant)).
    fn register_ordinary_wait(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        access: SuspendedAccess,
    ) -> OrdinaryWait {
        self.release_counts(process);
        let cell = SharedCell {
            storage: access.object,
            hash: access.hash,
            slot: access.slot,
        };
        let grant = AwaitedGrant {
            lease: access.lease,
            tag: access.tag,
        };
        let queued = process.access_ticket.take();
        #[cfg(debug_assertions)]
        if let Some(mut between) = BEFORE_LOCAL_WAITS.take() {
            between(self, access.lease);
            BEFORE_LOCAL_WAITS.set(Some(between));
        }
        let pid = Pid(process.pid);
        let waits = (self.authority.write()).await_grant(queued, cell, pid, access.op, grant);
        match waits {
            AwaitGrant::Waits { ticket, next } => {
                self.wake_next(next);
                SessionQueues::install(self, heap, process);
                process.access_ticket = Some(ticket);
                self.pending_renewed = true;
                OrdinaryWait::Queued(ticket.0)
            }
            AwaitGrant::Returned { ticket, next } => {
                self.wake_next(next);
                process.access_ticket = ticket;
                OrdinaryWait::Returned
            }
            AwaitGrant::NoRoom { next } => {
                self.wake_next(next);
                OrdinaryWait::NoRoom
            }
        }
    }

    /// The access that the barrier told to wait for `lease` just now, if it is one that waits for an ordinary
    /// grant ([`mt_authority::AuthorityContext::suspended`]).
    fn take_suspended(process: &mut Process, lease: LeaseIdx) -> Option<SuspendedAccess> {
        (process.authority.suspended.take()).filter(|access| access.lease == lease)
    }

    /// The signal of an access that would have to wait and for whose ticket there is no room: before any
    /// effect, as where a shared storage's has none (§27.6).
    #[cold]
    pub(crate) fn no_room_to_wait(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        completion: mt_process::FaultCompletion,
    ) -> Step {
        self.signal_well_known(
            heap,
            process,
            mt_core::layout::well_known_classes::RESOURCE_EXHAUSTED,
            "the wait for this access to an object of a shared region could not be recorded",
            completion,
        )
    }

    /// The queue in which `process`, woken to make its access again, waits on for its turn: an access to the
    /// same slot that began to wait earlier can go on as well and hasn't yet (§4.14.2 "Waiting order"). That
    /// one wakes it as it leaves. Nothing for a process without a ticket.
    pub(crate) fn lets_another_go_first(&self, process: &Process) -> Option<WaitReason> {
        let ticket = process.access_ticket?;
        (self.authority.read())
            .lets_another_go_first(ticket)
            .then_some(WaitReason::Access(ticket.0))
    }

    /// Releases every registration of `process` in the pending counts (ADR-020 I.5): one count at
    /// a time under the tables' write lock — a storage left without an ordinary waiter stops being
    /// pending external in the same step — and its waiters woken after the lock, each re-checking
    /// the count at its retry point. Allocation-free (a cancellation's unwind and a settlement run
    /// it). Nothing while the process registered nowhere.
    pub(crate) fn release_pending(&self, process: &mut Process) {
        process.copying = None;
        self.release_ticket(process);
        self.release_counts(process);
    }

    /// Ends the wait of `process`'s access to a slot of an object of a shared region: its ticket leaves, and the
    /// turn of the slot passes on (§4.14.2).
    pub(crate) fn release_ticket(&self, process: &mut Process) {
        if let Some((queue, ticket)) = process.access_ticket.take() {
            let _zone = mt_core::NoAllocZone::enter();
            let left = self.authority.write().leave_access_queue(queue, ticket);
            self.wake_next(left.next);
        }
    }

    /// [`release_pending`](Self::release_pending) of the registrations in the pending counts alone.
    fn release_counts(&self, process: &mut Process) {
        if process.pending.take().is_none() {
            return;
        }
        release_pending_of(
            &self.authority,
            &self.sched,
            &self.shared_heap,
            Pid(process.pid),
        );
    }

    /// The end of a re-executed operation of `process` (ADR-020 I.5): when it registered in a
    /// pending count as an ordinary waiter before it waited and is not to be issued again
    /// ([`pending_renewed`](Interpreter::pending_renewed)), it had its verdict —
    /// performed, or refused for an independent reason — and its registration goes. A
    /// transaction's registration stays until the transaction ends (its boundary frame's drop
    /// hook), whatever its primitives re-issue meanwhile. One load while the process registered
    /// nowhere.
    pub(crate) fn after_reissue(&mut self, process: &mut Process) {
        let renewed = std::mem::take(&mut self.pending_renewed);
        if renewed {
            return;
        }
        process.copying = None;
        self.release_ticket(process);
        let Some(key) = process.pending else {
            return;
        };
        let waiter = self
            .authority
            .read()
            .access_queues()
            .pending_registrations(key)
            .iter()
            .find(|r| r.pid.0 == process.pid)
            .map(|r| r.waiter);
        match waiter {
            Some(PendingWaiter::Ordinary) => self.release_counts(process),
            Some(PendingWaiter::Transaction { .. }) => {}
            // Released already (the process ended a wait some other way): forget the key.
            None => process.pending = None,
        }
    }

    /// Whether `process`, which goes on running, keeps no registration that nobody releases any more
    /// (ADR-020 I.5): one of an ordinary waiter needs the frame that issues its operation again on
    /// top, a transaction's its boundary frame. For the debug assertion of the run loops.
    pub(crate) fn keeps_no_registration(process: &Process) -> bool {
        (process.pending.is_none() && process.access_ticket.is_none() && process.copying.is_none())
            || matches!(
                process.frames.last().map(|f| f.kind),
                Some(FrameKind::Native(
                    NativeKind::ReExecute { .. } | NativeKind::Resend { .. }
                ))
            )
            || process
                .frames
                .iter()
                .any(|f| matches!(f.kind, FrameKind::Native(NativeKind::AtomicBoundary { .. })))
    }

    /// A `Resend` frame's re-issue of its send (ADR-011 B.2, B.4; ADR-020 I.5) for a process
    /// registered in a pending count (the frame's step re-issues any other send directly): the
    /// send in mode `M`, its primitive validating everything again; when the process waited for a
    /// transaction-local grant as an ordinary waiter, the registration goes once the re-issued
    /// operation has its verdict ([`after_reissue`](Self::after_reissue)) and stays when it waits
    /// again, or found a grant that returned meanwhile
    /// ([`park_on_local_grant`](Self::park_on_local_grant)).
    #[cold]
    #[inline(never)]
    pub(crate) fn reissue<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup: Option<Oop>,
    ) -> Step {
        self.pending_renewed = false;
        let step = self.send_in::<M>(heap, process, selector, arity, lookup);
        self.after_reissue(process);
        step
    }

    /// A bytecode access of `process` excluded only by another transaction's transaction-local
    /// grant `lease` (ADR-019 F.3, A.5; §4.16.6; the barrier's `Denied::Wait`), its frame's `pc`
    /// left at the instruction. Inside an attempt (`M::IN_ATTEMPT`) the attempt retries and waits
    /// at its retry point for the grant's return (`RetryWait::Lease`; §4.16.6 option 3; ADR-020
    /// I.4). Outside one the process registers in the grant's lease queue and as an ordinary waiter
    /// in its pending count (ADR-020 I.5) under the write lock a return takes, pushes a
    /// `ReExecute` frame over a fresh `nil` receiver slot and parks on `WaitReason::Access`, a
    /// managed wait and a cancellation point; when the grant returned meanwhile there is nothing to
    /// wait for and the instruction executes again at once (`Step::Continue`, its `pc` still at it,
    /// by which [`step_re_execute`](Self::step_re_execute) knows that it had no verdict). Never a
    /// refusal: the external execution sees no `OwnershipError`.
    #[cold]
    #[inline(never)]
    pub(crate) fn wait_for_local_grant<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
    ) -> Option<Step> {
        let suspended = Self::take_suspended(process, lease);
        if M::IN_ATTEMPT && process.attempt.is_some() {
            return Some(self.retry_attempt(heap, process, RetryWait::Lease { lease }));
        }
        let registered = match suspended {
            Some(access) => match self.register_ordinary_wait(heap, process, access) {
                OrdinaryWait::Queued(queue) => Some(queue),
                OrdinaryWait::Returned => None,
                OrdinaryWait::NoRoom => return None,
            },
            None => self.register_local_wait(heap, process, lease, PendingWaiter::Ordinary),
        };
        let Some(queue) = registered else {
            return Some(Step::Continue);
        };
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Lease(lease),
            },
            Marker::RuntimeCleanup,
            nil,
        );
        Some(Step::Parked(WaitReason::Access(queue)))
    }

    /// The step of a `ReExecute` frame at `index`, on top (ADR-019 F.3, A.4; ADR-020 I.5): the
    /// safepoint first — a cancellation requested while the access waited is delivered here, and
    /// the unwind's pass over the frame leaves its registration (its drop hook), so the access
    /// stays unperformed (§4.16.6: "cancellation accepted before the operation's acceptance or
    /// linearization leaves that operation unperformed"), and its pending registration goes —;
    /// then the frame goes with its fresh receiver slot and its registration, and the instruction
    /// below, whose `pc` was left at it, executes again from its start: every check it makes is
    /// made afresh ("Revalidation after suspension"), and it waits again should a
    /// transaction-local grant still exclude it.
    ///
    /// When the process registered in a pending count before it parked, the instruction executes
    /// **in this step**, so that the registration is released by the access itself once it has its
    /// verdict — performed, or refused for an independent reason — and kept when it waits again
    /// (I.5: the frame's exit would release it one step too early, and a conflicting re-grant could
    /// slip in between). An instruction whose `pc` is still at it had no verdict: the barrier
    /// refilled the cache, or the grant that it met had returned before the process could register
    /// for it. The registration stays then and the frame comes back, so that the next step does the
    /// same again, its safepoint first, as often as it takes.
    #[cold]
    #[inline(never)]
    pub(crate) fn step_re_execute<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Step {
        if let Some(step) = crate::exec::safepoint_at_wait(self, heap, process) {
            return step;
        }
        if let Some(reason) = self.lets_another_go_first(process) {
            return Step::Parked(reason);
        }
        let frame = process.frames[index];
        if process.pop_frame().is_none() {
            return Step::Error(VmError::NotRunnable);
        }
        process.stack.truncate(frame.receiver_slot());
        // §16.8.2: a write that a transaction's pause held back passes now, so it executes in this
        // step too.
        let pass = Self::pass_once(process);
        if process.pending.is_none() && process.access_ticket.is_none() && pass.is_none() {
            return Step::Continue;
        }
        self.pending_renewed = false;
        let below = process
            .top_index()
            .map(|i| (i, process.frames[i].generation, process.frames[i].pc));
        let step = crate::exec::step::<M>(self, heap, process);
        // Without a verdict the instruction's own frame is on top again with its `pc` at it. One
        // that was refused has the frames of the signal on top, one that waits again the frame of
        // its new wait. Each turn took a refill, which the next one hits, or a grant that returned
        // just then. A new grant over the footprint passes a registered process by only while
        // another one keeps it waiting (I.5), so the turns have no fixed bound while such lendings
        // go on; the process parks as soon as a grant still stands when it registers.
        if process
            .top_index()
            .map(|i| (i, process.frames[i].generation, process.frames[i].pc))
            == below
            && let FrameKind::Native(kind) = frame.kind
        {
            process.push_native_fresh(kind, frame.marker, self.nil);
            return step;
        }
        drop(pass);
        self.after_reissue(process);
        step
    }

    /// A primitive's or an establishment's operation excluded only by another transaction's
    /// transaction-local grant `lease` (ADR-019 F.3; §4.16.6: "ordinary managed reads and
    /// writes", "reflective and managed native accesses", "establishment of another borrow",
    /// "registration, unregistration, or structural modification"): before any effect, with its
    /// receiver and arguments in place. Inside an attempt the attempt retries and waits at its
    /// retry point for the grant's return. Outside one the process registers in the grant's lease
    /// queue and as an ordinary waiter in its pending count (ADR-020 I.5) under the write lock a
    /// return takes, and the primitive parks (`PrimResult::Park(WaitReason::Access)`, a managed
    /// wait and a cancellation point): the send's `Resend` frame re-issues it when the grant
    /// returns, so it validates everything again (an establishment from B.3's step 1), and the
    /// registration goes once the re-issued send has its verdict
    /// ([`after_reissue`](Self::after_reissue)). When the grant returned meanwhile the process
    /// wakes itself before it parks, so the re-issue follows at once. A cancellation delivered at
    /// the `Resend` frame releases both registrations ([`release_pending`](Self::release_pending)).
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
        let queue = self.register_local_wait(heap, process, lease, PendingWaiter::Ordinary);
        self.park_registered(process, queue)
    }

    /// Parks the send of a primitive in `queue`, or has it issued again at once where the grant returned
    /// before the process could register.
    fn park_registered(&mut self, process: &Process, queue: Option<AccessWaitIdx>) -> PrimResult {
        PrimResult::Park(WaitReason::Access(queue.unwrap_or_else(|| {
            self.pending_renewed = true;
            self.sched.wake(Pid(process.pid));
            NO_QUEUE
        })))
    }

    /// The access of a primitive that `lease` excludes and that is otherwise authorized, its receiver and
    /// arguments in place ([`AccessFault::Coordinate`](mt_authority::AccessFault)): it waits for a
    /// transaction-local grant as [`park_on_local_grant`](Self::park_on_local_grant) says, and for an ordinary
    /// one, inside a waiting-access selection, in the order of its slot (§4.14.5,
    /// [`register_ordinary_wait`](Self::register_ordinary_wait)). `None` when there is no room to record
    /// the wait: the primitive signals it.
    #[cold]
    #[inline(never)]
    pub(crate) fn park_access(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        lease: LeaseIdx,
    ) -> Option<PrimResult> {
        let suspended = Self::take_suspended(process, lease);
        let Some(access) = suspended.filter(|_| process.attempt.is_none()) else {
            return Some(self.park_on_local_grant(heap, process, lease));
        };
        match self.register_ordinary_wait(heap, process, access) {
            OrdinaryWait::Queued(queue) => Some(self.park_registered(process, Some(queue))),
            OrdinaryWait::Returned => Some(self.park_registered(process, None)),
            OrdinaryWait::NoRoom => None,
        }
    }

    /// The retry point's wait of the transaction aged `age` that met a transaction-local grant or
    /// a pending count (ADR-019 F.3, B.6 step 3; ADR-020 I.4, I.5; `RetryWait::Lease` and
    /// `RetryWait::Pending`), outside any attempt, each time the boundary frame is stepped in its
    /// `Retry` phase after the backoff: `Some(reason)` to park on — registered in the grant's lease
    /// queue while the grant lives, and as a **doomed transaction with its age** in the pending
    /// count of its footprint, which holds younger transactions' establishments over the
    /// footprint back until the transaction ends (I.5); or among the waiters of a pending count
    /// while it still holds the transaction back —, under the write lock the end of the wait
    /// takes, so no wake is lost; `None` when there is nothing left to wait for and the next
    /// attempt begins. A cancellation request wakes the parked process too: the retry point
    /// delivers it, and the frame's drop hook leaves the registration. An `urgent` transaction asks
    /// for the token next (§16.8.2) and waits only for whom it does not pass with it.
    pub(crate) fn retry_wait_local(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        wait: RetryWait,
        age: AttemptId,
        urgent: bool,
    ) -> Option<WaitReason> {
        let pid = Pid(process.pid);
        let queue = match wait {
            RetryWait::Lease { lease } => {
                self.register_local_wait(heap, process, lease, PendingWaiter::Transaction { age })
            }
            RetryWait::Pending { key, footprint } => self
                .authority
                .write()
                .register_pending_wait(key, footprint, pid, age, urgent),
            RetryWait::None | RetryWait::Grants { .. } => None,
        }?;
        SessionQueues::install(self, heap, process);
        Some(WaitReason::Access(queue))
    }
}

/// How an access that is to wait for an ordinary grant fares
/// ([`Interpreter::register_ordinary_wait`]).
enum OrdinaryWait {
    /// It waits in this queue.
    Queued(AccessWaitIdx),
    /// The grant has returned meanwhile.
    Returned,
    /// There is no room for its ticket.
    NoRoom,
}

/// What a test runs between a waiter's look at a grant and its registration.
#[cfg(debug_assertions)]
pub type BeforeLocalWait = Box<dyn FnMut(&mut Interpreter, LeaseIdx)>;

#[cfg(debug_assertions)]
thread_local! {
    static BEFORE_LOCAL_WAITS: std::cell::Cell<Option<BeforeLocalWait>> =
        const { std::cell::Cell::new(None) };
}

/// Debug builds, for the tests: has this thread run `between` — in place of another worker's step,
/// such as the grant's return — whenever an execution that met a transaction-local grant is about
/// to register for its return, until it is set anew; `None` for nothing.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn before_local_waits(between: Option<BeforeLocalWait>) {
    BEFORE_LOCAL_WAITS.set(between);
}

/// Releases every registration of `pid` in the pending counts (ADR-020 I.5), one count at a time:
/// under the tables' write lock the registration goes and the count's waiters are taken out — a
/// storage left without an ordinary waiter has its `PENDING_EXTERNAL` bit cleared in the same
/// step —, and they are woken after the lock. Allocation-free.
fn release_pending_of(tables: &SharedTables, sched: &Scheduler, heap: &SharedHeap, pid: Pid) {
    loop {
        let released = {
            let mut tables = tables.write();
            let Some(released) = tables.release_pending_of(pid) else {
                return;
            };
            clear_pending_bit(heap, &released);
            released
        };
        wake_released(sched, released);
    }
}

/// Clears the `PENDING_EXTERNAL` bit of a storage a release left without an ordinary waiter
/// (ADR-020 I.5), under the tables' lock the release holds.
fn clear_pending_bit(heap: &SharedHeap, released: &Released) {
    if let Some(storage) = released.cleared {
        mark_pending_external(heap, storage, false);
    }
}

/// Wakes the waiters a release from a pending count took out (ADR-020 I.5), after the lock.
fn wake_released(sched: &Scheduler, mut released: Released) {
    sched.wake_all(&mut released.waiters);
}

/// The session's access queues as a waiting process's frames reach them when they leave the
/// stack (ADR-019 I.2, I.3, F.3; ADR-020 I.5; `mt_process::AccessExit`): the authority tables,
/// whose lock the queues are behind, the scheduler that wakes the next access and the transactions
/// waiting for a pending count, and the shared heap, whose storage `STATE` word mirrors a
/// storage's pending state (`PENDING_EXTERNAL`). Installed in a process by the first wait that
/// registers it — a queued access (`mt_facilities::shared`), a retry point's wait, a bytecode's
/// or a primitive's park — and kept until its process settles.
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
    /// The ticket leaves under the tables' write lock — a local ticket's registration in the
    /// storage's pending count with it, and when it was the storage's last ordinary waiter the
    /// storage's `PENDING_EXTERNAL` bit clears in the same step (ADR-020 I.5) —, and the
    /// access to its slot whose turn it is then and the transactions waiting for the count are
    /// woken after the lock is released. Allocation-free: a settlement runs it.
    fn leave(&self, queue: AccessWaitIdx, ticket: u64) {
        let _zone = mt_core::NoAllocZone::enter();
        let left = {
            let mut tables = self.tables.write();
            let left = tables.leave_access_queue(queue, ticket);
            if let Some(released) = &left.released {
                clear_pending_bit(&self.heap, released);
            }
            left
        };
        if let Some(pid) = left.next {
            self.sched.wake(pid);
        }
        if let Some(released) = left.released {
            wake_released(&self.sched, released);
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

    /// Every registration of `pid` in the pending counts goes (`release_pending_of`; ADR-020
    /// I.5), the counts' waiters woken. Allocation-free.
    fn leave_pending(&self, pid: Pid) {
        let _zone = mt_core::NoAllocZone::enter();
        release_pending_of(&self.tables, &self.sched, &self.heap, pid);
    }

    /// The wait for the pending count of `key` leaves under the tables' write lock (ADR-020 I.5);
    /// nobody is woken. Allocation-free.
    fn leave_count(&self, key: PendingKey, pid: Pid) {
        let _zone = mt_core::NoAllocZone::enter();
        self.tables.write().leave_pending_wait(key, pid);
    }
}
