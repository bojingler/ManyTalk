//! Checkpoints and schedule scripts, cancellation points, the scheduler and ledger diagnostics,
//! fault injection, independent creation (`childCreate`) and the control handle of M2
//! (`corpus/PRIMITIVES.md` "Concurrency and scheduling"; ADR-011 A.1, B, C.4, G).
//!
//! # Interfaces shared with the facilities (ADR-011 D, F)
//!
//! - Boundary validation is `mt_authority::boundary::validate` (D.2): `childCreate` validates
//!   the captures and the receiver through [`crate::capture::build_template`] with
//!   `Recipient::Child`, and settlement (`executor::Executor::settle`) validates a result with
//!   `Recipient::Repeated` — or publishes it into escrow with `Recipient::Transfer` for a child
//!   created with a `TransferReceiver` (C.3) — before it is published.
//! - The capture plan and the one-shot template of `childCreate` come from
//!   [`crate::capture`] (`resolve_plan`, then `build_template` with `reject_nlr == false`, so a
//!   lexical `^` in the body is admitted and meets `CannotReturn` when it runs, §6.8.8) — the
//!   engine safe callables use. The child's entry activation is `activate_safe_callable` on the
//!   template (D.1).
//! - The observation primitives (`futureState`, `futureValue`, `futureException`,
//!   `futureAwaitOutcome`), the cancellation capability and the endpoint primitives live in
//!   `mt-facilities` (they need the encoder's `reconstruct`, F.3); `taskObservation` and
//!   `taskCancel` stay here as the minimum that makes cancellation at a park testable.
//! - After-acceptance checkpoints (`#childAccepted`) are reached from the corpus façade, one
//!   send after the primitive, so a hold there can never re-execute the acceptance.
//!
//! # Trusted accesses inside a transaction's attempt (ADR-019 C.11)
//!
//! The checkpoint, schedule-script, fault-injection and diagnostics primitives are *diagnostic*
//! (H.2: they run inside an attempt and are not rolled back, §31): their trusted stores go only
//! into the Arrays they allocate, which lie in the attempt's chunks there, and their trusted reads
//! are of scheduler and ledger state, code metadata (`frame_context`), runtime-protected `Process`
//! objects and completed names (`process_name`), and arguments `authorize_reads` admitted.
//! `processCheckCancellation` and `taskObservation` are *transactional* and store nothing; the
//! latter reads its `Task`'s fields, fixed when the handle was made. `childCreate` and
//! `taskCancel` are *forbidden*, refused by the effect gate before they run (H.1), and the
//! `Process` objects `give_process_object` fills are made only by `childCreate`, `scopeFork` and
//! the drivers of structured operations, so those stores never run inside an attempt and keep the
//! checked `rt_set_slot`.

use std::collections::HashMap;
use std::sync::Arc;

use mt_authority::{AccessFault, Recipient};
use mt_bytecode::layout::{block, method};
use mt_core::layout::{
    future_object, process_object, task_object, transfer_receiver, well_known_classes,
};
use mt_core::{
    AllocationClass, ChildIdx, EndpointIdx, FaultOperation, InjectionPoint, Oop, Pid, PoolId, Tag,
};
use mt_heap::{Heap, Roots};
use mt_ledger::{
    ChildInit, CountingGovernor, MinimalFailure, Plan, Reason, ResultMode, Settled,
    flags as failure_flags,
};
use mt_process::{FaultCompletion, Marker, NativeKind, Pending, Process, Termination, WaitReason};
use mt_sched::{FrameContext, Reach, ScheduleScript};

