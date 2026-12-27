//! Transactions meeting ordinary grants under the executors (ADR-019 I.3, R: WS-A9's file), over
//! the kernel image built from `corpus/`.
//!
//! **Slice WS-A9.2b: the waiting forms inside an attempt.** `awaitAt:` and `awaitAt:put:` inside
//! `Transaction atomic:` never wait in the attempt: under a suspending ordinary grant the attempt
//! is rolled back and waits at its retry point, registered among the storage's retry waiters in
//! the authority tables — beside the storage's queue, with no ticket —, and a grant's return takes
//! the registrations under the write lock that removes the grant and wakes them
//! (`Interpreter::return_lease`), allocation-free. These tests drive that wait through the
//! executors and read the tables between the workloads:
//!
//! - `retry_waits_lose_no_wake_under_either_executor`: rounds of borrows, read-only and
//!   exclusive, each with attempts that write and read their own cell with the waiting forms —
//!   in some rounds the borrower returns as soon as an attempt waits, in the others after a few
//!   yields, racing the attempts' registration —, under three seeds of the reference executor and
//!   the parallel executor with four and eight workers: every attempt commits its round's value
//!   (a lost wake would leave one waiting for ever: the reference executor reports a deadlock,
//!   the parallel one runs into the time limit), some retried, and nothing is left registered;
//! - `increments_lose_nothing_across_returns`: transactional increments of a cell racing a
//!   borrower that takes and returns exclusive and read-only grants over its storage count
//!   exactly — the return restores the storage's marks in the step, under the tables' lock, that
//!   removes the grant, so no access is admitted in between to take the holder's in-place path;
//! - `a_cancelled_retry_wait_leaves_nothing_registered`: a transaction cancelled while it waits
//!   at its retry point leaves no registration behind, while the borrow it waited for still
//!   lives;
//! - `what_was_allowed_under_an_ended_subregion_says_nothing_of_new_objects`: a verdict on the tag of a
//!   subregion that has ended, still in its owner's cache, meets no object of anybody else's after a
//!   collection (§4.13.5, §16.3);
//! - `an_attempt_waits_beside_the_queue_with_no_ticket`: between two queued writers, a
//!   transaction waits at its retry point registered beside the queue — the tickets are the
//!   writers' alone, its wait-chain dependency is the borrower —, and at the return the writers
//!   write in order while the transaction commits.
//!
//! Debug builds arm the settlement guard of `mt_heap::guard`: the holder's settlement returns its
//! lease inside a `NoAllocZone`, so the wake of the retry waiters is proven allocation-free here
//! as well (§27.6.8).
//!
//! **Slice WS-A9.3: transaction-local grants** (ADR-019 F.3, A.5; §4.16.5–4.16.7). Their rows are
//! stage 6 (F.2(a), decision D32): no corpus path establishes such a grant before M6's closed
//! children, so these tests link no row. A live attempt — a process waiting inside `Transaction
//! atomic:` at `Checkpoint await:` — receives `TransactionLocal` grants through the grant API
//! (`Interpreter::establish_local_grant`), the harness taking the process out of its slot and
//! parking it again ([`grant_local`]); the operations of other processes meet them:
//!
//! - `a_running_attempt_receives_transaction_local_grants_through_the_grant_api`: exclusive and
//!   read-only grants, recorded in the attempt and the ledger (class and holder by the
//!   transaction's age), the storage marked in the local form — the orecs left `Unlocked`
//!   (ADR-020 I.3) —; reads proceed under the read-only one; the commit returns both without a
//!   version change;
//! - `an_ordinary_shared_write_waits_for_a_transaction_local_grant`: `at:put:` and `at:` under
//!   an exclusive grant wait in the storage's queue as local tickets — no error, the storage
//!   `PENDING_EXTERNAL`, an `#access` edge to the granting attempt's process in the diagnostics —
//!   and perform after the commit returned it, in order;
//! - `bytecode_and_primitive_accesses_to_a_test_object_wait`: the owner of a region whose
//!   footprint another attempt holds exclusively reads and writes an object of it — the bytecode
//!   parked under a `ReExecute` frame (`Denied::Wait`), a primitive's under its `Resend` frame —
//!   and both complete after the return;
//! - `a_verdict_cached_before_the_grant_does_not_survive_it`: an owner that cached the write
//!   verdict for its region and spins, runnable — a yield keeps the caches a park flushes —,
//!   meets the grant on the slow path afterwards: the acceptance flushed its caches;
//! - `a_borrow_establishment_a_registration_and_an_unregistration_wait`: the owner's
//!   `fork:under:` parks before acceptance, `registerSubregionContaining:` and `unregister:` before
//!   any effect, and all three succeed after the return;
//! - `a_registration_waits_for_the_array_it_is_given`: so does a registration whose argument, the
//!   Array of the members or of the ranges, is what the attempt holds (§4.16.6; ADR-018's amendment
//!   to B.3 and C.8);
//! - `a_registration_waits_for_an_allocation_lease_of_another_transaction`: a subregion and a range
//!   that name an object under a transaction-local allocation lease of another attempt wait for the
//!   lease's return, no `BorrowConflict` (§4.13.2), and are registered after it;
//! - `a_cancelled_wait_leaves_the_operation_unperformed`: a waiting write and a waiting bytecode
//!   access cancelled while the grant lives end cancelled, unperformed, nothing registered, the
//!   grant unaffected;
//! - `an_independent_authority_change_is_caught_at_revalidation`: a write waiting for a
//!   read-only transaction-local grant meets, when that returns, an ordinary read-only borrow
//!   established meanwhile, and signals `AccessSuspended` then, not before, the cell unchanged;
//! - `the_pending_count_stops_a_re_grant`: the waiting write's registration in the storage's
//!   pending count, the waiting owner's in its footprint's (ADR-020 I.5, which replaced F.3's
//!   flags), refuse another attempt's transaction-local grant as an internal conflict; the
//!   refused attempt retries and waits at its retry point until the registration goes — after
//!   the waiter's re-executed access —, and its new grant follows the waiter's write;
//! - `an_attempts_retry_abort_and_cancellation_return_the_grant`: a code change retries the
//!   holding attempt, an `Error` aborts it, a cancellation ends it; each rollback returns the
//!   grant and the waiting write performs — while the retried attempt has not committed, while
//!   the aborted holder still runs;
//! - `another_attempt_meeting_a_transaction_local_grant_retries`: a write inside another
//!   transaction retries, registered with its age in the pending count, and waits at its retry
//!   point for the grant's return, then commits.
//!
//! **Slice WS-A10.1: transaction-local grants that know their family** (ADR-020 I.1, I.3, I.5,
//! I.7, D.3). The harness stands in for WS-F4.1's members where M6's machinery is not built yet:
//! it puts a lease into a holder's context, an execution into a transaction's family
//! (`AuthorityContext::enter_transaction`) and a member link on a record ([`make_member`]):
//!
//! - `the_holder_writes_through_its_redo_a_sibling_meets_ownership_error_and_an_external_write_waits`:
//!   the holder's write and read go through TL2, nothing touched in place until the commit; a
//!   sibling meets `OwnershipError`, an external write coordinates as a local ticket; the return
//!   changes no version;
//! - `a_transaction_waiting_on_younger_grants_performs_at_the_next_return`: the age-ordered
//!   registration holds a younger transaction's compatible grant back, so the older
//!   transaction performs at the next return;
//! - `a_grant_over_a_shared_region_advances_the_shared_epoch`: I.7's flush, and a writer with a
//!   cached shared verdict meeting the grant;
//! - `a_closed_childs_witness_records_its_verdicts_with_their_deciders`: the entries of an
//!   establishment (admitted, refused), of `SharedStorage` verdicts (the family's by the parent
//!   and by a position, an external suspension, an admission) and of the barrier's refills.
//!
//! **Slice WS-A12.3: aliases and grants on reissued tags** (ADR-022 J row 5; ADR-018 G.3 and its
//! open question 6). A full collection's census returns to the budget the retired tags no live
//! object carries — and only those —, which are issued again before the high-water mark grows:
//!
//! - `a_retained_alias_keeps_its_retired_tag_and_fails_before_and_after_the_reissue`: an alias the
//!   harness retains into a region retired with its owner keeps the region's tag from the reissue
//!   and fails with `OwnershipError`, read and write, before the census and after the regions
//!   created since took the tags it returned; a stale admission of a returned tag in a parked
//!   process's caches is flushed inside the collection's round; the alias dropped, the next
//!   census returns its tag;
//! - `transaction_local_grants_over_regions_on_reissued_tags_wait_and_return`: two owners' regions
//!   on returned tags are lent through exclusive transaction-local grants, the owners' bytecode
//!   and primitive accesses wait and complete after the commit, and the records count no range
//!   grant afterwards.

mod tm_support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use mt_authority::shared as cells;
use mt_authority::tm::{Decider, VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};
use mt_authority::{
    AccessDependency, AccessFault, AllocationGrantRequest, AuthorityContext, FootprintId,
    GrantRefusal, LocalConflict, PendingRegistration, PendingWaiter,
};
use mt_core::layout::footprint_descriptor_object as fd;
use mt_core::layout::shared_reference as sr;
use mt_core::layout::shared_storage_object as so;
use mt_core::{AttemptId, LeaseIdx, Oop, Pid, ScopeIdx};
use mt_interp::local_grants::LocalGrantRefusal;
use mt_ledger::{GrantClass, Holder, LeaseKind, Plan};
use mt_process::family::{FrozenView, TxFamily, TxRoot};
use mt_process::{
    FrameKind, MemberLink, MemberMode, NativeKind, PendingKey, ReExecuteWait, RetryWait, WaitReason,
};
use tm_support::{ExecSession, Executors, int, scaled, small};

/// What the session's authority tables hold of the waiting forms: the live access queues, their
/// tickets (the queued accesses) and their retry waiters (ADR-019 I.2, I.3).
fn registrations(s: &ExecSession) -> (usize, usize, usize) {
    let tables = s.interp.authority.read();
    let queues = tables.access_queues();
    (queues.queue_count(), queues.waiting(), queues.retrying())
}

/// Rounds of borrows over a storage of four cells (the doit's own, which it lends), each with
/// four attempts that write and read their cell with the waiting forms inside `Transaction
/// atomic:`. An odd round's borrower holds until a process waits on `#access`, an even round's
/// returns after a few yields; rounds alternate two read-only and two exclusive borrows. Answers
/// the failures: an attempt that did not answer its round, a cell that does not hold it.
fn retry_wait_workload(rounds: u64) -> String {
    format!(
        "| control ref var failures | \
         control := SharedStorage managedSize: 4 initial: 0. \
         ref := control readWrite. \
         failures := 0. \
         1 to: {rounds} do: [ :round | \
            TaskScope run: [ :scope | | tasks | \
                scope \
                    fork: [ \
                        round odd \
                            ifTrue: [ [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                                (row at: 5) == #access ] ] whileFalse: [ Processor yield ] ] \
                            ifFalse: [ 1 to: round \\\\ 5 do: [ :i | Processor yield ] ]. \
                        #held ] \
                    under: ((round \\\\ 4) < 2 \
                        ifTrue: [ BorrowRequest readOnly: control footprint ] \
                        ifFalse: [ BorrowRequest exclusive: control footprint ]). \
                tasks := (1 to: 4) collect: [ :k | \
                    Task execute: [ Transaction atomic: [ ref awaitAt: k put: round. ref awaitAt: k ] ] ]. \
                tasks do: [ :t | t value = round ifFalse: [ failures := failures + 1 ] ]. \
                scope join ]. \
            1 to: 4 do: [ :k | (ref at: k) = round ifFalse: [ failures := failures + 1 ] ] ]. \
         failures"
    )
}

#[test]
fn retry_waits_lose_no_wake_under_either_executor() {
    // ADR-019 I.3: "It checks the grants and registers … under the lock a return takes to wake
    // them, as I.2 enqueues, so no wake is lost." Over the rounds every attempt waits at most
    // until its round's borrow returns, re-executes and commits; a lost wake leaves an attempt
    // waiting for ever, which the reference executor reports as a deadlock and the parallel one
    // as the time limit. Each odd round makes at least one attempt wait at its retry point, so
    // the waits are exercised whatever the interleaving; nothing stays registered afterwards.
    let rounds = scaled(48);
    for executors in [
        Executors::Reference(1),
        Executors::Reference(2),
        Executors::Reference(3),
        Executors::Parallel(4),
        Executors::Parallel(8),
    ] {
        let mut s = ExecSession::open(executors);
        let mark = s.attempt_mark();
        let failures = s.eval(&retry_wait_workload(rounds));
        assert_eq!(
            small(failures),
            0,
            "{executors:?}: every attempt committed its round"
        );
        let attempts = s.attempts_since(mark);
        assert!(
            attempts >= rounds * 4 + rounds / 2,
            "{executors:?}: {attempts} attempts for {} accesses: the odd rounds' waits retried",
            rounds * 4
        );
        assert_eq!(
            registrations(&s),
            (0, 0, 0),
            "{executors:?}: no queue, ticket or retry waiter is left"
        );
    }
}

/// The owner of a region writes the members of five subregions, which have ended, registers the members
/// anew and collects. Then it makes eight shared objects, reads each in a transaction, waits until
/// another process has written 5 there, and keeps what it has read. Answers the sum: 40, since the
/// transaction notices.
const VERDICTS_OF_ENDED_SUBREGIONS: &str = "| objects seen region members writer sum |
    objects := SharedStorage size: 8 initial: nil.
    seen := SharedStorage size: 8 initial: 0.
    writer := [
        1 to: 8 do: [ :i |
            Checkpoint await: ('read' , i printString) asSymbol.
            (objects at: i) at: 1 put: 5.
            Checkpoint reach: ('written' , i printString) asSymbol ].
        0 ] future.
    region := OwnedRegion create.
    members := (1 to: 5) collect: [ :i | region allocateDuring: [ Array with: 0 ] ].
    members do: [ :each |
        region control unregister: (region control registerSubregionContaining: { each }) ].
    members do: [ :each | each at: 1 put: (each at: 1) + 1 ].
    members do: [ :each | region control registerSubregionContaining: { each } ].
    2 timesRepeat: [ RuntimeDiagnostics collectGarbage ].
    1 to: 8 do: [ :i |
        objects at: i put: (SharedRegion create allocateDuring: [ Array with: 0 ]) ].
    1 to: 8 do: [ :i | | object |
        object := objects at: i.
        Transaction atomic: [ | read |
            read := object at: 1.
            Checkpoint reach: ('read' , i printString) asSymbol.
            Checkpoint await: ('written' , i printString) asSymbol.
            seen at: i put: read ] ].
    sum := writer value.
    ^ (1 to: 8) inject: sum into: [ :all :i | all + (seen at: i) ]";

#[test]
fn what_was_allowed_under_an_ended_subregion_says_nothing_of_new_objects() {
    // §4.12.1, §16.3; ADR-018's amendment on the members of an ended registration: the tag of an ended
    // subregion retires while its owner lives, whose cache still admits a write under it. Had the
    // collection given the tag to one of the new regions, the owner's transaction would have read there
    // without the shared protocol and kept a 0. A session of its own each time: in one that has free
    // tags already these go first.
    for executors in [Executors::Reference(1), Executors::Parallel(4)] {
        let mut s = ExecSession::open(executors);
        let sum = s.eval(VERDICTS_OF_ENDED_SUBREGIONS);
        assert_eq!(small(sum), 40, "{executors:?}");
    }
}

