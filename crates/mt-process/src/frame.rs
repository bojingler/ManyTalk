//! Frames of the logical stack (ADR-003 "Continuation"): method and block activations, native
//! continuation frames of primitives, markers, and the pending control transfer an unwind
//! carries.

use mt_core::{AccessWaitIdx, AttemptId, LeaseIdx, OfferIdx, Oop, ScopeIdx, Stack};

use crate::attempt::RetryWait;

/// One incarnation of one frame slot of one process: the `ContextRef` of ADR-003 without the
/// pid (a reference never leaves its process except inside a heap `Context`, which records the
/// process object). A stale `generation` means the frame has returned. The default, index 0 at
/// generation 0, denotes no frame (every push stamps a generation of at least 1): what a free
/// slot of a Level 0 attempt table records (`level0::Level0Issue`, ADR-022 C.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameRef {
    /// Index into the process's frame stack.
    pub index: u32,
    /// Generation stamp of the frame at that index when the reference was taken.
    pub generation: u64,
}

/// What kind of activation a frame is.
///
/// A defined tag-and-payload layout, `#[repr(C, u8)]` (ADR-036 B.10; ADR-003's amendment of slice
/// WS-J1a): the tag byte first — `Method` 0, `Block` 1, `Native` 2 ([`FrameKind::METHOD_TAG`],
/// [`FrameKind::BLOCK_TAG`], [`FrameKind::NATIVE_TAG`]) —, which compiled code tests, then the
/// payload, a native frame's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, u8)]
pub enum FrameKind {
    /// A method activation (`code` is a `CompiledMethod`).
    Method,
    /// A block activation (`code` is a `CompiledBlock`, `closure` the `BlockClosure`).
    Block,
    /// A native continuation frame: the remaining work of a primitive that re-entered
    /// Smalltalk, stepped by the interpreter when it is on top.
    Native(NativeKind),
}

/// Frame markers (ADR-003). `Unwind` and `Handler` are set on the activations of methods whose
/// primitive is `unwindMarker` / `handlerMarker` (`ensure:`, `ifCurtailed:`, `on:do:`), and
/// `Restart` on those of `restartMarker`'s, the establishments of §5.5 (ADR-040 A), `Governed` on
/// those of `planMarker`'s, the blocks that an answer plan governs (ADR-041 E), and `Delivery` on those
/// of `deliveryMarker`'s, the handling of an offer (ADR-041 J);
/// `RuntimeCleanup` marks native frames with a bounded, non-allocating hook that runs when the
/// frame is discarded; `AbortBoundary` makes handler search interceptable (§18.2, M5; from M6
/// also a layer's `NestedBoundary` and a member's `ChildBoundary`, ADR-020 A.2);
/// `ScopeBoundary` marks a task scope's exit frame (ADR-018 E.6); `MaskedCleanup`,
/// `CancellationCleanup` and `AbortCleanup` mark who runs a cleanup and for what (ADR-003's
/// amendments of slices WS-EN, WS-CX and NF1).
///
/// `#[repr(C, u8)]` (ADR-036 B.10; ADR-003's amendment of slice WS-J1a): the tag byte first,
/// `None` 0 ([`Marker::NONE_TAG`]), which compiled code tests, then a byte of payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, u8)]
pub enum Marker {
    /// No marker.
    None,
    /// An `ensure:` / `ifCurtailed:` activation; `done` once the unwinder has started its cleanup,
    /// so it never runs twice. An activation whose protected block completed is
    /// [`Marker::MaskedCleanup`] instead.
    Unwind {
        /// Whether the cleanup block must no longer be run by the unwinder.
        done: bool,
    },
    /// An `on:do:` activation; `active` while its handler block runs (such a frame is skipped by
    /// handler search).
    Handler {
        /// Whether the handler block is currently running.
        active: bool,
    },
    /// A native frame whose discard runs a runtime hook (`Process::run_drop_hook`).
    RuntimeCleanup,
    /// A transaction's abort boundary (§18.2; ADR-019 B.4, L.1): the
    /// [`NativeKind::AtomicBoundary`] frame below the `Transaction atomic:` block while its
    /// attempt is open — from the entry to the commit or the rollback. Handler search ends the
    /// in-scope search here, and the unwinder hands the frame the transfers that leave the
    /// attempt (WS-T1.1).
    AbortBoundary,
    /// A task scope's boundary (ADR-018 E.6, A.4): the [`NativeKind::ScopeExit`] frame below a
    /// `TaskScope run:` block while the body runs. The unwinder stops here as at an `ensure:`
    /// activation — never discarding the frame with a bounded hook, because the exit waits and
    /// may allocate — and hands it the pending transfer; handler search for an `Error` does not
    /// continue below it. Once the exit begins the frame is marked `RuntimeCleanup`.
    ScopeBoundary,
    /// An `ensure:` / `ifCurtailed:` activation whose protected block completed normally: its own
    /// body runs the cleanup from here on, so the unwinder must not, and the frame holds the
    /// cancellation mask until it leaves the stack (§8.3, §8.5; slice WS-EN). Set by
    /// [`Process::protected_block_returned`](crate::Process::protected_block_returned), the mask
    /// released by [`Process::run_drop_hook`](crate::Process::run_drop_hook).
    MaskedCleanup,
    /// The [`NativeKind::UnwindContinue`] frame of a cleanup that an accepted cancellation runs,
    /// or the failure of such a cleanup that nothing handled (§8.3, §8.5; slice WS-CX). Every
    /// handler below it has ended (§8.3; slice NF1):
    /// [`Process::live_frames_below`](crate::Process::live_frames_below), which every search walks,
    /// ends here. No non-local return goes past it:
    /// one whose home lies below ends the cleanup, and the frame's own termination goes on
    /// (`Interpreter::unwind`). Set by [`Process::arm_cleanup`](crate::Process::arm_cleanup) and
    /// [`Process::continue_cancellation`](crate::Process::continue_cancellation). So is the exit frame
    /// of a collection or a reduction marked that the transfer leaves through the handler of an offer
    /// ([`Process::cleanup_mark`](crate::Process::cleanup_mark)).
    CancellationCleanup,
    /// The [`NativeKind::UnwindContinue`] frame of a cleanup that the abortive exit of a
    /// transaction or of an `atomicNested:` layer runs, whether a failure or the completion of a
    /// handler beyond the boundary leaves it (§18.4, §18.5; slice NF1): what is true below a
    /// [`Marker::CancellationCleanup`] is true here down to the scope's boundary, the innermost
    /// [`Marker::AbortBoundary`] frame below. The handlers beyond that boundary stay active. Set by
    /// [`Process::arm_cleanup`](crate::Process::arm_cleanup).
    AbortCleanup,
    /// The activation that establishes a restart (§5.5.2; ADR-040 A), its name, report text, offer
    /// declaration and block the argument slots 0 to 3. An invocation clears the marker as it
    /// evaluates the block there, so that the restart is no longer live.
    Restart,
    /// The activation of the body that runs because no handler accepted an exception, its receiver:
    /// of `signal`, `outer` or `pass`. The exception's signal lasts until it returns (§5.5.5;
    /// ADR-040 B).
    DefaultAction(RunsFor),
    /// The activation of a block that an answer plan governs (§19.12.6; ADR-041 E): the plan in its
    /// argument slot, the counts of its applied entries in the temporary after the arguments. The
    /// search for a handler asks the plan where it comes to the frame. Unlike a handler or a restart
    /// the plan does not end with an exit: a signal in a cleanup block has an offer point too
    /// ([`Process::live_frames_below`](crate::Process::live_frames_below)).
    Governed {
        /// Whether the block is the body of a process, whose plan is asked when the default action
        /// has given up, not by the search.
        body: bool,
    },
    /// The activation in which the supervising process handles a restart offer (§19.12.9; ADR-041
    /// J.2), the live offer its receiver: the offer condition is signalled above it. While it is
    /// live the offer is not delivered again ([`Process::handled_offers`](crate::Process::handled_offers)).
    Delivery,
    /// The [`NativeKind::UnwindContinue`] frame of a cleanup that a failure runs which nobody has
    /// handled and which ends the process or the body of a task scope (§5.4, §10.8), or that a
    /// transfer runs which leaves the scope in the place of such a failure: what is true
    /// below a [`Marker::CancellationCleanup`] is true here, for a scope's body down to its
    /// [`Marker::ScopeBoundary`]. Set by [`Process::arm_cleanup`](crate::Process::arm_cleanup), and
    /// for the exit frame of an operation as [`Marker::CancellationCleanup`] is.
    FailureCleanup,
}

