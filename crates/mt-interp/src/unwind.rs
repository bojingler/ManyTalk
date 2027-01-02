//! Unwinding and exceptions: the pending control transfers of ADR-003 run `ensure:` cleanups one
//! at a time through `UnwindContinue` frames; the native continuation frames of the exception
//! primitives (`corpus/PRIMITIVES.md` "Exceptions and unwinding") are stepped here; runtime
//! faults become Smalltalk exceptions signalled from the middle of a bytecode.
//!
//! **The cleanups of an exit** (§8.3, §8.5, §18.4; ADR-003's amendment of slice NF1): when an
//! accepted cancellation unwinds a process, or a failure a transaction's scope, the handlers that
//! are left — all of the process's, or the scope's — end as the unwinding begins, although their
//! frames are still on the stack. A cleanup runs with those it establishes itself: handler search
//! asks none below its frame (`Marker::CancellationCleanup`, `Marker::AbortCleanup`), and no
//! completion finds one of theirs active, both by one walk (`Process::live_frames_below`). An error that leaves such a
//! cleanup replaces what was leaving, not the exit: the remaining cleanups run. A non-local return
//! out of it is not performed: the cleanup ends there and the exit goes on
//! (`Interpreter::end_cleanup`). What a structured operation or a transaction's boundary delivers
//! while the process's cancellation is under way replaces the cancellation's outcome in the same
//! way (§8.9; `Interpreter::signal_failure`).
//!
//! **The scope boundary** (ADR-018 E.6, §10.8): an unwind stops at a task scope's exit frame
//! whose body still runs as it stops at an `ensure:` activation — whichever is innermost — and
//! hands the frame its pending transfer (`Interpreter::begin_scope_exit`), never discarding it
//! with a bounded hook, because the exit waits and may allocate; handler search for an `Error`
//! does not continue below such a frame. The exit frame and the structured join are stepped by
//! `mt_interp::structured`.
//!
//! **The abort boundary** (ADR-019 B.5, B.7, L.1–L.2; §18.2): a transaction's boundary frame is
//! a boundary of the same kind while its attempt is open — the unwinder hands it the transfers
//! that leave the attempt (`Interpreter::begin_atomic_exit`) after the in-scope cleanups ran —,
//! and handler search ends there by L.1's rule (§18.1): a `Warning` or `Notification` that `signal`
//! signals, for the first time or again, ends its search unhandled and runs its default action
//! inside the attempt (`Interpreter::stays_inside_attempt`); one that `pass` or `outer` forwards and
//! every other exception no handler inside accepted crosses, intercepted at
//! `#atomicAbortIntercepted` (`Interpreter::abort_boundary_crossing`). An exception that `pass` or
//! `outer` forwards from inside a transaction which its handler has entered crosses too, and its
//! search then goes on below that handler (§18.5; slice NF1). The boundary frame is
//! stepped by `mt_interp::transactions`. The native frames' steps are generic over the access
//! mode (ADR-019 C.1): their sends are the mode's.
//!
//! **The nested boundary** (ADR-020 B.2, G; §20.14; slice WS-T3.1): an `atomicNested:` layer's
//! `NestedBoundary` frame is an abort boundary of the same kind while its layer is open — the
//! innermost one, so the unwinder stops there first and hands it the transfer
//! (`Interpreter::begin_nested_exit`), and handler search ends there by the same L.1 rule, an
//! exception that crosses arriving at `#atomicAbortIntercepted` too (P). The frame merges the layer
//! for a non-local return and discards it for every other transfer, stepped by
//! `mt_interp::transactions`.

use mt_authority::{AccessFault, AccessMode};
use mt_bytecode::{Instruction, layout::method};
use mt_core::layout::{class_object, context, future_object, well_known_classes};
use mt_core::{ClassIndex, Oop};
use mt_heap::Heap;
use mt_ledger::MessageKind;
use mt_process::{
    Failed, FaultCompletion, FrameKind, FrameRef, HandlerActivation, Marker, NativeKind, Pending,
    Process, ProcessState, RunsFor, SearchBy, Termination,
};

use crate::answer_plans::governs_in_place;
use crate::placeholders::{exception_object, global_names};
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{require, rt_bytes, rt_set_slot, rt_set_slot_as, rt_slot, small};
use crate::send::activate_method;
use crate::structured::NextStop;
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

/// The step of a handler search that `ended` pauses of step meters (ADR-019 B.12 as amended
/// again for ADR-T01 H3, T47, TESSERA) answers `Step::ModeSwitch` where it would have answered
/// `Continue`, so that `Interpreter::run_for` reads the least limit in force again.
fn paused_end(ended: bool, step: Step) -> Step {
    if ended {
        crate::transactions::switched(step)
    } else {
        step
    }
}

/// The argument slots of the activation that establishes a restart
/// (`BlockClosure >> privateWithRestart:report:offering:do:`; ADR-040 A).
pub(crate) const RESTART_NAME: usize = 0;
/// See [`RESTART_NAME`]: the report text, or nil.
pub(crate) const RESTART_REPORT: usize = 1;
/// See [`RESTART_NAME`]: the offer declaration, nil for a local restart.
pub(crate) const RESTART_DECLARATION: usize = 2;
/// See [`RESTART_NAME`]: the restart's block.
pub(crate) const RESTART_BLOCK: usize = 3;
/// How many arguments that activation has; `Interpreter::establish_restart` checks them.
pub(crate) const RESTART_ARGUMENTS: usize = 4;

/// The handler that forwards an exception out of a transaction or a layer which it has entered
/// (§18.5): its `on:do:` frame, below the boundary, and whether it does so with `pass`.
#[derive(Clone, Copy)]
pub(crate) struct Forwarder {
    pub(crate) handler: FrameRef,
    pub(crate) pass: bool,
}

/// How a process ends that ends by an exception nobody handled in it, for the exception's report
/// ([`Interpreter::describe_exception`]). The report is made as the process ends (§8.3), and its words are
/// true then: whether somebody handles the error where it arrives, nobody knows yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ending {
    /// Nobody receives the error: the program's own process, a one-way message to an actor.
    Unhandled,
    /// A `future`, whose `value` signals it.
    Future,
    /// A `Task`, likewise.
    Task,
    /// A child of a task scope, which fails with it (§10.8).
    Fork,
    /// An invocation of a parallel collection or reduction, which fails with it (§11.9.4).
    Invocation,
    /// An actor's turn for a `request:`, whose reply signals it.
    Request,
    /// An actor's first turn, with a handle for its initialization (§15.12.3).
    Initialization,
}

impl Ending {
    /// The report's words before the exception's class.
    const fn beginning(self) -> &'static str {
        match self {
            Ending::Unhandled => "Unhandled ",
            Ending::Future => "A future ended with ",
            Ending::Task => "A Task ended with ",
            Ending::Fork => "A child of a task scope ended with ",
            Ending::Invocation => "A call of a parallel operation's block ended with ",
            Ending::Request => "A request to an actor ended with ",
            Ending::Initialization => "The initialization of an actor ended with ",
        }
    }

    /// The report's second line, where the error goes on to somebody.
    const fn receiver(self) -> Option<&'static str> {
        match self {
            Ending::Unhandled => None,
            Ending::Future | Ending::Task => {
                Some("(the error arrives where its value is asked for)")
            }
            Ending::Fork => Some("(the scope receives the error)"),
            Ending::Invocation => Some("(the operation receives the error)"),
            Ending::Request => Some("(the error arrives where the reply is asked for)"),
            Ending::Initialization => {
                Some("(the error arrives where the initialization is asked for)")
            }
        }
    }
}

/// The value on top of frame `index`'s operand area, if any.
fn pop_operand(process: &mut Process, index: usize) -> Option<Oop> {
    if process.stack.len() > process.frames[index].operand_base() {
        process.stack.pop()
    } else {
        None
    }
}

impl Interpreter {
    /// Finishes the process when its last frame returned.
    pub(crate) fn finish(&mut self, process: &mut Process, value: Oop) -> Step {
        process.state = ProcessState::Finished(value);
        Step::Done(value)
    }

