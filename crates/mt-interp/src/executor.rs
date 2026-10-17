//! The reference executor of ADR-011 A.1: the loop over the scheduler that steps one process
//! for a quantum, parks or requeues it, settles it when it ends (C.3), fires timers on the
//! virtual clock, waits for service completions and reports deadlocks.
//!
//! The executor lives here rather than in `mt-sched` because it steps the [`Interpreter`]
//! (`mt-interp` is above `mt-sched` in the layer list); the scheduling state and every decision
//! are the [`Scheduler`]'s. Slice 2 runs one executor per worker thread over the same
//! `Arc<Scheduler>`.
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
//! settlement in `Interpreter::pending_settlements`; the executor resumes it when the process is
//! picked again, re-running the assembly (and so re-validating the receiver's state) before
//! acceptance or continuing after it. **Settlement proper** then runs with
//! `Interpreter::settling` set and inside the ledger's `NoAllocZone`: the endpoint of a failed
//! or cancelled transfer-mode child flips to `Failed`/`Cancelled` with the description as its
//! `RESULT`, the child record settles into the handle, and the terminated process's own
//! endpoints are abandoned (§4.20.4) — a `Ready` unit goes to managed discard through
//! `AuthorityTables::discard` — with their records freed once their producers have settled.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_authority::boundary::{Mode, Recipient, validate};
use mt_authority::{Domain, EndpointId, RegionId, UnitId};
use mt_core::layout::{
    cancellation_description, future_object, region_descriptor_object, task_object,
    transfer_receiver, transfer_result, transfer_unit, well_known_classes,
};
use mt_core::{
    AllocationClass, CheckpointId, ChildIdx, EndpointIdx, ErrorCategory, FaultOperation,
    InjectionPoint, Oop, Pid, PoolId, Tag, WorkerId,
};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_ledger::{
    ChildInit, EndpointState, MinimalFailure, Plan, Reason, Recipient as EndpointRecipient,
    ResultMode, Settled, flags as failure_flags,
};
use mt_process::{Process, Termination, WaitReason};
use mt_sched::{DEFAULT_BAND, Reach, Scheduler, SlotState};

use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, Step, VmError};

/// The trusted failure encoder settlement runs at result assembly (ADR-011 F.2), installed by
/// `mt_facilities::install` (the encoder lives above this crate): answers `Some(description)`,
/// a read-only `FailureDescription` allocated with `AllocationClass::Reporting` in the
/// terminated producer's context, or `None` when only the minimal record can be published
/// (§27.6.4). `Err` is a broken layout and is treated like `None`.
pub type FailureEncoder =
    fn(&mut Interpreter, &mut Heap, &mut Process, Oop) -> Result<Option<Oop>, VmError>;

/// Where a parked settlement resumes (ADR-011 C.3 "Settlement is a resumable native state
/// machine").
#[derive(Clone, Copy, Debug)]
enum SettlePhase {
    /// Before acceptance: result assembly runs again (re-validating the receiver's state).
    Assemble,
    /// Publication is done: settlement proper continues with this outcome.
    Record(Settled),
}

/// A settlement held at a runtime-internal checkpoint (`#escrowPublishBeforeAcceptance`,
/// `#escrowPublished`; ADR-011 A.1, C.3): the raw step the process ended with and the phase to
/// resume at. Kept in `Interpreter::pending_settlements` by pid and traced as a root.
#[derive(Clone, Copy, Debug)]
pub struct PendingSettlement {
    raw: Step,
    phase: SettlePhase,
}

impl PendingSettlement {
    /// Visits the oops the stashed settlement holds.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match &mut self.raw {
            Step::Done(v) | Step::Terminated(Termination::Unhandled(v)) => visitor(v),
            _ => {}
        }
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

/// How long an idle executor waits for a service completion before re-checking the scheduler.
const IDLE_SLICE: Duration = Duration::from_millis(20);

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

/// The reference executor over one interpreter and heap (ADR-011 A.1).
pub struct Executor<'vm> {
    sched: Arc<Scheduler>,
    /// The interpreter being driven.
    pub interp: &'vm mut Interpreter,
    /// The heap.
    pub heap: &'vm mut Heap,
    worker: WorkerId,
}