use super::blocks::{activate_safe_callable_for, allocate_safe_callable};
use super::{PrimCall, PrimResult, authorize_reads, fault, int_arg, read_arguments};
use crate::answer_plans::{self, ChildEntry};
use crate::capture::{self, CaptureSite, PlanError, TemplateError};
use crate::executor::out_of_memory;
use crate::placeholders::global_names;
use crate::plans;
use crate::runtime::{rt_bytes, rt_int, rt_set_slot, rt_slot, small, symbol_is};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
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
    pub(crate) fn signal_from_primitive(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        name: &str,
        message: &str,
    ) -> Out {
        // An image without the class: the primitive fails into its method, whose operands are still there.
        if self.global_class(heap, name).is_none() {
            return Ok(PrimResult::Fail);
        }
        process.stack.truncate(call.base - 1);
        Ok(
            match self.signal_named(heap, process, name, message, FaultCompletion::PushValue) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        )
    }

    /// As [`signal_from_primitive`](Self::signal_from_primitive) for a well-known class.
    pub(crate) fn signal_well_known_from_primitive(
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
    /// `Some(result)` when the primitive must park or fail, `None` to continue. An unscripted
    /// yield decision of reference mode is honoured (the process yields after the primitive)
    /// only with `honour_yield`; a primitive about to park ignores it.
    pub fn runtime_checkpoint(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        name: &str,
        honour_yield: bool,
    ) -> Option<Result<PrimResult, VmError>> {
        let role = self.process_name(heap, process);
        let context = self.frame_context(heap, process);
        match self
            .sched
            .reach(Pid(process.pid), name, role.as_deref(), &context)
        {
            Reach::Proceed => None,
            Reach::Yield => {
                if honour_yield {
                    self.yield_requested = true;
                }
                None
            }
            Reach::Hold(id) if self.sched.slot(Pid(process.pid)).is_some() => {
                Some(Ok(PrimResult::Park(WaitReason::Checkpoint(id))))
            }
            Reach::Hold(_) => None,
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

/// The text of a Symbol or String argument, or `None`. It reads the bytes without the barrier:
/// the callers authorize their name arguments first (`authorize_reads`, §4.1, ADR-002).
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
    let argument = call.arg(process, 0);
    if let Some(refused) = authorize_reads(interp, heap, process, call, &[argument], 0) {
        return Ok(refused);
    }
    // Parallel mode without a script, nobody awaiting: the pass is recorded under the name as
    // the heap spells it, and neither the process's name nor its frame is worked out — only a
    // scripted or awaited checkpoint reads them (ADR-018 G.4: every invocation of a parallel
    // collection arrives at `#callbackStarted`).
    if argument.is_reference()
        && heap.format(argument) == mt_core::Format::Bytes
        && let Ok(name) = std::str::from_utf8(heap.bytes(argument))
        && interp.sched.pass_if_unscripted(name)
    {
        return ret(call.receiver(process));
    }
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
    let argument = call.arg(process, 0);
    if let Some(refused) = authorize_reads(interp, heap, process, call, &[argument], 0) {
        return Ok(refused);
    }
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

/// The elements of an Array of a schedule script, read through the barrier
/// ([`read_arguments`]): `Ok(None)` for anything but an Array (`nil` reads as empty), the fault
/// for an Array the process may not read.
fn script_elements(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Option<Vec<Oop>>, AccessFault> {
    if oop == interp.nil || oop.is_null() {
        return Ok(Some(Vec::new()));
    }
    if !interp.is_array(heap, oop) {
        return Ok(None);
    }
    read_arguments(interp, heap, process, oop, interp.logical_len(heap, oop)).map(Some)
}

/// `ScheduleScript >> primInstall: name checkpoints: anArray orders: anArray`: the
/// checkpoints are Arrays `{ name. contextOrNil. roleOrNil. occurrenceOrNil }` — the occurrence,
/// a positive SmallInteger, binds the role's n-th arrival (ADR-018 I; a missing fourth element
/// is `nil`) —, the orders 2-element Arrays `{ first. then }`; a malformed entry fails the
/// primitive, validation and installation errors signal `InvalidSchedule`. The
/// two Arrays and their entries are read through the barrier (`script_elements`), and every
/// name is authorized before its bytes are read (`authorize_reads`): storage the process may
/// not read signals `OwnershipError` and installs nothing (§4.1, ADR-002).
pub fn schedule_install(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The parts of the checkpoint entries and of the order entries, and every name among them.
    let mut entries: [Vec<Vec<Oop>>; 2] = Default::default();
    let mut names = vec![call.arg(process, 0)];
    for (list, position) in entries.iter_mut().zip([1, 2]) {
        let array = call.arg(process, position);
        let elements = match script_elements(interp, heap, process, array) {
            Ok(Some(elements)) => elements,
            Ok(None) => return Ok(PrimResult::Fail),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        };
        for entry in elements {
            let parts = match script_elements(interp, heap, process, entry) {
                Ok(Some(parts)) => parts,
                Ok(None) => return Ok(PrimResult::Fail),
                Err(f) => return Ok(fault(interp, heap, process, call, f)),
            };
            names.extend(parts.iter().copied());
            list.push(parts);
        }
    }
    if let Some(refused) = authorize_reads(interp, heap, process, call, &names, 0) {
        return Ok(refused);
    }
    let name = text_arg(heap, call.arg(process, 0)).unwrap_or_else(|| "script".to_owned());
    let [checkpoints, orders] = entries;
    let mut script = ScheduleScript::new();
    for parts in checkpoints {
        let Some(cp_name) = parts.first().and_then(|o| text_arg(heap, *o)) else {
            return Ok(PrimResult::Fail);
        };
        let context = parts.get(1).and_then(|o| text_arg(heap, *o));
        let role = parts.get(2).and_then(|o| text_arg(heap, *o));
        let occurrence = match parts.get(3) {
            None => None,
            Some(&o) if o == interp.nil => None,
            Some(&o) => match o
                .small_integer_value()
                .and_then(|n| u32::try_from(n).ok())
                .and_then(std::num::NonZeroU32::new)
            {
                Some(n) => Some(n),
                None => return Ok(PrimResult::Fail),
            },
        };
        script = script.checkpoint_full(cp_name, context, role, occurrence);
    }
    for parts in orders {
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

/// `ScheduleScript class >> installedSerial` (slice WS-MC2; ADR-035 E.3): the installed script's
/// serial number, a SmallInteger counting installs from 1, or `nil` without a script — which
/// script is installed, by identity, so that `TestRunner`'s hygiene uninstalls only one a test
/// installed and never one installed before it began.
pub fn schedule_installed(
    interp: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    match interp.sched.installed_serial() {
        Some(serial) => ret(small(i64::try_from(serial).unwrap_or(i64::MAX))),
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
/// `{ pid. name. band. state. waitKind. steps. pool. inTransaction. workers. workerParts }`, one
/// per process the scheduler knows (`pool` is `#default` or `#secondary`, the logical association
/// of §6.6, never a worker; `inTransaction` whether the process runs a transaction — inside an
/// attempt or at its retry point, as `RuntimeDiagnostics attempts` lists it, a closed-child
/// family's member included since WS-E7.1 —, ADR-019 N, appended by WS-T1.3 so that the earlier
/// indices keep their meaning). A `String` name is answered as a completed copy (ADR-020 N.1,
/// WS-E7.1): a name set inside an attempt or a member lives in its provisional chunks.
///
/// Since slice WS-E9.2 (ADR-022 L.5 as amended by the owner's decision D43) each record goes on
/// with the **workers** active for the process — the worker running it, the workers running its
/// speculative attempts' shells (under its pid, L1.1) and those running the members of its
/// structured operations, at any depth (a fork's parent is its scope's owner, an invocation's its
/// operation's: `Ledger::structured_ancestry`) — and `workerParts`, the read-only `{ running.
/// attempts. members }` those three make: counts from the words the workers publish
/// (`Scheduler::worker_runs`), never which worker runs what (§31). And under the parallel
/// executor a process another worker runs — out of its slot, its worker holding it — is listed
/// with its name and steps, where before the slice such a row showed neither: the snapshot is read
/// inside a world stop whenever another worker runs anything (a quiescence round,
/// `Interpreter::stop_world`: nothing moves, and every worker running a process publishes its
/// object and steps before it parks, `Scheduler::publish_parked`). The reference executor's one
/// running process is the caller. A process another worker holds while it waits to lead a round
/// of its own keeps its row without them, as before. So does one that waits in the operating system
/// (`Interpreter::in_host`), for as long as it waits, and one that no worker ran when the snapshot
/// looked for others, so that it did not stop them, and that a worker has taken up before its row is
/// read. The calling process's own row comes first.
///
/// Since slice WS-Y4 (ADR-037; the Processes view's local space) two more elements:
/// `localWords`, the process's local domain's chunk words as its last slow path published them,
/// and `localFreezes`, its freezes so far — both `nil` without `--low-latency`, 0 for a process
/// without a domain.
pub fn processes_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let parallel = !matches!(interp.sched.mode(), mt_sched::Mode::Reference { .. });
    let mark = interp.scratch.len();
    // Everything is read before anything is allocated — inside the stop when there is one: a GC
    // point only while waiting to lead it, before anything is read.
    let rows = if parallel && interp.sched.others_running(interp.worker) {
        let stop = interp.stop_world(heap, process);
        read_process_rows(interp, &stop, process, true)
    } else {
        read_process_rows(interp, heap, process, false)
    };
    let built = build_process_rows(interp, heap, process, &rows, mark);
    interp.scratch.truncate(mark);
    built
}

/// One record of [`processes_snapshot`] as read before anything is allocated: the scheduler's
/// row, completed for the caller and — inside a world stop — for the processes the other workers
/// run, with the counts of the workers active for it (slice WS-E9.2).
struct ProcessRow {
    info: mt_sched::ProcessInfo,
    in_transaction: bool,
    /// The bytes of a `String` name, to be copied (`None`: the name is rooted as it is).
    name_copy: Option<Vec<u8>>,
    running: u32,
    attempts: u32,
    members: u32,
    /// Its local domain's chunk words and freezes (ADR-037; slice WS-Y4), `None` without
    /// `--low-latency` or without a domain.
    local: Option<(u64, u64)>,
}

/// The records of [`processes_snapshot`], read from the scheduler, the processes in their slots,
/// the workers' published runs and the ledger's structured operations, allocating nothing from
/// the heap; each row's name (or the `nil` its copy replaces) is pushed onto the scratch holder in
/// row order. `stopped`: the world is stopped, so the objects the other workers published as they
/// parked are valid and name the processes they run (ADR-022 L.5 as amended by D43).
fn read_process_rows(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &Process,
    stopped: bool,
) -> Vec<ProcessRow> {
    let mut infos = interp.sched.snapshot();
    // The caller's own row first (slice WS-E9.2): a running process another worker runs has its
    // name now, so a lookup of the caller's row by its name and state (`ConnectionTask class >>
    // activeProcessPid`) finds the caller's before any namesake's.
    if let Some(own) = infos.iter().position(|info| info.pid.0 == process.pid) {
        infos[..=own].rotate_right(1);
    }
    let mut runs = interp.sched.worker_runs();
    // The caller runs on this worker, whatever its word says (a host stepping a process outside
    // the executor's loop publishes nothing).
    if let Some(own) = runs.get_mut(interp.worker.0 as usize) {
        own.pid = Some(Pid(process.pid));
        own.shell = false;
    }
    for info in infos.iter_mut() {
        if info.pid.0 == process.pid {
            // The calling process is out of its slot while it runs: its own row comes from itself.
            info.object = process.object;
            info.steps = process.steps;
        } else if stopped && info.object.is_null() {
            // Another worker holds it (slice WS-E9.2): what that worker published as it parked —
            // the process's own run first, else a shell's (its owner's object, without steps: the
            // owner helping its own attempt is parked meanwhile in its worker's interpreter).
            let published = |shell: bool| {
                runs.iter().find(|run| {
                    run.pid == Some(info.pid)
                        && run.parked_shell == shell
                        && run.object.is_reference()
                })
            };
            if let Some(run) = published(false) {
                info.object = run.object;
                info.steps = run.steps;
            } else if let Some(run) = published(true) {
                info.object = run.object;
            }
        }
    }
    // The workers active for each process: its own run, its attempts' shells, and every run of a
    // member of its structured operations, at any depth.
    let mut counts: HashMap<u64, (u32, u32, u32)> = HashMap::new();
    for run in &runs {
        let Some(pid) = run.pid else {
            continue;
        };
        let own = counts.entry(pid.0).or_default();
        if run.shell {
            own.1 += 1;
        } else {
            own.0 += 1;
        }
        for ancestor in interp.ledger.structured_ancestry(pid).into_iter().skip(1) {
            counts.entry(ancestor.0).or_default().2 += 1;
        }
    }
    let nil = interp.nil;
    let mut rows = Vec::with_capacity(infos.len());
    for info in infos {
        // ADR-019 N (WS-T1.3): whether the process runs a transaction — inside an attempt or at
        // its retry point —, read from the process in its slot; one another worker runs right now
        // is out of its slot and reads as `false`.
        let in_transaction = if info.pid.0 == process.pid {
            crate::transactions::in_transaction(process)
        } else {
            interp
                .sched
                .with_process(info.pid, |p| crate::transactions::in_transaction(p))
                .unwrap_or(false)
        };
        let name = if info.object.is_reference() {
            rt_slot(heap, info.object, process_object::NAME).unwrap_or(nil)
        } else {
            nil
        };
        // A String copied, so that no row reaches into an attempt's or a family member's chunks
        // (ADR-020 N.1, slice WS-E7.1: `transactions::diagnostic_name_copy`) — nor into what
        // another worker writes once the stop is over.
        let name_copy = crate::transactions::diagnostic_name_copy(interp, heap, name);
        interp
            .scratch
            .push(if name_copy.is_some() { nil } else { name });
        let (running, attempts, members) = counts.get(&info.pid.0).copied().unwrap_or_default();
        let local = if heap.low_latency() {
            Some(heap.local_process_counts(info.pid.0).unwrap_or((0, 0)))
        } else {
            None
        };
        rows.push(ProcessRow {
            info,
            in_transaction,
            name_copy,
            running,
            attempts,
            members,
            local,
        });
    }
    rows
}

/// The Arrays of [`processes_snapshot`] over `rows`, whose names lie in the scratch holder from
/// `mark` on (a `String` name's copy allocated here first). The caller truncates the holder.
fn build_process_rows(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    rows: &[ProcessRow],
    mark: usize,
) -> Out {
    for (i, row) in rows.iter().enumerate() {
        if let Some(bytes) = &row.name_copy {
            let copy = interp.new_byte_value(
                heap,
                process,
                mt_core::layout::well_known_classes::STRING,
                bytes,
            )?;
            interp.scratch[mark + i] = copy;
        }
    }
    let outer = interp.new_array(heap, process, rows.len())?;
    interp.scratch.push(outer);
    let outer_slot = mark + rows.len();
    for (i, row) in rows.iter().enumerate() {
        let info = &row.info;
        let parts = interp.new_array(heap, process, 3)?;
        rt_set_slot(heap, parts, 0, small(i64::from(row.running)))?;
        rt_set_slot(heap, parts, 1, small(i64::from(row.attempts)))?;
        rt_set_slot(heap, parts, 2, small(i64::from(row.members)))?;
        heap.set_tag(parts, Tag::VALUE);
        interp.scratch.push(parts);
        let record = interp.new_array(heap, process, 12)?;
        interp.scratch.push(record);
        let state = interp.intern(heap, process, info.state.name().as_bytes())?;
        let record = interp.scratch[outer_slot + 2];
        rt_set_slot(heap, record, 3, state)?;
        let pool_name: &[u8] = if info.pool == PoolId::SECONDARY {
            b"secondary"
        } else {
            b"default"
        };
        let pool = interp.intern(heap, process, pool_name)?;
        let record = interp.scratch[outer_slot + 2];
        rt_set_slot(heap, record, 6, pool)?;
        let wait = match info.wait_kind {
            Some(kind) => interp.intern(heap, process, kind.as_bytes())?,
            // Read afresh: the interning above is a GC point and `nil` moves with the heap.
            None => interp.nil,
        };
        let record = interp.scratch.pop().expect("pushed above");
        let parts = interp.scratch.pop().expect("pushed above");
        rt_set_slot(heap, record, 0, small(info.pid.as_small()))?;
        rt_set_slot(heap, record, 1, interp.scratch[mark + i])?;
        rt_set_slot(heap, record, 2, small(i64::from(info.band)))?;
        rt_set_slot(heap, record, 4, wait)?;
        rt_set_slot(heap, record, 5, small(info.steps as i64))?;
        rt_set_slot(heap, record, 7, interp.boolean(row.in_transaction))?;
        let workers = row.running + row.attempts + row.members;
        rt_set_slot(heap, record, 8, small(i64::from(workers)))?;
        rt_set_slot(heap, record, 9, parts)?;
        // ADR-037 (slice WS-Y4): the local domain's chunk words and freezes, `nil` without the
        // switch.
        let (local_words, local_freezes) = match row.local {
            Some((words, freezes)) => (
                small(i64::try_from(words).unwrap_or(i64::MAX)),
                small(i64::try_from(freezes).unwrap_or(i64::MAX)),
            ),
            None => (interp.nil, interp.nil),
        };
        rt_set_slot(heap, record, 10, local_words)?;
        rt_set_slot(heap, record, 11, local_freezes)?;
        heap.set_tag(record, Tag::VALUE);
        let outer = interp.scratch[outer_slot];
        rt_set_slot(heap, outer, i, record)?;
    }
    let outer = interp.scratch[outer_slot];
    heap.set_tag(outer, Tag::VALUE);
    ret(outer)
}

/// `RuntimeDiagnostics class >> workers` (ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2): the
/// scheduler's workers, counts only — the read-only record `{ executor. total. busy. attempts.
/// spinning. sleeping. pools }`: the executor (`#reference` or `#parallel`), its worker threads,
/// those running a process or a speculative attempt now, those of them running a speculative
/// attempt's shell, the idle ones polling for work and those asleep, then one read-only `{ pool.
/// workers. busy. attempts. spinning. sleeping }` per pool the scheduler has (`#default`, and
/// `#secondary` with `--secondary-pool N`; the reference executor's one worker is the default
/// pool's and serves the secondary one, which has none of its own). §31 lets diagnostics expose
/// physical workers; this one answers them by number, never which worker runs what (ADR-006 hook
/// 10), from the words the workers publish (`Scheduler::worker_counts`): a relaxed snapshot.
pub fn workers_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let mut pools = interp.sched.worker_counts();
    // The caller runs on this worker, whatever its word says (a host stepping a process outside
    // the executor's loop publishes nothing), as `processes_snapshot` counts it.
    let published = interp
        .sched
        .worker_runs()
        .get(interp.worker.0 as usize)
        .is_some_and(|run| run.pid.is_some());
    if !published {
        let own = interp.sched.pool_of_worker(interp.worker);
        if let Some(pool) = pools
            .iter_mut()
            .find(|pool| pool.pool == own && pool.workers > 0)
        {
            pool.busy += 1;
        }
    }
    let parallel = !matches!(interp.sched.mode(), mt_sched::Mode::Reference { .. });
    let mark = interp.scratch.len();
    let executor = interp.intern(
        heap,
        process,
        if parallel { b"parallel" } else { b"reference" },
    )?;
    interp.scratch.push(executor);
    for pool in &pools {
        let name: &[u8] = if pool.pool == PoolId::SECONDARY {
            b"secondary"
        } else {
            b"default"
        };
        let symbol = match interp.intern(heap, process, name) {
            Ok(symbol) => symbol,
            Err(error) => {
                interp.scratch.truncate(mark);
                return Err(error);
            }
        };
        interp.scratch.push(symbol);
    }
    let built = build_workers_record(interp, heap, process, &pools, mark);
    interp.scratch.truncate(mark);
    built
}

/// The record of [`workers_snapshot`]; the executor's Symbol and each pool's lie in the scratch
/// holder from `mark` on.
fn build_workers_record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pools: &[mt_sched::PoolWorkers],
    mark: usize,
) -> Out {
    let outer = interp.new_array(heap, process, pools.len())?;
    interp.scratch.push(outer);
    let outer_slot = mark + 1 + pools.len();
    for (i, pool) in pools.iter().enumerate() {
        let row = interp.new_array(heap, process, 6)?;
        rt_set_slot(heap, row, 0, interp.scratch[mark + 1 + i])?;
        let counts = [
            pool.workers,
            pool.busy,
            pool.attempts,
            pool.spinning,
            pool.sleeping,
        ];
        for (k, count) in counts.iter().enumerate() {
            rt_set_slot(heap, row, k + 1, small(i64::from(*count)))?;
        }
        heap.set_tag(row, Tag::VALUE);
        let outer = interp.scratch[outer_slot];
        rt_set_slot(heap, outer, i, row)?;
    }
    let outer = interp.scratch[outer_slot];
    heap.set_tag(outer, Tag::VALUE);
    let record = interp.new_array(heap, process, 7)?;
    let sum = |f: fn(&mt_sched::PoolWorkers) -> u32| pools.iter().map(f).sum::<u32>();
    rt_set_slot(heap, record, 0, interp.scratch[mark])?;
    rt_set_slot(heap, record, 1, small(i64::from(sum(|p| p.workers))))?;
    rt_set_slot(heap, record, 2, small(i64::from(sum(|p| p.busy))))?;
    rt_set_slot(heap, record, 3, small(i64::from(sum(|p| p.attempts))))?;
    rt_set_slot(heap, record, 4, small(i64::from(sum(|p| p.spinning))))?;
    rt_set_slot(heap, record, 5, small(i64::from(sum(|p| p.sleeping))))?;
    rt_set_slot(heap, record, 6, interp.scratch[outer_slot])?;
    heap.set_tag(record, Tag::VALUE);
    ret(record)
}

/// `RuntimeDiagnostics class >> ledgerCounts`: a read-only Array of seventeen SmallIntegers
/// `{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints.
/// readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages. leases.
/// leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints. offerChannels. offers }`
/// (ADR-018 J: elements 11 to 15 appended in M4, so earlier indices keep their meaning; `scopes`
/// counts the live scope records — task scopes, collections and reductions —,
/// `temporaryFootprints` the live temporary footprints of every allocation lease, WS-A8; ADR-041
/// I.1: the last two, the offer channels and the offers that lie in the ledger).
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
        counts.leases,
        counts.leases_capacity,
        counts.scopes,
        interp.ledger.capacities().aggregates,
        // The live temporary footprints (ADR-018 C.7, J; WS-A8).
        interp.authority.read().temporary_footprint_count() as u32,
        counts.offer_channels,
        counts.offers,
    ];
    let array = interp.new_array(heap, process, values.len())?;
    for (i, v) in values.iter().enumerate() {
        rt_set_slot(heap, array, i, small(i64::from(*v)))?;
    }
    heap.set_tag(array, Tag::VALUE);
    ret(array)
}

/// `RuntimeDiagnostics class >> collectGarbage`: a stop-the-world collection led by the calling
/// worker (§29; ADR-011 A.2), answering the number of collections so far. Under the parallel
/// executor every other worker parks at a safepoint and the leader copies their processes' objects
/// — the hand-over H2 of ADR-015, which `Kernel-Tests.HandOverTest` checks word by word. A GC
/// point: the primitive holds no oop across it.
pub fn collect_garbage(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    interp.retire_before_collection();
    {
        let mut roots: [&mut dyn Roots; 2] = [process, interp];
        heap.collect(&mut roots);
    }
    ret(small(heap.collections() as i64))
}

/// `RuntimeDiagnostics class >> collectLocalGarbage` (ADR-037 D, E.3; the administrator's decision
/// D193 (3); slice WS-Y3): a local collection of the sender's allocation domain alone — its own
/// process waits, no other — under `--low-latency`, where the process runs the on twin with its
/// domain attached (the class-side selector beside `collectGarbage`, D6); nothing otherwise.
/// Answers the local collections the heap ran so far. Safe in ADR-037 B.2's audit: it stores
/// nothing and keeps nothing, so that no freeze comes before it.
pub fn collect_local_garbage(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    if heap.low_latency() && heap.local_attached() == Some(process.pid) {
        interp.local_collect(heap, process, None);
    }
    ret(small(
        i64::try_from(heap.local_counters().collections).unwrap_or(i64::MAX),
    ))
}

/// `RuntimeDiagnostics class >> collectGarbageCompacting` (ADR-034 B.4; slice WS-RC2): a full
/// collection led by the calling worker that compacts the heap in place whatever the setting of
/// `--gc-compact`, but under `never`, where it copies, so that code calling it runs on every build
/// (`mt_heap::Heap::collect_compacting`): in its pause the idle semispace's pages are given back
/// before the side tables are touched, and after it the active one's above the threshold and the
/// side tables'; no touch ahead is planned until the next collection, so that an application
/// about to go idle returns memory. Answers the number of collections so far and never fails. A
/// GC point, as `collectGarbage`: the primitive holds no oop across it. Inside an open attempt a
/// diagnostic, never rolled back; the attempt's labelled objects slide within their chunks (A.7).
pub fn collect_garbage_compacting(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    interp.retire_before_collection();
    {
        let mut roots: [&mut dyn Roots; 2] = [process, interp];
        heap.collect_compacting(&mut roots);
    }
    ret(small(heap.collections() as i64))
}

/// `RuntimeDiagnostics class >> collectCodeGarbage` (ADR-033 G.7, H.9; the administrator's
/// decision D136; slice WS-FC3): a requested collection led by the calling worker that first
/// **re-forms the frozen code region** where the session's load formed one
/// (`mt_heap::Heap::collect_code_garbage`): in one stop the region's dead objects — methods
/// replaced since the load or the last re-form, and what only they reached — reclaimed by a slide
/// over the region, and the surviving new code — the installed methods compiled since, their
/// blocks, inner objects, read-only literals and the Symbols and completed values they name —
/// folded in above it, then the semispace copied. Without a region, or where the copy would not
/// fit a ceiling even with the region's garbage counted, a requested collection. Answers the
/// number of collections so far and never fails; `RuntimeDiagnostics frozenCode` reads the
/// re-forms' record. A GC point, as `collectGarbage`: the primitive holds no oop across it. Inside
/// an open attempt a diagnostic, never rolled back (its objects are never folded, H.9).
pub fn collect_code_garbage(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    {
        let mut roots: [&mut dyn Roots; 2] = [process, interp];
        heap.collect_code_garbage(&mut roots);
    }
    ret(small(heap.collections() as i64))
}

// --- fault injection (G) ---

/// `RuntimeFaultInjection class >> clearScope` (slice WS-MC2; ADR-035 E.3): removes the governor
/// `faultInject` installed and the interpreter's record of it — what `manytalk test` does between
/// tests ([`Interpreter::clear_fault_scope`]) —, so that a test whose spawned process left a
/// `failAt:...during:` block open does not refuse the next test's injection; answers whether a
/// governor was installed (`false` without the `fault-injection` feature). `TestRunner`'s hygiene
/// sends it after each test of a run in the image.
pub fn fault_clear(interp: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    let installed = mt_ledger::has_governor();
    interp.clear_fault_scope();
    ret(interp.boolean(installed))
}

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
    let names = [
        call.arg(process, 0),
        call.arg(process, 1),
        call.arg(process, 2),
    ];
    if let Some(refused) = authorize_reads(interp, heap, process, call, &names, 0) {
        return Ok(refused);
    }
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
    // A scope whose process terminated with the block still open (an unhandled exception, a
    // cancellation) had its governor removed by the frame's drop hook; only the interpreter's
    // record is stale, and it must not refuse the next installation.
    if interp.fault_scope().is_some() && !mt_ledger::has_governor() {
        interp.set_fault_scope(None);
    }
    if interp.fault_scope().is_some() {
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
    interp.set_fault_scope(Some(governor));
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

/// Whether `oop` is a `Task` the runtime made (runtime-protected since slice WS-K34: a
/// `Task basicNew` naming the caller as principal cancelled any child, `taskCancel`).
fn is_task(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::TASK)
        && heap.tag(oop) == Tag::RUNTIME
}

/// `BlockClosure >> privateSpawnUnder: aCapturePlan transferTo: receiverOrNil on: poolOrNil
/// controlled: aBoolean` (ADR-011 C.4, ADR-013; the slice-1 skeleton, see the module
/// documentation).
pub fn child_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let nil = interp.nil;
    let closure = call.receiver(process);
    // Slice WS-K34: a closure over the runtime's code and context (`is_runtime_closure`).
    if !interp.is_instance_of_well_known(heap, closure, well_known_classes::BLOCK_CLOSURE)
        || !interp.is_runtime_closure(heap, closure)
    {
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
    // The child activates the block with no argument. Asked before anything is read or admitted
    // (§6.1, §4.11.4), as `scopeFork` and `collectionRun` ask theirs.
    if interp.block_arity(heap, closure) != Some(0) {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "a future or a task takes a block of no argument",
        );
    }
    if let Err(out) = plans::own_plan(interp, heap, process, call, 0) {
        return out;
    }
    // Read afresh: the plan's copy may have been a GC point.
    let closure = call.receiver(process);
    let (transfer, pool, controlled) = (
        call.arg(process, 1),
        call.arg(process, 2),
        call.arg(process, 3),
    );
    // Transfer-result mode (§4.18.1; ADR-011 C.4, C.6): the receiver names the endpoint this
    // child's result is published to. Only the recipient binds a producer, and only one.
    let endpoint = if transfer == nil {
        None
    } else {
        // Slice WS-K34: the runtime's own receiver (runtime-protected), never a look-alike naming
        // the caller's pid as its recipient and another's endpoint.
        if !interp.is_instance_of_well_known(heap, transfer, well_known_classes::TRANSFER_RECEIVER)
            || heap.len(transfer) < transfer_receiver::SLOT_COUNT
            || heap.tag(transfer) != Tag::RUNTIME
        {
            return Ok(PrimResult::Fail);
        }
        let mine =
            rt_int(heap, transfer, transfer_receiver::RECIPIENT)? == Pid(process.pid).as_small();
        // §19.12.12: the supervising execution and the receiving domain are one process. What a turn
        // receives is its actor's.
        if (!mine || process.authority.actor.is_some())
            && plans::supervises(interp, heap, call.arg(process, 0))
        {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_ARGUMENT,
                "a producer with an offer channel takes a transfer receiver of the process that \
                 creates it, and none of an actor",
            );
        }
        if !mine {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::OWNERSHIP_ERROR,
                "only the recipient of a transfer receiver may bind a producer to it",
            );
        }
        let idx = rt_int(heap, transfer, transfer_receiver::ENDPOINT)
            .ok()
            .and_then(EndpointIdx::unpack);
        let bindable = idx.is_some_and(|idx| {
            interp
                .ledger
                .with_endpoint(idx, |r| {
                    r.state() == mt_ledger::EndpointState::Pending && r.producer.is_none()
                })
                .unwrap_or(false)
        });
        if !bindable {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::TRANSFER_STATE_ERROR,
                "the transfer receiver is already bound to a producer or no longer pending",
            );
        }
        idx
    };
    // The pool (§6.6, §6.2: the creator's association unless the creation names one; ADR-011
    // H.1: `#default`, or `#secondary` when the VM flag configures that pool). A pool without
    // workers would never serve the child, so naming one is rejected before any effect (§27.4).
    let pool = if pool == nil {
        interp.pool_of(process)
    } else if symbol_is(heap, pool, b"default") {
        PoolId::DEFAULT
    } else if symbol_is(heap, pool, b"secondary") {
        if !interp.sched.has_pool(PoolId::SECONDARY) {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_ARGUMENT,
                "no secondary pool is configured (manytalk --secondary-pool N)",
            );
        }
        PoolId::SECONDARY
    } else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "a pool designator is #default or #secondary",
        );
    };
    // The base priority the child inherits (§6.2, §6.6): the creator's, not a boost.
    let priority = interp.base_priority(process);
    let controlled = controlled == interp.true_object;
    // 1. The capture plan (D.1) and the boundary-validated one-shot template (D.2) through the
    //    engine safe callables use, with `Recipient::Child` and a lexical `^` admitted. Nothing
    //    is allocated before every validation has passed, so a rejection leaves no handle.
    // The pid space spent (48 bits, ADR-018 A.1) is a resource failure before any effect.
    let Some(child_pid) = interp.sched.next_pid().map(Pid) else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the pid space is exhausted",
        );
    };
    let plan = call.arg(process, 0);
    let plan =
        match capture::resolve_plan(interp, heap, process, closure, plan, CaptureSite::Spawn)? {
            Ok(plan) => plan,
            Err(PlanError::Borrowing | PlanError::Allocating) => {
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    well_known_classes::INVALID_CAPTURE,
                    "borrowing and allocating capture plans arrive with structured execution",
                );
            }
            Err(error) => {
                let text = capture::plan_failure_text(heap, CaptureSite::Spawn, error);
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    error.signals(),
                    &text,
                );
            }
        };
    let supervised = plan.supervised;
    let built = match capture::build_template(
        interp,
        heap,
        process,
        closure,
        &plan,
        Recipient::Child(child_pid),
        false,
    )? {
        Ok(built) => built,
        Err(TemplateError::Boundary(violation, captured)) => {
            let text = capture::boundary_failure_text(
                interp,
                heap,
                CaptureSite::Spawn,
                violation,
                captured,
            );
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::BOUNDARY_VIOLATION,
                &text,
            );
        }
        Err(TemplateError::NonLocalReturn) => {
            return Err(VmError::Layout(
                "build_template rejected a non-local return unasked",
            ));
        }
    };
    // 2. The one-shot environment: the same object as a safe callable (D.1), activated once, so
    // it builds its environment then and shares none (slice WS-K91).
    let callable = allocate_safe_callable(interp, heap, process, call, built, false)?;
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
    // The child's tag credit (ADR-018 D.2, G.3): the tag of the home region it creates should
    // it ever allocate, secured before acceptance like its record.
    if interp.authority.reserve_tag_credits(1).is_err() {
        drop(reservation);
        interp.scratch.truncate(mark);
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            // ADR-018 G.3.
            "too many regions and loans at once: let some end first",
        );
    }
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::ChildCreate,
        )
        .is_err()
    {
        drop(reservation);
        interp.authority.return_tag_credits(1);
        interp.scratch.truncate(mark);
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the handle could not be allocated",
        );
    }
    let handles = (|| -> Result<(), VmError> {
        interp.ensure_outcome_symbols(heap, process)?;
        let handle = {
            let mut roots: [&mut dyn Roots; 1] = [process];
            interp.new_future_handle(heap, &mut roots, controlled)?
        };
        interp.scratch.push(handle);
        let principal = Pid(process.pid);
        // The offers of a transfer-result producer are delivered on its receiver alone (§19.12.12).
        if supervised && endpoint.is_none() {
            rt_set_slot(
                heap,
                handle,
                future_object::SUPERVISOR,
                small(principal.as_small()),
            )?;
        }
        if controlled {
            let mut roots: [&mut dyn Roots; 1] = [process];
            let task = interp.new_task_handle(heap, &mut roots, handle, principal, priority)?;
            interp.scratch.push(task);
        }
        Ok(())
    })();
    if let Err(e) = handles {
        interp.authority.return_tag_credits(1);
        return Err(e);
    }
    // 4. Acceptance: the record exists from here; the handles point at it.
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
            pool,
            base_priority: priority,
            control_principal: Pid(process.pid),
            origin: Pid(process.origin),
            result_mode: endpoint.map_or(ResultMode::Repeated, ResultMode::Transfer),
            parent: process.child,
            actor: None,
        },
    );
    drop(reservation);
    let channel = supervised.then(|| {
        let channel = ledger.open_channel(Pid(process.pid));
        ledger.supervise_child(idx, channel);
        channel
    });
    if let Some(ep) = endpoint {
        // Checked bindable above; nothing ran in between (one acceptance, ADR-011 C.6).
        let bound = ledger.bind_producer(ep, idx, channel);
        debug_assert!(bound, "the endpoint was pending and unbound a moment ago");
        if channel.is_some() {
            let supervisor = small(Pid(process.pid).as_small());
            let receiver = call.arg(process, 1);
            rt_set_slot(heap, receiver, transfer_receiver::SUPERVISOR, supervisor)?;
        }
    }
    interp.bind_handle_child(heap, handle, idx)?;
    if controlled {
        let task = interp.scratch[mark + 2];
        interp.bind_handle_child(heap, task, idx)?;
    }
    // 5. Materialisation (X-27.6.10-02: a denied application allocation settles the accepted
    //    record with a minimal failure; the child never runs). So does any other reason for which it
    //    cannot start (§27.6.7).
    let denied =
        |reason| MinimalFailure::new(reason, child_pid.0).with_flag(failure_flags::DETAIL_OMITTED);
    let not_started = if ledger
        .check(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            FaultOperation::ChildCreate,
        )
        .is_err()
    {
        // It never ran, so it never allocated: its credit goes back (D.3).
        interp.authority.return_tag_credits(1);
        Some(denied(Reason::ApplicationExhaustion))
    } else {
        let started = begin_child(
            interp, heap, process, call, child_pid, requested, idx, endpoint, priority, pool, mark,
        );
        started.err().map(|error| match error {
            // D199: the creator observes that the heap was full as `ResourceExhausted`.
            VmError::Allocation(error) if error.is_for_want_of_room() => out_of_memory(child_pid.0),
            error => denied(interp.reason_not_to_start("a future or a task", &error)),
        })
    };
    if let Some(minimal) = not_started {
        let failed = Settled::Failed(Oop::NULL, minimal);
        let sched = Arc::clone(&interp.sched);
        // A transfer-mode child takes its endpoint step before its record settles, as the
        // executor's settlement does (§4.20.3–4.20.4; ADR-028 O.4 item 4, slice WS-K12): its
        // still-pending endpoint turns `Failed` with the minimal failure, so the claimer answers
        // the failure at once instead of waiting until it terminates; the record goes with it.
        if let Some(ep) = endpoint
            && let Some(mut waiters) = interp.take_endpoint_step(heap, ep, &failed, child_pid)
        {
            sched.wake_all(&mut waiters);
        }
        let interp_ref: &Interpreter = interp;
        ledger.settle_child(
            idx,
            failed,
            |handle, outcome, origin| interp_ref.publish_outcome(heap, handle, outcome, origin),
            |waiters| sched.wake_all(waiters),
        );
    }
    let answer = interp.scratch[if controlled { mark + 2 } else { mark + 1 }];
    interp.scratch.truncate(mark);
    ret(answer)
}

