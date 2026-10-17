//! Checkpoints and schedule scripts, cancellation points, the scheduler and ledger diagnostics,
//! fault injection, and the independent-creation skeleton of M2 slice 1 (`corpus/PRIMITIVES.md`
//! "Concurrency and scheduling"; ADR-011 A.1, B, C.4, G).
//!
//! # Stand-ins (replaced by WS-F at merge)
//!
//! - [`boundary_stand_in`] stands for `mt_authority::boundary::validate`: immediates, completed
//!   values and read-only objects, shared-region (global) objects and protocol objects pass;
//!   any other identity object is rejected. It is the one place `childCreate` and settlement
//!   call, so the replacement is one function.
//! - The capture plan and the one-shot template of `childCreate` come from the existing
//!   safe-callable construction (`blocks::safe_callable_create`, called, not moved), so a block
//!   whose body contains a lexical `^` cannot be spawned yet (`InvalidCapture`;
//!   `capture::build_template(reject_nlr = false)` lifts this).
//! - A failed child's `OUTCOME` carries the failing exception's *class object* (zero
//!   allocation at settlement) instead of the `FailureDescription` the encoder (ADR-011 F)
//!   will produce; `futureValue` signals `IndependentFailure` whose `failureDescription` is
//!   that class. A fatal interpreter error carries a SmallInteger `MinimalFailure`.
//! - After-acceptance checkpoints (`#childAccepted`) are reached from the corpus façade, one
//!   send after the primitive, so a hold there can never re-execute the acceptance.

use std::sync::Arc;

use mt_bytecode::layout::{block, method};
use mt_core::layout::{
    IMAGE_SHARED_TAG, block_closure, future_object, process_object, task_object, well_known_classes,
};
use mt_core::{AllocationClass, ChildIdx, FaultOperation, InjectionPoint, Oop, Pid, PoolId, Tag};
use mt_heap::{Heap, Roots};
use mt_ledger::{
    CancelOutcome, ChildInit, CountingGovernor, MinimalFailure, Plan, Reason, ResultMode, Settled,
    flags as failure_flags,
};
use mt_process::{FaultCompletion, Marker, NativeKind, Pending, Process, Termination, WaitReason};
use mt_sched::{FrameContext, Reach, ScheduleScript};

use super::blocks::{activate_safe_callable, captured_value, manifest_entries};
use super::{PrimCall, PrimResult, int_arg};
use crate::placeholders::{capture_manifest_object as cm, global_names, independent_failure};
use crate::runtime::{rt_bytes, rt_int, rt_set_slot, rt_slot, small, symbol_is};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

/// Why the stand-in rejected a reference (the shape of `boundary::Violation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandInViolation {
    /// Storage owned by a process (any region tag other than the shared one).
    ProcessOwned,
    /// A runtime-protected object that is not a protocol object (a `Task`, a `Context`, ...).
    OwnerBound,
}

/// The conservative boundary validation of slice 1 (ADR-011 D.2 as a stand-in; see the module
/// documentation): `Ok` when `oop` may cross to another process.
pub fn boundary_stand_in(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
) -> Result<(), StandInViolation> {
    if !oop.is_reference() {
        return Ok(());
    }
    let tag = heap.tag(oop);
    if tag == Tag::VALUE || tag.0 == IMAGE_SHARED_TAG {
        return Ok(());
    }
    if tag == Tag::RUNTIME {
        // Protocol objects and read-only runtime structures pass (C.5); owner-bound handles
        // and activation records do not.
        let passes = [
            well_known_classes::FUTURE,
            well_known_classes::SAFE_CALLABLE,
            well_known_classes::CAPTURE_MANIFEST,
            well_known_classes::VALUE_DESCRIPTOR,
            well_known_classes::COMPILED_METHOD,
            well_known_classes::COMPILED_BLOCK,
            well_known_classes::CLASS,
            well_known_classes::METACLASS,
        ]
        .iter()
        .any(|&position| interp.is_instance_of_well_known(heap, oop, position))
            || interp.is_class_object(heap, oop);
        return if passes {
            Ok(())
        } else {
            Err(StandInViolation::OwnerBound)
        };
    }
    Err(StandInViolation::ProcessOwned)
}

