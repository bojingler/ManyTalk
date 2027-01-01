//! The reference executor of ADR-011 A.1: the loop over the scheduler that steps one process
//! for a quantum, parks or requeues it, settles it when it ends (C.3), fires timers — on the
//! virtual clock, or on the monotonic one when the host chooses it (`mt_sched::Clock`, ADR-011
//! notes "WS-K3") —, waits for service completions and reports deadlocks.
//!
//! The executor lives here rather than in `mt-sched` because it steps the [`Interpreter`]
//! (`mt-interp` is above `mt-sched` in the layer list); the scheduling state and every decision
//! are the [`Scheduler`]'s. Slice 2 runs one executor per worker thread over the same
//! `Arc<Scheduler>`, each with its own interpreter and heap handle: the loop lends its roots to
//! the handshake whenever it waits for work (`Heap::idle`) and parks at the handshake when the
//! worker's attention word is set (`Heap::safepoint`, after flushing the running process's
//! authority caches), then steps the same process on.
//!
//! # Admission of host processes (ADR-011 G)
//!
//! Every scheduled process has a `ChildRecord` and a `Future` handle, the ones the CLI creates
//! included, so termination bookkeeping is uniform: [`Executor::admit`] reserves, allocates the
//! handle, accepts and spawns; [`Executor::settle`] publishes the outcome into the handle, wakes
//! the waiters, frees the record and marks the slot terminal. Root admission does not consult
//! the fault hook: a host process is not an application obligation.
//!
//! # Settlement (ADR-011 C.3, F)
//!
//! Settlement has two parts. **Result assembly** runs first and may allocate (it is reporting,
//! not settlement): `Done(v)` of a repeated-result child is validated with
//! `mt_authority::boundary::validate` (`Recipient::Repeated`) and a rejected result becomes a
//! `BoundaryViolation` description; an unhandled exception is encoded by the trusted encoder
//! installed through [`Interpreter::set_failure_encoder`] (`mt_facilities::install`, F.2) into a
//! read-only `FailureDescription`, falling back to the SmallInteger-packed `MinimalFailure`
//! (reason `EncodingExhaustion`) when the encoder cannot allocate or none is installed (then the
//! exception's class object stands in, as in slice 1); cancellation allocates a
//! `CancellationDescription` (`AllocationClass::Reporting`) or falls back to a minimal record
//! with `CANCEL_INCORPORATED`; a transfer-mode child's `TransferResult` is published into
//! escrow (§4.18.3): descriptor and ownership checked, the receiver's state read (an abandoned
//! receiver sends the unit to managed discard and the producer still succeeds, §4.20.2), the
//! unit's outgoing references validated with `Recipient::Transfer`, the fault hook asked
//! (`FaultOperation::EscrowPublish`), the runtime-internal checkpoint
//! `#escrowPublishBeforeAcceptance` arrived at, then — indivisibly and without allocating — the
//! producer's authority revoked (`AuthorityTables::publish_escrow`), the caches flushed, the
//! endpoint made `Ready` and its waiters woken, and `#escrowPublished` arrived at. A hold at
//! either checkpoint parks the terminated process with `WaitReason::Checkpoint` and stashes the
//! settlement in `Interpreter::pending_settlements`; the executor resumes it when the hold is
//! released, re-running the assembly (and so re-validating the receiver's state) before
//! acceptance or continuing after it — a held settlement picked before its release, after a moot
//! wake the parallel executor left for its park, parks at the hold again (slice WS-K28).
//! **Settlement proper** then runs with
//! `Interpreter::settling` set and inside the ledger's `NoAllocZone`: the endpoint of a failed
//! or cancelled transfer-mode child flips to `Failed`/`Cancelled` with the description as its
//! `RESULT`, the child record settles into the handle, and the terminated process's own
//! endpoints are abandoned (§4.20.4) — a `Ready` unit goes to managed discard through
//! `AuthorityTables::discard` — with their records freed once their producers have settled.
//!
//! **A fatal end is reported first** (A.1's "settle; report", slice WS-K96): a process that ends
//! in `Step::Error` and that no host admitted — a host reads its own processes' raw outcome and
//! reports them itself — has its error reported through the host's `report_unhandled` as its
//! settlement begins, one line naming its pid and what it is ([`Executor::settle`]). Its outcome
//! is the minimal `VmFault`, but for out of memory outside a lease (the administrator's decision
//! of 2026-12-17, D199): an `ApplicationExhaustion` record marked `OUT_OF_MEMORY`, allocation-free
//! while the process's live set is still rooted, which its first observation — a `Future`'s, an
//! aggregate's, an actor's reporter's — makes a typed `ResourceExhausted` in the observer's
//! context ([`Interpreter::exhaustion_description`]), so that the creator catches it as such.
//!
//! # Structured children (ADR-018 D.3, D.6, E.7, F.3–F.6; WS-F3)
//!
//! A fork of a task scope settles as a child whose record names its scope and position
//! (`Ledger::fork_of`); a callback invocation of a collection or reduction has no child record —
//! its process carries `Process.invocation` — and settles into its operation's position. At
//! result assembly a structured child's result is judged by its rule
//! (`Interpreter::result_rule`): a fork's, a collection's and a reduction's root for the invoker
//! (`validate_result`), a reduction's intermediate for the invocation that consumes it
//! (`validate_structured`, §12.6), a `parallelDo:` callback's discarded; a transfer collection's
//! callback publishes into escrow like a transfer-mode child. Settlement proper follows D.3:
//! the leases return (`Interpreter::return_all_of`, by the settling process's own pid), an
//! unspent tag credit is handed back (an invocation holds none: its operation does, G.4), the
//! outcome is published (a fork's `ScopedResult` through its record, an invocation's result into
//! the result Array), and the scope records the member — its failure in the aggregate, a failure
//! or cancellation setting the word every member polls, the owner woken at the last settlement;
//! a collection's success without the scope slab's lock (`Interpreter::settle_structured_member`,
//! G.4). A settled invocation's native process stays with the worker for the next one
//! (`Interpreter::recycle_process`). A reduction position that settlement made ready gets a
//! driver after settlement proper (`Interpreter::materialise_ready` requests one when none is
//! live, G.1; the drivers run in `Executor::run_driver`, WS-A7, and under the parallel executor
//! run what they claim on their own worker, `Executor::run_claimed`, G.4). **D.6**: a process that
//! ends in `Step::Error` while it owns structured operations is not settled at once — their words
//! are set, the settlement parks on `WaitReason::Scope` until every member has settled
//! (`Interpreter::settle_owned_operations`), the records are freed, and only then does it settle
//! `Failed` with the minimal `VmFault`.
//!
//! # Turns (ADR-017 C.4)
//!
//! A turn of an actor settles exactly as a child, with two rules at result assembly: the init
//! turn's result becomes the actor's behaviour, and a one-way turn's result is dropped without
//! validation (nobody observes it); a request's reply is validated like a future's. After
//! settlement proper, `Interpreter::finish_turn` reports a failed one-way turn, closes the actor
//! after a failed init turn, and starts the next queued message on this worker
//! (`mt_interp::actors`); then the turn's process and its slot go, and the turn releases its
//! hold on the actor's record — the last hold of a terminated actor reclaims it (ADR-017
//! amendment "M4 slice 0").
//!
//! # Trusted stores and transactions (ADR-019 C.11)
//!
//! Every trusted store of this module runs outside a transaction's attempt, so each keeps the
//! checked `rt_set_slot`, whose debug check holds it to that (§16.7.2, §17.2). Between the attach
//! of a process's attempt (`run_one`, `run_claimed`; B.8) and the end of its run the executor
//! makes no store of its own — only the interpreter's steps and the handshake run there —, and
//! `end_run` detaches the attempt before anything else. A fatal end inside an attempt is rolled
//! back first thing in [`Executor::settle`] (B.7, `Interpreter::end_attempt_at_settlement`), so
//! result assembly, the escrow publication and settlement proper — the handles' outcome slots,
//! which only settlement writes, and the transfer receivers' state — run with no attempt
//! attached, as admission ([`Executor::admit`]) does. The handle helpers at the end
//! ([`Interpreter::new_future_handle`], [`Interpreter::new_task_handle`],
//! [`Interpreter::bind_handle_child`], [`Interpreter::publish_outcome`]) serve admission,
//! settlement and primitives the effect gate refuses inside an attempt (`childCreate`,
//! `actorSend`, the structured operations, `taskCancel`; H.1–H.2).

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_authority::{Domain, EndpointId, RegionId, UnitId};
use mt_core::layout::{
    actor_message, cancellation_description, future_object, scoped_result, task_object,
    transfer_receiver, well_known_classes,
};
use mt_core::{
    AllocationClass, AttemptId, CheckpointId, ChildIdx, EndpointIdx, ErrorCategory, FaultOperation,
    InjectionPoint, Oop, Pid, PoolId, ScopeIdx, Tag, WorkerId,
};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_ledger::{
    ChildInit, EndpointState, MessageKind, MinimalFailure, Plan, Reason,
    Recipient as EndpointRecipient, ResultMode, Settled, WaitList, flags as failure_flags,
};
use mt_process::{
    DropCause, Failed, FrameKind, Level0Phase, Level0Ref, Level0State, Level0Table, NativeKind,
    Process, Termination, WaitReason,
};
use mt_sched::{IdleKind, IdleOutcome, IdleSetting, Reach, Scheduler, SlotState, Waited};

use crate::runtime::{publish_receiver_slot, rt_bytes, rt_set_slot, rt_slot, small};
use crate::structured::ResultRule;
use crate::unit_members::Afterwards;
use crate::{Interpreter, Step, VmError};

/// The positions a driver claims and starts in one step under the parallel executor (ADR-018
/// G.1, §11.8: a chunk is only a scheduling batch); one in reference mode.
pub const DRIVER_CHUNK: usize = 16;

/// The trusted failure encoder settlement runs at result assembly (ADR-011 F.2), installed by
/// `mt_facilities::install` (the encoder lives above this crate): answers `Some(description)`,
/// a read-only `FailureDescription` allocated with `AllocationClass::Reporting` in the
/// terminated producer's context, or `None` when only the minimal record can be published
/// (§27.6.4). `Err` is a broken layout and is treated like `None`. What the producer offered at the
/// signal comes with the exception and becomes the description's lapsed offer (§19.12.11; ADR-041
/// H.3). The description names the
/// encoding process as its origin, or the pid given (slice WS-K96: a description made at an
/// observation, [`Interpreter::exhaustion_description`], names the process that failed). With
/// `true` the exception ended a process whose cancellation was under way, and the description
/// retains that cancellation (§8.9; slice NF1).
pub type FailureEncoder = fn(
    &mut Interpreter,
    &mut Heap,
    &mut Process,
    Failed,
    Option<u64>,
    bool,
) -> Result<Option<Oop>, VmError>;

/// Where a parked settlement resumes (ADR-011 C.3 "Settlement is a resumable native state
/// machine").
#[derive(Clone, Copy, Debug)]
enum SettlePhase {
    /// Before acceptance: result assembly runs again (re-validating the receiver's state).
    Assemble,
    /// Publication is done: settlement proper continues with this outcome.
    Record(Settled),
    /// A fatal end waits for the members of the structured operations the process owns (ADR-018
    /// D.6): checked again, then result assembly.
    Structured,
}

/// A settlement held at a runtime-internal checkpoint (`#escrowPublishBeforeAcceptance`,
/// `#escrowPublished`; ADR-011 A.1, C.3): the raw step the process ended with and the phase to
/// resume at. Kept in `Interpreter::pending_settlements` by pid and traced as a root.
#[derive(Clone, Copy, Debug)]
pub struct PendingSettlement {
    raw: Step,
    phase: SettlePhase,
    /// The checkpoint the settlement holds at (a settlement checkpoint's `Reach::Hold`), `None`
    /// for one parked for another reason (ADR-018 D.6, ADR-020 H.3). A held settlement resumes
    /// on its hold's release only (ADR-011 C.3's fix notes of slice WS-K28).
    hold: Option<CheckpointId>,
}

impl PendingSettlement {
    /// Visits the oops the stashed settlement holds.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        trace_raw(&mut self.raw, visitor);
        if let SettlePhase::Record(settled) = &mut self.phase {
            let mut payload = settled.payload();
            if payload.is_reference() {
                visitor(&mut payload);
                *settled = match *settled {
                    Settled::Succeeded(_) => Settled::Succeeded(payload),
                    Settled::Failed(_, minimal) => Settled::Failed(payload, minimal),
                    Settled::Cancelled(_) => Settled::Cancelled(payload),
                };
            }
        }
    }
}

/// What result assembly produced.
enum Assembled {
    /// The outcome to settle.
    Settled(Settled),
    /// Held at a checkpoint: park and resume at `resume`.
    Hold {
        id: CheckpointId,
        resume: SettlePhase,
    },
}

/// How long an idle executor waits for a service completion before re-checking the scheduler;
/// on the monotonic clock it waits at most until the earliest deadline
/// (`Scheduler::until_next_timer`), so a sleep ends on time.
const IDLE_SLICE: Duration = Duration::from_millis(20);

/// Parallel mode: most consecutive quanta a process runs on without returning to the loop
/// (`Scheduler::may_run_on`), counted in the scheduler's quanta: a quantum the JIT scales counts
/// as its scale, and each of its sub-quanta inside an attempt as 1 (`run_quanta`; ADR-036 B.3 as
/// amended by slices WS-J6 and WS-J6b), so that the bound in steps, 64 times 1 024, is the same
/// with the JIT on — the loop's timers, retirement and a host's deadline come round as often in
/// steps as without it.
const RUN_ON_QUANTA: u32 = 64;

/// Whether `process` is a transactional operation's family member (ADR-020 B.3): its bottom
/// frame is its `ChildBoundary`, which its materialisation pushes first
/// (`Interpreter::begin_member`) and which stays until it settles, in or outside its attempt —
/// one load. `run_quanta` runs such a process outside its attempt in sub-quanta (slice WS-J6b).
fn is_family_member(process: &Process) -> bool {
    process.frames.iter().next().is_some_and(|frame| {
        matches!(
            frame.kind,
            FrameKind::Native(NativeKind::ChildBoundary { .. })
        )
    })
}

/// What names the transaction whose family `process` is in: in an attempt its age, else, for a
/// member between two of its attempts, the scope of its operation.
fn family_link(process: &Process) -> (Option<AttemptId>, Option<ScopeIdx>) {
    let member = is_family_member(process).then_some(process.invocation);
    let scope = member.flatten().map(|(scope, _)| scope);
    (process.authority.family, scope)
}

/// How a run ended for the process a host waits on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    /// The entry activation returned this value.
    Done(Oop),
    /// Unwound to the bottom by cancellation or an unhandled exception.
    Terminated(Termination),
    /// A fatal interpreter error.
    Error(VmError),
    /// Nothing can run and the target is parked: the report of ADR-011 A.1.
    Deadlock(String),
    /// The step budget ran out.
    Looped,
    /// The wall-clock deadline passed.
    Timeout,
    /// The target pid has no process.
    Missing,
}

/// What one scheduling decision did.
#[derive(Debug)]
enum Progress {
    /// A process ran for a quantum.
    Ran(u64),
    /// Nothing was runnable; the executor waited for a completion.
    Idle,
    /// Nothing can ever run.
    Deadlock(String),
    /// No live process.
    Quiescent,
}

/// How a speculative attempt's run on a worker ended (ADR-022 C.4; slice WS-L1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level0End {
    /// Its quantum ended: the shell is back in its slot, `Preempted`.
    Preempted,
    /// Completed or dropped: the outcome is published.
    Finished,
    /// Held at a helper checkpoint (F.4; slice WS-L1.2): the shell is back in its slot, `Held`,
    /// and the hold's entry parked in the hold list; the runner's own token is spent.
    Held,
}

/// Counts an observation that helped (ADR-022 N.3).
fn bump_helped(world: &crate::World, worker: WorkerId) {
    world
        .level0_counters()
        .worker(worker)
        .helped
        .fetch_add(1, Ordering::Relaxed);
}

/// Sets the phase of `shell`'s `Level0Boundary` frame, its bottom one (ADR-022 C.4, F.4).
fn set_level0_phase(shell: &mut Process, phase: Level0Phase) {
    if let Some(frame) = shell.frames.first_mut()
        && let FrameKind::Native(NativeKind::Level0Boundary { slot, .. }) = frame.kind
    {
        frame.kind = FrameKind::Native(NativeKind::Level0Boundary { slot, phase });
    }
}

/// Counts an observation that waited (ADR-022 N.3).
fn bump_waited(world: &crate::World, worker: WorkerId) {
    world
        .level0_counters()
        .worker(worker)
        .waited
        .fetch_add(1, Ordering::Relaxed);
}

/// The executor over one interpreter and heap (ADR-011 A.1, A.2): the host's loop in reference
/// mode and on worker 0 in parallel mode, or a pool worker's loop ([`Executor::pool_worker`]).
pub struct Executor<'vm> {
    sched: Arc<Scheduler>,
    /// The interpreter being driven.
    pub interp: &'vm mut Interpreter,
    /// The heap.
    pub heap: &'vm mut Heap,
    worker: WorkerId,
    /// A pool worker never reports a deadlock or quiescence: it waits for work until its stop
    /// bit is set.
    pool_worker: bool,
    /// Parallel mode: the claimers of the settling producer's endpoint, woken only after the
    /// producer's own outcome is published, so that a claimer woken on another worker sees the
    /// producer settled (one worker steps a settlement atomically, so reference mode wakes them
    /// in place). A moved `WaitList`: settlement allocates nothing.
    deferred_wake: Option<WaitList>,
    /// The process whose quanta the last `run_one` ran, `None` after a run of anything else — a
    /// driver's inline invocations, a helper's attempt, a settlement released from a hold, an
    /// idle wait —: what [`run_until_since`](Self::run_until_since) counts (slice WS-K77).
    ran: Option<Pid>,
    /// Parallel mode: the scheduler's stirs (`Scheduler::stirs`), read before this loop last looked
    /// at what no queue shows: its stop bit, its target, a deadlock.
    seen: u64,
    /// When a host's run ends at the latest; no idle wait lasts longer.
    until: Option<Instant>,
    /// Parallel mode: this worker has waited, or registered a sleep's deadline, since it last found
    /// something to run (`Scheduler::back_to_work`). So from the start: a host's executor is made for
    /// each of its runs, and its worker may have waited in the last one.
    rested: Cell<bool>,
}