impl<'vm> Executor<'vm> {
    /// An executor over `interp` (whose scheduler and ledger it shares) and `heap`.
    pub fn new(interp: &'vm mut Interpreter, heap: &'vm mut Heap) -> Executor<'vm> {
        let sched = Arc::clone(&interp.sched);
        let worker = interp.worker;
        Executor {
            sched,
            interp,
            heap,
            worker,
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
                result_mode: ResultMode::Repeated,
                parent: None,
            },
        );
        self.interp.bind_handle_child(self.heap, handle, idx)?;
        process.child = Some(idx);
        process.wait_edge = None;
        process.last_wait = None;
        self.interp.outcomes.remove(&pid.0);
        self.sched.spawn(process, band, PoolId::DEFAULT);
        Ok(pid)
    }

    /// Takes a settled process out of its slot so the host can re-arm it
    /// (`Interpreter::start_send`) and [`readmit`](Self::readmit) it.
    pub fn take_terminal(&mut self, pid: Pid) -> Option<Box<Process>> {
        self.sched.take_terminal(pid)
    }

    /// Runs the loop until `target` is terminal, the step `budget` is spent, the wall-clock
    /// `deadline` passes or nothing can run. Other processes run interleaved; a terminal target
    /// answers its outcome at once.
    pub fn run_until(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Run {
        let mut steps = 0u64;
        loop {
            match self.sched.slot(target) {
                None => return Run::Missing,
                Some(slot) if slot.state() == SlotState::Terminal => {
                    return self.outcome(target);
                }
                Some(_) => {}
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return Run::Timeout;
            }
            match self.run_one() {
                Progress::Ran(n) => {
                    steps += n;
                    if budget.is_some_and(|b| steps >= b) {
                        return Run::Looped;
                    }
                }
                Progress::Idle => {}
                Progress::Deadlock(report) => return Run::Deadlock(report),
                Progress::Quiescent => return Run::Missing,
            }
        }
    }

    /// Runs until no live process remains (every one settled), the budget is spent or a
    /// deadlock is found. Answers `Run::Done(nil)` on quiescence.
    pub fn run_all(&mut self, budget: Option<u64>) -> Run {
        let mut steps = 0u64;
        loop {
            match self.run_one() {
                Progress::Ran(n) => {
                    steps += n;
                    if budget.is_some_and(|b| steps >= b) {
                        return Run::Looped;
                    }
                }
                Progress::Idle => {}
                Progress::Deadlock(report) => return Run::Deadlock(report),
                Progress::Quiescent => return Run::Done(self.interp.nil),
            }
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

    /// One scheduling decision of the loop of ADR-011 A.1.
    fn run_one(&mut self) -> Progress {
        self.sched.fire_timers();
        let Some(pid) = self.sched.pick(self.worker) else {
            if self.sched.live_count() == 0 {
                return Progress::Quiescent;
            }
            if let Some(report) = self.sched.deadlock_report() {
                return Progress::Deadlock(report);
            }
            if self.sched.pending_services() == 0 && self.sched.advance_to_next_timer() {
                self.sched.fire_timers();
                return Progress::Ran(0);
            }
            self.sched.wait_for_runnable(IDLE_SLICE);
            return Progress::Idle;
        };
        let Some(mut process) = self.sched.take(pid) else {
            return Progress::Ran(0);
        };
        if let Some(pending) = self.interp.pending_settlements.remove(&pid.0) {
            // A settlement released from a checkpoint hold (C.3): the process has no frames
            // to run, only its settlement to finish.
            self.settle_from(pid, process, pending.raw, pending.phase);
            return Progress::Ran(0);
        }
        if let Some(idx) = process.child {
            self.interp.ledger.mark_running(idx);
        }
        let quantum = self.sched.next_quantum();
        let before = process.steps;
        let step = self.interp.run_for(self.heap, &mut process, quantum);
        let ran = process.steps.saturating_sub(before);
        match step {
            Step::Continue | Step::Yield => self.sched.requeue(pid, process),
            Step::Parked(reason) => {
                // Helping (B.5): run the awaited producer next when it is runnable.
                let ledger = Arc::clone(&self.interp.ledger);
                if let Some(producer) = self
                    .sched
                    .helper_hint(&reason, |child: ChildIdx| ledger.producer_of(child))
                {
                    self.sched.prefer(producer);
                }
                let _ = self.sched.park(pid, process, reason);
            }
            raw @ (Step::Done(_) | Step::Terminated(_) | Step::Error(_)) => {
                self.settle(pid, process, raw);
            }
        }
        Progress::Ran(ran)
    }

    /// Settlement of ADR-011 C.3 (see the module documentation): result assembly, which may
    /// allocate and may park at a settlement checkpoint, then the allocation-free settlement
    /// proper. Cancellation is masked from here on (§8.4: mandatory settlement).
    pub fn settle(&mut self, pid: Pid, mut process: Box<Process>, raw: Step) {
        process.cancel.mask_depth += 1;
        self.settle_from(pid, process, raw, SettlePhase::Assemble);
    }

    fn settle_from(&mut self, pid: Pid, mut process: Box<Process>, raw: Step, phase: SettlePhase) {
        // The raw outcome's oop is rooted across the allocations of result assembly.
        let mark = self.interp.scratch.len();
        let rooted = match raw {
            Step::Done(v) | Step::Terminated(Termination::Unhandled(v)) => {
                self.interp.scratch.push(v);
                true
            }
            _ => false,
        };
        let assembled = match phase {
            SettlePhase::Record(settled) => Assembled::Settled(settled),
            SettlePhase::Assemble => self.assemble(pid, &mut process, &raw),
        };
        let raw = if rooted {
            let v = self.interp.scratch[mark];
            match raw {
                Step::Done(_) => Step::Done(v),
                Step::Terminated(Termination::Unhandled(_)) => {
                    Step::Terminated(Termination::Unhandled(v))
                }
                other => other,
            }
        } else {
            raw
        };
        self.interp.scratch.truncate(mark);
        let settled = match assembled {
            Assembled::Settled(settled) => settled,
            Assembled::Hold { id, resume } => {
                self.interp
                    .pending_settlements
                    .insert(pid.0, PendingSettlement { raw, phase: resume });
                // A wake that arrived meanwhile makes the process runnable again at once; the
                // loop then resumes the settlement from the stash.
                let _ = self.sched.park(pid, process, WaitReason::Checkpoint(id));
                return;
            }
        };
        // Settlement proper (§27.6.8): nothing below allocates.
        let ledger = Arc::clone(&self.interp.ledger);
        self.interp.settling = true;
        if let Some(idx) = process.child {
            if let Some(ResultMode::Transfer(ep)) = ledger.child(idx).map(|c| c.result_mode) {
                self.settle_endpoint(ep, &settled);
            }
            let interp: &Interpreter = self.interp;
            let heap: &mut Heap = self.heap;
            let sched = &self.sched;
            ledger.settle_child(
                idx,
                settled,
                |handle, outcome| interp.publish_outcome(heap, handle, outcome),
                |waiters| sched.wake_all(waiters),
            );
        }
        self.abandon_endpoints_of(pid);
        self.interp.settling = false;
        process.child = None;
        self.interp.outcomes.insert(pid.0, raw);
        self.sched.terminal(pid, Some(process));
    }

    /// Result assembly (C.3, F): the outcome to settle, or a checkpoint hold.
    fn assemble(&mut self, pid: Pid, process: &mut Process, raw: &Step) -> Assembled {
        let origin = pid.0;
        let result_mode = process
            .child
            .and_then(|idx| self.interp.ledger.child(idx))
            .map_or(ResultMode::Repeated, |c| c.result_mode);
        match *raw {
            Step::Done(v) => match result_mode {
                ResultMode::Repeated => match validate(
                    self.heap,
                    &self.interp.authority,
                    self.interp.authority.boundary_kinds(),
                    v,
                    Recipient::Repeated,
                    Mode::RepeatedSharing,
                ) {
                    Ok(()) => Assembled::Settled(Settled::Succeeded(v)),
                    // §9.4, F-34.3-006: an inadmissible result is a safe boundary failure.
                    Err(violation) => {
                        Assembled::Settled(self.boundary_failure(process, violation.describe()))
                    }
                },
                ResultMode::Transfer(ep) => self.assemble_transfer(pid, process, v, ep),
            },
            Step::Terminated(Termination::Unhandled(exception)) => {
                let minimal = MinimalFailure::new(Reason::EncodingExhaustion, origin)
                    .with_flag(failure_flags::DETAIL_OMITTED);
                Assembled::Settled(self.encode_failure(process, exception, minimal))
            }
            Step::Terminated(Termination::Cancelled) => {
                Assembled::Settled(self.cancellation_description(process))
            }
            Step::Error(_) | Step::Continue | Step::Yield | Step::Parked(_) => Assembled::Settled(
                Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, origin)),
            ),
        }
    }

    /// Encodes `exception` through the installed encoder (F.2) into `Failed(description)`;
    /// `Failed(NULL, minimal)` when it cannot allocate; the exception's class object without an
    /// encoder (the slice-1 stand-in).
    fn encode_failure(
        &mut self,
        process: &mut Process,
        exception: Oop,
        minimal: MinimalFailure,
    ) -> Settled {
        match self.interp.failure_encoder {
            Some(encode) => match encode(self.interp, self.heap, process, exception) {
                Ok(Some(description)) => Settled::Failed(description, minimal),
                Ok(None) | Err(_) => Settled::Failed(Oop::NULL, minimal),
            },
            None => Settled::Failed(
                self.interp
                    .class_of(self.heap, exception)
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
            Ok(exception) => self.encode_failure(process, exception, minimal),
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
        let tag = self.interp.alloc_tag(process);
        let request = AllocRequest::pointers(class, cancellation_description::SLOT_COUNT)
            .with_tag(tag)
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
                    small(i64::from(origin)),
                );
                self.heap.set_tag(description, Tag::VALUE);
                Settled::Cancelled(description)
            }
            Err(_) => Settled::Cancelled(fallback),
        }
    }

    /// The region, unit and root a `TransferResult` names, or `None` for anything else.
    fn transfer_result_parts(&self, result: Oop) -> Option<(RegionId, UnitId, Oop)> {
        let (interp, heap) = (&*self.interp, &*self.heap);
        if !interp.is_instance_of_well_known(heap, result, well_known_classes::TRANSFER_RESULT)
            || heap.len(result) < transfer_result::SLOT_COUNT
        {
            return None;
        }
        let unit = rt_slot(heap, result, transfer_result::UNIT).ok()?;
        let root = rt_slot(heap, result, transfer_result::ROOT).ok()?;
        if !interp.is_instance_of_well_known(heap, unit, well_known_classes::TRANSFER_UNIT)
            || heap.len(unit) < transfer_unit::SLOT_COUNT
        {
            return None;
        }
        let descriptor = rt_slot(heap, unit, transfer_unit::REGION).ok()?;
        if !descriptor.is_reference()
            || !heap.format(descriptor).holds_oops()
            || heap.len(descriptor) < region_descriptor_object::REGION_ID + 1
        {
            return None;
        }
        let region = rt_int(heap, descriptor, region_descriptor_object::REGION_ID).ok()?;
        let unit_id = rt_int(heap, unit, transfer_unit::UNIT).ok()?;
        Some((
            RegionId(u32::try_from(region).ok()?),
            UnitId(u32::try_from(unit_id).ok()?),
            root,
        ))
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
        let nil = self.interp.nil;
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
                "the result of a transfer-mode child must be a TransferResult (§4.18.2)",
            ));
        };
        let owned = self.interp.authority.region(region).is_some_and(|r| {
            r.domain == Domain::Process(pid.0) && r.sealed == Some(unit) && r.escrow.is_none()
        });
        if !owned {
            return Assembled::Settled(self.boundary_failure(
                process,
                "the producer must own the whole sealed unit it publishes (§4.18.2)",
            ));
        }
        match state {
            EndpointState::Abandoned => {
                // The receiver abandoned first (§4.20.2): the unit goes straight to managed
                // discard, never claimable; the producer's outcome stays success (F-34.3-031).
                if self.interp.authority.discard(region, unit).is_ok() {
                    ledger.note_discarded_unit();
                }
                self.interp.quiesce(process, &[Domain::Process(pid.0)]);
                return Assembled::Settled(Settled::Succeeded(nil));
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
            EndpointRecipient::Actor(a) => Domain::Actor(a.0),
        };
        // §4.17.2, §4.18.3: the unit's current outgoing references and the root, for the
        // recipient; references into the unit move with it.
        if let Err(violation) = validate(
            self.heap,
            &self.interp.authority,
            self.interp.authority.boundary_kinds(),
            root,
            Recipient::Transfer {
                unit: region,
                recipient: recipient_domain,
            },
            Mode::Transfer,
        ) {
            return Assembled::Settled(self.boundary_failure(process, violation.describe()));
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
            .publish_escrow(region, unit, pid.0, EndpointId(ep.slot))
            .is_err()
        {
            return Assembled::Settled(
                self.state_failure(process, "the unit could not enter escrow"),
            );
        }
        self.interp.quiesce(process, &[Domain::Process(pid.0)]);
        let symbols = self.interp.outcome_symbols;
        let heap: &mut Heap = self.heap;
        let mut waiters = None;
        ledger.with_endpoint_mut(ep, |r| {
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
                let _ = rt_set_slot(heap, r.handle, transfer_receiver::STATE, state);
            }
            waiters = Some(std::mem::take(&mut r.waiters));
        });
        if let Some(mut waiters) = waiters {
            self.sched.wake_all(&mut waiters);
        }
        if let Some(id) = self.settlement_checkpoint(pid, process, "escrowPublished") {
            return Assembled::Hold {
                id,
                resume: SettlePhase::Record(Settled::Succeeded(nil)),
            };
        }
        Assembled::Settled(Settled::Succeeded(nil))
    }

    /// The endpoint side of a transfer-mode child's settlement (allocation-free): a failed or
    /// cancelled producer flips a still-pending endpoint to `Failed`/`Cancelled` with the
    /// description as its `RESULT` and wakes the claimers (§4.19.3, §4.20.3); a terminal
    /// endpoint's record is freed now that its producer has settled (§4.20.4). A `Ready`
    /// endpoint keeps its record for the claim.
    fn settle_endpoint(&mut self, ep: EndpointIdx, settled: &Settled) {
        let ledger = Arc::clone(&self.interp.ledger);
        let symbols = self.interp.outcome_symbols;
        let nil = self.interp.nil;
        let heap: &mut Heap = self.heap;
        let or_nil = |oop: Oop| if oop.is_null() { nil } else { oop };
        let transition = match settled {
            Settled::Succeeded(_) => None,
            Settled::Failed(description, minimal) => Some((
                EndpointState::Failed,
                if description.is_null() {
                    Oop::small_integer(minimal.pack()).unwrap_or(nil)
                } else {
                    *description
                },
            )),
            Settled::Cancelled(description) => {
                Some((EndpointState::Cancelled, or_nil(*description)))
            }
        };
        let mut waiters = None;
        let terminal = ledger
            .with_endpoint_mut(ep, |r| {
                if let Some((state, payload)) = transition
                    && r.state() == EndpointState::Pending
                {
                    r.state.store(state as u8, Ordering::Release);
                    r.failure = payload;
                    if r.handle.is_reference() {
                        let _ = rt_set_slot(
                            heap,
                            r.handle,
                            transfer_receiver::STATE,
                            or_nil(symbols.endpoint_state(state)),
                        );
                        let _ = rt_set_slot(heap, r.handle, transfer_receiver::RESULT, payload);
                    }
                    waiters = Some(std::mem::take(&mut r.waiters));
                }
                let terminal = !matches!(r.state(), EndpointState::Pending | EndpointState::Ready);
                if terminal && r.handle.is_reference() {
                    let _ = rt_set_slot(heap, r.handle, transfer_receiver::ENDPOINT, nil);
                }
                terminal
            })
            .unwrap_or(false);
        if let Some(mut waiters) = waiters {
            self.sched.wake_all(&mut waiters);
        }
        if terminal {
            ledger.free_endpoint(ep);
        }
    }

    /// Recipient termination (§4.20.4, Companion §1.5; allocation-free): every unclaimed
    /// endpoint bound to `pid` is abandoned; a `Ready` unit goes to managed discard (§4.20.1:
    /// authority revoked forever, counted in `ledgerCounts`); records whose producer has settled
    /// are freed, the others stay for the late offer.
    fn abandon_endpoints_of(&mut self, pid: Pid) {
        let ledger = Arc::clone(&self.interp.ledger);
        let symbols = self.interp.outcome_symbols;
        let nil = self.interp.nil;
        let heap: &mut Heap = self.heap;
        let authority = &mut self.interp.authority;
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
                    let _ = rt_set_slot(heap, record.handle, transfer_receiver::STATE, state);
                    let _ = rt_set_slot(heap, record.handle, transfer_receiver::ENDPOINT, nil);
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
        );
        if discarded {
            mt_authority::Quiescer::quiesce(&*self.sched, &[Domain::Escrow]);
        }
    }

    fn class_object_of_well_known(&self, position: usize) -> Oop {
        self.interp
            .well_known_class(position)
            .and_then(|index| self.interp.class_object(self.heap, index).ok())
            .unwrap_or(Oop::NULL)
    }
}

