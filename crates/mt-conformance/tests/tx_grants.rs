//! Transactions meeting ordinary grants under the executors (ADR-019 I.3, R: WS-A9's file), over
//! the kernel image built from `corpus/`.
//!
//! **Slice WS-A9.2b: the waiting forms inside an attempt.** `awaitAt:` and `awaitAt:put:` inside
//! `Transaction atomic:` never wait in the attempt: under a suspending ordinary grant the attempt
//! is rolled back and waits at its retry point, registered among the storage's retry waiters in
//! the authority tables — beside the storage's FIFO, with no ticket —, and a grant's return takes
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
//! - `an_attempt_waits_beside_the_fifo_with_no_ticket`: between two queued writers, a
//!   transaction waits at its retry point registered beside the FIFO — the tickets are the
//!   writers' alone, its wait-chain dependency is the borrower —, and at the return the writers
//!   write in order while the transaction commits.
//!
//! Debug builds arm the settlement guard of `mt_heap::guard`: the holder's settlement returns its
//! lease inside a `NoAllocZone`, so the wake of the retry waiters is proven allocation-free here
//! as well (§27.6.8). A9.3 adds the transaction-local grants of F.3 to this file.

mod tm_support;

use std::time::{Duration, Instant};

use mt_authority::AccessDependency;
use mt_authority::shared as cells;
use mt_core::layout::shared_reference as sr;
use mt_core::{Oop, Pid};
use mt_process::WaitReason;
use tm_support::{ExecSession, Executors, int, scaled, small};

/// What the session's authority tables hold of the waiting forms: the live access queues, their
/// tickets (FIFO waiters) and their retry waiters (ADR-019 I.2, I.3).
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
fn an_attempt_waits_beside_the_fifo_with_no_ticket() {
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
                fifo.retry_waiters(queue),
                [(attempt, mt_authority::Access::Write)],
                "{executors:?}: the transaction waits beside the FIFO"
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
        // W2 wrote after W1 (FIFO), and nothing waits any more.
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