/// Incrementers racing a borrower's returns over the first cell of a storage the doit lends:
/// `tasks` tasks each add 1 to the cell `per_task` times inside `Transaction atomic:` with `at:`
/// and `at:put:` — an access a borrow suspends signals `AccessSuspended` inside the attempt,
/// which crosses its boundary, and the task yields and tries again —, while the doit lends the
/// storage to a child that returns it at once, exclusively and read-only by turns, until every
/// task is done. The storage has `cells` cells: an exclusive return releases every cell's orec
/// before it clears `EXCLUSIVE_ACTIVE`, so a wide storage widens the window a return that restored
/// the marks after the tables' lock would leave open. Answers the cell, which must hold every
/// increment, and the number of borrows.
fn increments_across_returns_workload(cells: u64, tasks: u64, per_task: u64) -> String {
    format!(
        "| control ref done var borrows | \
         control := SharedStorage managedSize: {cells} initial: 0. \
         ref := control readWrite. \
         done := SharedStorage size: {tasks} initial: false. \
         borrows := 0. \
         1 to: {tasks} do: [ :k | \
            Task execute: [ \
                1 to: {per_task} do: [ :i | \
                    [ Transaction atomic: [ ref at: 1 put: (ref at: 1) + 1 ] ] \
                        on: AccessSuspended do: [ :e | Processor yield. e retry ] ]. \
                done at: k put: true ] ]. \
         [ (1 to: {tasks}) allSatisfy: [ :k | done at: k ] ] whileFalse: [ \
            borrows := borrows + 1. \
            TaskScope run: [ :scope | \
                scope \
                    fork: [ #held ] \
                    under: (borrows odd \
                        ifTrue: [ BorrowRequest exclusive: control footprint ] \
                        ifFalse: [ BorrowRequest readOnly: control footprint ]). \
                scope join ] ]. \
         Array with: (ref at: 1) with: borrows"
    )
}

#[test]
fn increments_lose_nothing_across_returns() {
    // ADR-018 B.5–B.6 as amended (WS-A9.2b): the return restores a storage's marks in the step,
    // under the tables' lock, that removes the grant. Were the marks restored after the lock,
    // an access admitted in between would still see the grant's `STATE`: its write would go in
    // place like the holder's — no orec lock, no version — and inside an attempt its read of a
    // `Granted` cell would stay out of the read set, so increments would be lost (§16.3, §17.2).
    // Transactional increments race a borrower that takes and returns exclusive and read-only
    // grants over a storage of 1000 cells; every increment counts. With the marks restored after
    // the lock, the parallel executor lost increments in 30 runs of 30 (release build; 1 or 2 in
    // 30 over a storage of one cell, whose window is a single store); the reference executor, one
    // worker, cannot interleave a return. `mt-interp`'s
    // `a_return_restores_the_marks_in_the_step_that_removes_the_grant` checks the step itself.
    let (tasks, per_task) = (12, scaled(100));
    for executors in [
        Executors::Reference(1),
        Executors::Parallel(4),
        Executors::Parallel(8),
    ] {
        let mut s = ExecSession::open(executors);
        let answer = s.ints(&increments_across_returns_workload(1000, tasks, per_task));
        assert_eq!(
            answer[0] as u64,
            tasks * per_task,
            "{executors:?}: every increment counted across {} borrows",
            answer[1]
        );
        assert!(answer[1] > 0, "{executors:?}: the borrower lent the cell");
        assert_eq!(registrations(&s), (0, 0, 0), "{executors:?}");
    }
}

/// The opening of the two-part tests: an owner task creates a storage of `size` cells, forks a
/// child (`graceHolder`) that holds a read-only borrow of it until cell 3 of the answered cells
/// holds 1, and publishes the storage's read-write reference in cell 1 — cell 2 says 1 while the
/// child holds and 2 once the owner's scope has joined it. `then` runs after the borrow holds,
/// with `ref` bound; the doit answers what `then` answers, the cells by default.
fn holder_doit(size: usize, temps: &str, then: &str) -> String {
    format!(
        "| cells ref {temps} | cells := SharedStorage size: 3 initial: 0. \
         Task execute: [ \
            TaskScope run: [ :scope | | control | \
                control := SharedStorage managedSize: {size} initial: 0. \
                scope \
                    fork: [ Processor activeProcess name: 'graceHolder'. cells at: 2 put: 1. \
                        [ (cells at: 3) = 1 ] whileFalse: [ Processor yield ]. #held ] \
                    under: (BorrowRequest readOnly: control footprint). \
                [ (cells at: 2) = 1 ] whileFalse: [ Processor yield ]. \
                cells at: 1 put: control readWrite ]. \
            cells at: 2 put: 2 ]. \
         [ (cells at: 1) = 0 ] whileTrue: [ Processor yield ]. \
         ref := cells at: 1. \
         {then}"
    )
}

/// The storage behind the `SharedReference` `reference`.
fn storage_of(s: &ExecSession, reference: Oop) -> Oop {
    s.heap.slot(reference, sr::STORAGE)
}

/// Cell `k` (0-based) of the pinned cells of [`holder_doit`].
fn cell(s: &mut ExecSession, k: usize) -> Oop {
    let reference = *s.interp.pinned().last().expect("the cells are pinned");
    let storage = storage_of(s, reference);
    cells::read_cell(&s.heap, storage, k).expect("a cell of the cells")
}

/// Releases the borrow of [`holder_doit`] (an ordinary write of cell 3) and lets the session run
/// until the owner's scope has joined the holder, whose settlement returned the lease.
fn release_and_join(s: &mut ExecSession) {
    let reference = *s.interp.pinned().last().expect("the cells are pinned");
    let storage = storage_of(s, reference);
    cells::write_cell(&s.heap, storage, 2, int(1)).expect("the release is written");
    let deadline = Instant::now() + Duration::from_secs(120);
    while small(cell(s, 1)) != 2 {
        assert!(
            Instant::now() < deadline,
            "the owner never joined its holder"
        );
        s.eval("1 to: 100 do: [ :i | Processor yield ]. 0");
    }
}

/// Lets the session run until cell `k` of the storage behind cell 1 of the pinned cells holds
/// `value`.
fn await_cell(s: &mut ExecSession, k: usize, value: i64) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let reference = cell(s, 0);
        let storage = storage_of(s, reference);
        let current = cells::read_cell(&s.heap, storage, k).expect("a cell of the storage");
        if current.small_integer_value() == Some(value) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "cell {k} never held {value}: {current:?}"
        );
        s.eval("1 to: 100 do: [ :i | Processor yield ]. 0");
    }
}

#[test]
fn a_cancelled_retry_wait_leaves_nothing_registered() {
    // ADR-019 I.3, B.6 (WS-A9.2b): a transaction waiting at its retry point is cancelled; the
    // retry point delivers the request and the boundary frame's drop hook leaves the
    // registration, so with the borrow still live nothing waits in the storage's queue — no stale
    // registration that a later return would wake. After the return the tables are empty.
    for executors in [Executors::Reference(1), Executors::Parallel(4)] {
        let mut s = ExecSession::open(executors);
        let answer = s.eval(&holder_doit(
            1,
            "task",
            "task := Task execute: [ Processor activeProcess name: 'cancelledAttempt'. \
                Transaction atomic: [ ref awaitAt: 1 put: 7 ] ]. \
             [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                (row at: 2) = 'cancelledAttempt' and: [ (row at: 5) == #access ] ] ] \
                whileFalse: [ Processor yield ]. \
             task cancel. \
             task awaitOutcome isCancelled ifTrue: [ cells ] ifFalse: [ nil ]",
        ));
        assert!(
            answer != s.interp.nil(),
            "{executors:?}: the task ended cancelled"
        );
        s.interp.pinned().push(answer);
        let reference = cell(&mut s, 0);
        let storage = storage_of(&s, reference);
        assert!(
            cells::has_grants(&s.heap, storage),
            "{executors:?}: the borrow still lives"
        );
        assert_eq!(
            registrations(&s),
            (0, 0, 0),
            "{executors:?}: the cancelled wait left no registration"
        );
        release_and_join(&mut s);
        let reference = cell(&mut s, 0);
        let storage = storage_of(&s, reference);
        assert!(
            !cells::has_grants(&s.heap, storage),
            "{executors:?}: returned"
        );
        assert_eq!(
            small(cells::read_cell(&s.heap, storage, 0).unwrap()),
            0,
            "{executors:?}: the cancelled transaction wrote nothing"
        );
        assert_eq!(registrations(&s), (0, 0, 0), "{executors:?}");
        s.interp.pinned().pop();
    }
}

#[test]
fn an_attempt_waits_beside_the_queue_with_no_ticket() {
    // ADR-019 I.3, I.4 (WS-A9.2b): W1 queues `awaitAt:put:` under the borrow, a transaction's
    // `awaitAt: 2 put:` waits at its retry point, W2 queues. All three park on the storage's
    // queue (`WaitReason::Access`), but the queue's tickets are W1's and W2's alone, the
    // transaction registered beside them as a writer, its wait-chain dependency the borrower.
    // At the return W1 and then W2 write cell 1 in the order they began waiting and the
    // transaction commits cell 2; nothing is left registered.
    for executors in [Executors::Reference(1), Executors::Parallel(4)] {
        let mut s = ExecSession::open(executors);
        let pid_of = |name: &str| {
            format!(
                "((RuntimeDiagnostics processes detect: [ :row | (row at: 2) = '{name}' ]) at: 1)"
            )
        };
        let waits = |name: &str| {
            format!(
                "[ RuntimeDiagnostics processes anySatisfy: [ :row | \
                    (row at: 2) = '{name}' and: [ (row at: 5) == #access ] ] ] \
                    whileFalse: [ Processor yield ]. "
            )
        };
        let then = format!(
            "Task execute: [ Processor activeProcess name: 'fifoW1'. ref awaitAt: 1 put: 1 ]. {} \
             Task execute: [ Processor activeProcess name: 'fifoAttempt'. \
                Transaction atomic: [ ref awaitAt: 2 put: 3 ] ]. {} \
             Task execute: [ Processor activeProcess name: 'fifoW2'. ref awaitAt: 1 put: 2 ]. {} \
             Array with: cells with: {} with: {} with: {}",
            waits("fifoW1"),
            waits("fifoAttempt"),
            waits("fifoW2"),
            pid_of("fifoW1"),
            pid_of("fifoAttempt"),
            pid_of("fifoW2"),
        );
        let answer = s.eval(&holder_doit(2, "", &then));
        let pid = |k: usize| Pid(small(s.heap.slot(answer, k)) as u64);
        let (w1, attempt, w2) = (pid(1), pid(2), pid(3));
        let cells_ref = s.heap.slot(answer, 0);
        s.interp.pinned().push(cells_ref);
        let queues: Vec<_> = s
            .interp
            .sched
            .wait_edges()
            .into_iter()
            .filter_map(|(p, reason, _)| match reason {
                WaitReason::Access(queue) if [w1, attempt, w2].contains(&p) => Some(queue),
                _ => None,
            })
            .collect();
        assert_eq!(queues.len(), 3, "{executors:?}: all three wait on #access");
        assert!(
            queues.iter().all(|&q| q == queues[0]),
            "{executors:?}: on the storage's one queue"
        );
        let queue = queues[0];
        {
            let tables = s.interp.authority.read();
            let fifo = tables.access_queues();
            assert_eq!(
                fifo.tickets(queue)
                    .iter()
                    .map(|t| t.pid)
                    .collect::<Vec<_>>(),
                [w1, w2],
                "{executors:?}: the tickets are the writers' alone, in arrival order"
            );
            assert_eq!(
                fifo.retry_waiters(queue)
                    .iter()
                    .map(|w| (w.pid, w.op))
                    .collect::<Vec<_>>(),
                [(attempt, mt_authority::Access::Write)],
                "{executors:?}: the transaction waits beside them, with no ticket"
            );
            match tables.access_dependency(queue, attempt) {
                AccessDependency::Holders(holders) => {
                    assert_eq!(holders.len(), 1, "{executors:?}: one borrower");
                    assert!(
                        ![w1, attempt, w2].contains(&holders[0]),
                        "{executors:?}: the borrower, not a waiter"
                    );
                }
                other => panic!("{executors:?}: the transaction depends on {other:?}"),
            }
        }
        release_and_join(&mut s);
        await_cell(&mut s, 0, 2);
        await_cell(&mut s, 1, 3);
        // W2 wrote after W1, to the same slot, and nothing waits any more.
        let deadline = Instant::now() + Duration::from_secs(120);
        while registrations(&s) != (0, 0, 0) {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: {:?} left",
                registrations(&s)
            );
            s.eval("1 to: 100 do: [ :i | Processor yield ]. 0");
        }
        s.interp.pinned().pop();
    }
}

// ---------------------------------------------------------------------------------------------
// Slice WS-A9.3: transaction-local grants (ADR-019 F.3, A.5; §4.16.5–4.16.7)
// ---------------------------------------------------------------------------------------------

/// The executors every A9.3 leg runs under.
const BOTH: [Executors; 2] = [Executors::Reference(1), Executors::Parallel(4)];

/// The pid of the process named `name`, once it exists.
fn pid_named(s: &mut ExecSession, name: &str) -> Pid {
    let answer = s.eval(&format!(
        "[ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = '{name}' ] ] \
            whileFalse: [ Processor yield ]. \
         (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = '{name}' ]) at: 1"
    ));
    Pid(small(answer) as u64)
}

/// The wait the process `pid` is parked on, if it is parked.
fn wait_of(s: &ExecSession, pid: Pid) -> Option<WaitReason> {
    s.interp
        .sched
        .wait_edges()
        .into_iter()
        .find(|(p, _, _)| *p == pid)
        .map(|(_, reason, _)| reason)
}

/// Lets the session run until the process `pid` is parked on a wait of kind `kind`; answers the
/// wait.
fn await_wait(s: &mut ExecSession, pid: Pid, kind: &str) -> WaitReason {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(reason) = wait_of(s, pid)
            && reason.kind() == kind
        {
            return reason;
        }
        assert!(
            Instant::now() < deadline,
            "{pid:?} never waited on #{kind}: {:?}",
            wait_of(s, pid)
        );
        s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
    }
}

/// Cell `k` (0-based) of the cells behind the `SharedReference` pinned at `pin`.
fn cell_at(s: &ExecSession, pin: usize, k: usize) -> Oop {
    let reference = s.interp.pinned_roots()[pin];
    let storage = s.heap.slot(reference, sr::STORAGE);
    cells::read_cell(&s.heap, storage, k).expect("a cell of the cells")
}

/// Lets the session run until cell `k` of the cells pinned at `pin` is no longer 0; answers it.
fn await_set(s: &mut ExecSession, pin: usize, k: usize) -> Oop {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let value = cell_at(s, pin, k);
        if value != int(0) {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "cell {k} was never set; parked: {:?}",
            s.interp.sched.wait_edges()
        );
        s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
    }
}

/// Whether `oop` is the Symbol `name`.
fn is_symbol(s: &ExecSession, oop: Oop, name: &str) -> bool {
    oop.is_reference()
        && s.heap.format(oop) == mt_core::Format::Bytes
        && s.heap.bytes(oop) == name.as_bytes()
}

/// The storage behind the `SharedReference` in cell `k` of the cells pinned at `pin`.
fn storage_in(s: &ExecSession, pin: usize, k: usize) -> Oop {
    let reference = cell_at(s, pin, k);
    s.heap.slot(reference, sr::STORAGE)
}

/// The `STATE` word of `storage`.
fn state_of(s: &ExecSession, storage: Oop) -> i64 {
    cells::state(&s.heap, storage).expect("a storage")
}

/// What the authority tables hold of every kind of wait: the live queues, the tickets, the
/// retry waiters (the pending ones among them) and the waiters for transaction-local grants'
/// returns.
fn all_registrations(s: &ExecSession) -> (usize, usize, usize, usize) {
    let tables = s.interp.authority.read();
    let queues = tables.access_queues();
    (
        queues.queue_count(),
        queues.waiting(),
        queues.retrying(),
        queues.lease_waiting(),
    )
}

/// The pending count a wait for the live grant of `lease` registers in (ADR-020 I.5).
fn key_of(s: &ExecSession, lease: LeaseIdx) -> PendingKey {
    s.interp
        .authority
        .read()
        .grant(lease)
        .map(|g| g.pending_key())
        .expect("the grant lives")
}