fn category_index(category: ErrorCategory) -> u8 {
    ErrorCategory::ALL
        .iter()
        .position(|c| *c == category)
        .unwrap_or(0) as u8
}

impl Interpreter {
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
        let kind = if kind_task {
            symbols.task
        } else {
            symbols.future
        };
        rt_set_slot(heap, handle, future_object::KIND, or_nil(kind))?;
        Ok(handle)
    }

    /// Allocates a `task_object` over `future` for `principal` (`Tag::RUNTIME`, Admission).
    /// `PERMISSIONS` is 0 and `PRIORITY_RANGE` nil until WS-F2 fills them.
    pub fn new_task_handle(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        future: Oop,
        principal: Pid,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::TASK)?;
        let mark = self.scratch.len();
        self.scratch.push(future);
        let mut request =
            AllocRequest::pointers(class, task_object::SLOT_COUNT).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let task = self.alloc_rooted(heap, roots, request)?;
        let future = self.scratch[mark];
        self.scratch.truncate(mark);
        let nil = self.nil;
        rt_set_slot(heap, task, task_object::CHILD, nil)?;
        rt_set_slot(
            heap,
            task,
            task_object::PRINCIPAL,
            small(i64::from(principal.0)),
        )?;
        rt_set_slot(heap, task, task_object::OBSERVATION, future)?;
        rt_set_slot(heap, task, task_object::PERMISSIONS, small(0))?;
        rt_set_slot(heap, task, task_object::PRIORITY_RANGE, nil)?;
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

    /// Settlement's publication (ADR-011 C.3): writes `STATE`, `OUTCOME` and `CHILD := nil`
    /// into the handle. Allocates nothing; a failure without a payload carries its
    /// [`MinimalFailure`] as a SmallInteger (§27.6.4).
    pub fn publish_outcome(&self, heap: &mut Heap, handle: Oop, outcome: &Settled) {
        if handle.is_null() || !handle.is_reference() {
            return;
        }
        let nil = self.nil;
        let state = self.outcome_symbols.state(outcome.kind());
        let state = if state.is_null() { nil } else { state };
        let payload = match outcome {
            Settled::Failed(oop, minimal) if oop.is_null() => {
                Oop::small_integer(minimal.pack()).unwrap_or(nil)
            }
            other => {
                let oop = other.payload();
                if oop.is_null() { nil } else { oop }
            }
        };
        // Trusted writes into a runtime-protected object; a layout error here would be a bug
        // in the handle's construction, and settlement cannot report it: the slots stay as
        // they were.
        let _ = rt_set_slot(heap, handle, future_object::STATE, state);
        let _ = rt_set_slot(heap, handle, future_object::OUTCOME, payload);
        let _ = rt_set_slot(heap, handle, future_object::CHILD, nil);
    }
}

/// The band a child runs in unless the facility says otherwise.
pub const CHILD_BAND: u8 = DEFAULT_BAND;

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
        assert_eq!(CHILD_BAND, 1);
        assert!(format!("{:?}", Progress::Idle).contains("Idle"));
    }
}