/// Which quanta a host's step budget counts ([`Executor::run_until`] and its two variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counted {
    /// Every quantum this worker runs, any process's.
    Every,
    /// The target's own quanta alone, whichever worker runs them (`run_until_own`;
    /// `Scheduler::meter`).
    Own,
    /// The quanta of the processes whose pid is at least this one — a test's process and every
    /// process begun after it — and the quanta this worker runs for no one process (a driver's
    /// inline invocations, a helper's attempt), as [`Counted::Every`] counts them
    /// (`run_until_since`). Every quantum still counts towards [`SINCE_CAP`] budgets.
    Since(Pid),
}

/// How many budgets of every step a run of [`Executor::run_until_since`] may take in all (slice
/// WS-K77): a target that waits for a process begun before `first` — a sleep on the virtual clock
/// that an earlier process's endless work never lets advance, a reply from a turn that never ends
/// — still ends at the budget, after this many budgets' worth of the other processes' steps.
pub const SINCE_CAP: u64 = 4;

impl<'vm> Executor<'vm> {
    /// An executor over `interp` (whose scheduler and ledger it shares) and `heap`. In parallel
    /// mode the calling thread becomes the worker of `heap`'s handle for the scheduler.
    pub fn new(interp: &'vm mut Interpreter, heap: &'vm mut Heap) -> Executor<'vm> {
        let sched = Arc::clone(&interp.sched);
        let worker = heap.worker();
        interp.worker = worker;
        if !matches!(sched.mode(), mt_sched::Mode::Reference { .. }) {
            sched.enter_worker(worker);
        }
        Executor {
            sched,
            interp,
            heap,
            worker,
            pool_worker: false,
            deferred_wake: None,
            ran: None,
            seen: 0,
            until: None,
            rested: Cell::new(true),
        }
    }

    /// A host's loop begins, to end by `deadline`.
    fn enter_loop(&mut self, deadline: Option<Instant>) {
        self.until = deadline;
        self.see_stirs();
        self.sched.enter_loop();
    }

    /// A host's loop ends. What this worker was woken for goes to the others
    /// (`Scheduler::leave_loop`); so does the look whether nothing can run beside a pause or a debt
    /// (§16.8.2, [`nothing_runs`](Self::nothing_runs)), which a worker makes when it finds nothing to
    /// pick, and this one may have been the last that ran something.
    fn leave_loop(&self) {
        self.sched.leave_loop();
        if self.is_parallel() && !self.interp.authority.precedence().pauses_ordered().none() {
            self.sched.look_again();
        }
    }

    /// The executor's look at the scheduler's stirs, before it looks at what they are about.
    fn see_stirs(&mut self) {
        self.seen = self.sched.stirs(!self.pool_worker);
    }

    /// The executor of a pool worker thread (ADR-011 A.2): [`Executor::run_worker`] is its loop.
    pub fn pool_worker(interp: &'vm mut Interpreter, heap: &'vm mut Heap) -> Executor<'vm> {
        let mut executor = Executor::new(interp, heap);
        executor.pool_worker = true;
        executor
    }

    /// The loop of a pool worker: steps whatever the scheduler hands it (its own deque, the
    /// injection queue, a steal), waits for work with its roots lent to the handshake, and
    /// returns once the worker's stop bit is set (`ATTN_STOP`). It first registers its thread as
    /// the one that waits in the heap handle's managed waits (ADR-032 A.1, B.1; slice WS-R1P.1):
    /// the handle was attached on the session's thread and moved here, and a collection's leader
    /// unparks the registered thread while it holds the worker, so that it joins the copy.
    pub fn run_worker(&mut self) {
        self.heap.register_idle_thread();
        self.see_stirs();
        loop {
            if self.heap.worker_slot().stop_requested() {
                return;
            }
            match self.run_one() {
                Progress::Ran(_) | Progress::Idle => {}
                Progress::Deadlock(_) | Progress::Quiescent => {
                    self.idle_wait();
                }
            }
        }
    }

    /// The deadlock report of ADR-011 A.1, exact in both modes: with one worker only the
    /// blocking-service pool's threads change the scheduler's state under the check (§27.1), by
    /// waking the process a completion belongs to, and the operation stays pending until that
    /// process is queued (`Scheduler::service_completed`, ADR-011 notes "WS-K4"); with several
    /// workers (A.2), a suspected deadlock is confirmed with the world stopped (every other worker
    /// parked or idle, so no wake or park is half done: a process between publishing `Waiting`
    /// and taking a wake that arrived meanwhile would otherwise look parked for good; the pool's
    /// threads are not stopped, and their wakes are covered as in reference mode). When a wait
    /// chain involves an actor, the report goes on in the terms of ADR-017 F.2 ("actor 'A' (turn
    /// 12) waits for #ping to 'B' (active, turn 15); …").
    fn deadlock(&mut self) -> Option<String> {
        self.sched.deadlock_report()?;
        let sched = Arc::clone(&self.sched);
        let ledger = Arc::clone(&self.interp.ledger);
        let tables = Arc::clone(&self.interp.authority);
        let full = |heap: &Heap| {
            // ADR-032 E.11.4 part 2 (slice WS-LS2; RV-LS's note 2): a low-space signal whose
            // poll is still due — a collection's leader held by this confirmation between the end
            // of its run and its next scheduling decision — wakes its waiters first, so that a
            // waiter whose wake is pending is never reported parked for good.
            sched.low_space_poll(heap.low_space_signals(), heap.low_space_changes());
            let mut report = sched
                .deadlock_report_in_words(&|p| crate::actor_diagnostics::awaited_change(heap, p))?;
            if let Some(actors) =
                crate::actor_diagnostics::describe_actor_waits(&ledger, &sched, &tables, heap)
            {
                report.push_str("; wait chains: ");
                report.push_str(&actors);
            }
            Some(report)
        };
        if matches!(self.sched.mode(), mt_sched::Mode::Reference { .. }) {
            return full(self.heap);
        }
        let mut report = None;
        let interp: &mut Interpreter = self.interp;
        let mut roots: [&mut dyn Roots; 1] = [interp];
        self.heap.quiesce(&mut roots, |heap, _| report = full(heap));
        report
    }

    /// Waits for work with the interpreter's roots lent (another worker may collect meanwhile);
    /// `true` when work is there. First, the idle trigger's look (ADR-032 E.10): a quiet gap's
    /// collection, when one is due ([`collect_if_quiet`](Self::collect_if_quiet)).
    fn idle_wait(&mut self) -> bool {
        self.collect_if_quiet();
        let sched = Arc::clone(&self.sched);
        let interp: &mut Interpreter = self.interp;
        let mut roots: [&mut dyn Roots; 1] = [interp];
        let slice = if matches!(sched.mode(), mt_sched::Mode::Reference { .. }) {
            // On the monotonic clock the wait ends at the earliest deadline: a sleep ends on
            // time while a service operation is pending (ADR-011 notes "WS-K3").
            sched
                .until_next_timer()
                .map_or(IDLE_SLICE, |until| until.min(IDLE_SLICE))
        } else {
            let limit = self
                .until
                .map(|until| until.saturating_duration_since(Instant::now()));
            let (seen, host) = (self.seen, !self.pool_worker);
            let waited = self
                .heap
                .idle(&mut roots, || sched.wait_for_work(seen, limit, host));
            self.see_stirs();
            if waited != Waited::Polled {
                self.rested.set(true);
            }
            return waited != Waited::Nothing;
        };
        self.heap
            .idle(&mut roots, || sched.wait_for_runnable(slice))
    }

    /// The idle trigger (ADR-032 E.10; slice WS-K92, round GC0's M1), on this worker's idle path,
    /// with no process in hand: when the image has been quiet for T
    /// (`Scheduler::idle_due`), this worker claims the gap's decision — one worker decides a gap
    /// — and decides it once: no collection while an actor's turn is pending (the ledger's scan),
    /// or when the words allocated since the last collection are not worthwhile, or the predicted
    /// pause passes the fits bound; otherwise, the image still quiet, one collection of the global
    /// heap, an ordinary stop of A.3 that this worker leads with its interpreter's roots, as the
    /// deadlock report's quiescence does. A timer due within the predicted pause puts the decision
    /// off (the gap given back). The gap's backstop, after its own quiet, is a requested compaction
    /// that gives the idle semispace back where the heap holds one worth it. Inside the stop the
    /// executor reads whether a process became runnable or a timer passed meanwhile: a process
    /// that waited for the idle collection, as at any stop, counted (`Scheduler::idle_report`).
    /// A few loads when nothing is due.
    fn collect_if_quiet(&mut self) {
        let Some(due) = self.sched.idle_due() else {
            return;
        };
        let Some(setting) = self.sched.idle_setting() else {
            return;
        };
        if !self.sched.claim_idle(due) {
            return;
        }
        let reading = self.heap.idle_reading();
        // The backstop's clock (the review's S1): a gap that followed allocation or a request
        // restarts it; a wake that allocated nothing does not.
        self.sched.note_activity(&reading);
        if self.interp.ledger.has_pending_turns() {
            self.sched.note_idle(IdleOutcome::PendingTurn);
            return;
        }
        let backstop = due.kind == IdleKind::Backstop;
        let predicted = IdleSetting::predicted(&reading, self.sched.idle_ps_per_word(&reading));
        if backstop {
            if !IdleSetting::backstop_wanted(&reading) {
                self.sched.note_idle(IdleOutcome::NoBackstop);
                return;
            }
        } else if !setting.worthwhile(&reading, predicted) {
            self.sched.note_idle(IdleOutcome::Unworthy);
            return;
        } else if predicted > setting.fits {
            self.sched.note_idle(IdleOutcome::Unfit);
            return;
        }
        if self
            .sched
            .until_next_timer()
            .is_some_and(|until| until <= predicted)
        {
            self.sched.release_idle(due);
            self.sched.note_idle(IdleOutcome::Deferred);
            return;
        }
        // The image turned busy since the look: the gap is over, its decision with it.
        if !self.sched.still_quiet(due.gap) {
            return;
        }
        let sched = Arc::clone(&self.sched);
        let interp: &mut Interpreter = self.interp;
        interp.retire_before_collection();
        let mut roots: [&mut dyn Roots; 1] = [interp];
        // A wake queued, a sleep's deadline passed or a worker turned busy during the stop: a
        // process waited (read inside the round).
        let collected = self
            .heap
            .collect_idle(&mut roots, backstop, predicted, |_| {
                sched.idle_waited(due.gap)
            });
        // Another worker's round came first: give up, the image has just stopped (nit 4).
        let Some(collected) = collected else {
            return;
        };
        self.sched.note_collected(self.heap.shared().collections());
        // This worker goes to sleep now, not to its next decision: what the collection changed of the
        // heap's low space is announced here.
        self.sched
            .low_space_poll(self.heap.low_space_signals(), self.heap.low_space_changes());
        if backstop {
            self.sched.note_idle(IdleOutcome::Backstopped {
                actual: collected.pause,
                waited: collected.inside,
            });
        } else {
            self.sched
                .note_idle_pause(collected.pause, collected.live_words);
            self.sched.note_idle(IdleOutcome::Collected {
                predicted,
                actual: collected.pause,
                waited: collected.inside,
            });
        }
    }

    /// The scheduler.
    pub fn sched(&self) -> &Scheduler {
        &self.sched
    }

    /// Admits a host-created process (its entry activation already pushed) with a ledger
    /// record and a `Future` handle, and makes it runnable in its `priority` band.
    pub fn admit(&mut self, process: Process) -> Result<Pid, VmError> {
        self.readmit(Box::new(process))
    }

    /// [`admit`](Self::admit) for a process taken back from a terminal slot
    /// ([`take_terminal`](Self::take_terminal)) and re-armed with a new entry send: a fresh
    /// record under the same pid.
    pub fn readmit(&mut self, mut process: Box<Process>) -> Result<Pid, VmError> {
        let pid = Pid(process.pid);
        let ledger = Arc::clone(&self.interp.ledger);
        let mut reservation = ledger
            .reserve(Plan::ONE_CHILD)
            .map_err(|_| VmError::AdmissionExhausted)?;
        self.interp
            .ensure_outcome_symbols(self.heap, &mut process)?;
        let mut roots: [&mut dyn Roots; 1] = [&mut *process];
        let handle = self
            .interp
            .new_future_handle(self.heap, &mut roots, false)?;
        let hash = if process.object.is_reference() {
            self.heap.ident_hash(process.object)
        } else {
            0
        };
        let band = process.priority.min(2);
        let idx = ledger.accept_child(
            &mut reservation,
            ChildInit {
                pid,
                handle,
                requested: process.cancel.handle(),
                hash,
                id: None,
                pool: PoolId::DEFAULT,
                base_priority: band,
                control_principal: pid,
                origin: pid,
                result_mode: ResultMode::Repeated,
                parent: None,
                actor: None,
            },
        );
        self.interp.bind_handle_child(self.heap, handle, idx)?;
        process.child = Some(idx);
        // A host-admitted process is an origin of its own (slice WS-K77).
        process.origin = pid.0;
        process.marked_running = false;
        process.hosted = true;
        process.wait_edge = None;
        process.last_wait = None;
        self.interp.world_outcomes().remove(&pid.0);
        // ADR-037 C.4 (slice WS-Y3): what the new process starts with escapes (G's row "a new
        // process's roots").
        Interpreter::local_escape_process(self.heap, &mut process);
        self.sched.spawn(process, band, PoolId::DEFAULT);
        Ok(pid)
    }

    /// A one-way send from the host to the actor `reference` names (ADR-017 J: `manytalk serve`
    /// stops the web listener with `#stop`): the admission sequence of B.2 with the host as the
    /// sender, `args` admissible for the actor and as many as `selector` takes. A full mailbox
    /// refuses (the host never waits); an idle actor's turn starts at once and runs under this
    /// executor's loop; a terminated actor, its record reclaimed or not, refuses with
    /// `Unavailable`. Answers why nothing was accepted, if nothing was.
    pub fn send_to_actor(
        &mut self,
        reference: Oop,
        selector: &str,
        args: &[Oop],
    ) -> Result<Result<(), crate::actors::Undelivered>, VmError> {
        let Some(aid) = self.interp.actor_of_reference(self.heap, reference) else {
            return Ok(Err(crate::actors::Undelivered::Unavailable));
        };
        let Some(selector) = self.interp.symbol_named(self.heap, selector) else {
            return Err(VmError::MissingSelector("the selector of a host-side send"));
        };
        if self.interp.selector_arity(self.heap, selector)? != args.len() {
            return Ok(Err(crate::actors::Undelivered::Inadmissible));
        }
        self.interp
            .deliver_actor_message(self.heap, &mut [], aid, selector, args, Pid(0))
    }

    /// Takes a settled process out of its slot so the host can re-arm it
    /// (`Interpreter::start_send`) and [`readmit`](Self::readmit) it.
    pub fn take_terminal(&mut self, pid: Pid) -> Option<Box<Process>> {
        self.sched.take_terminal(pid)
    }

    /// Runs the loop until `target` is terminal, the step `budget` is spent, the wall-clock
    /// `deadline` passes or nothing can run. Other processes run interleaved; a terminal target
    /// answers its outcome at once. The budget counts every step this worker runs, the other
    /// processes' too.
    pub fn run_until(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Run {
        self.run_until_counting(target, budget, deadline, Counted::Every)
            .0
    }

    /// [`run_until`](Self::run_until) answering the steps it counted too: every step this worker
    /// ran until the target settled or the budget was spent — `manytalk build`'s count of its
    /// boot's steps, which a machine's speed does not move (slice WS-K94, the size audit's F22).
    pub fn run_until_counted(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> (Run, u64) {
        self.run_until_counting(target, budget, deadline, Counted::Every)
    }

    /// [`run_until`](Self::run_until) whose step `budget` counts the quanta of the processes
    /// whose pid is at least `first` (`manytalk test`, slice WS-K77; the size audit's F19): the
    /// test's process, its children and the actor turns begun after it, never a process an
    /// earlier test left running, which therefore spends no later test's budget. The quanta this
    /// worker runs for no one process (a driver's inline invocations, a helper's attempt) count
    /// as under `run_until`, so the count is never larger than `run_until`'s for the same run.
    /// So that a target waiting on such a process cannot run for ever, the run also ends at the
    /// budget once every step it ran reaches [`SINCE_CAP`] budgets. Answers the outcome and the
    /// steps the budget counted (the runner's "slow at size" report).
    pub fn run_until_since(
        &mut self,
        target: Pid,
        first: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> (Run, u64) {
        self.run_until_counting(target, budget, deadline, Counted::Since(first))
    }

    /// [`run_until`](Self::run_until) whose step `budget` counts `target`'s own steps only
    /// (`manytalk run --eval`; ADR-028 O.4 item 3, slice WS-K12, as ADR-011's amendment of
    /// 2026-11-08 says): the quanta this worker runs for other work while the target waits —
    /// the children it helps (B.5), a `parallelCollect:`'s invocations, a helper's attempt —
    /// spend none of it, under either executor, and the target's own quanta count on every worker
    /// that runs them (ADR-011's amendment of 2026-12-31): so the same doit ends at the budget, or
    /// answers, under both executors and at any number of workers. An endless loop of the target's
    /// own still ends at the budget; one in a process the target waits for runs until the deadline,
    /// if any.
    pub fn run_until_own(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Run {
        self.run_until_counting(target, budget, deadline, Counted::Own)
            .0
    }

    /// The loop of [`run_until`](Self::run_until), [`run_until_own`](Self::run_until_own) and
    /// [`run_until_since`](Self::run_until_since): `counted` says which quanta spend the budget.
    /// Answers the outcome and the steps counted.
    fn run_until_counting(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
        counted: Counted,
    ) -> (Run, u64) {
        let mut steps = 0u64;
        let mut every = 0u64;
        let cap = match counted {
            Counted::Since(_) => budget.map(|b| b.saturating_mul(SINCE_CAP)),
            Counted::Every | Counted::Own => None,
        };
        let own = counted == Counted::Own;
        if own {
            self.sched.meter(Some(target), budget);
        }
        self.enter_loop(deadline);
        let run = loop {
            let settled = match self.sched.slot(target) {
                None => break Run::Missing,
                Some(slot) => slot.state() == SlotState::Terminal,
            };
            if own {
                // Read after the state: a settled target's steps are all counted.
                steps = self.sched.metered_steps();
                if budget.is_some_and(|b| steps >= b) {
                    break Run::Looped;
                }
            }
            if settled {
                break self.outcome(target);
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break Run::Timeout;
            }
            match self.run_one() {
                Progress::Ran(n) => {
                    let counts = match counted {
                        Counted::Every => true,
                        // Counted where the target ran, asked at the loop's top.
                        Counted::Own => false,
                        Counted::Since(first) => self.ran.is_none_or(|pid| pid.0 >= first.0),
                    };
                    if counts {
                        steps += n;
                    }
                    every += n;
                    if budget.is_some_and(|b| steps >= b) || cap.is_some_and(|c| every >= c) {
                        break Run::Looped;
                    }
                }
                Progress::Idle => {}
                Progress::Deadlock(report) => {
                    // Parallel mode: the target may have settled on another worker since the
                    // check at the top of the loop, and a process parked for good elsewhere
                    // (one a failed test left behind) then makes the world look deadlocked.
                    if self
                        .sched
                        .slot(target)
                        .is_some_and(|slot| slot.state() == SlotState::Terminal)
                    {
                        break self.outcome(target);
                    }
                    break Run::Deadlock(report);
                }
                Progress::Quiescent => {
                    // Every process settled; the target's outcome is read at the top of the
                    // loop unless it has no slot at all.
                    if self.sched.slot(target).is_none() {
                        break Run::Missing;
                    }
                }
            }
        };
        if own {
            self.sched.meter(None, None);
        }
        self.leave_loop();
        (run, steps)
    }

    /// Runs until no live process remains (every one settled), the budget is spent or a
    /// deadlock is found. Answers `Run::Done(nil)` on quiescence.
    pub fn run_all(&mut self, budget: Option<u64>) -> Run {
        self.run_all_until(budget, None)
    }

    /// [`run_all`](Self::run_all) that also ends when the wall-clock `deadline` passes
    /// (`Run::Timeout`): for a host that drives the executor in slices and does its own work in
    /// between — `manytalk serve` watches its standard input and the listener actor's state
    /// between two slices (ADR-017 J). The deadline is checked between scheduling decisions, so
    /// a slice ends at most one quantum or one idle wait after it.
    pub fn run_all_until(&mut self, budget: Option<u64>, deadline: Option<Instant>) -> Run {
        let mut steps = 0u64;
        self.enter_loop(deadline);
        let run = loop {
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break Run::Timeout;
            }
            match self.run_one() {
                Progress::Ran(n) => {
                    steps += n;
                    if budget.is_some_and(|b| steps >= b) {
                        break Run::Looped;
                    }
                }
                Progress::Idle => {}
                Progress::Deadlock(report) => break Run::Deadlock(report),
                Progress::Quiescent => break Run::Done(self.interp.nil),
            }
        };
        self.leave_loop();
        run
    }

    /// Forgets a settled host process that will not be re-armed: its raw outcome, its host mark
    /// and its slot (`Scheduler::forget_settled`). A process that has not settled is left alone.
    /// A test runner calls this after every test, so a long run keeps nothing per finished test
    /// (ADR-011 A.2) — not even the regions: a retirement batch runs at once (ADR-018 G.3), for
    /// this process and whatever else is pending.
    pub fn forget(&mut self, pid: Pid) {
        if self
            .sched
            .slot(pid)
            .is_some_and(|slot| slot.state() == SlotState::Terminal)
        {
            self.interp.world_outcomes().remove(&pid.0);
            self.sched.forget_settled(pid);
            self.interp.retire_settled(true);
        }
    }

    /// The raw outcome of a settled process as a [`Run`].
    pub fn outcome(&self, pid: Pid) -> Run {
        match self.interp.outcome_of(pid.0) {
            Some(Step::Done(v)) => Run::Done(v),
            Some(Step::Terminated(t)) => Run::Terminated(t),
            Some(Step::Error(e)) => Run::Error(e),
            _ => Run::Error(VmError::NotRunnable),
        }
    }

    /// One scheduling decision of the loop of ADR-011 A.1. After it the worker runs nothing, which
    /// it publishes for a transaction that waits to run alone (§16.8.2; `Scheduler::others_rest`).
    fn run_one(&mut self) -> Progress {
        let progress = self.decide_and_run();
        self.sched.rest(self.worker);
        progress
    }

    /// The transaction whose family `process` is in.
    fn family_of(&self, process: &Process) -> Option<AttemptId> {
        self.family_at(family_link(process))
    }

    /// The transaction [`family_link`] names.
    fn family_at(&self, (age, scope): (Option<AttemptId>, Option<ScopeIdx>)) -> Option<AttemptId> {
        age.or_else(|| Some(self.interp.world.family(scope?)?.root.age))
    }

    /// A transaction runs alone (§16.8.2, stage 2; [`crate::progress`]) and this worker has picked
    /// `id`: whether it sets it aside until that is over, which it does with everything but the
    /// transaction's own processes and the drivers of its operations.
    #[cold]
    #[inline(never)]
    fn set_aside(&self, id: Pid) -> bool {
        let precedence = self.interp.authority.precedence();
        let family = if Scheduler::is_helper(id) {
            None
        } else if Scheduler::is_driver(id) {
            self.family_at((None, self.sched.driver_scope(id)))
        } else {
            self.sched
                .with_process(id, |process| family_link(process))
                .and_then(|link| self.family_at(link))
        };
        !precedence.is_family(id, family)
            && self
                .sched
                .put_aside(id, || precedence.pauses_ordered().alone())
    }

    /// Whether the driver `id` of `scope` starts another position after the run of one. That process
    /// may have ended fatally and have been reported while a transaction began to run alone
    /// (§16.8.2), so the worker looks as at a pick; the transaction's own drivers go on.
    fn starts_another(&self, id: Pid, scope: ScopeIdx) -> bool {
        self.sched.run_on(self.worker);
        let precedence = self.interp.authority.precedence();
        !precedence.pauses_ordered().alone()
            || precedence.is_family(id, self.family_at((None, Some(scope))))
    }

    /// Nothing was left to pick while a pause or a debt stands (§16.8.2): with no other worker
    /// running anything either, the transaction that has the token waits for somebody, or the
    /// processes that are owed steps cannot run; whether that changed anything. Before a deadlock is
    /// suspected and before the virtual clock jumps: whom it wakes can run.
    ///
    /// The look finds a moment in which nothing could run (`Scheduler::nothing_can_run`), and the
    /// pause or the debt that ends is the one that stood before the look.
    #[cold]
    #[inline(never)]
    fn nothing_runs(&mut self) -> bool {
        let stands = self.interp.authority.precedence().turn();
        if !self.sched.nothing_can_run(self.worker) {
            return false;
        }
        let Some(ended) = self.interp.authority.precedence().nothing_runs(stands) else {
            return false;
        };
        self.interp.pause_ended(ended);
        true
    }

    /// `process` has run `steps` while a pause or a debt stands (§16.8.2): a process of the
    /// transaction that has the token spends them of its pause, after the pause they pay the debt.
    /// Whether the process's run ends here, since a transaction runs alone and it is none of its
    /// family.
    #[cold]
    #[inline(never)]
    fn account(&self, process: &Process, steps: u64) -> bool {
        let precedence = self.interp.authority.precedence();
        if precedence.is_family(Pid(process.pid), self.family_of(process)) {
            if let Some(ended) = precedence.spend(steps) {
                self.interp.pause_ended(ended);
            }
            return false;
        }
        if let Some(next) = precedence.pay(steps) {
            self.sched.wake(next);
        }
        precedence.pauses().alone()
    }

    /// Parks `process` on `reason` (`Scheduler::park`), the one way to every wait. A process of the
    /// transaction that has the token gives it back first, unless it waits for its own family: whom
    /// it waits for may be held back (§16.8.2). A transaction that asked for the token and now
    /// waits for anything else, a borrow say that was lent once more, gives its place up, so that
    /// nobody waits behind it for as long as that lasts; it asks again when it comes that far.
    fn park(&self, pid: Pid, process: Box<Process>, reason: WaitReason) {
        let precedence = self.interp.authority.precedence();
        if !precedence.pauses().none() && !reason.is_for_own_family() {
            if reason != WaitReason::Precedence
                && let Some(next) = precedence.forget(pid)
            {
                self.sched.wake(next);
            }
            self.end_pause_of(pid, &process);
        }
        let _ = self.sched.park(pid, process, reason);
        if matches!(reason, WaitReason::Sleep(_)) {
            self.rested.set(true);
        }
    }

    /// `process` is about to wait for somebody outside its family: the pause ends if its transaction
    /// has the token.
    fn end_pause_of(&self, pid: Pid, process: &Process) {
        let precedence = self.interp.authority.precedence();
        if !precedence.pauses().none()
            && let Some(ended) = precedence.end_of(pid, self.family_of(process))
        {
            self.interp.pause_ended(ended);
        }
    }

    /// [`run_one`](Self::run_one)'s decision and the run it leads to.
    fn decide_and_run(&mut self) -> Progress {
        // Slice WS-K89 (`mt_authority::watch`, "The choke point"): every store of a cell's value
        // that the runs before this one made was announced once the value was visible.
        debug_assert_eq!(
            mt_authority::watch::unannounced(),
            0,
            "a cell's value was stored and never announced (mt_authority::watch::published)"
        );
        self.ran = None;
        self.sched.fire_timers();
        // ADR-032 E.11.4 part 2, E.11.10 (slice WS-LS2): a low-space signal or level change since
        // the last look wakes the waiters and signals the watchers — two relaxed loads of the
        // heap's counts and two compares while nothing moved.
        self.sched
            .low_space_poll(self.heap.low_space_signals(), self.heap.low_space_changes());
        // Region retirement (ADR-018 G.3): a batch when enough forgotten processes or reclaimed
        // actors are pending; a few relaxed loads otherwise.
        self.interp.retire_settled(false);
        let picked = self.sched.pick(self.worker);
        // ADR-032 E.10 (slice WS-K92): the idle trigger's quiet reads whether this worker found
        // work — one relaxed load unless its state changed, nothing with the trigger off.
        self.sched.note_pick(self.worker, picked.is_some());
        let Some(pid) = picked else {
            if !self.interp.authority.precedence().pauses().none() && self.nothing_runs() {
                return Progress::Ran(0);
            }
            if self.pool_worker {
                self.idle_wait();
                return Progress::Idle;
            }
            if self.sched.live_count() == 0 {
                return Progress::Quiescent;
            }
            if self.is_parallel() {
                // The host's worker suspects a deadlock only after an idle slice brought no work:
                // the report stops the world, and asking before every wait made the host contend
                // with the workers for every queue (ADR-011 A.2, M2 exit measurements).
                if self.idle_wait() {
                    return Progress::Idle;
                }
                if let Some(report) = self.deadlock() {
                    return Progress::Deadlock(report);
                }
                return Progress::Idle;
            }
            if let Some(report) = self.deadlock() {
                return Progress::Deadlock(report);
            }
            // The virtual clock jumps to the earliest deadline once no service operation is
            // pending either; the monotonic clock is waited for (`idle_wait`; ADR-011 notes
            // "WS-K3").
            if self.sched.pending_services() == 0 && self.sched.advance_to_next_timer() {
                self.sched.fire_timers();
                return Progress::Ran(0);
            }
            // A managed wait: the interpreter's roots are lent to the handshake meanwhile
            // (another worker may collect while this one waits).
            self.idle_wait();
            return Progress::Idle;
        };
        if self.rested.replace(false) {
            self.sched.back_to_work();
        }
        // §16.8.2: the run is published before the look at the pause, so that a transaction that
        // begins to run alone sees this worker or is seen by it.
        self.sched.begin_run(self.worker);
        if self.interp.authority.precedence().pauses_ordered().alone() && self.set_aside(pid) {
            return Progress::Ran(0);
        }
        // ADR-022 C.3, C.4 (slice WS-L1.1): a helper entry's id lies beyond the drivers' too, so
        // it is told first.
        if Scheduler::is_helper(pid) {
            return self.run_helper(pid);
        }
        if Scheduler::is_driver(pid) {
            return self.run_driver(pid);
        }
        let Some(mut process) = self.sched.take(pid) else {
            return Progress::Ran(0);
        };
        if let Some(pending) = self.interp.world.take_settlement(pid.0) {
            // A settlement held at a checkpoint resumes on the hold's release alone (C.3; slice
            // WS-K28). Any other wake makes it runnable while its hold still stands — the moot
            // wake the parallel executor leaves for the process's next park (`Scheduler::wake`;
            // B.2, A.2), a cancellation request under either executor —; re-running the assembly
            // then could take a branch that never arrives at the checkpoint again — a receiver
            // abandoned meanwhile sends the unit to managed discard before
            // `#escrowPublishBeforeAcceptance` (F-34.3-011) —, and a hold at `#escrowPublished`
            // resumes past it, so it parks at its own checkpoint again instead. A release between
            // this look and the park is the park's `WokenMeanwhile`, never lost.
            if let Some(id) = pending.hold
                && self.sched.holds_at_checkpoint(pid, id)
            {
                self.interp.world.stash_settlement(pid.0, pending);
                self.park(pid, process, WaitReason::Checkpoint(id));
                return Progress::Ran(0);
            }
            // A settlement released from a checkpoint hold, or one parked for another reason
            // (D.6, ADR-020 H.3) that checks its reason again: the process has no frames to run,
            // only its settlement to finish.
            self.settle_from(pid, process, pending.raw, pending.phase);
            return Progress::Ran(0);
        }
        // A wake for nothing (ADR-011 B.2; slice WS-WK) ends neither a script's hold nor a
        // candidate's wait for its turn: the process parks there again before its step runs. One
        // compare for a process woken from anything else.
        if let Some(WaitReason::Checkpoint(_) | WaitReason::Turn(_)) = process.last_wait
            && let Some(reason) = self.waits_on(pid, &mut process)
        {
            self.park(pid, process, reason);
            return Progress::Ran(0);
        }
        if let Some(idx) = process.child
            && !process.marked_running
        {
            // The start of a task-scope child's body is a cancellation point (§8.2, §10.5): a fork
            // whose scope carries the scope-cancellation condition by now settles cancelled, its
            // body not begun. Only a fork is a child with a shared word; an independent child's
            // first cancellation point stays its first send.
            if process.cancel.is_sticky()
                && let Some(step) = crate::exec::safepoint(self.interp, self.heap, &mut process)
            {
                self.end_run(pid, process, step);
                self.ran = Some(pid);
                return Progress::Ran(0);
            }
            self.interp.ledger.mark_running(idx);
            process.marked_running = true;
        }
        // ADR-019 B.8: a process inside an attempt allocates into the attempt's chunks on the
        // worker that took it; `end_run` detaches the attempt again.
        self.interp.attach_attempt(self.heap, &process);
        let before = process.steps;
        let step = self.run_quanta(&mut process, RUN_ON_QUANTA);
        let ran = process.steps.saturating_sub(before);
        self.sched.count_steps(pid, ran);
        self.end_run(pid, process, step);
        self.ran = Some(pid);
        Progress::Ran(ran)
    }

    /// What `process`, just woken from a checkpoint or from its wait for a turn, waits on for
    /// (ADR-011 B.2, fix notes "WS-WK"; ADR-020 J.3): the reason it parked for when the wake was
    /// for nothing, `None` when its step is to run. The parallel executor leaves a wake that
    /// found its process running or runnable for that process's next park (`Scheduler::wake`),
    /// and a re-executed step need not come back to the place where it waited: a primitive may
    /// take another branch before it arrives at the checkpoint again, and a candidate's access
    /// passes as a candidate's once the grant it met has returned.
    ///
    /// - **A hold** stands while the script's hold list names the process at that checkpoint
    ///   (`Scheduler::holds_at_checkpoint`: one load without a script). A release takes the entry
    ///   off before it wakes, so one between this look and the park is the park's
    ///   `WokenMeanwhile`, never lost.
    /// - **A turn** is waited for while the candidate still lies under the frame of the access or
    ///   send it waits with (`Interpreter::still_waits_for_turn`); the turn's flag is set before
    ///   its wake, with the same consequence.
    ///
    /// Neither keeps a process from what else it was woken for: a cancellation request, masked
    /// or not — the step delivers it; a masked one's step runs too, and where it does not come
    /// back to the checkpoint the hold ends there, as before —, its transaction's doom and its own
    /// turn (`Interpreter::family_calls`). The look is made once for each wake: `last_wait` is
    /// consumed by a look that lets the step run, but for the step of a join or of an offer's wait,
    /// which reads it itself (`resume_join_hold`, `run_acceptor`, `step_offer_wait`).
    #[cold]
    #[inline(never)]
    fn waits_on(&self, pid: Pid, process: &mut Process) -> Option<WaitReason> {
        let reason = process.last_wait?;
        let waits = !process.cancel.is_requested()
            && !Interpreter::family_calls(process)
            && match reason {
                WaitReason::Checkpoint(id) => self.sched.holds_at_checkpoint(pid, id),
                WaitReason::Turn(scope) => Interpreter::still_waits_for_turn(process, scope),
                _ => false,
            };
        if waits {
            return Some(reason);
        }
        let joins = process.frames.last().is_some_and(|frame| {
            matches!(
                frame.kind,
                FrameKind::Native(
                    NativeKind::StructuredJoin { .. }
                        | NativeKind::ScopeExit { .. }
                        | NativeKind::OfferWait { .. }
                )
            )
        });
        if !joins {
            process.last_wait = None;
        }
        None
    }

    /// Runs `process` for a quantum and — in parallel mode, while nothing else waits for this
    /// worker (`Scheduler::may_run_on`) — for up to `quanta` of the scheduler's quanta in all, a
    /// quantum the JIT scales counting as its scale ([`quantum_scale`]; ADR-036 B.3 as amended by
    /// slices WS-J6 and WS-J6b): requeueing it would only expose it to a thief (ADR-011 A.2).
    /// Under the JIT a quantum inside a transaction's attempt runs as sub-quanta of the
    /// scheduler's steps, each its own `run_for`, whose entry polls a family member's doom and
    /// turn — at most 1 024 steps apart (ADR-020 E.3's note) —; a sub-quantum that spent its
    /// budget goes on to the next without the scheduler while the attention word is clear, and
    /// only the scaled quantum's end, or a yield before the budget's end (`processYield`), asks
    /// `may_run_on`. Any yield on or after the budget's last step — a `processYield` there,
    /// `#atomicRetrying`'s backoff, a send compiled code reaches past its overshoot — counts as a
    /// spent budget, so it waits at most 7 sub-quanta for the scheduler. A family member outside
    /// its attempt runs sub-quanta too ([`is_family_member`]: its next attempt may begin inside a
    /// `run_for`). Outside an attempt the scaled quantum is one `run_for`.
    /// Bounded in steps, so the loop's own checks (a host's budget and deadline, a pool worker's
    /// stop bit, timers, retirement) still come round. The attention word ends
    /// a quantum (ADR-011 A.2): the worker parks at the handshake with the process's caches
    /// flushed, then steps the same process on with what is left of its quantum; the executor's
    /// stop request ends the run like a yield. For the diagnostics only (ADR-022 L.5 as amended
    /// by D43; slice WS-E9.2) the worker publishes the process it runs for the run's extent — a
    /// speculative attempt's shell under its owner's pid, marked — and, while it parks at the
    /// handshake, the process's object and steps (`Scheduler::publish_run`, `publish_parked`):
    /// every run of a process passes here, a driver's inline invocations and a helper's or a
    /// helping owner's shells included.
    ///
    /// [`quantum_scale`]: Self::quantum_scale
    fn run_quanta(&mut self, process: &mut Box<Process>, quanta: u32) -> Step {
        let shell = process.kind.is_shell();
        self.sched.publish_run(self.worker, process.pid, shell);
        // ADR-036 B.3 as amended by slices WS-J6 and WS-J6b (ADR-018 G.4): under the JIT a
        // quantum is `JIT_QUANTUM_SCALE` of the scheduler's. `ran` counts the scheduler's quanta
        // run, against `quanta` (the run-on bound in steps, as without the JIT); `part` what is
        // left of the current scaled quantum. `ran + part` is a multiple of `scale` whenever
        // `part` is refilled, so a run of `run_one` (`quanta` 64, a multiple of the scale) takes
        // at most `quanta` of the scheduler's quanta, and a driver's inline run (`quanta` 1) one
        // scaled quantum. With a scale of 1 — the JIT off, the reference executor, Level 0 —
        // `part` is 0 after every quantum, and the loop is the scheduler's quantum at a time.
        let scale = self.quantum_scale();
        let mut ran = 0u32;
        let mut part = 0u32;
        loop {
            if part == 0 {
                part = scale;
            }
            // Outside an attempt the scaled quantum's rest in one `run_for`; inside one a
            // sub-quantum of the scheduler's steps, whose `run_for` polls a family member's doom
            // and turn at its entry (ADR-020 E.3's note: at most 1 024 steps apart). A family
            // member outside its attempt — after its hand-in, woken to re-execute, restart or
            // settle — runs sub-quanta too: its new attempt begins inside a `run_for`, which
            // absorbs the mode switch, so its first poll comes within that sub-quantum's rest
            // (the review of slice WS-J6b, finding 1).
            let n = if process.txn.is_some() || is_family_member(process) {
                1
            } else {
                part
            };
            let quantum = self.sched.next_quantum().saturating_mul(n);
            let start = process.steps;
            let mut budget = quantum;
            let step = loop {
                let step = self.interp.run_for(self.heap, process, budget);
                let asked = mt_heap::ATTN_SAFEPOINT | mt_heap::ATTN_GATE;
                if step == Step::Yield && self.heap.attention() & asked != 0 {
                    process.authority.flush();
                    self.sched
                        .publish_parked(self.worker, process.object, process.steps, shell);
                    let interp: &mut Interpreter = self.interp;
                    let mut roots: [&mut dyn Roots; 2] = [&mut **process, interp];
                    self.heap.safepoint_between(&mut roots);
                    self.sched.clear_parked(self.worker);
                    let used = process.steps.saturating_sub(start) as u32;
                    if used < quantum && self.heap.attention() & mt_heap::ATTN_STOP == 0 {
                        budget = quantum - used;
                        continue;
                    }
                }
                break step;
            };
            ran = ran.saturating_add(n);
            part -= n;
            // ADR-032 E.7 (slice WS-R1P.3): the quantum's steps to the heap rule's clock, one
            // addition per quantum — counted where the heap's clock is steps, the reference
            // executor's (`HeapConfig::clock`); nothing otherwise.
            self.heap.add_steps(process.steps.saturating_sub(start));
            // §16.8.2: one relaxed load for each quantum while no pause and no debt stand.
            let stops = !self.interp.authority.precedence().pauses().none()
                && self.account(process, process.steps.saturating_sub(start));
            if step == Step::Yield && !stops && self.heap.attention() == 0 {
                // Slice WS-J6b: the scaled quantum's next sub-quantum, without the scheduler,
                // where this one spent its budget — a `processYield` spends fewer steps and goes
                // to the run-on test below, as does the scaled quantum's end; a yield on or after
                // the budget's last step is taken for a spent budget (the doc above).
                if part > 0 && process.steps.saturating_sub(start) >= u64::from(quantum) {
                    continue;
                }
                if ran < quanta && self.sched.may_run_on(self.worker) {
                    continue;
                }
            }
            // ADR-028 B.7 (slice WS-L2.1; the re-check's finding 17): where the pick would end in a
            // yield, a chain of broader Level 0 holding a buffered write is resolved first — the
            // yield, or a park when a callee a helper runs must be waited for. Skipped when the
            // attention word asks for a world stop (the stop comes first); asked only under
            // `--level0=broad`, one load of the session's form for any other pick (the review of
            // slice WS-L2.1: no test of the record with the flag off).
            let step = if step == Step::Yield
                && self.interp.world.level0_form() == crate::Level0Form::Broad
                && !shell
                && self.heap.attention() == 0
                && process.level0_chain_open()
            {
                self.interp
                    .level0_end_of_pick(self.heap, process)
                    .unwrap_or(step)
            } else {
                step
            };
            self.sched.clear_run(self.worker);
            return step;
        }
    }

    /// Ends a run of the process `pid` by `step`: requeued after a yield, parked — its awaited
    /// producer preferred (helping, B.5) —, or settled. A process inside a transaction's attempt
    /// detaches the attempt from this worker first, whatever the step (ADR-019 B.8): another
    /// process on the worker never allocates into the attempt's chunks, and the resumed attempt
    /// continues in the chunk it left when this worker takes it again before a collection, and
    /// opens a fresh chunk elsewhere (`Heap::end_attempt`, slice WS-J3a). Debug builds check that
    /// no collection of the run cleared a reference into a discarded attempt's chunks (B.7).
    fn end_run(&mut self, pid: Pid, process: Box<Process>, step: Step) {
        self.interp.detach_attempt(self.heap, &process);
        self.interp.check_discards(self.heap);
        match step {
            // `run_for` absorbs a mode switch (ADR-019 C.1); were one to reach here, the process
            // would go on from its next instruction like after a yield.
            Step::Continue | Step::Yield | Step::ModeSwitch => self.sched.requeue(pid, process),
            // ADR-022 C.5 (slice WS-L1.1): an observation of the `Level0` mode waits for an
            // attempt — helped when no worker runs it, waited for under the slot's protocol.
            Step::Parked(WaitReason::Level0(slot)) => self.level0_wait(pid, process, slot),
            Step::Parked(reason) => {
                // Helping (B.5): run the awaited producer next when it is runnable.
                let ledger = Arc::clone(&self.interp.ledger);
                if let Some(producer) = self
                    .sched
                    .helper_hint(&reason, |child: ChildIdx| ledger.producer_of(child))
                {
                    self.sched.prefer(producer);
                }
                self.park(pid, process, reason);
            }
            raw @ (Step::Done(_) | Step::Terminated(_) | Step::Error(_)) => {
                self.settle(pid, process, raw);
            }
        }
    }

    /// A helper entry `id` picked (ADR-022 C.3, C.4, H10 steps 2–4; slice WS-L1.1): the claim's
    /// compare-and-swap through its token — a stale token is dropped on the floor and its entry
    /// retired —, the attempt run on this worker in the `Speculative` mode for its quanta
    /// ([`run_level0_attempt`](Self::run_level0_attempt)), then the token requeued after a
    /// preemption or retired at the attempt's end.
    fn run_helper(&mut self, id: Pid) -> Progress {
        let Some(claim) = self.sched.claim_level0(id) else {
            return Progress::Ran(0);
        };
        let mt_sched::Level0Claim {
            table,
            reference,
            shell,
        } = claim;
        let (end, ran) = self.run_level0_attempt(&table, reference, shell);
        match end {
            Level0End::Preempted => self.sched.requeue_level0(id),
            Level0End::Finished | Level0End::Held => self.sched.retire_level0(id),
        }
        Progress::Ran(ran)
    }

    /// Whether the owner's wait for, or help of, slot `slot` of `table` overlaps a later attempt
    /// of its own (ADR-022 H.2's credit; slice WS-L1.2): under the parallel executor with more
    /// than one worker, a slot issued after it is `Issued`, `Preempted` or `Running` — claimable by
    /// another worker or run by one while the owner waits or helps — or already `Done`, having run
    /// beside it: the speculation of `slot` let the continuation issue it before `slot`'s result.
    /// The reference executor's one worker overlaps nothing, nor does a parallel executor of one
    /// worker.
    fn level0_shared(&self, table: &Level0Table, slot: u8) -> bool {
        if !matches!(self.sched.mode(), mt_sched::Mode::Parallel { workers } if workers > 1) {
            return false;
        }
        let order = table.order(slot);
        (0..mt_process::LEVEL0_SLOTS as u8).any(|other| {
            other != slot
                && matches!(
                    table.state(other),
                    Level0State::Issued
                        | Level0State::Preempted
                        | Level0State::Running
                        | Level0State::Done
                )
                && table.order(other) > order
        })
    }

    /// The owner's facts of its wait for, or help of, slot `slot` (H.2; slice WS-L1.2): helped or
    /// waited — counted once per attempt (N.3), `helped` in `RuntimeDiagnostics levelZero` when
    /// `help`, `waited` otherwise —, when it first began (the parallel executor's clock) and
    /// whether it overlapped a later attempt in flight ([`level0_shared`](Self::level0_shared)).
    fn level0_note_wait(&mut self, table: &Level0Table, slot: u8, help: bool) {
        let shared = self.level0_shared(table, slot);
        let now = if self.is_parallel() {
            self.sched.level0_nanos()
        } else {
            0
        };
        let first = table.with_issue(slot, |issue| {
            let first = if help {
                !std::mem::replace(&mut issue.helped, true)
            } else {
                !std::mem::replace(&mut issue.waited, true)
            };
            if issue.wait_ns == 0 {
                issue.wait_ns = now;
            }
            issue.shared |= shared;
            first
        });
        if first {
            if help {
                bump_helped(&self.interp.world, self.worker);
            } else {
                bump_waited(&self.interp.world, self.worker);
            }
        }
    }

    /// The owner `pid`'s wait for the attempt in `slot` of its table (ADR-022 C.5, H.1; slice
    /// WS-L1.1), its observing instruction parked under a `ReExecute` or `Resend` frame: an
    /// attempt no worker runs (`Issued`, `Preempted`) is **helped** — the owner's claim (H10 step
    /// 5), the shell run on this worker for its quanta with the owner lent to the handshake
    /// (`Interpreter::park`), and the owner requeued, its instruction resolving what it finds; a
    /// running or held one is waited for under the slot's protocol (`Scheduler::park_level0`:
    /// `waiting` set and the state re-read before the park, the helper waking the owner after its
    /// publication); an attempt with an outcome lets the owner go on at once.
    fn level0_wait(&mut self, pid: Pid, process: Box<Process>, slot: u8) {
        let Some(table) = process.level0.clone() else {
            self.sched.requeue(pid, process);
            return;
        };
        loop {
            match table.state(slot) {
                Level0State::Issued | Level0State::Preempted => {
                    let reference = table.reference(slot);
                    let Some(shell) = table.claim(reference, false) else {
                        // A worker claimed it meanwhile: look again.
                        continue;
                    };
                    // Counted once per attempt, however many quanta the help takes (N.3).
                    self.level0_note_wait(&table, slot, true);
                    // The owner is no running process of this worker while its attempt runs here:
                    // the interpreter's roots carry it through every collection. A help held at a
                    // helper checkpoint (F.4) hands the shell back `Held`, and the owner, requeued,
                    // finds it so and waits.
                    self.interp.park(*process);
                    let _ = self.run_level0_attempt(&table, reference, shell);
                    let Some(owner) = self.interp.unpark(pid.0) else {
                        return;
                    };
                    self.sched.requeue(pid, Box::new(owner));
                    return;
                }
                Level0State::Running | Level0State::Held => {
                    self.level0_note_wait(&table, slot, false);
                    let _ = self.sched.park_level0(pid, process, slot);
                    return;
                }
                _ => {
                    self.sched.requeue(pid, process);
                    return;
                }
            }
        }
    }

    /// Runs the claimed attempt `reference` of `table` — its shell — on this worker (ADR-022 C.4,
    /// H10 steps 2–4, I; slice WS-L1.1): its label attached (`Heap::begin_level0_attempt`),
    /// `#level0Started` at its first run (the `Level0Boundary` frame's phase), its quanta run in
    /// the `Speculative` mode as a process's are (the handshake reached at every send and
    /// backward jump, the shell lent as this worker's running process), the label detached
    /// whatever the end; then **preempted** — the shell back under `Running → Preempted` —,
    /// **completed** — `#level0Completed`, the result published unless the owner asked for a
    /// drop meanwhile, which a second look after the publication honours (whoever wins the
    /// `Done → Dropped` compare-and-swap discards) —, or **dropped** — the shell emptied, the
    /// chunks discarded, `Dropped(cause)` published. The owner is woken when it waits. Answers
    /// how the run ended and the steps it ran.
    ///
    /// Since slice WS-L1.2 a script's hold at a helper checkpoint holds the attempt (F.4, N.2):
    /// held at `#level0Started` — arrived at before the label is attached — or at
    /// `#level0Completed` — the result kept as the shell's operand above its boundary frame —,
    /// the boundary's phase records it ([`Level0Phase::HeldStarted`],
    /// [`Level0Phase::HeldCompleted`]), the shell goes back `Held` and the hold's entry, listed by
    /// the arrival, is parked ([`Level0End::Held`]); the run its released token claims arrives
    /// there again, a re-arrival, and goes on — into the body, or to the publication. Under the
    /// parallel executor the run notes when the attempt began and when it completed (H.2's
    /// policy).
    fn run_level0_attempt(
        &mut self,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        mut shell: Box<Process>,
    ) -> (Level0End, u64) {
        let worker = self.worker;
        let Some(id) = shell.attempt.as_ref().map(|attempt| attempt.id) else {
            // A shell without its record is a broken hand-over: dropped.
            let waiting = table.drop_attempt(reference, shell, DropCause::Guard);
            if waiting {
                self.sched.wake(Pid(table.pid()));
            }
            return (Level0End::Finished, 0);
        };
        shell.level0 = Some(Arc::clone(table));
        let phase = match shell.frames.first().map(|frame| frame.kind) {
            Some(FrameKind::Native(NativeKind::Level0Boundary { phase, .. })) => Some(phase),
            _ => None,
        };
        match phase {
            // F.4: a completion held at `#level0Completed`, resumed by its released hold's token.
            Some(Level0Phase::HeldCompleted) => {
                let Some(value) = shell.stack.pop() else {
                    shell.level0 = None;
                    self.level0_publish_drop(table, reference, shell, id, DropCause::Guard);
                    return (Level0End::Finished, 0);
                };
                return self.level0_completed(table, reference, shell, id, value, true, 0);
            }
            // `#level0Started` before the attempt's first instruction, and before its label is
            // attached, so that a hold there leaves no chunk open.
            Some(phase @ (Level0Phase::Start | Level0Phase::HeldStarted)) => {
                let rearrival = phase == Level0Phase::HeldStarted;
                let started = crate::level0::STARTED;
                if let mt_sched::Level0Reach::Hold(entry) = self
                    .interp
                    .level0_arrive_helper(self.heap, &shell, table, reference, started, rearrival)
                {
                    set_level0_phase(&mut shell, Level0Phase::HeldStarted);
                    shell.level0 = None;
                    return self.level0_hold(table, reference, shell, entry, 0);
                }
                set_level0_phase(&mut shell, Level0Phase::Body);
            }
            _ => {}
        }
        // H.2 (slice WS-L1.2): when the attempt's body first ran — its first runner's clock,
        // past any hold at `#level0Started`.
        if self.is_parallel() {
            table.note_started(reference, self.sched.level0_nanos());
        }
        self.heap.begin_level0_attempt(worker, id);
        let before = shell.steps;
        let step = self.run_quanta(&mut shell, RUN_ON_QUANTA);
        let ran = shell.steps.saturating_sub(before);
        let _ = self.heap.end_attempt(worker, id);
        // Slice WS-C9.1 (the measuring build `level0-stats`): the run's steps, by how it ended.
        #[cfg(feature = "level0-stats")]
        {
            let method = table.with_issue(reference.slot, |issue| issue.method);
            let ended = match step {
                Step::Continue | Step::Yield | Step::ModeSwitch => 0,
                Step::Done(_) => 1,
                _ => 2,
            };
            self.interp.level0_stat(self.heap, method, |s| match ended {
                0 => s.steps_preempted += ran,
                1 => s.steps_done += ran,
                _ => s.steps_dropped += ran,
            });
        }
        match step {
            Step::Continue | Step::Yield | Step::ModeSwitch => {
                shell.level0 = None;
                table.hand_back(reference, shell, Level0State::Preempted);
                (Level0End::Preempted, ran)
            }
            Step::Done(value) => {
                self.level0_completed(table, reference, shell, id, value, false, ran)
            }
            other => {
                let cause = match other {
                    Step::Terminated(_) => match shell.frames.first().map(|f| f.kind) {
                        Some(FrameKind::Native(NativeKind::Level0Boundary {
                            phase: Level0Phase::Dropped(cause),
                            ..
                        })) => cause,
                        _ => DropCause::Guard,
                    },
                    Step::Error(VmError::Allocation(_) | VmError::StackExhausted { .. }) => {
                        DropCause::Pressure
                    }
                    _ => DropCause::Guard,
                };
                shell.level0 = None;
                self.level0_publish_drop(table, reference, shell, id, cause);
                (Level0End::Finished, ran)
            }
        }
    }

    /// The attempt's method returned `value` (ADR-022 C.4, F.4, N.2): `#level0Completed`
    /// arrived at — `rearrival` for a completion held there whose released hold's token resumed
    /// it (slice WS-L1.2) —; held there, the result is kept as the shell's one operand above its
    /// boundary frame, the phase [`Level0Phase::HeldCompleted`], and the shell handed back
    /// `Held` ([`level0_hold`](Self::level0_hold)); otherwise the completion's time noted (the
    /// parallel executor), the result published unless the owner asked for a drop meanwhile,
    /// which a second look after the publication honours (whoever wins the `Done → Dropped`
    /// compare-and-swap discards), and the owner woken when it waits.
    #[allow(clippy::too_many_arguments)]
    fn level0_completed(
        &mut self,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        mut shell: Box<Process>,
        id: mt_core::AttemptId,
        value: Oop,
        rearrival: bool,
        ran: u64,
    ) -> (Level0End, u64) {
        let slot = reference.slot;
        let completed = crate::level0::COMPLETED;
        if let mt_sched::Level0Reach::Hold(entry) = self
            .interp
            .level0_arrive_helper(self.heap, &shell, table, reference, completed, rearrival)
        {
            let base = shell.frames.first().map_or(0, |frame| frame.operand_base());
            shell.frames.truncate(1);
            shell.stack.truncate(base);
            shell.stack.push(value);
            set_level0_phase(&mut shell, Level0Phase::HeldCompleted);
            shell.level0 = None;
            return self.level0_hold(table, reference, shell, entry, ran);
        }
        shell.level0 = None;
        shell.frames.clear();
        shell.stack.clear();
        if let Some(cause) = table.drop_requested(slot) {
            self.level0_publish_drop(table, reference, shell, id, cause);
        } else {
            if self.is_parallel() {
                table.note_done(reference, self.sched.level0_nanos());
            }
            let waiting = table.complete(reference, shell, value);
            // The second look (H10 step 6 against step 4): a drop the owner requested after the
            // first look — its request stored before its own compare-and-swap (C.8's order), so
            // that this look or the owner's drops the attempt; whoever wins `Done → Dropped`
            // discards. Bound to this attempt's generation (slice WS-L1.5): the owner may have
            // accepted it, freed the slot, issued it again and requested the new attempt's drop
            // meanwhile, which this look must leave to its own runner and the owner.
            if let Some(cause) = table.drop_requested(slot)
                && table.abandon_at(reference, cause)
            {
                let _ = self.heap.discard_attempt(id);
            }
            if waiting {
                self.sched.wake(Pid(table.pid()));
            }
        }
        (Level0End::Finished, ran)
    }

    /// A hold at a helper checkpoint (ADR-022 F.4, H10 step 3; slice WS-L1.2), its arrival
    /// having listed the hold's `entry`: the shell back `Running → Held` — its label detached,
    /// its phase recording the checkpoint —, then the **second look** at the drop request, and
    /// the entry parked in the hold list (`Scheduler::park_level0_hold`; a release that came
    /// meanwhile queues it at once). The runner's own token, if any, is spent.
    ///
    /// The second look is C.8's Dekker pair, as the publication's: an owner that abandoned the
    /// attempt while it ran stored its drop request before its compare-and-swap, which found the
    /// slot `Running`; after the hand-back this look finds the request and drops the attempt —
    /// `Held → Dropped`, whoever wins discards, the owner's look at an abandoned slot or its
    /// abandonment the other party. So no held attempt outlives its owner: a held shell lies in
    /// its slot, which only the owner's process traces (D.7), and an owner that ended traces
    /// nothing. The entry is parked either way; released, it finds its token stale and retires.
    fn level0_hold(
        &mut self,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        shell: Box<Process>,
        entry: Pid,
        ran: u64,
    ) -> (Level0End, u64) {
        let id = shell.attempt.as_ref().map(|attempt| attempt.id);
        table.hand_back(reference, shell, Level0State::Held);
        // Bound to this attempt's generation (slice WS-L1.5; `Level0Table::abandon_at`).
        if let Some(cause) = table.drop_requested(reference.slot)
            && table.abandon_at(reference, cause)
            && let Some(id) = id
        {
            let _ = self.heap.discard_attempt(id);
        }
        let _ = self.sched.park_level0_hold(entry);
        (Level0End::Held, ran)
    }

    /// Publishes a drop of the attempt `id` (ADR-022 C.4, H10 step 4): the shell emptied — no
    /// root may keep a reference into the chunks the discard takes away (ADR-019 B.7's check) —,
    /// the chunks discarded (the label is detached), the shell back under `Running → Dropped`,
    /// the owner woken when it waits.
    fn level0_publish_drop(
        &mut self,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        mut shell: Box<Process>,
        id: mt_core::AttemptId,
        cause: DropCause,
    ) {
        shell.frames.clear();
        shell.stack.clear();
        let _ = self.heap.discard_attempt(id);
        if table.drop_attempt(reference, shell, cause) {
            self.sched.wake(Pid(table.pid()));
        }
    }

    /// One step of the driver `id` (ADR-018 G.1, G.4): it claims the next ready positions of its
    /// operation — one in reference mode, so the seed decides every interleaving, up to
    /// [`DRIVER_CHUNK`] in parallel mode (§11.8) — and starts them, then goes back into its band.
    /// In reference mode it materialises the position as a process runnable in the band, as every
    /// spawn is. In parallel mode it runs the positions on this worker one after another
    /// ([`run_claimed`](Self::run_claimed)), each materialised just before it runs. Either way
    /// it never keeps a claimed position unstarted while an invocation of its waits or spins
    /// (§27.4). Once the operation's word is set the materialisation settles a claimed position
    /// cancelled instead. A driver that finds nothing ready retires, unless a position became
    /// ready meanwhile (`Scheduler::retire_driver`). A driver has no process: an empty one stands
    /// in as the materialisation's rooted creator.
    fn run_driver(&mut self, id: Pid) -> Progress {
        let Some(scope) = self.sched.driver_scope(id) else {
            return Progress::Ran(0);
        };
        let parallel = self.is_parallel();
        if parallel && self.interp.is_transactional_operation(self.heap, scope) {
            return self.run_family_driver(id, scope);
        }
        let chunk = if parallel { DRIVER_CHUNK } else { 1 };
        let mut claimed = [0u32; DRIVER_CHUNK];
        let mut n = self
            .interp
            .ledger
            .claim_positions(scope, &mut claimed[..chunk]);
        if n == 0 {
            let ledger = &self.interp.ledger;
            let retired = self.sched.retire_driver(id, scope, || {
                ledger.claim_positions(scope, &mut claimed[..1]) == 1
            });
            if retired {
                return Progress::Ran(0);
            }
            n = 1;
        }
        let takes_authority = self.interp.takes_authority(self.heap, scope);
        let mut anchor = Process::new(0, Oop::NULL, mt_authority::AuthorityContext::unbound(0));
        let started = if parallel {
            self.run_claimed(id, &mut anchor, scope, &claimed[..n], takes_authority)
        } else {
            self.interp
                .materialise_claimed(
                    self.heap,
                    &mut anchor,
                    scope,
                    &claimed[..n],
                    takes_authority,
                )
                .map(|()| n as u64)
        };
        let ran = match started {
            Ok(ran) => ran,
            Err(error) => {
                let report =
                    format!("an invocation of a structured operation could not start: {error}");
                self.interp
                    .in_operating_system(|interp| interp.host_mut().report_unhandled(&report));
                n as u64
            }
        };
        self.sched.requeue_driver(id);
        Progress::Ran(ran.max(1))
    }

    /// Parallel mode's driver of a transactional operation (ADR-020 K.4 as amended, slice
    /// WS-A11.2): it claims **one** position at a time and runs it at once on this worker, as
    /// [`run_claimed`](Self::run_claimed) runs a claim — then claims the next, up to
    /// [`DRIVER_CHUNK`] positions a step. A window holds a few positions only, and a member that
    /// establishes itself settles within its quantum: a chunk claimed at once would run the
    /// window's positions one after another on this worker while the other workers' drivers find
    /// none, and a driver that went back into its band after each position would leave the
    /// positions ready meanwhile to the drivers an establishment requests. A member that parks —
    /// a candidate handing its outcome in, waiting for its turn — or settles lets the driver go
    /// on; one that yields is a runnable process of this worker's now, and the step ends, the
    /// driver requeued. Nothing claimed waits behind a member that waits or spins (§27.4): a
    /// position is claimed only once the one before it has parked or settled. A driver whose
    /// first claim finds nothing ready retires (`Scheduler::retire_driver`).
    fn run_family_driver(&mut self, id: Pid, scope: mt_core::ScopeIdx) -> Progress {
        let takes_authority = self.interp.takes_authority(self.heap, scope);
        let mut anchor = Process::new(0, Oop::NULL, mt_authority::AuthorityContext::unbound(0));
        let mut ran = 0u64;
        for k in 0..DRIVER_CHUNK {
            let mut claimed = [0u32; 1];
            if self.interp.ledger.claim_positions(scope, &mut claimed) == 0 {
                if k > 0 {
                    break;
                }
                let ledger = &self.interp.ledger;
                let retired = self.sched.retire_driver(id, scope, || {
                    ledger.claim_positions(scope, &mut claimed) == 1
                });
                if retired {
                    return Progress::Ran(0);
                }
            }
            let child = match self.interp.materialise_invocation(
                self.heap,
                &mut anchor,
                scope,
                claimed[0],
                takes_authority,
            ) {
                Ok(Some(child)) => child,
                Ok(None) => continue,
                Err(error) => {
                    let report =
                        format!("an invocation of a structured operation could not start: {error}");
                    self.interp
                        .in_operating_system(|interp| interp.host_mut().report_unhandled(&report));
                    break;
                }
            };
            let pid = Pid(child.pid);
            let pool = self.interp.operation_pool(self.heap, scope);
            self.sched.install_running(pid, child.priority, pool);
            let mut process = child;
            // ADR-019 B.8, as in `run_one` (a fresh invocation runs in no attempt yet).
            self.interp.attach_attempt(self.heap, &process);
            let before = process.steps;
            let step = self.run_quanta(&mut process, 1);
            ran += process.steps.saturating_sub(before);
            let goes_on = matches!(
                step,
                Step::Parked(_) | Step::Done(_) | Step::Terminated(_) | Step::Error(_)
            );
            self.end_run(pid, process, step);
            if !goes_on || !self.starts_another(id, scope) {
                break;
            }
        }
        self.sched.requeue_driver(id);
        Progress::Ran(ran.max(1))
    }

    /// Parallel mode's start of the positions a driver claimed (ADR-018 G.4, the re-armed native
    /// process): each in turn is materialised — in a native process this worker kept from a
    /// settled invocation, re-armed — and runs at once on this worker for one quantum, its slot
    /// `Running` from the start (`Scheduler::install_running`), so a wake is remembered and
    /// diagnostics list it as any running process. An invocation that settles within its quantum
    /// is done and the next position's starts; one that yields or parks becomes an ordinary
    /// scheduled process — requeued, or parked in its slot — and the positions still claimed
    /// are materialised at once as processes runnable on this worker, where thieves may take
    /// them (G.1): no claimed position waits behind an invocation that waits or spins (§27.4).
    /// So are they when a transaction runs alone by now ([`starts_another`](Self::starts_another)).
    /// Answers the steps run; a fault settles the rest of the claim cancelled
    /// (`Interpreter::materialise_claimed`).
    fn run_claimed(
        &mut self,
        id: Pid,
        anchor: &mut Process,
        scope: mt_core::ScopeIdx,
        claimed: &[u32],
        takes_authority: bool,
    ) -> Result<u64, VmError> {
        let mut ran = 0u64;
        for (k, &position) in claimed.iter().enumerate() {
            let child = match self.interp.materialise_invocation(
                self.heap,
                anchor,
                scope,
                position,
                takes_authority,
            ) {
                Ok(Some(child)) => child,
                Ok(None) => continue,
                Err(error) => {
                    for &rest in &claimed[k + 1..] {
                        self.interp.settle_unstarted(scope, rest);
                    }
                    return Err(error);
                }
            };
            let pid = Pid(child.pid);
            let pool = self.interp.operation_pool(self.heap, scope);
            self.sched.install_running(pid, child.priority, pool);
            let mut process = child;
            // ADR-019 B.8, as in `run_one` (a fresh invocation runs in no attempt yet).
            self.interp.attach_attempt(self.heap, &process);
            let before = process.steps;
            let step = self.run_quanta(&mut process, 1);
            ran += process.steps.saturating_sub(before);
            let settled = matches!(step, Step::Done(_) | Step::Terminated(_) | Step::Error(_));
            self.end_run(pid, process, step);
            if !settled || !self.starts_another(id, scope) {
                self.interp.materialise_claimed(
                    self.heap,
                    anchor,
                    scope,
                    &claimed[k + 1..],
                    takes_authority,
                )?;
                break;
            }
        }
        Ok(ran)
    }

    /// Settlement of ADR-011 C.3 (see the module documentation): result assembly, which may
    /// allocate and may park at a settlement checkpoint, then the allocation-free settlement
    /// proper. Cancellation is masked from here on (§8.4: mandatory settlement). A process that
    /// ended fatally inside a transaction's attempt is rolled back first (ADR-019 B.7): the
    /// frames at and above the attempt's boundary go and the attempt is undone and discarded,
    /// allocation-free, before anything of the outcome is assembled — no attempt outlives its
    /// process, and no chunk stays undecided.
    pub fn settle(&mut self, pid: Pid, mut process: Box<Process>, raw: Step) {
        // A.1's "Error(e) → settle(pid, process, VmFault(e)); report" (slice WS-K96): a host
        // reports the fatal error of a process it admitted from the raw outcome it reads
        // (`manytalk run`'s "fatal interpreter error"); every other process's — a Task's, a
        // `future`'s, a fork's, an invocation's, an actor's turn's — is reported here, through
        // the session's reporter, before it settles and before a D.6 park can delay it. The
        // settlement is `Failed` with the minimal `VmFault`, or for out of memory the record its
        // creator observes as `ResourceExhausted` (D199; `assemble`).
        if let Step::Error(error) = raw
            && !process.hosted
        {
            // §16.8.2: the report waits for its reader, who may be held back.
            self.end_pause_of(pid, &process);
            let report = self.fatal_report(&process, &error);
            self.interp.in_host(self.heap, &mut process, |host| {
                host.report_unhandled(&report);
            });
        }
        // §16.8.2: a transaction may have begun to run alone during the report. The settlement is not
        // set aside: the process's creator and its siblings learn of its end now (§10.5). It can
        // discard one attempt of the transaction, whose next one waits for this run. After a second
        // report, those further down, the worker may count as away again: no version may change
        // from there on.
        self.sched.run_on(self.worker);
        let precedence = self.interp.authority.precedence();
        if matches!(raw, Step::Error(_))
            && precedence.pauses_ordered().alone()
            && !precedence.is_family(pid, self.family_of(&process))
        {
            precedence.fatal_end();
        }
        self.interp
            .end_attempt_at_settlement(self.heap, &mut process);
        // §16.8.2: a token the process still has, or waits for, goes back.
        self.interp.settle_precedence(pid);
        // ADR-022 C.8 (slice WS-L1.1): a process that ends with live speculative attempts drops
        // them; its table goes with it after the last helper's hand-back.
        self.interp.level0_end(self.heap, &mut process);
        process.cancel.mask_depth += 1;
        // A process that ends while it waits for mailbox capacity, or holds a slot handed to
        // it, gives both up (ADR-017 B.5): the slot passes to the next waiting sender. One
        // atomic load while no sender waits anywhere.
        if let Some(next) = self.interp.ledger.release_sender(pid) {
            self.sched.wake(next);
        }
        // A process that ends fatally while it holds a queued waiting access gives its ticket up
        // (ADR-019 I.2): settlement does not unwind it, so its access frames' hooks run here and
        // the turn passes to the next one. Nothing while no access of the process ever queued.
        process.leave_access_waits();
        self.interp.discard_offer_wait(&process);
        self.settle_from(pid, process, raw, SettlePhase::Assemble);
    }

    /// The report of the fatal error `error` that ended `process`, a process no host admitted
    /// (A.1; slice WS-K96): `fatal interpreter error in process 7 (a Task): allocation failed:
    /// out of memory: 8000002 words requested, semispace capacity 4194304 words` — the pid, the
    /// process's name when it has one (a turn's is its actor's, which its role names), what it is
    /// where the runtime knows it, and the error in the words of the host's own line.
    fn fatal_report(&self, process: &Process, error: &VmError) -> String {
        let mut who = format!("process {}", process.pid);
        if process.turn.is_none()
            && let Some(name) = self.interp.process_name(self.heap, process)
        {
            who.push_str(&format!(" '{name}'"));
        }
        if let Some(role) = self.process_role(process) {
            who.push_str(&format!(" ({role})"));
        }
        format!("fatal interpreter error in {who}: {error}")
    }

    /// What `process` is, for a report: an actor's turn (with its actor and, but for the init
    /// turn, its selector), a scope's fork, a Task, a `future` or an invocation of a structured
    /// operation; `None` where the records do not say.
    fn process_role(&self, process: &Process) -> Option<String> {
        let ledger = &self.interp.ledger;
        if let Some(turn) = process.turn {
            let actor = self.interp.actor_label(self.heap, turn.actor);
            if turn.kind == MessageKind::Init {
                return Some(format!("the init turn of {actor}"));
            }
            let selector = ledger
                .with_actor(turn.actor, |r| r.active.map(|a| a.message))
                .flatten()
                .and_then(|m| rt_slot(self.heap, m, actor_message::SELECTOR).ok())
                .and_then(|s| rt_bytes(self.heap, s).ok())
                .map(|b| String::from_utf8_lossy(b).into_owned());
            return Some(match selector {
                Some(selector) => format!("a turn of {actor} for #{selector}"),
                None => format!("a turn of {actor}"),
            });
        }
        if let Some(idx) = process.child {
            if ledger.fork_of(idx).is_some() {
                return Some("a fork of a TaskScope".to_owned());
            }
            let handle = ledger.with_child(idx, |r| r.handle)?;
            let kind = rt_slot(self.heap, handle, future_object::KIND).ok()?;
            let symbols = &self.interp.outcome_symbols;
            return if kind.is_reference() && kind == symbols.task {
                Some("a Task".to_owned())
            } else if kind.is_reference() && kind == symbols.future {
                Some("a Future".to_owned())
            } else {
                None
            };
        }
        process
            .invocation
            .map(|_| "an invocation of a structured operation".to_owned())
    }

    /// Records the `#leaseReturned` pass of a settling holder (ADR-018 I) when `lease_pass`
    /// holds its name and frame. A script error has nowhere to go from a settlement and is
    /// dropped, as `settlement_checkpoint` drops one.
    fn pass_lease_returned(
        &self,
        pid: Pid,
        lease_pass: &Option<(Option<String>, mt_sched::FrameContext)>,
    ) {
        if let Some((role, context)) = lease_pass {
            let _ = self
                .sched
                .pass(pid, "leaseReturned", role.as_deref(), context);
        }
    }

    /// A process's true end under `--low-latency` (ADR-037 C.4, G; slice WS-Y3): its outcome's oop
    /// and its remains escape — the world or a handle keeps them —, and its domain ends.
    fn local_settled(&mut self, process: &mut Process, raw: Step) {
        // In every mode of a debug build: the outcome's oop is where the last collection left it.
        debug_assert!(
            !raw_oop(&raw).is_reference() || self.heap.contains(raw_oop(&raw)),
            "a settled process's outcome is a stale reference: {raw:?}"
        );
        if !self.heap.low_latency() {
            return;
        }
        let mut raw = raw;
        trace_raw(&mut raw, &mut |oop| self.heap.local_escape(*oop));
        self.interp.local_end_of(self.heap, process);
    }

    fn settle_from(&mut self, pid: Pid, mut process: Box<Process>, raw: Step, phase: SettlePhase) {
        // ADR-018 D.6: a process that ends fatally with structured obligations settles them
        // first — its operations cancelled, its settlement parked until their members settled.
        let phase = match (raw, phase) {
            (Step::Error(_), SettlePhase::Assemble | SettlePhase::Structured) => {
                if let Some(reason) =
                    self.interp
                        .settle_owned_operations(self.heap, &mut process, pid)
                {
                    self.interp.world.stash_settlement(
                        pid.0,
                        PendingSettlement {
                            raw,
                            phase: SettlePhase::Structured,
                            hold: None,
                        },
                    );
                    self.park(pid, process, reason);
                    return;
                }
                SettlePhase::Assemble
            }
            (_, SettlePhase::Structured) => SettlePhase::Assemble,
            (_, phase) => phase,
        };
        // ADR-020 H.3 (slice WS-F4.1): a member of a transactional operation settles after its
        // establishment — its outcome recorded and its leases returned by its owner —, or
        // abandoned: no result assembly, no publication, only its credit, its default allocation
        // lease and the operation's unsettled count; its native process stays with the worker.
        // One that ended fatally hands a failure in on its own behalf and its settlement parks on
        // `#turn` until its owner established or abandoned it, as D.6 parks an owner's.
        if let Some((scope, position)) = process.invocation
            && self.interp.is_transactional_operation(self.heap, scope)
        {
            self.interp.settling = true;
            self.return_unspent_credit(&mut process);
            let exhausted = exhausted(&raw, process.pid);
            let parked = self.interp.settle_family_member(
                self.heap,
                &mut process,
                scope,
                position,
                exhausted,
            );
            self.interp.settling = false;
            if let Some(reason) = parked {
                self.interp.world.stash_settlement(
                    pid.0,
                    PendingSettlement {
                        raw,
                        phase,
                        hold: None,
                    },
                );
                self.park(pid, process, reason);
                return;
            }
            process.child = None;
            // ADR-037 C.4 (slice WS-Y3): the member is done; its domain ends.
            self.local_settled(&mut process, raw);
            self.interp.recycle_process(process);
            self.sched.forget_settled(pid);
            return;
        }
        // The raw outcome's oops are rooted across the allocations of result assembly.
        let mut raw = raw;
        let mark = self.interp.scratch.len();
        trace_raw(&mut raw, &mut |oop| self.interp.scratch.push(*oop));
        let assembled = match phase {
            SettlePhase::Record(settled) => Assembled::Settled(settled),
            SettlePhase::Assemble | SettlePhase::Structured => {
                self.assemble(pid, &mut process, &raw)
            }
        };
        let mut rooted = mark;
        trace_raw(&mut raw, &mut |oop| {
            *oop = self.interp.scratch[rooted];
            rooted += 1;
        });
        self.interp.scratch.truncate(mark);
        let settled = match assembled {
            Assembled::Settled(settled) => settled,
            Assembled::Hold { id, resume } => {
                self.interp.world.stash_settlement(
                    pid.0,
                    PendingSettlement {
                        raw,
                        phase: resume,
                        hold: Some(id),
                    },
                );
                // A wake that arrived meanwhile makes the process runnable again at once; the
                // loop then resumes the settlement from the stash — or, while the hold is not
                // released, parks it again there (`run_one`; slice WS-K28).
                self.park(pid, process, WaitReason::Checkpoint(id));
                return;
            }
        };
        // ADR-018 I (WS-A6's proposal, adopted by WS-F3): when the mandatory return below
        // returns leases of this holder, `#leaseReturned` is recorded once, under its name, right
        // after they returned and before its outcome becomes visible — so a process the outcome
        // wakes (an owner's join, a parent's cleanup) arrives after it on every executor. The
        // settled process can no longer park, so the arrival never holds (`Scheduler::pass`): a
        // script orders other processes after it, never it after them. Its name and frame are
        // read here, before settlement proper.
        let lease_pass = self.interp.holds_leases(pid).then(|| {
            (
                self.interp.process_name(self.heap, &process),
                self.interp.frame_context(self.heap, &process),
            )
        });
        // Settlement proper (§27.6.8): nothing below allocates.
        self.interp.settling = true;
        // Recipient termination first (§4.20.4, Companion §1.5): the endpoints this process
        // receives are abandoned before its outcome becomes observable, so an observer woken on
        // another worker never sees them still `Ready` (ADR-011 A.2). Their handshake is a GC
        // point: the outcome's oops ride in the scratch holder across it.
        let mark = self.interp.scratch.len();
        self.interp.scratch.push(settled.payload());
        self.interp.scratch.push(raw_oop(&raw));
        self.abandon_endpoints_of(pid, &mut process);
        let settled = with_payload(settled, self.interp.scratch[mark]);
        let raw = with_raw_oop(raw, self.interp.scratch[mark + 1]);
        self.interp.scratch.truncate(mark);
        // §19.12.10: nobody will answer the offers of the children this process supervises.
        self.interp.close_channels_of(pid);
        let turn = process.turn.zip(process.child);
        let mut ready = None;
        if let Some(idx) = process.child {
            // Authority returns before the outcome becomes visible (ADR-018 D.3, B.6; §4.22.7):
            // every lease the child still holds, allocation-free. WS-A6 fills the entry point.
            self.interp.return_all_of(pid);
            // A fork's default allocation lease ends with it and leaves its group (A9.1); the
            // invoker reaches what survives once the outcome is visible.
            self.interp.end_default_lease(&process);
            if let Some(default) = process.authority.default {
                self.interp
                    .end_default_group(default.region, default.lease, false);
            }
            self.pass_lease_returned(pid, &lease_pass);
            self.return_unspent_credit(&mut process);
            if let Some(ep) = process.transfer_endpoint {
                self.settle_endpoint(ep, &settled, pid);
            }
            // A fork: the scope-cancellation condition, the outcome and the membership, in the order that
            // an owner on another worker relies on (§10.3, §10.5; D.3 as amended).
            if !self.interp.settle_fork(self.heap, idx, &settled) {
                let ledger = Arc::clone(&self.interp.ledger);
                let interp: &Interpreter = self.interp;
                let heap: &mut Heap = self.heap;
                let sched = &self.sched;
                ledger.settle_child(
                    idx,
                    settled,
                    |handle, outcome, origin| interp.publish_outcome(heap, handle, outcome, origin),
                    |waiters| sched.wake_all(waiters),
                );
            }
        } else if let Some((scope, position)) = process.invocation {
            // A callback invocation (F.3): its leases — its default allocation lease among them,
            // whose group ends with the operation (A9.1) —, its credit, its endpoint, then its
            // position (D.3).
            self.interp.return_all_of(pid);
            self.interp.end_default_lease(&process);
            self.pass_lease_returned(pid, &lease_pass);
            self.return_unspent_credit(&mut process);
            if let Some(ep) = process.transfer_endpoint {
                self.settle_endpoint(ep, &settled, pid);
            }
            ready = self
                .interp
                .settle_structured_member(self.heap, scope, position, &settled)
                .map(|_| scope);
        }
        if let Some(mut waiters) = self.deferred_wake.take() {
            // Still settlement (§27.6.8): the wakes allocate nothing.
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            self.sched.wake_all(&mut waiters);
        }
        self.interp.settling = false;
        // What is left may allocate, and so collect: a reduction's next position, a turn's report
        // and its actor's next turn. The raw outcome's oop rides in the scratch holder across it.
        let mark = self.interp.scratch.len();
        self.interp.scratch.push(raw_oop(&raw));
        if let Some(scope) = ready {
            // The reduction position this settlement made ready: after settlement proper, a
            // driver is requested for it when none is live (G.1, WS-A7).
            self.interp.materialise_ready(&process, scope);
        }
        process.child = None;
        if process.hosted {
            // A host's process: kept with its raw outcome for the host to read and re-arm. A
            // turn's process is never a host's (ADR-017 C.4), so no actor hold is kept here.
            debug_assert!(turn.is_none(), "a turn's process is never hosted");
            let raw = with_raw_oop(raw, self.interp.scratch[mark]);
            self.interp.scratch.truncate(mark);
            // ADR-037 C.4 (slice WS-Y3): the process is done — its outcome, which the world keeps,
            // and its remains escape; its domain ends.
            self.local_settled(&mut process, raw);
            self.interp.world_outcomes().insert(pid.0, raw);
            self.sched.terminal(pid, Some(process));
        } else {
            // A child: its handle carries the outcome; the process and its slot go.
            // The turn end (ADR-017 C.4) comes first, outside every zone: a failure is
            // reported, the next queued message starts on this worker. Nothing allocated since
            // the outcome was assembled, so its description is still valid here; the settled
            // process is the allocation context (and a root) of the reports. It runs before the
            // slot is forgotten: the slot still reads `Running` while the next turn is
            // materialised, so a deadlock check that stops the world at one of these
            // allocations sees progress instead of an actor whose next turn exists nowhere yet
            // (ADR-011 A.2).
            if let Some((turn, idx)) = turn {
                let failure = match settled {
                    // D199 (slice WS-K96): a one-way or init turn out of memory reports
                    // `ResourceExhausted` to its actor's reporter, its description made here,
                    // outside every zone (a request's requester observes its own; `finish_turn`
                    // reports no request). The turn's frames still root what it allocated: a
                    // turn whose frames filled the heap leaves no room, and its report goes
                    // without a description.
                    Settled::Failed(description, minimal)
                        if description.is_null() && turn.kind != MessageKind::Request =>
                    {
                        Some(
                            self.interp
                                .exhaustion_description(self.heap, &mut process, minimal)
                                .ok()
                                .flatten()
                                .unwrap_or(description),
                        )
                    }
                    Settled::Failed(description, _) => Some(description),
                    Settled::Succeeded(_) | Settled::Cancelled(_) => None,
                };
                if let Err(error) =
                    self.interp
                        .finish_turn(self.heap, &mut process, turn, idx, failure)
                {
                    let report = format!("actor turn end failed: {error}");
                    self.interp
                        .in_operating_system(|interp| interp.host_mut().report_unhandled(&report));
                }
            }
            let raw = with_raw_oop(raw, self.interp.scratch[mark]);
            self.interp.scratch.truncate(mark);
            // ADR-037 C.4 (slice WS-Y3): the process is done; its remains escape and its domain
            // ends.
            self.local_settled(&mut process, raw);
            if process.invocation.is_some() {
                // ADR-018 G.4: the worker keeps the native process for its next invocation.
                self.interp.recycle_process(process);
            } else {
                drop(process);
            }
            self.sched.forget_settled(pid);
            // The turn is done with (ADR-017 amendment "M4 slice 0"): its record has settled and
            // its process is gone, so nothing of it refers to the actor any more. Its hold goes
            // last; the last hold of a terminated actor reclaims the record, whose slot a later
            // actor reuses under the next generation.
            if let Some((turn, _)) = turn {
                self.interp.ledger.release_actor(turn.actor, 1);
            }
        }
    }

    /// Result assembly (C.3, F): the outcome to settle, or a checkpoint hold.
    fn assemble(&mut self, pid: Pid, process: &mut Process, raw: &Step) -> Assembled {
        let origin = pid.0;
        // ADR-018 I: a settling holder of leases arrives once at `#leaseReturnBeforeAcceptance`
        // during its result assembly, under its own name, before the allocation-free return; a
        // hold parks the settlement with the mask kept, as the escrow checkpoints do, and the
        // assembly run again on release is the holder's re-arrival. One atomic load while no
        // lease lives anywhere.
        if self.interp.holds_leases(pid)
            && let Some(id) =
                self.settlement_checkpoint(pid, process, "leaseReturnBeforeAcceptance")
        {
            return Assembled::Hold {
                id,
                resume: SettlePhase::Assemble,
            };
        }
        // ADR-017 C.4: the init turn's result is the behaviour, a one-way turn's result is
        // observed by nobody; a request's reply is validated below like a future's result.
        if let (Some(turn), Step::Done(v)) = (process.turn, raw) {
            match turn.kind {
                MessageKind::Init => {
                    let behaviour = *v;
                    // §15.12.3: with a handle for the initialization, which completes with the reference, the
                    // behaviour is judged as well.
                    let (active, reference) = (self.interp.ledger)
                        .with_actor(turn.actor, |r| (r.active, r.reference))
                        .unwrap_or((None, self.interp.nil));
                    let handle = active
                        .and_then(|turn| self.interp.ledger.with_child(turn.idx, |r| r.handle));
                    let observed = handle.is_some_and(|handle| !handle.is_null());
                    if observed
                        && let Err(violation) = mt_authority::validate_receiver(
                            self.heap,
                            &self.interp.authority,
                            behaviour,
                            turn.actor,
                        )
                        .verdict
                    {
                        return Assembled::Settled(
                            self.boundary_failure(process, violation.describe()),
                        );
                    }
                    // ADR-037 C.4, G (slice WS-Y3): the behaviour goes into the actor's record.
                    self.heap.local_escape(behaviour);
                    self.interp.ledger.with_actor(turn.actor, |r| {
                        r.behaviour = behaviour;
                        r.initialized = true;
                    });
                    return Assembled::Settled(Settled::Succeeded(reference));
                }
                MessageKind::Send => {
                    return Assembled::Settled(Settled::Succeeded(self.interp.nil));
                }
                MessageKind::Request => {}
            }
        }
        // A transfer-mode child, a request in transfer mode, a transfer collection's callback
        // (ADR-018 F.5): the endpoint fixed at acceptance.
        let result_mode = match process.transfer_endpoint {
            Some(ep) => ResultMode::Transfer(ep),
            None => ResultMode::Repeated,
        };
        match *raw {
            Step::Done(v) => match result_mode {
                ResultMode::Repeated => match self.interp.result_rule(self.heap, process) {
                    // A `parallelDo:` callback's result is discarded (§11.4).
                    ResultRule::Discard => Assembled::Settled(Settled::Succeeded(self.interp.nil)),
                    rule => match self.interp.judge_result(self.heap, v, rule) {
                        Ok(()) => Assembled::Settled(Settled::Succeeded(v)),
                        // §9.4, F-34.3-006; §10.3, §11.4 (ADR-018 E.7, F.4): an inadmissible
                        // result is a safe boundary failure of the child.
                        Err(violation) => {
                            Assembled::Settled(self.boundary_failure(process, violation.describe()))
                        }
                    },
                },
                ResultMode::Transfer(ep) => self.assemble_transfer(pid, process, v, ep),
            },
            Step::Terminated(Termination::Unhandled(failed)) => {
                let mut minimal = MinimalFailure::new(Reason::EncodingExhaustion, origin)
                    .with_flag(failure_flags::DETAIL_OMITTED);
                // §8.9: the failure took the place of the process's cancellation and retains it.
                if process.cancel.is_under_way() {
                    minimal = minimal.with_flag(failure_flags::CANCEL_INCORPORATED);
                }
                // §27.6.4: a record without a description says that an offer is missing.
                if !failed.offer.is_null() {
                    minimal = minimal.with_flag(failure_flags::OFFER_OMITTED);
                }
                Assembled::Settled(self.encode_failure(process, failed, minimal))
            }
            Step::Terminated(Termination::Cancelled) => {
                Assembled::Settled(self.cancellation_description(process))
            }
            // The administrator's decision of 2026-12-17 (D199; slice WS-K96): out of memory
            // outside a lease is a resource failure the creator catches, `ResourceExhausted`,
            // where it observes the process — a record that allocates nothing here, while the
            // process's live set is still rooted, and becomes a typed description at its first
            // observation (`exhaustion_description`). So is a request for an object longer than any
            // may be. A host's process keeps its raw outcome, the command's fatal error.
            Step::Error(VmError::Allocation(error)) if error.is_for_want_of_room() => {
                Assembled::Settled(Settled::Failed(Oop::NULL, out_of_memory(origin)))
            }
            // The bound of the process's stacks, and the room above it, used up: observed alike.
            Step::Error(VmError::StackExhausted { .. }) => Assembled::Settled(Settled::Failed(
                Oop::NULL,
                out_of_memory(origin).with_flag(failure_flags::STACK_USED_UP),
            )),
            Step::Error(_) | Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch => {
                Assembled::Settled(Settled::Failed(
                    Oop::NULL,
                    MinimalFailure::new(Reason::VmFault, origin),
                ))
            }
        }
    }

    /// Encodes `failed` through the installed encoder (F.2) into `Failed(description)`;
    /// `Failed(NULL, minimal)` when it cannot allocate; the exception's class object without an
    /// encoder (the slice-1 stand-in).
    fn encode_failure(
        &mut self,
        process: &mut Process,
        failed: Failed,
        minimal: MinimalFailure,
    ) -> Settled {
        let cancelled = process.cancel.is_under_way();
        match self.interp.failure_encoder {
            Some(encode) => {
                match encode(self.interp, self.heap, process, failed, None, cancelled) {
                    Ok(Some(description)) => Settled::Failed(description, minimal),
                    Ok(None) | Err(_) => Settled::Failed(Oop::NULL, minimal),
                }
            }
            None => Settled::Failed(
                self.interp
                    .class_of(self.heap, failed.exception)
                    .unwrap_or(Oop::NULL),
                minimal,
            ),
        }
    }

    /// A failure the runtime raises on the producer's behalf (a rejected result, a bad
    /// transfer descriptor): a fresh exception of the well-known class at `position` with
    /// `message`, encoded like an unhandled one.
    fn synthesized_failure(
        &mut self,
        process: &mut Process,
        position: usize,
        category: ErrorCategory,
        message: &str,
    ) -> Settled {
        let minimal = MinimalFailure {
            category: category_index(category),
            ..MinimalFailure::new(Reason::EncodingExhaustion, process.pid)
                .with_flag(failure_flags::DETAIL_OMITTED)
        };
        let Some(class) = self.interp.well_known_class(position) else {
            return Settled::Failed(Oop::NULL, minimal);
        };
        match self
            .interp
            .new_exception(self.heap, process, class, message)
        {
            Ok(exception) => self.encode_failure(process, exception.into(), minimal),
            Err(_) => Settled::Failed(self.class_object_of_well_known(position), minimal),
        }
    }

    fn boundary_failure(&mut self, process: &mut Process, message: &str) -> Settled {
        self.synthesized_failure(
            process,
            well_known_classes::BOUNDARY_VIOLATION,
            ErrorCategory::BoundaryViolation,
            message,
        )
    }

    fn state_failure(&mut self, process: &mut Process, message: &str) -> Settled {
        self.synthesized_failure(
            process,
            well_known_classes::TRANSFER_STATE_ERROR,
            ErrorCategory::TransferStateError,
            message,
        )
    }

    /// The `CancellationDescription` of a cancelled child (C.2; §8.5): a read-only object
    /// allocated with `AllocationClass::Reporting`, or the minimal record with
    /// `CANCEL_INCORPORATED` packed into a SmallInteger when it cannot be allocated.
    fn cancellation_description(&mut self, process: &mut Process) -> Settled {
        let origin = process.pid;
        let fallback = Oop::small_integer(
            MinimalFailure::new(Reason::EncodingExhaustion, origin)
                .with_flag(failure_flags::DETAIL_OMITTED)
                .with_flag(failure_flags::CANCEL_INCORPORATED)
                .pack(),
        )
        .unwrap_or(Oop::NULL);
        let Some(class) = self
            .interp
            .well_known_class(well_known_classes::CANCELLATION_DESCRIPTION)
        else {
            return Settled::Cancelled(fallback);
        };
        let Ok(tag) = self.interp.runtime_tag(process) else {
            return Settled::Cancelled(fallback);
        };
        let request = AllocRequest::pointers(class, cancellation_description::SLOT_COUNT)
            .with_tag(tag)
            .for_runtime()
            .in_class(AllocationClass::Reporting);
        let mut roots: [&mut dyn Roots; 1] = [process];
        match self.interp.alloc_rooted(self.heap, &mut roots, request) {
            Ok(description) => {
                let nil = self.interp.nil;
                let _ = rt_set_slot(
                    self.heap,
                    description,
                    cancellation_description::REASON,
                    nil,
                );
                let _ = rt_set_slot(
                    self.heap,
                    description,
                    cancellation_description::ORIGIN,
                    small(Pid(origin).as_small()),
                );
                self.heap.set_tag(description, Tag::VALUE);
                Settled::Cancelled(description)
            }
            Err(_) => Settled::Cancelled(fallback),
        }
    }

    /// The region, unit and root a `TransferResult` names, or `None` for anything else.
    fn transfer_result_parts(&self, result: Oop) -> Option<(RegionId, UnitId, Oop)> {
        self.interp.transfer_result_parts(self.heap, result)
    }

    /// Arrives at a runtime-internal settlement checkpoint (A.1); `Some(id)` when it holds.
    fn settlement_checkpoint(
        &self,
        pid: Pid,
        process: &Process,
        name: &str,
    ) -> Option<CheckpointId> {
        let role = self.interp.process_name(self.heap, process);
        let context = self.interp.frame_context(self.heap, process);
        match self.sched.reach(pid, name, role.as_deref(), &context) {
            Reach::Hold(id) => Some(id),
            Reach::Proceed | Reach::Yield | Reach::Error(_) => None,
        }
    }

    /// Escrow publication of a transfer-mode child's result (§4.18.3, §4.20.2; ADR-011 C.3).
    fn assemble_transfer(
        &mut self,
        pid: Pid,
        process: &mut Process,
        result: Oop,
        ep: EndpointIdx,
    ) -> Assembled {
        let ledger = Arc::clone(&self.interp.ledger);
        let Some((state, recipient)) = ledger.with_endpoint(ep, |r| (r.state(), r.recipient))
        else {
            // The endpoint bookkeeping outlives the producer (§4.20.4); a missing record is a
            // ledger fault, reported as a minimal failure.
            return Assembled::Settled(Settled::Failed(
                Oop::NULL,
                MinimalFailure::new(Reason::ResultAssemblyExhaustion, pid.0)
                    .with_flag(failure_flags::DETAIL_OMITTED),
            ));
        };
        let Some((region, unit, root)) = self.transfer_result_parts(result) else {
            return Assembled::Settled(self.boundary_failure(
                process,
                "the result of a transfer-mode child must be a TransferResult",
            ));
        };
        // The producer's principal: the child itself, or for a request in transfer mode the
        // turn, whose regions are its actor's (ADR-017 D.1, A.3).
        let principal = mt_authority::Principal::of(&process.authority);
        let owned = self.interp.authority.region(region).is_some_and(|r| {
            principal.holds(r.domain) && r.sealed == Some(unit) && r.escrow.is_none()
        });
        if !owned {
            return Assembled::Settled(self.boundary_failure(
                process,
                "the producer must own the whole sealed unit it publishes",
            ));
        }
        match state {
            EndpointState::Abandoned => {
                // The receiver abandoned first (§4.20.2): the unit goes straight to managed
                // discard, never claimable; the producer's outcome stays success (F-34.3-031).
                if self.interp.authority.discard(region, unit).is_ok() {
                    ledger.note_discarded_unit();
                }
                self.interp
                    .quiesce(self.heap, process, &[principal.domain()]);
                // The handshake is a GC point: `nil` is read afresh.
                return Assembled::Settled(Settled::Succeeded(self.interp.nil));
            }
            EndpointState::Pending => {}
            _ => {
                return Assembled::Settled(
                    self.state_failure(process, "the transfer endpoint is no longer pending"),
                );
            }
        }
        let recipient_domain = match recipient {
            EndpointRecipient::Process(p) => Domain::Process(p.0),
            EndpointRecipient::Actor(a) => Domain::Actor(a),
        };
        // §4.17.2, §4.17.4, §4.18.3: the root, and the outgoing references of everything that is a member of
        // the unit, for the recipient; references into the unit move with it. A GC point.
        let mark = self.interp.scratch.len();
        self.interp.scratch.push(root);
        let judged = self.interp.judge_units(
            self.heap,
            process,
            mark,
            &[region],
            recipient_domain.into(),
            Afterwards::Ends,
        );
        let root = self.interp.scratch[mark];
        self.interp.scratch.truncate(mark);
        if let Err(why) = judged {
            return Assembled::Settled(self.boundary_failure(process, &why));
        }
        // The fault hook before the compound acceptance (G; F-34.3-027): no escrow, state
        // `Failed` with the exhaustion reason.
        for (class, reason) in [
            (AllocationClass::Admission, Reason::AdmissionExhaustion),
            (AllocationClass::Application, Reason::ApplicationExhaustion),
        ] {
            if ledger
                .check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    class,
                    FaultOperation::EscrowPublish,
                )
                .is_err()
            {
                return Assembled::Settled(Settled::Failed(
                    Oop::NULL,
                    MinimalFailure::new(reason, pid.0).with_flag(failure_flags::DETAIL_OMITTED),
                ));
            }
        }
        if let Some(id) = self.settlement_checkpoint(pid, process, "escrowPublishBeforeAcceptance")
        {
            return Assembled::Hold {
                id,
                resume: SettlePhase::Assemble,
            };
        }
        // Acceptance (§4.18.3), indivisible and allocation-free from here: authority revoked,
        // caches flushed, the endpoint `Ready`, its waiters woken.
        if self
            .interp
            .authority
            .publish_escrow(region, unit, principal, EndpointId(ep.slot))
            .is_err()
        {
            return Assembled::Settled(
                self.state_failure(process, "the unit could not enter escrow"),
            );
        }
        self.interp.leave_out(self.heap, region);
        // The handshake is a GC point: the root is re-read from the scratch holder afterwards.
        let mark = self.interp.scratch.len();
        self.interp.scratch.push(root);
        self.interp
            .quiesce(self.heap, process, &[principal.domain()]);
        let root = self.interp.scratch[mark];
        self.interp.scratch.truncate(mark);
        let nil = self.interp.nil;
        let symbols = self.interp.outcome_symbols;
        let parallel = self.is_parallel();
        let role = self.interp.process_name(self.heap, process);
        let context = self.interp.frame_context(self.heap, process);
        let sched = Arc::clone(&self.sched);
        let heap: &mut Heap = self.heap;
        // The endpoint becomes `Ready` only if it is still `Pending` (§4.20.2): the recipient
        // may have abandoned it on another worker since the state was read above (ADR-011 A.2).
        // In parallel mode `#escrowPublished` is arrived at under the same lock, so its pass
        // precedes every claim (a claimer reads the state under this lock) and the trace keeps
        // the causal order; one worker arrives after waking the claimers, as slice 1 did, so
        // the seeded decisions of reference mode are unchanged.
        let mut published = None;
        ledger.with_endpoint_mut(ep, |r| {
            if r.state() != EndpointState::Pending {
                return;
            }
            r.state.store(EndpointState::Ready as u8, Ordering::Release);
            r.unit = Some(unit.0);
            r.region = Some(region.0);
            r.root = root;
            if r.handle.is_reference() {
                let state = if symbols.ready.is_null() {
                    nil
                } else {
                    symbols.ready
                };
                publish_receiver_slot(heap, r.handle, transfer_receiver::STATE, state);
            }
            let waiters = std::mem::take(&mut r.waiters);
            let reach =
                parallel.then(|| sched.reach(pid, "escrowPublished", role.as_deref(), &context));
            published = Some((waiters, reach));
        });
        let Some((mut waiters, reach)) = published else {
            // Abandoned between validation and acceptance: the unit, already in escrow, goes to
            // managed discard and the producer's outcome stays success (§4.20.2, F-34.3-031).
            if self.interp.authority.discard(region, unit).is_ok() {
                ledger.note_discarded_unit();
            }
            self.interp
                .quiesce(self.heap, process, &[principal.domain()]);
            return Assembled::Settled(Settled::Succeeded(self.interp.nil));
        };
        let reach = match reach {
            Some(reach) => reach,
            None => {
                self.sched.wake_all(&mut waiters);
                match self.settlement_checkpoint(pid, process, "escrowPublished") {
                    Some(id) => Reach::Hold(id),
                    None => Reach::Proceed,
                }
            }
        };
        if let Reach::Hold(id) = reach {
            // A hold keeps the producer parked inside masked publication: the claimers must be
            // able to claim meanwhile (F-34.3-032), so they are woken now.
            self.sched.wake_all(&mut waiters);
            return Assembled::Hold {
                id,
                resume: SettlePhase::Record(Settled::Succeeded(nil)),
            };
        }
        // Parallel mode: the claimers wake once the producer's outcome is published too.
        self.wake_after_publication(&mut waiters);
        Assembled::Settled(Settled::Succeeded(nil))
    }

    /// The endpoint side of a transfer-mode child's settlement (allocation-free): a failed or
    /// cancelled producer flips a still-pending endpoint to `Failed`/`Cancelled` with the
    /// description as its `RESULT` — and, for a packed minimal record, its origin as `ORIGIN`
    /// (ADR-018 A.1; `producer` is the origin of a packed cancellation) — and wakes the claimers
    /// (§4.19.3, §4.20.3). It is the producer's endpoint step, `Ledger::settle_endpoint` (§4.20.4;
    /// slice WS-K11): a terminal endpoint's record is freed, and a `Ready` one is kept for the
    /// claim with its producer marked settled under the same lock, so that the claim, an
    /// abandonment or the recipient's termination frees it — also one that comes before this
    /// child's record is settled below, which left the record live for good before the fix.
    fn settle_endpoint(&mut self, ep: EndpointIdx, settled: &Settled, producer: Pid) {
        if let Some(mut waiters) = self
            .interp
            .take_endpoint_step(self.heap, ep, settled, producer)
        {
            self.wake_after_publication(&mut waiters);
        }
    }

    /// Hands back an unspent tag credit of a settling child (ADR-018 D.3, G.3): one atomic
    /// decrement, allocation-free.
    fn return_unspent_credit(&mut self, process: &mut Process) {
        if std::mem::take(&mut process.tag_credit) {
            self.interp.authority.return_tag_credits(1);
        }
    }

    /// Wakes the claimers of the settling producer's endpoint: at once with one worker, after
    /// the producer's own outcome is published with several (see `deferred_wake`).
    fn wake_after_publication(&mut self, waiters: &mut WaitList) {
        if self.is_parallel() && self.deferred_wake.is_none() {
            self.deferred_wake = Some(std::mem::take(waiters));
        } else {
            self.sched.wake_all(waiters);
        }
    }

    fn is_parallel(&self) -> bool {
        !matches!(self.sched.mode(), mt_sched::Mode::Reference { .. })
    }

    /// The scheduler's quanta `run_quanta` makes one quantum of (ADR-036 B.3 as amended by slices
    /// WS-J6 and WS-J6b; ADR-018 G.4): [`crate::jit::JIT_QUANTUM_SCALE`] while the session's JIT
    /// is on ([`crate::World::jit`], a region made), outside Level 0 (which runs no compiled code,
    /// ADR-036 D.4 (b)), under the parallel executor; 1 otherwise — the reference executor's
    /// seeded quanta, the JIT off and Level 0 keep the scheduler's. Outside a transaction's
    /// attempt the scaled quantum is one `run_for`; inside one it is as many sub-quanta of the
    /// scheduler's steps, each a `run_for` whose entry polls a family member's doom and turn
    /// (`Interpreter::poll_member`; ADR-020 E.3's note: at most 1 024 steps apart), and only the
    /// scaled quantum's end goes to the scheduler. Read once a run: one relaxed load with the JIT
    /// off, beside `run_for`'s own test of the flag.
    #[inline]
    pub fn quantum_scale(&self) -> u32 {
        if self.interp.world.jit() && !self.interp.world.level0() && self.is_parallel() {
            crate::jit::JIT_QUANTUM_SCALE
        } else {
            1
        }
    }

    /// Recipient termination (§4.20.4, Companion §1.5; allocation-free): every unclaimed
    /// endpoint bound to `pid` is abandoned; a `Ready` unit goes to managed discard (§4.20.1:
    /// authority revoked forever, counted in `ledgerCounts`); records whose producer has taken
    /// its endpoint step or settled are freed, the others stay for the late offer and the
    /// producer's endpoint step frees them (`settle_endpoint`; slice WS-K11). A producer that has
    /// not published is asked to cancel and woken, as an explicit `abandon` does (§4.20.2; ADR-041
    /// K); this settlement does not wait for it.
    fn abandon_endpoints_of(&mut self, pid: Pid, process: &mut Process) {
        let ledger = Arc::clone(&self.interp.ledger);
        let sched = Arc::clone(&self.sched);
        let symbols = self.interp.outcome_symbols;
        let nil = self.interp.nil;
        let heap: &mut Heap = self.heap;
        let authority = Arc::clone(&self.interp.authority);
        let mut discarded = false;
        ledger.abandon_endpoints_of(
            pid,
            |producer| !ledger.child_lives(producer),
            |record, was_ready| {
                if record.handle.is_reference() {
                    let state = if symbols.abandoned.is_null() {
                        nil
                    } else {
                        symbols.abandoned
                    };
                    publish_receiver_slot(heap, record.handle, transfer_receiver::STATE, state);
                    publish_receiver_slot(heap, record.handle, transfer_receiver::ENDPOINT, nil);
                }
                if was_ready
                    && let (Some(region), Some(unit)) = (record.region, record.unit)
                    && authority.discard(RegionId(region), UnitId(unit)).is_ok()
                {
                    ledger.note_discarded_unit();
                    discarded = true;
                }
                record.root = Oop::NULL;
            },
            |producer| {
                sched.wake(producer);
            },
        );
        if discarded {
            self.interp.quiesce(self.heap, process, &[Domain::Escrow]);
        }
    }

    fn class_object_of_well_known(&self, position: usize) -> Oop {
        self.interp
            .well_known_class(position)
            .and_then(|index| self.interp.class_object(self.heap, index).ok())
            .unwrap_or(Oop::NULL)
    }
}

/// The minimal record of a process that ran out of memory outside a lease, arising at `origin`
/// (D199; slice WS-K96): `ApplicationExhaustion`, its detail omitted, marked
/// [`OUT_OF_MEMORY`](failure_flags::OUT_OF_MEMORY) for its first observation to make it a typed
/// `ResourceExhausted`.
pub(crate) fn out_of_memory(origin: u64) -> MinimalFailure {
    MinimalFailure::new(Reason::ApplicationExhaustion, origin)
        .with_flag(failure_flags::DETAIL_OMITTED)
        .with_flag(failure_flags::OUT_OF_MEMORY)
}

/// That record for a process whose run ended in `raw`, or the one that says it was the stack (ADR-003's
/// amendment "the bound of a process's stacks"). None for any other end.
fn exhausted(raw: &Step, origin: u64) -> Option<MinimalFailure> {
    match raw {
        Step::Error(VmError::Allocation(error)) if error.is_for_want_of_room() => {
            Some(out_of_memory(origin))
        }
        Step::Error(VmError::StackExhausted { .. }) => {
            Some(out_of_memory(origin).with_flag(failure_flags::STACK_USED_UP))
        }
        _ => None,
    }
}

/// Visits the oops a raw outcome carries, the same ones in the same order each time: the value, or
/// the exception and what was offered at its signal.
pub(crate) fn trace_raw(raw: &mut Step, visitor: &mut dyn FnMut(&mut Oop)) {
    match raw {
        Step::Done(value) => visitor(value),
        Step::Terminated(Termination::Unhandled(failed)) => failed.trace(visitor),
        _ => {}
    }
}

/// The value or the exception a raw outcome carries (`Oop::NULL` when none).
fn raw_oop(raw: &Step) -> Oop {
    match raw {
        Step::Done(v) => *v,
        Step::Terminated(Termination::Unhandled(failed)) => failed.exception,
        _ => Oop::NULL,
    }
}

/// `raw` with its oop replaced by `oop` (after a GC point relocated it). An offer goes with it: the
/// settled outcome's description has it.
fn with_raw_oop(raw: Step, oop: Oop) -> Step {
    match raw {
        Step::Done(_) => Step::Done(oop),
        Step::Terminated(Termination::Unhandled(_)) => {
            Step::Terminated(Termination::Unhandled(oop.into()))
        }
        other => other,
    }
}

/// `settled` with its payload replaced by `payload` (after a GC point relocated it).
fn with_payload(settled: Settled, payload: Oop) -> Settled {
    match settled {
        Settled::Succeeded(_) => Settled::Succeeded(payload),
        Settled::Failed(_, minimal) => Settled::Failed(payload, minimal),
        Settled::Cancelled(_) => Settled::Cancelled(payload),
    }
}

fn category_index(category: ErrorCategory) -> u8 {
    ErrorCategory::ALL
        .iter()
        .position(|c| *c == category)
        .unwrap_or(0) as u8
}

impl Interpreter {
    /// The typed description a minimal record of a process that ran out of memory outside a lease
    /// stands for (the administrator's decision of 2026-12-17, D199; slice WS-K96): a fresh
    /// `ResourceExhausted` encoded by the trusted encoder (F.2) in the observing `process`'s
    /// context — where its creator observes it, after the process and its live set are gone —,
    /// its `origin` the failing process's, so that `value` signals `ResourceExhausted`, `exception`
    /// answers it and an aggregate holds it. Inside a transaction's attempt — a transactional
    /// operation's owner, whose delivery of its members' failures is their only observation —
    /// the description is the attempt's allocation and goes with it. `None` for any other record
    /// and where the exception or its encoding cannot be allocated, or the encoding inside an
    /// attempt retries: the `#minimal` description of reason `applicationExhaustion` stands in,
    /// as for any minimal record.
    pub fn exhaustion_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        minimal: MinimalFailure,
    ) -> Result<Option<Oop>, VmError> {
        if minimal.flags & failure_flags::OUT_OF_MEMORY == 0 {
            return Ok(None);
        }
        let (Some(class), Some(encode)) = (
            self.well_known_class(well_known_classes::RESOURCE_EXHAUSTED),
            self.failure_encoder,
        ) else {
            return Ok(None);
        };
        let message = if minimal.flags & failure_flags::STACK_USED_UP != 0 {
            format!(
                "process {} has used up its stack, and the room for handling that as well. Is the \
                 recursion endless?",
                minimal.origin
            )
        } else {
            format!(
                "process {} ran out of memory outside an allocation lease",
                minimal.origin
            )
        };
        let exception = match self.new_exception(heap, process, class, &message) {
            Ok(exception) => exception,
            Err(VmError::Allocation(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        // The description names the process that ran out, not this one.
        let origin = (minimal.origin != 0).then_some(minimal.origin);
        let description = match encode(self, heap, process, exception.into(), origin, false) {
            Ok(Some(description)) => description,
            Ok(None) | Err(VmError::Allocation(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        heap.local_escape(description);
        Ok(Some(description))
    }

    /// Allocates a `future_object` handle (`Tag::RUNTIME`, `AllocationClass::Admission`) in the
    /// pending state, `KIND` `#task` when `kind_task`; `Oop::NULL` when the image has no
    /// `Future` class (hand-built test images).
    pub fn new_future_handle(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        kind_task: bool,
    ) -> Result<Oop, VmError> {
        let Some(class) = self.well_known_class(well_known_classes::FUTURE) else {
            return Ok(Oop::NULL);
        };
        let mut request =
            AllocRequest::pointers(class, future_object::SLOT_COUNT).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let handle = self.alloc_rooted(heap, roots, request)?;
        let nil = self.nil;
        let symbols = self.outcome_symbols;
        let or_nil = |s: Oop| if s.is_null() { nil } else { s };
        rt_set_slot(heap, handle, future_object::CHILD, nil)?;
        rt_set_slot(heap, handle, future_object::STATE, or_nil(symbols.pending))?;
        rt_set_slot(heap, handle, future_object::OUTCOME, nil)?;
        rt_set_slot(heap, handle, future_object::ORIGIN, nil)?;
        let kind = if kind_task {
            symbols.task
        } else {
            symbols.future
        };
        rt_set_slot(heap, handle, future_object::KIND, or_nil(kind))?;
        rt_set_slot(heap, handle, future_object::SUPERVISOR, nil)?;
        Ok(handle)
    }

    /// Allocates a `task_object` over `future` for `principal` (`Tag::RUNTIME`, Admission) whose
    /// child starts at base priority `priority`. The handle records its one scheduling
    /// permission (§8.11.6): `PERMISSIONS` has `PERMISSION_PRIORITY`, and `PRIORITY_RANGE` is
    /// the accepted range, the scheduler's bands `0` to `2` (a runtime-protected Array of two
    /// SmallIntegers, fixed before acceptance, §8.11.3).
    pub fn new_task_handle(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        future: Oop,
        principal: Pid,
        priority: u8,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::TASK)?;
        let array_class = self.require_class(well_known_classes::ARRAY)?;
        let mark = self.scratch.len();
        self.scratch.push(future);
        let mut request = AllocRequest::pointers(array_class, 2).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let range = self.alloc_rooted(heap, roots, request)?;
        self.scratch.push(range);
        let mut request =
            AllocRequest::pointers(class, task_object::SLOT_COUNT).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let task = self.alloc_rooted(heap, roots, request)?;
        let (future, range) = (self.scratch[mark], self.scratch[mark + 1]);
        self.scratch.truncate(mark);
        let nil = self.nil;
        let (low, high) = (mt_sched::BANDS.start(), mt_sched::BANDS.end());
        rt_set_slot(heap, range, 0, small(i64::from(*low)))?;
        rt_set_slot(heap, range, 1, small(i64::from(*high)))?;
        rt_set_slot(heap, task, task_object::CHILD, nil)?;
        rt_set_slot(
            heap,
            task,
            task_object::PRINCIPAL,
            small(principal.as_small()),
        )?;
        rt_set_slot(heap, task, task_object::OBSERVATION, future)?;
        rt_set_slot(
            heap,
            task,
            task_object::PERMISSIONS,
            small(task_object::PERMISSION_PRIORITY),
        )?;
        rt_set_slot(heap, task, task_object::PRIORITY_RANGE, range)?;
        rt_set_slot(
            heap,
            task,
            task_object::PRIORITY,
            small(i64::from(priority)),
        )?;
        Ok(task)
    }

    /// Writes the packed record index into a handle's `CHILD` slot (a `future_object` or a
    /// `task_object`, which share the slot position); a null handle is left alone.
    pub fn bind_handle_child(
        &self,
        heap: &mut Heap,
        handle: Oop,
        idx: ChildIdx,
    ) -> Result<(), VmError> {
        if handle.is_null() {
            return Ok(());
        }
        let packed = idx
            .pack()
            .ok_or(VmError::Layout("record index does not pack"))?;
        rt_set_slot(heap, handle, future_object::CHILD, small(packed))
    }

    /// A transfer-mode producer's endpoint step (§4.20.3–4.20.4; `Ledger::settle_endpoint`,
    /// slice WS-K11), allocation-free: a failed or cancelled producer flips its still-pending
    /// endpoint `ep` to `Failed` or `Cancelled` with the description as its `RESULT` — and, for a
    /// packed minimal record, its origin as `ORIGIN` (ADR-018 A.1; `producer` is the origin of a
    /// packed cancellation) — and answers the claimers it took off the record, for the caller to
    /// wake (§4.19.3); a terminal endpoint's handle loses its `ENDPOINT`, last of all
    /// ([`publish_receiver_slot`]). The executor's
    /// settlement takes it, and since slice WS-K12 (ADR-028 O.4 item 4) so does the refusal of a
    /// transfer-mode child's materialisation (`childCreate`'s `AfterChildAcceptance` check), which
    /// left the endpoint `Pending` until its recipient terminated. A request that settles without a
    /// turn takes it through `end_endpoint`.
    pub(crate) fn take_endpoint_step(
        &self,
        heap: &mut Heap,
        ep: EndpointIdx,
        settled: &Settled,
        producer: Pid,
    ) -> Option<WaitList> {
        let symbols = self.outcome_symbols;
        let nil = self.nil;
        let (payload, origin) = self.packed_outcome(settled, producer);
        let transition = match settled {
            Settled::Succeeded(_) => None,
            Settled::Failed(..) => Some((EndpointState::Failed, payload)),
            Settled::Cancelled(_) => Some((EndpointState::Cancelled, payload)),
        };
        self.ledger
            .settle_endpoint(ep, |r| {
                let mut waiters = None;
                if let Some((state, payload)) = transition
                    && r.state() == EndpointState::Pending
                {
                    r.state.store(state as u8, Ordering::Release);
                    r.failure = payload;
                    if r.handle.is_reference() {
                        let state = symbols.endpoint_state(state);
                        let state = if state.is_null() { nil } else { state };
                        let _ = rt_set_slot(heap, r.handle, transfer_receiver::RESULT, payload);
                        let _ = rt_set_slot(heap, r.handle, transfer_receiver::ORIGIN, origin);
                        publish_receiver_slot(heap, r.handle, transfer_receiver::STATE, state);
                    }
                    waiters = Some(std::mem::take(&mut r.waiters));
                }
                if r.state().is_terminal() && r.handle.is_reference() {
                    publish_receiver_slot(heap, r.handle, transfer_receiver::ENDPOINT, nil);
                }
                waiters
            })
            .and_then(|(waiters, _)| waiters)
    }

    /// The payload an outcome slot holds for `outcome` and the `ORIGIN` beside it (ADR-018
    /// A.1): a failure without a description carries its [`MinimalFailure`] packed into a
    /// SmallInteger (§27.6.4) and its origin, which the packed form no longer carries, as a
    /// SmallInteger pid; a packed cancellation record carries `origin`, the cancelled process's
    /// pid; every other outcome its payload (`nil` for none) and `nil` as its origin.
    /// Allocation-free.
    pub(crate) fn packed_outcome(&self, outcome: &Settled, origin: Pid) -> (Oop, Oop) {
        let nil = self.nil;
        let pid = |pid: Pid| Oop::small_integer(pid.as_small()).unwrap_or(nil);
        match outcome {
            Settled::Failed(oop, minimal) if oop.is_null() => (
                Oop::small_integer(minimal.pack()).unwrap_or(nil),
                pid(Pid(minimal.origin)),
            ),
            Settled::Cancelled(oop) if oop.small_integer_value().is_some() => (*oop, pid(origin)),
            other => {
                let oop = other.payload();
                (if oop.is_null() { nil } else { oop }, nil)
            }
        }
    }

    /// Settlement's publication (ADR-011 C.3): writes `STATE`, `OUTCOME`, `ORIGIN` and `CHILD :=
    /// nil` into the handle — a `future_object`, or a `scoped_result`, whose first four slots are
    /// the same (ADR-018 A.2). Allocates nothing; a failure without a payload carries its
    /// [`MinimalFailure`] as a SmallInteger (§27.6.4) and its origin in `ORIGIN` (ADR-018 A.1),
    /// `origin` being the record's pid, the origin of a packed cancellation. Runtime bookkeeping
    /// that only settlement writes (ADR-019 C.11, §16.7.2), and settlement runs with no attempt
    /// attached (the module documentation), so the stores stay the checked trusted ones.
    pub fn publish_outcome(&self, heap: &mut Heap, handle: Oop, outcome: &Settled, origin: Pid) {
        if handle.is_null() || !handle.is_reference() {
            return;
        }
        const {
            assert!(
                future_object::OUTCOME == scoped_result::OUTCOME
                    && future_object::ORIGIN == scoped_result::ORIGIN
                    && future_object::CHILD == scoped_result::CHILD
                    && future_object::STATE == scoped_result::STATE
            )
        };
        let nil = self.nil;
        let state = self.outcome_symbols.state(outcome.kind());
        let state = if state.is_null() { nil } else { state };
        let (payload, origin) = self.packed_outcome(outcome, origin);
        // Trusted writes into a runtime-protected object; a layout error here would be a bug
        // in the handle's construction, and settlement cannot report it: the slots stay as
        // they were. `STATE` goes last, behind a release fence: an observer on another worker
        // that reads a terminal `STATE` (with an acquire fence, `mt-facilities` `futures`)
        // also sees the outcome, its origin and everything the producer wrote before settling
        // (ADR-011 A.2; the single-word stores themselves are `Relaxed`, §3.2).
        let _ = rt_set_slot(heap, handle, future_object::OUTCOME, payload);
        let _ = rt_set_slot(heap, handle, future_object::ORIGIN, origin);
        let _ = rt_set_slot(heap, handle, future_object::CHILD, nil);
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);
        let _ = rt_set_slot(heap, handle, future_object::STATE, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_report_their_kind() {
        assert_eq!(Run::Looped, Run::Looped);
        assert_ne!(Run::Timeout, Run::Missing);
        assert_eq!(
            Run::Deadlock("deadlock: x".into()),
            Run::Deadlock("deadlock: x".into())
        );
        assert_eq!(category_index(ErrorCategory::OwnershipError), 0);
        assert!(format!("{:?}", Progress::Idle).contains("Idle"));
    }

    /// ADR-011, "An idle worker sleeps until it is woken": the idle trigger's collection finds the
    /// heap low, and the worker that made it announces that before it sleeps. The look at its next
    /// scheduling decision, which announced it before, comes only when something else wakes it. No
    /// time is measured: each wait here ends at once, and after the one that collected nobody waits
    /// for low space any more.
    #[test]
    fn low_space_found_by_the_idle_collection_is_announced_before_the_worker_sleeps() {
        use mt_heap::{HeapConfig, LowSpaceState, RootSet};
        const BOUND: usize = 1 << 18;
        let mut heap = Heap::new(HeapConfig::fixed(BOUND));
        let mut interp = Interpreter::new(&heap);
        let setting = IdleSetting::parse("1:grown10:3600000:0").unwrap();
        let sched = Scheduler::shared(
            Scheduler::new(mt_sched::Mode::Parallel { workers: 1 }).with_idle(setting),
        );
        interp.set_scheduler(Arc::clone(&sched));
        // The one process keeps 7/8 of the heap and waits for low space. No collection has seen
        // that yet.
        let request = AllocRequest::new(
            mt_core::ClassIndex::new(1).unwrap(),
            mt_core::Format::Pointers,
            BOUND / 8 * 7,
        );
        let kept = heap
            .alloc(WorkerId(0), &mut RootSet::default(), request)
            .unwrap();
        let pid = Pid(sched.next_pid().unwrap());
        let process = Process::new(pid.0, kept, mt_authority::AuthorityContext::unbound(pid.0));
        sched.install_running(pid, process.priority, PoolId::DEFAULT);
        sched.await_low_space(pid);
        sched.park(pid, Box::new(process), WaitReason::LowSpace);
        // The image had something to do and has nothing now: a gap, which the trigger decides.
        sched.note_pick(WorkerId(0), true);
        sched.note_pick(WorkerId(0), false);
        let mut executor = Executor::new(&mut interp, &mut heap);
        executor.until = Some(Instant::now());
        while sched.idle_report().collections == 0 {
            assert_eq!(sched.idle_report(), Default::default(), "it declined");
            assert_eq!(sched.low_space_waiting(), 1, "nothing to announce yet");
            executor.idle_wait();
        }
        assert_eq!(executor.heap.low_space().state, LowSpaceState::Low);
        assert_eq!(sched.low_space_waiting(), 0, "it slept with the news");
        assert_eq!(sched.runnable_count(), 1, "who waited is woken");
    }
}