impl Interpreter {
    /// Whether `oop` is a class object (an instance of a metaclass).
    pub fn is_class_object(&self, heap: &Heap, oop: Oop) -> bool {
        let Some(class) = heap.class_index_of(oop) else {
            return false;
        };
        self.class_object(heap, class)
            .is_ok_and(|c| self.is_instance_of_well_known(heap, c, well_known_classes::METACLASS))
    }

    /// Signals an instance of the global class `name` (or fails when the image lacks it) after
    /// dropping the primitive's receiver and arguments; the resumption value, if any, becomes
    /// the value of the send.
    fn signal_from_primitive(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        name: &str,
        message: &str,
    ) -> Out {
        process.stack.truncate(call.base - 1);
        Ok(
            match self.signal_named(heap, process, name, message, FaultCompletion::PushValue) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        )
    }

    /// As [`signal_from_primitive`](Self::signal_from_primitive) for a well-known class.
    fn signal_well_known_from_primitive(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        position: usize,
        message: &str,
    ) -> Out {
        process.stack.truncate(call.base - 1);
        Ok(PrimResult::Control(self.signal_well_known(
            heap,
            process,
            position,
            message,
            FaultCompletion::PushValue,
        )))
    }

    /// The frame context of the top Smalltalk frame (ADR-003): the method's selector, or the
    /// home method's selector for a block.
    pub fn frame_context(&self, heap: &Heap, process: &Process) -> FrameContext {
        for frame in process.frames.iter().rev() {
            if frame.is_native() {
                continue;
            }
            let (kind, code) = match frame.kind {
                mt_process::FrameKind::Block => (
                    "Block",
                    rt_slot(heap, frame.code, block::HOME_METHOD).unwrap_or(frame.code),
                ),
                _ => ("Method", frame.code),
            };
            let selector = rt_slot(heap, code, method::SELECTOR)
                .and_then(|s| rt_bytes(heap, s).map(|b| String::from_utf8_lossy(b).into_owned()))
                .unwrap_or_default();
            return FrameContext { kind, selector };
        }
        FrameContext::none()
    }

    /// The `NAME` of the process's `Process` object as text (the role of ADR-011 A.1), if set.
    pub fn process_name(&self, heap: &Heap, process: &Process) -> Option<String> {
        if !process.object.is_reference() {
            return None;
        }
        let name = rt_slot(heap, process.object, process_object::NAME).ok()?;
        if !name.is_reference() || heap.format(name) != mt_core::Format::Bytes {
            return None;
        }
        Some(String::from_utf8_lossy(heap.bytes(name)).into_owned())
    }

    /// Arrives at a runtime-internal checkpoint from inside a primitive (ADR-011 A.1):
    /// `Some(result)` when the primitive must park or fail, `None` to continue (an unscripted
    /// yield decision is ignored right before a park).
    pub(crate) fn runtime_checkpoint(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        name: &str,
    ) -> Option<Out> {
        let role = self.process_name(heap, process);
        let context = self.frame_context(heap, process);
        match self
            .sched
            .reach(Pid(process.pid), name, role.as_deref(), &context)
        {
            Reach::Proceed | Reach::Yield => None,
            Reach::Hold(id) => Some(Ok(PrimResult::Park(WaitReason::Checkpoint(id)))),
            Reach::Error(message) => Some(self.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_SCHEDULE,
                &message,
            )),
        }
    }
}

/// The text of a Symbol or String argument, or `None`.
fn text_arg(heap: &Heap, oop: Oop) -> Option<String> {
    if oop.is_reference() && heap.format(oop) == mt_core::Format::Bytes {
        Some(String::from_utf8_lossy(heap.bytes(oop)).into_owned())
    } else {
        None
    }
}

