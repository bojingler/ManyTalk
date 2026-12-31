//! The progress of a transaction that conflicts keep discarding (§16.8.2; ADR-019's amendment "A
//! bound on the discards of a transaction"): where the interpreter counts a transaction's discards,
//! asks for the session's token ([`mt_authority::precedence`]), lets a process that a mark holds
//! back wait, and gives the token back. The executor's part — whom it sets aside while a
//! transaction runs alone, and the steps of a pause — is in [`crate::executor`].
//!
//! | Who is held back | Where | How it waits |
//! |---|---|---|
//! | an ordinary write to shared storage | `mt_authority::shared::plain_write`, `plain_write_unit` | a bytecode under a `ReExecute` frame, a primitive under its `Resend` frame |
//! | a primitive that writes several slots of a shared object | before its first write, for all of them ([`Interpreter::pass_for`]) | as a primitive |
//! | another transaction's commit | after `#atomicBeforeCommit`, before the first lock | its boundary frame |
//! | a release of broader Level 0 | before the first lock | it answers a conflict, and the segment's writes run as ordinary code |
//! | a change of code, an ordinary grant | the primitive's first line, its plan | as a primitive |
//!
//! An access that waits behind one of the transaction's own grants is held back by that grant. As a
//! rule it goes before the next lending of the footprint, which costs the transaction its attempt
//! (ADR-020 I.5). The token's holder passes it when it began to wait after the transaction's first
//! attempt began ([`mt_authority::PendingRegistration::holds_back`]).
//!
//! Each waits before any effect, on `WaitReason::Precedence`, and passes the marks when it is
//! issued again ([`Pass`]), whatever woke it: one pause at most delays it, and a request to cancel
//! ends the wait.
//!
//! **A call of the host may wait in the operating system.** [`Away`] tells the transaction that
//! wants to run alone that such a worker runs nothing, and keeps the worker from going on while
//! that transaction runs.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use mt_authority::precedence::{ALONE_AFTER, Answer, Ended, HOLD_AFTER, Mark, Pass, Precedence};
use mt_authority::tm::{self, Conflict, Validation};
use mt_core::{AttemptId, Oop, Pid, WorkerId};
use mt_heap::Heap;
use mt_process::family::TxRoot;
use mt_process::{Attempt, Marker, NativeKind, Process, ReExecuteWait, WaitReason};
use mt_sched::Scheduler;

use crate::primitives::PrimCall;
use crate::transactions::tx;
use crate::{Interpreter, PrimResult, Step};

/// The worker is in a call of the host, which may wait in the operating system for as long as it
/// likes: it counts as running nothing for a transaction that wants to run alone.
///
/// Dropped without it, by a call that panics, it lets go: the worker counts as before.
struct Away<'a> {
    sched: &'a Scheduler,
    precedence: &'a Precedence,
    worker: WorkerId,
    /// Whether it was in a run.
    ran: bool,
    /// The worker's word is set already.
    settled: bool,
}

impl<'a> Away<'a> {
    /// `worker` is, from here on until [`back`](Self::back).
    ///
    /// While a pause or a debt stands this may be the moment from which nothing can run, which ends
    /// it (`Executor::nothing_runs`). The others look for that when they find nothing to pick, and
    /// may be asleep: one is woken for it.
    fn new(sched: &'a Scheduler, precedence: &'a Precedence, worker: WorkerId) -> Away<'a> {
        let ran = sched.go_away(worker);
        if !precedence.pauses_ordered().none() {
            sched.look_again();
        }
        Away {
            ran,
            sched,
            precedence,
            worker,
            settled: false,
        }
    }

    /// The call has returned. Whether the worker may go on with its process: `false` while a
    /// transaction runs alone; the worker then stays away until its run ends, which it does before
    /// the process's next instruction.
    fn back(mut self) -> bool {
        self.settled = true;
        self.sched.come_back(self.worker, self.ran);
        // The worker's word first and the state then, each in the one order: the transaction, which
        // writes the state and reads the word, sees this worker or is seen by it.
        if !self.precedence.pauses_ordered().alone() {
            return true;
        }
        self.sched.go_away(self.worker);
        false
    }
}

impl Drop for Away<'_> {
    fn drop(&mut self) {
        if !self.settled {
            self.sched.come_back(self.worker, self.ran);
        }
    }
}