/// The registrations of the pending count of `key` (ADR-020 I.5).
fn registered(s: &ExecSession, key: PendingKey) -> Vec<(Pid, PendingWaiter)> {
    s.interp
        .authority
        .read()
        .access_queues()
        .pending_registrations(key)
        .iter()
        .map(|r| (r.pid, r.waiter))
        .collect()
}

/// Lets the session run until the tables hold no wait registration any more — no queue, ticket,
/// retry waiter, lease waiter, pending registration or count waiter (ADR-020 I.5).
fn await_no_registrations(s: &mut ExecSession) {
    let deadline = Instant::now() + Duration::from_secs(120);
    let pending = |s: &ExecSession| {
        let tables = s.interp.authority.read();
        let queues = tables.access_queues();
        queues.registered() + queues.count_waiting()
    };
    while all_registrations(s) != (0, 0, 0, 0) || pending(s) != 0 {
        assert!(
            Instant::now() < deadline,
            "{:?} left registered",
            all_registrations(s)
        );
        s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
    }
}

/// Gives the attempt of `holder` — a process parked inside its attempt — a transaction-local
/// grant of `kind` over the footprint descriptor in cell `k` of the cells pinned at `pin`, issued
/// by `issuer` (the holder itself when `None`), through the grant API
/// (`Interpreter::establish_local_grant`): the harness takes the waiting process out of its slot
/// — M6's machinery runs in the attempt's own step — and parks it again on its wait.
fn grant_local(
    s: &mut ExecSession,
    holder: Pid,
    issuer: Option<Pid>,
    kind: LeaseKind,
    pin: usize,
    k: usize,
) -> Result<LeaseIdx, LocalGrantRefusal> {
    let footprint = cell_at(s, pin, k);
    grant_local_over(s, holder, issuer, kind, footprint)
}

/// [`grant_local`] over the footprint descriptor `footprint`.
fn grant_local_over(
    s: &mut ExecSession,
    holder: Pid,
    issuer: Option<Pid>,
    kind: LeaseKind,
    footprint: Oop,
) -> Result<LeaseIdx, LocalGrantRefusal> {
    let issuer = issuer.map(|pid| context_of(s, pid));
    grant_local_as(s, holder, issuer.as_ref(), kind, footprint)
}

/// The authority context of `pid`, which waits in its slot.
fn context_of(s: &ExecSession, pid: Pid) -> AuthorityContext {
    s.interp
        .sched
        .with_process(pid, |p| p.authority.clone())
        .expect("the issuer waits in its slot")
}

/// [`grant_local_over`] issued by the context `issuer`, read beforehand.
fn grant_local_as(
    s: &mut ExecSession,
    holder: Pid,
    issuer: Option<&AuthorityContext>,
    kind: LeaseKind,
    footprint: Oop,
) -> Result<LeaseIdx, LocalGrantRefusal> {
    let mut process = s
        .interp
        .sched
        .take(holder)
        .expect("the attempt waits in its slot");
    let reason = process.wait_edge.expect("the attempt is parked");
    let granted =
        s.interp
            .establish_local_grant(&mut s.heap, &mut process, issuer, kind, footprint);
    s.interp.sched.park(holder, process, reason);
    granted
}

/// The subregion footprint descriptor the parked process `pid` keeps in a process-local
/// variable.
fn process_local_footprint(s: &ExecSession, pid: Pid) -> Oop {
    s.interp
        .sched
        .with_process(pid, |p| {
            p.proc_local.iter().map(|&(_, value)| value).find(|&value| {
                value.is_reference()
                    && s.heap.len(value) == fd::SLOT_COUNT
                    && is_symbol(s, s.heap.slot(value, fd::KIND), "subregion")
            })
        })
        .flatten()
        .expect("the owner keeps its subregion's footprint")
}

/// Retries the attempt of `pid`, parked inside it, as the grant API's caller retries an
/// establishing attempt that met an internal conflict (F.3): rolled back, it waits for `wait` at
/// its retry point once its hold is released.
fn retry_held(s: &mut ExecSession, pid: Pid, wait: RetryWait) {
    let mut process = s
        .interp
        .sched
        .take(pid)
        .expect("the attempt waits in its slot");
    let reason = process.wait_edge.expect("the attempt is parked");
    let _ = s.interp.retry_attempt(&mut s.heap, &mut process, wait);
    s.interp.sched.park(pid, process, reason);
}

/// The transaction-local grants the attempt of `pid`, parked inside it, holds.
fn local_grants_of(s: &ExecSession, pid: Pid) -> Vec<LeaseIdx> {
    s.interp
        .sched
        .with_process(pid, |p| {
            p.attempt
                .as_ref()
                .map(|a| a.local_grants.clone())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// The age of the transaction whose attempt the parked process `pid` runs (ADR-019 B.9: its
/// first attempt's id), which its transaction-local grants carry (ADR-020 A.1).
fn age_of(s: &ExecSession, pid: Pid) -> AttemptId {
    s.interp
        .sched
        .with_process(pid, |p| p.attempt.as_ref().map(|a| a.age))
        .flatten()
        .expect("the process runs an attempt")
}

/// The orecs of the cells of `storage`, decoded (ADR-019 D.1).
fn orecs_of(s: &ExecSession, storage: Oop) -> Vec<Option<cells::Orec>> {
    let n = cells::cell_count(&s.heap, storage).expect("a storage");
    (0..n)
        .map(|i| cells::Orec::from_oop(s.heap.slot(storage, so::orec_slot(i))))
        .collect()
}

/// Lets the session run until a process arrived at the checkpoint `name` (`Checkpoint reach:`
/// records the arrival; every `Checkpoint await:` parks on the same wait, whatever its name),
/// then until the process `pid`, which arrives there before it awaits its next checkpoint, is
/// parked there.
fn await_arrival(s: &mut ExecSession, pid: Pid, name: &str) {
    s.eval(&format!("Checkpoint await: #{name}. 0"));
    await_wait(s, pid, "checkpoint");
}

/// The pid of the process named `name` once it waits on `kind`: for a process that runs between
/// its waits, which the parallel executor's diagnostics list without its name while a worker
/// steps it.
fn pid_waiting(s: &mut ExecSession, name: &str, kind: &str) -> Pid {
    let answer = s.eval(&format!(
        "[ RuntimeDiagnostics processes anySatisfy: [ :row | \
            (row at: 2) = '{name}' and: [ (row at: 5) == #{kind} ] ] ] \
            whileFalse: [ Processor yield ]. \
         (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = '{name}' ]) at: 1"
    ));
    Pid(small(answer) as u64)
}

/// Runs `f` on the process `pid`, parked in its slot — the harness standing in for M6's
/// machinery, which WS-F4.1 builds: a member materialised with its family and its grants.
fn with_parked<R>(s: &ExecSession, pid: Pid, f: impl FnOnce(&mut mt_process::Process) -> R) -> R {
    s.interp
        .sched
        .with_process(pid, f)
        .expect("the process waits in its slot")
}

/// Makes the attempt of the parked process `pid` a closed child's record, as WS-F4.1's members
/// will be (ADR-020 A.2): the head at position 0 of a one-position family under a root of the
/// attempt's own age, so that its verdicts go into its witness (D.3).
fn make_member(s: &ExecSession, pid: Pid) {
    let age = age_of(s, pid);
    with_parked(s, pid, |p| {
        let family = TxFamily::new(
            Arc::new(TxRoot::new(age)),
            age,
            pid,
            ScopeIdx::new(0, 0),
            1,
            1,
            0,
            FrozenView::new(),
        );
        let attempt = p.attempt.as_deref_mut().expect("an attempt");
        attempt.member = Some(MemberLink {
            family: Arc::new(family),
            position: 0,
            mode: MemberMode::Head,
        });
    });
}

/// The verdict entries the witness of the parked process `pid`'s attempt holds (ADR-020 D.3).
fn verdicts_of(s: &ExecSession, pid: Pid) -> Vec<VerdictEntry> {
    with_parked(s, pid, |p| {
        p.attempt
            .as_ref()
            .map(|a| a.witness.verdicts().to_vec())
            .unwrap_or_default()
    })
}

/// The opening of the storage legs, its cells (8) answered: a manager task creates a storage of
/// four cells, publishes its footprint (cell 1) and its read-write reference (cell 2) and waits
/// at `#tlManagerGo`, parked, so that the harness reads its context — the storage's manager, the
/// grants' issuer —; released, it lends the storage read-only to a child when cell 6 holds 1,
/// which holds until cell 8 holds 1 (cell 7 says it holds). A holder task runs `Transaction
/// atomic: [ Checkpoint await: #tlRelease. <body> ]` and stores what it answered, or `#aborted`
/// when an `Error` crossed its boundary, in cell 3; then it runs `then`.
fn storage_doit(body: &str, then: &str) -> String {
    format!(
        "| cells | cells := SharedStorage size: 8 initial: 0. \
         Task execute: [ | control | \
            Processor activeProcess name: 'tlManager'. \
            control := SharedStorage managedSize: 4 initial: 0. \
            cells at: 1 put: control footprint. \
            cells at: 2 put: control readWrite. \
            Checkpoint await: #tlManagerGo. \
            (cells at: 6) = 1 ifTrue: [ \
                TaskScope run: [ :scope | \
                    scope \
                        fork: [ Processor activeProcess name: 'tlBorrower'. cells at: 7 put: 1. \
                            [ (cells at: 8) = 1 ] whileFalse: [ Processor yield ]. #held ] \
                        under: (BorrowRequest readOnly: control footprint). \
                    scope join ] ] ]. \
         [ (cells at: 2) = 0 ] whileTrue: [ Processor yield ]. \
         Task execute: [ \
            Processor activeProcess name: 'tlHolder'. \
            cells at: 3 put: ([ Transaction atomic: [ Checkpoint await: #tlRelease. {body} ] ] \
                on: Error do: [ :e | #aborted ]). \
            {then} ]. \
         cells"
    )
}

/// A storage leg's session: the cells' pin and the manager's and holder's pids, both parked at
/// their checkpoints.
struct StorageLeg {
    pin: usize,
    manager: Pid,
    holder: Pid,
}

fn open_storage_leg(s: &mut ExecSession, body: &str) -> StorageLeg {
    open_storage_leg_then(s, body, "nil")
}

/// [`open_storage_leg`] whose holder runs `then` after its transaction ([`storage_doit`]).
fn open_storage_leg_then(s: &mut ExecSession, body: &str, then: &str) -> StorageLeg {
    let answer = s.eval(&storage_doit(body, then));
    s.interp.pinned().push(answer);
    let pin = s.interp.pinned_roots().len() - 1;
    let manager = pid_named(s, "tlManager");
    let holder = pid_named(s, "tlHolder");
    await_wait(s, manager, "checkpoint");
    await_wait(s, holder, "checkpoint");
    StorageLeg {
        pin,
        manager,
        holder,
    }
}

/// Starts a task named `name` that writes `value` into cell 1 of the storage with `at:put:` and
/// stores in cell `k` of the cells what the write answered, or the class name of the
/// `OwnershipError` it signalled (an `AccessSuspended` among them); answers its pid once the task
/// waits on `#access` — never with an error, which would have set cell `k` first.
fn start_writer(s: &mut ExecSession, pin: usize, name: &str, value: i64, k: usize) -> Pid {
    start_write(s, pin, name, &format!("at: 1 put: {value}"), k)
}

/// [`start_writer`] for the write that `keywords` sends to the storage's reference, `at: 1 put: 7`
/// or `awaitAt: 1 put: 7`.
fn start_write(s: &mut ExecSession, pin: usize, name: &str, keywords: &str, k: usize) -> Pid {
    let answer = s.eval_on(
        pin,
        &format!(
            "| cells | cells := self. \
             Task execute: [ Processor activeProcess name: '{name}'. \
                cells at: {k} put: ([ (cells at: 2) {keywords} ] \
                    on: OwnershipError do: [ :e | e class name asSymbol ]) ]. \
             [ (cells at: {k}) ~= 0 or: [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                (row at: 2) = '{name}' and: [ (row at: 5) == #access ] ] ] ] \
                whileFalse: [ Processor yield ]. \
             cells at: {k}"
        ),
    );
    assert_eq!(answer, int(0), "{name} waits without an error");
    pid_named(s, name)
}

#[test]
fn a_running_attempt_receives_transaction_local_grants_through_the_grant_api() {
    // ADR-019 F.3 (the grant API: B.3 for one request); ADR-020 A.1, I.3 (slice WS-A10.1): a
    // running attempt receives an exclusive and a read-only `TransactionLocal` grant over two
    // storages; each is recorded in the attempt's record and in the ledger — class
    // `TransactionLocal(age)`, holder `Holder::Attempt(age)`, the transaction's age, the attempt's
    // process its holder pid —, and the storages carry the marks in their transaction-local form:
    // `EXCLUSIVE_ACTIVE` with every orec left `Unlocked` at its version (lent storage keeps its
    // class), a read-only count. Reads proceed under the read-only grant (§4.15.5). The commit
    // returns both before it locks anything (B.5 step 1): no lease lives afterwards and the marks
    // are gone, the versions unchanged, while the holder still runs — parked at `#tlHolderEnd`,
    // so its settlement, which returns what its process holds, has not come.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg_then(&mut s, "#committed", "Checkpoint await: #tlHolderEnd");
        let versions = orecs_of(&s, storage_in(&s, leg.pin, 1));
        assert!(
            versions
                .iter()
                .all(|o| matches!(o, Some(cells::Orec::Unlocked(_)))),
            "{executors:?}: {versions:?}"
        );
        // A second storage under a second manager: cell 4 its footprint, 5 its reference.
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ | control | Processor activeProcess name: 'tlManagerTwo'. \
                control := SharedStorage managedSize: 2 initial: 5. \
                cells at: 4 put: control footprint. cells at: 5 put: control readWrite. \
                Checkpoint await: #tlManagerTwoGo ]. \
             [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. 0",
        );
        assert_eq!(answer, int(0));
        let manager_two = pid_named(&mut s, "tlManagerTwo");
        await_wait(&mut s, manager_two, "checkpoint");
        let exclusive = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the exclusive grant is accepted");
        let read_only = grant_local(
            &mut s,
            leg.holder,
            Some(manager_two),
            LeaseKind::ReadOnly,
            leg.pin,
            3,
        )
        .expect("the read-only grant is accepted");
        assert_eq!(
            local_grants_of(&s, leg.holder),
            [exclusive, read_only],
            "{executors:?}: recorded in the attempt"
        );
        let age = age_of(&s, leg.holder);
        for (lease, kind) in [
            (exclusive, LeaseKind::Exclusive),
            (read_only, LeaseKind::ReadOnly),
        ] {
            let info = s.interp.ledger.lease(lease).expect("a live lease record");
            assert_eq!(
                (info.class, info.holder, info.holder_pid, info.kind),
                (
                    GrantClass::TransactionLocal(age),
                    Holder::Attempt(age),
                    leg.holder,
                    kind
                ),
                "{executors:?}"
            );
        }
        // Read afresh at each use: an evaluation may collect, and the collector moves objects.
        let one = |s: &ExecSession| storage_in(s, leg.pin, 1);
        let two = |s: &ExecSession| storage_in(s, leg.pin, 4);
        assert_ne!(
            state_of(&s, one(&s)) & so::EXCLUSIVE_ACTIVE,
            0,
            "{executors:?}"
        );
        assert_eq!(
            orecs_of(&s, one(&s)),
            versions,
            "{executors:?}: the orecs stay Unlocked at their versions (I.3)"
        );
        assert_eq!(
            state_of(&s, two(&s)) & so::READONLY_COUNT_MASK,
            1,
            "{executors:?}"
        );
        // Reads proceed under the read-only grant.
        let read = s.eval_on(leg.pin, "(self at: 5) at: 1");
        assert_eq!(
            read,
            int(5),
            "{executors:?}: a read under a read-only grant"
        );
        s.eval(
            "Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. \
             Checkpoint reach: #tlManagerTwoGo. 0",
        );
        let outcome = await_set(&mut s, leg.pin, 2);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_wait(&mut s, leg.holder, "checkpoint");
        assert_eq!(
            s.interp.ledger.lease(exclusive),
            None,
            "{executors:?}: returned by the commit"
        );
        assert_eq!(
            s.interp.ledger.lease(read_only),
            None,
            "{executors:?}: returned by the commit"
        );
        assert_eq!(
            state_of(&s, one(&s)),
            0,
            "{executors:?}: the marks restored"
        );
        assert_eq!(
            state_of(&s, two(&s)),
            0,
            "{executors:?}: the marks restored"
        );
        assert_eq!(
            orecs_of(&s, one(&s)),
            versions,
            "{executors:?}: returned without a version change (I.3)"
        );
        assert_eq!(all_registrations(&s), (0, 0, 0, 0), "{executors:?}");
        s.eval("Checkpoint reach: #tlHolderEnd. 0");
        s.interp.pinned().pop();
    }
}

#[test]
fn an_ordinary_shared_write_waits_for_a_transaction_local_grant() {
    // ADR-019 F.3, I.2, I.4 (§4.16.6 "Required external behavior", "Diagnostics"): under another
    // attempt's exclusive transaction-local grant an `at:put:` and then an `at:` of the storage —
    // otherwise authorized, a read-write reference — wait in the storage's queue without an error:
    // local tickets, the storage pending external (`PENDING_EXTERNAL`), each waiter's wait-chain
    // dependency the granting attempt's process. The holder's commit returns the grant; the write
    // performs, then the read, which answers the written value (the FIFO), and the storage is no
    // longer pending.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        let writer = start_writer(&mut s, leg.pin, "tlWriter", 7, 4);
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ Processor activeProcess name: 'tlReader'. \
                cells at: 5 put: ((cells at: 2) at: 1) ]. \
             [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                (row at: 2) = 'tlReader' and: [ (row at: 5) == #access ] ] ] \
                whileFalse: [ Processor yield ]. \
             cells at: 5",
        );
        assert_eq!(
            answer,
            int(0),
            "{executors:?}: the read waits too, unperformed"
        );
        let reader = pid_named(&mut s, "tlReader");
        // Read afresh at each use: an evaluation may collect, and the collector moves objects.
        let storage = |s: &ExecSession| storage_in(s, leg.pin, 1);
        assert_ne!(
            state_of(&s, storage(&s)) & so::PENDING_EXTERNAL,
            0,
            "{executors:?}: the storage is pending external"
        );
        let Some(WaitReason::Access(queue)) = wait_of(&s, writer) else {
            panic!("{executors:?}: the writer waits on #access");
        };
        {
            let tables = s.interp.authority.read();
            let tickets = tables.access_queues().tickets(queue);
            assert_eq!(
                tickets.iter().map(|t| (t.pid, t.local)).collect::<Vec<_>>(),
                [(writer, true), (reader, true)],
                "{executors:?}: local tickets in arrival order"
            );
            for waiter in [writer, reader] {
                assert_eq!(
                    tables.access_dependency(queue, waiter),
                    AccessDependency::Holders(vec![leg.holder]),
                    "{executors:?}: an #access edge to the granting attempt's process"
                );
            }
        }
        // The diagnostics' wait chains follow the edge as a known one (I.4).
        let known = s.eval(&format!(
            "(RuntimeDiagnostics waitChains anySatisfy: [ :chain | (chain at: 1) anySatisfy: [ :edge | \
                (edge at: 1) = {} and: [ (edge at: 3) == #access \
                    and: [ (edge at: 6) = {} and: [ edge at: 7 ] ] ] ] ]) \
                ifTrue: [ 1 ] ifFalse: [ 0 ]",
            writer.0, leg.holder.0
        ));
        assert_eq!(known, int(1), "{executors:?}: a known #access edge");
        assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(small(await_set(&mut s, leg.pin, 3)), 7, "{executors:?}");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 4)),
            7,
            "{executors:?}: the read follows the write"
        );
        assert_eq!(s.interp.ledger.lease(lease), None, "{executors:?}");
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 0).unwrap()),
            7,
            "{executors:?}"
        );
        await_no_registrations(&mut s);
        assert_eq!(
            state_of(&s, storage(&s)) & so::PENDING_EXTERNAL,
            0,
            "{executors:?}: no longer pending"
        );
        s.interp.pinned().pop();
    }
}