/// Whether the process is scheduled (has a slot); a process a host steps itself cannot park.
fn is_scheduled(interp: &Interpreter, process: &Process) -> bool {
    interp.sched.slot(Pid(process.pid)).is_some()
}

// --- checkpoints and scripts (A.1) ---

/// `Checkpoint class >> reach: aSymbol`.
pub fn checkpoint_reach(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(name) = text_arg(heap, call.arg(process, 0)) else {
        return Ok(PrimResult::Fail);
    };
    let role = interp.process_name(heap, process);
    let context = interp.frame_context(heap, process);
    match interp
        .sched
        .reach(Pid(process.pid), &name, role.as_deref(), &context)
    {
        Reach::Proceed => ret(call.receiver(process)),
        Reach::Yield => {
            interp.yield_requested = true;
            ret(call.receiver(process))
        }
        Reach::Hold(id) if is_scheduled(interp, process) => {
            Ok(PrimResult::Park(WaitReason::Checkpoint(id)))
        }
        Reach::Hold(_) => ret(call.receiver(process)),
        Reach::Error(message) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_SCHEDULE,
            &message,
        ),
    }
}

/// `Checkpoint class >> await: aSymbol`.
pub fn checkpoint_await(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(name) = text_arg(heap, call.arg(process, 0)) else {
        return Ok(PrimResult::Fail);
    };
    match interp.sched.await_checkpoint(Pid(process.pid), &name) {
        Reach::Hold(id) if is_scheduled(interp, process) => {
            Ok(PrimResult::Park(WaitReason::Checkpoint(id)))
        }
        Reach::Error(message) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_SCHEDULE,
            &message,
        ),
        _ => ret(call.receiver(process)),
    }
}

/// `ScheduleScript >> primInstall: name checkpoints: anArray orders: anArray`: the
/// checkpoints are 3-element Arrays `{ name. contextOrNil. roleOrNil }`, the orders 2-element
/// Arrays `{ first. then }`; validation and installation errors signal `InvalidSchedule`.
pub fn schedule_install(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let nil = interp.nil;
    let name = text_arg(heap, call.arg(process, 0)).unwrap_or_else(|| "script".to_owned());
    let elements = |oop: Oop| -> Result<Vec<Oop>, VmError> {
        if oop == nil || oop.is_null() {
            return Ok(Vec::new());
        }
        if !interp.is_instance_of_well_known(heap, oop, well_known_classes::ARRAY) {
            return Err(VmError::Layout("schedule script arrays"));
        }
        (0..interp.logical_len(heap, oop))
            .map(|i| rt_slot(heap, oop, i))
            .collect()
    };
    let (Ok(checkpoints), Ok(orders)) = (
        elements(call.arg(process, 1)),
        elements(call.arg(process, 2)),
    ) else {
        return Ok(PrimResult::Fail);
    };
    let mut script = ScheduleScript::new();
    for entry in checkpoints {
        let Ok(parts) = elements(entry) else {
            return Ok(PrimResult::Fail);
        };
        let Some(cp_name) = parts.first().and_then(|o| text_arg(heap, *o)) else {
            return Ok(PrimResult::Fail);
        };
        let context = parts.get(1).and_then(|o| text_arg(heap, *o));
        let role = parts.get(2).and_then(|o| text_arg(heap, *o));
        script = script.checkpoint_full(cp_name, context, role);
    }
    for entry in orders {
        let Ok(parts) = elements(entry) else {
            return Ok(PrimResult::Fail);
        };
        let (Some(first), Some(then)) = (
            parts.first().and_then(|o| text_arg(heap, *o)),
            parts.get(1).and_then(|o| text_arg(heap, *o)),
        ) else {
            return Ok(PrimResult::Fail);
        };
        script = script.order(first, then);
    }
    let validated = match script.validate() {
        Ok(v) => v,
        Err(error) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_SCHEDULE,
                &error.to_string(),
            );
        }
    };
    if let Err(message) = interp.sched.install_script(&name, validated) {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_SCHEDULE,
            &message,
        );
    }
    ret(call.receiver(process))
}