impl Interpreter {
    /// Runs `call`, a call of the host that may wait in the operating system, with the worker
    /// [`Away`]. Should a transaction run alone when it returns, a yield is requested, and the
    /// executor sets the process aside until the pause is over. The caller ends the step with what
    /// the call answered, before the next instruction: a primitive by
    /// [`answer_after_a_call`](Self::answer_after_a_call), since a send that follows a send does not
    /// look for the request.
    ///
    /// What is queued behind the process runs on other workers during the call
    /// (`Scheduler::mark_stalled`, §27.2), and no longer: the mark ends with it, also where the worker
    /// stays away.
    ///
    /// It does not wait for the end of the pause here: the caller may be of that transaction's
    /// family, and only the executor can tell. No code of an attempt calls the host, but a process
    /// that ends fatally reports that before its attempt is undone (`Executor::settle`).
    pub(crate) fn in_operating_system<T>(&mut self, call: impl FnOnce(&mut Interpreter) -> T) -> T {
        let sched = Arc::clone(&self.sched);
        let precedence = Arc::clone(self.authority.precedence());
        let away = Away::new(&sched, &precedence, self.worker);
        let answer = {
            let _stalled = sched.mark_stalled();
            call(self)
        };
        if !away.back() {
            self.yield_requested = true;
        }
        answer
    }

    /// The end of the primitive `call` that has called the host: its answer is `value`. Beside a
    /// transaction that runs alone (§16.8.2) the step ends with the answer in its place.
    pub(crate) fn answer_after_a_call(
        &mut self,
        process: &mut Process,
        call: &PrimCall,
        value: Oop,
    ) -> PrimResult {
        if !std::mem::take(&mut self.yield_requested) {
            return PrimResult::Return(value);
        }
        process.stack.truncate(call.base - 1);
        process.stack.push(value);
        PrimResult::Control(Step::Yield)
    }

    /// A pause is over: whom the executor set aside and whom a mark held back goes on, and the next
    /// transaction that asked for the token is woken. Allocates nothing.
    pub(crate) fn pause_ended(&self, mut ended: Ended) {
        self.sched.take_back();
        for pid in ended.held.drain() {
            self.sched.wake(pid);
        }
        if let Some(next) = ended.next {
            self.sched.wake(next);
        }
    }

    /// The transaction aged `age` is established or has ended otherwise: its pause ends, and its
    /// wait for the token. One load for every other transaction.
    #[inline]
    pub(crate) fn end_precedence(&self, age: AttemptId) {
        if !self.authority.precedence().pauses().none() {
            self.give_token_back(age);
        }
    }

    #[cold]
    #[inline(never)]
    fn give_token_back(&self, age: AttemptId) {
        let precedence = self.authority.precedence();
        if let Some(next) = precedence.leave(age) {
            self.sched.wake(next);
        }
        if let Some(ended) = precedence.end(age) {
            self.pause_ended(ended);
        }
    }

    /// The process `pid` settles: a token it still has, or waits for, goes back — it ended fatally
    /// at its retry point.
    #[inline]
    pub(crate) fn settle_precedence(&self, pid: Pid) {
        let precedence = self.authority.precedence();
        if precedence.pauses().none() {
            return;
        }
        if let Some(next) = precedence.forget(pid) {
            self.sched.wake(next);
        }
        if let Some(ended) = precedence.end_of(pid, None) {
            self.pause_ended(ended);
        }
    }

    /// The pass of a process that is issuing again what a mark held back, `None` for any other.
    #[inline]
    pub(crate) fn pass_once(process: &mut Process) -> Option<Pass> {
        if process.last_wait != Some(WaitReason::Precedence) {
            return None;
        }
        process.last_wait = None;
        Some(Pass::enter())
    }

    /// The pass of a primitive that is about to write several slots or units of the objects in
    /// `writes` in ordinary code: `Err` names the mark that holds one of them back, and the primitive
    /// parks before any effect ([`park_held_back`](Self::park_held_back)). From the answer on it
    /// passes every mark, one set meanwhile too: it could not wait between two of its writes, since
    /// it is issued again from its start. `None` in an attempt, whose writes no mark holds back, and
    /// when none of the objects is shared.
    ///
    /// The append to a `StringBuilder` is the only such primitive.
    #[inline]
    pub(crate) fn pass_for<const N: usize>(
        &self,
        heap: &Heap,
        process: &Process,
        writes: [(Oop, std::ops::Range<usize>); N],
    ) -> Result<Option<Pass>, Mark> {
        let shared = |object| mt_authority::shares(&self.authority, heap, object);
        if process.txn.is_some() || !writes.iter().any(|&(object, _)| shared(object)) {
            return Ok(None);
        }
        let precedence = self.authority.precedence();
        for (object, slots) in writes {
            if shared(object)
                && let Some(mark) = precedence.held_back_range(&self.authority, heap, object, slots)
            {
                return Err(mark);
            }
        }
        Ok(Some(Pass::enter()))
    }