    /// Local return of `value` from the top frame: writes the pc back into a materialised
    /// context, delivers the value into the receiver slot and, when the frame below is an
    /// `ensure:` activation whose protected block this return completes, marks it and raises the
    /// cancellation mask for the cleanup its body runs itself from here on
    /// ([`Process::protected_block_returned`]).
    pub(crate) fn return_from_top(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A): a local return.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::LocalReturns);
        let Some(top) = process.top_index() else {
            return Step::Error(VmError::NotRunnable);
        };
        let f = process.frames[top];
        // ADR-037 C.5 (slice WS-Y2): the `pc` is an immediate, which escapes nothing — the store
        // without the space's post-write half, whatever the mode.
        if f.is_materialised()
            && let Err(e) = rt_set_slot_as::<mt_heap::Unengaged>(
                heap,
                f.context,
                context::PC,
                small(i64::from(f.pc)),
            )
        {
            return Step::Error(e);
        }
        process.return_value(value);
        // ADR-029 A.2 (`level0-bound`): the normal return, with the caller's next bytecode.
        #[cfg(feature = "level0-bound")]
        crate::level0_bound::on_return(self, heap, process, &f);
        match process.top_index() {
            None => self.finish(process, value),
            Some(below) => {
                process.protected_block_returned(below);
                Step::Continue
            }
        }
    }

    /// Withdraws `process` from everything that its cancelled wait leaves behind, before the
    /// unwinding begins ([`safepoint_at_wait`](crate::exec::safepoint_at_wait)):
    ///
    /// - its hold and its place among the awaiters of a checkpoint
    ///   (`Scheduler::withdraw_checkpoint_waits`; slice WS-K29), which takes the checkpoints' lock
    ///   while a script is installed or any process awaits a checkpoint and is two loads otherwise;
    /// - its place among the senders that wait for an actor's mailbox, and a slot handed to it,
    ///   which passes to the next of them (Companion §3.4; ADR-017 B.5): one load while no sender
    ///   waits;
    /// - its registrations in the pending counts and in the queues of the transaction-local grants
    ///   (ADR-020 I.5): nothing while it has none;
    /// - the reason of the wait, which a re-issued primitive reads as its own.
    ///
    /// The ticket of a queued access goes with its `AccessWait` frame, which the unwinding drops
    /// before it runs a cleanup.
    pub(crate) fn withdraw_wait(&self, process: &mut Process) {
        let pid = mt_core::Pid(process.pid);
        self.sched.withdraw_checkpoint_waits(pid);
        if let Some(next) = self.ledger.release_sender(pid) {
            self.sched.wake(next);
        }
        self.release_pending(process);
        process.last_wait = None;
    }

    /// Starts or continues the unwind of `pending`: runs the innermost pending cleanup above the
    /// transfer's floor (one per call, through an `UnwindContinue` frame), or completes the
    /// transfer when none is left. A non-local return begins in `begin_return`,
    /// which decides whether it leaves the cleanup of an exit.
    ///
    /// A cancellation's unwinding in a member of a doomed transaction abandons instead, its frames
    /// above its boundary dropped without their cleanups (ADR-020 E.3; slice WS-F4.2;
    /// `Interpreter::abandon_doomed_member`): the cancellation may be its owner's abandonment of
    /// the doomed operation, which sets the operation's word, and a candidate running beside the
    /// detector accepts it at a cancellation point before its next quantum's poll.
    pub fn unwind(&mut self, heap: &mut Heap, process: &mut Process, pending: Pending) -> Step {
        self.unwind_on(heap, process, pending, false)
    }

    /// [`unwind`](Self::unwind); `goes_on` where a cleanup of that very transfer has ended.
    fn unwind_on(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        pending: Pending,
        goes_on: bool,
    ) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A): an unwind.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::Unwinds);
        if matches!(pending, Pending::Terminate(Termination::Cancelled))
            && process.attempt.is_some()
            && let Some(step) = self.abandon_doomed_member(heap, process)
        {
            return step;
        }
        // ADR-022 C.8 (slice WS-L1.1): a cancellation accepted with live speculative attempts —
        // at a safepoint, a park's `Resend` or `ReExecute` frame, a join — drops every one and
        // rewinds the issuing frame to the earliest live send first, so that the unwind runs only
        // the cleanups established before that send. Every other transfer is reached through a
        // barrier, which resolved them (E.1 rows 9, 13). One load while no table lives.
        if process
            .level0
            .as_ref()
            .is_some_and(|table| table.live() != 0)
            && !process.kind.is_shell()
        {
            // A barrier goes on beside an attempt that the process has abandoned and a worker still
            // runs, and so does the transfer behind it.
            debug_assert!(
                matches!(pending, Pending::Terminate(Termination::Cancelled))
                    || !Interpreter::level0_attempt_wanted(process),
                "an unwind with live speculative attempts that no barrier resolved: {pending:?}"
            );
            self.level0_cancel(heap, process);
        }
        let begins = matches!(pending, Pending::Terminate(Termination::Cancelled))
            && !process.cancel.is_under_way();
        if matches!(pending, Pending::Terminate(Termination::Cancelled)) {
            process.begin_cancellation();
        }
        // §8.4: cancellation that an operation of a cleanup delivers as its outcome (§8.8) while the
        // process's transfer is under way ends that cleanup, once the cleanups and boundaries
        // inside it have acted, and the transfer under way goes on: no process is cancelled twice.
        let within = match pending {
            Pending::Terminate(Termination::Cancelled) if process.cancel.mask_depth != 0 => {
                process.running_cancellation_cleanup()
            }
            _ => None,
        };
        let floor = match pending {
            Pending::Return { home, .. } => match process.live_index(home) {
                Some(i) => i,
                None => return self.cannot_return(heap, process, FaultCompletion::Discard),
            },
            Pending::HandlerReturn { handler, .. } => match process.live_index(handler) {
                Some(i) => i,
                None => return Step::Error(VmError::Layout("handler frame vanished")),
            },
            Pending::Retry { handler, .. } => match process.live_index(handler) {
                Some(i) => i + 1,
                None => return Step::Error(VmError::Layout("handler frame vanished")),
            },
            Pending::Resume { signal, .. } => match process.live_index(signal) {
                Some(i) => i,
                None => return Step::Error(VmError::Layout("a signal's frame vanished")),
            },
            Pending::Restart { frame, .. } => match process.live_index(frame) {
                Some(i) => i,
                None => return Step::Error(VmError::Layout("restart frame vanished")),
            },
            Pending::Forward {
                index, generation, ..
            } => match process.live_index(FrameRef { index, generation }) {
                Some(i) => i,
                None => return Step::Error(VmError::Layout("handler frame vanished")),
            },
            Pending::Terminate(_) => within.unwrap_or(0),
        };
        // Where the transfer begins, and not again after each of its cleanups: a scope that one of them has
        // opened is not concerned (§8.4), and it has settled.
        if begins || within.is_some() && !goes_on {
            #[cfg(debug_assertions)]
            {
                process.frames_looked_at += (process.frames.len() - floor) as u64;
            }
            self.cancel_bodies_above(process, floor);
        }
        let stop = crate::structured::next_stop(process, floor);
        // ADR-018 E.6: a task scope's boundary stops the unwind as an `ensure:` does; whichever
        // is innermost acts first. ADR-019 B.5, B.7: so does a transaction's boundary while its
        // attempt is open — every transfer out of the attempt reaches it, after the in-scope
        // cleanups ran tentatively, and it commits for a return, or aborts, before the transfer
        // goes on (§18.4, §18.5).
        if let Some(NextStop::Boundary(boundary)) = stop {
            let mark = process.cleanup_mark(boundary, pending);
            process.drop_frames_above(boundary);
            let transfer = mt_process::ExitTransfer::Pending(pending);
            match process.frames[boundary].kind {
                FrameKind::Native(NativeKind::AtomicBoundary { .. }) => {
                    self.begin_atomic_exit(process, boundary, transfer);
                }
                // ADR-020 G.3–G.5 (WS-T3.1): an `atomicNested:` layer's boundary, the innermost
                // abort boundary while its layer is open, merges the layer for a non-local return
                // and discards it for every other transfer.
                FrameKind::Native(NativeKind::NestedBoundary { .. }) => {
                    self.begin_nested_exit(process, boundary, transfer);
                }
                // ADR-020 B.3, D.1, F.1, F.3 (WS-F4.1): a family member's boundary, at the base of
                // its invocation, receives what ends the callback — its value is not a transfer,
                // so only a crossing exception or a cancellation reaches it here — and makes it
                // the member's candidate outcome.
                FrameKind::Native(NativeKind::ChildBoundary { .. }) => {
                    self.begin_child_exit(process, boundary, transfer);
                }
                _ => self.begin_scope_exit(process, boundary, transfer, mark),
            }
            return Step::Continue;
        }
        if let Some(NextStop::Cleanup(i)) = stop {
            let location = process.arm_cleanup(i, pending, self.nil, context::NAMED_SLOTS);
            let block = match self.read_location(heap, process, location) {
                Ok(b) => b,
                Err(e) => return Step::Error(e),
            };
            return self.invoke_block(heap, process, block, &[]);
        }
        if let Some(running) = within {
            process.drop_frames_above(running);
            return self.end_cleanup(heap, process);
        }
        let step = self.complete_unwind(heap, process, pending);
        mt_ledger::set_transferring(process.pid, false);
        step
    }

    /// The cleanup the unwinder ran has ended, its `UnwindContinue` frame on top: the frame goes,
    /// the mask with it, and the transfer it holds goes on. The frame of a cleanup of a
    /// cancellation, or of a failure that ends a body, stays on the stack until `unwind` drops it
    /// on its way: that is where `Process::arm_cleanup` looks for the mark it hands on to the next
    /// cleanup (slice WS-CX; §10.8), whatever ended this one.
    fn end_cleanup(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        let Some(frame) = process.frames.last().copied() else {
            return Step::Error(VmError::NotRunnable);
        };
        let FrameKind::Native(NativeKind::UnwindContinue(pending)) = frame.kind else {
            return Step::Error(VmError::Layout("a cleanup without its continuation"));
        };
        if !matches!(
            frame.marker,
            Marker::CancellationCleanup | Marker::FailureCleanup
        ) {
            process.pop_frame();
            process.stack.truncate(frame.receiver_slot());
        }
        self.unwind_on(heap, process, pending, true)
    }

    fn complete_unwind(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        pending: Pending,
    ) -> Step {
        match pending {
            Pending::Return { home, value } => {
                let Some(i) = process.live_index(home) else {
                    return self.cannot_return(heap, process, FaultCompletion::Discard);
                };
                process.drop_frames_above(i);
                if process.frames[i].is_native() {
                    // A return that left a cleanup of an exit ends it (`unwind`).
                    return self.end_cleanup(heap, process);
                }
                self.return_from_top(heap, process, value)
            }
            Pending::HandlerReturn { handler, value } => {
                let Some(i) = process.live_index(handler) else {
                    return Step::Error(VmError::Layout("handler frame vanished"));
                };
                process.drop_frames_above(i);
                self.return_from_top(heap, process, value)
            }
            Pending::Retry { handler, block } => {
                let Some(i) = process.live_index(handler) else {
                    return Step::Error(VmError::Layout("handler frame vanished"));
                };
                process.drop_frames_above(i);
                let f = &mut process.frames[i];
                f.pc = 0;
                f.marker = Marker::Handler { active: false };
                let operand_base = f.operand_base();
                let receiver_slot = f.receiver_slot();
                let ctx = f.context;
                if !block.is_null() {
                    f.receiver = block;
                    process.stack[receiver_slot] = block;
                    if !ctx.is_null()
                        && let Err(e) = rt_set_slot(heap, ctx, context::RECEIVER, block)
                    {
                        return Step::Error(e);
                    }
                }
                process.stack.truncate(operand_base);
                process.prune_handlers();
                Step::Continue
            }
            Pending::Resume {
                signal,
                value,
                evaluate,
            } => {
                let Some(i) = process.live_index(signal) else {
                    return Step::Error(VmError::Layout("a signal's frame vanished"));
                };
                process.drop_frames_above(i);
                if !evaluate {
                    return self.return_from_top(heap, process, value);
                }
                // Slice WS-L1a (ANSI's `resignalAs:`): the signal's frame leaves without a
                // value, its handler re-armed, and the block runs in its place over the waiting
                // send, which receives what the block answers: the signal environment restored.
                let Some(f) = process.pop_frame() else {
                    return Step::Error(VmError::NotRunnable);
                };
                process.stack.truncate(f.receiver_slot());
                process.prune_handlers();
                self.invoke_block(heap, process, value, &[])
            }
            Pending::Forward { .. } => Step::Error(VmError::Layout(
                "a forwarded exception that no abort boundary took",
            )),
            // ADR-040 E: the restart's block runs above the establishing activation, whose
            // `self value` it answers for, with the handlers and restarts of that point.
            Pending::Restart { frame, arguments } => {
                let Some(i) = process.live_index(frame) else {
                    return Step::Error(VmError::Layout("restart frame vanished"));
                };
                process.drop_frames_above(i);
                let f = &mut process.frames[i];
                f.marker = Marker::None;
                let operands = f.operand_base();
                process.stack.truncate(operands);
                let selector = require(self.selectors.value_with_arguments, "valueWithArguments:");
                let (block, selector) = match self.read_temp(heap, process, i, RESTART_BLOCK) {
                    Ok(block) => match selector {
                        Ok(s) => (block, s),
                        Err(e) => return Step::Error(e),
                    },
                    Err(e) => return Step::Error(e),
                };
                process.stack.push(block);
                process.stack.push(arguments);
                self.send(heap, process, selector, 1, None)
            }
            Pending::Terminate(termination) => {
                process.drop_all_frames();
                process.state = ProcessState::Terminated(termination);
                Step::Terminated(termination)
            }
        }
    }

    /// Steps the native continuation frame `index` (which is on top) in mode `M` (ADR-019 C.1):
    /// the sends a native frame makes — a handler's `handles:`, a parked send reissued, a
    /// dictionary's `at:put:` — are the mode's.
    pub(crate) fn step_native<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        kind: NativeKind,
    ) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A): a native frame's step.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::NativeSteps);
        match kind {
            NativeKind::HandlerSearch {
                exception,
                cursor,
                begun_by: SearchBy::IsNested,
                ..
            } => self.step_is_nested::<M>(heap, process, index, exception, cursor as usize),
            NativeKind::HandlerSearch {
                exception,
                cursor,
                begun_by,
                resumable,
                ..
            } => {
                let resumable = match resumable {
                    Some(resumable) => resumable,
                    None => match self.ask_resumable::<M>(heap, process, index, exception) {
                        Ok(resumable) => resumable,
                        Err(step) => return step,
                    },
                };
                let signal = match begun_by {
                    SearchBy::Pass => RunsFor::PassedSignal,
                    _ => RunsFor::OwnSignal { resumable },
                };
                self.step_handler_search::<M>(
                    heap,
                    process,
                    index,
                    exception,
                    cursor as usize,
                    signal,
                )
            }
            NativeKind::HandlerRun { handler, .. } => {
                let Some(value) = pop_operand(process, index) else {
                    return Step::Error(VmError::StackUnderflow);
                };
                self.unwind(heap, process, Pending::HandlerReturn { handler, value })
            }
            // A cleanup block may have no send, and an unwinding many cleanups, scopes and layers to leave: a
            // stop that another worker waits for, a collection for example, gets in between two of them. The
            // quantum ends as if its budget were spent, and the step is taken after it. A stop only: nothing
            // is accepted here and no signal comes.
            NativeKind::UnwindContinue(_)
            | NativeKind::ScopeExit { .. }
            | NativeKind::NestedBoundary { .. }
                if heap.attention() != 0 =>
            {
                process.steps -= 1;
                #[cfg(feature = "gc-census")]
                mt_heap::gc_census::step_undone();
                Step::Yield
            }
            NativeKind::UnwindContinue(_) => self.end_cleanup(heap, process),
            // §18.2: nobody took the reconstruction, and its default action has answered. That can't go on
            // as if nothing had been lost: the value is discarded, and the expression of the transaction
            // signals what has happened, a signal of its own.
            NativeKind::Crossed {
                exception,
                lost: true,
                reserved,
            }
            | NativeKind::Forwarded {
                exception,
                lost: true,
                reserved,
                ..
            } => {
                let Some(hooks) = self.tx_hooks else {
                    return Step::Error(VmError::Layout(
                        "a crossed exception without transaction hooks (ADR-019 A.6: mt_tx::install)",
                    ));
                };
                let Some(f) = process.pop_frame() else {
                    return Step::Error(VmError::NotRunnable);
                };
                process.stack.truncate(f.receiver_slot());
                let failure = match (hooks.value_lost)(self, heap, process, exception, reserved) {
                    Ok(failure) => failure,
                    Err(e) => return Step::Error(e),
                };
                // The frame has given the reservation back as it went; delivered, it is spent.
                if failure == process.reserved_failure {
                    process.reserved_failure = Oop::NULL;
                }
                self.signal_failure(heap, process, failure)
            }
            NativeKind::AfterFault(_)
            | NativeKind::Crossed { .. }
            | NativeKind::Forwarded { .. } => {
                let completion = match kind {
                    NativeKind::AfterFault(completion) => completion,
                    _ => FaultCompletion::PushValue,
                };
                let value = pop_operand(process, index).unwrap_or(self.nil);
                let Some(f) = process.pop_frame() else {
                    return Step::Error(VmError::NotRunnable);
                };
                process.stack.truncate(f.receiver_slot());
                match completion {
                    FaultCompletion::PushValue => {
                        process.stack.push(value);
                        Step::Continue
                    }
                    FaultCompletion::Discard => Step::Continue,
                    FaultCompletion::BlockReturn => self.return_from_top(heap, process, value),
                    FaultCompletion::Negate => self.negate_answer(heap, process, value),
                    FaultCompletion::LoseCrossed => {
                        process.lose_crossed(index, f.receiver);
                        process.stack.push(value);
                        Step::Continue
                    }
                }
            }
            NativeKind::AllocateDuring { .. } => {
                let value = pop_operand(process, index).unwrap_or(self.nil);
                self.return_from_top(heap, process, value)
            }
            NativeKind::BuildDictionary {
                dictionary,
                snapshot,
                cursor,
                count,
            } => self.step_build_dictionary::<M>(
                heap,
                process,
                index,
                dictionary,
                snapshot,
                cursor as usize,
                count as usize,
            ),
            NativeKind::Resend {
                selector,
                arity,
                lookup_class,
            } => {
                // ADR-011 B.2/B.4: (a) the safepoint delivers a cancellation requested while the
                // process waited (the wait is left unperformed and withdrawn); (b) the frame goes
                // without truncating the stack, receiver and arguments are still in place; (c) the
                // send is reissued, so the primitive re-validates its condition.
                if let Some(step) = crate::exec::safepoint_at_wait(self, heap, process) {
                    return step;
                }
                // §4.14.2 "Waiting order": an access to the same slot that began to wait earlier goes
                // first.
                if let Some(reason) = self.lets_another_go_first(process) {
                    return Step::Parked(reason);
                }
                if process.pop_frame().is_none() {
                    return Step::Error(VmError::NotRunnable);
                }
                debug_assert_eq!(self.nested_sends, 0, "a step of the run loop");
                // §16.8.2: what a transaction's pause held back once passes now.
                let _pass = Interpreter::pass_once(process);
                let lookup = (!lookup_class.is_null()).then_some(lookup_class);
                // ADR-020 I.5: a re-issued operation that waited registered in a pending count
                // releases its registration once it has its verdict (`local_grants`); any other
                // re-issues its send as before.
                let waited = process.pending.is_some()
                    || process.access_ticket.is_some()
                    || process.copying.is_some();
                let step = if waited {
                    self.reissue::<M>(heap, process, selector, arity as usize, lookup)
                } else {
                    self.send_in::<M>(heap, process, selector, arity as usize, lookup)
                };
                // The entry send of a host (`start_send`) has nothing below it: where a primitive has answered
                // it, the process ends with the value.
                match process.stack.last() {
                    Some(&value) if step == Step::Continue && process.frames.is_empty() => {
                        self.finish(process, value)
                    }
                    _ => step,
                }
            }
            NativeKind::FaultScope => {
                // The block of `faultInject` completed: the drop hook removes the governor; the
                // answer is whether it fired (ADR-011 G: an injection test never passes
                // vacuously).
                let fired = self
                    .take_fault_scope()
                    .is_some_and(|governor| governor.fired());
                let Some(f) = process.pop_frame() else {
                    return Step::Error(VmError::NotRunnable);
                };
                process.stack.truncate(f.receiver_slot());
                let answer = self.boolean(fired);
                process.stack.push(answer);
                Step::Continue
            }
            // ADR-018 E.5–E.6: the exit protocol of a task scope and the structured join.
            NativeKind::ScopeExit { scope, phase } => {
                self.step_scope_exit(heap, process, index, scope, phase)
            }
            NativeKind::StructuredJoin {
                scope,
                accepts,
                delivery,
            } => self.step_structured_join(heap, process, index, scope, accepts, delivery),
            // ADR-041 I.2: the offer wait of a supervised process at its offer point.
            NativeKind::OfferWait { offer, phase, .. } => {
                self.step_offer_wait(heap, process, index, offer, phase)
            }
            // ADR-019 B.4–B.7: a transaction's boundary frame — its body returned, a hold at
            // `#atomicEntered` released, or the exit protocol (`mt_interp::transactions`).
            NativeKind::AtomicBoundary { phase } => {
                self.step_atomic_boundary(heap, process, index, phase)
            }
            // ADR-019 A.4 (slice M5.0): a queued waiting access's frame lies below its `Resend`
            // frame and is WS-A9.2's; one on top is a broken stack.
            NativeKind::AccessWait { .. } => Step::Error(VmError::Layout(
                "an AccessWait frame on top (it lies below its Resend frame, ADR-019 I.2)",
            )),
            // ADR-019 A.4, F.3 (WS-A9.3): a bytecode access parked on a transaction-local grant:
            // the safepoint, then the instruction below executes again. (ADR-020 J.3's turn wait
            // re-executes the same way once WS-F4.2 enters it.)
            NativeKind::ReExecute { .. } => self.step_re_execute::<M>(heap, process, index),
            // ADR-020 B.2, G (WS-T3.1): an `atomicNested:` layer's boundary frame — its block
            // returned, a hold at `#nestedEntered` released, or the layer's exit: the merge or the
            // discard (`mt_interp::transactions`).
            NativeKind::NestedBoundary { phase } => {
                self.step_nested_boundary(heap, process, index, phase)
            }
            // ADR-020 B.3, D.1, E.1–E.3 (WS-F4.1): a family member's boundary frame — its callback
            // returned, its outcome completes and is handed in, it waits for its turn, it
            // re-executes, settles or abandons (`mt_interp::families`).
            NativeKind::ChildBoundary { phase } => {
                self.step_child_boundary(heap, process, index, phase)
            }
            // ADR-022 C.4 (slice WS-L1.1): a speculative attempt's bottom frame — its method
            // returned the result here, or a drop emptied the frames above (`mt_interp::level0`).
            NativeKind::Level0Boundary { phase, .. } => {
                self.step_level0_boundary(process, index, phase)
            }
            // ADR-022 N.1 (slice WS-L1.2): `withoutLevelZeroDo:`'s block returned its value here.
            NativeKind::Level0Without => self.step_level0_without(process, index),
            // §4.9.4, §4.9.5: an initialization rule answered its value here.
            NativeKind::RuleExtent { scope, .. } => {
                self.step_rule_extent(heap, process, index, scope)
            }
            // ADR-022 N.2, F.4 (slice WS-L1.2): a continuation held at `#level0Issued` or
            // `#level0Rewound` arrives there again.
            NativeKind::Level0Checkpoint { checkpoint } => {
                self.step_level0_checkpoint(heap, process, index, checkpoint)
            }
        }
    }

    /// The primitive behind a native frame fails after all: pop the frame and activate the
    /// method body, marked `marker`, over the receiver and arguments that are still in place.
    fn native_fail_into_body(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        marker: Marker,
    ) -> Step {
        let f = process.frames[index];
        process.drop_frames_above(index);
        process.pop_frame();
        process.stack.truncate(f.operand_base());
        match activate_method(self, heap, process, f.code, f.num_temps as usize, marker) {
            Ok(()) => Step::Continue,
            Err(e) => Step::Error(e),
        }
    }

    /// Nobody accepts `exception`: the body of the send at the frame `index` runs the default action, and
    /// the signal lasts until it has returned (§5.5.5; ADR-040 B). Where that signal delivers what has
    /// crossed a boundary, the value of the action is lost (§18.2), and a frame below notes it when it
    /// comes ([`FaultCompletion::LoseCrossed`]). After `pass` it goes to `Exception >> primAnswer:`, which
    /// does the same.
    fn run_default_action(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
        signal: RunsFor,
    ) -> Step {
        let unhandled = Marker::DefaultAction(signal);
        if signal == RunsFor::PassedSignal || !process.delivers(index, exception) {
            return self.native_fail_into_body(heap, process, index, unhandled);
        }
        let f = process.frames[index];
        debug_assert_eq!(f.num_temps, 0, "`signal` has no argument");
        process.drop_frames_above(index);
        process.pop_frame();
        process.stack.truncate(f.receiver_slot());
        let lose = NativeKind::AfterFault(FaultCompletion::LoseCrossed);
        process.push_native_fresh(lose, Marker::None, exception);
        process.stack.push(exception);
        match activate_method(self, heap, process, f.code, 0, unhandled) {
            Ok(()) => Step::Continue,
            Err(e) => Step::Error(e),
        }
    }

    /// The first step of a signal, whose search the frame `index` holds (§5.5.5): whether it can be
    /// resumed, asked once, before a handler is asked to take it. The answer stays in the frame, and
    /// goes on into those of the handler and of the default action. `Err` with the step that sends
    /// `isResumable` to `exception`; its value, the next time, is a yes only as `true`.
    fn ask_resumable<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
    ) -> Result<bool, Step> {
        let known = match pop_operand(process, index) {
            Some(answer) => Some(answer == self.true_object),
            None => self.resumability(heap, exception).map_err(Step::Error)?,
        };
        let Some(known) = known else {
            let selector =
                require(self.selectors.is_resumable, "isResumable").map_err(Step::Error)?;
            process.stack.push(exception);
            return Err(self.send_in::<M>(heap, process, selector, 0, None));
        };
        if let FrameKind::Native(NativeKind::HandlerSearch { resumable, .. }) =
            &mut process.frames[index].kind
        {
            *resumable = Some(known);
        }
        Ok(known)
    }

    /// What `isResumable` answers for `exception` as far as the runtime can tell without a send: no for
    /// a reconstruction, which nothing can resume (§18.3), and for a receiver without the method, and
    /// else what a method that does nothing but answer `true` or `false` says. `None` for every other
    /// method.
    fn resumability(&self, heap: &Heap, exception: Oop) -> Result<Option<bool>, VmError> {
        if self.refuses_resumption(heap, exception).is_some() {
            return Ok(Some(false));
        }
        let class = self.class_of(heap, exception)?;
        let selector = self.selectors.is_resumable;
        let found = if selector.is_null() {
            None
        } else {
            self.lookup_method(heap, class, selector)?
        };
        let Some(found) = found else {
            return Ok(Some(false));
        };
        // Another primitive than the runtime's own answers before the body does.
        if self.resolve_method(heap, selector, found)? != self.is_resumable_primitive() {
            return Ok(None);
        }
        let code = rt_bytes(heap, rt_slot(heap, found, method::BYTECODES)?)?;
        let instruction = |pc| Instruction::decode(code, pc).ok();
        let Some((first, next)) = instruction(0) else {
            return Ok(None);
        };
        let answered = match first {
            Instruction::PushTrue => true,
            Instruction::PushFalse => false,
            _ => return Ok(None),
        };
        let returns = matches!(instruction(next), Some((Instruction::ReturnMethod, _)));
        Ok(returns.then_some(answered))
    }

    fn step_handler_search<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
        mut cursor: usize,
        signal: RunsFor,
    ) -> Step {
        let answer = pop_operand(process, index);
        if answer == Some(self.true_object) {
            return self.accept_handler(heap, process, index, exception, cursor, signal);
        }
        if answer.is_some()
            && let FrameKind::Native(NativeKind::HandlerSearch { asking, .. }) =
                &mut process.frames[index].kind
        {
            *asking = false;
        }
        let pass = signal == RunsFor::PassedSignal;
        // `outer` signals where it stands and searches below the handler that forwards. An answer plan
        // of a block between is asked first (§19.12.4); `pass` signals nothing.
        if answer.is_none()
            && !pass
            && let Some(step) =
                self.ask_flattened_above(heap, process, exception, index, index, cursor)
        {
            return step;
        }
        let mut pass = pass;
        // Where the search goes on: below the handler it asked last, or a plan that did not apply. The
        // walk begins at that handler each time, which is live: a plan is asked in a cleanup of an exit
        // too, and what lies below it may have ended with the exit (`Process::live_frames_below`).
        //
        // For TESSERA (ADR-019 B.12 as amended again for ADR-T01 H3, T47): the search
        // ends every pause of a step meter whose activation it moves below — to ask a handler, to
        // end at a boundary or at the bottom —, as an unwinding through it would, so that nothing
        // outside the pause runs uncounted; the step then answers `Step::ModeSwitch`, so that the
        // clamp is read again. One load without a pause. A plan that is asked runs nothing of the
        // program's: what it resumes goes on inside the pause, and a restart that it invokes unwinds.
        let mut from = cursor;
        let i = loop {
            let boundary = |i: usize| match process.frames[i].marker {
                Marker::AbortBoundary => true,
                Marker::ScopeBoundary => self.is_error(heap, exception),
                _ => false,
            };
            let forwarded = |i: usize| match process.frames[i].kind {
                FrameKind::Native(NativeKind::Forwarded {
                    exception: crossed,
                    handler,
                    pass,
                    ..
                }) if crossed == exception && process.goes_on_with(i, index, exception) => {
                    process.live_index(handler).map(|i| (i, pass))
                }
                _ => None,
            };
            // §18.5: a handler that has entered a transaction or a layer forwards the exception
            // out of it. The search goes on below the handler, where nothing is asked before the
            // scope between is discarded: the exception crosses its boundary first.
            if crate::transactions::boundary_above(process, cursor) {
                let handler = process.frame_ref(cursor);
                let forwarder = Some(Forwarder { handler, pass });
                let ended = process.end_pauses_above(cursor, || heap.take_allocated());
                let step = self.abort_boundary_crossing(heap, process, exception, forwarder);
                return paused_end(ended, step);
            }
            // The innermost handler that has not ended (§8.3, §18.4) and is asked (§5.5.5), unless a
            // boundary lies nearer, or the answer plan of a block without one, which no exit ends
            // (§19.12.6).
            let stops =
                |&(i, asked): &(usize, bool)| asked || boundary(i) || forwarded(i).is_some();
            let plan = |i: usize| governs_in_place(process, i);
            let mut found = process
                .search_frames_below(cursor)
                .find(|at| at.0 < from && (stops(at) || plan(at.0)))
                .map(|at| at.0);
            // Below the cleanup of a cancellation there is no handler, but the boundaries there are
            // the failure's to cross as they were the cancellation's.
            if process.cancel.mask_depth != 0 && found.is_none_or(plan) {
                let crossed = || (0..from).rev().find(|&i| boundary(i));
                let mut live = process.search_frames_below(cursor);
                let stop = live.find(|at| at.0 < from && stops(at)).map(|at| at.0);
                found = found.max(stop.or_else(crossed));
            }
            let Some(i) = found else {
                let ended = process.end_pauses_above(0, || heap.take_allocated());
                let step = self.run_default_action(heap, process, index, exception, signal);
                return paused_end(ended, step);
            };
            if plan(i) {
                // §18.1: a `Warning` whose default action goes on is not asked for (ADR-041, question 4).
                if !self.stays_inside_attempt(heap, process, exception, index, i)
                    && let Some(step) = self.ask_flattened(heap, process, exception, i)
                {
                    return step;
                }
                from = i;
                continue;
            }
            let Some((handler, passed)) = forwarded(i) else {
                break i;
            };
            // The reconstruction is a signal in the blocks between as well: after `outer` in each of
            // them, after `pass` in those in which the signal was raised that the handler forwards, also
            // where that has ended meanwhile (§19.12.4).
            let raised = if passed {
                (process.signal_passed_by(process.frame_ref(handler), i)).map(|(raised, _)| raised)
            } else {
                Some(i)
            };
            if let Some(raised) = raised
                && let Some(step) =
                    self.ask_flattened_above(heap, process, exception, i, raised, handler)
            {
                return step;
            }
            (cursor, pass, from) = (handler, passed, handler);
        };
        // The plans of the scopes around an ending body come first (§19.12.4). For TESSERA they
        // are asked before a pause ends, as those of flattened blocks are: what one resumes goes on
        // inside the pause.
        if process.frames[i].marker == Marker::ScopeBoundary
            && let Some(step) = self.ask_scopes_below(heap, process, exception, i)
        {
            return step;
        }
        let ended = process.end_pauses_above(i, || heap.take_allocated());
        match process.frames[i].marker {
            // ADR-019 L.1 (§18.1): a `Warning` or `Notification` that `signal` signals ends its
            // search here unhandled, its default action running at the signal point inside the
            // attempt; one that `pass` or `outer` forwards and every other exception crosses the
            // boundary, intercepted before any handler or predicate below runs, and the attempt
            // aborts.
            Marker::AbortBoundary => {
                let step = if self.stays_inside_attempt(heap, process, exception, index, i) {
                    self.run_default_action(heap, process, index, exception, signal)
                } else {
                    self.abort_boundary_crossing(heap, process, exception, None)
                };
                return paused_end(ended, step);
            }
            // ADR-018 E.6: an `Error` no handler inside a scope's body accepted does not
            // reach the handlers below the scope. It ends the body that it unwinds first, that of this
            // scope or of one inside it, which a handler of this body has opened and forwards from
            // (§10.8): that scope settles and signals its failure. The signal has the offer point first
            // that it would have if it ended the process; an answer lets the body go on.
            Marker::ScopeBoundary => {
                let step = match self.offer_point(heap, process, exception) {
                    Ok(failed) => self.end_signal(heap, process, failed),
                    Err(step) => step,
                };
                return paused_end(ended, step);
            }
            _ => {}
        }
        let step = self.ask_handler::<M>(heap, process, index, exception, i);
        paused_end(ended, step)
    }

    /// The search at the frame `index` asks the handler of the `on:do:` frame `handler` whether it takes
    /// `exception`: sends `handles:` to its exception selector. The cursor stands at that `on:do:` as long
    /// as the send runs, and the frame says that it asks, so that a signal of the selector is offered
    /// further out (§5.5.5; `Process::search_frames_below`).
    fn ask_handler<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
        handler: usize,
    ) -> Step {
        if let FrameKind::Native(NativeKind::HandlerSearch { cursor, asking, .. }) =
            &mut process.frames[index].kind
        {
            (*cursor, *asking) = (handler as u32, true);
        }
        let selector_object = match self.read_temp(heap, process, handler, 0) {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        let handles = match require(self.selectors.handles, "handles:") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        process.stack.push(selector_object);
        process.stack.push(exception);
        self.send_in::<M>(heap, process, handles, 1, None)
    }

    /// One step of `isNested` (§5.5.4): asks the next handler that `outer` would ask, and answers `true`
    /// at the first that takes the exception. `false` without one: at the bottom, at the boundary of a
    /// transaction or a layer (§18.2) and, for an `Error`, at that of a task scope (§10.8). It runs no
    /// handler and no default action, crosses no boundary and asks no answer plan, for it signals nothing.
    /// The pauses of step meters above the handler that it asks end, as for a signal
    /// (`Process::end_pauses_above`): the selector is not the paused block's.
    fn step_is_nested<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
        cursor: usize,
    ) -> Step {
        if pop_operand(process, index) == Some(self.true_object) {
            return self.return_from_top(heap, process, self.true_object);
        }
        let is_error = self.is_error(heap, exception);
        let next = process.search_frames_below(cursor).find(|&(i, asked)| {
            asked
                || match process.frames[i].marker {
                    Marker::AbortBoundary => true,
                    Marker::ScopeBoundary => is_error,
                    _ => false,
                }
        });
        match next {
            Some((handler, true)) => {
                let ended = process.end_pauses_above(handler, || heap.take_allocated());
                let step = self.ask_handler::<M>(heap, process, index, exception, handler);
                paused_end(ended, step)
            }
            _ => self.return_from_top(heap, process, self.false_object),
        }
    }

    /// An exception signalled inside a transaction's attempt found no handler above the
    /// attempt's boundary and does not stay inside (ADR-019 L.1, L.2; §18.2 steps 1–2: any
    /// exception but a `Warning` or `Notification` that `signal` signals): the search ends there,
    /// before any handler, predicate or `ensure:` block of the receiving domain runs, the
    /// interception arrives at `#atomicAbortIntercepted` (a hold parks the search frame, which
    /// steps here again), and the attempt aborts — the in-scope cleanups run tentatively, then
    /// the unwind reaches the boundary frame, which exports, rolls back and signals the
    /// reconstruction below itself. With `forwarder`, a handler established below the boundary
    /// that forwards the exception from inside, the search goes on below that handler (§18.5).
    /// Between the interception and the unwinding lies the scope's offer point (§19.12.7), if the
    /// signal that leaves was raised in the scope.
    pub(crate) fn abort_boundary_crossing(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        forwarder: Option<Forwarder>,
    ) -> Step {
        if let Some(step) = self.abort_intercepted(heap, process) {
            return step;
        }
        // A signal that `pass` forwards from beyond the boundary has no offer point in the scope,
        // whether or not it has left a child there first (§18.5, §19.12.4). Nor has one that has ended.
        let beyond = |signal: usize| {
            (process.frames[signal..].iter()).any(|f| f.marker == Marker::AbortBoundary)
        };
        let from_beyond = forwarder.as_ref().is_some_and(|by| {
            let signal = process.signal_passed_by(by.handler, process.frames.len());
            by.pass && signal.is_none_or(|(signal, live)| !live || beyond(signal))
        });
        let failed = if from_beyond {
            exception.into()
        } else {
            match self.offer_point(heap, process, exception) {
                Ok(failed) => failed,
                Err(step) => return step,
            }
        };
        let pending = match forwarder {
            Some(Forwarder { handler, pass }) => Pending::forward(handler, pass, failed),
            None => Pending::Terminate(Termination::Unhandled(failed)),
        };
        self.unwind(heap, process, pending)
    }

    /// Handler frame `handler_index` accepted `exception`: record the activation, turn the
    /// search frame into the `HandlerRun` continuation and run the handler block with `cull:`
    /// semantics above the signal context.
    fn accept_handler(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
        handler_index: usize,
        signal: RunsFor,
    ) -> Step {
        let handler = process.frame_ref(handler_index);
        let run = process.frame_ref(index);
        process.frames[index].kind = FrameKind::Native(NativeKind::HandlerRun {
            exception,
            handler,
            signal,
        });
        process.frames[handler_index].marker = Marker::Handler { active: true };
        process.push_handler(HandlerActivation {
            exception,
            handler,
            run,
        });
        let block = match self.read_temp(heap, process, handler_index, 1) {
            Ok(b) => b,
            Err(e) => return Step::Error(e),
        };
        match self.block_arity(heap, block) {
            Some(0) => self.invoke_block(heap, process, block, &[]),
            _ => self.invoke_block(heap, process, block, &[exception]),
        }
    }

    /// `exceptionSignal`: records the signal context, pushes the handler search over the
    /// `signal` send.
    ///
    /// Recording the signal context writes the exception, so signalling needs Write authority
    /// over it (§4.1). Another principal's exception, reached through a retained alias, signals
    /// `OwnershipError` at the `signal` send (§4.11.4, §5.1) before any effect: no context is
    /// recorded and no handler is searched for it. Once authorized, the context is stored with
    /// the trusted accessor, as a runtime-handled field (§19.11.1). That matters for region 0,
    /// where the barrier admits the write but validates the stored value, and a `Context` fails
    /// that validation. Region 0 holds the shared boot process's own exceptions (ADR-009), so a
    /// validated store would make every signal in that process fail, including the signal of
    /// the resulting `BoundaryViolation`.
    ///
    /// In mode `M` (ADR-019 C.1, C.11; §17.4, §19.5): the trusted store goes through the mode
    /// (`rt_set_owned_slot`). With `Plain` it is the store above. Inside an attempt an exception
    /// the attempt did not allocate has the field's old contents undo-logged first, so an abort
    /// restores it and never leaves it on a `Context` of a discarded activation; one the attempt
    /// allocated is written in place. A region-0 exception — one the boot process left in the
    /// image — is a shared location (D.7; WS-T2.2): its field is written through the mode's shared
    /// write under its stripe, unvalidated as a runtime-handled field — `Plain`'s versioned write,
    /// and inside an attempt a redo entry the commit publishes and an abort drops, which the
    /// attempt's own reads of the field answer (§16.3).
    pub(crate) fn begin_signal<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
    ) -> PrimResult {
        let exception = call.receiver(process);
        // Slice WS-K40 (§6.8.1): never a closure, whose slots the runtime alone writes
        // (`Interpreter::is_closure`) — sent through a method naming the primitive in
        // `BlockClosure`, the store below made the signalling context the closure's outer one.
        // Nor any other protected object (§28.2), whose second variable would be written.
        if self.is_closure(heap, exception) || self.is_protected(heap, exception) {
            return PrimResult::Fail;
        }
        let records_context = exception.is_reference()
            && heap.format(exception).holds_oops()
            && heap.len(exception) > exception_object::PLACEHOLDER_SIGNAL_CONTEXT;
        // An exception in another owner's storage that the process may write — a settled
        // descendant's, consolidated into its explicit allocation lease (§4.21.9), or one it
        // borrows exclusively — is signalled like any other, but names no context: the signalling
        // `Context` would enter that owner's graph, which no store validated for it admits
        // (§4.21.4, §4.21.7; ADR-018 B.4 step 5). `nil` takes its place.
        let mut names_context = true;
        if records_context {
            let resolution = crate::local_grants::resolve_object_of(
                self,
                heap,
                process,
                exception,
                mt_authority::Access::Write,
            );
            let fault = match resolution {
                Ok(mt_authority::Resolution::Plain) => None,
                Ok(mt_authority::Resolution::ValidateStores(_)) => {
                    names_context = false;
                    None
                }
                // A shared region (ADR-019 J.4) may not hold a `Context`.
                Ok(mt_authority::Resolution::Shared) => Some(mt_authority::AccessFault::Boundary(
                    mt_authority::Violation::Context,
                )),
                Err(f) => Some(f),
            };
            if let Some(f) = fault {
                return crate::primitives::fault(self, heap, process, call, f);
            }
        }
        // The signalling activation is the nearest Smalltalk frame: a runtime-raised exception
        // sits above an `AfterFault` continuation.
        let Some(top) = (0..process.frames.len())
            .rev()
            .find(|&i| !process.frames[i].is_native())
        else {
            return PrimResult::Control(Step::Error(VmError::NotRunnable));
        };
        let ctx = match self.materialise(heap, process, top) {
            Ok(c) if names_context => c,
            Ok(_) => self.nil,
            Err(e) => return PrimResult::Control(Step::Error(e)),
        };
        // Materialising allocated (a GC point): re-read the receiver.
        let exception = call.receiver(process);
        // The store goes through the mode (ADR-019 C.11's rule for this site; §17.4, §19.5):
        // inside an attempt an exception older than the attempt has the field's old contents
        // undo-logged first, so an abort restores it instead of leaving it on a discarded
        // `Context`, and one the attempt allocated is written in place; a region-0 exception
        // (the boot process's own) is a shared location, written through the mode's shared write
        // under its stripe (D.7, WS-T2.2): versioned with `Plain`, buffered for the commit inside
        // an attempt. With `Plain` the store of any other exception is the trusted store.
        if records_context {
            let slot = exception_object::PLACEHOLDER_SIGNAL_CONTEXT;
            let stored = if heap.tag(exception).0 == mt_core::layout::IMAGE_SHARED_TAG {
                M::access(&mut process.attempt)
                    .write_shared(
                        &self.authority,
                        heap,
                        mt_authority::tm::Location::Slot {
                            object: exception,
                            slot,
                        },
                        ctx,
                    )
                    .map_err(|fault| match fault {
                        mt_authority::ModeFault::Access(f) => f,
                        mt_authority::ModeFault::Conflict(c) => {
                            mt_authority::AccessFault::Conflict(c)
                        }
                        mt_authority::ModeFault::Cell(_) => mt_authority::AccessFault::NoSuchSlot,
                        mt_authority::ModeFault::HeldBack(mark) => {
                            mt_authority::AccessFault::HeldBack(mark)
                        }
                        // ADR-022 C.4 (slice M8.0): answered by no mode yet.
                        mt_authority::ModeFault::Guard => mt_authority::AccessFault::Guard,
                    })
            } else {
                // ADR-037 F.3 (slice WS-Y2): in the mode's form, its off form testing nothing.
                crate::runtime::rt_set_owned_slot::<_, M::Store>(
                    &mut M::access(&mut process.attempt),
                    &self.authority,
                    heap,
                    exception,
                    slot,
                    ctx,
                )
            };
            match stored {
                Ok(()) => {}
                Err(
                    mt_authority::AccessFault::NoSuchSlot | mt_authority::AccessFault::Immutable,
                ) => {
                    return PrimResult::Control(Step::Error(VmError::Layout(
                        "the signalContext store",
                    )));
                }
                Err(f) => return crate::primitives::fault(self, heap, process, call, f),
            }
            // §10.8, §19.12.11: what an earlier signal offered in the body of a task scope is not on offer
            // for this one. The store is that of the context, which the exception has just admitted.
            if self.holds_offer_of_a_body(heap, process, exception) {
                let _ = crate::runtime::rt_set_owned_slot::<_, M::Store>(
                    &mut M::access(&mut process.attempt),
                    &self.authority,
                    heap,
                    exception,
                    mt_core::layout::exception_object::LAPSED_OFFER,
                    self.nil,
                );
            }
        }
        let cursor = process.frames.len() as u32;
        process.push_native(
            NativeKind::HandlerSearch {
                exception,
                cursor,
                begun_by: SearchBy::Signal,
                resumable: None,
                asking: false,
            },
            Marker::None,
            0,
        );
        process.frames.last_mut().expect("just pushed").code = call.method(self);
        PrimResult::Pushed
    }

    /// `exceptionOuter` and, with `pass`, `exceptionPass`: continues the search below the active
    /// handler's `on:do:` frame. `outer` is a signal of its own, `pass` is none (§5.5.5), and
    /// `outer` of a reconstruction, which nothing can resume, is `pass`. Where that handler has
    /// entered a transaction or a layer, the search's first step makes the exception cross its
    /// boundary (§18.5), so that no handler beyond it runs on tentative state. An
    /// exception that no active handler handles — signalled nowhere, or its handler ended with the
    /// exit whose cleanup runs — has nothing to continue: `CannotReturn` at the send (§5.5.6, §8.3).
    pub(crate) fn begin_outer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        pass: bool,
    ) -> PrimResult {
        let exception = call.receiver(process);
        let Some(handler_index) = process
            .find_handler(exception)
            .and_then(|activation| process.live_index(activation.handler))
        else {
            process.stack.truncate(call.base - 1);
            return PrimResult::Control(self.signal_well_known(
                heap,
                process,
                well_known_classes::CANNOT_RETURN,
                "outer or pass found no running handler of the exception",
                FaultCompletion::PushValue,
            ));
        };
        let begun_by = if pass || self.refuses_resumption(heap, exception).is_some() {
            SearchBy::Pass
        } else {
            SearchBy::Outer
        };
        // The signal of an `outer` takes the answer over. After a `pass` it is that of the signal below.
        let resumable = process.signal_resumable(exception).unwrap_or(false);
        process.push_native(
            NativeKind::HandlerSearch {
                exception,
                cursor: handler_index as u32,
                begun_by,
                resumable: Some(resumable),
                asking: false,
            },
            Marker::None,
            0,
        );
        process.frames.last_mut().expect("just pushed").code = call.method(self);
        PrimResult::Pushed
    }

    /// One step of `behaviorMethodDictionary`'s continuation: `IdentityDictionary new: count`, then
    /// one `at:put:` per entry of the receiver's method dictionary, then the dictionary (ADR-021
    /// L.12, slice A11.1): the entries come from `snapshot`, the consistent copy the primitive took
    /// before its first send, never from the class's dictionary, which an installer may change
    /// between two steps. The dictionary has room for all of them from the start (ADR-039 D; slice
    /// WS-M1): the copy follows the slots of a hashed dictionary, the order of the hashes' low bits,
    /// and a table that grows while it is filled in that order takes its entries in one run beside
    /// one another, each probe as long as the run.
    #[allow(clippy::too_many_arguments)]
    fn step_build_dictionary<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        mut dictionary: Oop,
        snapshot: Oop,
        cursor: usize,
        count: usize,
    ) -> Step {
        let answer = pop_operand(process, index);
        if dictionary.is_null() {
            match answer {
                None => {
                    let Some(dict_class) =
                        self.global_class_object(heap, global_names::IDENTITY_DICTIONARY)
                    else {
                        return self.native_fail_into_body(heap, process, index, Marker::None);
                    };
                    let new_sized = match require(self.selectors.new_sized, "new:") {
                        Ok(s) => s,
                        Err(e) => return Step::Error(e),
                    };
                    process.stack.push(dict_class);
                    process.stack.push(small(count as i64));
                    return self.send_in::<M>(heap, process, new_sized, 1, None);
                }
                Some(d) => dictionary = d,
            }
        }
        if cursor >= count {
            return self.return_from_top(heap, process, dictionary);
        }
        process.frames[index].kind = FrameKind::Native(NativeKind::BuildDictionary {
            dictionary,
            snapshot,
            cursor: cursor as u32 + 1,
            count: count as u32,
        });
        let (selector, method) = match (
            rt_slot(heap, snapshot, 2 * cursor),
            rt_slot(heap, snapshot, 2 * cursor + 1),
        ) {
            (Ok(s), Ok(m)) => (s, m),
            _ => return Step::Error(VmError::Layout("method dictionary entry")),
        };
        let at_put = match require(self.selectors.at_put, "at:put:") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        process.stack.push(dictionary);
        process.stack.push(selector);
        process.stack.push(method);
        self.send_in::<M>(heap, process, at_put, 2, None)
    }

    /// A non-local return of `value` to `home`, a live home activation of this process, begins (§5.4).
    /// A cleanup of a cancellation, of a scope's abortive exit or of a failure that ends a body is as
    /// far as it goes (§8.3, §18.4, §10.8; ADR-003's amendments of slices WS-CX and NF1). One whose
    /// home lies below it is not performed — it would commit the scope, or lose the failure —: it is
    /// turned to the frame that continues the cleanup, which `complete_unwind` ends there. What it
    /// meets above — a cleanup inside the cleanup, a scope or a transaction it opened — acts first, as
    /// for every transfer: such a transaction commits. The mask is up in every such cleanup, so an
    /// unmasked process has none. `Process::return_stops_at` knows the one that is performed all the
    /// same, by a handler from outside a failing scope. A completion meets no such test: it finds its
    /// handler only where the handler has not ended (`Process::find_handler`), in the cleanup or beyond
    /// the scope's boundary, and then it replaces the exit and discards the scope in its place.
    pub(crate) fn begin_return(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        home: FrameRef,
        value: Oop,
    ) -> Step {
        let stops = match process.live_index(home) {
            Some(floor) if process.cancel.mask_depth != 0 => process.return_stops_at(floor),
            _ => None,
        };
        let pending = match stops {
            Some(running) => Pending::Return {
                home: process.frame_ref(running),
                value: self.nil,
            },
            None => Pending::Return { home, value },
        };
        self.unwind(heap, process, pending)
    }

    /// A non-local return to `home`, a home activation that has returned or is another process's:
    /// `CannotReturn` (§5.4) — but for one that leaves a cleanup of an exit
    /// ([`begin_return`](Self::begin_return)), which is not performed whatever its home, its validity
    /// not examined: the cleanup ends and the exit goes on (§8.3, §18.4). It leaves the cleanup
    /// unless its home was entered while the cleanup ran, by this process.
    pub(crate) fn invalid_return(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        home: Oop,
    ) -> Step {
        if process.cancel.mask_depth != 0
            && let Some(running) = process.return_stops_at(0)
        {
            let inside = match self.home_generation(heap, process, home) {
                Ok(generation) => {
                    generation.is_some_and(|entered| entered > process.frames[running].generation)
                }
                Err(e) => return Step::Error(e),
            };
            if !inside {
                let home = process.frame_ref(running);
                let value = self.nil;
                return self.unwind(heap, process, Pending::Return { home, value });
            }
        }
        self.cannot_return(heap, process, FaultCompletion::BlockReturn)
    }

    /// Signals `CannotReturn` (§5.4) from the current point.
    pub(crate) fn cannot_return(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        completion: FaultCompletion,
    ) -> Step {
        self.signal_well_known(
            heap,
            process,
            well_known_classes::CANNOT_RETURN,
            "non-local return from a dead or foreign home activation",
            completion,
        )
    }

    /// Turns a barrier fault into the corresponding Smalltalk exception.
    pub(crate) fn raise_fault(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        fault: AccessFault,
        completion: FaultCompletion,
    ) -> Step {
        // ADR-022 B.2, C.4 (slice WS-L1.1): inside a speculative attempt nothing is signalled — a
        // guard ends it as `Guard`, every other fault, an exception the inline send would signal,
        // as `Exception` (§25.4: no handler ever runs inside an attempt).
        if process.kind.is_shell() {
            let cause = if fault == AccessFault::Guard {
                mt_process::DropCause::Guard
            } else {
                mt_process::DropCause::Exception
            };
            return self.level0_drop(heap, process, cause);
        }
        // ADR-028 B.5 (slice WS-L2.1): inside broader Level 0's chain a refusal meant for a
        // transaction and a conflict are barriers, never signalled — a primitive's are noted for
        // its send to resolve the chain (the bytecodes' are resolved before they get here).
        if matches!(
            fault,
            AccessFault::TransactionEffect(_) | AccessFault::Conflict(_)
        ) && process.txn.is_none()
            && process.level0_chain_open()
        {
            return self.level0_chain_barrier_in_primitive(heap, process);
        }
        let (position, message) = match fault {
            AccessFault::Ownership => (
                well_known_classes::OWNERSHIP_ERROR,
                "no authority to access the protected contents",
            ),
            AccessFault::Immutable => (
                well_known_classes::IMMUTABLE_ERROR,
                "write to a completed value or read-only object",
            ),
            AccessFault::NoSuchSlot => {
                (well_known_classes::SUBSCRIPT_OUT_OF_BOUNDS, "no such slot")
            }
            // ADR-011 E.3: a region-0 store of a value that may not be shared.
            AccessFault::Boundary(violation) => {
                (well_known_classes::BOUNDARY_VIOLATION, violation.describe())
            }
            // ADR-019 I.1: authority present but suspended by a live ordinary grant, an
            // `OwnershipError` every handler of that class receives (F-34.3-215). Nothing answers
            // it before WS-A9.1.
            AccessFault::Suspended => (
                well_known_classes::ACCESS_SUSPENDED,
                "a live grant suspends this access",
            ),
            // ADR-019 R: a staged limitation of an attempt's mode, refused before effect.
            AccessFault::TransactionEffect(message) => {
                return self
                    .signal_named(
                        heap,
                        process,
                        global_names::TRANSACTION_EFFECT_ERROR,
                        message,
                        completion,
                    )
                    .unwrap_or(Step::Error(VmError::MissingClass("TransactionEffectError")));
            }
            // ADR-019 B.6, B.9 (WS-T1.2): an attempt's access that could not be made consistent
            // retries the attempt — internal conflict recovery, never a signal, so no handler,
            // `ensure:` block or default action of the discarded attempt runs (§16.5) — instead
            // of re-executing the access as a refill would.
            // ADR-020 E.1–E.3, F.6 (slice WS-F4.1): which conflict it was decides a family
            // member's recovery — a re-execution, a doom, an exhaustion — and an outer attempt's
            // exhaustion, which never retries.
            AccessFault::Conflict(conflict) => {
                return self.retry_attempt_for(
                    heap,
                    process,
                    mt_process::RetryWait::None,
                    Some(conflict),
                );
            }
            // ADR-019 F.3 (WS-A9.3): a transaction-local exclusion is no fault and is never
            // signalled (§4.16.6) — the barrier answers it to a bytecode as `Denied::Wait`, whose
            // arm parks the instruction, and a primitive's `fault` parks its send —, so none
            // reaches here.
            AccessFault::Coordinate(_) => {
                return Step::Error(VmError::Layout(
                    "a transaction-local coordination reached raise_fault (ADR-019 F.3: it waits, it is never signalled)",
                ));
            }
            // ADR-020 J.3 (slice WS-F4.2): a candidate's wait for its turn is no fault either — a
            // bytecode parks it under a `ReExecute` frame, a primitive through its `Resend` frame.
            AccessFault::Turn => {
                return Step::Error(VmError::Layout(
                    "a candidate's wait for its turn reached raise_fault (ADR-020 J.3: it waits, it is never signalled)",
                ));
            }
            // §16.8.2: a write that a transaction's pause holds back waits as these two do.
            AccessFault::HeldBack(_) => {
                return Step::Error(VmError::Layout(
                    "a write that a transaction holds back reached raise_fault (it waits, it is never signalled)",
                ));
            }
            // ADR-022 C.4: a speculative attempt's guard is never signalled either — the shell's
            // drop above ends the attempt; outside a shell a guard is a defect.
            AccessFault::Guard => {
                return Step::Error(VmError::Layout(
                    "a speculative attempt's guard reached raise_fault outside a speculative attempt (ADR-022 C.4)",
                ));
            }
        };
        self.signal_well_known(heap, process, position, message, completion)
    }

    /// Signals an instance of well-known class `position` with `message`; the resumption value
    /// (if any) is handled by `completion`.
    pub fn signal_well_known(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        message: &str,
        completion: FaultCompletion,
    ) -> Step {
        let class = match self.require_class(position) {
            Ok(c) => c,
            Err(e) => return Step::Error(e),
        };
        self.signal_class(heap, process, class, message, completion)
    }

    /// Signals an instance of the global class `name`, or `None` when the image has no such
    /// class (the caller then falls back to a primitive failure).
    pub fn signal_named(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        name: &str,
        message: &str,
        completion: FaultCompletion,
    ) -> Option<Step> {
        let class = self.global_class(heap, name)?;
        Some(self.signal_class(heap, process, class, message, completion))
    }

    fn signal_class(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        message: &str,
        completion: FaultCompletion,
    ) -> Step {
        // ADR-029 A.2 (`level0-bound`): a signal sets `g` on every activation on the side stack.
        #[cfg(feature = "level0-bound")]
        crate::level0_bound::guard_event();
        // ADR-022 B.2 (slice WS-L1.1): a signal inside a speculative attempt drops it before the
        // exception exists; the inline send signals it at its position.
        if process.kind.is_shell() {
            return self.level0_drop(heap, process, mt_process::DropCause::Exception);
        }
        let nil = self.nil;
        process.push_native_fresh(NativeKind::AfterFault(completion), Marker::None, nil);
        let exception = match self.new_exception(heap, process, class, message) {
            Ok(e) => e,
            Err(e) => return Step::Error(e),
        };
        process.stack.push(exception);
        let signal = match require(self.selectors.signal, "signal") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        self.send(heap, process, signal, 0, None)
    }

    /// Signals an existing `exception` object from a primitive (the delivery of a reconstructed
    /// or wrapped failure, ADR-011 F.3): pushes the `AfterFault(completion)` continuation over a
    /// `nil` receiver and sends `signal` to the exception, exactly as `signal_well_known` does
    /// for a fresh one. The caller has dropped the primitive's receiver and arguments.
    pub fn signal_existing(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        completion: FaultCompletion,
    ) -> Step {
        self.signal_above(heap, process, NativeKind::AfterFault(completion), exception)
    }

    /// Pushes the continuation `below` over a `nil` receiver and sends `signal` to `exception`. A
    /// speculative execution signals nothing: it is dropped (ADR-022 C.4).
    fn signal_above(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        below: NativeKind,
        exception: Oop,
    ) -> Step {
        if process.kind.is_shell() {
            return self.level0_drop(heap, process, mt_process::DropCause::Exception);
        }
        let nil = self.nil;
        process.push_native_fresh(below, Marker::None, nil);
        process.stack.push(exception);
        let signal = match require(self.selectors.signal, "signal") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        self.send(heap, process, signal, 0, None)
    }

    /// Signals `failure`, the reconstruction of an exception that crossed a transaction's or a
    /// layer's boundary, at the operation's send. Where `forwarder` forwarded it from inside, its
    /// search goes on below that handler (§18.5): those it established around the transaction are
    /// not asked.
    pub(crate) fn signal_crossed(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failure: Oop,
        forwarder: Option<Forwarder>,
    ) -> Step {
        // The transaction's reservation, unless this delivery has spent it. In a transaction it is that
        // one's, which goes on.
        let reserved = if process.attempt.is_none() {
            std::mem::replace(&mut process.reserved_failure, Oop::NULL)
        } else {
            Oop::NULL
        };
        let below = match forwarder {
            Some(Forwarder { handler, pass }) => NativeKind::Forwarded {
                exception: failure,
                handler,
                pass,
                lost: false,
                reserved,
            },
            None => {
                self.replace_cancellation(process, failure);
                NativeKind::Crossed {
                    exception: failure,
                    lost: false,
                    reserved,
                }
            }
        };
        self.signal_above(heap, process, below, failure)
    }

    /// Signals `failure`, which a structured operation or a transaction's boundary delivers to the
    /// process that invoked it (§8.9, §18.2), at the operation's send. While the process's own
    /// cancellation is under way there, and not one of its cleanups, `failure` replaces the
    /// cancellation's outcome and not the transfer: no handler the process has established
    /// receives it, and once its default action has run the remaining cleanups do
    /// (`Process::continue_cancellation`).
    pub(crate) fn signal_failure(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failure: Oop,
    ) -> Step {
        self.replace_cancellation(process, failure);
        self.signal_existing(heap, process, failure, FaultCompletion::PushValue)
    }

    /// The outcome of the cancellation that is under way, if one is, becomes `failure`
    /// ([`signal_failure`](Self::signal_failure)).
    fn replace_cancellation(&self, process: &mut Process, failure: Oop) {
        if process.is_cancelling() {
            process.continue_cancellation(failure, self.nil);
        }
    }

    /// A fresh instance of exception `class` whose `messageText` is `message`, in the process's
    /// home region whatever allocation domain is selected: an exception the runtime signals is an
    /// object it creates for the execution itself (ADR-018 C.2), so a quota spent under a lease
    /// never keeps the runtime from signalling `ResourceExhausted` (C.6).
    pub fn new_exception(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        message: &str,
    ) -> Result<Oop, VmError> {
        let text = self.new_string(heap, process, message)?;
        let mark = self.scratch.len();
        self.scratch.push(text);
        let exception = self.alloc_runtime_instance(heap, process, class, 0)?;
        let text = self.scratch[mark];
        self.scratch.truncate(mark);
        if heap.len(exception) > exception_object::PLACEHOLDER_MESSAGE_TEXT {
            rt_set_slot(
                heap,
                exception,
                exception_object::PLACEHOLDER_MESSAGE_TEXT,
                text,
            )?;
        }
        Ok(exception)
    }

    /// Allocates an instance of `class` from its class record (format, branch, named slots)
    /// with `indexed` further elements. Under `mt_heap::ByFlag`'s form, testing the switch
    /// (`Interpreter::alloc`); `basicNew` and `basicNew:` allocate in their mode's form
    /// (`alloc_instance_as`).
    pub fn alloc_instance(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        indexed: usize,
        tag: mt_core::Tag,
    ) -> Result<Oop, VmError> {
        let request = Self::instance_request(heap, class, indexed, tag)?;
        self.alloc(heap, process, request)
    }

    /// [`alloc_instance`](Self::alloc_instance) in the off twins' form, `mt_heap::Unengaged`
    /// (ADR-037 F.3; slice WS-Y4, the review RV-Y3's F7): the global path with no test of the
    /// switch — the function `alloc_instance` was before it, public under the name of its form
    /// as WS-Y2's `materialise_unengaged`, so that `basicNew::<Plain>`'s listing is main's.
    #[doc(hidden)]
    pub fn alloc_instance_unengaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        indexed: usize,
        tag: mt_core::Tag,
    ) -> Result<Oop, VmError> {
        // The request built in place, as before the switch (not through `instance_request`,
        // whose answer by value compiles to other stores): the listing is main's.
        let record = heap
            .classes()
            .get(class)
            .ok_or(VmError::Layout("class record"))?;
        let request = mt_heap::AllocRequest {
            class,
            format: record.format,
            branch: record.branch,
            tag,
            len: record.instance_size as usize + indexed,
            alloc_class: mt_core::AllocationClass::Application,
            runtime: false,
            outside_attempt: false,
        };
        self.alloc_unengaged(heap, process, request)
    }

    /// [`alloc_instance`](Self::alloc_instance) in form `F` (ADR-037 F.3; slice WS-Y4): the
    /// mode's form of `basicNew` and `basicNew:` — `Unengaged` the global path with no test
    /// ([`alloc_instance_unengaged`](Self::alloc_instance_unengaged)), `Engaged` the local route
    /// with none, `ByFlag` [`alloc_instance`](Self::alloc_instance).
    #[inline(always)]
    pub(crate) fn alloc_instance_as<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        indexed: usize,
        tag: mt_core::Tag,
    ) -> Result<Oop, VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => {
                self.alloc_instance_unengaged(heap, process, class, indexed, tag)
            }
            mt_heap::LocalForm::On => {
                let request = Self::instance_request(heap, class, indexed, tag)?;
                self.alloc_low_latency(heap, process, request)
            }
            mt_heap::LocalForm::Flag => self.alloc_instance(heap, process, class, indexed, tag),
        }
    }

    /// The request of an instance of `class` with `indexed` further elements, from its class
    /// record.
    #[inline(always)]
    fn instance_request(
        heap: &Heap,
        class: ClassIndex,
        indexed: usize,
        tag: mt_core::Tag,
    ) -> Result<mt_heap::AllocRequest, VmError> {
        let record = heap
            .classes()
            .get(class)
            .ok_or(VmError::Layout("class record"))?;
        Ok(mt_heap::AllocRequest {
            class,
            format: record.format,
            branch: record.branch,
            tag,
            len: record.instance_size as usize + indexed,
            alloc_class: mt_core::AllocationClass::Application,
            runtime: false,
            outside_attempt: false,
        })
    }

    /// As [`alloc_instance`](Self::alloc_instance) for an object the runtime creates for the
    /// execution itself (ADR-018 C.2, A9.1): with [`Interpreter::runtime_tag`]'s tag, never
    /// charged to an allocation lease's quota.
    pub fn alloc_runtime_instance(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: ClassIndex,
        indexed: usize,
    ) -> Result<Oop, VmError> {
        let tag = self.runtime_tag(process)?;
        let record = heap
            .classes()
            .get(class)
            .ok_or(VmError::Layout("class record"))?;
        let request = mt_heap::AllocRequest {
            class,
            format: record.format,
            branch: record.branch,
            tag,
            len: record.instance_size as usize + indexed,
            alloc_class: mt_core::AllocationClass::Application,
            runtime: true,
            outside_attempt: false,
        };
        self.alloc(heap, process, request)
    }

    /// `unhandledException`: the offer point of the process body, or of the transaction whose code
    /// asks for it (§19.12.4); then [`end_unhandled`](Self::end_unhandled).
    pub(crate) fn unhandled(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
    ) -> Step {
        // §19.12.4: the plans of the scopes that a `Warning` or a `Notification` would leave are asked
        // here, where no handler has taken it and its default action does not go on.
        if self.has_quiet_default(heap, exception)
            && let Some(signal) = process.signal_of(exception)
            && let Some(step) = self.ask_scopes_below(heap, process, exception, signal)
        {
            return step;
        }
        let failed = match self.offer_point(heap, process, exception) {
            Ok(failed) => failed,
            Err(step) => return step,
        };
        self.end_signal(heap, process, failed)
    }

    /// The signal of `failed`, whose offer point is over without an answer, ends the block that it was
    /// about to leave (§19.12.4). On top is the frame of its search where that is the body of a task
    /// scope: a failure of its own follows, and the process, which goes on with that, reports nothing
    /// (§10.8). Else it is the activation of its default action, and the process ends.
    ///
    /// An offer that nobody was asked about is described here, as one that is posted has been: before a
    /// cleanup block runs that can give the exception's storage back (§19.11.5: "A lapsed offer that the
    /// signal made before keeps its failure summary"). What a transaction offers is described at its
    /// boundary, for whose recipient it is, and no lease is returned on the way there (§4.16.1).
    pub(crate) fn end_signal(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Step {
        let failed = if (process.frames.iter()).any(|f| f.marker == Marker::AbortBoundary) {
            failed
        } else {
            match self.offer_lapsed_with_body(heap, process, failed) {
                Ok(failed) => failed,
                Err(e) => return Step::Error(e),
            }
        };
        let searching = |f: &mt_process::Frame| {
            matches!(f.kind, FrameKind::Native(NativeKind::HandlerSearch { exception, .. })
                if exception == failed.exception)
        };
        if process.frames.last().is_some_and(searching) {
            let failure = self.begin_failure(process, failed);
            return self.unwind(heap, process, failure);
        }
        self.end_unhandled(heap, process, failed)
    }

    /// A failure begins to unwind: nobody has handled `failed`, and its offer point is over. That is
    /// where the body fails that it ends, of a task scope or of the process (§10.8, §5.4), whatever the
    /// unwinding meets first: a cleanup, the exit of an operation or the scope's own. So the children
    /// are asked to end here, and nowhere on the way. A failure that takes the place of this one is a
    /// signal of its own and comes here in its turn. Answers the transfer.
    fn begin_failure(&self, process: &Process, failed: Failed) -> Pending {
        self.cancel_failing_body(process);
        Pending::Terminate(Termination::Unhandled(failed))
    }

    /// Reports the unhandled exception through the host and terminates the process after its cleanups
    /// (§8.3).
    pub(crate) fn end_unhandled(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Step {
        let report = self.describe_exception(heap, process, failed.exception);
        // The report may wait for its reader: the exception, and what was offered with it, are held
        // in the scratch meanwhile.
        let mark = self.scratch.len();
        self.scratch.extend([failed.exception, failed.offer]);
        self.in_host(heap, process, |host| {
            host.report_unhandled(&report);
        });
        let failed = Failed {
            exception: self.scratch[mark],
            offer: self.scratch[mark + 1],
        };
        self.scratch.truncate(mark);
        let pending = self.begin_failure(process, failed);
        if std::mem::take(&mut self.yield_requested) {
            // §16.8.2: a transaction runs alone since the report. The unwinding, which may return
            // grants, begins with the process's next step.
            process.unwind_next(pending, self.nil);
            return Step::Yield;
        }
        self.unwind(heap, process, pending)
    }

    /// The report of an exception that nobody in `process` handled, for whoever runs the program: how the
    /// process ends (`Ending`), `ClassName: messageText`, who receives the error where somebody does,
    /// and the logical stack of the process, of more than a thousand activations the innermost hundred
    /// and the outermost twenty, and how many lie between.
    ///
    /// It shows of the program's objects what `process` may read now (§4.15.4): since the default action
    /// asked for the exception, what was offered with it has been described, and a loan can have begun over
    /// it. The text is told where it is a completed one, as that of a restart is (§19.12.2): nobody can
    /// change it. Any other could be somebody else's by now, and the report has the class alone.
    pub fn describe_exception(&self, heap: &Heap, process: &mut Process, exception: Oop) -> String {
        let ending = self.ending_of(heap, process);
        let mut out = String::from(ending.beginning());
        out.push_str(&self.class_name_of(heap, exception));
        if let Some(text) = self.text_of_exception(heap, process, exception) {
            out.push_str(": ");
            out.push_str(&text);
        }
        if let Some(receiver) = ending.receiver() {
            out.push_str("\n  ");
            out.push_str(receiver);
        }
        // A recursion can have millions of activations, of which the first and the last tell what matters.
        const WHOLE: usize = 1000;
        const INNERMOST: usize = 100;
        const OUTERMOST: usize = 20;
        let shown = process.frames.iter().filter(|f| !f.is_native()).count();
        let left_out = if shown > WHOLE {
            INNERMOST..shown - OUTERMOST
        } else {
            0..0
        };
        let activations = process.frames.iter().rev().filter(|f| !f.is_native());
        for (at, f) in activations.enumerate() {
            if left_out.contains(&at) {
                if at == left_out.start {
                    out.push_str(&format!("\n  … {} more …", left_out.len()));
                }
                continue;
            }
            out.push_str("\n  ");
            out.push_str(&self.class_name_of(heap, f.receiver));
            out.push_str(">>");
            out.push_str(&self.code_name(heap, f.code));
        }
        out
    }

    /// The text of `exception` that a report may show: the signaller's (`messageText`), else the one that
    /// four classes of the kernel make from a field of theirs, as their `description` does. No method runs
    /// for it, of the kernel's or of the program's: the process is ending, and what it called could fail or
    /// wait. So the report of an exception whose class makes its text itself has the class alone.
    pub(crate) fn text_of_exception(
        &self,
        heap: &Heap,
        process: &mut Process,
        exception: Oop,
    ) -> Option<String> {
        let mut readable = |oop: Oop| {
            let read = mt_authority::Access::Read;
            crate::local_grants::resolve_at_once(self, heap, process, oop, read).is_ok()
        };
        if !exception.is_reference() || !readable(exception) || !heap.format(exception).holds_oops()
        {
            return None;
        }
        // The slot of an exception's own, or of the first or the third field of its class.
        let slot = |at: usize| (heap.len(exception) > at).then(|| heap.slot(exception, at));
        let text = slot(exception_object::PLACEHOLDER_MESSAGE_TEXT)?;
        if crate::declarations::is_report(self, heap, text) {
            return Some(String::from_utf8_lossy(heap.bytes(text)).into_owned());
        }
        if text != self.nil {
            return None;
        }
        let first = mt_core::layout::exception_object::SLOT_COUNT;
        let class = self.class_of(heap, exception).ok()?;
        let is = |name: &str| self.global_class_object(heap, name) == Some(class);
        if is("ZeroDivide") {
            Some("division by zero".to_string())
        } else if is("MessageNotUnderstood") {
            // `message`, `receiver` and `selector`.
            let selector = slot(first + 2)?;
            crate::declarations::is_text(self, heap, selector).then(|| {
                let selector = String::from_utf8_lossy(heap.bytes(selector));
                format!("Message not understood: {selector}")
            })
        } else if is("KeyNotFound") {
            Some(format!(
                "key not found: {}",
                self.brief_print_string(heap, slot(first)?, readable)
            ))
        } else if is("SubscriptOutOfBounds") {
            Some(format!(
                "subscript out of bounds: {}",
                self.brief_print_string(heap, slot(first)?, readable)
            ))
        } else {
            None
        }
    }

    /// `oop` as its `printString` has it, for an Integer, a Character, a String, a Symbol, nil and the
    /// Booleans; for anything else, and for what is not `readable`, its class with an article. No method
    /// runs.
    fn brief_print_string(
        &self,
        heap: &Heap,
        oop: Oop,
        mut readable: impl FnMut(Oop) -> bool,
    ) -> String {
        if let Some(number) = oop.small_integer_value() {
            return number.to_string();
        }
        if let Some(character) = oop.character_value().and_then(char::from_u32) {
            return format!("${character}");
        }
        for (constant, name) in [
            (self.nil, "nil"),
            (self.true_object(), "true"),
            (self.false_object(), "false"),
        ] {
            if oop == constant {
                return name.to_string();
            }
        }
        if crate::declarations::is_text(self, heap, oop) && readable(oop) {
            let text = String::from_utf8_lossy(heap.bytes(oop)).replace('\'', "''");
            let symbol = self.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL);
            let plain = text
                .chars()
                .all(|c| c.is_alphanumeric() || c == ':' || c == '_')
                && !text.is_empty();
            return match (symbol, plain) {
                (true, true) => format!("#{text}"),
                (true, false) => format!("#'{text}'"),
                (false, _) => format!("'{text}'"),
            };
        }
        let class = self.class_name_of(heap, oop);
        let article = if class.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        format!("{article} {class}")
    }

    /// How `process` ends that ends by an exception now, as its report may tell it at this moment: nobody
    /// has received the outcome yet, and nobody knows whether who does will handle the error.
    fn ending_of(&self, heap: &Heap, process: &Process) -> Ending {
        // The program's own process, which its command waits for, has a future's record as well.
        if process.hosted {
            return Ending::Unhandled;
        }
        if let Some(turn) = process.turn {
            // Of a one-way message, and of the turn that makes a spawned actor, nobody asks for the outcome.
            return match turn.kind {
                MessageKind::Request => Ending::Request,
                MessageKind::Init if turn.observed => Ending::Initialization,
                MessageKind::Send | MessageKind::Init => Ending::Unhandled,
            };
        }
        if process.invocation.is_some() {
            return Ending::Invocation;
        }
        let Some(child) = process.child else {
            return Ending::Unhandled;
        };
        if self.ledger.fork_of(child).is_some() {
            return Ending::Fork;
        }
        let kind = (self.ledger.with_child(child, |record| record.handle))
            .and_then(|handle| rt_slot(heap, handle, future_object::KIND).ok());
        match kind {
            Some(kind) if kind == self.outcome_symbols.future => Ending::Future,
            Some(kind) if kind == self.outcome_symbols.task => Ending::Task,
            _ => Ending::Unhandled,
        }
    }

    /// The name of `oop`'s class, for diagnostics; of a class itself `Account class`.
    pub fn class_name_of(&self, heap: &Heap, oop: Oop) -> String {
        let name = |class: Oop| {
            rt_slot(heap, class, class_object::NAME)
                .and_then(|n| rt_bytes(heap, n).map(|b| String::from_utf8_lossy(b).into_owned()))
        };
        self.class_of(heap, oop)
            .and_then(|class| {
                name(class).or_else(|_| {
                    // A metaclass has no name: its one instance has it.
                    rt_slot(heap, class, class_object::THIS_CLASS)
                        .and_then(name)
                        .map(|name| format!("{name} class"))
                })
            })
            .unwrap_or_else(|_| "?".to_string())
    }

    /// Whether `code`, a method or a block, is the kernel's (`reshaping::is_kernel_package`), for
    /// diagnostics: by the package that an extension's category names (`*Package`), else by that of its
    /// class. Evaluated source (`DoIt`) is the program's, and so are the kernel's own tests.
    pub(crate) fn is_kernel_code(&self, heap: &Heap, code: Oop) -> bool {
        let text = |oop: Oop| {
            let bytes = rt_bytes(heap, oop).ok()?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        };
        let package = || {
            let home =
                if self.is_instance_of_well_known(heap, code, well_known_classes::COMPILED_BLOCK) {
                    rt_slot(heap, code, mt_bytecode::layout::block::HOME_METHOD).ok()?
                } else {
                    code
                };
            let of_method = |at: usize| rt_slot(heap, home, at).ok();
            if text(of_method(mt_bytecode::layout::method::SELECTOR)?)? == "DoIt" {
                return None;
            }
            let category = of_method(mt_bytecode::layout::method::CATEGORY).and_then(text);
            if let Some(package) = category.and_then(|c| c.strip_prefix('*').map(str::to_owned)) {
                return Some(package);
            }
            let class = of_method(mt_bytecode::layout::method::CLASS)?;
            let class = match rt_slot(heap, class, class_object::THIS_CLASS).ok()? {
                this if this.is_reference() && this != self.nil => this,
                _ => class,
            };
            text(rt_slot(heap, class, class_object::PACKAGE).ok()?)
        };
        package().is_some_and(|package| {
            crate::reshaping::is_kernel_package(&package) && !package.ends_with("-Tests")
        })
    }

    /// The selector of a method (or `[]` for a block), for diagnostics.
    pub fn code_name(&self, heap: &Heap, code: Oop) -> String {
        if self.is_instance_of_well_known(heap, code, well_known_classes::COMPILED_BLOCK) {
            return "[]".to_string();
        }
        rt_slot(heap, code, mt_bytecode::layout::method::SELECTOR)
            .and_then(|s| rt_bytes(heap, s).map(|b| String::from_utf8_lossy(b).into_owned()))
            .unwrap_or_else(|_| "?".to_string())
    }
}