/// What a runtime-raised fault completion does with the value a resumed exception answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultCompletion {
    /// The faulting bytecode was a read: push the resumption value as its result.
    PushValue,
    /// The faulting bytecode was a store or a boolean test: discard the value, continue.
    Discard,
    /// The faulting bytecode was a non-local return: return the value locally from the block.
    BlockReturn,
    /// No fault: a send of `~=` between two identity objects, which is the negation of the answer
    /// of `=` (§1.7.4). The frame lies below the send of `=`, whatever answers it — a method's
    /// return, a primitive, a parked send issued again, a resumed signal —, and pushes the
    /// negation; an answer that is neither `true` nor `false` signals an `Error` in the frame's
    /// place, in the sender of `~=` (`Interpreter::negated_equality`).
    Negate,
    /// No fault: the default action of an exception that has crossed a boundary (§18.2). The frame lies
    /// below the activation of `signal` that runs it and has the exception as its receiver, so a value
    /// comes back to it only where the action has returned. It notes the loss
    /// ([`Process::lose_crossed`](crate::Process::lose_crossed)) and pushes the value.
    LoseCrossed,
}

/// Why a process is terminated by an unwind to the bottom of its stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Termination {
    /// External cancellation was delivered (§8.3).
    Cancelled,
    /// An unhandled exception reached `defaultAction` (`unhandledException`), or the exception
    /// leaves a transaction's scope.
    Unhandled(Failed),
}

/// An exception that leaves a governed block — a process body, a transaction's scope — as its
/// failure, with what the block offered at the signal (§19.12.4; ADR-041 H.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    /// The exception; once a boundary has exported it, what the export left in its place.
    pub exception: Oop,
    /// `Oop::NULL` where nothing was offered. Else the record of the offered restarts, which the
    /// offer point made before any frame went (`mt_interp::offers`), or `true` for an offer that
    /// could not be recorded: the failure then says that one was omitted (§27.6.4).
    pub offer: Oop,
}

impl Failed {
    /// Visits the oops it holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.exception);
        visitor(&mut self.offer);
    }
}

/// A failure without an offer.
impl From<Oop> for Failed {
    fn from(exception: Oop) -> Failed {
        Failed {
            exception,
            offer: Oop::NULL,
        }
    }
}

/// The control transfer an unwind completes once every intervening cleanup has run. Stored in
/// the `UnwindContinue` native frame above the cleanup that is running, so the unwind itself
/// needs no native state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    /// Non-local return of `value` from the home method frame `home` (§5.4, §6.8.8).
    Return {
        /// The home method frame.
        home: FrameRef,
        /// The value.
        value: Oop,
    },
    /// `exceptionReturn`: `value` becomes the value of the `on:do:` frame `handler`.
    HandlerReturn {
        /// The `on:do:` frame.
        handler: FrameRef,
        /// The value.
        value: Oop,
    },
    /// `exceptionRetry` / `exceptionRetryUsing:`: re-evaluate the protected block of `handler`
    /// (or `block` when it is not null) with the handler re-established.
    Retry {
        /// The `on:do:` frame.
        handler: FrameRef,
        /// Replacement for the protected block, or `Oop::NULL`.
        block: Oop,
    },
    /// `exceptionResume`, and the standard restart (§5.5.5): discard everything above the frame
    /// `signal` of the exception's signal ([`Process::signal_of`](crate::Process::signal_of)) and
    /// make `value` the value of the waiting `signal` / `outer`. With `evaluate`
    /// (`exceptionResumeEvaluating`, slice WS-L1a: ANSI's `resignalAs:`), `value` is a block
    /// of no argument that runs in place of that frame, once it and the handler are
    /// gone, so that what the block answers is the waiting send's value.
    Resume {
        /// The frame of the signal: a search's, a handler's `HandlerRun`, or the default action's.
        signal: FrameRef,
        /// The resumption value, or with `evaluate` the block to run in the frame's place.
        value: Oop,
        /// Whether `value` is a block to evaluate in the signal environment.
        evaluate: bool,
    },
    /// `exceptionOuter` in a transaction or a layer that the handler of `exception` has entered
    /// (§18.5; slice NF1): the exception crosses the scope's boundary as its failure, and once it
    /// is reconstructed its search goes on below the `on:do:` frame `handler`, which forwards it.
    /// A boundary completes it, never the unwinder. [`Pending::forward`] makes it; the handler's
    /// [`FrameRef`] and the [`Failed`] lie in it field by field, which keeps the transfer at 32
    /// bytes.
    Forward {
        /// The index of the `on:do:` frame, below the boundary.
        index: u32,
        /// The generation of that frame.
        generation: u64,
        /// The exception; what its export left once the scope is discarded.
        exception: Oop,
        /// What the scope offered: [`Failed::offer`].
        offer: Oop,
        /// Whether the handler sent `pass`, which signals nothing: the signal it is handling goes
        /// on (§5.5.5). The signal of an `outer` was raised in the scope and ends with it.
        pass: bool,
    },
    /// `restartInvoke`: evaluate the block of the restart that the activation `frame` establishes
    /// with `arguments`, its value the value of the protected block (§5.5.4; ADR-040 E).
    Restart {
        /// The activation marked [`Marker::Restart`].
        frame: FrameRef,
        /// The runtime's Array of the arguments, fixed at the point of call.
        arguments: Oop,
    },
    /// Unwind everything and terminate the process.
    Terminate(Termination),
}

/// The operation that began a handler search (§5.5.5). `signal` searches from its signal point and
/// forwards nothing; `outer` and `pass` forward the exception that a running handler handles, and
/// search below that handler. An abort boundary tells them apart by this (§18.1). `isNested` asks the
/// handlers that `outer` would ask, and runs none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchBy {
    /// `signal`: a new signal, whether or not the exception was signalled before.
    Signal,
    /// `outer` of a resumable exception: a signal of its own.
    Outer,
    /// `pass`, and `outer` of an exception that cannot be resumed: the exception's signal stays the
    /// one below.
    Pass,
    /// `isNested`: whether an enclosing handler would take the exception. No signal, so the frame stands
    /// for none, whatever the exception.
    IsNested,
}