/// `ScheduleScript >> uninstall`: answers whether the script was complete (`nil` without one).
pub fn schedule_uninstall(
    interp: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    match interp.sched.uninstall_script() {
        Some(complete) => ret(interp.boolean(complete)),
        None => ret(interp.nil),
    }
}

/// `ScheduleScript class >> status`: `{ isComplete. remaining. trace }`, the two Arrays
/// holding Symbols.
pub fn schedule_status(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let status = interp.sched.script_status();
    let result = interp.new_array(heap, process, 3)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    let complete = interp.boolean(status.complete);
    rt_set_slot(heap, result, 0, complete)?;
    for (slot, names) in [(1usize, &status.remaining), (2, &status.trace)] {
        let array = interp.new_array(heap, process, names.len())?;
        interp.scratch.push(array);
        for (i, name) in names.iter().enumerate() {
            let symbol = interp.intern(heap, process, name.as_bytes())?;
            let array = interp.scratch[mark + 1];
            rt_set_slot(heap, array, i, symbol)?;
        }
        let array = interp.scratch.pop().expect("pushed above");
        heap.set_tag(array, Tag::VALUE);
        let result = interp.scratch[mark];
        rt_set_slot(heap, result, slot, array)?;
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    heap.set_tag(result, Tag::VALUE);
    ret(result)
}

// --- cancellation point (§8.2) ---

/// `ProcessorScheduler >> checkCancellation`: an explicit cancellation point.
pub fn process_check_cancellation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if process.accept_cancellation() {
        process.stack.truncate(call.base - 1);
        return Ok(PrimResult::Control(interp.unwind(
            heap,
            process,
            Pending::Terminate(Termination::Cancelled),
        )));
    }
    ret(call.receiver(process))
}

// --- diagnostics (§31) ---

/// `RuntimeDiagnostics class >> processes`: an Array of read-only Arrays
/// `{ pid. name. band. state. waitKind. steps }`, one per process the scheduler knows.
pub fn processes_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let mut infos = interp.sched.snapshot();
    // The calling process is out of its slot while it runs: its own row comes from itself.
    for info in infos.iter_mut() {
        if info.pid.0 == process.pid {
            info.object = process.object;
            info.steps = process.steps;
        }
    }
    let nil = interp.nil;
    let mark = interp.scratch.len();
    // The name oops first, rooted in the scratch holder, before anything is allocated.
    for info in &infos {
        let name = if info.object.is_reference() {
            rt_slot(heap, info.object, process_object::NAME).unwrap_or(nil)
        } else {
            nil
        };
        interp.scratch.push(name);
    }
    let outer = interp.new_array(heap, process, infos.len())?;
    interp.scratch.push(outer);
    let outer_slot = mark + infos.len();
    for (i, info) in infos.iter().enumerate() {
        let row = interp.new_array(heap, process, 6)?;
        interp.scratch.push(row);
        let state = interp.intern(heap, process, info.state.name().as_bytes())?;
        let row = interp.scratch[outer_slot + 1];
        rt_set_slot(heap, row, 3, state)?;
        let wait = match info.wait_kind {
            Some(kind) => interp.intern(heap, process, kind.as_bytes())?,
            None => nil,
        };
        let row = interp.scratch.pop().expect("pushed above");
        rt_set_slot(heap, row, 0, small(i64::from(info.pid.0)))?;
        rt_set_slot(heap, row, 1, interp.scratch[mark + i])?;
        rt_set_slot(heap, row, 2, small(i64::from(info.band)))?;
        rt_set_slot(heap, row, 4, wait)?;
        rt_set_slot(heap, row, 5, small(info.steps as i64))?;
        heap.set_tag(row, Tag::VALUE);
        let outer = interp.scratch[outer_slot];
        rt_set_slot(heap, outer, i, row)?;
    }
    let outer = interp.scratch[outer_slot];
    interp.scratch.truncate(mark);
    heap.set_tag(outer, Tag::VALUE);
    ret(outer)
}