/// The opening of the region legs, its cells (8) answered: the owner of a region whose
/// footprint is in cell `k` (1-based: 1, 2, 4) and the holder. `owner_one` owns a region holding
/// an `OrderedCollection` (`oc`) and publishes its whole-region footprint in cell 1, `owner_two`
/// one holding an `Array` (`array`) in cell 2; each waits at `#tlOwnersGo`, parked, then runs its
/// operation and stores its answer — or the class name of the exception it signalled — in cells
/// 3 and 4. The holder waits inside its attempt at `#tlRelease` and stores `#committed` in cell 5.
fn region_doit(op_one: &str, op_two: &str) -> String {
    region_doit_lending(op_one, "region control wholeRegionFootprint", op_two)
}

/// [`region_doit`] with the second owner publishing in cell 2 the footprint `footprint_two`
/// answers — an expression over its `region` and `array` — instead of its whole-region one.
fn region_doit_lending(op_one: &str, footprint_two: &str, op_two: &str) -> String {
    format!(
        "| cells | cells := SharedStorage size: 8 initial: 0. \
         Task execute: [ | region oc | \
            Processor activeProcess name: 'tlOwnerOne'. \
            region := OwnedRegion create. \
            oc := region allocateDuring: [ OrderedCollection new ]. \
            cells at: 1 put: region control wholeRegionFootprint. \
            Checkpoint await: #tlOwnersGo. \
            cells at: 3 put: ([ {op_one} ] on: Error do: [ :e | e class name asSymbol ]) ]. \
         Task execute: [ | region array | \
            Processor activeProcess name: 'tlOwnerTwo'. \
            region := OwnedRegion create. \
            array := region allocateDuring: [ Array new: 4 ]. \
            cells at: 2 put: ({footprint_two}). \
            Checkpoint await: #tlOwnersGo. \
            cells at: 4 put: ([ {op_two} ] on: Error do: [ :e | e class name asSymbol ]) ]. \
         [ (cells at: 1) = 0 or: [ (cells at: 2) = 0 ] ] whileTrue: [ Processor yield ]. \
         Task execute: [ Processor activeProcess name: 'tlHolder'. \
            cells at: 5 put: ([ Transaction atomic: [ Checkpoint await: #tlRelease. #committed ] ] \
                on: Error do: [ :e | #aborted ]) ]. \
         cells"
    )
}

/// A region leg's session: the cells' pin and the two owners' and the holder's pids, parked.
struct RegionLeg {
    pin: usize,
    owner_one: Pid,
    owner_two: Pid,
    holder: Pid,
}

fn open_region_leg(s: &mut ExecSession, op_one: &str, op_two: &str) -> RegionLeg {
    open_region_leg_from(s, &region_doit(op_one, op_two))
}

/// [`open_region_leg`] over the opening `doit` ([`region_doit_lending`]).
fn open_region_leg_from(s: &mut ExecSession, doit: &str) -> RegionLeg {
    let answer = s.eval(doit);
    s.interp.pinned().push(answer);
    let pin = s.interp.pinned_roots().len() - 1;
    let owner_one = pid_named(s, "tlOwnerOne");
    let owner_two = pid_named(s, "tlOwnerTwo");
    let holder = pid_named(s, "tlHolder");
    for pid in [owner_one, owner_two, holder] {
        await_wait(s, pid, "checkpoint");
    }
    RegionLeg {
        pin,
        owner_one,
        owner_two,
        holder,
    }
}

/// Grants the holder of `leg` exclusive transaction-local grants over both regions, each issued
/// by its owner; answers the leases.
fn grant_both_regions(s: &mut ExecSession, leg: &RegionLeg) -> [LeaseIdx; 2] {
    let one = grant_local(
        s,
        leg.holder,
        Some(leg.owner_one),
        LeaseKind::Exclusive,
        leg.pin,
        0,
    )
    .expect("the first region's grant is accepted");
    let two = grant_local(
        s,
        leg.holder,
        Some(leg.owner_two),
        LeaseKind::Exclusive,
        leg.pin,
        1,
    )
    .expect("the second region's grant is accepted");
    [one, two]
}

/// The kind of the native frame on top of the parked process `pid`'s stack, and the frame below.
fn top_frames(s: &ExecSession, pid: Pid) -> (Option<NativeKind>, Option<FrameKind>) {
    s.interp
        .sched
        .with_process(pid, |p| {
            let n = p.frames.len();
            let top = p.frames.last().and_then(|f| match f.kind {
                FrameKind::Native(kind) => Some(kind),
                _ => None,
            });
            let below = n.checked_sub(2).map(|i| p.frames[i].kind);
            (top, below)
        })
        .unwrap_or((None, None))
}

#[test]
fn bytecode_and_primitive_accesses_to_a_test_object_wait() {
    // ADR-019 F.3, A.5 (§4.16.6: "ordinary managed reads and writes", "reflective and managed
    // native accesses"): the owners of two regions whose whole-region footprints another
    // attempt holds exclusively, transaction-locally, are otherwise authorized: the first's
    // `oc addLast: 7` reads `lastIndex` with a bytecode, which the barrier answers with
    // `Denied::Wait` — the instruction parks under a `ReExecute` frame above the method's frame —;
    // the second's `array at: 1 put: 9` is the `basicAtPut` primitive, which parks under its
    // `Resend` frame. Neither signals an error; both wait on `#access` with an edge to the
    // granting attempt's process. The holder's commit returns the grants, both operations
    // execute again from their start and complete.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg(
            &mut s,
            "oc addLast: 7. oc size",
            "array at: 1 put: 9. array at: 1",
        );
        let leases = grant_both_regions(&mut s, &leg);
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        for owner in [leg.owner_one, leg.owner_two] {
            let WaitReason::Access(queue) = await_wait(&mut s, owner, "access") else {
                unreachable!()
            };
            let tables = s.interp.authority.read();
            assert_eq!(
                tables.access_dependency(queue, owner),
                AccessDependency::Holders(vec![leg.holder]),
                "{executors:?}"
            );
        }
        let (top, below) = top_frames(&s, leg.owner_one);
        assert!(
            matches!(
                top,
                Some(NativeKind::ReExecute { wait: ReExecuteWait::Lease(lease) })
                    if lease == leases[0]
            ),
            "{executors:?}: the bytecode parked under a ReExecute frame: {top:?}"
        );
        assert_eq!(
            below,
            Some(FrameKind::Method),
            "{executors:?}: above the frame of the parked instruction"
        );
        let (top, _) = top_frames(&s, leg.owner_two);
        assert!(
            matches!(top, Some(NativeKind::Resend { .. })),
            "{executors:?}: the primitive parked under its Resend frame: {top:?}"
        );
        // Each external waiter registers as an ordinary waiter in its grant's pending count
        // (ADR-020 I.5, which replaced F.3's flag of the grant entry).
        for (lease, owner) in leases.into_iter().zip([leg.owner_one, leg.owner_two]) {
            let key = key_of(&s, lease);
            assert_eq!(
                registered(&s, key),
                [(owner, PendingWaiter::Ordinary)],
                "{executors:?}"
            );
        }
        assert_eq!(
            small(cell_at(&s, leg.pin, 2)),
            0,
            "{executors:?}: unperformed"
        );
        assert_eq!(
            small(cell_at(&s, leg.pin, 3)),
            0,
            "{executors:?}: unperformed"
        );
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 2)),
            1,
            "{executors:?}: oc holds the element"
        );
        assert_eq!(small(await_set(&mut s, leg.pin, 3)), 9, "{executors:?}");
        let outcome = await_set(&mut s, leg.pin, 4);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn a_verdict_cached_before_the_grant_does_not_survive_it() {
    // ADR-019 F.3; ADR-018 B.3 step 4, J.6 (ADR-002's quiescence): the acceptance of a
    // transaction-local grant flushes, in its world stop, the authority caches of every process
    // in its slot — a park flushes a process's caches, a yield does not, so a runnable process
    // still holds what it cached — and no verdict cached before the grant admits an access after
    // it. The owner of a region writes an object of it, caching the write verdict for the
    // region's tag, and spins on `Processor yield`, runnable, while another attempt receives an
    // exclusive transaction-local grant over the whole region: its next write meets the grant on
    // the slow path, waits, and completes after the holder's commit.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let answer = s.eval(
            "| cells | cells := SharedStorage size: 8 initial: 0. \
             Task execute: [ | region oc | \
                Processor activeProcess name: 'tlOwner'. \
                region := OwnedRegion create. \
                oc := region allocateDuring: [ OrderedCollection new ]. \
                cells at: 1 put: region control wholeRegionFootprint. \
                Checkpoint await: #tlOwnerGo. \
                oc addLast: 1; removeFirst. \
                cells at: 2 put: 1. \
                [ (cells at: 6) = 0 ] whileTrue: [ Processor yield ]. \
                cells at: 3 put: ([ oc addLast: 7. oc size ] \
                    on: Error do: [ :e | e class name asSymbol ]) ]. \
             [ (cells at: 1) = 0 ] whileTrue: [ Processor yield ]. \
             Task execute: [ Processor activeProcess name: 'tlHolder'. \
                cells at: 5 put: ([ Transaction atomic: [ Checkpoint await: #tlRelease. #committed ] ] \
                    on: Error do: [ :e | #aborted ]) ]. \
             cells",
        );
        s.interp.pinned().push(answer);
        let pin = s.interp.pinned_roots().len() - 1;
        let owner = pid_named(&mut s, "tlOwner");
        let holder = pid_named(&mut s, "tlHolder");
        await_wait(&mut s, owner, "checkpoint");
        await_wait(&mut s, holder, "checkpoint");
        // The issuer's context, read while the owner waits in its slot; then it warms its caches.
        let issuer = context_of(&s, owner);
        s.eval("Checkpoint reach: #tlOwnerGo. 0");
        await_set(&mut s, pin, 1);
        let footprint = cell_at(&s, pin, 0);
        let lease = grant_local_as(
            &mut s,
            holder,
            Some(&issuer),
            LeaseKind::Exclusive,
            footprint,
        )
        .expect("the grant is accepted");
        cells::write_cell(
            &s.heap,
            storage_of(&s, s.interp.pinned_roots()[pin]),
            5,
            int(1),
        )
        .expect("the spin's release is written");
        let WaitReason::Access(queue) = await_wait(&mut s, owner, "access") else {
            unreachable!()
        };
        assert_eq!(
            s.interp.authority.read().access_queues().lease(queue),
            Some(lease),
            "{executors:?}: the write met the grant"
        );
        assert_eq!(small(cell_at(&s, pin, 2)), 0, "{executors:?}: unperformed");
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(small(await_set(&mut s, pin, 2)), 1, "{executors:?}");
        let outcome = await_set(&mut s, pin, 4);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn a_registration_waits_for_the_array_it_is_given() {
    // §4.13.2, §4.13.3, §4.16.6: the owner reads the Array of the members, or of the ranges, by its
    // own authority. Under another attempt's exclusive transaction-local grant over that Array the
    // read waits, before any effect, and is made after the return. The four nils it finds are no
    // members and no ranges.
    for executors in BOTH {
        for registration in ["registerSubregionContaining:", "registerDisjointRanges:"] {
            let mut s = ExecSession::open(executors);
            let leg = open_region_leg_from(
                &mut s,
                &region_doit_lending(
                    "#idle",
                    "[ (ProcessLocal default: nil) \
                        value: (region control registerSubregionContaining: { array }). \
                        #subregion ] value",
                    &format!("region control {registration} array. #registered"),
                ),
            );
            let descriptor = process_local_footprint(&s, leg.owner_two);
            let lease = grant_local_over(
                &mut s,
                leg.holder,
                Some(leg.owner_two),
                LeaseKind::Exclusive,
                descriptor,
            )
            .expect("the grant over the Array is accepted");
            s.eval("Checkpoint reach: #tlOwnersGo. 0");
            let WaitReason::Access(queue) = await_wait(&mut s, leg.owner_two, "access") else {
                unreachable!()
            };
            assert_eq!(
                s.interp.authority.read().access_queues().lease(queue),
                Some(lease),
                "{executors:?}: waiting for the Array, {registration}"
            );
            let (top, _) = top_frames(&s, leg.owner_two);
            assert!(
                matches!(top, Some(NativeKind::Resend { .. })),
                "{executors:?}: parked before any effect: {top:?}"
            );
            assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
            s.eval("Checkpoint reach: #tlRelease. 0");
            let refused = await_set(&mut s, leg.pin, 3);
            assert!(
                is_symbol(&s, refused, "InvalidFootprint"),
                "{executors:?}: read after the return, {registration}"
            );
            await_no_registrations(&mut s);
            s.interp.pinned().pop();
        }
    }
}