/// The signal that a handler or a default action runs for (§5.5.5; ADR-040 B). One byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunsFor {
    /// The one that the frame itself stands for.
    OwnSignal {
        /// Whether it can be resumed: what the exception's `isResumable` answered as it began, which
        /// holds until it ends.
        resumable: bool,
    },
    /// One further down: `pass` began the search, which raises none.
    PassedSignal,
}

/// The state of a native continuation frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeKind {
    /// `exceptionSignal` / `exceptionOuter` / `exceptionPass`: searching handler frames below
    /// `cursor` for one whose `exceptionSelector handles: exception`; `code` holds the method to
    /// activate when no handler accepts (the primitive then fails into its body). With
    /// `exceptionIsNested` the frame answers whether there is one.
    HandlerSearch {
        /// The exception being signalled.
        exception: Oop,
        /// Frames at or above this index are not searched.
        cursor: u32,
        /// What began the search.
        begun_by: SearchBy,
        /// Whether the signal can be resumed ([`RunsFor::OwnSignal`]). `None` until the first step knows
        /// it: the exception's own `isResumable` may be running above.
        resumable: Option<bool>,
        /// Whether `handles:` of the handler at `cursor` runs above. Not so for whatever else is signalled
        /// there: `isResumable`, and an error at the offer point, where the last handler has answered.
        asking: bool,
    },
    /// The runtime continuation above the signal context while a handler block runs; a normal
    /// return of the handler block becomes `exceptionReturn` of its value, a resumption makes
    /// this frame answer the resumption value.
    HandlerRun {
        /// The exception.
        exception: Oop,
        /// The `on:do:` frame whose handler runs.
        handler: FrameRef,
        /// The signal it handles.
        signal: RunsFor,
    },
    /// Pushed above an `Unwind` frame whose cleanup is running; when the cleanup returns, the
    /// unwind continues with the pending transfer. Decrements the cancellation mask on discard.
    UnwindContinue(Pending),
    /// Pushed before the runtime signals an exception from the middle of a bytecode; completes
    /// the bytecode's stack effect with the resumption value. With [`FaultCompletion::Negate`],
    /// pushed below the send of `=` that decides a `~=`; completes it with the negated answer.
    AfterFault(FaultCompletion),
    /// Below the signal of `exception`, the reconstruction of one that has crossed the boundary of a
    /// transaction or a layer, at the scope's expression (§18.2). Nothing can resume it, so a value comes back
    /// here from its default action, or from a handler that the exception's own `signal` has set up.
    Crossed {
        /// The reconstruction.
        exception: Oop,
        /// Whether nobody took it and its default action has returned. The value is discarded then, and
        /// the expression signals a `TransactionFailure` with the exception as its cause.
        lost: bool,
        /// The transaction's reporting reservation (§27.6.4), which that failure takes under a
        /// shortage, or null: at a layer, whose exception goes on, and where the delivery has spent it.
        /// The frame has it and not the process ([`Process::reserved_failure`]), for a transaction that
        /// a handler or the default action runs meanwhile spends its own. It goes back when the frame
        /// leaves the stack.
        ///
        /// [`Process::reserved_failure`]: crate::Process::reserved_failure
        reserved: Oop,
    },
    /// The same for an exception that `handler` forwarded out of the scope (§18.5; slice NF1). When the
    /// search of that signal comes to this frame, it goes on below `handler`, so that no handler is asked
    /// that this one established around the transaction. Whoever received the exception and signals it again begins another search, which
    /// passes over the frame: its signal point lies above those handlers (§5.5.5). A handler in the
    /// exception's own `signal` that passes it goes on with this one.
    Forwarded {
        /// The reconstruction.
        exception: Oop,
        /// The `on:do:` frame whose handler forwards it.
        handler: FrameRef,
        /// Whether it does so with `pass`.
        pass: bool,
        /// As in [`Crossed`](NativeKind::Crossed).
        lost: bool,
        /// As in [`Crossed`](NativeKind::Crossed).
        reserved: Oop,
    },
    /// A native `allocateDuring:`: restores the allocation-domain stack to `depth` on every
    /// exit (`RuntimeCleanup` hook).
    AllocateDuring {
        /// Depth of the selection stack to restore.
        depth: u32,
    },
    /// `behaviorMethodDictionary`: filling `dictionary` with `at:put:` sends, one per step,
    /// `cursor` of `count` entries done, each read from `snapshot` — the consistent copy of the
    /// method dictionary the primitive took before its first send (ADR-021 L.12, slice A11.1:
    /// the published dictionary is read once, never again between the sends, during which an
    /// installer may change it).
    BuildDictionary {
        /// The dictionary under construction (`Oop::NULL` until `new:` answered).
        dictionary: Oop,
        /// The runtime Array of `2 × count` slots holding the selectors and methods pairwise
        /// (`snapshot[2i]` the selector, `snapshot[2i + 1]` its method).
        snapshot: Oop,
        /// Entries already stored.
        cursor: u32,
        /// Entries in the snapshot.
        count: u32,
    },
    /// A parked send (ADR-011 B.2): pushed over the receiver and arguments of a primitive that
    /// answered `Park`. Stepping it runs the safepoint (cancellation requested while waiting is
    /// delivered here), pops the frame without truncating the stack and reissues the send, so
    /// the primitive re-executes and re-validates its condition.
    Resend {
        /// The selector of the parked send.
        selector: Oop,
        /// Its argument count: any that the stack holds, since `perform:withArguments:` can give a send
        /// more than a method takes.
        arity: u32,
        /// The class the method was looked up in (`Oop::NULL` for the receiver's class).
        lookup_class: Oop,
    },
    /// `faultInject`'s block runs above this frame; its `RuntimeCleanup` hook removes the
    /// installed governor on every exit (ADR-011 G), and its normal completion answers whether
    /// the governor fired.
    FaultScope,
    /// A task scope's exit (ADR-018 E.6, A.4), marked [`Marker::ScopeBoundary`] while the body
    /// runs: `TaskScope run:` activates its block above it; on every exit of the block — its
    /// value returned here, or a transfer the unwinder hands over ([`ScopePhase::Exit`]) — the
    /// frame closes the scope, waits for its children (`WaitReason::Scope`) with the mask raised
    /// and delivers or replaces the transfer (§10.8). Its drop hook releases the exit's mask.
    ScopeExit {
        /// The scope.
        scope: ScopeIdx,
        /// The body runs, or the exit protocol does.
        phase: ScopePhase,
    },
    /// A structured join (ADR-018 E.5, A.4): `TaskScope >> join`, and the join of a parallel
    /// collection or reduction, which their primitives push over their receiver and arguments.
    /// The mask is raised from the push to the pop (the drop hook releases it); the frame parks
    /// on `WaitReason::Scope`, is stepped again on every wake and delivers the outcome once the
    /// operation has settled.
    StructuredJoin {
        /// The operation's scope record.
        scope: ScopeIdx,
        /// Whether the owner was unmasked when the join began: a cancellation request arriving
        /// while it waits is then accepted by the join as C, recorded and propagated, and the
        /// join keeps waiting (§10.7); an owner already masked — a join inside an `ensure:`
        /// cleanup — leaves the request pending (§8.4).
        accepts: bool,
        /// Whether a restart offer of a child is handled above.
        delivery: JoinDelivery,
    },
    /// The offer wait of a supervised process (§19.12.8; ADR-041 I.2), pushed at its offer point
    /// above the frame of its signal, which nothing has unwound, its receiver the record of what is
    /// on offer and then the description made from it: the process parks on `WaitReason::Offer`
    /// until the offer has ended. Stepped then, the frame goes and the ending decides: the restart
    /// of an answer is invoked, a decline or an abandonment goes on as unhandled, a withdrawal is
    /// the cancellation transfer.
    OfferWait {
        /// The offer, once its record is reserved and until the wait has given it up.
        offer: Option<OfferIdx>,
        /// The exception whose signal offers.
        exception: Oop,
        /// How far the posting is.
        phase: OfferPhase,
    },
    /// A transaction's boundary frame (ADR-019 A.4, B.4–B.7; §16.1, §17.1, §18.2): `atomicRun`
    /// pushes it over its receiver and argument and activates the block above it, marked
    /// [`Marker::AbortBoundary`] while the body runs. It commits when the block returns to it or
    /// the unwinder hands it a non-local return (B.5), retries internally (B.6) and aborts for
    /// the completion of a handler or the choice of a restart below (§18.5) and for an exception's
    /// crossing (L.1–L.4); its
    /// phase records what is done, so a hold at
    /// a post-effect checkpoint resumes the frame instead of re-sending (ADR-019 P). Pushed by
    /// `atomicRun` and stepped by `mt_interp::transactions` (WS-T1.1; the `Retry` phase,
    /// WS-T1.2's, is marked [`Marker::None`]: the rolled-back attempt is gone, the next one not
    /// begun, and the frame marks its abort boundary again when it begins it; the `Committed`
    /// phase, WS-T1.3's, runs the `afterCommit:` blocks after the commit, unmarked too). Waiting
    /// at its retry point for the grants over a storage (`RetryWait::Grants`, I.3), its drop hook
    /// leaves the process's registration among the storage's retry waiters (WS-A9.2b,
    /// `crate::AccessExit::leave_retry`).
    AtomicBoundary {
        /// The body runs, the attempt exits, or it retries.
        phase: AtomicPhase,
    },
    /// A queued waiting access (ADR-019 A.4, I.2; §4.14.2): `awaitAt:` or `awaitAt:put:` under
    /// a suspending ordinary grant pushes it below the `Resend` frame it parks under, marked
    /// [`Marker::RuntimeCleanup`]. Whatever ends the access pops it, and its hook removes the
    /// ticket and wakes the access to its slot whose turn it is then — the baton passes on every
    /// exit, allocation-free (`Process::run_drop_hook` through `Process::access_exit`, WS-A9.2). It
    /// is never on top between two steps: the re-issued send finds it there and either parks again
    /// beneath a new `Resend` frame or pops it.
    AccessWait {
        /// The storage's access queue.
        queue: AccessWaitIdx,
        /// The access's ticket, which knows its slot.
        ticket: u64,
    },
    /// A bytecode access parked on a transaction-local grant (ADR-019 A.4, A.5, F.3; §4.16.6;
    /// slice WS-A9.3): the barrier answered `Denied::Wait(lease)` to an instruction of an
    /// external execution — otherwise authorized, excluded only by another attempt's
    /// transaction-local grant —, so the instruction's `pc` was left at it, this frame pushed
    /// above its frame over a fresh `nil` receiver slot, marked [`Marker::RuntimeCleanup`], and
    /// the process parked on the grant's lease queue (`WaitReason::Access`, a managed wait and a
    /// cancellation point). Stepping the frame runs the safepoint — a cancellation requested
    /// while it waited is delivered there and leaves the instruction unperformed —, pops the
    /// frame and lets the instruction execute again from its start, revalidating everything
    /// ("Revalidation after suspension"). Its drop hook leaves the process's registration in the
    /// lease queue (`crate::AccessExit::leave_lease`), so no exit leaves one behind.
    ///
    /// Since slice M6.0 the frame names what it waits for ([`ReExecuteWait`]; ADR-020 A.2, J.3): a
    /// grant's return as before, or — declared, entered by WS-F4.2 — a candidate's turn, for an
    /// access that met the grant of a position preceding it, which re-executes after the
    /// candidate's promotion under the authority then applicable.
    ReExecute {
        /// What the instruction waits for before it executes again.
        wait: ReExecuteWait,
    },
    /// The boundary frame of an `atomicNested:` layer (ADR-020 A.2, B.2, G; §20.14), marked
    /// [`Marker::AbortBoundary`] while the layer's block runs above it: it merges the layer when
    /// the block returns or a non-local return reaches it, and discards it — the failure exported
    /// in the layer's view and reconstructed in the enclosing attempt — when an exception crosses,
    /// and for the completion of a handler or the choice of a restart below (§18.5) or a
    /// cancellation, which go on outward.
    /// Declared by slice M6.0;
    /// `atomicNestedRun` pushes it and `mt_interp::transactions` steps it since WS-T3.1. Its
    /// phase records what reached it, and the layer's presence on the attempt record whether the
    /// merge or the discard is done, so a hold at `#nestedMerged` or `#nestedRolledBack` resumes
    /// the frame after it.
    NestedBoundary {
        /// The layer's block runs, or the layer exits.
        phase: NestedPhase,
    },
    /// The boundary frame at the base of a family member's invocation (ADR-020 A.2, B.3, D.1,
    /// E.1–E.2; §20.1), below the corpus entry `SafeCallable >> privateCallback:`, marked
    /// [`Marker::AbortBoundary`] while the callback runs: it intercepts the member's crossing
    /// exception, hands its candidate outcome in, waits for its turn (`WaitReason::Turn`), and
    /// re-executes the callback or settles. Declared by slice M6.0; pushed since WS-F4.1 by a
    /// member's materialisation (`mt_interp::families`).
    ChildBoundary {
        /// Where the member's invocation is.
        phase: ChildPhase,
    },
    /// The bottom frame of a speculative attempt's shell (ADR-022 C.2, C.4; slice WS-L1.1),
    /// marked [`Marker::RuntimeCleanup`]: the attempt's method is activated above it, its return
    /// lands here — the frame's step answers `Step::Done` with the value, the attempt's result —,
    /// and a drop (a guard, a signal, a moved epoch, the owner's drop request; B.2) empties the
    /// frames above it without their cleanups and records the cause in the phase
    /// ([`Level0Phase::Dropped`]), which the helper reads. Its phase also records whether the
    /// attempt has arrived at `#level0Started` (N.2), so that a preempted attempt resumed on
    /// another worker does not arrive again.
    Level0Boundary {
        /// The slot of the owner's table the attempt occupies.
        slot: u8,
        /// Where the attempt is.
        phase: Level0Phase,
    },
    /// `RuntimeDiagnostics withoutLevelZeroDo:`'s extent (ADR-022 N.1, F.2; slice WS-L1.2),
    /// marked [`Marker::RuntimeCleanup`]: the primitive `level0WithoutDo` raises the process's
    /// `level0_off` count, pushes this frame over its receiver and argument and evaluates the
    /// block above it; the block's value returns here and the frame answers it. Its drop hook
    /// lowers the count on every exit — so candidacy is off exactly for the block's extent —,
    /// and it holds no oop.
    Level0Without,
    /// A hold of the continuation at one of its Level 0 checkpoints after the effect the
    /// checkpoint follows (ADR-022 N.2, F.4; slice WS-L1.2): `#level0Issued` after the hand-off,
    /// `#level0Rewound` after a rewind. The arrival found the checkpoint held; this frame,
    /// pushed above the frame that arrived, parks the process (`WaitReason::Checkpoint`) and,
    /// stepped after the release, arrives there again — the holder's re-arrival, which passes —
    /// and pops itself, the frame below going on from where it was. Holds no oop.
    Level0Checkpoint {
        /// The checkpoint's index in `mt_interp::level0::CHECKPOINTS`.
        checkpoint: u8,
    },
    /// The extent of an initialization rule (§4.9.4, §4.9.5, §6.4; ADR-021 F.1's amendment),
    /// marked [`Marker::RuntimeCleanup`]: pushed over the send whose primitive evaluates the rule
    /// of `facility`, the rule above it; the rule's value returns here and the frame answers it.
    /// While the frame is on the stack the evaluation is in progress in the process
    /// ([`Process::evaluates`](crate::Process::evaluates)). Its drop hook restores the process's
    /// kind on every exit, so the restriction of a write-once rule ends with it.
    RuleExtent {
        /// The facility whose rule is evaluated; `Oop::NULL` for [`RuleScope::Deferred`].
        facility: Oop,
        /// What the extent is.
        scope: RuleScope,
        /// Whether the process was of kind [`ProcessKind::Rule`](crate::ProcessKind::Rule) when
        /// the extent began.
        outer: bool,
    },
}