/// Materialises the accepted child `idx` of [`child_create`] and makes it runnable: its callable lies at
/// `interp.scratch[callable]`, its plan is argument 0 of `call`. The tag credit of a child that cannot
/// start goes back; the caller settles its record.
#[allow(clippy::too_many_arguments)]
fn begin_child(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    pid: Pid,
    requested: Arc<std::sync::atomic::AtomicBool>,
    idx: mt_core::ChildIdx,
    endpoint: Option<EndpointIdx>,
    priority: u8,
    pool: PoolId,
    callable: usize,
) -> Result<(), VmError> {
    let mut child = match interp.new_child_process(heap, process, pid, requested, priority) {
        Ok(child) => child,
        Err(error) => {
            interp.authority.return_tag_credits(1);
            return Err(error);
        }
    };
    child.child = Some(idx);
    child.transfer_endpoint = endpoint;
    child.priority = priority;
    interp.credit_materialised(&mut child);
    // ADR-018 E.9 (closing M2's gap): the child starts from a snapshot of the creator's
    // inheritable dynamic bindings — those whose value may cross to it (§6.2); the others are
    // left out, so their defaults show.
    interp.inherit_creator_bindings(heap, &mut child, process);
    child.stack.push(interp.scratch[callable]);
    let answering = answer_plans::answering(interp, heap, call.arg(process, 0));
    let started = if answering != interp.nil {
        // §19.12.6: the child begins in the activation that carries the answer plan.
        child.stack.push(answering);
        interp.activate_governed(heap, &mut child, 1, ChildEntry::Body)
    } else {
        // The creator (the running process) stays rooted while the child's environment is built.
        activate_safe_callable_for(interp, heap, &mut child, 0, Some(process))
    };
    if let Err(error) = started {
        if child.tag_credit {
            interp.authority.return_tag_credits(1);
        }
        return Err(error);
    }
    // ADR-037 G (slice WS-Y3b): what the child starts with escapes, the row a creation.
    Interpreter::local_escape_process(heap, &mut child);
    interp.sched.spawn(Box::new(child), priority, pool);
    Ok(())
}