#[test]
fn a_borrow_establishment_a_registration_and_an_unregistration_wait() {
    // ADR-019 F.3; ADR-018 B.3 (§4.16.6: "establishment of another borrow", "registration,
    // unregistration, or structural modification"): under another attempt's exclusive
    // transaction-local grants over their whole regions, the first owner's `fork:under:` of an
    // exclusive borrow of its region parks before acceptance, and the second owner's
    // `registerSubregionContaining:` before any effect — no `BorrowConflict`, both waiting on
    // `#access`. After the holder's commit both validate again and succeed: the child runs under
    // its borrow and answers, the subregion is registered. Then an `unregister:` of a registered
    // subregion whose footprint the attempt holds waits the same way.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg(
            &mut s,
            "| fp | fp := region control wholeRegionFootprint. \
             TaskScope run: [ :scope | | child | \
                child := scope fork: [ oc size + 10 ] under: (BorrowRequest exclusive: fp). \
                scope join. child value ]",
            "(region control registerSubregionContaining: { array }) isNil \
                ifTrue: [ #none ] ifFalse: [ #registered ]",
        );
        grant_both_regions(&mut s, &leg);
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        for owner in [leg.owner_one, leg.owner_two] {
            await_wait(&mut s, owner, "access");
            let (top, _) = top_frames(&s, owner);
            assert!(
                matches!(top, Some(NativeKind::Resend { .. })),
                "{executors:?}: parked before acceptance: {top:?}"
            );
        }
        assert_eq!(small(cell_at(&s, leg.pin, 2)), 0, "{executors:?}");
        assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 2)),
            10,
            "{executors:?}: the child read its borrowed collection's size"
        );
        let registered = await_set(&mut s, leg.pin, 3);
        assert!(is_symbol(&s, registered, "registered"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();

        // An unregistration: the second owner registers a subregion of its array — the
        // descriptor names the members, no shareable value: the owner keeps it in a
        // process-local variable, where the harness reads it — and the attempt holds that
        // footprint exclusively; `unregister:` of it parks before any effect — no
        // `BorrowConflict`, the registration still valid — and unregisters after the return.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg_from(
            &mut s,
            &region_doit_lending(
                "#idle",
                "[ (ProcessLocal default: nil) \
                    value: (region control registerSubregionContaining: { array }). \
                    #subregion ] value",
                "region control unregister: region control registeredFootprints first. \
                 region control registeredFootprints isEmpty \
                    ifTrue: [ #unregistered ] ifFalse: [ #registered ]",
            ),
        );
        let descriptor = process_local_footprint(&s, leg.owner_two);
        let id = FootprintId(small(s.heap.slot(descriptor, fd::FOOTPRINT_ID)) as u32);
        let lease = grant_local_over(
            &mut s,
            leg.holder,
            Some(leg.owner_two),
            LeaseKind::Exclusive,
            descriptor,
        )
        .expect("the subregion's grant is accepted");
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        let WaitReason::Access(queue) = await_wait(&mut s, leg.owner_two, "access") else {
            unreachable!()
        };
        assert_eq!(
            s.interp.authority.read().access_queues().lease(queue),
            Some(lease),
            "{executors:?}: waiting for the subregion's grant"
        );
        let (top, _) = top_frames(&s, leg.owner_two);
        assert!(
            matches!(top, Some(NativeKind::Resend { .. })),
            "{executors:?}: parked before any effect: {top:?}"
        );
        assert!(
            s.interp
                .authority
                .read()
                .footprint(id)
                .is_some_and(|f| f.valid),
            "{executors:?}: still registered"
        );
        assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
        s.eval("Checkpoint reach: #tlRelease. 0");
        let unregistered = await_set(&mut s, leg.pin, 3);
        assert!(is_symbol(&s, unregistered, "unregistered"), "{executors:?}");
        assert!(
            !s.interp
                .authority
                .read()
                .footprint(id)
                .is_some_and(|f| f.valid),
            "{executors:?}: unregistered"
        );
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

/// Gives the attempt of the parked `holder` a transaction-local allocation lease into the region of
/// `object`, issued by the region's parked `owner`, and puts `object` into the lease's fresh storage,
/// as though the attempt had allocated it there; answers the lease. No program comes to this: the
/// first lease into a region that a transaction finds is ordinary, or the owner's own transaction
/// issues it, and then the owner registers nothing.
fn lease_locally(s: &mut ExecSession, holder: Pid, owner: Pid, object: Oop) -> LeaseIdx {
    let age = age_of(s, holder);
    let mut issuer = context_of(s, owner);
    let region = (s.interp.authority)
        .region_of_tag(s.heap.tag(object))
        .expect("the object's region");
    let class = GrantClass::TransactionLocal(age);
    let mut requests = [AllocationGrantRequest::into(holder, region).of_class(class)];
    s.interp
        .validate_allocations(&issuer, &mut requests, &[])
        .expect("the owner may issue the lease");
    let ledger = Arc::clone(&s.interp.ledger);
    let mut reservation = ledger
        .reserve(Plan {
            leases: 1,
            ..Plan::default()
        })
        .expect("a lease record");
    s.interp.reserve_allocations(&requests).expect("a tag");
    s.interp
        .install_plan(&mut issuer, &mut [], &mut requests, &reservation)
        .expect("the lease is accepted");
    let lease = reservation.lease_indices()[0];
    let holds = |_| Holder::Attempt(age);
    (s.interp).accept_allocations(&issuer, &requests, &mut reservation, holds);
    drop(reservation);
    let fresh = requests[0].fresh.expect("the lease's fresh subdivision");
    s.heap.set_tag(object, fresh.tag());
    with_parked(s, owner, |p| p.authority.flush());
    with_parked(s, holder, |p| {
        let attempt = p.attempt.as_deref_mut().expect("the attempt");
        attempt.local_grants.push(lease);
    });
    lease
}

#[test]
fn a_registration_waits_for_an_allocation_lease_of_another_transaction() {
    // §4.13.2, §4.13.3 ("While a live ordinary allocation lease covers one of the objects …
    // `BorrowConflict`"), §4.16.6: a lease of another execution's open transaction is not ordinary.
    // The owner's registration of an object beneath one, in a subregion or by a range, waits before
    // any effect for the lease's return at the commit, and is then accepted.
    for executors in BOTH {
        for registration in [
            "region control registerSubregionContaining: { array }",
            "region control registerRangeOf: array from: 1 length: 1",
        ] {
            let mut s = ExecSession::open(executors);
            let leg = open_region_leg_from(
                &mut s,
                &region_doit_lending(
                    "#idle",
                    "[ (ProcessLocal default: nil) value: array. #kept ] value",
                    &format!("({registration}) isValid ifTrue: [ #registered ] ifFalse: [ #none ]"),
                ),
            );
            let array = with_parked(&s, leg.owner_two, |p| {
                p.proc_local.iter().map(|&(_, value)| value).next_back()
            })
            .expect("the owner keeps its array");
            assert_eq!(s.heap.len(array), 4, "{executors:?}: the array itself");
            let lease = lease_locally(&mut s, leg.holder, leg.owner_two, array);
            let footprints = s.interp.authority.read().next_footprint_id();
            s.eval("Checkpoint reach: #tlOwnersGo. 0");
            let WaitReason::Access(queue) = await_wait(&mut s, leg.owner_two, "access") else {
                unreachable!()
            };
            assert_eq!(
                s.interp.authority.read().access_queues().lease(queue),
                Some(lease),
                "{executors:?}: waiting for the allocation lease, {registration}"
            );
            let (top, _) = top_frames(&s, leg.owner_two);
            assert!(
                matches!(top, Some(NativeKind::Resend { .. })),
                "{executors:?}: parked before any effect: {top:?}"
            );
            assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
            assert_eq!(
                s.interp.authority.read().next_footprint_id(),
                footprints,
                "{executors:?}: nothing is registered while it waits"
            );
            s.eval("Checkpoint reach: #tlRelease. 0");
            let registered = await_set(&mut s, leg.pin, 3);
            assert!(
                is_symbol(&s, registered, "registered"),
                "{executors:?}: {registration}"
            );
            assert!(s.interp.authority.read().allocation_lease(lease).is_none());
            await_no_registrations(&mut s);
            s.interp.pinned().pop();
        }
    }
}

#[test]
fn a_cancelled_wait_leaves_the_operation_unperformed() {
    // ADR-019 F.3 (§4.16.6 "Waiting and cancellation"): a write waiting in the storage's queue and
    // a bytecode access waiting under a `ReExecute` frame for another attempt's transaction-local
    // grant are cancelled: each wait is a cancellation point, each task ends cancelled, nothing
    // of either operation is performed, their registrations left with their frames — the ticket,
    // the storage no longer pending, the lease queue's entry — and the grant is unaffected. After
    // the return the cell is unchanged.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        let answer = s.eval_on(
            leg.pin,
            "| cells task | cells := self. \
             task := Task execute: [ Processor activeProcess name: 'tlCancelled'. \
                (cells at: 2) at: 1 put: 9 ]. \
             [ RuntimeDiagnostics processes anySatisfy: [ :row | \
                (row at: 2) = 'tlCancelled' and: [ (row at: 5) == #access ] ] ] \
                whileFalse: [ Processor yield ]. \
             task cancel. \
             task awaitOutcome isCancelled ifTrue: [ 1 ] ifFalse: [ 0 ]",
        );
        assert_eq!(
            answer,
            int(1),
            "{executors:?}: the waiting write ended cancelled"
        );
        assert_eq!(
            state_of(&s, storage_in(&s, leg.pin, 1)) & so::PENDING_EXTERNAL,
            0,
            "{executors:?}: the ticket left, the storage no longer pending"
        );
        assert_eq!(all_registrations(&s), (0, 0, 0, 0), "{executors:?}");
        assert!(
            s.interp.ledger.lease(lease).is_some(),
            "{executors:?}: the grant lives on"
        );
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. 0");
        await_set(&mut s, leg.pin, 2);
        assert_eq!(
            small(cells::read_cell(&s.heap, storage_in(&s, leg.pin, 1), 0).unwrap()),
            0,
            "{executors:?}: the cancelled write never happened"
        );
        s.interp.pinned().pop();

        // A bytecode access waiting under its ReExecute frame.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg(&mut s, "oc addLast: 7. oc size", "#idle");
        let [lease, _] = grant_both_regions(&mut s, &leg);
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        await_wait(&mut s, leg.owner_one, "access");
        assert_eq!(
            all_registrations(&s).3,
            1,
            "{executors:?}: one waiter for the grant"
        );
        // The owner is a task whose creator, the opening doit, has ended, so nobody holds the
        // task to cancel it: the request is recorded on its word, as `Task >> cancel` records it,
        // and the target woken, which delivers it at the ReExecute frame's safepoint.
        s.interp
            .sched
            .with_process(leg.owner_one, |p| p.cancel.request());
        s.interp.sched.wake(leg.owner_one);
        let deadline = Instant::now() + Duration::from_secs(120);
        while s
            .interp
            .sched
            .slot(leg.owner_one)
            .is_some_and(|slot| slot.state() != mt_sched::SlotState::Terminal)
        {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: the owner never ended"
            );
            s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
        }
        assert_eq!(
            all_registrations(&s).3,
            0,
            "{executors:?}: the ReExecute frame's registration left with it"
        );
        assert!(
            s.interp.ledger.lease(lease).is_some(),
            "{executors:?}: the grant lives on"
        );
        s.eval("Checkpoint reach: #tlRelease. 0");
        await_set(&mut s, leg.pin, 4);
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn an_independent_authority_change_is_caught_at_revalidation() {
    // ADR-019 F.3 (§4.16.6 "Revalidation after suspension": "outstanding ordinary grants"; "It may
    // succeed, or fail for an independently valid reason"): a write waits for another attempt's
    // read-only transaction-local grant; meanwhile the manager lends the storage read-only,
    // ordinarily, to a child — compatible with the read-only grant. When the transaction-local
    // grant returns, the woken write executes again from its start, meets the ordinary grant and
    // signals `AccessSuspended`, the independent reason, which it did not before; the cell is
    // unchanged.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        start_writer(&mut s, leg.pin, "tlWriter", 7, 4);
        // The manager lends the storage read-only: cell 6 asks for it, cell 7 says it holds.
        // Read afresh at each use: an evaluation may collect, and the collector moves objects.
        let storage = |s: &ExecSession| storage_in(s, leg.pin, 1);
        cells::write_cell(
            &s.heap,
            storage_of(&s, s.interp.pinned_roots()[leg.pin]),
            5,
            int(1),
        )
        .expect("the request is written");
        s.eval("Checkpoint reach: #tlManagerGo. 0");
        await_set(&mut s, leg.pin, 6);
        assert_eq!(
            state_of(&s, storage(&s)) & so::READONLY_COUNT_MASK,
            2,
            "{executors:?}: two read-only grants, one of each class"
        );
        assert_eq!(
            small(cell_at(&s, leg.pin, 3)),
            0,
            "{executors:?}: still waiting"
        );
        s.eval("Checkpoint reach: #tlRelease. 0");
        let fault = await_set(&mut s, leg.pin, 3);
        assert!(
            is_symbol(&s, fault, "AccessSuspended"),
            "{executors:?}: caught at revalidation"
        );
        // The borrower ends; the cell was never written.
        cells::write_cell(
            &s.heap,
            storage_of(&s, s.interp.pinned_roots()[leg.pin]),
            7,
            int(1),
        )
        .expect("the release is written");
        await_no_registrations(&mut s);
        let deadline = Instant::now() + Duration::from_secs(120);
        while cells::has_grants(&s.heap, storage(&s)) {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: the borrow never ended"
            );
            s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
        }
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 0).unwrap()),
            0,
            "{executors:?}: unchanged"
        );
        s.interp.pinned().pop();
    }
}