    /// The write of a primitive, or what else it is about to change, waits by `mark`
    /// (`AccessFault::HeldBack`), before any effect and with its receiver and arguments in place:
    /// the primitive parks, and its `Resend` frame issues the send again once the pause is over.
    ///
    /// An access that waited behind a lending before keeps its registration in the pending count
    /// (ADR-020 I.5): it is no verdict that a mark holds it back.
    #[cold]
    #[inline(never)]
    pub fn park_held_back(&mut self, process: &mut Process, mark: Mark) -> PrimResult {
        self.pending_renewed = true;
        let pid = Pid(process.pid);
        if !self.authority.precedence().hold(pid, [mark]) {
            // Over already: the send is issued again at once.
            self.sched.wake(pid);
        }
        PrimResult::Park(WaitReason::Precedence)
    }

    /// [`park_held_back`](Self::park_held_back) for a bytecode, its frame's `pc` left at the
    /// instruction (`Denied::HeldBack`): it executes again from its start under a `ReExecute`
    /// frame.
    #[cold]
    #[inline(never)]
    pub(crate) fn wait_held_back(&mut self, process: &mut Process, mark: Mark) -> Step {
        if !self.authority.precedence().hold(Pid(process.pid), [mark]) {
            return Step::Continue;
        }
        self.pending_renewed = true;
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Precedence,
            },
            Marker::RuntimeCleanup,
            nil,
        );
        Step::Parked(WaitReason::Precedence)
    }

    /// Whether the commit of `process`'s attempt waits: another transaction holds one of its writes
    /// back. The boundary frame parks before anything is locked; woken, by the pause's end or by a
    /// request to cancel, it commits without asking again.
    #[inline]
    pub(crate) fn commit_waits(&mut self, heap: &Heap, process: &Process) -> Option<Step> {
        if !self.authority.precedence().pauses().holds() {
            return None;
        }
        self.commit_held_back(heap, process)
    }

    #[cold]
    #[inline(never)]
    fn commit_held_back(&mut self, heap: &Heap, process: &Process) -> Option<Step> {
        let precedence = self.authority.precedence();
        let attempt = process.attempt.as_deref()?;
        if precedence.has(attempt.age) {
            return None;
        }
        let marks = || {
            attempt
                .redo
                .entries()
                .iter()
                .map(|entry| Mark::of_location(&self.authority, heap, entry.location))
        };
        (marks().any(|mark| precedence.holds_back(mark))
            && precedence.hold(Pid(process.pid), marks()))
        .then_some(Step::Parked(WaitReason::Precedence))
    }

    /// The transaction aged `age` stands at its retry point after `discards`, in no attempt: from
    /// [`HOLD_AFTER`] on it asks for the token before it begins the next. `Some` while it waits —
    /// parked, for the token; yielding, once it is to run alone, until no other worker runs.
    #[inline]
    pub(crate) fn ask_for_precedence(
        &mut self,
        process: &mut Process,
        age: AttemptId,
        discards: u32,
    ) -> Option<Step> {
        if discards < HOLD_AFTER {
            return None;
        }
        self.ask_for_token(process, age, discards)
    }

    #[cold]
    #[inline(never)]
    fn ask_for_token(
        &mut self,
        process: &mut Process,
        age: AttemptId,
        discards: u32,
    ) -> Option<Step> {
        process.last_wait = None;
        let precedence = self.authority.precedence();
        match precedence.ask(age, Pid(process.pid), discards) {
            Answer::Holds => None,
            Answer::Alone if self.sched.others_rest(self.worker) && precedence.begins(age) => None,
            Answer::Alone => {
                std::thread::yield_now();
                Some(Step::Yield)
            }
            Answer::Waits => Some(Step::Parked(WaitReason::Precedence)),
        }
    }

    /// The discards of the transaction of `attempt` before the one it meets now, those of its
    /// members among them.
    pub(crate) fn discards_so_far(attempt: &Attempt) -> u32 {
        attempt.root.as_deref().map_or(attempt.discards, |root| {
            root.discards.load(Ordering::Relaxed)
        })
    }

    /// Names what discards `process`'s attempt to the token, if its transaction has it
    /// ([`tm::Tx::blame`]), before the rollback drops the logs.
    #[inline]
    pub(crate) fn blame_conflict(
        &self,
        heap: &Heap,
        process: &mut Process,
        conflict: Option<Conflict>,
    ) {
        if let Some(attempt) = process.attempt.as_deref_mut() {
            self.blame_in(heap, attempt, conflict);
        }
    }

    /// [`blame_conflict`](Self::blame_conflict) for the record `attempt`, in a process or handed in.
    fn blame_in(&self, heap: &Heap, attempt: &mut Attempt, conflict: Option<Conflict>) {
        if !self.authority.precedence().has(attempt.age) {
            return;
        }
        let conflict = if attempt.code_epoch != self.code_epoch() {
            Conflict::CodeChanged
        } else {
            conflict.unwrap_or(Conflict::ValidationFailed)
        };
        tx(attempt).blame(&self.authority, heap, conflict);
    }

    /// The execution of a member of the transaction `root`, whose record is `attempt`, does not hold
    /// and is to run again within the outermost attempt (ADR-020 E.1). Whether that attempt is
    /// discarded instead, so that the transaction reaches its retry point and asks for the token, or
    /// for its second stage.
    ///
    /// Run again by a conflict, a base read of its own gone stale, it counts as a discard of the
    /// transaction; run again because of what its own transaction did before it in logical order
    /// (`conflict` is `None` and its base reads hold), it does not: that happens to each member once.
    pub(crate) fn member_discarded(
        &self,
        heap: &Heap,
        root: &TxRoot,
        attempt: &mut Attempt,
        conflict: Option<Conflict>,
    ) -> bool {
        if conflict.is_none() && tm::base_reads_current(&self.authority, heap, &attempt.reads) {
            return false;
        }
        self.blame_in(heap, attempt, conflict);
        let discards = root.discards.load(Ordering::Relaxed).saturating_add(1);
        let precedence = self.authority.precedence();
        let asks = discards >= HOLD_AFTER
            && (!precedence.has(root.age)
                || (discards >= ALONE_AFTER && !precedence.pauses().alone()));
        // The discard of the outermost attempt counts itself.
        if !asks {
            root.note_discard();
        }
        asks
    }

    /// What the acceptor makes of `validation`, that of the member's record `attempt` (ADR-020 D.1):
    /// a contribution that a conflict makes invalid may discard the whole attempt
    /// ([`member_discarded`](Self::member_discarded)), and a doom names its cause.
    pub(crate) fn weigh_contribution(
        &self,
        heap: &Heap,
        root: &TxRoot,
        attempt: &mut Attempt,
        validation: Validation,
    ) -> Validation {
        match validation {
            Validation::Invalid if self.member_discarded(heap, root, attempt, None) => {
                Validation::Doomed
            }
            Validation::Doomed => {
                self.blame_in(heap, attempt, Some(Conflict::Doomed));
                Validation::Doomed
            }
            other => other,
        }
    }

    /// Whether a change of code waits (`Mark::CODE`): the first line of a primitive that makes one,
    /// before anything else.
    #[inline]
    pub(crate) fn code_change_waits(&mut self, process: &mut Process) -> Option<PrimResult> {
        self.authority
            .precedence()
            .holds_back(Mark::CODE)
            .then(|| self.park_held_back(process, Mark::CODE))
    }
}

/// What a test runs in the middle of an append to a `StringBuilder`, before each of its two counts is
/// written: with the builder and the slot.
#[cfg(debug_assertions)]
pub type InAnAppend = Box<dyn FnMut(&Interpreter, &Heap, Oop, usize)>;

#[cfg(debug_assertions)]
thread_local! {
    static IN_APPENDS: std::cell::Cell<Option<InAnAppend>> = const { std::cell::Cell::new(None) };
}

/// Debug builds, for the tests: has this thread run `step`, in place of another worker's, in the
/// middle of every append until it is set anew; `None` for nothing.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn in_appends(step: Option<InAnAppend>) {
    IN_APPENDS.set(step);
}

/// Runs what [`in_appends`] set.
#[cfg(debug_assertions)]
pub(crate) fn before_an_append_writes(
    interp: &Interpreter,
    heap: &Heap,
    builder: Oop,
    slot: usize,
) {
    if let Some(mut step) = IN_APPENDS.take() {
        step(interp, heap, builder, slot);
        IN_APPENDS.set(Some(step));
    }
}