/// `RuntimeDiagnostics class >> ledgerCounts`: a read-only Array of ten SmallIntegers
/// `{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints.
/// readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages }`.
pub fn ledger_counts(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let counts = interp.ledger.counts();
    let regions = interp.authority.region_count() as u32;
    let values = [
        counts.children,
        counts.children_capacity,
        counts.endpoints,
        counts.endpoints_capacity,
        counts.pending_endpoints,
        counts.ready_endpoints,
        counts.abandoned_endpoints,
        counts.discarded_units,
        regions,
        0,
    ];
    let array = interp.new_array(heap, process, values.len())?;
    for (i, v) in values.iter().enumerate() {
        rt_set_slot(heap, array, i, small(i64::from(*v)))?;
    }
    heap.set_tag(array, Tag::VALUE);
    ret(array)
}

// --- fault injection (G) ---

/// `RuntimeFaultInjection class >> failAt: point class: class operation: op nth: n during:
/// aBlock`: installs a `CountingGovernor` runtime-wide for the block's dynamic extent under a
/// `FaultScope` frame (uninstalled on every exit) and answers whether it fired; `#notAvailable`
/// in a build without the `fault-injection` feature.
pub fn fault_inject(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (point, class, operation, nth, block) = (
        text_arg(heap, call.arg(process, 0)),
        text_arg(heap, call.arg(process, 1)),
        text_arg(heap, call.arg(process, 2)),
        int_arg(call, process, 3),
        call.arg(process, 4),
    );
    let parsed = (|| {
        let point: InjectionPoint = point?.parse().ok()?;
        let class: AllocationClass = class?.parse().ok()?;
        let operation: FaultOperation = operation?.parse().ok()?;
        Some((point, class, operation))
    })();
    let Some((point, class, operation)) = parsed else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "unknown injection point, allocation class or operation",
        );
    };
    let Some(nth) = nth.filter(|n| *n >= 1) else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "nth: must be a positive Integer",
        );
    };
    if interp.block_arity(heap, block) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    if !mt_ledger::is_available() {
        let symbol = interp.intern(heap, process, b"notAvailable")?;
        return ret(symbol);
    }
    if interp.fault_scope.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "a fault governor is already installed",
        );
    }
    let governor = Arc::new(CountingGovernor::for_operation(
        point, class, operation, nth as u64,
    ));
    #[cfg(feature = "fault-injection")]
    mt_ledger::set_governor(Some(
        Arc::clone(&governor) as Arc<dyn mt_ledger::FaultGovernor>
    ));
    interp.fault_scope = Some(governor);
    process.push_native(NativeKind::FaultScope, Marker::RuntimeCleanup, call.arity);
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    let block = call.arg(process, 4);
    Ok(PrimResult::Control(interp.invoke_block(
        heap,
        process,
        block,
        &[],
    )))
}

// --- independent creation (C.4 `childCreate`) ---

fn is_future(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::FUTURE)
}

fn is_task(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::TASK)
}