#[test]
fn a_waiting_write_goes_on_to_wait_for_the_transaction_local_grant_that_is_left() {
    // §4.16.6 "Progress"; ADR-019 F.3 with its amendment on the waiting accesses' turn; ADR-020 I.5:
    // `awaitAt:put:` waits under an ordinary read-only grant and an attempt's read-only
    // transaction-local one. While the ordinary one lives it holds nobody back: that grant returns
    // only when its holder settles. When it has returned, the write is woken although the other
    // grant still suspends it, and waits on for that one, registered in the storage's pending count
    // — the storage pending external —, so that no further transaction-local grant passes it. That
    // grant's return lets it write.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        let write = |s: &ExecSession, cell: usize| {
            cells::write_cell(
                &s.heap,
                storage_of(s, s.interp.pinned_roots()[leg.pin]),
                cell,
                int(1),
            )
            .expect("the request is written")
        };
        // The manager lends the storage read-only: cell 6 asks for it, cell 7 says it holds, cell 8
        // ends it.
        write(&s, 5);
        s.eval("Checkpoint reach: #tlManagerGo. 0");
        await_set(&mut s, leg.pin, 6);
        start_write(&mut s, leg.pin, "tlWriter", "awaitAt: 1 put: 7", 4);
        let pending =
            |s: &ExecSession| state_of(s, storage_in(s, leg.pin, 1)) & so::PENDING_EXTERNAL != 0;
        assert!(
            !pending(&s),
            "{executors:?}: it waits for the ordinary grant"
        );
        write(&s, 7);
        let deadline = Instant::now() + Duration::from_secs(60);
        while !pending(&s) {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: the write never waited on for the transaction-local grant"
            );
            s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
        }
        assert_eq!(
            small(cell_at(&s, leg.pin, 3)),
            0,
            "{executors:?}: still waiting"
        );
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            7,
            "{executors:?}: written"
        );
        await_no_registrations(&mut s);
        assert!(!pending(&s), "{executors:?}");
        s.interp.pinned().pop();
    }
}

#[test]
fn the_pending_count_stops_a_re_grant() {
    // ADR-019 F.3, Fairness (§4.16.6 "Progress"); ADR-020 I.5 (slice WS-A10.1): while an external
    // write waits for another transaction's read-only transaction-local grant over a storage, its
    // local ticket is registered in the storage's pending count — the storage pending external —,
    // and a second transaction's read-only transaction-local grant over it — compatible by mode —
    // is refused as an internal conflict (`LocalConflict::Pending`), installing nothing. The
    // refused attempt retries, as the grant API's caller retries it, and waits at its retry point
    // among the count's waiters (`RetryWait::Pending`, an `#access` wait behind the writer) until
    // the registration goes: the first grant's return wakes the write, which performs and leaves,
    // and the retried attempt's next grant follows that write. Over a region the waiting owner
    // registers in its footprint's count, which refuses the second transaction's grant the same
    // way — past the first grant's return — until the owner's re-executed access has its verdict.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        )
        .expect("the first grant is accepted");
        start_writer(&mut s, leg.pin, "tlWriter", 7, 4);
        let writer = pid_named(&mut s, "tlWriter");
        // The second attempt, held inside its attempt at #tlSecondHold, then at #tlSecondRegrant.
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ Processor activeProcess name: 'tlSecond'. \
                cells at: 6 put: (Transaction atomic: [ Checkpoint await: #tlSecondHold. \
                    Checkpoint await: #tlSecondRegrant. (cells at: 2) at: 1 ]) ]. 0",
        );
        assert_eq!(answer, int(0));
        let second = pid_named(&mut s, "tlSecond");
        await_wait(&mut s, second, "checkpoint");
        // Read afresh at each use: an evaluation may collect, and the collector moves objects.
        let storage = |s: &ExecSession| storage_in(s, leg.pin, 1);
        let refused = grant_local(
            &mut s,
            second,
            Some(leg.manager),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        );
        let Err(LocalGrantRefusal::Refused(GrantRefusal {
            local: Some(LocalConflict::Pending(at, _)),
            ..
        })) = refused
        else {
            panic!("{executors:?}: a pending storage refuses the re-grant: {refused:?}");
        };
        assert_eq!(at, PendingKey::Storage(storage(&s)), "{executors:?}");
        assert_eq!(
            state_of(&s, storage(&s)) & so::READONLY_COUNT_MASK,
            1,
            "{executors:?}: nothing installed"
        );
        assert!(local_grants_of(&s, second).is_empty(), "{executors:?}");
        let wait = refused
            .unwrap_err()
            .retry_wait()
            .expect("an internal conflict");
        let key = PendingKey::Storage(storage(&s));
        assert!(
            matches!(wait, RetryWait::Pending { key: at, .. } if at == key),
            "{executors:?}: {wait:?}"
        );
        retry_held(&mut s, second, wait);
        s.eval("Checkpoint reach: #tlSecondHold. 0");
        let WaitReason::Access(queue) = await_wait(&mut s, second, "access") else {
            unreachable!()
        };
        assert_eq!(
            s.interp.authority.read().access_dependency(queue, second),
            AccessDependency::Behind(writer),
            "{executors:?}: the retried attempt waits behind the pending writer"
        );
        // The manager stays parked, the issuer of the re-grant below.
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            7,
            "{executors:?}: written"
        );
        await_wait(&mut s, second, "checkpoint");
        let regranted = grant_local(
            &mut s,
            second,
            Some(leg.manager),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        );
        assert!(regranted.is_ok(), "{executors:?}: {regranted:?}");
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 0).unwrap()),
            7,
            "{executors:?}: the re-grant followed the waiting write"
        );
        s.eval("Checkpoint reach: #tlSecondRegrant. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 5)),
            7,
            "{executors:?}: the second attempt committed, reading the write"
        );
        await_no_registrations(&mut s);
        s.interp.pinned().pop();

        // Over a region: the waiting owner registers in the footprint's pending count. It waits
        // again after its write, parked, the issuer of the re-grant.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg(
            &mut s,
            "oc addLast: 7. Checkpoint await: #tlOwnerAgain. oc size",
            "#idle",
        );
        let first = grant_local(
            &mut s,
            leg.holder,
            Some(leg.owner_one),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        )
        .expect("the first grant is accepted");
        let key = key_of(&s, first);
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        await_wait(&mut s, leg.owner_one, "access");
        assert_eq!(
            registered(&s, key),
            [(leg.owner_one, PendingWaiter::Ordinary)],
            "{executors:?}: the waiter registered in the footprint's count"
        );
        let answer = s.eval(
            "Task execute: [ Processor activeProcess name: 'tlSecondRegion'. \
                Transaction atomic: [ Checkpoint await: #tlSecondRegionHold. 0 ] ]. 0",
        );
        assert_eq!(answer, int(0));
        let second = pid_named(&mut s, "tlSecondRegion");
        await_wait(&mut s, second, "checkpoint");
        // The owner's context: it is parked on its wait, in its slot.
        let refused = grant_local(
            &mut s,
            second,
            Some(leg.owner_one),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        );
        assert!(
            matches!(
                refused,
                Err(LocalGrantRefusal::Refused(GrantRefusal {
                    local: Some(LocalConflict::Pending(at, _)),
                    ..
                })) if at == key
            ),
            "{executors:?}: the count refuses the re-grant: {refused:?}"
        );
        s.eval("Checkpoint reach: #tlRelease. 0");
        // The owner's write performed once the grant returned — its registration released by the
        // re-executed access itself —; it waits again.
        await_wait(&mut s, leg.owner_one, "checkpoint");
        assert!(
            registered(&s, key).is_empty(),
            "{executors:?}: released after the re-executed access"
        );
        let regranted = grant_local(
            &mut s,
            second,
            Some(leg.owner_one),
            LeaseKind::ReadOnly,
            leg.pin,
            0,
        );
        assert!(regranted.is_ok(), "{executors:?}: {regranted:?}");
        // A read under the read-only grant proceeds.
        s.eval("Checkpoint reach: #tlOwnerAgain. 0");
        assert_eq!(small(await_set(&mut s, leg.pin, 2)), 1, "{executors:?}");
        s.eval("Checkpoint reach: #tlSecondRegionHold. 0");
        await_no_registrations(&mut s);
        let deadline = Instant::now() + Duration::from_secs(120);
        while s.interp.ledger.has_leases() {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: a lease outlived its attempt"
            );
            s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
        }
        s.interp.pinned().pop();
    }
}

#[test]
fn an_attempts_retry_abort_and_cancellation_return_the_grant() {
    // ADR-019 F.3, B.6 step 2, B.7 (§4.11.6: every such grant ends before the transaction
    // "delivers an outcome across its abort boundary"; §4.16.5: "parent retry ... returns their
    // grants"): a code change retries the holding attempt when its hold is released — the
    // rollback returns the grant and the waiting write performs while the retried attempt waits
    // in its next attempt, uncommitted —; an `Error` aborts it, and the abort's rollback returns
    // the grant before the reconstructed failure reaches the handler outside; a cancellation
    // delivered while it waits inside its attempt rolls it back, returning the grant (§4.16.5:
    // "rollback restores authority only after discarded executions can no longer use it"), and
    // the holder ends cancelled.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "Checkpoint await: #tlAfterRetry. #committed");
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        start_writer(&mut s, leg.pin, "tlWriter", 7, 4);
        // A code modification dooms the open attempt (B.10): its next send retries it.
        s.eval("TransactionCodeChangeFixture install: #answerNew. 0");
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            7,
            "{executors:?}: the write performed"
        );
        await_wait(&mut s, leg.holder, "checkpoint");
        let retries = s
            .interp
            .sched
            .with_process(leg.holder, |p| p.attempt.as_ref().map(|a| a.retries))
            .flatten();
        assert_eq!(
            retries,
            Some(1),
            "{executors:?}: the holder waits in its second attempt"
        );
        assert_eq!(
            small(cell_at(&s, leg.pin, 2)),
            0,
            "{executors:?}: not committed yet"
        );
        assert_eq!(
            s.interp.ledger.lease(lease),
            None,
            "{executors:?}: returned by the retry"
        );
        s.eval("Checkpoint reach: #tlAfterRetry. 0");
        let outcome = await_set(&mut s, leg.pin, 2);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();

        // The abort; the holder outlives it, parked at `#tlHolderEnd`, so the return observed
        // is the rollback's, not its settlement's.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg_then(
            &mut s,
            "Error signal: 'abort'",
            "Checkpoint await: #tlHolderEnd",
        );
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        start_writer(&mut s, leg.pin, "tlWriter", 8, 4);
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. 0");
        let outcome = await_set(&mut s, leg.pin, 2);
        assert!(is_symbol(&s, outcome, "aborted"), "{executors:?}");
        assert_eq!(small(await_set(&mut s, leg.pin, 3)), 8, "{executors:?}");
        await_wait(&mut s, leg.holder, "checkpoint");
        assert_eq!(
            s.interp.ledger.lease(lease),
            None,
            "{executors:?}: returned by the abort"
        );
        await_no_registrations(&mut s);
        s.eval("Checkpoint reach: #tlHolderEnd. 0");
        s.interp.pinned().pop();

        // The cancellation: the holder, cancelled while it waits inside its attempt — the
        // request recorded on its word and the target woken, as `Task >> cancel` does —, rolls
        // back, which returns the grant, and ends cancelled, delivering no outcome; the waiting
        // write performs.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        start_writer(&mut s, leg.pin, "tlWriter", 9, 4);
        s.interp
            .sched
            .with_process(leg.holder, |p| p.cancel.request());
        s.interp.sched.wake(leg.holder);
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            9,
            "{executors:?}: the write performed"
        );
        assert_eq!(
            s.interp.ledger.lease(lease),
            None,
            "{executors:?}: returned by the cancellation"
        );
        assert_eq!(
            small(cell_at(&s, leg.pin, 2)),
            0,
            "{executors:?}: the cancelled holder delivered no outcome"
        );
        s.eval("Checkpoint reach: #tlManagerGo. 0");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn another_attempt_meeting_a_transaction_local_grant_retries() {
    // ADR-019 F.3, B.6, B.9 (§4.16.6 option 3: "Recover a conflicting transactional attempt
    // through ordinary internal conflict handling"; "An external transactional operation uses its
    // transaction's recovery and cancellation rules"): an `at:put:` inside another transaction
    // under the exclusive transaction-local grant neither waits in its attempt nor signals: the
    // attempt retries and waits at its retry point for the grant's return (`RetryWait::Lease`, an
    // `#access` wait in the grant's lease queue, outside the storage's), and after the holder's
    // commit its next attempt writes and commits.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(&mut s, "#committed");
        let mark = s.attempt_mark();
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ Processor activeProcess name: 'tlOther'. \
                cells at: 4 put: ([ Transaction atomic: [ (cells at: 2) at: 1 put: 5 ] ] \
                    on: Error do: [ :e | e class name asSymbol ]) ]. 0",
        );
        assert_eq!(answer, int(0));
        let other = pid_named(&mut s, "tlOther");
        let WaitReason::Access(queue) = await_wait(&mut s, other, "access") else {
            unreachable!()
        };
        {
            let tables = s.interp.authority.read();
            let queues = tables.access_queues();
            assert_eq!(
                queues.lease(queue),
                Some(lease),
                "{executors:?}: the lease's queue"
            );
            assert_eq!(queues.lease_waiters(queue), [other], "{executors:?}");
            assert_eq!(queues.waiting(), 0, "{executors:?}: no ticket");
            assert_eq!(
                tables.access_dependency(queue, other),
                AccessDependency::Holders(vec![leg.holder]),
                "{executors:?}"
            );
            // ADR-020 I.5: the doomed transaction registers with its age in the storage's
            // pending count, not as an ordinary waiter: the storage is not pending external.
            let key = tables.grant(lease).map(|g| g.pending_key()).unwrap();
            assert!(
                matches!(
                    queues.pending_registrations(key),
                    [PendingRegistration {
                        pid,
                        waiter: PendingWaiter::Transaction { .. },
                        ..
                    }] if *pid == other
                ),
                "{executors:?}: {:?}",
                queues.pending_registrations(key)
            );
            assert!(
                !queues.pending_external(storage_in(&s, leg.pin, 1)),
                "{executors:?}"
            );
        }
        assert_eq!(small(cell_at(&s, leg.pin, 3)), 0, "{executors:?}");
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            5,
            "{executors:?}: committed"
        );
        let storage = storage_in(&s, leg.pin, 1);
        assert_eq!(small(cells::read_cell(&s.heap, storage, 0).unwrap()), 5);
        assert!(
            s.attempts_since(mark) >= 2,
            "{executors:?}: the other transaction retried"
        );
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

// ---------------------------------------------------------------------------------------------
// Slice WS-A10.1: transaction-local grants that know their family (ADR-020 I.1, I.3, I.5, I.7,
// D.3; spec stage 6)
// ---------------------------------------------------------------------------------------------