/// What a [`NativeKind::StructuredJoin`] frame does with the restart offers of the children it waits
/// for (§19.12.9, §19.12.12; ADR-041 J).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinDelivery {
    /// None is handled: the frame holds the mask and waits.
    None,
    /// The owner of a task scope handles one above the join, under the mask the join was entered
    /// with. A transfer out of the handler ends the join and nothing else.
    Join,
    /// The invoker of a collection or a reduction handles one, under that mask too. A transfer out
    /// of the handler is an exit from the operation (§19.12.9): the unwinder stops here, as at the
    /// frame of a scope's exit, which this one becomes.
    Operation,
}

/// How far a [`NativeKind::OfferWait`] frame is, so that a hold at a checkpoint resumes after it
/// (ADR-041 I.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferPhase {
    /// The process has arrived at its offer point and has read nothing of its channel
    /// (`#offerPoint`).
    Arrived,
    /// The description and the record are there, nothing is posted (`#offerPosting`).
    Posting,
    /// The offer is pending or has ended (`#offerPosted`).
    Posted,
    /// The process waits.
    Waiting,
    /// A script's error at one of the checkpoints is signalled above. The offer is given up, and what
    /// is signalled above finds no offer point.
    Refused,
}

/// What a [`NativeKind::RuleExtent`] frame delimits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleScope {
    /// The rule of a write-once binding: held to the effect rules of a transaction (§4.9.5).
    WriteOnce,
    /// The rule of a process-local binding: ordinary code of its process, restricted only where
    /// the read is (§6.4).
    Local,
    /// The block of a `Transaction afterCommit:` sent during a write-once rule outside a
    /// transaction. A transaction would defer it and then run it unrestricted, so it runs at
    /// once and unrestricted; the send answers `nil`.
    Deferred,
}