/// `BlockClosure >> privateSpawnSnapshotting: names transferTo: receiverOrNil on: poolOrNil
/// controlled: aBoolean` (ADR-011 C.4; the slice-1 skeleton, see the module documentation).
pub fn child_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let nil = interp.nil;
    let closure = call.receiver(process);
    if !interp.is_instance_of_well_known(heap, closure, well_known_classes::BLOCK_CLOSURE) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "independent creation inside a transaction",
        );
    }
    let (transfer, pool, controlled) = (
        call.arg(process, 1),
        call.arg(process, 2),
        call.arg(process, 3),
    );
    if transfer != nil {
        // Transfer results arrive with WS-F2 (`TransferReceiver`).
        return Ok(PrimResult::Fail);
    }
    if pool != nil && !symbol_is(heap, pool, b"default") {
        return Ok(PrimResult::Fail);
    }
    let controlled = controlled == interp.true_object;
    // 1. Boundary validation of the captures (stand-in for `Recipient::Child`).
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    if !manifest.is_null() && manifest != nil {
        let references_self =
            rt_slot(heap, manifest, cm::PLACEHOLDER_REFERENCES_SELF)? == interp.true_object;
        if references_self {
            let receiver = rt_slot(heap, closure, block_closure::RECEIVER)?;
            if boundary_stand_in(interp, heap, receiver).is_err() {
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    well_known_classes::BOUNDARY_VIOLATION,
                    "the block's receiver (self) is owned by the creating process",
                );
            }
        }
        let immutable = manifest_entries(
            interp,
            heap,
            rt_slot(heap, manifest, cm::PLACEHOLDER_IMMUTABLE_BINDINGS)?,
        )?;
        let mutable = manifest_entries(
            interp,
            heap,
            rt_slot(heap, manifest, cm::PLACEHOLDER_MUTABLE_CELLS)?,
        )?;
        for (name, level, index) in immutable.into_iter().chain(mutable) {
            let value = captured_value(interp, heap, closure, level, index)?;
            if boundary_stand_in(interp, heap, value).is_err() {
                let name = text_arg(heap, name).unwrap_or_default();
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    well_known_classes::BOUNDARY_VIOLATION,
                    &format!("the captured binding {name} is owned by the creating process"),
                );
            }
        }
    }
    // 2. The one-shot environment template: the safe-callable construction over the plan
    //    (receiver = the block, argument 0 = the names).
    let sub = PrimCall {
        name: "safeCallableCreate",
        method_slot: call.method_slot,
        selector_slot: call.selector_slot,
        base: call.base,
        arity: 1,
    };
    let callable = match super::blocks::safe_callable_create(interp, heap, process, &sub)? {
        PrimResult::Return(callable) => callable,
        PrimResult::Fail => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::INVALID_CAPTURE,
                "the block cannot be spawned: every mutable capture needs a snapshot and the body may not contain a non-local return",
            );
        }
        _ => return Err(VmError::Layout("safeCallableCreate answered control")),
    };
    let mark = interp.scratch.len();
    interp.scratch.push(callable);
    // 3. Admission (G): the hook before the reservation and before the handle.
    let ledger = Arc::clone(&interp.ledger);
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ChildCreate,
        )
        .is_err()
    {
        interp.scratch.truncate(mark);
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "admission bookkeeping could not be allocated",
        );
    }
    let Ok(mut reservation) = ledger.reserve(Plan::ONE_CHILD) else {
        interp.scratch.truncate(mark);
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the admission ledger has no child record left",
        );
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ChildCreate,
        )
        .is_err()
    {
        drop(reservation);
        interp.scratch.truncate(mark);
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the handle could not be allocated",
        );
    }
    interp.ensure_outcome_symbols(heap, process)?;
    let handle = {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.new_future_handle(heap, &mut roots, controlled)?
    };
    interp.scratch.push(handle);
    let principal = Pid(process.pid);
    if controlled {
        let mut roots: [&mut dyn Roots; 1] = [process];
        let task = interp.new_task_handle(heap, &mut roots, handle, principal)?;
        interp.scratch.push(task);
    }
    // 4. Acceptance: the record exists from here; the handles point at it.
    let child_pid = Pid(interp.sched.next_pid());
    let requested = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let handle = interp.scratch[mark + 1];
    let idx = ledger.accept_child(
        &mut reservation,
        ChildInit {
            pid: child_pid,
            handle,
            requested: Arc::clone(&requested),
            hash: 0,
            id: None,
            pool: PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(process.pid),
            result_mode: ResultMode::Repeated,
            parent: process.child,
        },
    );
    drop(reservation);
    interp.bind_handle_child(heap, handle, idx)?;
    if controlled {
        let task = interp.scratch[mark + 2];
        interp.bind_handle_child(heap, task, idx)?;
    }
    // 5. Materialisation (X-27.6.10-02: a denied application allocation settles the accepted
    //    record with a minimal failure; the child never runs).
    if ledger
        .check(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            FaultOperation::ChildCreate,
        )
        .is_err()
    {
        let failed = Settled::Failed(
            Oop::NULL,
            MinimalFailure::new(Reason::ApplicationExhaustion, child_pid.0)
                .with_flag(failure_flags::DETAIL_OMITTED),
        );
        let sched = Arc::clone(&interp.sched);
        let interp_ref: &Interpreter = interp;
        ledger.settle_child(
            idx,
            failed,
            |handle, outcome| interp_ref.publish_outcome(heap, handle, outcome),
            |waiters| sched.wake_all(waiters),
        );
        let answer = interp.scratch[if controlled { mark + 2 } else { mark + 1 }];
        interp.scratch.truncate(mark);
        return ret(answer);
    }
    let mut child = interp.new_child_process(heap, process, child_pid, requested)?;
    child.child = Some(idx);
    child.priority = 1;
    let callable = interp.scratch[mark];
    child.stack.push(callable);
    activate_safe_callable(interp, heap, &mut child, 0)?;
    interp.sched.spawn(
        Box::new(child),
        crate::executor::CHILD_BAND,
        PoolId::DEFAULT,
    );
    let answer = interp.scratch[if controlled { mark + 2 } else { mark + 1 }];
    interp.scratch.truncate(mark);
    ret(answer)
}