#[test]
fn the_holder_writes_through_its_redo_a_sibling_meets_ownership_error_and_an_external_write_waits()
{
    // ADR-020 I.1, I.3 (§20.13; §4.16.6): under a transaction-local exclusive grant the storage
    // keeps its class — `EXCLUSIVE_ACTIVE`, every orec `Unlocked` at its version. The holder, its
    // context carrying the lease as a materialised member's will (WS-F4.1), writes a cell and
    // reads it back through TL2: the read answers the write, and the cell is unchanged and no
    // orec touched until the commit. A sibling — another execution of the same transaction, its
    // context's family the holder's age (set by the harness: F4.1's members' work) — meets
    // `OwnershipError`, not `AccessSuspended`: within the transaction the accepted plan rules.
    // An external ordinary write coordinates: it waits as a local ticket. The commit returns the
    // grant without a version change before it writes the holder's cell back; the external write
    // performs after the return; the cells nobody wrote keep their versions.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(
            &mut s,
            "[ :ref | ref at: 2 put: 9. \
                [ :read | Checkpoint reach: #tlWrote. Checkpoint await: #tlWritten. read ] \
                    value: (ref at: 2) ] \
                value: (cells at: 2)",
        );
        let storage = |s: &ExecSession| storage_in(s, leg.pin, 1);
        let versions = orecs_of(&s, storage(&s));
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(leg.manager),
            LeaseKind::Exclusive,
            leg.pin,
            0,
        )
        .expect("the grant is accepted");
        assert_ne!(
            state_of(&s, storage(&s)) & so::EXCLUSIVE_ACTIVE,
            0,
            "{executors:?}"
        );
        assert_eq!(
            orecs_of(&s, storage(&s)),
            versions,
            "{executors:?}: the orecs stay Unlocked"
        );
        let age = age_of(&s, leg.holder);
        with_parked(&s, leg.holder, |p| p.authority.leases.push(lease));
        // The sibling, inside an attempt of its own, which the harness puts in the holder's
        // transaction.
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ Processor activeProcess name: 'tlSibling'. \
                cells at: 5 put: (Transaction atomic: [ Checkpoint await: #tlSiblingGo. \
                    [ (cells at: 2) at: 2 put: 7 ] \
                        on: OwnershipError do: [ :e | e class name asSymbol ] ]) ]. 0",
        );
        assert_eq!(answer, int(0));
        let sibling = pid_named(&mut s, "tlSibling");
        await_wait(&mut s, sibling, "checkpoint");
        with_parked(&s, sibling, |p| p.authority.enter_transaction(age));
        s.eval("Checkpoint reach: #tlRelease. Checkpoint reach: #tlSiblingGo. 0");
        let verdict = await_set(&mut s, leg.pin, 4);
        assert!(
            is_symbol(&s, verdict, "OwnershipError"),
            "{executors:?}: the sibling meets OwnershipError"
        );
        await_arrival(&mut s, leg.holder, "tlWrote");
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 1).unwrap()),
            0,
            "{executors:?}: the holder's write is tentative"
        );
        assert_eq!(
            orecs_of(&s, storage(&s)),
            versions,
            "{executors:?}: no orec touched"
        );
        // An external ordinary write coordinates: a local ticket.
        let writer = start_writer(&mut s, leg.pin, "tlWriter", 7, 4);
        let Some(WaitReason::Access(queue)) = wait_of(&s, writer) else {
            panic!("{executors:?}: the writer waits on #access");
        };
        {
            let tables = s.interp.authority.read();
            let tickets = tables.access_queues().tickets(queue);
            assert_eq!(
                tickets.iter().map(|t| (t.pid, t.local)).collect::<Vec<_>>(),
                [(writer, true)],
                "{executors:?}"
            );
        }
        // The member's end takes the lease from its context (WS-F4.1); the commit returns it.
        with_parked(&s, leg.holder, |p| {
            p.authority.leases.retain(|&l| l != lease)
        });
        s.eval("Checkpoint reach: #tlWritten. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(
            small(await_set(&mut s, leg.pin, 2)),
            9,
            "{executors:?}: the holder read its own write"
        );
        assert_eq!(
            small(await_set(&mut s, leg.pin, 3)),
            7,
            "{executors:?}: the external write performed"
        );
        assert_eq!(s.interp.ledger.lease(lease), None, "{executors:?}");
        assert_eq!(small(cells::read_cell(&s.heap, storage(&s), 0).unwrap()), 7);
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 1).unwrap()),
            9,
            "{executors:?}: committed"
        );
        assert_eq!(
            orecs_of(&s, storage(&s))[2..],
            versions[2..],
            "{executors:?}: the return changed no version"
        );
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn a_transaction_waiting_on_younger_grants_performs_at_the_next_return() {
    // ADR-020 I.5 (§4.16.6 "Progress"; ADR-019 B.9, older wins): a transaction whose write meets
    // a younger transaction's read-only transaction-local grant retries and registers with its
    // age in the storage's pending count. A still younger transaction's read-only grant over the
    // storage — compatible by mode, so that without the count the younger grants could take
    // turns for ever — is refused by the count as an internal conflict (`LocalConflict::Pending`),
    // installing nothing, and its attempt waits at its retry point among the count's waiters
    // (`RetryWait::Pending`, behind the older transaction). At the next return the older
    // transaction writes and commits; its registration goes with its transaction, and the
    // younger one's re-grant follows its write.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let answer = s.eval(
            "| cells | cells := SharedStorage size: 8 initial: 0. \
             Task execute: [ | control | \
                Processor activeProcess name: 'tlManager'. \
                control := SharedStorage managedSize: 4 initial: 0. \
                cells at: 1 put: control footprint. \
                cells at: 2 put: control readWrite. \
                Checkpoint await: #tlManagerGo ]. \
             [ (cells at: 2) = 0 ] whileTrue: [ Processor yield ]. \
             cells",
        );
        s.interp.pinned().push(answer);
        let pin = s.interp.pinned_roots().len() - 1;
        let manager = pid_named(&mut s, "tlManager");
        await_wait(&mut s, manager, "checkpoint");
        // Three transactions, started in age order, each held inside its first attempt.
        let start = |s: &mut ExecSession, name: &str, k: usize, body: &str| -> Pid {
            let answer = s.eval_on(
                pin,
                &format!(
                    "| cells | cells := self. \
                     Task execute: [ Processor activeProcess name: '{name}'. \
                        cells at: {k} put: (Transaction atomic: [ \
                            Checkpoint await: #{name}Go. {body} ]) ]. 0"
                ),
            );
            assert_eq!(answer, int(0));
            let pid = pid_named(s, name);
            await_wait(s, pid, "checkpoint");
            pid
        };
        let old = start(&mut s, "tlOld", 3, "(cells at: 2) at: 1 put: 11. #old");
        let young = start(&mut s, "tlYoung", 4, "#young");
        let younger = start(
            &mut s,
            "tlYounger",
            5,
            "Checkpoint await: #tlYoungerRegrant. (cells at: 2) at: 1",
        );
        let ages = [age_of(&s, old), age_of(&s, young), age_of(&s, younger)];
        assert!(
            ages[0] < ages[1] && ages[1] < ages[2],
            "{executors:?}: {ages:?}"
        );
        // Read afresh at each use: an evaluation may collect, and the collector moves objects.
        let storage = |s: &ExecSession| storage_in(s, pin, 1);
        let key = |s: &ExecSession| PendingKey::Storage(storage(s));
        let lease = grant_local(&mut s, young, Some(manager), LeaseKind::ReadOnly, pin, 0)
            .expect("the young transaction's grant is accepted");
        assert_eq!(key_of(&s, lease), key(&s), "{executors:?}");
        s.eval("Checkpoint reach: #tlOldGo. 0");
        await_wait(&mut s, old, "access");
        assert_eq!(
            registered(&s, key(&s)),
            [(old, PendingWaiter::Transaction { age: ages[0] })],
            "{executors:?}: the doomed transaction registered with its age"
        );
        let refused = grant_local(&mut s, younger, Some(manager), LeaseKind::ReadOnly, pin, 0);
        let Err(LocalGrantRefusal::Refused(GrantRefusal {
            local: Some(LocalConflict::Pending(at, _)),
            ..
        })) = refused
        else {
            panic!("{executors:?}: the count refuses the younger grant: {refused:?}");
        };
        assert_eq!(at, key(&s), "{executors:?}");
        assert_eq!(
            state_of(&s, storage(&s)) & so::READONLY_COUNT_MASK,
            1,
            "{executors:?}: nothing installed"
        );
        let wait = refused
            .unwrap_err()
            .retry_wait()
            .expect("an internal conflict");
        assert!(
            matches!(wait, RetryWait::Pending { key: at, .. } if at == key(&s)),
            "{executors:?}: {wait:?}"
        );
        retry_held(&mut s, younger, wait);
        s.eval("Checkpoint reach: #tlYoungerGo. 0");
        let WaitReason::Access(queue) = await_wait(&mut s, younger, "access") else {
            unreachable!()
        };
        assert_eq!(
            s.interp.authority.read().access_dependency(queue, younger),
            AccessDependency::Behind(old),
            "{executors:?}: the younger transaction waits behind the older one"
        );
        // The next return: the young transaction commits.
        s.eval("Checkpoint reach: #tlYoungGo. 0");
        let outcome = await_set(&mut s, pin, 2);
        assert!(
            is_symbol(&s, outcome, "old"),
            "{executors:?}: the older transaction committed at the next return"
        );
        assert_eq!(
            small(cells::read_cell(&s.heap, storage(&s), 0).unwrap()),
            11
        );
        // Its registration went with its transaction: the younger one's next attempt holds at
        // #tlYoungerRegrant.
        await_wait(&mut s, younger, "checkpoint");
        assert!(registered(&s, key(&s)).is_empty(), "{executors:?}");
        let regranted = grant_local(&mut s, younger, Some(manager), LeaseKind::ReadOnly, pin, 0);
        assert!(regranted.is_ok(), "{executors:?}: {regranted:?}");
        s.eval("Checkpoint reach: #tlYoungerRegrant. Checkpoint reach: #tlManagerGo. 0");
        assert_eq!(
            small(await_set(&mut s, pin, 4)),
            11,
            "{executors:?}: the younger transaction read the older one's write"
        );
        let young_outcome = await_set(&mut s, pin, 3);
        assert!(is_symbol(&s, young_outcome, "young"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn a_grant_over_a_shared_region_advances_the_shared_epoch() {
    // ADR-020 I.7 (ADR-019 J.6): `establish_local_grant` over a footprint of a shared region of
    // ordinary objects accepts inside a round that flushes every cache — the shared epoch
    // advanced, so a `Verdict::Shared` cached by a process the round's flush did not reach is
    // stale —, over an owned region's footprint with the parked caches' flush alone, the epoch
    // unchanged. A writer of the shared region that cached its verdict and spins, runnable, meets
    // the grant at its next write: it waits, as an external ordinary execution, and writes after
    // the holder's commit.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let answer = s.eval(
            "| cells | cells := SharedStorage size: 8 initial: 0. \
             Task execute: [ | region | \
                Processor activeProcess name: 'tlOwner'. \
                region := OwnedRegion create. \
                cells at: 1 put: region control wholeRegionFootprint. \
                Checkpoint await: #tlOwnerGo ]. \
             Task execute: [ | shared object | \
                Processor activeProcess name: 'tlSharedManager'. \
                shared := SharedRegion create. \
                object := shared allocateDuring: [ Array with: 0 ]. \
                Task execute: [ Processor activeProcess name: 'tlSharedWriter'. \
                    object at: 1 put: 1. cells at: 3 put: 1. \
                    [ (cells at: 4) = 0 ] whileTrue: [ Processor yield ]. \
                    object at: 1 put: 2. cells at: 5 put: (object at: 1) ]. \
                cells at: 2 put: shared control wholeRegionFootprint. \
                Checkpoint await: #tlSharedGo ]. \
             [ (cells at: 1) = 0 or: [ (cells at: 2) = 0 or: [ (cells at: 3) = 0 ] ] ] \
                whileTrue: [ Processor yield ]. \
             Task execute: [ Processor activeProcess name: 'tlHolder'. \
                cells at: 6 put: ([ Transaction atomic: [ \
                    Checkpoint await: #tlRelease. #committed ] ] \
                    on: Error do: [ :e | #aborted ]) ]. \
             cells",
        );
        s.interp.pinned().push(answer);
        let pin = s.interp.pinned_roots().len() - 1;
        let owner = pid_named(&mut s, "tlOwner");
        let manager = pid_named(&mut s, "tlSharedManager");
        let holder = pid_named(&mut s, "tlHolder");
        for pid in [owner, manager, holder] {
            await_wait(&mut s, pid, "checkpoint");
        }
        let epoch = s.interp.authority.shared_epoch();
        grant_local(&mut s, holder, Some(owner), LeaseKind::ReadOnly, pin, 0)
            .expect("the owned region's grant is accepted");
        assert_eq!(
            s.interp.authority.shared_epoch(),
            epoch,
            "{executors:?}: over an owned region the epoch stays"
        );
        let lease = grant_local(&mut s, holder, Some(manager), LeaseKind::Exclusive, pin, 1)
            .expect("the shared region's grant is accepted");
        assert!(
            s.interp.authority.shared_epoch() > epoch,
            "{executors:?}: over a shared region the epoch advanced"
        );
        // The writer, its shared verdict cached, writes again: it waits for the grant.
        s.eval_on(pin, "self at: 4 put: 1. 0");
        let writer = pid_waiting(&mut s, "tlSharedWriter", "access");
        assert_eq!(
            registered(&s, key_of(&s, lease)),
            [(writer, PendingWaiter::Ordinary)],
            "{executors:?}"
        );
        assert_eq!(small(cell_at(&s, pin, 4)), 0, "{executors:?}: unperformed");
        s.eval(
            "Checkpoint reach: #tlRelease. Checkpoint reach: #tlOwnerGo. \
             Checkpoint reach: #tlSharedGo. 0",
        );
        assert_eq!(
            small(await_set(&mut s, pin, 4)),
            2,
            "{executors:?}: written after the return"
        );
        let outcome = await_set(&mut s, pin, 5);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

#[test]
fn a_closed_childs_witness_records_its_verdicts_with_their_deciders() {
    // ADR-020 D.3, A.3 (D35 question 10): an attempt that is a closed child's record — its member
    // link set by the harness, as WS-F4.1's members will carry one — records in its witness
    // every authority verdict its checks take, each with the authority that decided it: the
    // establishment of a transaction-local grant (the plan check: admitted by its own authority,
    // or refused by a live ordinary grant, `External`); its accesses to the granted storage while
    // its context lacks the lease — the family's `OwnershipError`, decided by the parent while
    // the grant has no position, by the grant's position once one is recorded
    // (`set_grant_position`) —; a write the manager's ordinary read-only borrow suspends
    // (`AccessSuspended`, `External`) and a read it admits (`Own`); and the barrier's slow-path
    // verdicts, an owner's refills for its own region (`Own`, by tag). An outer transaction's
    // attempt records nothing.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let leg = open_storage_leg(
            &mut s,
            "[ (cells at: 5) at: 1 ] on: OwnershipError do: [ :e | e class name asSymbol ]. \
             Checkpoint reach: #tlRefused. Checkpoint await: #tlPositioned. \
             [ (cells at: 5) at: 1 put: 4 ] on: OwnershipError do: [ :e | e class name asSymbol ]. \
             [ (cells at: 2) at: 1 put: 3 ] on: OwnershipError do: [ :e | e class name asSymbol ]. \
             (cells at: 2) at: 1. \
             Checkpoint reach: #tlRecorded. Checkpoint await: #tlWitnessed. \
             #committed",
        );
        // A second storage under a second manager: cell 4 its footprint, 5 its reference.
        let answer = s.eval_on(
            leg.pin,
            "| cells | cells := self. \
             Task execute: [ | control | Processor activeProcess name: 'tlManagerTwo'. \
                control := SharedStorage managedSize: 2 initial: 5. \
                cells at: 4 put: control footprint. cells at: 5 put: control readWrite. \
                Checkpoint await: #tlManagerTwoGo ]. \
             [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. 0",
        );
        assert_eq!(answer, int(0));
        let manager_two = pid_named(&mut s, "tlManagerTwo");
        await_wait(&mut s, manager_two, "checkpoint");
        // The first manager lends its storage read-only to a child (cells 6 to 8).
        s.eval_on(
            leg.pin,
            "self at: 6 put: 1. Checkpoint reach: #tlManagerGo. 0",
        );
        assert_eq!(
            small(await_set(&mut s, leg.pin, 6)),
            1,
            "{executors:?}: the borrower holds"
        );
        // The manager, the issuer below, waits in its slot at its scope's join.
        await_wait(&mut s, leg.manager, "scope");
        // The borrow refuses an exclusive establishment: an outer attempt records nothing.
        let establish_over_one = |s: &mut ExecSession| {
            let refused = grant_local(
                s,
                leg.holder,
                Some(leg.manager),
                LeaseKind::Exclusive,
                leg.pin,
                0,
            );
            assert!(
                matches!(
                    refused,
                    Err(LocalGrantRefusal::Refused(GrantRefusal { local: None, .. }))
                ),
                "{executors:?}: the ordinary borrow refuses: {refused:?}"
            );
        };
        establish_over_one(&mut s);
        assert!(verdicts_of(&s, leg.holder).is_empty(), "{executors:?}");
        make_member(&s, leg.holder);
        let lease = grant_local(
            &mut s,
            leg.holder,
            Some(manager_two),
            LeaseKind::Exclusive,
            leg.pin,
            3,
        )
        .expect("the exclusive grant is accepted");
        establish_over_one(&mut s);
        let footprint = s
            .interp
            .authority
            .read()
            .grant(lease)
            .map(|g| g.footprint)
            .unwrap();
        s.eval("Checkpoint reach: #tlRelease. 0");
        await_arrival(&mut s, leg.holder, "tlRefused");
        let scope = ScopeIdx::new(3, 1);
        assert!(
            s.interp
                .authority
                .write()
                .set_grant_position(lease, scope, 2)
        );
        s.eval("Checkpoint reach: #tlPositioned. 0");
        await_arrival(&mut s, leg.holder, "tlRecorded");
        let (one, two) = (storage_in(&s, leg.pin, 1), storage_in(&s, leg.pin, 4));
        let entries = verdicts_of(&s, leg.holder);
        let of_grants: Vec<VerdictEntry> = entries
            .iter()
            .filter(|e| {
                matches!(
                    e.subject,
                    VerdictSubject::Footprint(_) | VerdictSubject::Storage(_)
                )
            })
            .copied()
            .collect();
        let entry = |subject, op, verdict, decider| VerdictEntry {
            subject,
            op,
            verdict,
            decider,
        };
        let Some(VerdictSubject::Footprint(refused_footprint)) =
            of_grants.get(1).map(|e| e.subject)
        else {
            panic!("{executors:?}: the refused establishment's entry: {of_grants:?}");
        };
        assert_ne!(refused_footprint, footprint, "{executors:?}");
        assert_eq!(
            of_grants,
            [
                entry(
                    VerdictSubject::Footprint(footprint),
                    VerdictOp::Establish(LeaseKind::Exclusive),
                    VerdictOutcome::Admitted,
                    Decider::Own
                ),
                entry(
                    VerdictSubject::Footprint(refused_footprint),
                    VerdictOp::Establish(LeaseKind::Exclusive),
                    VerdictOutcome::Refused(mt_core::ErrorCategory::BorrowConflict),
                    Decider::External
                ),
                entry(
                    VerdictSubject::Storage(two),
                    VerdictOp::Read,
                    VerdictOutcome::Fault(AccessFault::Ownership),
                    Decider::Parent
                ),
                entry(
                    VerdictSubject::Storage(two),
                    VerdictOp::Write,
                    VerdictOutcome::Fault(AccessFault::Ownership),
                    Decider::Position { scope, position: 2 }
                ),
                entry(
                    VerdictSubject::Storage(one),
                    VerdictOp::Write,
                    VerdictOutcome::Fault(AccessFault::Suspended),
                    Decider::External
                ),
                entry(
                    VerdictSubject::Storage(one),
                    VerdictOp::Read,
                    VerdictOutcome::Admitted,
                    Decider::Own
                ),
            ],
            "{executors:?}"
        );
        // The borrower returns, the holder commits.
        s.eval_on(
            leg.pin,
            "self at: 8 put: 1. Checkpoint reach: #tlWitnessed. \
             Checkpoint reach: #tlManagerTwoGo. 0",
        );
        let outcome = await_set(&mut s, leg.pin, 2);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();

        // The barrier's slow path: an owner's accesses to its own region inside a closed child's
        // attempt — refills, its caches flushed by its park — go into the witness by tag.
        drop(s);
        let mut s = ExecSession::open(executors);
        let leg = open_region_leg(
            &mut s,
            "Transaction atomic: [ Checkpoint reach: #tlOwnerEntered. \
                Checkpoint await: #tlOwnerInside. oc addLast: 7. \
                Checkpoint reach: #tlOwnerAdded. Checkpoint await: #tlOwnerEnd. oc size ]",
            "#idle",
        );
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        await_arrival(&mut s, leg.owner_one, "tlOwnerEntered");
        make_member(&s, leg.owner_one);
        s.eval("Checkpoint reach: #tlOwnerInside. 0");
        await_arrival(&mut s, leg.owner_one, "tlOwnerAdded");
        let entries = verdicts_of(&s, leg.owner_one);
        for op in [VerdictOp::Read, VerdictOp::Write] {
            assert!(
                entries
                    .iter()
                    .any(|e| matches!(e.subject, VerdictSubject::Tag(_))
                        && e.op == op
                        && e.verdict == VerdictOutcome::Admitted
                        && e.decider == Decider::Own),
                "{executors:?}: a refill's {op:?} entry: {entries:?}"
            );
        }
        s.eval("Checkpoint reach: #tlOwnerEnd. Checkpoint reach: #tlRelease. 0");
        assert_eq!(small(await_set(&mut s, leg.pin, 2)), 1, "{executors:?}");
        await_no_registrations(&mut s);
        s.interp.pinned().pop();
    }
}