/// The phase of a speculative attempt's [`NativeKind::Level0Boundary`] frame (ADR-022 C.4, N.2;
/// slice WS-L1.1; the held phases since slice WS-L1.2, F.4's "the `Level0Boundary` frame's phase
/// records the arrival").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level0Phase {
    /// Issued, not yet run: the first run arrives at `#level0Started` before the first
    /// instruction.
    Start,
    /// Held at `#level0Started` (F.4): the shell handed back `Held` before the first instruction;
    /// the run its released hold's token claims arrives there again, a re-arrival, and goes on
    /// as [`Body`](Self::Body).
    HeldStarted,
    /// Running (or preempted after it ran).
    Body,
    /// Held at `#level0Completed` (F.4): the method returned and the result — the shell's one
    /// operand above this frame, a root of the shell in its slot — is not published yet, the
    /// attempt in flight while the owner observes and waits; the run its released hold's token
    /// claims arrives there again, a re-arrival, and publishes it.
    HeldCompleted,
    /// Dropped with this cause: the frames above are gone, nothing of the attempt runs again.
    Dropped(crate::level0::DropCause),
}

/// What a [`NativeKind::ReExecute`] frame's instruction waits for before it executes again
/// (ADR-019 F.3; ADR-020 A.2, J.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReExecuteWait {
    /// The return of another attempt's transaction-local grant `lease` (WS-A9.3): registered in
    /// the grant's lease queue, which the frame's drop hook leaves.
    Lease(LeaseIdx),
    /// The turn of the candidate the process runs as, in the operation `ScopeIdx` (ADR-020 J.3; M6b):
    /// its access met the grant of a preceding position, and it parks on `WaitReason::Turn` until
    /// it is promoted, holding no registration. Declared by slice M6.0, entered by WS-F4.2.
    Turn(ScopeIdx),
    /// A speculative attempt of the process's own table, in slot `u8` (ADR-022 C.5; slice
    /// WS-L1.1): an observation or a barrier of the `Level0` mode found it running or held, or
    /// unclaimed (`Issued`, `Preempted`: the executor then helps), and the instruction waits for
    /// its outcome on `WaitReason::Level0` — a managed wait and a cancellation point, the frame's
    /// step delivering a cancellation by C.8's protocol — and executes again from its start,
    /// resolving what it finds. Holds no registration: the slot's `waiting` flag is reset when
    /// the owner proceeds and at the slot's reuse.
    Level0(u8),
    /// A hold at a Level 0 checkpoint the instruction arrives at before its effect —
    /// `#level0Resolving`, `#level0Accepted`, `#level0Dropped` (ADR-022 N.2, F.4; slice
    /// WS-L1.2): the process parks on `WaitReason::Checkpoint` and the instruction executes again
    /// from its start after the release, arriving there again (the holder's re-arrival, which
    /// passes). Holds no registration: the hold list's entry is the process's own.
    Level0Checkpoint,
    /// The end of the pause of a transaction that conflicts keep discarding (§16.8.2;
    /// `mt_authority::precedence`): one of its marks held the instruction's write back, and the
    /// process parks on `WaitReason::Precedence`. The instruction then executes from its start and
    /// passes the marks. A registration left behind wakes for nothing at the pause's end.
    Precedence,
}

/// The phase of an `atomicNested:` layer's boundary frame (ADR-020 A.2, B.2, G.3–G.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NestedPhase {
    /// The layer's block runs above the frame, which is its abort boundary.
    Body,
    /// The layer exits: what reached the frame — the block's value, a transfer out of the layer,
    /// a cancellation, an exception's crossing — is merged or discarded, then completed.
    Exit {
        /// What reached the frame.
        transfer: ExitTransfer,
    },
}

/// The phase of a family member's boundary frame (ADR-020 A.2, B.3, D.1, E.1–E.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildPhase {
    /// The member's callback runs above the frame, which is its abort boundary.
    Body,
    /// The callback exits: what reached the frame — its value, a transfer, a cancellation, an
    /// exception's crossing — becomes the member's candidate outcome.
    Exit {
        /// What reached the frame.
        transfer: ExitTransfer,
    },
    /// The candidate outcome is handed in; the member waits for its turn.
    Awaiting,
    /// The member's contribution was invalid: it restores its entry state and runs the callback
    /// again from the frame (E.1–E.2).
    Reexecute,
    /// A candidate's witness log passed its bound (ADR-020 F.6's first bullet, J.3; slice
    /// WS-F4.2): its execution is discarded — the frames above the boundary gone without their
    /// cleanups, its record rolled back —, and the member waits for its turn (`WaitReason::Turn`)
    /// and then re-executes as the head, which records no datum.
    Restart,
    /// The member's outcome is established (or abandoned): it settles.
    Settling,
    /// The transaction is doomed (E.3; slice WS-F4.1): the member's frames above the boundary are
    /// gone without their cleanups, and it discards whatever it still holds — its record, or its
    /// contribution if the owner has not discarded it in its slot — and settles abandoned. The
    /// detector arrives at `#familyDoomed` first (P), with its process's name still the role
    /// its execution gave it.
    Abandoning {
        /// Whether this member doomed the transaction: it arrives at `#familyDoomed`.
        detector: bool,
    },
}