impl Interpreter {
    /// A child process for `childCreate`: `pid` was taken from the scheduler, `requested` is the
    /// record's cancellation word; the `Process` object is allocated with the creator rooted.
    pub fn new_child_process(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        pid: Pid,
        requested: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Process, VmError> {
        let region = self
            .authority
            .create_region(mt_authority::Domain::Process(pid.0));
        let tag = self.authority.root_tag(region);
        let ctx =
            mt_authority::AuthorityContext::new(pid.0, region, mt_authority::SubdivisionId(tag.0));
        let mut child = Process::new(pid.0, Oop::NULL, ctx);
        child.cancel = mt_process::Cancellation::with_handle(requested);
        if let Some(class) = self.well_known_class(well_known_classes::PROCESS) {
            let request =
                mt_heap::AllocRequest::pointers(class, process_object::SLOT_COUNT).with_tag(tag);
            let mut roots: [&mut dyn Roots; 2] = [creator, &mut child];
            let object = self.alloc_rooted(heap, &mut roots, request)?;
            rt_set_slot(heap, object, process_object::PID, small(i64::from(pid.0)))?;
            rt_set_slot(heap, object, process_object::BAND, small(1))?;
            child.object = object;
        }
        Ok(child)
    }
}

// --- the reference wait primitives (C.4 `futureState`, `futureValue`) ---

/// `Future >> state`.
pub fn future_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) {
        return Ok(PrimResult::Fail);
    }
    ret(rt_slot(heap, future, future_object::STATE)?)
}

/// `Future >> value`, `join`, `result`: parks while pending (`WaitReason::Future`), answers
/// the result when completed, delivers cancellation when cancelled, and signals
/// `IndependentFailure` carrying the outcome when failed (§9.3 repeated observation).
pub fn future_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let future = call.receiver(process);
    if !is_future(interp, heap, future) {
        return Ok(PrimResult::Fail);
    }
    let symbols = interp.outcome_symbols;
    let state = rt_slot(heap, future, future_object::STATE)?;
    if state == symbols.completed {
        return ret(rt_slot(heap, future, future_object::OUTCOME)?);
    }
    if state == symbols.cancelled {
        process.stack.truncate(call.base - 1);
        return Ok(PrimResult::Control(interp.unwind(
            heap,
            process,
            Pending::Terminate(Termination::Cancelled),
        )));
    }
    if state == symbols.failed {
        let outcome = rt_slot(heap, future, future_object::OUTCOME)?;
        return signal_independent_failure(interp, heap, process, call, outcome);
    }
    // Pending: register as a waiter (a stale index means the child settled meanwhile; the
    // re-executed send then reads the handle).
    let packed = rt_int(heap, future, future_object::CHILD).ok();
    let idx = packed.and_then(ChildIdx::unpack);
    match idx {
        Some(idx) if is_scheduled(interp, process) => {
            if let Some(out) = interp.runtime_checkpoint(heap, process, call, "awaitOutcomeParked")
            {
                return out;
            }
            if interp.ledger.push_waiter(idx, Pid(process.pid)) {
                Ok(PrimResult::Park(WaitReason::Future(idx)))
            } else {
                // Settled between the state read and the registration: re-execute at once.
                future_value(interp, heap, process, call)
            }
        }
        _ => Ok(PrimResult::Fail),
    }
}