// ---------------------------------------------------------------------------------------------
// Slice WS-A12.3: aliases and grants on reissued tags (ADR-022 J row 5; ADR-018 G.3)
// ---------------------------------------------------------------------------------------------

/// The opening of the alias leg, its cells (4) answered: a task named `aliasOwner` creates two
/// regions with an Array each — `kept`'s holding 7, `dropped`'s 9 —, keeps both in process-local
/// variables for the harness to read, and waits at `#aliasOwnerGo`; released, it sets cell 1 and
/// ends, forgotten, its regions retiring with its retirement batch. A task named `aliasWatcher`
/// waits at `#aliasWatcherGo`, parked in its slot, its caches the harness's to inspect; released,
/// it sets cell 2 and ends.
const ALIAS_DOIT: &str = "| cells | cells := SharedStorage size: 4 initial: 0. \
     Task execute: [ | kept dropped | \
        Processor activeProcess name: 'aliasOwner'. \
        kept := OwnedRegion create allocateDuring: [ Array with: 7 with: 0 ]. \
        dropped := OwnedRegion create allocateDuring: [ Array with: 9 with: 0 with: 0 ]. \
        (ProcessLocal default: nil) value: kept. \
        (ProcessLocal default: nil) value: dropped. \
        Checkpoint await: #aliasOwnerGo. \
        cells at: 1 put: 1. #done ]. \
     Task execute: [ Processor activeProcess name: 'aliasWatcher'. \
        Checkpoint await: #aliasWatcherGo. cells at: 2 put: 1. #done ]. \
     cells";

/// Lets the session run, retirement batches forced (ADR-018 G.3), until `tag` has retired with
/// its region's owner.
fn await_retired(s: &mut ExecSession, tag: mt_core::Tag) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while s.interp.authority.retired_tag_kind(tag).is_none() {
        assert!(Instant::now() < deadline, "{tag:?} never retired");
        s.interp.retire_settled(true);
        s.eval("1 to: 50 do: [ :i | Processor yield ]. 0");
    }
}

/// Whether reading and writing the first slot of the object pinned at `pin` — the doits whose
/// `self` it is — both signal `OwnershipError`. Each answer is read before the next doit runs,
/// which may move it.
fn alias_fails(s: &mut ExecSession, pin: usize) -> bool {
    [
        "[ self at: 1 ] on: Error do: [ :e | e class name asSymbol ]",
        "[ self at: 1 put: 3. #written ] on: Error do: [ :e | e class name asSymbol ]",
    ]
    .into_iter()
    .all(|doit| {
        let answer = s.eval_on(pin, doit);
        is_symbol(s, answer, "OwnershipError")
    })
}

#[test]
fn a_retained_alias_keeps_its_retired_tag_and_fails_before_and_after_the_reissue() {
    // ADR-022 J row 5; ADR-018 G.3 and its open question 6 ("reissuing a tag before such a proof
    // is unsound — a retained alias would gain its new owner's authority"); ADR-001's amendment.
    // A task's two regions retire with it while the harness retains an alias into the first — a
    // host's root, as a retained reference is —, and the alias fails, read and write, with
    // `OwnershipError`. A full collection's census — the harness's, or one a collector-stress run
    // takes earlier — proves the second region's tag absent, its Array having died with the task,
    // and keeps the alias's, which a live object carries: the second tag is returned (free, or
    // above the lowered mark), the alias's still retired, awaiting the next census, and a stale
    // admission of the returned tag in a parked process's caches does not survive the round that
    // returned it. Regions created afterwards take the free tags before the mark grows, their
    // owner reads and writes them, and the alias still fails. With the alias dropped, the next
    // census returns its tag too.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        let cells = s.eval(ALIAS_DOIT);
        s.interp.pinned().push(cells);
        let pin = s.interp.pinned_roots().len() - 1;
        let owner = pid_named(&mut s, "aliasOwner");
        let watcher = pid_named(&mut s, "aliasWatcher");
        await_wait(&mut s, owner, "checkpoint");
        await_wait(&mut s, watcher, "checkpoint");
        let arrays = with_parked(&s, owner, |p| {
            p.proc_local
                .iter()
                .map(|&(_, value)| value)
                .collect::<Vec<Oop>>()
        });
        let find = |len: usize, first: i64| {
            *arrays
                .iter()
                .find(|&&a| {
                    a.is_reference()
                        && s.heap.format(a) == mt_core::Format::Pointers
                        && s.heap.len(a) == len
                        && s.heap.slot(a, 0) == int(first)
                })
                .expect("the owner keeps its two Arrays")
        };
        let (kept, dropped) = (find(2, 7), find(3, 9));
        let (alias_tag, dropped_tag) = (s.heap.tag(kept), s.heap.tag(dropped));
        assert_ne!(alias_tag, dropped_tag, "{executors:?}: two regions");
        s.interp.pinned().push(kept);
        let alias = s.interp.pinned_roots().len() - 1;
        let tables = Arc::clone(&s.interp.authority);
        let before = tables.tag_budget();
        // A stale admission of the second region's tag in the parked watcher's caches, which no
        // flush may leave behind once the tag is returned.
        with_parked(&s, watcher, |p| {
            p.authority.admit(dropped_tag, mt_authority::Access::Write)
        });
        // The owner ends, forgotten, and its regions retire with its retirement batch.
        s.eval("Checkpoint reach: #aliasOwnerGo. 0");
        await_set(&mut s, pin, 0);
        await_retired(&mut s, alias_tag);
        assert!(
            alias_fails(&mut s, alias),
            "{executors:?}: the retained alias fails once its region retired"
        );
        assert!(tables.read().awaits_census(alias_tag));
        s.eval("RuntimeDiagnostics collectGarbage. 0");
        {
            // Returned: free, above the lowered mark, or — a collector-stress run's earlier census
            // having returned it — issued again since, to a record of its own.
            let t = tables.read();
            assert!(
                !t.awaits_census(dropped_tag)
                    && (t.is_free_tag(dropped_tag)
                        || dropped_tag.0 >= t.next_tag()
                        || t.subdivision(dropped_tag).is_some()),
                "{executors:?}: the dead Array's tag is returned"
            );
            assert!(
                t.awaits_census(alias_tag),
                "{executors:?}: the alias's tag is kept from the reissue"
            );
            assert!(t.retired_tag_kind(alias_tag).is_some());
            assert!(t.tag_budget().reissued > before.reissued);
        }
        assert!(
            !with_parked(&s, watcher, |p| p
                .authority
                .permits(dropped_tag, mt_authority::Access::Write)),
            "{executors:?}: the round flushed the parked process's caches"
        );
        // Regions created now take the returned tags before the mark grows — the doit's home
        // region and its two regions, three tags —; the new owner reads and writes its objects,
        // and the alias still fails.
        let (free, mark) = (tables.tag_budget().free, tables.next_tag());
        let made = s.ints(
            "| a b | a := OwnedRegion create allocateDuring: [ Array with: 1 ]. \
             b := OwnedRegion create allocateDuring: [ Array with: 2 ]. \
             a at: 1 put: (a at: 1) + 10. b at: 1 put: (b at: 1) + 20. \
             { a at: 1. b at: 1 }",
        );
        assert_eq!(made, [11, 22], "{executors:?}");
        assert_eq!(
            (tables.tag_budget().free, tables.next_tag()),
            (free.saturating_sub(3), mark + 3u32.saturating_sub(free)),
            "{executors:?}: the free tags first, then the mark"
        );
        assert!(
            alias_fails(&mut s, alias),
            "{executors:?}: the retained alias fails after the reissue"
        );
        assert_eq!(s.heap.slot(s.interp.pinned_roots()[alias], 0), int(7));
        assert!(tables.read().awaits_census(alias_tag));
        // The alias dropped, the next census returns its tag too.
        s.interp.pinned().pop();
        s.eval("RuntimeDiagnostics collectGarbage. 0");
        assert!(
            !tables.read().awaits_census(alias_tag),
            "{executors:?}: the alias's tag is returned once nothing carries it"
        );
        s.eval("Checkpoint reach: #aliasWatcherGo. 0");
        await_set(&mut s, pin, 1);
        s.interp.pinned().pop();
    }
}

#[test]
fn transaction_local_grants_over_regions_on_reissued_tags_wait_and_return() {
    // ADR-022 J row 5 and the notes of slice A12.2 ("`tx_grants`' alias tests on a reissued tag
    // meet the grant table as before: a range grant is confirmed by its target's identity, a
    // verdict by tag reads the tag's subdivision record"): regions on reissued tags are lent like
    // any other. Eight tasks each create a region and end; their tags retire and a census returns
    // them; then two owners' regions take returned tags — below the mark the census started from
    // —, an attempt receives exclusive transaction-local grants over both, the owners' bytecode
    // and primitive accesses wait for the grants and complete after the commit returns them, and
    // the regions' records count no range grant afterwards: fresh records.
    for executors in BOTH {
        let mut s = ExecSession::open(executors);
        s.eval(
            "(1 to: 8) do: [ :i | \
                (Task execute: [ OwnedRegion create allocateDuring: [ Array new: 4 ]. #done ]) \
                    awaitOutcome ]. 0",
        );
        let tables = Arc::clone(&s.interp.authority);
        let reissued = tables.tag_budget().reissued;
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut mark = tables.next_tag();
        while tables.tag_budget().reissued < reissued + 8 {
            assert!(
                Instant::now() < deadline,
                "{executors:?}: the tasks' tags never came back"
            );
            mark = mark.max(tables.next_tag());
            s.interp.retire_settled(true);
            s.eval("RuntimeDiagnostics collectGarbage. 0");
        }
        let leg = open_region_leg(
            &mut s,
            "oc addLast: 7. oc size",
            "array at: 1 put: 9. array at: 1",
        );
        let region_of = |s: &ExecSession, k: usize| {
            let footprint = cell_at(s, leg.pin, k);
            let id = FootprintId(small(s.heap.slot(footprint, fd::FOOTPRINT_ID)) as u32);
            tables
                .footprint(id)
                .expect("a whole-region footprint")
                .region
        };
        let regions = [region_of(&s, 0), region_of(&s, 1)];
        for region in regions {
            assert!(
                tables.root_tag(region).0 < mark,
                "{executors:?}: a returned tag, issued again"
            );
        }
        let leases = grant_both_regions(&mut s, &leg);
        s.eval("Checkpoint reach: #tlOwnersGo. 0");
        for (owner, lease) in [leg.owner_one, leg.owner_two].into_iter().zip(leases) {
            let WaitReason::Access(queue) = await_wait(&mut s, owner, "access") else {
                unreachable!()
            };
            assert_eq!(
                tables.read().access_queues().lease(queue),
                Some(lease),
                "{executors:?}: the access met the grant"
            );
        }
        s.eval("Checkpoint reach: #tlRelease. 0");
        assert_eq!(small(await_set(&mut s, leg.pin, 2)), 1, "{executors:?}");
        assert_eq!(small(await_set(&mut s, leg.pin, 3)), 9, "{executors:?}");
        let outcome = await_set(&mut s, leg.pin, 4);
        assert!(is_symbol(&s, outcome, "committed"), "{executors:?}");
        await_no_registrations(&mut s);
        for region in regions {
            // The owner has ended, so its region may have retired since the last collection.
            if tables.region(region).is_some() {
                let root = tables.root_tag(region);
                assert_eq!(
                    tables.subdivision(root).map(|r| r.range_grants),
                    Some(0),
                    "{executors:?}: a fresh record"
                );
            }
        }
        s.interp.pinned().pop();
    }
}