/// The phase of a transaction's boundary frame (ADR-019 A.4, B.4–B.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomicPhase {
    /// The attempt's body runs above the frame, which is its abort boundary.
    Body,
    /// The attempt exits: what reached the frame — the block's value on its operand stack
    /// ([`ExitTransfer::Normal`]), a transfer out of the attempt, a cancellation, or an
    /// exception's crossing (`Pending::Terminate(Unhandled(e))`, `Pending::Forward`) — is
    /// committed or aborted and then completed (B.5, B.7, L.2, §18.5). Once the commit is done the
    /// frame is no abort boundary
    /// any more ([`Marker::None`]) and the `afterCommit:` blocks the attempt registered wait on
    /// its operand stack, above the block's value, until the arrival at `#atomicCommitted` has
    /// passed (WS-T1.3).
    Exit {
        /// What reached the frame.
        transfer: ExitTransfer,
    },
    /// The attempt committed and the frame has passed `#atomicCommitted` (B.5 steps 5–6, H.4;
    /// §30.3; WS-T1.3): the `afterCommit:` blocks the attempt registered run one after another,
    /// in registration order, as ordinary code after the commit point — the process runs in no
    /// attempt, the frame is no abort boundary ([`Marker::None`]) —, and then the transfer that
    /// reached the frame completes. The blocks still to run wait on the frame's operand stack
    /// above the block's value ([`ExitTransfer::Normal`]), the next one on top; above them lies
    /// the value of the block that ran last, while one has run and not been dropped yet. An
    /// exception, a non-local return or a cancellation out of a block leaves the frame like any
    /// other activation's, the remaining blocks with it.
    Committed {
        /// What reached the frame, to complete once the blocks have run.
        transfer: ExitTransfer,
        /// The blocks still to run.
        deferred: u32,
    },
    /// The attempt was rolled back and retries (B.6 step 3): the boundary arrives at
    /// `#atomicRetrying`, a cancellation point, backs off, waits when `wait` asks, and begins
    /// the next attempt. The process runs in no attempt meanwhile — the rolled-back record is
    /// gone, the frame is no abort boundary — so the phase carries what the transaction keeps
    /// across its attempts, its age and its count of retries (WS-T1.2).
    Retry {
        /// What the retry waits for before the next attempt.
        wait: RetryWait,
        /// The transaction's age (A.1, B.9): the first attempt's id, which the next attempt
        /// keeps, so that it wins against younger commits as the first did.
        age: AttemptId,
        /// The next attempt's `retries` (B.3): the attempts before it, so this is the
        /// `retries`-th consecutive retry, which backs off min(2^retries, 64) yields (B.9).
        retries: u32,
        /// Of them, those a conflict discarded (B.9; §16.8.2), 255 for more: a retry that waits for
        /// a grant is none.
        discards: u8,
        /// `None` until the arrival at `#atomicRetrying` has passed (a hold parks before it, and
        /// the re-arrival passes); then the backoff's yields still to make, counting down (B.9).
        yields: Option<u8>,
    },
}

/// The phase of a task scope's exit frame (ADR-018 E.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopePhase {
    /// The scope's body runs above the frame, which is the scope's boundary: the unwinder stops
    /// here and handler search for an `Error` does not continue below it.
    Body,
    /// The exit protocol runs (§10.8): the scope is closed and the frame waits, with the mask
    /// raised, until every child has settled, then completes or replaces `transfer`.
    Exit {
        /// What reached the frame.
        transfer: ExitTransfer,
        /// Whether the owner was unmasked when the exit began, so that the exit accepts a
        /// cancellation request arriving while it waits as C (E.5's rule for joins).
        accepts: bool,
    },
}

/// What reached a scope's exit frame (ADR-018 E.6, §10.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitTransfer {
    /// The body returned normally; its value is on the frame's operand stack.
    Normal,
    /// A pending control transfer the unwinder handed to the frame: a valid non-local exit
    /// (`Return`, `HandlerReturn`, `Retry`), accepted cancellation (`Terminate(Cancelled)`) or a
    /// body failure B (`Terminate(Unhandled(B))`, an `Error` no handler inside the body
    /// accepted).
    Pending(Pending),
}

/// A frame record. Temporaries and operands live in the process's value stack from `base`
/// (the receiver slot is `base - 1`; arguments are the first temporaries, in place) until the
/// frame is materialised as a heap `Context`, after which the temporaries live in the context's
/// indexed part and `base..base + num_temps` is unused: the interpreter's materialisation sets
/// those slots to `nil`, so that the process's trace keeps nothing alive through them (ADR-032 F
/// item 1). The caller is always the frame below.
///
/// **The record's layout** (ADR-036 B.10; ADR-003's amendment of slice WS-J1a): `#[repr(C)]`, its
/// fields at fixed offsets in the order declared here (the larger first, so that padding stays
/// out), so that the JIT's compiled code reads and writes them where the interpreter does; its
/// enums [`FrameKind`] and [`Marker`] `#[repr(C, u8)]`. 160 bytes, where Rust's own layout packed
/// 136: the C layouts give up the niche packing of `FrameKind`'s tag, and the code field adds 24.
///
/// **The code field** — [`jit_index`](Self::jit_index), [`jit_flush`](Self::jit_flush),
/// [`jit_cont_pc`](Self::jit_cont_pc), [`jit_cont`](Self::jit_cont) — names the compiled code the
/// frame runs: its index in the code table with the flush count under which it was written, so
/// that a frame from before a flush finds its code gone; and the continuation of its last compiled
/// send — the site's ordinal, not an address (slice WS-J1b) — with the `pc` it belongs to (B.10: a
/// compiled return goes there only while both match). Zero is "not looked up". The interpreter
/// never reads or clears it; `Frame::new` zeroes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Frame {
    /// The kind.
    pub kind: FrameKind,
    /// The `CompiledMethod` or `CompiledBlock` executing; for a native frame the method the
    /// primitive belongs to (or `Oop::NULL`).
    pub code: Oop,
    /// The `Bytes` object holding the bytecodes (`Oop::NULL` for native frames).
    pub bytecodes: Oop,
    /// The receiver.
    pub receiver: Oop,
    /// The `BlockClosure` of a block frame, else `Oop::NULL`.
    pub closure: Oop,
    /// The defining `Context` of a block frame (the closure's outer context), else `Oop::NULL`.
    pub outer: Oop,
    /// The environment of a block frame's home method, `nil` where it has none in its process (the
    /// body of a child or of a safe callable's invocation, and the blocks made in it; §6.8.8);
    /// `Oop::NULL` for a method frame alone, which is its own home.
    pub home: Oop,
    /// The environment of this frame (`VariableEnvironment`), once it has one, or `Oop::NULL`.
    pub context: Oop,
    /// Generation stamp; a `FrameRef` with another stamp is stale.
    pub generation: u64,
    /// Attempt epoch at activation (ADR-006 hook 3; 0 outside transactions).
    pub epoch: u64,
    /// The program counter: offset of the next instruction.
    pub pc: u32,
    /// Index of the first temporary in the value stack.
    pub base: u32,
    /// Number of temporaries, arguments included (the operand area starts at `base + num_temps`).
    pub num_temps: u16,
    /// The marker.
    pub marker: Marker,
    /// The `pc` the continuation [`jit_cont`](Self::jit_cont) belongs to, the `pc` after the
    /// frame's last compiled send (ADR-036 B.10; written by compiled sends since slice J1b).
    pub jit_cont_pc: u32,
    /// The compiled code's index in the session's code table (ADR-036 B.10), valid while
    /// [`jit_flush`](Self::jit_flush) is the region's flush count.
    pub jit_index: u32,
    /// The region's flush count under which [`jit_index`](Self::jit_index) was written, 0 for
    /// none (ADR-036 A.4, B.10): a flush advances the count to a number no earlier table or flush
    /// used, so that every frame's index goes stale. The table is shared by the workers since
    /// slice WS-J1b, so a frame another worker ran last finds its code where it left it. Bit 31,
    /// which no flush count carries, marks code of the `InAttempt` mode (ADR-036 D.3, ADR-003's
    /// amendment of slice WS-J3b1): a frame stamped in one mode names no code of the other.
    pub jit_flush: u32,
    /// The continuation of the frame's last compiled send: its site's ordinal in the frame's code
    /// plus one, 0 for none (ADR-036 B.10; slice WS-J1b). Not an address: a compiled return looks
    /// the continuation up in its worker's own table of the frame's code by this ordinal, and goes
    /// there only while its `pc` is the frame's `pc` and [`jit_cont_pc`](Self::jit_cont_pc), so
    /// that compiled code never jumps to an address read from a frame record. The interpreter never
    /// clears it.
    pub jit_cont: u64,
}