impl Interpreter {
    /// Adopts the inheritable dynamic bindings of `creator` for `child` (ADR-018 E.9, §6.2): a
    /// binding whose value passes the child's boundary rule (`Recipient::Child`) is copied — a
    /// snapshot, not a link —, another is left out, so its default shows. Allocates nothing.
    pub fn inherit_creator_bindings(&self, heap: &Heap, child: &mut Process, creator: &Process) {
        let pid = Pid(child.pid);
        for &(key, value) in &creator.dyn_bindings {
            if mt_authority::boundary::validate(
                heap,
                &self.authority,
                value,
                Recipient::Child(pid),
                mt_authority::boundary::Mode::RepeatedSharing,
            )
            .verdict
            .is_ok()
            {
                child.bind(key, value);
            }
        }
    }

    /// A child process for `childCreate`: `pid` was taken from the scheduler, `requested` is the
    /// record's cancellation word; the `Process` object is allocated with the creator rooted.
    ///
    /// Cheaper children (ADR-018 G.2–G.3): the `Process` object is runtime-protected (Companion
    /// §2.1), so the child needs no region to exist, and its own region is created at its first
    /// allocation in its default domain (`Interpreter::home_tag`), from the tag credit the
    /// caller marks it as holding (`Process::tag_credit`). A child that only computes never takes the
    /// authority tables' write lock.
    pub fn new_child_process(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        pid: Pid,
        requested: Arc<std::sync::atomic::AtomicBool>,
        priority: u8,
    ) -> Result<Process, VmError> {
        let ctx = mt_authority::AuthorityContext::unbound(pid.0);
        let mut child = Process::new(pid.0, Oop::NULL, ctx);
        child.cancel = mt_process::Cancellation::with_handle(requested);
        child.origin = creator.origin;
        self.give_process_object(heap, creator, &mut child, pid, priority)?;
        Ok(child)
    }

