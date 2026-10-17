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
//! # Settlement (ADR-011 C.3)
//!
//! `Done(v)` → the repeated-sharing validation (the slice-1 stand-in,
//! `mt_authority::boundary::validate` with `Recipient::Repeated`) → `Succeeded(v)` or `Failed`; an unhandled
//! exception → `Failed` carrying the exception's class object as the stand-in for the
//! `FailureDescription` the encoder (WS-F) will produce; cancellation → `Cancelled`; a fatal
//! interpreter error → `Failed` with a minimal `VmFault` record. The settlement allocates
//! nothing: it runs with `Interpreter::settling` set (the heap allocator asserts against it) and
//! inside the ledger's `NoAllocZone` (the Rust allocator asserts against it in debug builds).

use std::sync::Arc;
use std::time::{Duration, Instant};

use mt_core::layout::{future_object, task_object, well_known_classes};
use mt_core::{AllocationClass, ChildIdx, ErrorCategory, Oop, Pid, PoolId, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_ledger::{
    ChildInit, MinimalFailure, Plan, Reason, ResultMode, Settled, flags as failure_flags,
};
use mt_process::{Process, Termination};
use mt_sched::{DEFAULT_BAND, Scheduler, SlotState};

use crate::runtime::{rt_set_slot, small};
use crate::{Interpreter, Step, VmError};
use mt_authority::boundary::{Mode, Recipient, validate};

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

    /// Settlement of ADR-011 C.3 (see the module documentation): allocation-free. The result's
    /// boundary validation runs first, outside `settling` and the ledger's `NoAllocZone`: it is
    /// result assembly (the engine may allocate its traversal stack for a pointer-holding
    /// value), not settlement.
    pub fn settle(&mut self, pid: Pid, mut process: Box<Process>, raw: Step) {
        process.cancel.mask_depth += 1;
        let origin = pid.0;
        let settled = match raw {
            Step::Done(v) => match validate(
                self.heap,
                &self.interp.authority,
                self.interp.authority.boundary_kinds(),
                v,
                Recipient::Repeated,
                Mode::RepeatedSharing,
            ) {
                Ok(()) => Settled::Succeeded(v),
                Err(_) => Settled::Failed(
                    self.class_object_of_well_known(well_known_classes::BOUNDARY_VIOLATION),
                    MinimalFailure {
                        category: category_index(ErrorCategory::BoundaryViolation),
                        ..MinimalFailure::new(Reason::EncodingExhaustion, origin)
                            .with_flag(failure_flags::DETAIL_OMITTED)
                    },
                ),
            },
            Step::Terminated(Termination::Unhandled(exception)) => Settled::Failed(
                self.interp
                    .class_of(self.heap, exception)
                    .unwrap_or(Oop::NULL),
                MinimalFailure::new(Reason::EncodingExhaustion, origin)
                    .with_flag(failure_flags::DETAIL_OMITTED),
            ),
            Step::Terminated(Termination::Cancelled) => Settled::Cancelled(Oop::NULL),
            Step::Error(_) | Step::Continue | Step::Yield | Step::Parked(_) => {
                Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, origin))
            }
        };
        let ledger = Arc::clone(&self.interp.ledger);
        self.interp.settling = true;
        if let Some(idx) = process.child {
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
        ledger.abandon_endpoints_of(pid);
        self.interp.settling = false;
        process.child = None;
        self.interp.outcomes.insert(pid.0, raw);
        self.sched.terminal(pid, Some(process));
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