impl Frame {
    /// A frame of `kind` for `code` whose temporaries start at `base`.
    pub fn new(kind: FrameKind, code: Oop, base: usize, num_temps: u16, receiver: Oop) -> Frame {
        Frame {
            kind,
            marker: Marker::None,
            code,
            bytecodes: Oop::NULL,
            pc: 0,
            base: base as u32,
            num_temps,
            receiver,
            closure: Oop::NULL,
            outer: Oop::NULL,
            home: Oop::NULL,
            context: Oop::NULL,
            generation: 0,
            epoch: 0,
            jit_cont_pc: 0,
            jit_index: 0,
            jit_flush: 0,
            jit_cont: 0,
        }
    }

    /// Whether the frame is a native continuation frame.
    pub fn is_native(&self) -> bool {
        matches!(self.kind, FrameKind::Native(_))
    }

    /// Whether the temporaries live in an environment in the heap.
    pub fn is_materialised(&self) -> bool {
        !self.context.is_null()
    }

    /// Index of the receiver slot in the value stack.
    pub fn receiver_slot(&self) -> usize {
        self.base as usize - 1
    }

    /// Index of the first operand slot in the value stack.
    pub fn operand_base(&self) -> usize {
        self.base as usize + self.num_temps as usize
    }

    /// While the plan of a changed class layout is open (§28.3; `mt_heap::open_plan`), takes the
    /// bytecodes that the frame's code holds now. The frame goes on at its `pc`, for every
    /// instruction is where it was (`mt_bytecode::renumber`). A native frame runs none of its
    /// method's and keeps its null.
    pub(crate) fn renew(&mut self) {
        if !self.bytecodes.is_null()
            && let Some(bytecodes) = mt_heap::open_plan::bytecodes(self.code)
        {
            self.bytecodes = bytecodes;
        }
    }

    /// Visits every oop the frame holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.code);
        visitor(&mut self.bytecodes);
        visitor(&mut self.receiver);
        visitor(&mut self.closure);
        visitor(&mut self.outer);
        visitor(&mut self.home);
        visitor(&mut self.context);
        if let FrameKind::Native(kind) = &mut self.kind {
            kind.trace(visitor);
        }
    }
}

impl FrameKind {
    /// The tag byte of [`FrameKind::Method`] (`#[repr(C, u8)]`'s declaration order).
    pub const METHOD_TAG: u8 = 0;
    /// The tag byte of [`FrameKind::Block`].
    pub const BLOCK_TAG: u8 = 1;
    /// The tag byte of [`FrameKind::Native`].
    pub const NATIVE_TAG: u8 = 2;
}

impl Marker {
    /// The tag byte of [`Marker::None`] (`#[repr(C, u8)]`'s declaration order).
    pub const NONE_TAG: u8 = 0;
}

/// A process's frame records with the generation counter beside their header (ADR-036 B.10;
/// ADR-003's amendment of slice WS-J1a): `Process.frames`. The counter that
/// [`Process::push_frame`](crate::Process::push_frame) stamps is the word that the records'
/// [`Stack`] keeps for its owner, so that compiled code reaches both from one address. It reads as the records'
/// stack (`Deref`), so `frames.len()`, `frames.push(..)`, `frames[i]` and the slice's methods
/// read as they did on a `Vec<Frame>`.
#[derive(Clone, Debug, Default)]
#[repr(C)]
pub struct FrameStack {
    records: Stack<Frame>,
}

impl FrameStack {
    /// The offset of the generation counter from the frame stack's address.
    pub const GENERATION_OFFSET: usize =
        std::mem::offset_of!(FrameStack, records) + Stack::<Frame>::WORD_OFFSET;

    /// No frames, the counter at 0.
    pub const fn new() -> FrameStack {
        FrameStack {
            records: Stack::new(),
        }
    }

    /// The generation counter: the stamp of the last frame pushed.
    pub fn generation(&self) -> u64 {
        self.records.word()
    }

    /// Advances the generation counter and answers the new stamp (`push_frame`'s).
    pub(crate) fn next_generation(&mut self) -> u64 {
        let next = self.records.word() + 1;
        self.records.set_word(next);
        next
    }
}

impl std::ops::Deref for FrameStack {
    type Target = Stack<Frame>;

    #[inline(always)]
    fn deref(&self) -> &Stack<Frame> {
        &self.records
    }
}

impl std::ops::DerefMut for FrameStack {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Stack<Frame> {
        &mut self.records
    }
}

impl<'a> IntoIterator for &'a FrameStack {
    type Item = &'a Frame;
    type IntoIter = std::slice::Iter<'a, Frame>;

    fn into_iter(self) -> Self::IntoIter {
        self.records.iter()
    }
}

impl<'a> IntoIterator for &'a mut FrameStack {
    type Item = &'a mut Frame;
    type IntoIter = std::slice::IterMut<'a, Frame>;

    fn into_iter(self) -> Self::IntoIter {
        self.records.iter_mut()
    }
}