/// Signals `IndependentFailure` whose `failureDescription` is `description` (the slice-1
/// stand-in: the failing exception's class, or a SmallInteger minimal failure).
fn signal_independent_failure(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    description: Oop,
) -> Out {
    let class = interp.require_class(well_known_classes::INDEPENDENT_FAILURE)?;
    let message = if interp.is_class_object(heap, description) {
        let name = rt_slot(heap, description, mt_core::layout::class_object::NAME)
            .ok()
            .and_then(|n| text_arg(heap, n))
            .unwrap_or_default();
        format!("independent failure: {name}")
    } else if let Some(minimal) = description
        .small_integer_value()
        .and_then(MinimalFailure::unpack)
    {
        format!(
            "independent failure: {}",
            minimal.reason().map_or("minimal", Reason::symbol)
        )
    } else {
        "independent failure".to_owned()
    };
    process.stack.truncate(call.base - 1);
    let nil = interp.nil;
    process.push_native_fresh(
        NativeKind::AfterFault(FaultCompletion::PushValue),
        Marker::None,
        nil,
    );
    let mark = interp.scratch.len();
    interp.scratch.push(description);
    let exception = interp.new_exception(heap, process, class, &message)?;
    let description = interp.scratch[mark];
    interp.scratch.truncate(mark);
    if heap.len(exception) > independent_failure::PLACEHOLDER_FAILURE_DESCRIPTION {
        rt_set_slot(
            heap,
            exception,
            independent_failure::PLACEHOLDER_FAILURE_DESCRIPTION,
            description,
        )?;
    }
    process.stack.push(exception);
    let signal = crate::runtime::require(interp.selectors.signal, "signal")?;
    Ok(PrimResult::Control(
        interp.send(heap, process, signal, 0, None),
    ))
}

// --- the control handle (C.4 `taskObservation`, `taskCancel`) ---

fn task_principal_ok(heap: &Heap, task: Oop, process: &Process) -> bool {
    rt_int(heap, task, task_object::PRINCIPAL).is_ok_and(|p| p == i64::from(process.pid))
}

/// `Task >> observation` (principal only).
pub fn task_observation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let task = call.receiver(process);
    if !is_task(interp, heap, task) || !task_principal_ok(heap, task, process) {
        return Ok(PrimResult::Fail);
    }
    ret(rt_slot(heap, task, task_object::OBSERVATION)?)
}

/// `Task >> cancel` (principal only): records the request and wakes the target (B.4); a
/// terminal target is a no-op.
pub fn task_cancel(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let task = call.receiver(process);
    if !is_task(interp, heap, task) || !task_principal_ok(heap, task, process) {
        return Ok(PrimResult::Fail);
    }
    if let Some(idx) = rt_int(heap, task, task_object::CHILD)
        .ok()
        .and_then(ChildIdx::unpack)
        && let CancelOutcome::Requested(pid) = interp.ledger.request_cancel(idx)
    {
        interp.sched.wake(pid);
    }
    ret(task)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_in_violations_are_plain_data() {
        assert_ne!(StandInViolation::ProcessOwned, StandInViolation::OwnerBound);
        assert_eq!(text_arg(&Heap::with_defaults(), Oop::NULL), None);
    }
}