    /// [`new_child_process`](Self::new_child_process) for a collection's or reduction's
    /// invocation (ADR-018 F.3, G.4): the native process is one the worker kept from a settled
    /// invocation, re-armed, when it has one (`Interpreter::invocation_process`); the caller
    /// sets the operation's cancellation word. The heap refusing the `Process` object keeps the
    /// native process for the next invocation.
    pub(crate) fn new_invocation_process(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        pid: Pid,
        priority: u8,
    ) -> Result<Box<Process>, VmError> {
        let ctx = mt_authority::AuthorityContext::unbound(pid.0);
        let mut child = self.invocation_process(pid.0, ctx);
        if let Err(error) = self.give_process_object(heap, creator, &mut child, pid, priority) {
            self.recycle_process(child);
            return Err(error);
        }
        Ok(child)
    }

    /// Allocates `child`'s runtime-protected `Process` object (G.2) with its pid and band,
    /// `creator` and `child` rooted; nothing without the well-known class (a hand-built image).
    fn give_process_object(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        child: &mut Process,
        pid: Pid,
        priority: u8,
    ) -> Result<(), VmError> {
        if let Some(class) = self.well_known_class(well_known_classes::PROCESS) {
            let request = mt_heap::AllocRequest::pointers(class, process_object::SLOT_COUNT)
                .with_tag(Tag::RUNTIME);
            let mut roots: [&mut dyn Roots; 2] = [creator, child];
            let object = self.alloc_rooted(heap, &mut roots, request)?;
            rt_set_slot(heap, object, process_object::PID, small(pid.as_small()))?;
            rt_set_slot(
                heap,
                object,
                process_object::BAND,
                small(i64::from(priority)),
            )?;
            child.object = object;
        }
        Ok(())
    }