impl NativeKind {
    /// Visits every oop the state holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            NativeKind::HandlerSearch { exception, .. }
            | NativeKind::HandlerRun { exception, .. }
            | NativeKind::OfferWait { exception, .. } => visitor(exception),
            NativeKind::Crossed {
                exception,
                reserved,
                ..
            }
            | NativeKind::Forwarded {
                exception,
                reserved,
                ..
            } => {
                visitor(exception);
                if !reserved.is_null() {
                    visitor(reserved);
                }
            }
            NativeKind::UnwindContinue(pending) => pending.trace(visitor),
            NativeKind::BuildDictionary {
                dictionary,
                snapshot,
                ..
            } => {
                visitor(dictionary);
                visitor(snapshot);
            }
            NativeKind::Resend {
                selector,
                lookup_class,
                ..
            } => {
                visitor(selector);
                visitor(lookup_class);
            }
            NativeKind::RuleExtent { facility, .. } => visitor(facility),
            NativeKind::ScopeExit {
                phase:
                    ScopePhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                        ..
                    },
                ..
            }
            | NativeKind::AtomicBoundary {
                phase:
                    AtomicPhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                    }
                    | AtomicPhase::Committed {
                        transfer: ExitTransfer::Pending(pending),
                        ..
                    },
            }
            | NativeKind::NestedBoundary {
                phase:
                    NestedPhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                    },
            }
            | NativeKind::ChildBoundary {
                phase:
                    ChildPhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                    },
            } => pending.trace(visitor),
            NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry { wait, .. },
            } => wait.trace(visitor),
            NativeKind::AfterFault(_)
            | NativeKind::AllocateDuring { .. }
            | NativeKind::FaultScope
            | NativeKind::ScopeExit { .. }
            | NativeKind::StructuredJoin { .. }
            | NativeKind::AtomicBoundary { .. }
            | NativeKind::AccessWait { .. }
            | NativeKind::ReExecute { .. }
            | NativeKind::NestedBoundary { .. }
            | NativeKind::ChildBoundary { .. }
            | NativeKind::Level0Boundary { .. }
            | NativeKind::Level0Without
            | NativeKind::Level0Checkpoint { .. } => {}
        }
    }
}

// ADR-020 A.2 (slice M6.0): the closed children's frames and the turn wait fit the frame record's
// native state, whose largest kinds (`ScopeExit`, `AtomicBoundary`) set its size at 48 bytes.
const _: () = assert!(
    std::mem::size_of::<NativeKind>() == 48,
    "NativeKind stays 48 bytes (ADR-020 A.2)"
);

impl Pending {
    /// `failed` leaves a transaction or a layer because the handler of the `on:do:` frame `handler`
    /// forwards it, with `pass` or not ([`Pending::Forward`]).
    pub fn forward(handler: FrameRef, pass: bool, failed: Failed) -> Pending {
        Pending::Forward {
            index: handler.index,
            generation: handler.generation,
            exception: failed.exception,
            offer: failed.offer,
            pass,
        }
    }

    /// The frame the transfer goes to, for a forwarded exception the one below which its search
    /// goes on; `None` when the process ends.
    pub fn target(self) -> Option<FrameRef> {
        match self {
            Pending::Return { home, .. } => Some(home),
            Pending::HandlerReturn { handler, .. } | Pending::Retry { handler, .. } => {
                Some(handler)
            }
            Pending::Forward {
                index, generation, ..
            } => Some(FrameRef { index, generation }),
            Pending::Resume { signal, .. } => Some(signal),
            Pending::Restart { frame, .. } => Some(frame),
            Pending::Terminate(_) => None,
        }
    }

    /// Whether the transfer abandons the transactions and layers it leaves (§18.4, §18.5): every
    /// one but a non-local return, which commits them.
    pub fn abandons(self) -> bool {
        !matches!(self, Pending::Return { .. })
    }

    /// The value or the block that the completion of a handler carries to its target. The
    /// arguments of a restart are extracted together (`Interpreter::extract_arguments`).
    pub fn operand(&mut self) -> Option<&mut Oop> {
        match self {
            Pending::HandlerReturn { value, .. } | Pending::Resume { value, .. } => Some(value),
            Pending::Retry { block, .. } if !block.is_null() => Some(block),
            _ => None,
        }
    }

    /// The failure that the transfer carries across a boundary.
    pub fn failure(self) -> Option<Failed> {
        match self {
            Pending::Forward {
                exception, offer, ..
            } => Some(Failed { exception, offer }),
            Pending::Terminate(Termination::Unhandled(failed)) => Some(failed),
            _ => None,
        }
    }

    /// The transfer with `held`, what the export of its failure left, in the place of the exception
    /// and its offer.
    #[must_use]
    pub fn exported(mut self, held: Oop) -> Pending {
        match &mut self {
            Pending::Forward {
                exception, offer, ..
            } => (*exception, *offer) = (held, Oop::NULL),
            Pending::Terminate(Termination::Unhandled(failed)) => *failed = held.into(),
            _ => {}
        }
        self
    }

    /// Visits every oop the transfer holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Pending::Return { value, .. }
            | Pending::HandlerReturn { value, .. }
            | Pending::Resume { value, .. } => visitor(value),
            Pending::Retry { block, .. } => visitor(block),
            Pending::Restart { arguments, .. } => visitor(arguments),
            Pending::Forward {
                exception, offer, ..
            } => {
                visitor(exception);
                visitor(offer);
            }
            Pending::Terminate(Termination::Unhandled(failed)) => failed.trace(visitor),
            Pending::Terminate(Termination::Cancelled) => {}
        }
    }
}

/// Where a temporary of a frame lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempLocation {
    /// In the process's value stack at this index.
    Stack(usize),
    /// In the indexed part of a materialised `Context`.
    Context {
        /// The context object.
        context: Oop,
        /// The absolute slot index inside it.
        slot: usize,
    },
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// ADR-036 B.10: the record's C layout, which compiled code reads at these offsets.
    #[test]
    fn the_frame_record_has_its_c_layout() {
        assert_eq!(
            size_of::<FrameKind>(),
            56,
            "a tag byte, then the native state at 8"
        );
        assert_eq!(size_of::<Marker>(), 2, "a tag byte and a byte of payload");
        assert_eq!(size_of::<Frame>(), 160);
        assert_eq!(offset_of!(Frame, kind), 0);
        assert_eq!(offset_of!(Frame, code), 56);
        assert_eq!(offset_of!(Frame, receiver), 72);
        assert_eq!(offset_of!(Frame, context), 104);
        assert_eq!(offset_of!(Frame, pc), 128);
        assert_eq!(offset_of!(Frame, base), 132);
        assert_eq!(offset_of!(Frame, num_temps), 136);
        assert_eq!(offset_of!(Frame, marker), 138);
        assert_eq!(offset_of!(Frame, jit_cont_pc), 140);
        assert_eq!(offset_of!(Frame, jit_index), 144);
        assert_eq!(offset_of!(Frame, jit_flush), 148);
        assert_eq!(offset_of!(Frame, jit_cont), 152);
    }

    /// The tag bytes compiled code tests are the declaration order (`mt-jit`'s tests read them
    /// from records, which takes `unsafe`).
    #[test]
    fn the_tag_bytes_are_the_declaration_order() {
        assert_eq!(FrameKind::METHOD_TAG, 0);
        assert_eq!(FrameKind::BLOCK_TAG, 1);
        assert_eq!(FrameKind::NATIVE_TAG, 2);
        assert_eq!(Marker::NONE_TAG, 0);
    }

    #[test]
    fn the_generation_counter_lies_beside_the_frames_header() {
        assert_eq!(FrameStack::GENERATION_OFFSET, 24);
        let mut frames = FrameStack::new();
        assert_eq!(frames.next_generation(), 1);
        frames.push(Frame::new(FrameKind::Block, Oop::NULL, 0, 0, Oop::NULL));
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.generation(), 1);
        frames.clear();
        assert_eq!(frames.generation(), 1, "emptying keeps the count");
    }
}