    /// The base priority of `process` (§6.6): the band the scheduler holds for it — which
    /// `Task >> priority:` may have changed since the process last ran — or, for a process
    /// outside the scheduler, its own.
    pub fn base_priority(&self, process: &Process) -> u8 {
        self.sched
            .band_of(Pid(process.pid))
            .unwrap_or(process.priority)
    }

    /// The pool `process` is associated with (§6.6): its scheduler slot's, or the default pool
    /// for a process outside the scheduler.
    pub fn pool_of(&self, process: &Process) -> PoolId {
        self.sched
            .slot(Pid(process.pid))
            .map_or(PoolId::DEFAULT, |slot| slot.pool())
    }
}

// --- the control handle (C.4 `taskObservation`, `taskCancel`) ---

fn task_principal_ok(heap: &Heap, task: Oop, process: &Process) -> bool {
    rt_int(heap, task, task_object::PRINCIPAL).is_ok_and(|p| p == Pid(process.pid).as_small())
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
/// terminal target is a no-op. The `Task` of a request to an actor withdraws the message while
/// its turn has not started (§15.6; ADR-017 D.2, `Interpreter::cancel_record`).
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
    {
        interp.cancel_record(heap, process, idx)?;
    }
    ret(call.receiver(process))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_arg_of_a_null_oop_is_none() {
        assert_eq!(text_arg(&Heap::with_defaults(), Oop::NULL), None);
    }
}
