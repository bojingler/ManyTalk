//! The logical process (§5.2): a managed schedulable continuation with a logical stack of
//! explicit frames, handler state, dynamic bindings, process-local storage, cancellation state
//! and its access authority; the unwinding helpers that run `ensure:` cleanups one at a time.
//!
//! Specification: §5.1–5.4 (sequential semantics, logical process, workers, non-local
//! returns), §6.2–6.4 (inheritance of dynamic bindings and process-local state), §8.1–8.5
//! (cancellation stages, delivery, masking), §17.1 (checkpoints, later slice), §28.1 (logical
//! reflection). ADR-003 fixes the frame record, the markers, the native continuation frames and
//! the rule that no native frame lives across a logical suspension point; ADR-002 the per-process
//! [`AuthorityContext`]; ADR-006 hook 3 the epoch stamp on every frame.
//!
//! # Invariants maintained
//!
//! - **The continuation is plain data.** `frames: FrameStack` and `stack: Stack<Oop>` hold the
//!   whole logical stack; nothing about an activation lives on the Rust stack between two
//!   interpreter steps, so a process can be parked after any step and resumed by any worker.
//!   Deep recursion grows the stacks, never the native stack. Since slice WS-J1a both are
//!   `mt_core::Stack`s, whose `#[repr(C)]` headers compiled code is lent (ADR-036 B.10), the frame
//!   records `#[repr(C)]` with their code field and the generation counter beside the frames'
//!   header ([`FrameStack`]).
//! - **Receiver-slot convention.** A caller pushes receiver and arguments; the callee's `base`
//!   is the first argument, the receiver sits at `base - 1`, and a return truncates the stack to
//!   `base - 1` and pushes the result there. Native continuation frames follow the same
//!   convention, which is what lets a callee's result land in the primitive's operand area.
//! - **Generations.** Every push stamps a fresh generation; a [`FrameRef`] is live iff the
//!   frame at its index carries the same stamp. `CannotReturn` for a dead home is a stale
//!   stamp; for a foreign home it is a different process object in the home `Context` (§5.4).
//! - **Every oop the process holds is a root** ([`Roots`]): stack, frame fields, native frame
//!   state, pending transfers, handler activations, dynamic bindings, process-local values and
//!   the selected allocation authorities. Allocation may collect at any time (ADR-003), so the
//!   interpreter keeps live oops in these places, never in Rust locals across an allocation.
//! - **Markers drive unwinding.** [`Process::next_cleanup_above`] finds the innermost
//!   `Unwind` frame whose cleanup has not run; [`Process::arm_cleanup`] marks it done, raises the
//!   cancellation mask, pushes an `UnwindContinue` frame carrying the pending transfer and hands
//!   back the location of the cleanup block for the interpreter to invoke. Dropping frames runs
//!   the `RuntimeCleanup` hooks of native frames (allocation-domain restore, mask release) in
//!   stack order and prunes handler activations whose frames are gone. An `Unwind` frame whose
//!   protected block returns normally becomes [`Marker::MaskedCleanup`]
//!   ([`Process::protected_block_returned`]): its own body runs the cleanup, under the mask too.
//!   The continuation of a cleanup that an accepted cancellation runs is
//!   [`Marker::CancellationCleanup`], that of a cleanup of a transaction scope's abortive exit
//!   [`Marker::AbortCleanup`] (§8.3, §18.4): no non-local return goes past either, and what was
//!   established below — a scope's down to its boundary — has ended; every search walks
//!   [`Process::live_frames_below`].
//! - **Signals and restarts** (§5.5; ADR-040 A, B): a restart is the activation that establishes it
//!   ([`Marker::Restart`]), and the signal of an exception is a frame too
//!   ([`Process::signal_of`]): the restarts it sees are those below that frame
//!   ([`Process::restarts_below`]), and a resumption returns to it.
//! - **Cancellation** (§8): `requested` is set by anyone, delivered only when `mask_depth == 0`
//!   at a safepoint; the runtime raises the mask while a cleanup runs, whether the unwinder or the
//!   `ensure:` activation itself runs it. Once accepted, the process's transfer is under way until
//!   the process ends ([`Process::begin_cancellation`]), as cancelled or, when a failure took that
//!   outcome's place, as failed (§8.9).
//! - **Wait edges** (ADR-011 B.1, §31.1): a parked process carries the [`WaitReason`] it waits
//!   for in [`Process::wait_edge`]; the scheduler sets it at park and clears it at wake, moving it
//!   to [`Process::last_wait`], which the re-executed primitive consumes
//!   ([`Process::take_last_wait`]). Diagnostics report the reason's kind only, never a record
//!   index or a worker. The park itself is a `Resend` native frame ([`NativeKind::Resend`],
//!   ADR-011 B.2): no Rust frame lives across the suspension.
//! - **Structured execution** (ADR-018 A.4; WS-F3): a scope's owner waits on
//!   [`WaitReason::Scope`], a lease's returner on [`WaitReason::Lease`] (both named by their
//!   `mt_core` indices); a callback invocation carries its operation and position in
//!   [`Process::invocation`]; a structured child polls its scope's cancellation word as its own,
//!   sticky ([`Cancellation::sticky`], E.4); the scope boundary is [`Marker::ScopeBoundary`] on a
//!   [`NativeKind::ScopeExit`] frame in [`ScopePhase::Body`] (E.6), whose exit protocol
//!   ([`ScopePhase::Exit`]) runs masked; `TaskScope >> join` and the collections and reductions
//!   join in a [`NativeKind::StructuredJoin`] frame (E.5), masked from its push to its pop, which
//!   accepts the owner's cancellation itself ([`Cancellation::accept_in_join`]) when the owner
//!   was unmasked as it began. A child's admission secures a tag credit ([`Process::tag_credit`],
//!   ADR-018 D.2, G.3).
//! - **Offer channels** (ADR-041 I.2, J; §19.12.8–19.12.12): a supervised process whose signal
//!   found no handler waits on [`WaitReason::Offer`] in a [`NativeKind::OfferWait`] frame above
//!   that signal, nothing unwound ([`OfferPhase`]). In the supervising process an activation marked
//!   [`Marker::Delivery`] is the handling of one offer ([`Process::handled_offers`]). A join gives
//!   its mask up while such an activation runs above it ([`JoinDelivery`]); that of a collection or
//!   a reduction then stops an unwind as a scope's exit frame does.
//! - **Transactions** (ADR-019 A.4; §16–18; slice M5.0 declared, WS-T1.1 builds the attempts
//!   over owner-only state): a process inside a transaction carries its attempt record
//!   ([`Process::attempt`], the module [`attempt`]) beside [`Process::txn`], the one-load test,
//!   and keeps the receiving domain's reserved `TransactionFailure` ([`Process::reserved_failure`],
//!   L.7); both are traced with the process. A transaction's boundary is [`Marker::AbortBoundary`]
//!   on a [`NativeKind::AtomicBoundary`] frame, from the entry to the commit or the rollback; the
//!   frames above it carry the attempt's epoch ([`Process::epoch`], the attempt's id; 0 outside
//!   transactions), so an older frame is told by a smaller one (C.3). The entry checkpoint is
//!   copied from the process and restored into it wholesale ([`attempt::EntryCheckpoint`], C.4).
//!   A queued waiting access holds an [`NativeKind::AccessWait`] frame and parks on
//!   [`WaitReason::Access`] (I.2); the frame's drop hook passes the access's turn on through
//!   [`Process::access_exit`], the session's queues ([`AccessExit`]; WS-A9.2), whatever ends the
//!   access — a fatal end through [`Process::leave_access_waits`]. Inside an attempt a waiting
//!   access never queues (I.3, WS-A9.2b): the attempt retries, and its boundary frame waits at the
//!   retry point ([`RetryWait::Grants`]) registered among the storage's retry waiters, parked on
//!   [`WaitReason::Access`] too; the frame's drop hook leaves the registration on every exit
//!   ([`AccessExit::leave_retry`]).
//! - **Closed children** (ADR-020 A.2; §20, §16.7; slice M6.0 declares, the round-1 streams
//!   build): the attempt record gains its `atomicNested:` layers ([`attempt::Layer`]), a member's
//!   link to its family ([`attempt::MemberLink`]), the family a parent is parked in, the
//!   transaction's root, the witness log, the layers' spare reservation and the consumed
//!   cancellation request, all traced; the module [`family`] declares the family
//!   ([`family::TxFamily`]), its root, frozen view, delta, slots and contributions. Two boundary frames, [`NativeKind::NestedBoundary`] (a layer's, WS-T3.1) and
//!   [`NativeKind::ChildBoundary`] (a member's, WS-F4.1), marked [`Marker::AbortBoundary`] while
//!   their body runs, and the wait [`WaitReason::Turn`] (kind `#turn`, a member waiting for its
//!   establishment or a candidate for its turn), which a [`NativeKind::ReExecute`] frame can wait
//!   on too ([`ReExecuteWait::Turn`]; J.3) — all within `NativeKind`'s 48 bytes, asserted at
//!   compile time. [`Process::pending`] names a waiter's registration in a pending count (I.5).
//!   Slice WS-T3.1 pushes the first of them: `atomicNested:`'s layers ([`Attempt::push_layer`],
//!   the two ownership predicates [`Attempt::owns`] and [`Attempt::owns_innermost`], the quota
//!   charges coalescing above the innermost layer's mark, B.2); [`Process::epoch`] is the
//!   innermost layer's label inside one. Slice WS-F4.1 pushes the members' frame, parks them on
//!   `#turn` and fills the members' fields (`mt_interp::families`).
//! - **Restricted Level 0** (ADR-022 C.2–C.5, D.7; §22.1, §25, §29.1; slice M8.0 declared,
//!   WS-L1.1 built): a process that issues speculative attempts holds its attempt table
//!   ([`Process::level0`], the module [`level0`]: the slots, their shells, the rewind snapshots
//!   and the slot protocol H10), traced with it; a slot's shell is a `Process` of kind
//!   [`ProcessKind::Shell`], without logical identity, whose attempt record is of kind
//!   [`attempt::AttemptKind::Level0`]; the owner waits for a running attempt on
//!   [`WaitReason::Level0`] (kind `#level0`). Without `--level0` every process is
//!   [`ProcessKind::Logical`], every attempt [`attempt::AttemptKind::Transaction`] and no process
//!   has a table.

pub mod attempt;
pub mod family;
mod frame;
pub mod level0;
mod rules;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::attempt::Undone;
use mt_authority::AuthorityContext;
use mt_authority::tm::Location;
use mt_core::{
    AccessWaitIdx, ActorId, AttemptId, CheckpointId, ChildIdx, Deadline, EndpointIdx, LeaseIdx,
    OfferIdx, Oop, Pid, ScopeIdx, ServiceId, Stack,
};
pub use mt_heap::Held;
use mt_heap::{Reached, Roots, Visit};

pub use attempt::{
    Attempt, AttemptKind, ChainMarks, Kept, KeptValue, Labels, Layer, MemberLink, MemberMode,
    OwnedReads, ReadsExhausted, RetryWait, StepMeter, StepPause,
};
pub use frame::{
    AtomicPhase, ChildPhase, ExitTransfer, Failed, FaultCompletion, Frame, FrameKind, FrameRef,
    FrameStack, JoinDelivery, Level0Phase, Marker, NativeKind, NestedPhase, OfferPhase, Pending,
    ReExecuteWait, RuleScope, RunsFor, ScopePhase, SearchBy, TempLocation, Termination,
};
pub use level0::{DropCause, LEVEL0_SLOTS, Level0Issue, Level0Ref, Level0State, Level0Table};
pub use mt_authority::PendingKey;
pub use mt_ledger::{MessageKind, WaitList};

/// What a [`Process`] is (ADR-022 C.2; slices M8.0 and WS-L1.1): a logical process — every
/// process §5.2 names, with its identity, its `Process` object and its place in the scheduler —
/// or the execution **shell** of a speculative attempt, a `Process` without logical identity that
/// only a slot of its owner's attempt table ([`level0::Level0Table`]) and the worker running it
/// hold: `pid` its owner's, never in a scheduler slot, never listed by reflection or diagnostics
/// as a process. `Interpreter::run_for` reads the kind first and runs a shell in the
/// `Speculative` mode (C.4). Since WS-L1.1 a shell's `object` is its owner's `Process` object
/// (C.2 says `Oop::NULL`; departure of slice L1.1): the `Context`s the attempt materialises
/// record it as their `PROCESS`, so a closure an accepted attempt answers belongs to the owner as
/// the inline send's would (§25.3), its home dead as the inline send's home would be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProcessKind {
    /// A logical process (§5.2).
    #[default]
    Logical,
    /// The shell of a speculative attempt of the process `owner` (ADR-022 C.2), in slot `slot`
    /// of the owner's table: what the `Speculative` mode's safepoints poll the owner's drop
    /// request by (H10 step 6).
    Shell {
        /// The owning process's pid (the shell's `pid` too).
        owner: u64,
        /// The slot of the owner's table the attempt occupies.
        slot: u8,
    },
    /// A logical process during the evaluation of a write-once binding's initialization rule
    /// (§4.9.5; ADR-021 F.1's amendment), or a structured child created during one: outside a
    /// transaction `Interpreter::run_for` runs it in the mode that refuses what a transaction
    /// refuses ([`Process::rule_restricts`]). Set by the primitive that begins the evaluation and
    /// restored by the drop hook of its [`NativeKind::RuleExtent`] frame, so that ordinary
    /// execution tests nothing more than the kind it tested before.
    Rule,
}

impl ProcessKind {
    /// Whether this is a speculative attempt's shell: `run_for`'s first test (C.4).
    #[inline]
    pub const fn is_shell(self) -> bool {
        matches!(self, ProcessKind::Shell { .. })
    }

    /// The slot of a shell's attempt in its owner's table, `None` for a logical process.
    #[inline]
    pub const fn shell_slot(self) -> Option<u8> {
        match self {
            ProcessKind::Shell { slot, .. } => Some(slot),
            ProcessKind::Logical | ProcessKind::Rule => None,
        }
    }
}

/// What makes a process a turn of an actor (§13.2; ADR-017 C.1): the actor and the kind of the
/// message the turn runs. Set when the turn's process is materialised (`Interpreter::start_turn`)
/// and read by settlement, which ends the turn (C.4): an init turn's result becomes the
/// behaviour, a one-way turn's failure is reported, a request's outcome is published. The turn's
/// authority is its [`AuthorityContext`]'s `actor` (A.3), not this record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    /// The actor.
    pub actor: ActorId,
    /// The kind of message the turn runs.
    pub kind: MessageKind,
    /// Whether somebody has a handle for the outcome: who has sent a request, or has created the actor with a handle for its
    /// initialization (§15.12.1). Then the outcome arrives there, and is not reported as nobody's.
    pub observed: bool,
}

/// Why a process is parked (ADR-011 B.1): the §31.1 wait edge, carried by
/// [`Process::wait_edge`] while the process waits and by [`Process::last_wait`] once woken.
///
/// A primitive whose condition is unsatisfied registers the process where completion will find
/// it (a record's [`WaitList`], the service table, the timer heap, a checkpoint's hold list) and
/// answers `Park(reason)`; the interpreter pushes a `Resend` frame and the process re-executes
/// the send on wake, re-validating its condition (B.2). Every park is a cancellation point when
/// unmasked (B.4). The payloads are ids, never heap references, so a reason is plain data the
/// collector ignores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaitReason {
    /// `value`, `join`, `exception` or `awaitOutcome` on a pending child.
    Future(ChildIdx),
    /// A `TransferReceiver` claim on a `Pending` endpoint.
    Claim(EndpointIdx),
    /// A lease return waiting for the leases issued beneath it (ADR-018 B.6): a managed wait
    /// with the mask raised, kind `#lease`.
    Lease(LeaseIdx),
    /// An owner waiting for its structured operation to settle — a join, a scope's exit, a
    /// collection or reduction (ADR-018 A.1, E.5–E.6), kind `#scope`.
    Scope(ScopeIdx),
    /// Waiting for mailbox admission (M3, Companion §3).
    Mailbox(ActorId),
    /// Holding at a scripted checkpoint whose predecessors have not been arrived at (A.1).
    Checkpoint(CheckpointId),
    /// A submitted blocking-service operation (`mt-net`) whose completion has not arrived.
    Service(ServiceId),
    /// `clockSleepMillis`, until the deadline on the scheduler's clock: the virtual clock of
    /// reference mode advances to it when nothing else can run, the monotonic one passes it in
    /// real time (B.3; `mt_sched::Clock`).
    Sleep(Deadline),
    /// A waiting shared-storage access (`awaitAt:`, `awaitAt:put:`) queued under a suspending
    /// ordinary grant (§4.14.2; ADR-019 A.4, I.2), a transaction waiting at its retry point for
    /// the grants that suspended such an access inside its attempt (I.3: registered among the
    /// retry waiters of the storage's queue, which the index names, with no ticket), or an
    /// external access waiting on a transaction-local grant (§4.16.6, F.3): a managed wait and a
    /// cancellation point, kind `#access`. Declared by slice M5.0; WS-A9.2, A9.2b and A9.3 park
    /// on it.
    Access(AccessWaitIdx),
    /// A member of the transaction-compatible operation `ScopeIdx` that has handed its outcome
    /// to its family and waits for its establishment, or (M6b) a candidate waiting for its turn
    /// before it admits a nested operation or performs an access a preceding position's grant
    /// decides — parked at a `ReExecute` frame then (ADR-020 A.2, D.1, J.3): kind `#turn`.
    /// `waitChains` follows it to the processes of the unestablished positions before the member
    /// (K.5) and `Scheduler::helper_hint` does not (K.3). Declared by slice M6.0; members park on
    /// it since WS-F4.1, which runs no candidate (M6a).
    Turn(ScopeIdx),
    /// The owner of a speculative attempt waiting at an observation or a barrier for the attempt
    /// in slot `u8` of its table, which a helper runs or a checkpoint holds (ADR-022 C.5, H.1;
    /// §22.4: "a wait suspends the logical continuation rather than retaining an executing
    /// speculative attempt"): a managed wait and a cancellation point, kind `#level0`, parked
    /// under the slot's protocol — `waiting` set and the state re-read before the park
    /// (`mt_sched::Scheduler::park_level0`), the helper waking the owner after it published its
    /// outcome (`wake_level0`). `waitChains` shows it as a known edge to the owner's own attempt,
    /// never a cycle. Declared by slice M8.0; parked on since WS-L1.1.
    Level0(u8),
    /// `RuntimeDiagnostics awaitLowSpaceAfter:` (ADR-032 E.11.4 part 2; slice WS-LS2): waiting for
    /// the heap's low-space signal count to move, registered among the scheduler's low-space
    /// waiters, whom the executor wakes at its scheduling points once the count moved. A
    /// cancellation point, kind `#lowSpace`; it waits for allocation alone, so with every process
    /// parked it is a deadlock as any wait but a service's or a sleep's.
    LowSpace,
    /// A wait without a deadline for the process's event count to move (`processAwaitEvent` with
    /// words in place of milliseconds; ADR-011's amendment "A queue's wait"): for a change of a
    /// shared cell that it watches, as `SharedQueue >> next` waits for an element. A cancellation
    /// point, kind `#change`. Only a process of the session writes a shared cell, so with every
    /// process parked and no service or sleep pending it is a deadlock.
    Change,
    /// A supervised child at its signal point, whose posted offer its supervising execution has
    /// yet to answer (§19.12.8; ADR-041 I.2): a cancellation point, kind `#offer`. The process
    /// keeps its frames, leases and borrows, and no worker.
    Offer(OfferIdx),
    /// The pause of a transaction that conflicts keep discarding (§16.8.2;
    /// `mt_authority::precedence`): a write that one of its marks holds back, before any effect, or
    /// another transaction that asks for the same token at its retry point. Kind `#precedence`; a
    /// request to cancel ends it.
    Precedence,
}

impl WaitReason {
    /// The logical kind of the wait, as `diag.processes` reports it ("waiting on a future"):
    /// `future`, `claim`, `lease`, `scope`, `mailbox`, `checkpoint`, `service`, `sleep`,
    /// `access`, `turn`, `level0`, `lowSpace`, `change`, `offer` or `precedence`.
    pub const fn kind(self) -> &'static str {
        match self {
            WaitReason::Future(_) => "future",
            WaitReason::Claim(_) => "claim",
            WaitReason::Lease(_) => "lease",
            WaitReason::Scope(_) => "scope",
            WaitReason::Mailbox(_) => "mailbox",
            WaitReason::Checkpoint(_) => "checkpoint",
            WaitReason::Service(_) => "service",
            WaitReason::Sleep(_) => "sleep",
            WaitReason::Access(_) => "access",
            WaitReason::Turn(_) => "turn",
            WaitReason::Level0(_) => "level0",
            WaitReason::LowSpace => "lowSpace",
            WaitReason::Change => "change",
            WaitReason::Offer(_) => "offer",
            WaitReason::Precedence => "precedence",
        }
    }

    /// Whether a process of a transaction that waits on this waits for its own family alone: an
    /// owner for its operation's members, a member for its predecessors. Every other wait may need
    /// somebody outside, so a transaction that has the others paused (`mt_authority::precedence`)
    /// lets them go on first. Without a wildcard: a new reason is classified here.
    pub const fn is_for_own_family(self) -> bool {
        match self {
            WaitReason::Scope(_) | WaitReason::Turn(_) => true,
            WaitReason::Future(_)
            | WaitReason::Claim(_)
            | WaitReason::Lease(_)
            | WaitReason::Mailbox(_)
            | WaitReason::Checkpoint(_)
            | WaitReason::Service(_)
            | WaitReason::Sleep(_)
            | WaitReason::Access(_)
            | WaitReason::Level0(_)
            // §19.12.16: never inside a transaction.
            | WaitReason::Offer(_)
            // Forbidden inside one, too.
            | WaitReason::Change
            | WaitReason::LowSpace
            | WaitReason::Precedence => false,
        }
    }

    /// Whether the operation that waits for this reason knows by [`Process::last_wait`] alone that
    /// it has waited: issued again without it, it begins anew. A host call is submitted a second
    /// time, a sleep starts over, a lease's return raises its mask twice. Any other operation finds
    /// its frame or its registration, or looks again at what it waits for: a write that a
    /// transaction's mark holds back has done nothing before it waits, and without `last_wait`,
    /// which lets it pass, it looks at the marks again. An operation of this kind has to be a
    /// barrier of Level 0 before it runs (ADR-022 E.1, H.3 as amended). Without a wildcard, as
    /// [`is_for_own_family`](Self::is_for_own_family).
    pub const fn known_by_last_wait(self) -> bool {
        match self {
            WaitReason::Lease(_)
            | WaitReason::Checkpoint(_)
            | WaitReason::Service(_)
            | WaitReason::Sleep(_) => true,
            WaitReason::Future(_)
            | WaitReason::Claim(_)
            | WaitReason::Scope(_)
            | WaitReason::Mailbox(_)
            | WaitReason::Access(_)
            | WaitReason::Turn(_)
            | WaitReason::Level0(_)
            | WaitReason::LowSpace
            | WaitReason::Change
            | WaitReason::Offer(_)
            | WaitReason::Precedence => false,
        }
    }
}

/// The session's access queues, as the drop hook of a queued waiting access's
/// [`NativeKind::AccessWait`] frame reaches them (ADR-019 I.2, slice WS-A9.2): the frame names its
/// queue and ticket, and whatever ends the access pops it — the access performed, a revalidation
/// that failed, a cancellation delivered at the `Resend` frame above it, the process's fatal end
/// ([`Process::leave_access_waits`]) —, so its ticket leaves the queue and the access to the same
/// slot whose turn it is then is woken: the baton passes on every exit. The primitive that queues
/// the access installs the session's implementation in [`Process::access_exit`]; `mt-process` knows
/// neither the tables nor the scheduler.
///
/// **The retry wait of an attempt** (ADR-019 I.3, slice WS-A9.2b): a transaction's boundary frame
/// waiting at its retry point for the grants over a storage (`AtomicPhase::Retry` with
/// [`RetryWait::Grants`]) is registered among that storage's retry waiters — beside the queue, with
/// no ticket —, and whatever takes the frame off the stack while it waits there — the cancellation
/// the retry point delivers, the fatal end — leaves the registration through
/// [`leave_retry`](Self::leave_retry), so no registration outlives its wait and wakes the process
/// later for another one. The retry-wait hook that registers the process installs the session's
/// implementation here too.
pub trait AccessExit: Send + Sync + std::fmt::Debug {
    /// The access `ticket` of `queue` has ended: its ticket leaves, and the first access left to
    /// the same slot whose wait has ended is woken. Idempotent; allocates nothing (§27.6.8: a fatal
    /// end's settlement runs it).
    fn leave(&self, queue: AccessWaitIdx, ticket: u64);

    /// The retry wait of process `pid` over `storage` has ended (ADR-019 I.3): its registration
    /// among the storage's retry waiters, if any is left, goes; nobody is woken, since retry
    /// waiters hold no turn. Idempotent; allocates nothing (§27.6.8).
    fn leave_retry(&self, storage: Oop, pid: Pid);

    /// The wait of process `pid` for the return of the transaction-local grant `lease` has
    /// ended (ADR-019 F.3; slice WS-A9.3): a `ReExecute` frame or a boundary frame waiting at its
    /// retry point (`RetryWait::Lease`) leaves the stack. Its registration in the grant's lease
    /// queue, if any is left, goes; nobody is woken. Idempotent; allocates nothing (§27.6.8).
    fn leave_lease(&self, lease: LeaseIdx, pid: Pid);

    /// The registrations of process `pid` in the pending counts go (ADR-020 I.5; slice
    /// WS-A10.1): its re-executed operation had its verdict, it was cancelled while it waited, its
    /// transaction ended (the boundary frame left the stack), or it ended fatally
    /// ([`Process::pending`]). Each count released from wakes the transactions waiting for it at
    /// their retry point, and a storage no ordinary waiter waits for any more stops being
    /// pending external. Idempotent; allocates nothing (§27.6.8).
    fn leave_pending(&self, pid: Pid);

    /// The wait of process `pid` at its retry point for the pending count of `key`
    /// (`RetryWait::Pending`; ADR-020 I.5) has ended otherwise than by a release — the
    /// cancellation the retry point delivers, the fatal end —: its registration among the count's
    /// waiters, if any is left, goes; nobody is woken. Idempotent; allocates nothing.
    fn leave_count(&self, key: PendingKey, pid: Pid);
}

/// Lifecycle state of a process (§8.5: exactly one terminal outcome).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessState {
    /// Has frames to run (or is waiting to be stepped).
    Runnable,
    /// The entry activation returned this value.
    Finished(Oop),
    /// Unwound to the bottom by cancellation or an unhandled exception.
    Terminated(Termination),
}

/// External cancellation state (§8.1–8.4, ADR-003): the request word is shared with capability
/// holders; delivery happens at the process's own safepoints when unmasked.
///
/// A structured child's word is its scope's (ADR-018 E.4): every member polls the one word the
/// runtime sets when a child fails or is cancelled, when the owner's cancellation is accepted, at
/// body failure and on an operation-level failure. Such a word is **sticky**
/// ([`Cancellation::sticky`]): delivery records that this process accepted it instead of
/// clearing the shared word, which the other members must still see.
#[derive(Debug)]
pub struct Cancellation {
    requested: Arc<AtomicBool>,
    /// Delivery is deferred while this is non-zero (§8.4); only the runtime raises it.
    pub mask_depth: u32,
    /// Whether the word is shared by the members of a structured operation (E.4).
    sticky: bool,
    /// For a sticky word: whether this process has accepted the request already.
    accepted: bool,
    /// Whether the cancellation control transfer of this process has begun (§8.3;
    /// [`Process::begin_cancellation`]).
    under_way: bool,
}

impl Cancellation {
    /// Fresh, unrequested, unmasked.
    pub fn new() -> Cancellation {
        Cancellation::with_handle(Arc::new(AtomicBool::new(false)))
    }

    /// Unmasked cancellation state over an existing request word: the child record of the
    /// admission ledger holds the same `Arc` (ADR-011 C.3 `ChildRecord.requested`), so
    /// `Task >> cancel` and the process's own safepoints read one word.
    pub fn with_handle(requested: Arc<AtomicBool>) -> Cancellation {
        Cancellation {
            requested,
            mask_depth: 0,
            sticky: false,
            accepted: false,
            under_way: false,
        }
    }

    /// Unmasked cancellation state over a structured operation's word (ADR-018 E.4): the scope
    /// record holds the same `Arc`, and so does a fork's `ChildRecord.requested`. Delivery never
    /// clears it.
    pub fn sticky(word: Arc<AtomicBool>) -> Cancellation {
        Cancellation {
            sticky: true,
            ..Cancellation::with_handle(word)
        }
    }

    /// Re-arms the state over a structured operation's `word`, as [`sticky`](Self::sticky) makes
    /// it, for a re-armed process (ADR-018 G.4): unmasked, not accepted. When the state already
    /// holds that word — a worker re-arms its process for the next invocation of the same
    /// operation — it is kept rather than cloned again, so the word's reference count, which
    /// every worker running the operation shares, is not touched.
    pub fn rearm_sticky(&mut self, word: &Arc<AtomicBool>) {
        if !Arc::ptr_eq(&self.requested, word) {
            self.requested = Arc::clone(word);
        }
        self.mask_depth = 0;
        self.sticky = true;
        self.accepted = false;
        self.under_way = false;
    }

    /// Whether the word is a structured operation's, shared and never cleared by delivery.
    pub fn is_sticky(&self) -> bool {
        self.sticky
    }

    /// The request word itself, which the JIT's compiled polls read after the mask depth, as
    /// [`accept`](Self::accept) does (ADR-036 B.3; slice WS-J1a).
    pub fn request_word(&self) -> &AtomicBool {
        &self.requested
    }

    /// The shared request word (a capability holder's handle).
    pub fn handle(&self) -> Arc<AtomicBool> {
        self.requested.clone()
    }

    /// Records a request (§8.1 stage 1). On a sticky word it reaches every member.
    pub fn request(&self) {
        self.requested.store(true, Ordering::Relaxed);
    }

    /// Whether a request is recorded and not yet accepted by this process.
    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Relaxed) && !(self.sticky && self.accepted)
    }

    /// Accepts delivery at a cancellation point: `true` iff a request is recorded, delivery is
    /// not masked and this process has not accepted it yet. A plain word is consumed; a sticky
    /// one stays set for the other members, and this process records that it accepted it.
    pub fn accept(&mut self) -> bool {
        if self.is_masked() {
            return false;
        }
        self.accept_in_join()
    }

    /// Whether no cancellation is delivered now, because a cleanup runs or a join waits (§8.2, §8.3). The
    /// signal for the bound of the stacks asks the same.
    pub fn is_masked(&self) -> bool {
        self.mask_depth != 0
    }

    /// Whether the cancellation control transfer of this process has begun: it ends with the
    /// process's terminal outcome alone (§8.1, §8.3), whatever failure replaces that outcome
    /// (§8.9).
    pub fn is_under_way(&self) -> bool {
        self.under_way
    }

    /// The process starts anew: a member's re-execution meets its operation's word again (ADR-020
    /// E.5), and a re-armed process has no transfer of an earlier entry send. A plain word is left
    /// as it is. Allocation-free.
    pub fn forget_acceptance(&mut self) {
        self.accepted = false;
        self.under_way = false;
    }

    /// The acceptance of a structured join or a scope's exit (ADR-018 E.5, §10.7): the join
    /// raised the mask itself so that no safepoint unwinds the owner out of its wait, and accepts
    /// a recorded request as C — consumed like [`accept`](Self::accept) — when the owner was
    /// unmasked as the join began (the caller decides that). `true` iff a request was recorded and
    /// not accepted yet; one recorded while the process's transfer is under way asks for what is
    /// taking place already, and is never accepted (§8.4).
    pub fn accept_in_join(&mut self) -> bool {
        if !self.is_requested() || self.under_way {
            return false;
        }
        if self.sticky {
            self.accepted = true;
        } else {
            self.requested.store(false, Ordering::Relaxed);
        }
        true
    }
}

impl Default for Cancellation {
    fn default() -> Self {
        Self::new()
    }
}

/// The runtime-protected per-exception handler bookkeeping: which `on:do:` frame is handling
/// `exception` and which `HandlerRun` continuation waits for a resumption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandlerActivation {
    /// The exception being handled.
    pub exception: Oop,
    /// The `on:do:` frame (marker `Handler { active: true }`).
    pub handler: FrameRef,
    /// The `HandlerRun` native frame above the signal context.
    pub run: FrameRef,
}

/// Up to this many frames a build with assertions compares the walks of an unwinding with plain ones. On a
/// deeper stack the comparison would take the time that they save.
#[cfg(debug_assertions)]
pub const COMPARED_FRAMES: usize = 1 << 14;

/// The marks that an unwinding looks for below a cleanup (`Process::nearest_marked`).
#[derive(Clone, Copy)]
enum Marks {
    /// What decides how the cleanup is marked ([`Process::cleanup_mark`]): the boundary of a transaction, a
    /// layer or a task scope, and the frame of a cancellation's cleanup.
    Deciding = 0,
    /// The frame of a cancellation's cleanup alone.
    Cancellation = 1,
}

impl Marks {
    /// Whether `marker` is one of them.
    #[inline]
    fn holds(self, marker: Marker) -> bool {
        match self {
            Marks::Deciding => matches!(
                marker,
                Marker::AbortBoundary | Marker::ScopeBoundary | Marker::CancellationCleanup
            ),
            Marks::Cancellation => marker == Marker::CancellationCleanup,
        }
    }
}

/// How far down the frames below `frame` have none of a kind of marks: for each of [`Marks`] the lowest
/// index of the stretch, `frame`'s own where nothing is known.
#[derive(Clone, Copy, Debug)]
struct ClearBelow {
    frame: FrameRef,
    down_to: [u32; 2],
}

/// A logical process: identity, state, the logical stack, authority and the per-process state of
/// §5.2.
#[derive(Debug)]
pub struct Process {
    /// The logical process id (48 bits, `mt_core::Pid`; ADR-018 A.1); a shell's is its owner's.
    pub pid: u64,
    /// A logical process or a speculative attempt's shell (ADR-022 C.2; [`ProcessKind`]):
    /// [`ProcessKind::Logical`] for every process of slice M8.0.
    pub kind: ProcessKind,
    /// The application-visible `Process` object (layout `mt_core::layout::process_object`), or
    /// `Oop::NULL` before one exists (and for a shell).
    pub object: Oop,
    /// Lifecycle state.
    pub state: ProcessState,
    /// The frames, bottom first, with the generation counter beside their header (ADR-036 B.10).
    pub frames: FrameStack,
    /// Temporaries and operands of every frame (ADR-036 B.10: `mt_core::Stack`, its header
    /// lent to compiled code).
    pub stack: Stack<Oop>,
    /// The access authority the process executes with (ADR-002).
    pub authority: AuthorityContext,
    /// The authority objects (`RegionControl`s) of `authority.alloc_stack`, parallel to it, for
    /// `AllocationDomain current`.
    pub alloc_authorities: Vec<Oop>,
    /// External cancellation state.
    pub cancel: Cancellation,
    /// Dynamic bindings: `(DynamicBinding object, value)` (§6.3).
    pub dyn_bindings: Vec<(Oop, Oop)>,
    /// Process-local storage: `(ProcessLocal object, value)` (§6.4).
    pub proc_local: Vec<(Oop, Oop)>,
    /// The write-once facilities whose rules were being evaluated by the creator of this
    /// structured child (§4.9.4: a rule's structured descendants are part of its evaluation), each
    /// with whether the rule held the creator to its restriction and so holds the child (§4.9.5;
    /// [`Process::rule_restricts`]). Set when the child materialises; empty for every other process.
    pub rules: Vec<(Oop, bool)>,
    /// Active handler activations, innermost last.
    pub handlers: Vec<HandlerActivation>,
    /// The id of the attempt the process runs in (`None` outside transactions): the one-load
    /// test of a transaction (ADR-019 A.4), equal to [`attempt`](Self::attempt)'s id while there
    /// is one.
    pub txn: Option<AttemptId>,
    /// The record of the attempt the process runs in (ADR-019 B.3; [`attempt::Attempt`]): boxed,
    /// it moves with the process between workers (H1) and is traced with it; `None` outside
    /// transactions. `atomicRun` creates it at an attempt's entry; the commit and the rollback
    /// drop it (WS-T1.1).
    pub attempt: Option<Box<Attempt>>,
    /// The receiving domain's `TransactionFailure` the process reserved at an attempt's entry
    /// (ADR-019 L.7; §27.6.4, §19.11.11): allocated with `Interpreter::runtime_tag`'s tag outside
    /// any attempt, filled without allocating when an export cannot allocate, kept for the next
    /// entry in the same receiving domain while unused; `Oop::NULL` when none is held. A root
    /// while held.
    pub reserved_failure: Oop,
    /// What the attempt that a step limit ended last had kept (ADR-019 B.12 as amended for ADR-T01
    /// B.4 and C.8, TESSERA; [`attempt::Kept`]), until `Transaction privateKeptKey:` answers it, the next
    /// attempt that a limit ends replaces it, or the process ends. Its key is a root while held.
    pub kept: Option<Box<attempt::Kept>>,
    /// The attempt epoch stamped on new frames (ADR-006 hook 3).
    pub epoch: u64,
    /// Interpreter steps executed (diagnostics).
    pub steps: u64,
    /// The base priority band (§6.6, ADR-003: three bands; 1 is the normal band). Never
    /// starves and never overrides mandatory settlement.
    pub priority: u8,
    /// The wait edge (§31.1, ADR-011 B.1): what the process is parked on, set by the scheduler
    /// at park and cleared at wake; `None` while runnable or running.
    pub wait_edge: Option<WaitReason>,
    /// The reason the process was just woken from, for the re-executed primitive to consume
    /// with [`take_last_wait`](Self::take_last_wait); `None` otherwise.
    pub last_wait: Option<WaitReason>,
    /// The admission-ledger record of this process (ADR-003 `child: LedgerIdx`; ADR-011 C.3):
    /// every scheduled process has one from acceptance to settlement, `None` for a process a
    /// host steps outside the scheduler.
    pub child: Option<ChildIdx>,
    /// The pid of the process whose work this one is part of (slice WS-K77; ADR-011 C.3): its
    /// own for a root process, a host-admitted one and an actor's turn, its creator's origin for
    /// a child — a Task, a `future`, a scope's fork, an invocation —, copied at creation (one
    /// word) and recorded in the child's ledger record, so that a host finds what a process began
    /// however many of the creators in between settled.
    pub origin: u64,
    /// Whether a host admitted the process (`Executor::admit`/`readmit`): settled, it stays in
    /// its scheduler slot with its raw outcome for the host to read and re-arm; any other
    /// process — a child, whose handle carries its outcome — is forgotten at settlement
    /// (ADR-011 A.2). Carried by the process so that settlement asks no shared table.
    pub hosted: bool,
    /// Whether the executor has recorded the current ledger record as running
    /// (`Ledger::mark_running`, once per record rather than at every pick).
    pub marked_running: bool,
    /// The endpoint a transfer-mode child publishes its result to (ADR-011 C.6), fixed at
    /// acceptance; `None` for a repeated result. A copy of the ledger record's result mode, so
    /// that settlement does not look the record up for it.
    pub transfer_endpoint: Option<mt_core::EndpointIdx>,
    /// The actor turn this process runs (ADR-017 C), fixed when the turn starts; `None` for
    /// every other process.
    pub turn: Option<Turn>,
    /// The structured operation and position this process is the callback invocation of
    /// (ADR-018 A.4, F.3), fixed when the invocation materialises; `None` for every other
    /// process. A fork keeps [`child`](Self::child) instead, and its record names the scope.
    pub invocation: Option<(ScopeIdx, u32)>,
    /// The `ResourceExhausted` an allocation lease's holder keeps reserved for the heap's refusal
    /// of an allocation under the lease (ADR-018 C.6, §27.6.5): allocated in the home region when
    /// the process selects a lease, signalled without allocating it when the heap refuses, and
    /// replenished after use; `Oop::NULL` when none is held.
    pub reserved_exhaustion: Oop,
    /// The bytes of the two stacks at which the process ends, once a `ResourceExhausted` for their bound
    /// has been signalled in it and until they are within the bound again; 0 otherwise (ADR-003's
    /// amendment "the bound of a process's stacks").
    pub stack_end: usize,
    /// Whether the stacks give storage back whenever the unwinding has left little of it in use: from the signal
    /// for their bound until they are small. A stack that was never signalled keeps its storage, however deep the
    /// process was, since it will be as deep again ([`trim_stacks`](Self::trim_stacks)).
    pub gives_storage_back: bool,
    /// What an unwinding has found clear of marks below the frames whose cleanups or exits run, the lowest
    /// frame first (`Process::nearest_marked`; ADR-003's amendment "an unwinding walks the stack once"). No
    /// oops. Notes of frames that have gone are the last ones, and go when it is next asked.
    clear_below: Vec<ClearBelow>,
    /// The frames that the unwinding's walks have looked at, for the tests: through many cleanups each
    /// frame a few times, and not once for each cleanup.
    #[cfg(debug_assertions)]
    pub frames_looked_at: u64,
    /// Whether the process holds an unspent tag credit its admission secured (ADR-018 D.2,
    /// G.3): the tag of the home region it creates should it ever allocate in its default
    /// domain. A child's region is created at that first allocation (`Interpreter::home_tag`,
    /// WS-A7), which spends the credit; settlement hands an unspent one back (D.3). `false` for a
    /// process whose region exists from the start — a host's process, a turn.
    pub tag_credit: bool,
    /// The session's access queues, which the drop hook of a queued waiting access's frame calls
    /// (ADR-019 I.2; [`AccessExit`]): installed by the primitive that first queues an access of
    /// the process, `None` before, and taken by [`leave_access_waits`](Self::leave_access_waits).
    pub access_exit: Option<Arc<dyn AccessExit>>,
    /// The waiter's registration in a pending count (ADR-020 I.5, A.2; slice WS-A10.1): the
    /// footprint or storage whose count holds the process — the latest it registered in —, set
    /// when the process waits for a transaction-local grant's return: an ordinary execution
    /// parked at a `ReExecute` frame or a primitive's `Resend` frame, its registration released by
    /// the re-executed operation itself once it has its verdict, a cancellation or the process's
    /// end; a transaction at its retry point (`RetryWait::Lease`), registered with its age and
    /// released when the transaction ends — its boundary frame leaves the stack — or the process
    /// does. The tables keep the registrations ([`AccessExit::leave_pending`] releases every one of
    /// the process's); a local ticket of a storage's queue registers with its ticket instead. A
    /// root while it names a storage.
    pub pending: Option<PendingKey>,
    /// The ticket of the process's access to a slot of an object of a shared region that waits inside a
    /// waiting-access selection (§4.14.5, §4.14.2 "Waiting order"): its queue and its number. Set when
    /// the access begins to wait, and kept until it has its verdict, so that nobody who began to wait
    /// later goes first. It leaves as [`pending`](Self::pending) does.
    pub access_ticket: Option<(AccessWaitIdx, u64)>,
    /// How far the process's field-for-field copy into a shared region has come that waits for a grant, outside an
    /// attempt (§28.2, [`CopyBegun`]). Set as it parks, taken as its send is issued again, and gone with the
    /// wait, as [`access_ticket`](Self::access_ticket) is.
    pub copying: Option<CopyBegun>,
    /// The process's attempt table of restricted Level 0 (ADR-022 C.2; [`level0::Level0Table`]):
    /// allocated at its first candidate send (slice WS-L1.1), `None` before and in every process
    /// of a session without `--level0`. An `Arc`, not C.2's `Box`: the helpers running its
    /// slots' shells reach the slots' words while the owner runs, and the table is freed after
    /// the last hand-back (C.8).
    /// Its snapshots, results and the shells in its slots are traced with the process (D.7).
    pub level0: Option<Arc<level0::Level0Table>>,
    /// How many `RuntimeDiagnostics withoutLevelZeroDo:` extents the process is in (ADR-022 N.1,
    /// F.2; slice WS-L1.2): candidacy is off while it is not 0, tested at the head of a candidate
    /// send's consideration. Raised by the primitive `level0WithoutDo` when it pushes its
    /// [`NativeKind::Level0Without`] frame, lowered by that frame's drop hook on every exit of
    /// the block — its return, a non-local return, an unwind, a cancellation. An exhaustion of
    /// broader Level 0 and an error met beside a live attempt count here too, until a frame has
    /// returned ([`Level0Table::exhaustion_frame`](level0::Level0Table::exhaustion_frame)).
    pub level0_off: u16,
    /// The record a process keeps after its first chain of broader Level 0 (ADR-028 B.3; slice
    /// WS-L2.1): its logs cleared — no oop left in them, nothing to trace —, their capacity kept up
    /// to ADR-019 M's `KEPT_ENTRIES`, taken for the next chain's opening instead of a fresh
    /// allocation. `None` before the first chain and in every session but `--level0=broad`'s.
    pub level0_spare: Option<Box<Attempt>>,
}

/// What a field-for-field copy into a selected shared region has behind it when it waits for a grant (§28.2, the
/// four steps; ADR-019's amendment "the waiting allocation"). It is issued again from its start, and what is
/// behind it is not done twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyBegun {
    /// Its destination has admitted it, step 1, and a read of its receiver waits. It asks for the destination
    /// only once it has read, or it would lose the turn of the slot that it waits for (§4.14.2).
    Admitted,
    /// Every field is read and validated, steps 2 and 3, and the acceptance waits. This is the object, complete:
    /// storage that nobody has seen, and no member of the region before the copy answers it.
    Filled(Oop),
}

impl Process {
    /// A runnable process with an empty stack.
    pub fn new(pid: u64, object: Oop, authority: AuthorityContext) -> Process {
        Process {
            pid,
            kind: ProcessKind::Logical,
            object,
            state: ProcessState::Runnable,
            frames: FrameStack::new(),
            stack: Stack::new(),
            authority,
            alloc_authorities: Vec::new(),
            cancel: Cancellation::new(),
            dyn_bindings: Vec::new(),
            proc_local: Vec::new(),
            rules: Vec::new(),
            handlers: Vec::new(),
            txn: None,
            attempt: None,
            reserved_failure: Oop::NULL,
            kept: None,
            epoch: 0,
            steps: 0,
            priority: 1,
            wait_edge: None,
            last_wait: None,
            child: None,
            origin: pid,
            hosted: false,
            marked_running: false,
            transfer_endpoint: None,
            turn: None,
            invocation: None,
            reserved_exhaustion: Oop::NULL,
            stack_end: 0,
            gives_storage_back: false,
            clear_below: Vec::new(),
            #[cfg(debug_assertions)]
            frames_looked_at: 0,
            tag_credit: false,
            access_exit: None,
            pending: None,
            access_ticket: None,
            copying: None,
            level0: None,
            level0_off: 0,
            level0_spare: None,
        }
    }

    /// Re-arms a settled process as a new logical process (ADR-018 G.4, the re-armed native
    /// process; WS-A7): every field as [`Process::new`] sets it — `pid`, `object` and
    /// `authority` given — but the cancellation state, which the caller re-arms over the new
    /// process's word ([`Cancellation::rearm_sticky`]); the frame, stack, binding, local and
    /// handler vectors emptied but keeping their capacity, so a short invocation allocates none
    /// of them. The frame generation goes on counting, so a [`FrameRef`] of an earlier life
    /// never denotes a frame of this one.
    pub fn rearm(&mut self, pid: u64, object: Oop, authority: AuthorityContext) {
        self.empty();
        // Exhaustive, so that a field added to `Process` must be re-armed here too.
        let Process {
            pid: own_pid,
            kind,
            object: own_object,
            state,
            frames: _,
            stack: _,
            authority: own_authority,
            alloc_authorities: _,
            cancel: _,
            dyn_bindings: _,
            proc_local: _,
            rules: _,
            handlers: _,
            txn,
            attempt,
            reserved_failure,
            kept,
            epoch,
            steps,
            priority,
            wait_edge,
            last_wait,
            child,
            origin,
            hosted,
            marked_running,
            transfer_endpoint,
            turn,
            invocation,
            reserved_exhaustion,
            stack_end,
            gives_storage_back,
            clear_below,
            #[cfg(debug_assertions)]
                frames_looked_at: _,
            tag_credit,
            access_exit,
            pending,
            access_ticket,
            copying,
            level0,
            level0_off,
            // ADR-028 B.3: a cleared chain record holds no oop and is kept for the next life.
            level0_spare: _,
        } = self;
        *own_pid = pid;
        *kind = ProcessKind::Logical;
        *own_object = object;
        *state = ProcessState::Runnable;
        *own_authority = authority;
        *txn = None;
        *attempt = None;
        *reserved_failure = Oop::NULL;
        *kept = None;
        *epoch = 0;
        *steps = 0;
        *priority = 1;
        *wait_edge = None;
        *last_wait = None;
        *child = None;
        *origin = pid;
        *hosted = false;
        *marked_running = false;
        *transfer_endpoint = None;
        *turn = None;
        *invocation = None;
        *reserved_exhaustion = Oop::NULL;
        *stack_end = 0;
        *gives_storage_back = false;
        clear_below.clear();
        *tag_credit = false;
        *access_exit = None;
        *pending = None;
        *access_ticket = None;
        *copying = None;
        *level0 = None;
        *level0_off = 0;
    }

    /// Empties the vectors that hold oops — frames, stack, authorities, bindings, locals,
    /// handlers — keeping their capacity, but for the stacks' after a signal for their bound, and drops the
    /// `Process` object reference and the attempt table: a settled process kept for re-arming holds no oop a
    /// collection would have to know of.
    pub fn empty(&mut self) {
        self.frames.clear();
        self.stack.clear();
        if self.gives_storage_back {
            self.trim_stacks();
        }
        self.alloc_authorities.clear();
        self.dyn_bindings.clear();
        self.proc_local.clear();
        self.rules.clear();
        self.handlers.clear();
        self.object = Oop::NULL;
        self.reserved_exhaustion = Oop::NULL;
        // No attempt outlives its process (ADR-019 B.7); the reservation goes with it.
        self.attempt = None;
        self.reserved_failure = Oop::NULL;
        self.kept = None;
        self.copying = None;
        // Nor a speculative one (ADR-022 C.8): the table goes with its owner, a helper's hand-back
        // the last to let it go.
        self.level0 = None;
        self.state = ProcessState::Runnable;
    }

    /// Whether the storage of one of the two stacks is large ([`mt_core::Stack::is_large`]): two loads
    /// and two compares, once for each quantum.
    #[inline(always)]
    pub fn has_large_stacks(&self) -> bool {
        self.frames.is_large() || self.stack.is_large()
    }

    /// The bytes in use in the two stacks, the frames and the values.
    pub fn stack_bytes(&self) -> usize {
        self.frames.bytes() + self.stack.bytes()
    }

    /// Room for a quantum of `steps` steps in each stack that is large, up to `end` bytes for both as far
    /// as it may be chosen: a stack that has too little doubles, or takes what is left up to `end`. One
    /// whose storage is mapped takes four times what it uses: the pages above that cost nothing, and its
    /// last copy, which holds both storages for a moment, lies mostly well below its largest size. A stack
    /// that is not large grows in its pushes. Answers the steps that have room: fewer than `steps` where
    /// the system refuses the storage, and 0 where hardly any is left.
    ///
    /// A step pushes one frame, a signal some more, and few values; an activation with many temporaries
    /// may need more than this, which [`mt_core::Stack`] then finds for itself.
    #[must_use]
    pub fn secure_stacks(&mut self, steps: u32, end: usize) -> u32 {
        self.secure_within(steps as usize, end) as u32
    }

    /// [`secure_stacks`](Self::secure_stacks) for any number of steps.
    fn secure_within(&mut self, steps: usize, end: usize) -> usize {
        /// The fewest steps that a quantum is worth beginning with.
        const FEWEST: usize = 64;
        /// The steps of `wanted` that have room in `stack`, at `each` elements a step and `beside` more.
        fn secure<T: Copy>(
            stack: &mut mt_core::Stack<T>,
            wanted: usize,
            (each, beside): (usize, usize),
            left: usize,
            ahead: bool,
        ) -> usize {
            let len = stack.len();
            let needed = len.saturating_add(wanted * each + beside);
            if !stack.is_large() || stack.capacity() >= needed {
                return wanted;
            }
            let most = len.saturating_add(left / std::mem::size_of::<T>());
            let times = |n: usize| most.min(len.saturating_mul(n)).max(needed);
            // From a quarter of all that it may use, all of it, so that no copy comes near the end.
            let mapped = if times(4) >= most / 4 {
                most.max(needed)
            } else {
                times(4)
            };
            if ahead && stack.try_map_total(mapped)
                || stack.try_reserve_total(times(2))
                || stack.try_reserve_total(needed)
            {
                return wanted;
            }
            ((stack.capacity() - len).saturating_sub(beside) / each).min(wanted)
        }
        let left = end.saturating_sub(self.stack_bytes());
        // While storage is given back none is taken ahead: the end of the quantum would give it back again,
        // with a copy each time.
        let ahead = !self.gives_storage_back;
        let frames = secure(&mut self.frames, steps, (1, 256), left, ahead);
        let values = secure(&mut self.stack, steps, (4, 1024), left, ahead);
        match frames.min(values) {
            all if all == steps => steps,
            0..FEWEST => 0,
            some => some,
        }
    }

    /// Gives the storage back that the stacks no longer need after the signal for their bound
    /// ([`mt_core::Stack::trim`]): each time when less than a quarter of it is in use, until they are small.
    pub fn trim_stacks(&mut self) {
        let held = self.frames.capacity() * std::mem::size_of::<Frame>()
            + self.stack.capacity() * std::mem::size_of::<Oop>();
        if self.stack_bytes() < held / 4 {
            self.frames.trim();
            self.stack.trim();
            self.gives_storage_back = self.has_large_stacks();
        }
    }

    /// Takes the reason the process was just woken from (ADR-011 B.1): the resumed primitive
    /// finds its completion by it (a service primitive takes `Service(id)`'s result, B.3) and
    /// the slot is cleared, so a later unrelated park sees `None`.
    pub fn take_last_wait(&mut self) -> Option<WaitReason> {
        self.last_wait.take()
    }

    /// A reference to the frame at `index` (which must exist).
    pub fn frame_ref(&self, index: usize) -> FrameRef {
        FrameRef {
            index: index as u32,
            generation: self.frames[index].generation,
        }
    }

    /// Whether `r` still denotes a frame on the stack.
    pub fn is_live(&self, r: FrameRef) -> bool {
        self.live_index(r).is_some()
    }

    /// The index of the frame `r` denotes, if it is live.
    pub fn live_index(&self, r: FrameRef) -> Option<usize> {
        let index = r.index as usize;
        self.frames
            .get(index)
            .filter(|f| f.generation == r.generation)
            .map(|_| index)
    }

    /// The step limit in force (ADR-019 B.12 as amended for ADR-T01 H3, TESSERA): the least
    /// limit of the live meters of the attempt's record that count, after dropping the meters
    /// above the innermost live one whose frames are gone; `None` without a record, without a
    /// live meter, or when every live meter is paused. The frames die innermost first and a
    /// meter's frame lies above the frames of the meters recorded before it, so the live meters
    /// are a prefix of [`Attempt::meters`], and the innermost live one's `floor` is the least
    /// limit among them (slice tessera-hood-stepcharge, T47: a pause or a charge can make an outer
    /// limit the least, so the meters keep their floors). One load and one compare when the record
    /// has no meter: `run_for`'s dispatch asks it while `Process.txn` is set.
    #[inline]
    pub fn step_limit(&mut self) -> Option<u64> {
        let attempt = self.attempt.as_deref_mut()?;
        while let Some(meter) = attempt.meters.last() {
            let live = self
                .frames
                .get(meter.frame.index as usize)
                .is_some_and(|f| f.generation == meter.frame.generation);
            // A meter of words stands until its wrapper has asked for its end.
            if live || meter.limits_words() {
                return meter.floor;
            }
            attempt.meters.pop();
        }
        None
    }

    /// Drops the meters of words whose block has ended (ADR-019 B.12's amendment "a limit on what a run
    /// allocates"), innermost first, with the dead ones of steps above them. Answers `true` at the first
    /// one that the attempt has passed, which then ends there: a run that goes on has never allocated
    /// more than its limit. The caller has counted the words up to now ([`Attempt::count_words`]).
    pub fn end_word_meters(&mut self) -> bool {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return false;
        };
        while let Some(meter) = attempt.meters.last() {
            let live = self
                .frames
                .get(meter.frame.index as usize)
                .is_some_and(|f| f.generation == meter.frame.generation);
            if live {
                return false;
            }
            if meter.limits_words() && attempt.words > meter.words {
                return true;
            }
            attempt.meters.pop();
        }
        false
    }

    /// Whether a meter of the attempt's record is live, paused or not (ADR-019 B.12 as amended;
    /// the refusal of the family-starting rows, which stays as H3 built it whatever is paused).
    pub fn has_live_meter(&mut self) -> bool {
        self.prune_step_records();
        self.attempt
            .as_deref()
            .is_some_and(|a| !a.meters.is_empty())
    }

    /// Drops what of the attempt's step records is gone (ADR-019 B.12 as amended again for
    /// ADR-T01 H3, T47, TESSERA): first the pauses whose activation is gone, innermost first,
    /// each ended at the current step count as its end would have ended it — a pause's activation
    /// dies without its `ensure:` end only where the record dies too (a step-limit abort, a
    /// retry), so this is a guard —, then the meters above the innermost live one whose frames
    /// are gone. Before a meter or a pause is recorded, so that the live ones stay a prefix, and
    /// before the record's keys are traced, so that no dead meter's key is (one opened inside an
    /// `atomicNested:` layer may lie in the layer's discarded chunks).
    pub fn prune_step_records(&mut self) {
        let steps = self.steps;
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return;
        };
        let live = |r: FrameRef| {
            self.frames
                .get(r.index as usize)
                .is_some_and(|f| f.generation == r.generation)
        };
        let dead_pauses = attempt
            .pauses
            .iter()
            .rposition(|p| live(p.frame))
            .map_or(0, |i| i + 1);
        attempt.resume_pauses(dead_pauses, steps);
        while attempt
            .meters
            .last()
            .is_some_and(|m| !live(m.frame) && !m.limits_words())
        {
            attempt.meters.pop();
        }
    }

    /// Ends the pauses of the attempt's record whose activations lie above frame `index`, at the
    /// current step count (ADR-019 B.12 as amended again for ADR-T01 H3, T47, TESSERA): a handler
    /// search moving below a pause's activation — to ask an `on:do:` frame below it, or to end at
    /// a boundary or the bottom of the stack — ends it as an unwinding through it would, so that
    /// no handler, predicate or default action outside the pause runs uncounted. Answers whether
    /// one ended (the caller then answers `Step::ModeSwitch`, so that the clamp is read again).
    /// `allocated` is asked for the words allocated and not yet counted, if one ends. One load
    /// without a pause.
    pub fn end_pauses_above(&mut self, index: usize, allocated: impl FnOnce() -> u64) -> bool {
        let steps = self.steps;
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return false;
        };
        let Some(first) = attempt
            .pauses
            .iter()
            .position(|p| p.frame.index as usize > index)
        else {
            return false;
        };
        attempt.count_words(allocated());
        attempt.resume_pauses(first, steps)
    }

    /// Counts for the attempt's meters of words what `heap` has allocated under their limit since it was
    /// asked last, and whether it has refused anything: before a meter or a pause begins or ends within
    /// a stretch of steps.
    pub fn count_allocated(&mut self, heap: &mut mt_heap::Heap) {
        if let Some(attempt) = self.attempt.as_deref_mut() {
            attempt.count_words(heap.take_allocated());
            if heap.refused_by_run_limit() {
                attempt.refused_words();
            }
        }
    }

    /// Ends the pause of the attempt's record whose activation's generation is `token`, and every
    /// pause inside it, at the current step count (ADR-019 B.12 as amended again for ADR-T01 H3,
    /// T47, TESSERA; `transactionStepResume`, the end of `uncounted:key:`): answers whether one
    /// ended — none when a handler search ended it already, or outside the attempt that began it.
    pub fn resume_pause(&mut self, token: u64) -> bool {
        let steps = self.steps;
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return false;
        };
        let Some(index) = attempt
            .pauses
            .iter()
            .rposition(|p| p.frame.generation == token)
        else {
            return false;
        };
        attempt.resume_pauses(index, steps)
    }

    /// Index of the top frame, if any.
    pub fn top_index(&self) -> Option<usize> {
        self.frames.len().checked_sub(1)
    }

    /// Pushes a frame, stamping its generation and epoch; answers its reference.
    pub fn push_frame(&mut self, mut frame: Frame) -> FrameRef {
        frame.generation = self.frames.next_generation();
        frame.epoch = self.epoch;
        self.frames.push(frame);
        self.frame_ref(self.frames.len() - 1)
    }

    /// Where temporary `i` of frame `index` lives (`context_named_slots` is the number of named
    /// slots of a `Context`, `mt_core::layout::context::NAMED_SLOTS`).
    pub fn temp_location(
        &self,
        index: usize,
        i: usize,
        context_named_slots: usize,
    ) -> TempLocation {
        let f = &self.frames[index];
        if f.context.is_null() {
            TempLocation::Stack(f.base as usize + i)
        } else {
            TempLocation::Context {
                context: f.context,
                slot: context_named_slots + i,
            }
        }
    }

    /// Pops the top frame, running its drop hook; the value stack is left to the caller.
    pub fn pop_frame(&mut self) -> Option<Frame> {
        let frame = self.frames.pop()?;
        self.run_drop_hook(&frame);
        Some(frame)
    }

    /// The bounded, non-allocating hook of a frame that is leaving the stack. An `ensure:`
    /// activation whose protected block had completed ([`Marker::MaskedCleanup`]) releases the
    /// cancellation mask it held for its cleanup. A native frame releases the mask held for a
    /// cleanup the unwinder runs, a structured join or a scope's exit (ADR-018 E.5–E.6),
    /// restores the allocation domain of a native `allocateDuring:` (§4.12.2 mandatory
    /// cleanup), gives back the reservation of a crossing's delivery ([`NativeKind::Crossed`]), passes a queued waiting access's turn on (ADR-019 I.2: its ticket leaves the
    /// queue through [`access_exit`](Self::access_exit), the next whose wait has ended woken), and
    /// leaves the registration of a transaction's boundary frame that waits at its retry point
    /// for the grants over a storage (I.3, [`AccessExit::leave_retry`]), a grant's return (F.3)
    /// or a pending count (ADR-020 I.5, [`AccessExit::leave_count`]). A transaction's boundary
    /// frame leaves the stack when the transaction ends — committed, aborted, cancelled, ended
    /// fatally —, which releases the transaction's registrations in the pending counts
    /// ([`pending`](Self::pending), [`AccessExit::leave_pending`]; I.5: "or when the transaction
    /// ends").
    pub fn run_drop_hook(&mut self, frame: &Frame) {
        if let FrameKind::Native(NativeKind::AtomicBoundary { .. }) = frame.kind
            && self.pending.take().is_some()
            && let Some(exit) = &self.access_exit
        {
            exit.leave_pending(Pid(self.pid));
        }
        if let FrameKind::Native(kind) = frame.kind {
            match kind {
                // A join whose owner handles an offer has lowered its mask (ADR-041 J.2).
                NativeKind::UnwindContinue(_)
                | NativeKind::StructuredJoin {
                    delivery: JoinDelivery::None,
                    ..
                }
                | NativeKind::ScopeExit {
                    phase: ScopePhase::Exit { .. },
                    ..
                } => {
                    self.cancel.mask_depth = self.cancel.mask_depth.saturating_sub(1);
                }
                NativeKind::AllocateDuring { depth } => self.restore_allocation(depth as usize),
                // The next transaction's entry takes the reservation again, if the process has got none
                // meanwhile (ADR-019 L.7).
                NativeKind::Crossed { reserved, .. } | NativeKind::Forwarded { reserved, .. }
                    if self.reserved_failure.is_null() =>
                {
                    self.reserved_failure = reserved;
                }
                // The governor `faultInject` installed is removed on every exit of its block.
                NativeKind::FaultScope => mt_ledger::clear_governor(),
                // ADR-022 N.1 (slice WS-L1.2): `withoutLevelZeroDo:`'s extent ends, whatever ends
                // it — the block's return, a non-local return, an unwind, a cancellation.
                NativeKind::Level0Without => {
                    self.level0_off = self.level0_off.saturating_sub(1);
                }
                // §4.9.5: a rule's extent ends, whatever ends it, and its restriction with it.
                NativeKind::RuleExtent { outer, .. } => {
                    self.kind = if outer {
                        ProcessKind::Rule
                    } else {
                        ProcessKind::Logical
                    };
                }
                NativeKind::AccessWait { queue, ticket } => {
                    if let Some(exit) = &self.access_exit {
                        exit.leave(queue, ticket);
                    }
                }
                NativeKind::AtomicBoundary {
                    phase:
                        AtomicPhase::Retry {
                            wait: RetryWait::Grants { storage, .. },
                            ..
                        },
                } => {
                    if let Some(exit) = &self.access_exit {
                        exit.leave_retry(storage, Pid(self.pid));
                    }
                }
                // ADR-020 I.5 (WS-A10.1): a transaction's wait for a pending count ends.
                NativeKind::AtomicBoundary {
                    phase:
                        AtomicPhase::Retry {
                            wait: RetryWait::Pending { key, .. },
                            ..
                        },
                } => {
                    if let Some(exit) = &self.access_exit {
                        exit.leave_count(key, Pid(self.pid));
                    }
                }
                // ADR-019 F.3 (WS-A9.3): a wait for a transaction-local grant's return ends. A
                // turn's wait (ADR-020 J.3) holds no registration before WS-F4.2.
                NativeKind::ReExecute {
                    wait: ReExecuteWait::Lease(lease),
                }
                | NativeKind::AtomicBoundary {
                    phase:
                        AtomicPhase::Retry {
                            wait: RetryWait::Lease { lease },
                            ..
                        },
                } => {
                    if let Some(exit) = &self.access_exit {
                        exit.leave_lease(lease, Pid(self.pid));
                    }
                }
                _ => {}
            }
        } else if frame.marker == Marker::MaskedCleanup {
            self.cancel.mask_depth = self.cancel.mask_depth.saturating_sub(1);
        }
    }

    /// The fatal end of a process that still holds queued waiting accesses (ADR-019 I.2: "the
    /// process's fatal end"): settlement does not unwind such a process, so it runs the hook of
    /// every [`NativeKind::AccessWait`] frame left on the stack — each ticket leaves its queue,
    /// the turn passing on — and of a boundary frame waiting at its retry point for grants (I.3:
    /// its registration leaves) — or for a transaction-local grant (F.3: a `ReExecute` frame, a
    /// boundary frame's lease wait) or a pending count (ADR-020 I.5) —, releases the process's
    /// registrations in the pending counts ([`pending`](Self::pending): the process ends), and
    /// forgets [`access_exit`](Self::access_exit), so frames dropped later call nothing again.
    /// The frames themselves stay. Allocates nothing.
    pub fn leave_access_waits(&mut self) {
        self.copying = None;
        let Some(exit) = self.access_exit.take() else {
            return;
        };
        if self.pending.take().is_some() {
            exit.leave_pending(Pid(self.pid));
        }
        if let Some((queue, ticket)) = self.access_ticket.take() {
            exit.leave(queue, ticket);
        }
        for frame in self.frames.iter().rev() {
            match frame.kind {
                FrameKind::Native(NativeKind::AccessWait { queue, ticket }) => {
                    exit.leave(queue, ticket);
                }
                FrameKind::Native(NativeKind::AtomicBoundary {
                    phase:
                        AtomicPhase::Retry {
                            wait: RetryWait::Grants { storage, .. },
                            ..
                        },
                }) => exit.leave_retry(storage, Pid(self.pid)),
                FrameKind::Native(NativeKind::AtomicBoundary {
                    phase:
                        AtomicPhase::Retry {
                            wait: RetryWait::Pending { key, .. },
                            ..
                        },
                }) => exit.leave_count(key, Pid(self.pid)),
                FrameKind::Native(
                    NativeKind::ReExecute {
                        wait: ReExecuteWait::Lease(lease),
                    }
                    | NativeKind::AtomicBoundary {
                        phase:
                            AtomicPhase::Retry {
                                wait: RetryWait::Lease { lease },
                                ..
                            },
                    },
                ) => exit.leave_lease(lease, Pid(self.pid)),
                _ => {}
            }
        }
    }

    /// Restores the selection stack and its authority objects to `depth`.
    pub fn restore_allocation(&mut self, depth: usize) {
        self.authority.restore_selection_depth(depth);
        self.alloc_authorities.truncate(depth);
    }

    /// Local return: pops the top frame, truncates the stack to its receiver slot and pushes
    /// `value` there. Answers the popped frame, or `None` when there was none.
    pub fn return_value(&mut self, value: Oop) -> Option<Frame> {
        let frame = self.pop_frame()?;
        self.stack.truncate(frame.receiver_slot());
        self.stack.push(value);
        self.prune_handlers();
        Some(frame)
    }

    /// Pops every frame above `index` (keeping `index`), innermost first, running drop hooks,
    /// and truncates the value stack to the receiver slot of the lowest dropped frame.
    pub fn drop_frames_above(&mut self, index: usize) {
        let mut lowest = None;
        while self.frames.len() > index + 1 {
            if let Some(f) = self.pop_frame() {
                lowest = Some(f.receiver_slot());
            }
        }
        if let Some(slot) = lowest {
            self.stack.truncate(slot);
        }
        self.prune_handlers();
    }

    /// Pops every frame, running drop hooks, and empties the stack.
    pub fn drop_all_frames(&mut self) {
        while self.pop_frame().is_some() {}
        self.stack.clear();
        self.handlers.clear();
    }

    /// The innermost `Unwind` frame at or above `floor` whose cleanup has not yet run.
    pub fn next_cleanup_above(&self, floor: usize) -> Option<usize> {
        (floor..self.frames.len())
            .rev()
            .find(|&i| matches!(self.frames[i].marker, Marker::Unwind { done: false }))
    }

    /// The protected block of the frame `index` returned normally into it: an `Unwind` frame whose
    /// cleanup has not run is marked [`Marker::MaskedCleanup`] and raises the cancellation mask,
    /// before any safepoint can lie between the block's end and the cleanup's first send, so that
    /// the cleanup runs, once and whole (§8.3, §8.5). The mask falls when the frame leaves the
    /// stack, however it leaves ([`run_drop_hook`](Self::run_drop_hook)); a request recorded
    /// meanwhile is delivered at the next safepoint after that. `ifCurtailed:` has no send left,
    /// so its mask covers its own return alone. Any other frame is left as it is.
    #[inline(always)]
    pub fn protected_block_returned(&mut self, index: usize) {
        let marker = &mut self.frames[index].marker;
        if let Marker::Unwind { done: false } = marker {
            *marker = Marker::MaskedCleanup;
            self.cancel.mask_depth += 1;
            // `run_drop_hook` looks for the marker on the frames of methods and blocks alone.
            debug_assert!(!self.frames[index].is_native());
        }
    }

    /// The innermost frame of `floor..below` whose marker is one of `marks`: what a plain walk answers.
    ///
    /// Each cleanup of an unwinding asks this of the frames below it, and on a deep stack without such a
    /// mark each would walk to the bottom. So what a walk has found clear is noted with the frame whose
    /// cleanup runs ([`note_clear`](Self::note_clear)), and the next walk passes over it.
    ///
    /// **Why a note is valid while its frame lives:** nothing below a frame can have been popped as long as
    /// it is on the stack, and a frame gets one of these marks only when it is pushed or while it is on top.
    /// The marker below the stretch is read afresh. Notes name frames by index and generation, so a stack
    /// whose storage moves keeps them.
    fn nearest_marked(&mut self, marks: Marks, below: usize, floor: usize) -> Option<usize> {
        self.forget_gone_notes();
        let kind = marks as usize;
        let at_or_above = |notes: &[ClearBelow], index: usize| {
            notes.partition_point(|note| (note.frame.index as usize) < index)
        };
        // No frame of `clear..below` has such a mark. The first note that the walk comes to learns the rest.
        let mut clear = below;
        let mut learns = None;
        // The notes of frames below `clear`, and one at it, are those before `ahead`.
        let mut ahead = at_or_above(&self.clear_below, below);
        if let Some(note) = self.clear_below.get(ahead)
            && note.down_to[kind] as usize <= below
        {
            learns = Some(ahead);
            clear = note.down_to[kind] as usize;
            ahead = at_or_above(&self.clear_below, clear + 1).min(ahead);
        }
        let found = loop {
            if clear <= floor {
                break None;
            }
            if let Some(at) = ahead.checked_sub(1)
                && self.clear_below[at].frame.index as usize == clear
            {
                learns.get_or_insert(at);
                clear = self.clear_below[at].down_to[kind] as usize;
                ahead = at_or_above(&self.clear_below[..at], clear + 1);
                continue;
            }
            #[cfg(debug_assertions)]
            {
                self.frames_looked_at += 1;
            }
            if marks.holds(self.frames[clear - 1].marker) {
                break Some(clear - 1);
            }
            clear -= 1;
        };
        if let Some(at) = learns {
            self.clear_below[at].down_to[kind] = clear as u32;
        }
        #[cfg(debug_assertions)]
        if self.frames.len() <= COMPARED_FRAMES {
            let plain = (floor..below)
                .rev()
                .find(|&at| marks.holds(self.frames[at].marker));
            assert_eq!(
                found, plain,
                "a walk that passes over what is clear answers as the plain one"
            );
        }
        found
    }

    /// Notes for the frame `index`, whose cleanup or exit begins, what is known to be clear below it
    /// ([`nearest_marked`](Self::nearest_marked)): what is noted for the frames above it, which go now.
    fn note_clear(&mut self, index: usize) {
        self.forget_gone_notes();
        let frame = self.frame_ref(index);
        let mut down_to = [frame.index; 2];
        while let Some(note) = self.clear_below.last()
            && note.frame.index >= frame.index
        {
            for (known, noted) in down_to.iter_mut().zip(note.down_to) {
                *known = noted.min(*known);
            }
            self.clear_below.pop();
        }
        self.clear_below.push(ClearBelow { frame, down_to });
    }

    /// Drops the notes of frames that have left the stack. A frame leaves it after those above it, so they
    /// are the last ones.
    fn forget_gone_notes(&mut self) {
        while let Some(note) = self.clear_below.last()
            && !self.is_live(note.frame)
        {
            self.clear_below.pop();
        }
    }

    /// The innermost [`Marker::CancellationCleanup`] frame at or above `floor`: the continuation
    /// of a cleanup that an accepted cancellation runs (§8.3; slice WS-CX).
    pub fn cancellation_cleanup_above(&self, floor: usize) -> Option<usize> {
        (floor..self.frames.len())
            .rev()
            .find(|&i| self.frames[i].marker == Marker::CancellationCleanup)
    }

    /// The frame that goes on with the process's cancellation when the cleanup of it that runs now
    /// has ended: the innermost [`Marker::CancellationCleanup`] with something above it. One on
    /// top is that of a cleanup that has ended, which the unwinder leaves there.
    pub fn running_cancellation_cleanup(&mut self) -> Option<usize> {
        self.nearest_marked(Marks::Cancellation, self.frames.len().saturating_sub(1), 0)
    }

    /// The innermost frame at or above `floor` that continues a cleanup of an exit: of a cancellation,
    /// of a transaction scope's abortive exit, or of a body that ends by a failure
    /// ([`Marker::CancellationCleanup`], [`Marker::AbortCleanup`], [`Marker::FailureCleanup`]; §8.3,
    /// §18.4, §5.4, §10.8; slice NF1).
    pub fn exit_cleanup_above(&self, floor: usize) -> Option<usize> {
        (floor..self.frames.len())
            .rev()
            .find(|&index| self.is_exit_cleanup(index))
    }

    /// Whether the frame `index` is such a one.
    fn is_exit_cleanup(&self, index: usize) -> bool {
        matches!(
            self.frames[index].marker,
            Marker::CancellationCleanup | Marker::AbortCleanup | Marker::FailureCleanup
        )
    }

    /// As far as a non-local return goes that the activation on top performs towards the frame
    /// `floor`: the frame that continues a cleanup of an exit, where the return would leave that
    /// cleanup and is not performed (§8.3, §18.4, §5.4, §10.8). `None` where it is.
    ///
    /// The cleanups of a failing body of a task scope do not hold a return that a handler from
    /// outside the scope performs, which has taken a signal of the cleanup, or whose exception selector
    /// is asked for one: that is a transfer of the handler, as its `return:` is (§10.8). What such a return leaves further out decides again: a
    /// handler that a cleanup of another failing body has set up does not leave that one. The answer
    /// holds for the whole way, so it is asked once, where the return begins.
    ///
    /// Nor is a return performed that leaves a cleanup which such a transfer runs on its way out of the
    /// failing body: the handler or the restart has decided how to go on. There, too, the return of a
    /// handler from outside the cleanup, which has taken a signal of it, is that handler's.
    ///
    /// A return that is not performed changes nothing: it does not take the place of such a transfer
    /// either which it meets before the cleanup that holds it, and which leaves that one too.
    ///
    /// **A transfer that has been replaced** does not go on (§10.8). A cleanup may put a failure in the
    /// place of the transfer that runs it, or a transfer that goes below the cleanup's frame. While that
    /// one runs cleanups in turn, the frame stays on the stack below theirs. A failure goes as far as the
    /// boundary of the scope or the transaction that it ends. The cleanup still holds a return if what
    /// has replaced its transfer leaves a failing body as well, since that one unwinds it too.
    pub fn return_stops_at(&self, floor: usize) -> Option<usize> {
        // The transfers under way that leave a failing body: the frame of the cleanup and where they go.
        let mut leaving: Vec<(usize, usize)> = Vec::new();
        // Where the last transfer under way goes, whether it is one of these, and whether it is a
        // failure whose boundary the walk has not come to.
        let (mut goes_to, mut leaves, mut fails) = (self.frames.len(), false, false);
        // From here on up it has been decided that the return leaves.
        let mut top = self.frames.len();
        for index in (floor..self.frames.len()).rev() {
            let Frame { marker, kind, .. } = self.frames[index];
            fails &= !matches!(marker, Marker::ScopeBoundary | Marker::AbortBoundary);
            let mut holds = self.is_exit_cleanup(index);
            if let FrameKind::Native(NativeKind::UnwindContinue(pending)) = kind
                && !fails
            {
                let to = self.leaves_a_failing_body(index);
                if goes_to >= index {
                    leaves = to.is_some();
                    leaving.extend(to.map(|to| (index, to)));
                    match pending.target().and_then(|target| self.live_index(target)) {
                        // A failure that is forwarded stops at the boundary too.
                        Some(target) if pending.failure().is_none() => goes_to = target,
                        _ => fails = true,
                    }
                }
                holds |= leaves && to.is_some();
            }
            if !holds || index >= top {
                continue;
            }
            let outside = match marker {
                // Without a scope the process itself is ending, and no handler from before is left.
                Marker::FailureCleanup => (self.frames[..index].iter())
                    .rposition(|frame| frame.marker == Marker::ScopeBoundary),
                _ if self.is_exit_cleanup(index) => None,
                _ => Some(index),
            };
            match outside {
                Some(outside) if self.runs_for_a_handler_outside(index, outside) => top = outside,
                _ => {
                    let goes_on = |&&(at, to): &&(usize, usize)| at > index && to < index;
                    let above = leaving.iter().find(goes_on);
                    return Some(above.map_or(index, |&(at, _)| at));
                }
            }
        }
        None
    }

    /// The frame that a transfer goes to which has run the cleanup that the frame `index` continues, on
    /// its way out of a task scope whose body is failing (§10.8): a handler from outside the scope, or
    /// a restart that is there, has taken the failure's place. The cleanup may lie in the body, in a
    /// further scope that a cleanup of the body has opened and that is not failing, or in the handler's
    /// own block. `None` for any other frame, and once the transfer has left the scope.
    fn leaves_a_failing_body(&self, index: usize) -> Option<usize> {
        let FrameKind::Native(NativeKind::UnwindContinue(pending)) = self.frames[index].kind else {
            return None;
        };
        let target = self.live_index(pending.target()?)?;
        let mut failing = false;
        let left = self.frames[target + 1..index].iter().rev().any(|frame| {
            failing |= frame.marker == Marker::FailureCleanup;
            failing && frame.marker == Marker::ScopeBoundary
        });
        left.then_some(target)
    }

    /// Whether what runs on top belongs to a handler that was established below the frame `body` and
    /// takes a signal raised above the frame `cleanup`: the block of that handler, whatever
    /// it evaluates, and the block of a handler that it has set up in turn. The block of a handler
    /// which the cleanup has set up belongs to the cleanup, even if a handler outside runs below it.
    /// The exception selector of a handler stands for its block while a search asks it (§10.8).
    fn runs_for_a_handler_outside(&self, cleanup: usize, body: usize) -> bool {
        let mut top = self.frames.len();
        loop {
            let handler = (cleanup + 1..top)
                .rev()
                .find_map(|i| match self.frames[i].kind {
                    FrameKind::Native(NativeKind::HandlerRun { handler, .. }) => {
                        self.live_index(handler)
                    }
                    FrameKind::Native(NativeKind::HandlerSearch {
                        cursor,
                        asking: true,
                        ..
                    }) => Some(cursor as usize),
                    _ => None,
                });
            match handler {
                Some(handler) if handler < body => return true,
                Some(handler) if handler > cleanup => top = handler,
                _ => return false,
            }
        }
    }

    /// The cancellation control transfer of the process begins (§8.3): its request was accepted,
    /// at a cancellation point or by a join, or an operation delivers cancellation as its outcome
    /// (§8.8). It is over only with the process: no failure ends it (§8.9). A transaction's attempt
    /// it begins in keeps a note ([`Attempt::cancelling`](attempt::Attempt::cancelling)).
    pub fn begin_cancellation(&mut self) {
        self.cancel.under_way = true;
        if self.txn.is_some()
            && let Some(attempt) = self.attempt.as_deref_mut()
        {
            attempt.cancelling = true;
        }
    }

    /// Whether the process's cancellation control transfer is what runs here, rather than a
    /// cleanup of it: every handler on the stack has ended, and a failure that a structured
    /// operation or a transaction's boundary delivers now replaces the transfer's outcome (§8.9).
    pub fn is_cancelling(&self) -> bool {
        self.cancel.under_way && self.cancellation_cleanup_above(0).is_none()
    }

    /// `failure` replaces the outcome of the cancellation control transfer under way, not the
    /// transfer (§8.9; slice NF1): pushes the marked frame that goes on with it once its signal
    /// above has run its default action, as [`arm_cleanup`](Self::arm_cleanup) does for a cleanup.
    /// Handler search asks no handler below it.
    pub fn continue_cancellation(&mut self, failure: Oop, nil: Oop) {
        self.cancel.mask_depth += 1;
        self.push_native_fresh(
            NativeKind::UnwindContinue(Pending::Terminate(Termination::Unhandled(failure.into()))),
            Marker::CancellationCleanup,
            nil,
        );
    }

    /// The transfer `pending` begins with the process's next step, not in this one (§16.8.2): pushes
    /// the frame that [`arm_cleanup`](Self::arm_cleanup) leaves below a cleanup, as if one had just
    /// ended. Cancellation is masked until then, as it is while a cleanup runs.
    pub fn unwind_next(&mut self, pending: Pending, nil: Oop) {
        self.cancel.mask_depth += 1;
        self.push_native_fresh(
            NativeKind::UnwindContinue(pending),
            Marker::RuntimeCleanup,
            nil,
        );
    }

    /// The frames below `from`, innermost first, each with whether it has ended with an exit whose
    /// cleanup runs above it (§8.3, §18.4; slice NF1, the walk of ADR-040 C). What a process
    /// established — its handlers, and whatever else an activation marks — ends when its
    /// cancellation transfer begins, and what it established in a transaction scope when that
    /// scope's abortive exit begins, though the frames stay on the stack while a cleanup of the exit
    /// runs. Below the frame that continues a cancellation's cleanup
    /// ([`Marker::CancellationCleanup`]) every frame has ended; below one of an abortive exit
    /// ([`Marker::AbortCleanup`]) those above the boundary of the scope being left, the innermost
    /// [`Marker::AbortBoundary`] below, and what lies from there on is live. Below one of a failure that
    /// ends the body of a process or of a task scope ([`Marker::FailureCleanup`]) it is every frame, or
    /// those above the scope's [`Marker::ScopeBoundary`]. Every search for an
    /// establishment reads this walk, so one rule ends them all; what outlives the exit reads the
    /// ended frames too.
    ///
    /// A walk knows an exit by the frame of its cleanup, which it must have passed. It begins at the
    /// top, or at a frame that a walk from there finds live: a handler or a signal. A governed block is
    /// no such frame, because no exit ends it ([`live_frames_below`](Self::live_frames_below)).
    pub fn frames_below(&self, from: usize) -> impl Iterator<Item = (usize, bool)> + '_ {
        // Only a cleanup has such a frame below it, and the mask is up while one runs.
        debug_assert!(
            self.cancel.mask_depth == 0 || self.exit_running(from) == Marker::None,
            "a walk that begins among frames that have ended"
        );
        self.frames_seen_from(from)
    }

    /// The walk of [`frames_below`](Self::frames_below) as it was, or is, while the frame `from` is on
    /// top: what a cleanup above has ended since is live in it.
    fn frames_seen_from(&self, from: usize) -> impl Iterator<Item = (usize, bool)> + '_ {
        let mut exit = Marker::None;
        (0..from).rev().map(move |index| {
            let ended;
            (ended, exit) = self.exit_past(index, exit);
            (index, ended)
        })
    }

    /// Whether the frame `frame` is live in that walk.
    fn is_live_seen_from(&self, from: usize, frame: usize) -> bool {
        self.frames_seen_from(from)
            .find(|&(index, _)| index == frame)
            .is_some_and(|(_, ended)| !ended)
    }

    /// One step of the walk, which has come to the frame `index` and knows of `exit`: whether the frame
    /// has ended, and the exit that ends what lies below it.
    fn exit_past(&self, index: usize, mut exit: Marker) -> (bool, Marker) {
        let marker = self.frames[index].marker;
        if matches!(
            (marker, exit),
            (Marker::AbortBoundary, Marker::AbortCleanup)
                | (Marker::ScopeBoundary, Marker::FailureCleanup)
        ) {
            exit = Marker::None;
        }
        let ended = exit != Marker::None;
        if matches!(
            marker,
            Marker::CancellationCleanup | Marker::AbortCleanup | Marker::FailureCleanup
        ) && exit != Marker::CancellationCleanup
        {
            exit = marker;
        }
        (ended, exit)
    }

    /// The exit that ends what lies below the frame `from`, as a walk from the top finds it.
    fn exit_running(&self, from: usize) -> Marker {
        (from..self.frames.len())
            .rev()
            .fold(Marker::None, |exit, index| self.exit_past(index, exit).1)
    }

    /// The indices of [`frames_below`](Self::frames_below) that have not ended, and those of the blocks
    /// that an answer plan governs ([`Marker::Governed`]), which no exit ends (§19.12.7, §8.4; ADR-041
    /// E).
    pub fn live_frames_below(&self, from: usize) -> impl Iterator<Item = usize> + '_ {
        self.frames_below(from).filter_map(|(index, ended)| {
            let governed = matches!(self.frames[index].marker, Marker::Governed { .. });
            (!ended || governed).then_some(index)
        })
    }

    /// The frames that a search for a handler comes to below `from`, those of
    /// [`live_frames_below`](Self::live_frames_below), each with whether it is the `on:do:` of a handler
    /// that the search asks. Not asked are (§5.5.5):
    ///
    /// - a handler that runs, and those between its block and its `on:do:`. The block runs at the signal
    ///   point, above frames that the `on:do:` does not enclose. The search that found the handler has
    ///   passed over theirs, and a signal of the block does not ask them either;
    /// - a handler whose exception selector is being asked, for a signal or by `isNested`, and those
    ///   between the signal and its `on:do:`, for what `handles:` signals. The search that asks stands at
    ///   the signal point too, and its cursor is at that `on:do:`;
    /// - those between a `pass` and the signal that it hands on, for what the default action of the
    ///   exception signals. `pass` signals nothing, so that is searched from the signal, as if no handler
    ///   had accepted it. A handler all of whose blocks have done so counts as one that does not run.
    ///
    /// Only handlers are passed over. A boundary there applies to the signal (§10.8, §18.2), and an answer
    /// plan is asked for it, since the signal arises in the governed block (§19.12.4). Neither the frame of
    /// the block nor that of the signal need be live: a handler can outlive the signal that it handles
    /// ([`signal_of`](Self::signal_of)).
    pub fn search_frames_below(&self, from: usize) -> impl Iterator<Item = (usize, bool)> + '_ {
        // The walk goes on from here: what lies above is passed over, and a handler here runs or is being
        // asked.
        let mut goes_on = usize::MAX;
        self.frames_below(from).filter_map(move |(index, ended)| {
            let frame = &self.frames[index];
            if index < goes_on {
                match frame.kind {
                    FrameKind::Native(NativeKind::HandlerRun { handler, .. }) => {
                        goes_on = handler.index as usize;
                    }
                    FrameKind::Native(NativeKind::HandlerSearch {
                        cursor,
                        asking: true,
                        ..
                    }) => goes_on = cursor as usize,
                    _ if frame.marker == Marker::DefaultAction(RunsFor::PassedSignal) => {
                        if let Some((signal, _)) = self.signal_from(index, frame.receiver, true) {
                            goes_on = signal;
                        }
                    }
                    _ => {}
                }
            }
            let asked = index < goes_on
                && match frame.marker {
                    Marker::Handler { active } => !active || self.has_only_passed(index),
                    _ => false,
                };
            let governed = matches!(frame.marker, Marker::Governed { .. });
            (!ended || governed).then_some((index, asked))
        })
    }

    /// Whether the handler of the `on:do:` frame `handler`, which is active, counts as one that does not
    /// run: each of its blocks on the stack has passed its signal on, and the default action of the
    /// exception runs. What that one signals is searched as if no handler had accepted the signal (§5.5.5).
    /// The frame of the action says so, and with it the state goes, whatever ends the action: its value, a
    /// completion of a handler that takes what it signals, a restart that such a one chooses in the very
    /// block that has passed.
    fn has_only_passed(&self, handler: usize) -> bool {
        let block = |run: &usize| {
            matches!(self.frames[*run].kind, FrameKind::Native(NativeKind::HandlerRun { handler: by, .. })
                if by.index as usize == handler)
        };
        let mut blocks = (handler + 1..self.frames.len()).filter(block).peekable();
        blocks.peek().is_some() && blocks.all(|run| self.has_passed(run))
    }

    /// Whether the handler block at the frame `run` has passed its signal on, and the default action of the
    /// exception runs above it.
    fn has_passed(&self, run: usize) -> bool {
        let FrameKind::Native(NativeKind::HandlerRun { exception, .. }) = self.frames[run].kind
        else {
            return false;
        };
        (run + 1..self.frames.len()).any(|action| {
            let frame = &self.frames[action];
            frame.marker == Marker::DefaultAction(RunsFor::PassedSignal)
                && frame.receiver == exception
                && (self.signal_from(action, exception, true))
                    .is_some_and(|(signal, _)| signal <= run)
        })
    }

    /// Whether the frame `index` has ended with an exit whose cleanup runs above it:
    /// [`live_frames_below`](Self::live_frames_below) the top does not answer it.
    pub fn frame_ended(&self, index: usize) -> bool {
        self.live_frames_below(self.frames.len())
            .find(|&i| i <= index)
            != Some(index)
    }

    /// The mark of the cleanup that `pending` runs at the `Unwind` frame `index`, when it belongs to
    /// an exit that ends what was established below (§8.3, §18.4, §18.5). What lies nearest below
    /// decides:
    ///
    /// - a cleanup of a cancellation: a failure leaves that cleanup too and takes the outcome's place
    ///   (§8.5), so its cleanups are the cancellation's. A transfer that has a target stays inside,
    ///   since every handler and restart below has ended;
    /// - the boundary of a transaction or a layer: the transfer abandons that scope if it is a failure
    ///   or goes beyond the boundary;
    /// - a task scope's boundary, or nothing: a failure ends the body of the scope or the process
    ///   (§10.8, §5.4). A transfer that leaves the scope from within a cleanup of the failure, by a
    ///   handler from outside that has taken a signal of it for example, takes the failure's place and
    ///   does not undo the exit: for the cleanups that follow in the body, what this had established
    ///   stays ended. The frame of the left cleanup, which the unwinder leaves on the stack until here,
    ///   lies above `index` then. The cleanups that the transfer runs before that, inside the left one
    ///   or in the handler's own block, get no mark. What was established there after the exit began is
    ///   still reached, and the frame of the left cleanup, further down, keeps what is older ended
    ///   (§10.8). But a `^` out of one is not performed: "It holds for the cleanup blocks of the handler
    ///   whose transfer it is". [`return_stops_at`](Self::return_stops_at) sees that by where the
    ///   transfer goes. Any other transfer leaves no mark.
    ///
    /// A cleanup of the scope's own abortive exit that lies between is passed over: a transfer that
    /// goes beyond the boundary leaves that cleanup too and takes the pending exit's place (§18.4), and
    /// the handlers and restarts of the cleanup block end with it. One that ends within the cleanup
    /// block has its target above the boundary. No task scope lies between: `scopeRun` refuses in
    /// a transaction, and a collection's member is a process of its own.
    fn exit_mark(&mut self, index: usize, pending: Pending) -> Option<Marker> {
        let nearest = self.nearest_marked(Marks::Deciding, index, 0);
        let target = pending.target();
        let Some(nearest) = nearest else {
            return target.is_none().then_some(Marker::FailureCleanup);
        };
        let leaves = target
            .and_then(|target| self.live_index(target))
            .is_none_or(|target| target < nearest);
        let failing = || {
            let marked = |frame: &Frame| frame.marker == Marker::FailureCleanup;
            self.frames[index..].iter().any(marked)
        };
        match self.frames[nearest].marker {
            Marker::CancellationCleanup if target.is_none() => Some(Marker::CancellationCleanup),
            Marker::ScopeBoundary if target.is_none() || leaves && failing() => {
                Some(Marker::FailureCleanup)
            }
            Marker::AbortBoundary if pending.abandons() && leaves => Some(Marker::AbortCleanup),
            _ => None,
        }
    }

    /// How the frame at `index` is marked, a cleanup's or the exit of an operation, that `pending`
    /// reaches on its way: [`Marker::CancellationCleanup`] when an accepted cancellation runs it.
    /// `pending` is the cancellation then, or a failure that takes its place (§8.5). Such a failure
    /// finds a frame so marked above `index`, whose cleanup it left or ran before — the unwinder
    /// leaves that frame on the stack until here —, or it is still inside the cleanup that it leaves.
    /// Any other transfer that abandons the transaction or the layer the frame runs in marks it
    /// [`Marker::AbortCleanup`], and any other failure, or a transfer that leaves a task scope in
    /// the place of one, [`Marker::FailureCleanup`]: that one looks for the frame of the failure's
    /// cleanup, which the unwinder leaves on the stack until here too. So it is asked before the
    /// frames above `index` go. [`Marker::RuntimeCleanup`] for every other transfer.
    pub fn cleanup_mark(&mut self, index: usize, pending: Pending) -> Marker {
        self.note_clear(index);
        match pending {
            Pending::Terminate(Termination::Cancelled) => Marker::CancellationCleanup,
            Pending::Terminate(Termination::Unhandled(_))
                if self.cancellation_cleanup_above(index).is_some() =>
            {
                Marker::CancellationCleanup
            }
            _ => self
                .exit_mark(index, pending)
                .unwrap_or(Marker::RuntimeCleanup),
        }
    }

    /// Arms the cleanup of the `Unwind` frame `index` for the pending transfer: drops the frames
    /// above it, marks it done, raises the cancellation mask and pushes an `UnwindContinue` native
    /// frame (receiver slot `nil`) that will continue `pending` when the cleanup returns, with its
    /// mark ([`cleanup_mark`](Self::cleanup_mark)). Answers the location of the frame's first
    /// argument, the cleanup block.
    pub fn arm_cleanup(
        &mut self,
        index: usize,
        pending: Pending,
        nil: Oop,
        context_named_slots: usize,
    ) -> TempLocation {
        let marker = self.cleanup_mark(index, pending);
        self.drop_frames_above(index);
        self.frames[index].marker = Marker::Unwind { done: true };
        self.cancel.mask_depth += 1;
        let location = self.temp_location(index, 0, context_named_slots);
        self.push_native_fresh(NativeKind::UnwindContinue(pending), marker, nil);
        location
    }

    /// Pushes a native continuation frame over the receiver and `nargs` arguments already on
    /// the stack (the receiver-slot convention: the receiver sits below the arguments). Answers
    /// the frame's reference. Only a [`NativeKind::Resend`] can lie over more than 65,535, whose number it
    /// has itself; nothing asks for that frame's operands, and its receiver is found from `base`.
    pub fn push_native(&mut self, kind: NativeKind, marker: Marker, nargs: usize) -> FrameRef {
        let base = self.stack.len() - nargs;
        let receiver = self.stack[base - 1];
        let mut frame = Frame::new(
            FrameKind::Native(kind),
            Oop::NULL,
            base,
            u16::try_from(nargs).unwrap_or(u16::MAX),
            receiver,
        );
        frame.marker = marker;
        self.push_frame(frame)
    }

    /// Pushes `receiver` to form a fresh receiver slot and a native continuation frame with no
    /// arguments above it (for continuations that do not replace a send).
    pub fn push_native_fresh(
        &mut self,
        kind: NativeKind,
        marker: Marker,
        receiver: Oop,
    ) -> FrameRef {
        self.stack.push(receiver);
        self.push_native(kind, marker, 0)
    }

    /// The frame of the signal `exception` is in (§5.5.5; ADR-040 B): the innermost live one a
    /// search for its handler, a handler of it or its default action runs from, and not one that
    /// `pass` pushed, which signals nothing. None while it is not signalled in this process, or
    /// when its signal has ended with an exit ([`frames_below`](Self::frames_below)).
    ///
    /// A handler can outlive the signal that it handles: one from outside a task scope, when the body
    /// has failed again since (§10.8). While it runs, the exception is in that signal, which has ended,
    /// and not in an earlier one that is live below: `resume:` and the value of a `pass` go to "the
    /// signal that the handler handles" (§5.5.5), and to no other.
    pub fn signal_of(&self, exception: Oop) -> Option<usize> {
        self.live_signal_from(self.frames.len(), exception, false)
    }

    /// The frame of the signal that a completion of `exception` concerns which is sent now: the one that
    /// its handler handles (§5.5.5), though the exception may be in a later one. `None` where that signal
    /// has ended.
    pub fn signal_handled(&self, exception: Oop) -> Option<usize> {
        self.live_signal_from(self.frames.len(), exception, true)
    }

    /// [`signal_from`](Self::signal_from), where that signal is live.
    fn live_signal_from(&self, from: usize, exception: Oop, handled: bool) -> Option<usize> {
        (self.signal_from(from, exception, handled))
            .filter(|&(_, live)| live)
            .map(|(signal, _)| signal)
    }

    /// The frame of the signal that `exception` is in while the frame `from` is on top, or was in when a
    /// handler that has outlived it took it, with whether it is live. Where a `pass` pushed the innermost
    /// frame, it is the signal which that `pass` concerned.
    ///
    /// With `handled` it is the signal that a completion sent there concerns, `pass` among them. The block
    /// of a handler stands at its `on:do:`, and so does a predicate that a search asks. A later signal of
    /// the exception between there and here is none of theirs: its default action has signalled what the
    /// block handles, or its search asks. A default action that passes its own exception has that signal.
    fn signal_from(&self, from: usize, exception: Oop, mut handled: bool) -> Option<(usize, bool)> {
        // Where the code that sends stands: a signal above is passed over, unless a handler of it runs.
        let mut stands = usize::MAX;
        // At a `pass` the walk begins again, seen from there. A loop, for a program may have as many
        // handlers that pass as it likes, and a worker's stack is small.
        let (mut top, mut exit, mut outlived) = (from, Marker::None, false);
        for index in (0..from).rev() {
            let ended;
            (ended, exit) = self.exit_past(index, exit);
            let frame = &self.frames[index];
            if let Some(pass) = self.signal_frame(index, exception)
                && match frame.kind {
                    FrameKind::Native(NativeKind::HandlerRun { handler, .. }) => {
                        let live = |handler| self.is_live_seen_from(top, handler);
                        !ended || self.live_index(handler).is_some_and(live)
                    }
                    FrameKind::Native(NativeKind::HandlerSearch { cursor, .. }) => {
                        let asks = handled && !pass && (cursor as usize) < index;
                        !ended && index < stands && !asks
                    }
                    _ => !ended && index < stands,
                }
            {
                if !pass {
                    // What has ended seen from a frame has ended seen from every one above it, so the
                    // first walk alone decides; and it is this one where every `pass` was live.
                    let live = !ended && (!outlived || self.is_live_seen_from(from, index));
                    return Some((index, live));
                }
                outlived |= ended;
                (top, exit) = (index, Marker::None);
                (handled, stands) = (true, usize::MAX);
                continue;
            }
            if handled && index < stands {
                match frame.kind {
                    FrameKind::Native(NativeKind::HandlerRun { handler, .. }) => {
                        stands = handler.index as usize;
                    }
                    FrameKind::Native(NativeKind::HandlerSearch { cursor, .. }) => {
                        stands = cursor as usize;
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// Whether the signal that `exception` is in can be resumed: what its `isResumable` answered as the
    /// signal began ([`RunsFor::OwnSignal`]). `None` while it is not signalled in this process, and
    /// while the signal is asking.
    pub fn signal_resumable(&self, exception: Oop) -> Option<bool> {
        let frame = &self.frames[self.signal_of(exception)?];
        match (frame.kind, frame.marker) {
            (FrameKind::Native(NativeKind::HandlerSearch { resumable, .. }), _) => resumable,
            (
                FrameKind::Native(NativeKind::HandlerRun {
                    signal: RunsFor::OwnSignal { resumable },
                    ..
                }),
                _,
            )
            | (_, Marker::DefaultAction(RunsFor::OwnSignal { resumable })) => Some(resumable),
            _ => None,
        }
    }

    /// Whether the frame `index` stands for a signal of `exception`, and not for a `pass` of one.
    fn signals(&self, index: usize, exception: Oop) -> bool {
        self.signal_frame(index, exception) == Some(false)
    }

    /// Whether the frame `index` is a signal frame of `exception` (ADR-040 B) — a search for its
    /// handler, a handler of it or its default action —, and then whether `pass` pushed it. The search of
    /// `isNested` is none: it asks, and signals nothing.
    fn signal_frame(&self, index: usize, exception: Oop) -> Option<bool> {
        let frame = &self.frames[index];
        let (of, pass) = match (frame.kind, frame.marker) {
            (
                FrameKind::Native(NativeKind::HandlerSearch {
                    exception,
                    begun_by,
                    ..
                }),
                _,
            ) if begun_by != SearchBy::IsNested => (exception, begun_by == SearchBy::Pass),
            (
                FrameKind::Native(NativeKind::HandlerRun {
                    exception, signal, ..
                }),
                _,
            ) => (exception, signal == RunsFor::PassedSignal),
            (_, Marker::DefaultAction(signal)) => (frame.receiver, signal == RunsFor::PassedSignal),
            _ => return None,
        };
        (of == exception).then_some(pass)
    }

    /// Whether the search at the frame `search` goes on with the signal by which a transaction
    /// delivered the reconstruction `exception` above the frame `delivery` (§18.5): it is the first
    /// signal of the exception there, or a `pass` of that one by a handler in the exception's own
    /// `signal`. A second `signal` is another one (§5.5.5), and `outer` of a reconstruction is `pass`.
    ///
    /// How many signals lie above the delivery does not say it: after a `pass` of the first one the frames
    /// of a second can still be there, which has ended with an exit whose cleanup has passed.
    pub fn goes_on_with(&self, delivery: usize, search: usize, exception: Oop) -> bool {
        let first = (delivery + 1..=search).find(|&index| self.signals(index, exception));
        let signal = self.signal_from(search + 1, exception, false);
        first.is_some() && first == signal.map(|(signal, _)| signal)
    }

    /// The innermost frame below `at` that has delivered `exception` beyond a boundary which it has crossed
    /// (§18.2).
    fn delivery_below(&self, at: usize, exception: Oop) -> Option<usize> {
        (0..at).rev().find(|&index| {
            matches!(self.frames[index].kind, FrameKind::Native(
                NativeKind::Crossed { exception: of, .. } | NativeKind::Forwarded { exception: of, .. }
            ) if of == exception)
        })
    }

    /// Whether the signal that the search or the default action at the frame `at` belongs to is the one by
    /// which `exception` is delivered beyond a boundary (§18.2).
    pub fn delivers(&self, at: usize, exception: Oop) -> bool {
        self.delivery_below(at, exception)
            .is_some_and(|delivery| self.goes_on_with(delivery, at, exception))
    }

    /// The default action of `exception`, which was [delivered](Self::delivers) below the frame `at`, has
    /// returned: the frame of the delivery keeps that what comes back to it is lost (§18.2). It is noted
    /// when the value is there and not when the action begins, for a completion or a restart can leave the
    /// action, and the block of the exception's own `signal` goes on.
    pub fn lose_crossed(&mut self, at: usize, exception: Oop) {
        if let Some(delivery) = self.delivery_below(at, exception)
            && let FrameKind::Native(
                NativeKind::Crossed { lost, .. } | NativeKind::Forwarded { lost, .. },
            ) = &mut self.frames[delivery].kind
        {
            *lost = true;
        }
    }

    /// The frame of the signal that the running handler of the `on:do:` frame `handler` forwards with
    /// `pass`, which raises none itself (§5.5.5, §19.12.4): the one that a `pass` concerns while the frame
    /// `below` is on top. Where its exception is the reconstruction of one that another handler took out
    /// of a transaction with `pass`, it is the signal forwarded there. With it, whether it is live: the
    /// frame of one that has ended still says where it was raised.
    pub fn signal_passed_by(
        &self,
        mut handler: FrameRef,
        mut below: usize,
    ) -> Option<(usize, bool)> {
        let mut lasts = true;
        loop {
            let exception = (self.handlers.iter().rev())
                .find(|h| h.handler == handler)?
                .exception;
            let (signal, live) = self.signal_from(below, exception, true)?;
            lasts &= live;
            // The frame that delivers it lies below it with no other signal of the exception between.
            let delivery = (0..signal)
                .rev()
                .take_while(|&index| self.signal_frame(index, exception).is_none())
                .find_map(|index| match self.frames[index].kind {
                    FrameKind::Native(NativeKind::Forwarded {
                        exception: crossed,
                        handler,
                        pass: true,
                        ..
                    }) if crossed == exception
                        && (!live || self.is_live_seen_from(signal, index)) =>
                    {
                        Some((handler, index))
                    }
                    _ => None,
                });
            let Some(forwarded) = delivery else {
                return Some((signal, lasts));
            };
            (handler, below) = forwarded;
        }
    }

    /// The establishments of restarts whose extent contains the frame `signal`, innermost first
    /// (§5.5.3; ADR-040 B), each with whether an abort boundary lies between: a restart that
    /// abandons a transaction (§18.5).
    pub fn restarts_below(&self, signal: usize) -> impl Iterator<Item = (usize, bool)> + '_ {
        let mut abandons = false;
        self.live_frames_below(signal).filter_map(move |index| {
            let marker = self.frames[index].marker;
            abandons |= marker == Marker::AbortBoundary;
            (marker == Marker::Restart).then_some((index, abandons))
        })
    }

    /// The live offers whose condition the process handles, innermost first (§19.12.9; ADR-041
    /// J.2): the receivers of the live activations marked [`Marker::Delivery`]. An activation that
    /// has ended with an exit whose cleanup runs handles nothing any more
    /// ([`live_frames_below`](Self::live_frames_below)): the offer can be delivered in that cleanup.
    pub fn handled_offers(&self) -> impl Iterator<Item = Oop> + '_ {
        self.live_frames_below(self.frames.len())
            .map(|index| &self.frames[index])
            .filter(|frame| frame.marker == Marker::Delivery)
            .map(|frame| frame.receiver)
    }

    /// Records a handler activation.
    pub fn push_handler(&mut self, activation: HandlerActivation) {
        self.handlers.push(activation);
    }

    /// The innermost activation handling `exception` whose handler has not ended with the exit whose
    /// cleanup runs ([`frame_ended`](Self::frame_ended); §8.3, §18.4). An exception that its handler has
    /// signalled again in a transaction may have a handler there, which ends with the transaction's exit,
    /// and still that first one beyond the boundary. The mask is up in every such cleanup.
    pub fn find_handler(&self, exception: Oop) -> Option<HandlerActivation> {
        self.handlers
            .iter()
            .rev()
            .copied()
            .filter(|h| h.exception == exception)
            .find(|h| {
                self.cancel.mask_depth == 0
                    || !self
                        .live_index(h.handler)
                        .is_some_and(|index| self.frame_ended(index))
            })
    }

    /// Removes activations whose `HandlerRun` frame is gone, and re-arms their handler frames, unless
    /// another block of the handler is on the stack: one that has passed an exception can be asked for what
    /// its default action signals ([`search_frames_below`](Self::search_frames_below)).
    pub fn prune_handlers(&mut self) {
        let mut i = 0;
        while i < self.handlers.len() {
            let h = self.handlers[i];
            if self.is_live(h.run) {
                i += 1;
                continue;
            }
            self.handlers.remove(i);
            let another = (self.handlers.iter())
                .any(|other| other.handler == h.handler && self.is_live(other.run));
            if let Some(hi) = self.live_index(h.handler)
                && let Marker::Handler { active } = &mut self.frames[hi].marker
            {
                *active = another;
            }
        }
    }

    /// Whether cancellation is to be delivered now (consumes the request).
    pub fn accept_cancellation(&mut self) -> bool {
        self.cancel.accept()
    }

    /// The dynamic binding of `key` in this process (§6.3).
    pub fn binding(&self, key: Oop) -> Option<Oop> {
        self.dyn_bindings
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }

    /// Establishes or replaces the dynamic binding of `key`.
    pub fn bind(&mut self, key: Oop, value: Oop) {
        match self.dyn_bindings.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.dyn_bindings.push((key, value)),
        }
    }

    /// Removes the dynamic binding of `key`.
    pub fn unbind(&mut self, key: Oop) {
        self.dyn_bindings.retain(|(k, _)| *k != key);
    }

    /// The process-local value stored for `key` (§6.4).
    pub fn local(&self, key: Oop) -> Option<Oop> {
        self.proc_local
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }

    /// Stores the process-local value of `key`.
    pub fn set_local(&mut self, key: Oop, value: Oop) {
        match self.proc_local.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.proc_local.push((key, value)),
        }
    }

    /// A snapshot of the dynamic bindings for a child (§6.2: inheritance initialises state,
    /// it does not link).
    pub fn snapshot_bindings(&self) -> Vec<(Oop, Oop)> {
        self.dyn_bindings.clone()
    }

    /// Whether the process has an open chain of broader Level 0 (ADR-028 B.2, B.5; slice
    /// WS-L2.1): its [`attempt`](Self::attempt) is an [`AttemptKind::Level0Chain`] record, with
    /// [`txn`](Self::txn) `None` — the process is in no transaction (§22.1). One load and one
    /// compare.
    #[inline]
    pub fn level0_chain_open(&self) -> bool {
        self.attempt
            .as_deref()
            .is_some_and(|attempt| attempt.kind == AttemptKind::Level0Chain)
    }

    /// The current generation counter (diagnostics and tests).
    pub fn generation(&self) -> u64 {
        self.frames.generation()
    }
}

impl Process {
    /// Where a local collection's roots start (ADR-037 D.2; the stack's low-water mark, RV-Y3's
    /// hazard 7, slice WS-Y4): the first frame read and the first value stack slot read, for a
    /// domain whose last collection that left no plain local object reachable saw the frame
    /// generation counter at `generation` (0: none), a frame at `written` written since below
    /// the top (`usize::MAX`: none). The frames read are the topmost frame whose generation is at
    /// most `generation` — the frame running then, or one returned to since — and every frame
    /// above it, the lowest of them lowered to `written`; the stack from the lowest receiver slot
    /// of those frames. `(0, 0)`, everything, without a mark or with no older frame.
    pub fn local_roots_from(&self, generation: u64, written: usize) -> (usize, usize) {
        if generation == 0 {
            return (0, 0);
        }
        let mut k = self.frames.len();
        while k > 0 && self.frames[k - 1].generation > generation {
            k -= 1;
        }
        let first = k.saturating_sub(1).min(written);
        if first == 0 {
            return (0, 0);
        }
        let stack = self.frames[first..]
            .iter()
            .map(|f| (f.base as usize).saturating_sub(1))
            .min()
            .unwrap_or(self.stack.len());
        (first, stack.min(self.stack.len()))
    }

    /// A local collection's roots (ADR-037 D.2) from `frame` and `stack` up
    /// ([`local_roots_from`](Self::local_roots_from); slice WS-Y4): every root a read-only visit of
    /// [`Roots::trace`] hands but the frames below `frame` and the value stack's slots below
    /// `stack`.
    pub fn trace_local_roots(
        &mut self,
        frame: usize,
        stack: usize,
        visitor: &mut dyn FnMut(&mut Oop),
    ) {
        self.trace_from(Visit::Read, frame, stack, visitor);
    }

    /// The roots a local collection with the mark at `frame` and `stack` skips: the frames below
    /// `frame` and the value stack's slots below `stack` (the checks of slice WS-Y4: none names a
    /// plain local object of the domain).
    pub fn trace_below(&mut self, frame: usize, stack: usize, visitor: &mut dyn FnMut(&mut Oop)) {
        let stack = stack.min(self.stack.len());
        self.stack[..stack].iter_mut().for_each(&mut *visitor);
        let frame = frame.min(self.frames.len());
        self.frames[..frame]
            .iter_mut()
            .for_each(|f| f.trace(visitor));
    }

    /// [`Roots::trace`] from frame `frame` and value stack slot `stack` up (both 0 for the
    /// whole).
    fn trace_from(
        &mut self,
        visit: Visit,
        frame: usize,
        stack: usize,
        visitor: &mut dyn FnMut(&mut Oop),
    ) {
        visitor(&mut self.object);
        // The whole value stack: the slots a materialised frame's temporaries left hold `nil`,
        // which the interpreter's materialisation stores there (ADR-032 F item 1).
        let stack = stack.min(self.stack.len());
        self.stack[stack..].iter_mut().for_each(&mut *visitor);
        let frame = frame.min(self.frames.len());
        // §28.3 (slice WS-LY2): the visit of a changed class layout. Asked once, for a deep stack.
        if mt_heap::open_plan::is_open() {
            self.frames[frame..].iter_mut().for_each(Frame::renew);
        }
        self.frames[frame..]
            .iter_mut()
            .for_each(|f| f.trace(visitor));
        self.alloc_authorities.iter_mut().for_each(&mut *visitor);
        for (k, v) in &mut self.dyn_bindings {
            visitor(k);
            visitor(v);
        }
        for (k, v) in &mut self.proc_local {
            visitor(k);
            visitor(v);
        }
        for (facility, _) in &mut self.rules {
            visitor(facility);
        }
        for h in &mut self.handlers {
            visitor(&mut h.exception);
        }
        if !self.reserved_exhaustion.is_null() {
            visitor(&mut self.reserved_exhaustion);
        }
        // ADR-019 M: the attempt record with its logs and copies, and the reserved failure. For TESSERA
        // (B.3 as amended again for ADR-T01 H3, T47) the dead step meters and
        // pauses go first, so that only live keys are traced.
        self.prune_step_records();
        if let Some(attempt) = &mut self.attempt {
            attempt.trace(visitor);
        }
        // ADR-023 C.3 a (slice WS-W2.1): a process inside a transaction attempt reports itself to
        // the collection that traces it — its own regions' domain and its turn's actor's —, whose
        // weak policy then holds those regions' weak objects strongly for that collection, so that
        // no clear shows the attempt a state no serialization explains (§16.3). Outside a
        // collection's root tracing the report does nothing.
        // ADR-028 I.5 (slice WS-L2.1): a process with an open chain of broader Level 0 counts as
        // inside an attempt too, so that no clear falls between two reads of one weak slot within
        // a segment, and a recovery's undo restores a weak slot's old referent.
        if self.txn.is_some() || self.level0_chain_open() {
            mt_heap::note_inside_attempt(mt_heap::AttemptOwner {
                pid: self.authority.pid,
                actor: self.authority.actor,
            });
        }
        if !self.reserved_failure.is_null() {
            visitor(&mut self.reserved_failure);
        }
        if let Some(kept) = &mut self.kept {
            visitor(&mut kept.key);
        }
        // ADR-020 I.5: a storage's pending count registration names its storage.
        if let Some(pending) = &mut self.pending {
            pending.trace(visitor);
        }
        if let Some(suspended) = &mut self.authority.suspended {
            suspended.trace(visitor);
        }
        if let Some(CopyBegun::Filled(copy)) = &mut self.copying {
            visitor(copy);
        }
        // ADR-022 D.7: the attempt table's snapshots, results and the shells in its slots; a
        // shell a helper runs is that worker's root. A running shell holds its owner's table only
        // to poll the drop request (slice WS-L1.1): the owner traces the table, once.
        if let Some(table) = &self.level0
            && !self.kind.is_shell()
        {
            table.trace(visit, visitor);
        }
        if let ProcessState::Finished(v) = &mut self.state {
            visitor(v);
        }
        if let ProcessState::Terminated(Termination::Unhandled(failed)) = &mut self.state {
            failed.trace(visitor);
        }
    }
}

impl Process {
    /// Hands `visitor` what the process holds at this point of its established execution (§4.12.4): its
    /// activations with their receivers, variables and unfinished expressions, its bindings, the exceptions
    /// that its handlers have and the value that is on its way. It asks for a process outside a transaction.
    ///
    /// That is less than the collector's roots ([`Roots::trace`]), which also keep what only the runtime
    /// uses: the logs of an attempt, what execution ahead of an answer has read, the code of the frames, the
    /// exceptions held in reserve. A block's activation holds the closure, which holds what it has captured,
    /// and not the whole context that the block was made in ([`Held::Environment`]).
    pub fn for_each_held(&self, visitor: &mut dyn FnMut(Held)) {
        self.stack.iter().for_each(|&o| visitor(Held::Object(o)));
        self.held_bindings(&self.alloc_authorities, &self.dyn_bindings, visitor);
        self.held_bindings(&[], &self.proc_local, visitor);
        (self.handlers.iter()).for_each(|h| visitor(Held::Object(h.exception)));
        Self::held_by_frames(&self.frames, visitor);
    }

    fn held_bindings(
        &self,
        authorities: &[Oop],
        bindings: &[(Oop, Oop)],
        visitor: &mut dyn FnMut(Held),
    ) {
        authorities.iter().for_each(|&o| visitor(Held::Object(o)));
        for &(key, value) in bindings {
            visitor(Held::Object(key));
            visitor(Held::Object(value));
        }
    }

    fn held_by_frames(frames: &[Frame], visitor: &mut dyn FnMut(Held)) {
        for frame in frames {
            visitor(Held::Object(frame.receiver));
            visitor(Held::Activation(frame.context));
            if let FrameKind::Native(mut kind) = frame.kind {
                kind.trace(&mut |oop| visitor(Held::Object(*oop)));
            } else if !frame.outer.is_null() {
                let (closure, outer) = (frame.closure, frame.outer);
                visitor(Held::Environment { closure, outer });
            }
        }
    }

    /// What everybody else may take the process to hold ([`Roots::held`]; §4.12.4, "Tentative and provisional
    /// execution"). In a transaction it holds what it held at the entry, and a member of a transaction's family
    /// nothing at all: it began inside. What an attempt has written in place counts by its old contents.
    ///
    /// A process that runs ahead of an answer (Level 0) hands what it holds now as well as what it goes back to. So
    /// what it has only ahead of the answer counts too, which refuses a transfer that could be decided later.
    fn for_each_established(&self, visitor: &mut dyn FnMut(Held)) {
        if self.kind.is_shell() {
            return;
        }
        let attempt = self.attempt.as_deref();
        match attempt.filter(|attempt| attempt.kind == AttemptKind::Transaction) {
            Some(attempt) if attempt.member.is_some() || attempt.parent.is_some() => {}
            Some(attempt) => {
                let entry = &attempt.checkpoint;
                // The receiver and the argument of the boundary frame lie above the height.
                let height = self.stack.len().min(entry.operand_height + 2);
                (self.stack[..height].iter()).for_each(|&o| visitor(Held::Object(o)));
                self.held_bindings(&entry.alloc_authorities, &entry.dyn_bindings, visitor);
                self.held_bindings(&[], &entry.proc_local, visitor);
                let handlers = self.handlers.iter().take(entry.handlers);
                handlers.for_each(|h| visitor(Held::Object(h.exception)));
                let inside = self.live_index(attempt.boundary);
                let frames = inside.map_or(self.frames.len(), |boundary| boundary + 1);
                Self::held_by_frames(&self.frames[..frames], visitor);
            }
            None if self.is_member_without_record() => {}
            None => {
                self.for_each_held(visitor);
                if let Some(table) = &self.level0 {
                    table.each_rewind_point(&mut |oop| visitor(Held::Object(oop)));
                }
            }
        }
        let Some(attempt) = attempt else {
            return;
        };
        attempt.for_each_displaced(visitor);
        // Members that have finished have handed in what they have displaced, and wait for their turn.
        if let Some(family) = &attempt.operation {
            visitor(Held::Tentative(family.scope));
            (family.slots).for_each_record(|record| record.for_each_displaced(visitor));
        }
    }

    /// Whether the process is a member of a transaction's family that has handed in its record, or has not got one yet.
    /// Of an invocation outside any transaction, the boundary frame is another one.
    fn is_member_without_record(&self) -> bool {
        let boundary = |frame: &Frame| {
            matches!(
                frame.kind,
                FrameKind::Native(NativeKind::ChildBoundary { .. })
            )
        };
        self.attempt.is_none() && self.frames.iter().any(boundary)
    }

    /// The structured operations of the process that have not ended, by its frames: its task scopes, and the
    /// collection or join above which the handler of an offer runs.
    pub fn open_operations(&self) -> impl Iterator<Item = ScopeIdx> + '_ {
        self.frames.iter().filter_map(|frame| match frame.kind {
            FrameKind::Native(
                NativeKind::ScopeExit { scope, .. } | NativeKind::StructuredJoin { scope, .. },
            ) => Some(scope),
            _ => None,
        })
    }
}

impl Roots for Process {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.trace_from(visit, 0, 0, visitor);
    }

    fn held(&mut self, see: &mut dyn FnMut(Held)) {
        self.for_each_established(see);
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
        let ahead = self.level0.as_ref().is_some_and(|table| table.live() > 0);
        if self.kind.is_shell() || (self.attempt.is_none() && !ahead) {
            return;
        }
        if let Some(attempt) = self.attempt.as_deref_mut() {
            (attempt.undo).forget_old(nil, &mut |old| reaches(Reached::Object(old)));
            if let Some(family) = &attempt.operation {
                (family.slots).for_each_record(|record| {
                    (record.undo).forget_old(nil, &mut |old| reaches(Reached::Object(old)));
                });
            }
        }
        // Everything, established or not: what is established reaches nothing that was left out, and the old contents
        // in the log no longer do.
        let mut found = false;
        self.trace(Visit::Read, &mut |oop| {
            found = found || reaches(Reached::Object(*oop));
        });
        if let Some(attempt) = self.attempt.as_deref_mut() {
            let mut written = |record: &Attempt| {
                for entry in record.undo.entries() {
                    if let Location::Slot { object, slot } = entry.location
                        && matches!(entry.old, Undone::Oop(_))
                    {
                        found = found || reaches(Reached::Slot(object, slot));
                    }
                }
            };
            written(attempt);
            if let Some(family) = &attempt.operation {
                family.slots.for_each_record(|record| written(record));
                found = found || reaches(Reached::Operation(family.scope));
            }
            if found {
                attempt.code_epoch = Attempt::RUN_AGAIN;
            }
        }
        if found
            && ahead
            && let Some(table) = &self.level0
        {
            table.rewind_all(Attempt::RUN_AGAIN);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_authority::{Access, RegionId, SubdivisionId};

    fn process() -> Process {
        Process::new(
            1,
            Oop::small_integer(1).unwrap(),
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        )
    }

    fn method_frame(p: &mut Process, nargs: usize, ntemps: u16) -> FrameRef {
        let base = p.stack.len() - nargs;
        let receiver = p.stack[base - 1];
        for _ in nargs..ntemps as usize {
            p.stack.push(Oop::NULL);
        }
        p.push_frame(Frame::new(
            FrameKind::Method,
            Oop::small_integer(9).unwrap(),
            base,
            ntemps,
            receiver,
        ))
    }

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    #[test]
    fn a_process_hands_the_same_oops_in_every_visit_of_a_compaction() {
        // ADR-034 A.5 (slice WS-RC0): a process's roots checked against the contract by the
        // heap's harness — the same oops in the same order in the mark and the rewrite visit, the
        // rewrite's mapping of them in the third — and written back once; a process inside an
        // attempt reports itself in every visit, which changes no location.
        let r = |k: u64| Oop::from_address(0x1_0000 + 8 * k);
        let bump = |o: Oop| {
            if o.is_reference() {
                Oop::from_address(o.raw() + 8)
            } else {
                o
            }
        };
        let mut p = process();
        p.object = r(20);
        p.stack.extend([r(1), int(2), r(3)]);
        method_frame(&mut p, 1, 3);
        p.set_local(r(4), r(5));
        p.dyn_bindings.push((r(6), int(7)));
        p.reserved_failure = r(8);
        p.txn = Some(AttemptId(3));
        let records = mt_heap::check_visits(&mut p, &mut |o| bump(o))
            .expect("a process keeps ADR-034 A.5's contract");
        assert_eq!(records.mark, records.rewrite);
        assert!(records.mark.count() >= 12, "{}", records.mark.count());
        assert_eq!(p.object, r(21), "mapped once");
        assert_eq!(&p.stack[..3], &[r(2), int(2), r(4)]);
        assert_eq!(p.local(r(5)), Some(r(6)));
        assert_eq!(p.reserved_failure, r(9));
    }

    #[test]
    fn frames_follow_the_receiver_slot_convention_and_generations() {
        let mut p = process();
        p.stack.extend([int(10), int(1), int(2)]);
        let outer = method_frame(&mut p, 2, 3);
        assert_eq!(p.frames[0].receiver, int(10));
        assert_eq!(p.frames[0].base, 1);
        assert_eq!(p.frames[0].operand_base(), 4);
        assert_eq!(p.stack.len(), 4);
        assert_eq!(p.temp_location(0, 1, 10), TempLocation::Stack(2));
        p.stack.extend([int(20), int(3)]);
        let inner = method_frame(&mut p, 1, 1);
        assert!(p.is_live(outer) && p.is_live(inner));
        assert_eq!(p.live_index(inner), Some(1));
        assert_eq!(p.frames[1].generation, 2);
        let popped = p.return_value(int(99)).unwrap();
        assert_eq!(popped.generation, inner.generation);
        assert!(!p.is_live(inner));
        assert_eq!(p.stack, vec![int(10), int(1), int(2), Oop::NULL, int(99)]);
        // A new frame in the same slot has a different generation.
        p.stack.push(int(4));
        let again = method_frame(&mut p, 1, 1);
        assert_eq!(again.index, inner.index);
        assert_ne!(again.generation, inner.generation);
        assert!(!p.is_live(inner) && p.is_live(again));
        p.frames[1].context = int(77);
        assert_eq!(
            p.temp_location(1, 0, 10),
            TempLocation::Context {
                context: int(77),
                slot: 10
            }
        );
        assert!(p.frames[1].is_materialised() && !p.frames[1].is_native());
        assert_eq!(p.generation(), 3);
    }

    #[test]
    fn a_rearmed_process_is_new_but_for_its_capacities_and_generations() {
        // ADR-018 G.4 (WS-A7): re-armed for a new invocation, a settled process holds no oop of
        // its earlier life and answers every field as `Process::new` does, but keeps the
        // capacity of its vectors and goes on counting frame generations, so a reference to a
        // frame of its earlier life never denotes a frame of the new one.
        let mut p = process();
        p.stack.extend([int(10), int(1), int(2)]);
        let old = method_frame(&mut p, 2, 3);
        p.bind(int(5), int(6));
        p.steps = 40;
        p.child = Some(ChildIdx::new(3, 1));
        p.invocation = Some((ScopeIdx::new(1, 1), 4));
        p.state = ProcessState::Finished(int(9));
        p.tag_credit = true;
        let word = Arc::new(AtomicBool::new(false));
        p.cancel = Cancellation::sticky(Arc::clone(&word));
        p.cancel.mask_depth = 2;
        let capacity = p.stack.capacity();
        p.rearm(
            77,
            Oop::NULL,
            AuthorityContext::new(77, RegionId(1), SubdivisionId(3)),
        );
        let mut oops = 0;
        p.trace(Visit::Read, &mut |_| oops += 1);
        assert_eq!(oops, 1, "the Process object slot alone");
        assert_eq!((p.pid, p.steps, p.child, p.invocation), (77, 0, None, None));
        assert!(matches!(p.state, ProcessState::Runnable));
        assert!(p.frames.is_empty() && p.stack.is_empty() && p.dyn_bindings.is_empty());
        assert!(!p.tag_credit);
        assert_eq!(p.stack.capacity(), capacity);
        assert!(!p.is_live(old));
        p.stack.extend([int(10), int(1), int(2)]);
        let new = method_frame(&mut p, 2, 3);
        assert_eq!(new.index, old.index);
        assert_ne!(new.generation, old.generation);
        // The caller re-arms the cancellation state: the same word is kept, unmasked.
        p.cancel.rearm_sticky(&word);
        assert!(p.cancel.is_sticky());
        assert_eq!(p.cancel.mask_depth, 0);
        assert_eq!(Arc::strong_count(&word), 2, "kept, not cloned again");
    }

    #[test]
    fn dropping_frames_runs_hooks_and_prunes_handlers() {
        let mut p = process();
        p.stack.push(int(0));
        let bottom = method_frame(&mut p, 0, 0);
        p.frames[0].marker = Marker::Handler { active: true };
        let depth = p.authority.push_selection(p.authority.home);
        p.alloc_authorities.push(int(5));
        let alloc = p.push_native_fresh(
            NativeKind::AllocateDuring {
                depth: depth as u32,
            },
            Marker::RuntimeCleanup,
            int(1),
        );
        let run = p.push_native_fresh(
            NativeKind::HandlerRun {
                exception: int(2),
                handler: bottom,
                signal: RunsFor::OwnSignal { resumable: true },
            },
            Marker::RuntimeCleanup,
            int(2),
        );
        p.push_handler(HandlerActivation {
            exception: int(2),
            handler: bottom,
            run,
        });
        assert_eq!(p.find_handler(int(2)).map(|h| h.run), Some(run));
        assert_eq!(p.find_handler(int(3)), None);
        p.cancel.mask_depth = 1;
        p.push_native_fresh(
            NativeKind::UnwindContinue(Pending::Terminate(Termination::Cancelled)),
            Marker::RuntimeCleanup,
            Oop::NULL,
        );
        assert_eq!(p.frames.len(), 4);
        p.drop_frames_above(0);
        assert_eq!(p.frames.len(), 1);
        assert_eq!(
            p.stack,
            vec![int(0)],
            "truncated to the lowest dropped receiver slot"
        );
        assert_eq!(p.cancel.mask_depth, 0, "UnwindContinue released the mask");
        assert!(!p.authority.has_selection() && p.alloc_authorities.is_empty());
        assert!(
            p.handlers.is_empty(),
            "activation pruned with its run frame"
        );
        assert_eq!(p.frames[0].marker, Marker::Handler { active: false });
        assert!(!p.is_live(alloc) && !p.is_live(run));
        p.drop_all_frames();
        assert!(p.frames.is_empty() && p.stack.is_empty());
    }

    #[test]
    fn arming_a_cleanup_marks_done_masks_and_pushes_the_continuation() {
        let mut p = process();
        p.stack.extend([int(0), int(42)]);
        let ensure = method_frame(&mut p, 1, 1);
        p.frames[0].marker = Marker::Unwind { done: false };
        p.stack.push(int(1));
        method_frame(&mut p, 0, 0);
        assert_eq!(p.next_cleanup_above(0), Some(0));
        assert_eq!(p.next_cleanup_above(1), None);
        let pending = Pending::Return {
            home: ensure,
            value: int(7),
        };
        let location = p.arm_cleanup(0, pending, Oop::NULL, 10);
        assert_eq!(location, TempLocation::Stack(1));
        assert_eq!(p.stack[1], int(42), "the cleanup block is argument 1");
        assert_eq!(p.frames.len(), 2);
        assert_eq!(p.frames[0].marker, Marker::Unwind { done: true });
        assert_eq!(p.cancel.mask_depth, 1);
        assert_eq!(
            p.frames[1].kind,
            FrameKind::Native(NativeKind::UnwindContinue(pending))
        );
        assert_eq!(p.frames[1].receiver, Oop::NULL);
        assert_eq!(p.next_cleanup_above(0), None);
        let f = p.pop_frame().unwrap();
        assert!(f.is_native());
        assert_eq!(p.cancel.mask_depth, 0);
    }

    #[test]
    fn the_cleanup_of_an_accepted_cancellation_is_marked() {
        // Slices WS-CX and NF1 (§8.3, §8.5; ADR-003's amendments): the cancellation's own cleanups,
        // and those a failure runs that leaves one, inside it and below it; no other transfer's.
        let cancelled = Pending::Terminate(Termination::Cancelled);
        let unhandled = Pending::Terminate(Termination::Unhandled(int(9).into()));
        let ensure = |p: &mut Process| {
            p.stack.extend([int(0), int(42)]);
            method_frame(p, 1, 1);
            let index = p.frames.len() - 1;
            p.frames[index].marker = Marker::Unwind { done: false };
            index
        };
        let mut p = process();
        let outermost = ensure(&mut p);
        let outer = ensure(&mut p);
        let middle = ensure(&mut p);
        assert_eq!(p.cancellation_cleanup_above(0), None);
        p.arm_cleanup(middle, cancelled, Oop::NULL, 10);
        assert_eq!(p.cancellation_cleanup_above(0), Some(middle + 1));
        assert_eq!(p.cancellation_cleanup_above(middle + 2), None);
        // The completion of a handler inside stays there: the cleanup it runs is not the
        // cancellation's.
        let handler = marked_frames(&mut p, &[Marker::Handler { active: true }]);
        let inner = ensure(&mut p);
        let completion = Pending::HandlerReturn {
            handler: p.frame_ref(handler),
            value: int(7),
        };
        p.arm_cleanup(inner, completion, Oop::NULL, 10);
        assert_eq!(p.frames[inner + 1].marker, Marker::RuntimeCleanup);
        assert!(!p.frame_ended(handler));
        assert_eq!(p.cancellation_cleanup_above(0), Some(middle + 1));
        // A failure leaves the cleanup, and the one it runs inside is the cancellation's already:
        // the handler between the two has ended.
        p.frames[inner].marker = Marker::Unwind { done: false };
        p.arm_cleanup(inner, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames[inner + 1].marker, Marker::CancellationCleanup);
        assert_eq!(p.cancellation_cleanup_above(0), Some(inner + 1));
        assert!(p.frame_ended(handler));
        // The next cleanup's continuation carries the mark on, and that one's to the cleanup after
        // it, once it has ended.
        p.arm_cleanup(outer, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames.len(), outer + 2);
        assert_eq!(p.cancellation_cleanup_above(0), Some(outer + 1));
        p.arm_cleanup(outermost, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames.len(), outermost + 2);
        assert_eq!(p.cancellation_cleanup_above(0), Some(outermost + 1));
        assert_eq!(p.cancel.mask_depth, 1, "the dropped frames' masks went");
        p.pop_frame().unwrap();
        assert_eq!(p.cancel.mask_depth, 0, "the marked frame holds a mask");
        // Without a cancellation: a return is no exit, and a failure ends the process (§5.4).
        let returning = Pending::Return {
            home: FrameRef {
                index: 0,
                generation: p.frames[0].generation,
            },
            value: int(7),
        };
        for (pending, marker, exit) in [
            (returning, Marker::RuntimeCleanup, None),
            (unhandled, Marker::FailureCleanup, Some(1)),
        ] {
            let mut p = process();
            let only = ensure(&mut p);
            p.arm_cleanup(only, pending, Oop::NULL, 10);
            assert_eq!(p.frames[only + 1].marker, marker);
            assert_eq!(p.cancellation_cleanup_above(0), None);
            assert_eq!(p.exit_cleanup_above(0), exit.map(|above| only + above));
        }
    }

    /// Frames marked in turn, below them one method frame; answers the index of the first.
    fn marked_frames(p: &mut Process, markers: &[Marker]) -> usize {
        p.stack.extend([int(0), int(42)]);
        method_frame(p, 1, 1);
        let first = p.frames.len();
        for &marker in markers {
            p.stack.extend([int(0), int(42)]);
            method_frame(p, 1, 1);
            p.frames.last_mut().unwrap().marker = marker;
        }
        first
    }

    /// `nearest_marked` compares itself with the plain walk at every call; here on stacks of any shape, which
    /// lose and gain frames and marks between the cleanups. A note that outlived its frame would be found.
    #[test]
    fn what_an_unwinding_notes_of_the_frames_below_holds_while_they_change() {
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as usize % below
        };
        let marks = [
            Marker::None,
            Marker::Unwind { done: false },
            Marker::Unwind { done: false },
            Marker::Unwind { done: false },
            Marker::Handler { active: false },
            Marker::AbortBoundary,
            Marker::ScopeBoundary,
            Marker::FailureCleanup,
        ];
        let mut armed = 0;
        for _ in 0..300 {
            let mut p = process();
            marked_frames(&mut p, &[]);
            for _ in 0..120 {
                let top = p.frames.len() - 1;
                match random(12) {
                    0..=5 => {
                        for _ in 0..=random(4) {
                            let marker = marks[random(marks.len())];
                            marked_frames(&mut p, &[marker]);
                        }
                    }
                    6..=9 => {
                        let Some(index) = p.next_cleanup_above(random(top + 1)) else {
                            continue;
                        };
                        let target = p.frame_ref(random(index + 1));
                        let pending = match random(4) {
                            0 => Pending::Terminate(Termination::Cancelled),
                            1 => Pending::Terminate(Termination::Unhandled(int(9).into())),
                            2 => Pending::Return {
                                home: target,
                                value: int(7),
                            },
                            _ => Pending::HandlerReturn {
                                handler: target,
                                value: int(7),
                            },
                        };
                        p.arm_cleanup(index, pending, Oop::NULL, 10);
                        armed += 1;
                    }
                    10 => p.drop_frames_above(random(top + 1)),
                    // An attempt or a layer begins again or ends: its boundary is on top then.
                    _ if !p.frames[top].is_native() => {
                        p.frames[top].marker = marks[random(marks.len())];
                    }
                    _ => {}
                }
                // Seldom, so that frames go and others take their places before anybody asks again.
                if random(8) != 0 {
                    continue;
                }
                let below = p.frames.len() - 1;
                let plain = (0..below)
                    .rev()
                    .find(|&i| p.frames[i].marker == Marker::CancellationCleanup);
                assert_eq!(p.running_cancellation_cleanup(), plain);
            }
        }
        assert!(armed > 1_000, "{armed}");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn an_unwinding_through_many_cleanups_looks_at_each_frame_once() {
        for pending in [
            Pending::Terminate(Termination::Cancelled),
            Pending::Terminate(Termination::Unhandled(int(9).into())),
        ] {
            let mut p = process();
            let unwind = Marker::Unwind { done: false };
            marked_frames(&mut p, &[unwind, Marker::None].repeat(2_000));
            let frames = p.frames.len() as u64;
            let mut cleanups = 0;
            while let Some(index) = p.next_cleanup_above(0) {
                p.arm_cleanup(index, pending, Oop::NULL, 10);
                p.running_cancellation_cleanup();
                cleanups += 1;
            }
            assert_eq!(cleanups, 2_000);
            let looked = p.frames_looked_at;
            assert!(
                looked <= 3 * frames,
                "{pending:?}: {looked} looks at {frames} frames"
            );
        }
    }

    #[test]
    fn the_walk_of_live_frames_ends_or_jumps_at_an_exits_cleanup() {
        // Slice NF1 (§8.3, §18.4; ADR-040 C): from the cleanup of a cancellation nothing outside is
        // live; from that of a scope's abortive exit nothing between it and the scope's boundary.
        let live = |p: &Process| p.live_frames_below(p.frames.len()).collect::<Vec<_>>();
        let handler = Marker::Handler { active: true };

        let mut p = process();
        let at = marked_frames(&mut p, &[handler, handler]);
        assert_eq!(live(&p), [at + 1, at, at - 1]);
        assert_eq!(p.live_frames_below(at).collect::<Vec<_>>(), [at - 1]);
        assert_eq!(p.live_frames_below(0).next(), None);
        assert!(!p.frame_ended(at));

        // outside, the cancellation's cleanup, inside it.
        let mut p = process();
        let at = marked_frames(&mut p, &[handler, Marker::CancellationCleanup, handler]);
        assert_eq!(live(&p), [at + 2, at + 1]);
        assert!(p.frame_ended(at) && p.frame_ended(at - 1));
        assert!(!p.frame_ended(at + 2));
        assert_eq!(p.running_cancellation_cleanup(), Some(at + 1));
        assert_eq!(p.exit_cleanup_above(at + 2), None);

        // outside, a layer's boundary in a transaction's, in the layer, the exit's cleanup, in it.
        let mut p = process();
        let at = marked_frames(
            &mut p,
            &[
                handler,
                Marker::AbortBoundary,
                handler,
                Marker::AbortBoundary,
                handler,
                Marker::AbortCleanup,
                handler,
            ],
        );
        assert_eq!(
            live(&p),
            [at + 6, at + 5, at + 3, at + 2, at + 1, at, at - 1]
        );
        let ended = p.frames_below(p.frames.len()).filter(|&(_, ended)| ended);
        assert_eq!(ended.map(|(i, _)| i).collect::<Vec<_>>(), [at + 4]);
        assert!(p.frame_ended(at + 4), "the layer's");
        assert!(!p.frame_ended(at + 2), "the transaction's");
        assert_eq!(p.exit_cleanup_above(0), Some(at + 5));
        assert_eq!(p.running_cancellation_cleanup(), None);

        // The exit of a transaction that a cancellation's cleanup opened: the walk ends below.
        let mut p = process();
        let at = marked_frames(
            &mut p,
            &[
                handler,
                Marker::CancellationCleanup,
                Marker::AbortBoundary,
                handler,
                Marker::AbortCleanup,
            ],
        );
        assert_eq!(live(&p), [at + 4, at + 2, at + 1]);
        // On top, a cleanup's frame is that of one that has ended.
        p.drop_frames_above(at + 1);
        assert_eq!(p.running_cancellation_cleanup(), None);
    }

    #[test]
    fn no_exit_ends_an_answer_plan() {
        // ADR-041 E (§19.12.7, §8.4): the walk from a cleanup of an exit yields the governed blocks
        // around it, the process's body among them, and no handler or restart between.
        let live = |p: &Process| p.live_frames_below(p.frames.len()).collect::<Vec<_>>();
        let (body, block) = (
            Marker::Governed { body: true },
            Marker::Governed { body: false },
        );
        let handler = Marker::Handler { active: false };
        for (exit, expected) in [
            (Marker::AbortCleanup, vec![6, 4, 2, 1, 0]),
            (Marker::CancellationCleanup, vec![6, 4, 0]),
            (Marker::FailureCleanup, vec![6, 4, 0]),
        ] {
            let mut p = process();
            let markers = [
                body,
                handler,
                Marker::AbortBoundary,
                handler,
                block,
                Marker::Restart,
                exit,
            ];
            let at = marked_frames(&mut p, &markers);
            let walked: Vec<_> = live(&p).into_iter().filter(|&i| i >= at).collect();
            assert_eq!(walked, expected.iter().map(|i| at + i).collect::<Vec<_>>());
            assert!(p.frame_ended(at + 5) && !p.frame_ended(at + 4));
            // No walk begins at the block or at the restart: only one from above knows the exit.
            assert_eq!(
                [4, 5, 7].map(|i| p.exit_running(at + i)),
                [exit, exit, Marker::None]
            );
            assert_eq!(p.restarts_below(p.frames.len()).next(), None);
        }
    }

    #[test]
    fn a_failure_ends_what_its_body_established() {
        // §5.4, §10.8: below the cleanup of a failure that ends the body of a task scope, what the
        // body established; what lies below the scope lives on. Without a scope everything has ended.
        let handler = Marker::Handler { active: false };
        for (scope, expected) in [
            (Marker::ScopeBoundary, [false, false, true]),
            (Marker::None, [true, true, true]),
        ] {
            let mut p = process();
            let markers = [handler, scope, handler, Marker::FailureCleanup];
            let at = marked_frames(&mut p, &markers);
            p.cancel.mask_depth += 1;
            assert_eq!([0, 1, 2].map(|i| p.frame_ended(at + i)), expected);
            assert_eq!(p.exit_cleanup_above(at), Some(at + 3));
        }
        // What a cleanup of the failure has set up lives on while a transfer to the first handler runs a
        // cleanup inside it, and ends with the next one of the body. A failure that leaves it ends it at
        // once.
        let unhandled = Pending::Terminate(Termination::Unhandled(int(9).into()));
        for (failing, inside) in [(false, [false, true, false]), (true, [false, true, true])] {
            let mut p = process();
            let ensure = Marker::Unwind { done: false };
            let markers = [handler, Marker::ScopeBoundary, ensure, handler, ensure];
            let at = marked_frames(&mut p, &markers);
            p.arm_cleanup(at + 4, unhandled, Oop::NULL, 10);
            let own = marked_frames(&mut p, &[handler, ensure]);
            let leaving = Pending::HandlerReturn {
                handler: p.frame_ref(at),
                value: int(1),
            };
            let pending = if failing { unhandled } else { leaving };
            p.arm_cleanup(own + 1, pending, Oop::NULL, 10);
            let ended = [at, at + 3, own].map(|i| p.frame_ended(i));
            assert_eq!(ended, inside, "{pending:?}");
            p.arm_cleanup(at + 2, pending, Oop::NULL, 10);
            assert_eq!(p.frames.len(), at + 4, "the next cleanup of the body");
            assert_eq!(p.frames[at + 3].marker, Marker::FailureCleanup);
        }
    }

    #[test]
    fn a_completion_is_for_the_innermost_handler_that_has_not_ended() {
        // §18.4, "Handler completion in a cleanup block": two handlers of one exception, the inner one in
        // the transaction whose exit runs the cleanup.
        let handler = Marker::Handler { active: true };
        let mut p = process();
        let at = marked_frames(&mut p, &[handler, Marker::AbortBoundary, handler, handler]);
        for (exception, below) in [(5, 0), (5, 2), (6, 3)] {
            p.push_handler(HandlerActivation {
                exception: int(exception),
                handler: p.frame_ref(at + below),
                run: p.frame_ref(at + 3),
            });
        }
        let found = |p: &Process, exception| {
            let handler = p.find_handler(int(exception))?.handler;
            p.live_index(handler).map(|index| index - at)
        };
        assert_eq!([found(&p, 5), found(&p, 6)], [Some(2), Some(3)]);
        p.cancel.mask_depth += 1;
        marked_frames(&mut p, &[Marker::AbortCleanup]);
        assert_eq!([found(&p, 5), found(&p, 6)], [Some(0), None]);
        marked_frames(&mut p, &[Marker::CancellationCleanup]);
        assert_eq!(found(&p, 5), None);
    }

    #[test]
    fn a_signal_is_its_innermost_live_frame_that_pass_did_not_push() {
        // ADR-040 B (§5.5.5): `outer` and a second `signal` begin a signal of their own, `pass`
        // none; the default action's activation is the signal's frame while it runs.
        let mut p = process();
        let active = Marker::Handler { active: true };
        let bottom = marked_frames(&mut p, &[active, active]);
        let (other_handler, handler) = (p.frame_ref(bottom), p.frame_ref(bottom + 1));
        let e = int(5);
        let search = |p: &mut Process, exception, begun_by| {
            let kind = NativeKind::HandlerSearch {
                exception,
                cursor: 0,
                begun_by,
                resumable: None,
                asking: false,
            };
            p.push_native_fresh(kind, Marker::None, exception);
            p.frames.len() - 1
        };
        assert_eq!(p.signal_of(e), None);
        let first = search(&mut p, e, SearchBy::Signal);
        p.frames[first].kind = FrameKind::Native(NativeKind::HandlerRun {
            exception: e,
            handler,
            signal: RunsFor::OwnSignal { resumable: true },
        });
        assert_eq!(p.signal_resumable(e), Some(true));
        let other = search(&mut p, int(6), SearchBy::Signal);
        assert_eq!(
            (p.signal_of(e), p.signal_of(int(6))),
            (Some(first), Some(other))
        );
        assert!(p.goes_on_with(bottom, first, e));
        let asking = search(&mut p, e, SearchBy::IsNested);
        assert_eq!(p.signal_of(e), Some(first), "isNested signals nothing");
        assert_eq!(p.signal_resumable(e), Some(true));
        p.drop_frames_above(asking - 1);
        let passing = search(&mut p, e, SearchBy::Pass);
        assert_eq!(p.signal_of(e), Some(first), "pass signals nothing");
        assert!(p.goes_on_with(bottom, passing, e), "it goes on with it");
        p.push_handler(HandlerActivation {
            exception: e,
            handler,
            run: p.frame_ref(first),
        });
        // What `pass` took out of a transaction is, handed on by a further handler, still that signal.
        let height = p.frames.len();
        for (pass, expected) in [(true, Some(first)), (false, None)] {
            let delivery = NativeKind::Forwarded {
                exception: int(7),
                handler,
                pass,
                lost: false,
                reserved: Oop::NULL,
            };
            p.push_native_fresh(delivery, Marker::None, Oop::NULL);
            let delivered = search(&mut p, int(7), SearchBy::Signal);
            p.frames[delivered].kind = FrameKind::Native(NativeKind::HandlerRun {
                exception: int(7),
                handler: other_handler,
                signal: RunsFor::OwnSignal { resumable: false },
            });
            assert!(p.delivers(delivered, int(7)) && !p.delivers(delivered, e));
            p.push_handler(HandlerActivation {
                exception: int(7),
                handler: other_handler,
                run: p.frame_ref(delivered),
            });
            let top = p.frames.len();
            assert_eq!(
                p.signal_passed_by(other_handler, top),
                expected.or(Some(delivered)).map(|signal| (signal, true))
            );
            assert_eq!(p.signal_passed_by(handler, height), Some((first, true)));
            let again = search(&mut p, int(7), SearchBy::Signal);
            assert_eq!(p.signal_of(int(7)), Some(again));
            assert_eq!(
                p.signal_passed_by(other_handler, again + 1),
                expected.or(Some(delivered)).map(|signal| (signal, true)),
                "a second signal, which the handler does not handle"
            );
            p.drop_frames_above(height - 1);
        }
        assert_eq!(
            p.signal_resumable(e),
            Some(true),
            "that of the signal passed"
        );
        let outer = search(&mut p, e, SearchBy::Outer);
        assert_eq!(p.signal_of(e), Some(outer));
        assert_eq!(
            p.signal_resumable(e),
            None,
            "a signal that has not asked yet"
        );
        assert!(!p.goes_on_with(bottom, outer, e), "a second signal");
        p.drop_frames_above(outer - 1);
        assert_eq!(p.signal_of(e), Some(first), "the earlier signal again");
        // Default actions: after a pass, then of a signal.
        let own = RunsFor::OwnSignal { resumable: false };
        for (signal, expected) in [(RunsFor::PassedSignal, Some(first)), (own, None)] {
            p.stack.push(e);
            method_frame(&mut p, 0, 0);
            let at = p.frames.len() - 1;
            p.frames[at].receiver = e;
            p.frames[at].marker = Marker::DefaultAction(signal);
            assert_eq!(p.signal_of(e), expected.or(Some(at)));
            assert_eq!(p.signal_resumable(e), Some(expected.is_some()));
        }
        // An exit ends the signals below its cleanup.
        marked_frames(&mut p, &[Marker::CancellationCleanup]);
        assert_eq!(p.signal_of(e), None);
    }

    #[test]
    fn a_search_passes_over_what_lies_between_a_handler_block_and_its_on_do() {
        // §5.5.5: which handlers are asked, innermost first.
        let mut p = process();
        let handler = |active| Marker::Handler { active };
        let run = |p: &mut Process, handler| {
            let kind = NativeKind::HandlerRun {
                exception: int(9),
                handler,
                signal: RunsFor::OwnSignal { resumable: true },
            };
            p.push_native_fresh(kind, Marker::None, Oop::NULL);
            p.frames.len() - 1
        };
        let asked = |p: &Process| {
            p.search_frames_below(p.frames.len())
                .filter_map(|(i, asked)| asked.then_some(i))
                .collect::<Vec<_>>()
        };
        let at = marked_frames(&mut p, &[handler(false), handler(true), handler(false)]);
        assert_eq!(asked(&p), [at + 2, at]);
        let outer = p.frame_ref(at + 1);
        let signal = run(&mut p, outer);
        assert_eq!(asked(&p), [at], "the one between is passed over");
        let own = marked_frames(&mut p, &[handler(true), handler(false)]);
        assert_eq!(asked(&p), [own + 1, at], "those of the block are asked");
        let inner = p.frame_ref(own);
        run(&mut p, inner);
        assert_eq!(asked(&p), [at], "a block within the block");
        // The default action after a pass in the first block goes on from the signal, as if nobody ran;
        // that of an outer, which is a signal, lies in the block.
        p.drop_frames_above(signal);
        let around = marked_frames(&mut p, &[handler(false)]);
        p.stack.push(int(9));
        method_frame(&mut p, 0, 0);
        let top = p.frames.len() - 1;
        p.frames[top].marker = Marker::DefaultAction(RunsFor::OwnSignal { resumable: true });
        assert_eq!(asked(&p), [around, at]);
        p.frames[top].marker = Marker::DefaultAction(RunsFor::PassedSignal);
        assert_eq!(asked(&p), [at + 2, at + 1, at], "the one that passed, too");
        // It takes a signal of the default action, for another exception, and runs until that block ends.
        let of_the_action = run(&mut p, outer);
        let FrameKind::Native(NativeKind::HandlerRun { exception, .. }) =
            &mut p.frames[of_the_action].kind
        else {
            unreachable!()
        };
        *exception = int(8);
        assert_eq!(asked(&p), [at]);
        for (at_run, exception) in [(signal, int(9)), (of_the_action, int(8))] {
            let run = p.frame_ref(at_run);
            p.push_handler(HandlerActivation {
                exception,
                handler: outer,
                run,
            });
        }
        p.drop_frames_above(of_the_action - 1);
        assert_eq!(p.frames[at + 1].marker, handler(true));
        assert_eq!(asked(&p), [at + 2, at + 1, at]);
        // The action is left for the block that has passed, which goes on.
        p.drop_frames_above(top - 1);
        assert_eq!(asked(&p), [around, at]);
        p.drop_frames_above(signal - 1);
        assert_eq!(p.frames[at + 1].marker, handler(false));
        // The exception selector of the second handler is asked: what it sets up is asked for its signals,
        // then what encloses the `on:do:`. A search that asks nobody at the moment leaves nothing out.
        let search = |p: &mut Process, cursor: usize, asking: bool| {
            let kind = NativeKind::HandlerSearch {
                exception: int(7),
                cursor: cursor as u32,
                begun_by: SearchBy::Signal,
                resumable: Some(true),
                asking,
            };
            p.push_native_fresh(kind, Marker::None, int(7));
        };
        let mut p = process();
        let at = marked_frames(&mut p, &[handler(false), handler(false), handler(false)]);
        for cursor in [at + 3, at + 1] {
            search(&mut p, cursor, false);
            assert_eq!(asked(&p), [at + 2, at + 1, at]);
            p.drop_frames_above(at + 2);
        }
        search(&mut p, at + 1, true);
        assert_eq!(asked(&p), [at]);
        let own = marked_frames(&mut p, &[handler(false)]);
        assert_eq!(asked(&p), [own, at]);
        search(&mut p, at, true);
        assert!(asked(&p).is_empty(), "a question within the other");
        // Whatever has begun the search: `isNested` asks in the same way.
        for begun_by in [SearchBy::Outer, SearchBy::Pass, SearchBy::IsNested] {
            p.drop_frames_above(at + 2);
            search(&mut p, at + 1, true);
            let top = p.frames.len() - 1;
            let FrameKind::Native(NativeKind::HandlerSearch { begun_by: by, .. }) =
                &mut p.frames[top].kind
            else {
                unreachable!()
            };
            *by = begun_by;
            assert_eq!(asked(&p), [at]);
        }
        // An exit ends what lies above the scope's boundary. The handler outside it goes on.
        let mut p = process();
        let scope = Marker::ScopeBoundary;
        let at = marked_frames(
            &mut p,
            &[handler(true), handler(false), scope, handler(false)],
        );
        let outside = p.frame_ref(at);
        run(&mut p, outside);
        let cleanup = marked_frames(&mut p, &[Marker::FailureCleanup, handler(false)]);
        assert_eq!(asked(&p), [cleanup + 1]);
        let mut seen = p.search_frames_below(p.frames.len());
        assert!(seen.any(|(i, _)| i == at + 2), "a boundary is told");
    }

    #[test]
    fn a_pass_goes_on_with_the_signal_that_its_handler_has() {
        // §5.5.5: the handler of the first signal above a delivery signals the exception again. It passes
        // the first one, from a handler of what the default action of the second signals, or in a cleanup
        // block after an exit that has ended the second with its handler.
        let e = int(7);
        let active = Marker::Handler { active: true };
        let own = RunsFor::OwnSignal { resumable: true };
        let search = |p: &mut Process, begun_by| {
            let kind = NativeKind::HandlerSearch {
                exception: e,
                cursor: 0,
                begun_by,
                resumable: None,
                asking: false,
            };
            p.push_native_fresh(kind, Marker::None, e);
            p.frames.len() - 1
        };
        let handled = |p: &mut Process, handler, signal| {
            let index = search(p, SearchBy::Signal);
            p.frames[index].kind = FrameKind::Native(NativeKind::HandlerRun {
                exception: e,
                handler,
                signal,
            });
            let run = p.frame_ref(index);
            p.push_handler(HandlerActivation {
                exception: e,
                handler,
                run,
            });
            index
        };
        let default_action = |p: &mut Process, signal| {
            p.stack.push(e);
            method_frame(p, 0, 0);
            let index = p.frames.len() - 1;
            p.frames[index].marker = Marker::DefaultAction(signal);
            index
        };
        for in_cleanup in [false, true] {
            let mut p = process();
            let outer = marked_frames(&mut p, &[active, active]);
            let (outer, first_handler) = (p.frame_ref(outer), p.frame_ref(outer + 1));
            let delivery = NativeKind::Forwarded {
                exception: e,
                handler: outer,
                pass: false,
                lost: false,
                reserved: Oop::NULL,
            };
            p.push_native_fresh(delivery, Marker::None, Oop::NULL);
            let delivery = p.frames.len() - 1;
            let first = handled(&mut p, first_handler, own);
            let second = if in_cleanup {
                let body = marked_frames(&mut p, &[Marker::ScopeBoundary, active]);
                let inner = p.frame_ref(body + 1);
                let second = handled(&mut p, inner, own);
                let passing = search(&mut p, SearchBy::Pass);
                assert_eq!(p.signal_of(e), Some(second), "a pass of the second one");
                assert!(!p.goes_on_with(delivery, passing, e));
                p.drop_frames_above(passing - 1);
                p.cancel.mask_depth += 1;
                marked_frames(&mut p, &[Marker::FailureCleanup]);
                assert_eq!(p.signal_of(e), Some(first), "the second one has ended");
                second
            } else {
                // The `on:do:` of what the default action signals lies in the first handler's block.
                let within = marked_frames(&mut p, &[active]);
                let within = p.frame_ref(within);
                let second = default_action(&mut p, own);
                let passing = search(&mut p, SearchBy::Pass);
                // The action itself passes: it stands where it is.
                assert_eq!([p.signal_of(e), p.signal_handled(e)], [Some(second); 2]);
                assert!(!p.goes_on_with(delivery, passing, e));
                p.drop_frames_above(passing - 1);
                let run = NativeKind::HandlerRun {
                    exception: int(8),
                    handler: within,
                    signal: own,
                };
                p.push_native_fresh(run, Marker::None, Oop::NULL);
                assert_eq!(p.signal_of(e), Some(second));
                second
            };
            assert!(!p.goes_on_with(delivery, second, e));
            assert_eq!(p.find_handler(e).unwrap().handler, first_handler);
            assert_eq!(p.signal_handled(e), Some(first));
            let height = p.frames.len();
            for signal in [SearchBy::Signal, SearchBy::Pass] {
                let next = search(&mut p, signal);
                let passes = signal == SearchBy::Pass;
                assert_eq!(p.signal_of(e), Some(if passes { first } else { next }));
                assert_eq!(p.goes_on_with(delivery, next, e), passes);
                assert_eq!(p.delivers(next, e), passes);
                let passed = p.signal_passed_by(first_handler, next + 1);
                assert_eq!(passed, Some((first, true)));
                p.drop_frames_above(height - 1);
            }
            // Its default action, or the handler that gets it and what that one passes on.
            let action = default_action(&mut p, RunsFor::PassedSignal);
            assert_eq!(p.signal_of(e), Some(first));
            assert!(p.delivers(action, e) && !p.delivers(second, e));
            p.drop_frames_above(action - 1);
            handled(&mut p, outer, RunsFor::PassedSignal);
            assert_eq!([p.signal_of(e), p.signal_handled(e)], [Some(first); 2]);
            search(&mut p, SearchBy::Pass);
            assert_eq!(p.signal_of(e), Some(first));
        }
    }

    #[test]
    fn a_signal_that_many_handlers_have_passed_is_found_on_a_small_stack() {
        // A worker has 2 MiB. In the second chain each handler has outlived the block in which it passed.
        let e = int(5);
        let run = |p: &mut Process, handler, signal| {
            let kind = NativeKind::HandlerRun {
                exception: e,
                handler,
                signal,
            };
            p.push_native_fresh(kind, Marker::None, e);
            p.frames.len() - 1
        };
        for (outlived, passes) in [(false, 20_000), (true, 2_000)] {
            let mut p = process();
            let handler = marked_frames(&mut p, &[Marker::Handler { active: true }]);
            let handler = p.frame_ref(handler);
            let signal = run(&mut p, handler, RunsFor::OwnSignal { resumable: true });
            marked_frames(&mut p, &[Marker::ScopeBoundary]);
            for _ in 0..passes {
                run(&mut p, handler, RunsFor::PassedSignal);
                if outlived {
                    marked_frames(&mut p, &[Marker::FailureCleanup]);
                }
            }
            let found = std::thread::Builder::new()
                .stack_size(128 * 1024)
                .spawn(move || (p.signal_of(e), p.signal_handled(e)))
                .unwrap();
            assert_eq!(found.join().unwrap(), (Some(signal), Some(signal)));
        }
    }

    #[test]
    fn a_handler_that_outlives_its_signal_does_not_get_an_earlier_one() {
        // §10.8, §5.5.5. On the stack: a handler outside, the first handler with its signal, a task scope,
        // the later signal, and a cleanup of the scope's failure.
        let e = int(5);
        let run = |p: &mut Process, handler, signal| {
            let kind = NativeKind::HandlerRun {
                exception: e,
                handler,
                signal,
            };
            p.push_native_fresh(kind, Marker::None, e);
            p.frames.len() - 1
        };
        let own = RunsFor::OwnSignal { resumable: true };
        let (active, scope) = (Marker::Handler { active: true }, Marker::ScopeBoundary);
        for (later, handled_outside, expected) in [
            (own, true, None),
            // The first handler passed its signal, which lies outside the scope.
            (RunsFor::PassedSignal, true, Some(true)),
            // The handler of the later signal lies in the body, and has ended with it.
            (own, false, Some(true)),
        ] {
            let mut p = process();
            let outside = marked_frames(&mut p, &[active, active]);
            let (outer, inner) = (p.frame_ref(outside), p.frame_ref(outside + 1));
            let first = run(&mut p, inner, own);
            let within = marked_frames(&mut p, &[scope, active]) + 1;
            let handler = if handled_outside {
                outer
            } else {
                p.frame_ref(within)
            };
            let second = run(&mut p, handler, later);
            let live = if later == own { second } else { first };
            assert_eq!(p.signal_of(e), Some(live));
            // A second handler further out, which has got the later one through `pass`, is no other case.
            let passed = run(&mut p, outer, RunsFor::PassedSignal);
            assert_eq!(p.signal_of(e), Some(live));
            marked_frames(&mut p, &[Marker::FailureCleanup]);
            let through_pass = if handled_outside { expected } else { None };
            assert_eq!(p.signal_of(e), through_pass.map(|_| first));
            p.drop_frames_above(passed - 1);
            marked_frames(&mut p, &[Marker::FailureCleanup]);
            assert_eq!(p.signal_of(e), expected.map(|_| first));
            p.drop_frames_above(second - 1);
            assert_eq!(p.signal_of(e), Some(first), "the later handler has ended");
        }
    }

    #[test]
    fn the_restarts_of_a_signal_are_the_live_ones_below_it() {
        // ADR-040 B, C (§5.5.3): innermost first, each with whether it abandons a transaction;
        // without those of a scope whose abortive exit runs its cleanup.
        let restarts = |p: &Process| p.restarts_below(p.frames.len()).collect::<Vec<_>>();
        let mut p = process();
        let at = marked_frames(
            &mut p,
            &[
                Marker::Restart,
                Marker::AbortBoundary,
                Marker::Restart,
                Marker::None,
                Marker::Restart,
            ],
        );
        assert_eq!(restarts(&p), [(at + 4, false), (at + 2, false), (at, true)]);
        assert_eq!(p.restarts_below(at + 1).next(), Some((at, false)));
        let inside = marked_frames(&mut p, &[Marker::AbortCleanup, Marker::Restart]) + 1;
        assert_eq!(restarts(&p), [(inside, false), (at, true)]);
        marked_frames(&mut p, &[Marker::CancellationCleanup]);
        assert_eq!(restarts(&p), []);
    }

    #[test]
    fn a_return_of_a_handler_outside_a_failing_scope_leaves_its_cleanup() {
        // §10.8: who performs the return decides. `Run(i)` is the frame of a handler that runs, whose
        // `on:do:` is the i-th frame, `To(i)` that of a cleanup which the completion of that handler runs,
        // `leaving` the same for the first one, and `failing` that of a cleanup which a failure runs; the
        // return is performed on top, towards the lowest frame. `Search(i, asking)` is the frame of a
        // search that has come to the i-th frame, and that asks its selector if `asking`.
        #[derive(Clone, Copy)]
        enum F {
            On(Marker),
            Run(usize),
            Search(usize, bool),
            To(usize),
            Fails,
        }
        use F::{Fails, On, Run, Search, To};
        let frames = |list: &[F]| {
            let mut p = process();
            let mut at = Vec::new();
            for &frame in list {
                at.push(match frame {
                    On(marker) => marked_frames(&mut p, &[marker]),
                    Run(handler) => {
                        let kind = NativeKind::HandlerRun {
                            exception: int(9),
                            handler: p.frame_ref(at[handler]),
                            signal: RunsFor::OwnSignal { resumable: true },
                        };
                        p.push_native_fresh(kind, Marker::None, Oop::NULL);
                        p.frames.len() - 1
                    }
                    Search(handler, asking) => {
                        let kind = NativeKind::HandlerSearch {
                            exception: int(9),
                            cursor: at[handler] as u32,
                            begun_by: SearchBy::Signal,
                            resumable: Some(true),
                            asking,
                        };
                        p.push_native_fresh(kind, Marker::None, Oop::NULL);
                        p.frames.len() - 1
                    }
                    Fails => {
                        let failure = Termination::Unhandled(int(9).into());
                        let kind = NativeKind::UnwindContinue(Pending::Terminate(failure));
                        p.push_native_fresh(kind, Marker::FailureCleanup, Oop::NULL);
                        p.frames.len() - 1
                    }
                    To(handler) => {
                        let pending = Pending::HandlerReturn {
                            handler: p.frame_ref(at[handler]),
                            value: int(1),
                        };
                        let kind = NativeKind::UnwindContinue(pending);
                        p.push_native_fresh(kind, Marker::RuntimeCleanup, Oop::NULL);
                        p.frames.len() - 1
                    }
                });
            }
            (p, at)
        };
        let handler = On(Marker::Handler { active: true });
        let scope = On(Marker::ScopeBoundary);
        let (failing, leaving) = (Fails, To(0));
        for (list, stops) in [
            // The cleanup itself, a handler that it has set up, and one from outside.
            (vec![handler, scope, failing], Some(2)),
            (vec![handler, scope, failing, handler, Run(3)], Some(2)),
            (vec![handler, scope, failing, Run(0)], None),
            // In a handler that the one from outside sets up, and in one that the cleanup has set up
            // and that takes a signal of the handler from outside.
            (vec![handler, scope, failing, Run(0), handler, Run(4)], None),
            (
                vec![handler, scope, failing, handler, Run(0), Run(3)],
                Some(2),
            ),
            // Two cleanups of the same body, one inside the other.
            (vec![handler, scope, failing, failing, Run(0)], None),
            // An ending process, a cancellation, an abortive exit.
            (vec![handler, failing, Run(0)], Some(1)),
            (
                vec![handler, scope, On(Marker::CancellationCleanup), Run(0)],
                Some(2),
            ),
            (
                vec![
                    handler,
                    On(Marker::AbortBoundary),
                    On(Marker::AbortCleanup),
                    Run(0),
                ],
                Some(2),
            ),
            // The scope around fails too: a handler outside both leaves both, one that the cleanup of
            // the outer scope has set up ends that cleanup.
            (vec![handler, scope, failing, scope, failing, Run(0)], None),
            (
                vec![scope, failing, handler, scope, failing, Run(2)],
                Some(1),
            ),
            // The transfer of a handler outside stays, in the body's cleanup, in a scope that this one has
            // opened and in the handler's own block; a handler further in that takes a signal there.
            (vec![handler, scope, failing, leaving], Some(3)),
            (vec![handler, scope, failing, scope, leaving], Some(4)),
            (vec![handler, scope, failing, Run(0), leaving], Some(4)),
            (
                vec![handler, scope, failing, scope, leaving, handler, Run(5)],
                Some(4),
            ),
            // A handler around that cleanup: the return of one that the body's cleanup has set up is not
            // performed, and the transfer stays. That of the handler's own block, and of the handler
            // outside once more, is.
            (
                vec![handler, scope, failing, scope, handler, leaving, Run(4)],
                Some(5),
            ),
            (
                vec![handler, scope, failing, Run(0), handler, leaving, Run(4)],
                None,
            ),
            (vec![handler, scope, failing, leaving, Run(0)], None),
            // No body fails.
            (vec![handler, scope, leaving], None),
            // A cleanup of the inner scope fails on the transfer's way, and that one has been replaced: a
            // return held further out ends the cleanup there. A scope between keeps the failure to itself.
            (
                vec![
                    handler,
                    scope,
                    failing,
                    handler,
                    scope,
                    leaving,
                    failing,
                    Run(3),
                ],
                Some(2),
            ),
            (
                vec![
                    handler,
                    scope,
                    failing,
                    handler,
                    scope,
                    leaving,
                    scope,
                    failing,
                    Run(3),
                ],
                Some(5),
            ),
            // The same with the transfer of a handler that the cleanup of the failing body has set up. The
            // return of the cleanup that it runs is held there too, or performed if it stays within.
            (
                vec![handler, scope, failing, handler, leaving, To(3), Run(3)],
                Some(2),
            ),
            (
                vec![handler, scope, failing, handler, leaving, To(3)],
                Some(2),
            ),
            (
                vec![handler, scope, failing, leaving, handler, To(4), Run(4)],
                Some(3),
            ),
            // One that leaves the failing body too unwinds the cleanup of the first as well.
            (
                vec![
                    handler,
                    scope,
                    failing,
                    Run(0),
                    leaving,
                    handler,
                    To(0),
                    Run(5),
                ],
                Some(6),
            ),
        ] {
            // The selector of a handler, while it is asked, does as its block. What a search calls
            // before it asks or when all have answered belongs to the code that signals.
            let asked = |frame: &F| match *frame {
                Run(handler) => Search(handler, true),
                other => other,
            };
            for list in [list.iter().map(asked).collect(), list] {
                let (p, at) = frames(&list);
                assert_eq!(p.return_stops_at(0), stops.map(|stop: usize| at[stop]));
            }
        }
        // Back to the block in which the handler that took over was set up, the return is performed.
        let (p, at) = frames(&[handler, scope, failing, handler, leaving, To(3)]);
        assert_eq!(p.return_stops_at(at[3]), None);
        let (p, at) = frames(&[handler, scope, failing, Search(0, false)]);
        assert_eq!(p.return_stops_at(0), Some(at[2]));
        // On its way: the cleanups of the handler's own block are not the body's, those of the body are.
        let ensure = On(Marker::Unwind { done: false });
        let (mut p, at) = frames(&[handler, scope, ensure, failing, Run(0), ensure]);
        let leaving = Pending::Return {
            home: p.frame_ref(at[0]),
            value: int(7),
        };
        for (cleanup, marker) in [(5, Marker::RuntimeCleanup), (2, Marker::FailureCleanup)] {
            p.arm_cleanup(at[cleanup], leaving, Oop::NULL, 10);
            assert_eq!(p.frames[at[cleanup] + 1].marker, marker);
        }
    }

    #[test]
    fn a_transfer_that_abandons_a_transaction_marks_its_cleanups() {
        // Slice NF1 (§18.4, §18.5): the boundary nearest below decides, for the completion of a
        // handler with the handler below it; another transfer's cleanup has no mark. A cleanup of
        // the scope's exit between the two changes nothing: a transfer that leaves the scope leaves
        // it too. A failure in a task scope that a cancellation's cleanup runs ends at the scope.
        let unhandled = Pending::Terminate(Termination::Unhandled(int(9).into()));
        let returning = Pending::Return {
            home: FrameRef {
                index: 0,
                generation: 1,
            },
            value: int(7),
        };
        let ensure = Marker::Unwind { done: false };
        for (below, pending, marker) in [
            (vec![Marker::AbortBoundary], unhandled, Marker::AbortCleanup),
            (
                vec![Marker::AbortBoundary],
                returning,
                Marker::RuntimeCleanup,
            ),
            // A failure that ends the process or the body of a task scope (§5.4, §10.8).
            (vec![], unhandled, Marker::FailureCleanup),
            (vec![], returning, Marker::RuntimeCleanup),
            (
                vec![Marker::ScopeBoundary],
                unhandled,
                Marker::FailureCleanup,
            ),
            (
                vec![Marker::ScopeBoundary],
                returning,
                Marker::RuntimeCleanup,
            ),
            (
                vec![Marker::FailureCleanup],
                unhandled,
                Marker::FailureCleanup,
            ),
            (
                vec![Marker::AbortBoundary, Marker::AbortCleanup],
                unhandled,
                Marker::AbortCleanup,
            ),
            (
                vec![Marker::CancellationCleanup, Marker::AbortBoundary],
                unhandled,
                Marker::AbortCleanup,
            ),
            (
                vec![Marker::AbortBoundary, Marker::CancellationCleanup],
                unhandled,
                Marker::CancellationCleanup,
            ),
            (
                vec![Marker::CancellationCleanup, Marker::ScopeBoundary],
                unhandled,
                Marker::FailureCleanup,
            ),
        ] {
            let mut p = process();
            let mut markers = below.clone();
            markers.push(ensure);
            let index = marked_frames(&mut p, &markers) + below.len();
            p.arm_cleanup(index, pending, Oop::NULL, 10);
            assert_eq!(p.frames[index + 1].marker, marker, "{below:?} {pending:?}");
        }
        let handler = Marker::Handler { active: true };
        for (below, marker) in [
            (vec![handler, Marker::AbortBoundary], Marker::AbortCleanup),
            (vec![Marker::AbortBoundary, handler], Marker::RuntimeCleanup),
            (
                vec![handler, Marker::AbortBoundary, Marker::AbortCleanup],
                Marker::AbortCleanup,
            ),
            (
                vec![Marker::AbortBoundary, Marker::AbortCleanup, handler],
                Marker::RuntimeCleanup,
            ),
            (
                vec![Marker::CancellationCleanup, handler],
                Marker::RuntimeCleanup,
            ),
            (vec![handler], Marker::RuntimeCleanup),
            // Out of a task scope: only in the place of a failure of its body (§10.8).
            (vec![handler, Marker::ScopeBoundary], Marker::RuntimeCleanup),
            // Inside a cleanup of that failure it ends nothing that this one has established.
            (
                vec![handler, Marker::ScopeBoundary, Marker::FailureCleanup],
                Marker::RuntimeCleanup,
            ),
            (
                vec![
                    handler,
                    Marker::ScopeBoundary,
                    Marker::FailureCleanup,
                    Marker::Handler { active: false },
                ],
                Marker::RuntimeCleanup,
            ),
            (
                vec![Marker::ScopeBoundary, Marker::FailureCleanup, handler],
                Marker::RuntimeCleanup,
            ),
            (
                vec![handler, Marker::FailureCleanup, Marker::ScopeBoundary],
                Marker::RuntimeCleanup,
            ),
        ] {
            let mut p = process();
            let mut markers = below.clone();
            markers.push(ensure);
            let first = marked_frames(&mut p, &markers);
            let target = first + below.iter().position(|m| *m == handler).unwrap();
            let pending = Pending::Retry {
                handler: p.frame_ref(target),
                block: Oop::NULL,
            };
            let index = first + below.len();
            p.arm_cleanup(index, pending, Oop::NULL, 10);
            assert_eq!(p.frames[index + 1].marker, marker, "{below:?}");
        }
        // The mark is handed on from one cleanup of the body to the next.
        let mut p = process();
        let body = [handler, Marker::ScopeBoundary, ensure, ensure, ensure];
        let first = marked_frames(&mut p, &body);
        let leaving = Pending::Retry {
            handler: p.frame_ref(first),
            block: Oop::NULL,
        };
        for (index, pending) in [(4, unhandled), (3, leaving), (2, leaving)] {
            p.arm_cleanup(first + index, pending, Oop::NULL, 10);
            assert_eq!(p.frames[first + index + 1].marker, Marker::FailureCleanup);
            assert_eq!(p.cancel.mask_depth, 1, "that of the last cleanup alone");
        }
    }

    #[test]
    fn a_cancellation_begins_once_and_lasts() {
        // Slice NF1 (§8.3, §8.4, §8.9): a request recorded while the transfer is under way is
        // accepted by no join; a failure in the outcome's place goes on as a marked transfer; a
        // process that starts anew has no transfer.
        let mut p = process();
        p.cancel.request();
        assert!(!p.is_cancelling());
        assert!(p.cancel.accept_in_join());
        p.begin_cancellation();
        assert!(p.is_cancelling() && p.cancel.is_under_way());
        p.cancel.request();
        assert!(!p.cancel.accept_in_join(), "asks for what takes place");
        p.stack.extend([int(0), int(42)]);
        method_frame(&mut p, 1, 1);
        p.continue_cancellation(int(9), Oop::NULL);
        assert_eq!(p.cancel.mask_depth, 1);
        assert_eq!(p.exit_cleanup_above(0), Some(1));
        assert!(!p.is_cancelling(), "as in a cleanup of it");
        assert!(p.frame_ended(0));
        p.cancel.forget_acceptance();
        assert!(!p.cancel.is_under_way());
    }

    #[test]
    fn a_completed_protected_block_masks_until_its_frame_leaves() {
        // Slice WS-EN (§8.3, §8.5; ADR-003's notes): the `ensure:` activation holds the mask for
        // the cleanup its own body runs, and every way off the stack releases it, once.
        let ensure = |p: &mut Process| {
            p.stack.extend([int(0), int(42)]);
            method_frame(p, 1, 1);
            let index = p.frames.len() - 1;
            p.frames[index].marker = Marker::Unwind { done: false };
            index
        };
        let mut p = process();
        p.stack.push(int(0));
        method_frame(&mut p, 0, 0);
        p.protected_block_returned(0);
        assert_eq!(
            (p.frames[0].marker, p.cancel.mask_depth),
            (Marker::None, 0),
            "a frame without the marker is left alone"
        );
        let outer = ensure(&mut p);
        let inner = ensure(&mut p);
        p.protected_block_returned(inner);
        p.cancel.request();
        assert_eq!(p.frames[inner].marker, Marker::MaskedCleanup);
        assert!(!p.accept_cancellation(), "masked while the body cleans up");
        p.protected_block_returned(inner);
        assert_eq!(p.cancel.mask_depth, 1, "raised once");
        assert_eq!(
            p.next_cleanup_above(0),
            Some(outer),
            "the unwinder runs the outer cleanup alone"
        );
        // The return: the inner frame leaves, the mask with it, and the outer block completes.
        p.return_value(int(1));
        assert_eq!(p.cancel.mask_depth, 0);
        p.protected_block_returned(outer);
        assert_eq!((p.cancel.mask_depth, p.next_cleanup_above(0)), (1, None));
        // A transfer that drops the frames above the base, a cleanup inside a cleanup among them.
        let nested = ensure(&mut p);
        p.protected_block_returned(nested);
        assert_eq!(p.cancel.mask_depth, 2);
        p.drop_frames_above(0);
        assert_eq!(p.cancel.mask_depth, 0);
        // The unwinder's own cleanup has one mask, its continuation frame's.
        let armed = ensure(&mut p);
        let pending = Pending::Terminate(Termination::Cancelled);
        p.arm_cleanup(armed, pending, Oop::NULL, 10);
        p.protected_block_returned(armed);
        assert_eq!(p.cancel.mask_depth, 1);
        p.drop_all_frames();
        assert_eq!(p.cancel.mask_depth, 0);
        assert!(p.accept_cancellation(), "deferred, not lost");
    }

    #[test]
    fn wait_edges_are_plain_data_consumed_once() {
        let mut p = process();
        assert_eq!((p.wait_edge, p.last_wait), (None, None));
        let reason = WaitReason::Future(ChildIdx::new(4, 1));
        // At park the scheduler records the edge; at wake it moves it to last_wait.
        p.wait_edge = Some(reason);
        assert_eq!(p.wait_edge.map(WaitReason::kind), Some("future"));
        p.last_wait = p.wait_edge.take();
        assert_eq!(p.take_last_wait(), Some(reason));
        assert_eq!(p.take_last_wait(), None, "consumed once");
        let reasons = [
            WaitReason::Future(ChildIdx::new(0, 0)),
            WaitReason::Claim(EndpointIdx::new(0, 0)),
            WaitReason::Lease(LeaseIdx::new(0, 0)),
            WaitReason::Scope(ScopeIdx::new(0, 0)),
            WaitReason::Mailbox(ActorId::new(0, 0)),
            WaitReason::Checkpoint(CheckpointId(0)),
            WaitReason::Service(ServiceId(0)),
            WaitReason::Sleep(Deadline(0)),
            WaitReason::Access(AccessWaitIdx::new(0, 0)),
            WaitReason::Turn(ScopeIdx::new(0, 0)),
            WaitReason::LowSpace,
            WaitReason::Change,
            WaitReason::Offer(OfferIdx::new(0, 0)),
            WaitReason::Precedence,
        ];
        let kinds: Vec<&str> = reasons.iter().map(|r| r.kind()).collect();
        assert_eq!(
            kinds,
            [
                "future",
                "claim",
                "lease",
                "scope",
                "mailbox",
                "checkpoint",
                "service",
                "sleep",
                "access",
                "turn",
                "lowSpace",
                "change",
                "offer",
                "precedence"
            ]
        );
        // §16.8.2: a transaction's pause outlasts only the waits of its family for itself.
        let own: Vec<&str> = reasons
            .iter()
            .filter(|r| r.is_for_own_family())
            .map(|r| r.kind())
            .collect();
        assert_eq!(own, ["scope", "turn"]);
        let by_last_wait: Vec<&str> = reasons
            .iter()
            .filter(|r| r.known_by_last_wait())
            .map(|r| r.kind())
            .collect();
        assert_eq!(by_last_wait, ["lease", "checkpoint", "service", "sleep"]);
        let mut waiters = WaitList::new();
        waiters.push(mt_core::Pid(p.pid));
        assert_eq!(waiters.drain().count(), 1);
        // No oop lives in a wait reason, so the roots are unchanged by parking.
        let mut visited = 0;
        p.trace(Visit::Read, &mut |_| visited += 1);
        assert_eq!(visited, 1, "the Process object only");
    }

    #[test]
    fn cancellation_bindings_locals_and_roots() {
        let mut p = process();
        let handle = p.cancel.handle();
        assert!(!p.accept_cancellation());
        handle.store(true, Ordering::Relaxed);
        p.cancel.mask_depth = 1;
        assert!(!p.accept_cancellation(), "masked");
        assert!(
            p.cancel.is_requested(),
            "masking defers delivery, not the request"
        );
        p.cancel.mask_depth = 0;
        assert!(p.accept_cancellation());
        assert!(!p.accept_cancellation());
        p.cancel.request();
        assert!(p.cancel.is_requested());
        p.bind(int(1), int(10));
        p.bind(int(1), int(11));
        p.bind(int(2), int(20));
        assert_eq!(
            (p.binding(int(1)), p.binding(int(3))),
            (Some(int(11)), None)
        );
        assert_eq!(p.snapshot_bindings().len(), 2);
        p.unbind(int(1));
        assert_eq!(p.binding(int(1)), None);
        p.set_local(int(5), int(50));
        p.set_local(int(5), int(51));
        assert_eq!((p.local(int(5)), p.local(int(6))), (Some(int(51)), None));
        p.stack.push(int(0));
        method_frame(&mut p, 0, 0);
        p.alloc_authorities.push(int(8));
        p.state = ProcessState::Terminated(Termination::Unhandled(int(9).into()));
        let mut visited = 0;
        p.trace(Visit::Read, &mut |_| visited += 1);
        // object + 1 stack slot + 7 frame fields + 1 authority + 1 binding pair (2) + 1 local
        // pair (2) + the terminating exception and its offer.
        assert_eq!(visited, 1 + 1 + 7 + 1 + 2 + 2 + 2);
        assert_eq!(Cancellation::default().mask_depth, 0);
        let word = Arc::new(AtomicBool::new(false));
        let mut shared = Cancellation::with_handle(Arc::clone(&word));
        word.store(true, Ordering::Relaxed);
        assert!(shared.accept(), "the ledger's word is the process's word");
        assert!(
            !word.load(Ordering::Relaxed),
            "and accepting consumes it there too"
        );
        assert_eq!(p.child, None);
        assert_eq!(p.invocation, None);
    }

    #[test]
    fn a_sticky_word_is_accepted_once_per_member_and_never_cleared() {
        // ADR-018 E.4: the members of a structured operation poll one word; delivery records the
        // acceptance per process and leaves the word set for the others.
        let word = Arc::new(AtomicBool::new(false));
        let mut first = Cancellation::sticky(Arc::clone(&word));
        let mut second = Cancellation::sticky(Arc::clone(&word));
        assert!(first.is_sticky() && !Cancellation::new().is_sticky());
        assert!(!first.accept(), "nothing requested");
        first.request();
        assert!(second.is_requested(), "a request reaches every member");
        second.mask_depth = 1;
        assert!(!second.accept(), "masked: deferred, not lost");
        assert!(first.accept());
        assert!(!first.accept() && !first.is_requested(), "accepted once");
        assert!(word.load(Ordering::Relaxed), "the shared word stays set");
        second.mask_depth = 0;
        assert!(second.accept(), "the other member still receives it");
        let mut late = Cancellation::sticky(word);
        assert!(late.accept(), "a member that polls later sees the request");
    }

    #[test]
    fn the_stacks_get_their_room_up_to_the_end_that_is_named() {
        let size = std::mem::size_of::<Frame>();
        let of = |levels: usize| {
            let mut p = process();
            // A small stack grows in its pushes and is given nothing ahead.
            let before = p.frames.capacity();
            assert_eq!(p.secure_stacks(1024, 0), 1024);
            assert_eq!(p.frames.capacity(), before);
            for _ in 0..levels {
                p.push_frame(Frame::new(FrameKind::Method, Oop::NULL, 0, 0, Oop::NULL));
            }
            assert!(p.has_large_stacks());
            assert_eq!(p.stack_bytes(), p.frames.len() * size + p.stack.len() * 8);
            p
        };
        let deep = || of(20_000);
        // Doubled where the end is far, and four times what is in use where that is a mapping; the rest up to
        // the end where it is near, and the quantum's room in any case.
        let mut far = deep();
        let (frames, room) = (far.frames.len(), far.frames.capacity());
        let quantum = room - far.frames.len();
        assert_eq!(
            far.secure_stacks(quantum as u32, 100 << 20) as usize,
            quantum
        );
        let mapped = mt_core::Stack::<Frame>::maps(2 * frames);
        let times = if mapped { 4 } else { 2 };
        assert_eq!(far.frames.capacity(), times * frames);
        // Twice again where the system refuses that much.
        #[cfg(debug_assertions)]
        if mapped {
            let mut scarce = deep();
            let zone = mt_core::no_alloc::BoundedZone::refusing(3 * frames * size);
            assert_eq!(
                scarce.secure_stacks(quantum as u32, 100 << 20) as usize,
                quantum
            );
            drop(zone);
            assert_eq!(scarce.frames.capacity(), 2 * frames);
        }
        let mut near = deep();
        let end = near.stack_bytes() + (quantum + 1_000) * size;
        assert_eq!(near.secure_stacks(quantum as u32, end) as usize, quantum);
        assert_eq!(near.frames.capacity(), room + 1_000);
        let mut over = deep();
        let quantum = 2 * over.frames.capacity();
        assert_eq!(over.secure_stacks(quantum as u32, 0) as usize, quantum);
        assert_eq!(over.frames.capacity(), frames + quantum + 256);
        assert!(
            !over.stack.is_large(),
            "the values' stack is small and stays so"
        );
        // Where the system refuses even that, the steps are those that have room, or none.
        let mut refused = deep();
        let free = refused.frames.capacity() - frames;
        if std::mem::size_of::<Frame>() > 128 && usize::BITS == 64 {
            refused.frames.truncate(frames - 1_000);
            let free = free + 1_000;
            let got = refused.secure_within(usize::MAX / 256, usize::MAX);
            assert_eq!(got, free - 256);
            assert_eq!(refused.frames.capacity(), frames - 1_000 + free);
        }
        // A process kept for another life keeps its storage, but after a signal for the bound: then it goes
        // back whenever less than a quarter of it is in use, until the stacks are small.
        let held = far.frames.capacity();
        far.empty();
        assert_eq!(far.frames.capacity(), held);
        let mut signalled = deep();
        signalled.gives_storage_back = true;
        let held = signalled.frames.capacity();
        signalled.frames.truncate(held / 3);
        signalled.trim_stacks();
        assert_eq!(signalled.frames.capacity(), held, "a third is in use");
        signalled.frames.truncate(held / 5);
        signalled.trim_stacks();
        assert_eq!(signalled.frames.capacity(), 2 * (held / 5));
        assert!(signalled.gives_storage_back);
        // A quantum that needs more room meanwhile gets that much, and does not lose it at its end.
        let needed = signalled.frames.len() + 8192 + 256;
        for _ in 0..3 {
            assert_eq!(signalled.secure_stacks(8192, 1 << 30), 8192);
            let given = signalled.frames.capacity();
            signalled.trim_stacks();
            assert_eq!((signalled.frames.capacity(), given), (needed, needed));
        }
        signalled.frames.truncate(100);
        signalled.trim_stacks();
        assert!(!signalled.gives_storage_back && !signalled.has_large_stacks());
        let mut signalled = deep();
        signalled.gives_storage_back = true;
        signalled.empty();
        assert!(!signalled.has_large_stacks());
    }

    #[test]
    fn a_reserved_exhaustion_is_a_root_while_held() {
        // ADR-018 C.6 (WS-A8): the ResourceExhausted a lease holder keeps reserved is traced
        // with the process while it is held, and nothing is visited for it otherwise.
        let mut p = process();
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        let without = seen.len();
        p.reserved_exhaustion = Oop::small_integer(42).unwrap();
        seen.clear();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        assert_eq!(seen.len(), without + 1);
        assert!(seen.contains(&Oop::small_integer(42).unwrap()));
    }

    #[test]
    fn the_delivery_of_a_crossing_holds_the_reservation() {
        // §27.6.4; ADR-019 L.7: a root while the frame has it. It goes back when the frame goes, unless
        // the process has another by then, and a layer's delivery has none.
        let mut p = process();
        for (held, before, after) in [
            (int(32), Oop::NULL, int(32)),
            (int(32), int(33), int(33)),
            (Oop::NULL, int(33), int(33)),
            (Oop::NULL, Oop::NULL, Oop::NULL),
        ] {
            let crossed = NativeKind::Crossed {
                exception: int(7),
                lost: false,
                reserved: held,
            };
            let forwarded = NativeKind::Forwarded {
                exception: int(7),
                handler: FrameRef::default(),
                pass: true,
                lost: false,
                reserved: held,
            };
            for delivery in [crossed, forwarded] {
                p.reserved_failure = before;
                p.push_native_fresh(delivery, Marker::None, Oop::NULL);
                let mut seen = Vec::new();
                p.trace(Visit::Read, &mut |o| seen.push(*o));
                assert_eq!(seen.contains(&int(32)), !held.is_null());
                p.drop_all_frames();
                assert_eq!(p.reserved_failure, after);
            }
        }
    }

    #[test]
    fn an_attempt_record_and_a_reserved_failure_are_roots_while_held() {
        // ADR-019 M (slice M5.0): the record is traced with its process, and so is the reserved
        // TransactionFailure; a re-armed or emptied process holds neither.
        let mut p = process();
        let mut before = 0;
        p.trace(Visit::Read, &mut |_| before += 1);
        let checkpoint = attempt::EntryCheckpoint {
            reserved_exhaustion: int(30),
            ..Default::default()
        };
        let mut record = Attempt::new(
            AttemptId(1),
            FrameRef {
                index: 0,
                generation: 1,
            },
            1,
            0,
            0,
            checkpoint,
        );
        record.after_commit.push(int(31));
        // ADR-019 B.12 as amended for ADR-T01 B.4 and C.8: the keys of the kept values too.
        let kept = |key| Kept {
            key,
            value: KeptValue::Integer(7),
        };
        record.kept = Some(kept(int(33)));
        p.kept = Some(Box::new(kept(int(34))));
        p.attempt = Some(Box::new(record));
        p.txn = Some(AttemptId(1));
        p.reserved_failure = int(32);
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        assert_eq!(seen.len(), before + 5);
        assert!((30..=34).all(|n| seen.contains(&int(n))));
        p.empty();
        assert!(p.attempt.is_none() && p.reserved_failure.is_null() && p.kept.is_none());
        p.attempt = Some(Box::new(Attempt::new(
            AttemptId(2),
            FrameRef {
                index: 0,
                generation: 1,
            },
            1,
            0,
            0,
            attempt::EntryCheckpoint::default(),
        )));
        p.rearm(
            5,
            Oop::NULL,
            AuthorityContext::new(5, RegionId(1), SubdivisionId(3)),
        );
        assert_eq!((p.txn, p.attempt.is_none()), (None, true));
    }

    #[test]
    fn the_step_limit_is_the_innermost_live_meters_and_dead_meters_are_dropped() {
        // ADR-019 B.12 as amended for ADR-T01 H3 (TESSERA): a meter applies while its frame is
        // live; the innermost live one answers, the dead ones above it are dropped where the
        // limit is read, and a frame pushed into a dead meter's slot carries a fresh generation,
        // which the meter never matches (ADR-036 B.10's counter, never reset).
        let mut p = process();
        assert_eq!(p.step_limit(), None, "no record");
        p.stack.push(int(0));
        let boundary = method_frame(&mut p, 0, 0);
        p.attempt = Some(Box::new(Attempt::new(
            AttemptId(1),
            boundary,
            1,
            0,
            0,
            attempt::EntryCheckpoint::default(),
        )));
        p.txn = Some(AttemptId(1));
        assert_eq!(p.step_limit(), None, "no meter");
        p.stack.push(int(1));
        let outer = method_frame(&mut p, 0, 0);
        p.stack.push(int(2));
        let inner = method_frame(&mut p, 0, 0);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(outer, 900, Oop::NULL));
        record.push_meter(StepMeter::new(inner, 300, Oop::NULL));
        assert_eq!(p.step_limit(), Some(300));
        p.return_value(int(3));
        assert_eq!(p.step_limit(), Some(900), "the inner frame returned");
        assert_eq!(p.attempt.as_ref().unwrap().meters.len(), 1, "dropped");
        // A frame in the outer one's slot after it returned is not the outer one.
        p.return_value(int(4));
        p.stack.push(int(5));
        let again = method_frame(&mut p, 0, 0);
        assert_eq!(again.index, outer.index);
        assert_ne!(again.generation, outer.generation);
        assert_eq!(p.step_limit(), None);
        assert!(p.attempt.as_ref().unwrap().meters.is_empty());
    }

    /// A process inside an attempt with `n` nested method frames above its boundary, as a
    /// metered region's activations would be; answers their references, outermost first.
    fn metered_process(n: usize) -> (Process, Vec<FrameRef>) {
        let mut p = process();
        p.stack.push(int(0));
        let boundary = method_frame(&mut p, 0, 0);
        p.attempt = Some(Box::new(Attempt::new(
            AttemptId(1),
            boundary,
            1,
            0,
            0,
            attempt::EntryCheckpoint::default(),
        )));
        p.txn = Some(AttemptId(1));
        let frames = (0..n)
            .map(|i| {
                p.stack.push(int(i as i64 + 1));
                method_frame(&mut p, 0, 0)
            })
            .collect();
        (p, frames)
    }

    #[test]
    fn a_pause_freezes_the_meters_carrying_its_key_and_moves_them_at_its_end() {
        // ADR-019 B.12 as amended again for ADR-T01 H3 (T47, TESSERA): a pause of key K stops the
        // live meters carrying K — the least limit in force is then the least of the others, or
        // none — and its end moves each by the steps the pause took, so it counts again from where
        // it stood; a keyless meter and one of another key count throughout.
        let key = Oop::from_address(0x4_0000);
        let other = Oop::from_address(0x4_0040);
        let (mut p, f) = metered_process(4);
        p.steps = 100;
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 5_000, other));
        record.push_meter(StepMeter::new(f[1], 400, key));
        assert_eq!(p.step_limit(), Some(400));
        p.steps = 150;
        assert!(!p.attempt.as_deref_mut().unwrap().pause_meters(
            Oop::from_address(0x4_0080),
            f[2],
            150
        ));
        assert!(
            p.attempt.as_ref().unwrap().pauses.is_empty(),
            "no meter carries it"
        );
        assert!(
            p.attempt
                .as_deref_mut()
                .unwrap()
                .pause_meters(key, f[2], 150)
        );
        assert_eq!(p.step_limit(), Some(5_000), "the other key's meter counts");
        p.steps = 4_000;
        assert!(p.resume_pause(f[2].generation));
        let record = p.attempt.as_ref().unwrap();
        assert_eq!(
            record.meters[1].limit,
            400 + 3_850,
            "moved by the pause's steps"
        );
        assert_eq!(p.step_limit(), Some(4_250));
        assert!(!p.resume_pause(f[2].generation), "ended once");
        // Every live meter paused: no limit in force, the meters still live for the refusal.
        let (mut p, f) = metered_process(3);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 300, key));
        assert!(record.pause_meters(key, f[1], 0));
        assert_eq!(p.step_limit(), None);
        assert!(p.has_live_meter());
    }

    #[test]
    fn nested_pauses_and_a_meter_opened_inside_one() {
        // B.12 as amended again (T47): a meter paused by two pauses counts again when the outer
        // one ends, moved once by the outer one's whole span; a meter of the same key opened
        // inside a pause is not paused by it; ending an outer pause ends the inner ones too.
        let key = Oop::from_address(0x4_0000);
        let (mut p, f) = metered_process(5);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 1_000, key));
        assert!(record.pause_meters(key, f[1], 10));
        record.push_meter(StepMeter::new(f[2], 60, key));
        assert!(record.pause_meters(key, f[3], 20));
        assert_eq!(
            (record.meters[0].paused, record.meters[1].paused),
            (2, 1),
            "the inner pause pauses both, the outer only the first"
        );
        p.steps = 50;
        assert!(p.resume_pause(f[3].generation));
        let record = p.attempt.as_ref().unwrap();
        assert_eq!(
            (record.meters[0].limit, record.meters[1].limit),
            (1_000, 90)
        );
        assert_eq!(p.step_limit(), Some(90));
        p.steps = 70;
        // The inner meter's frame is gone; the outer pause ends at 70.
        p.return_value(int(0));
        p.return_value(int(0));
        p.return_value(int(0));
        assert!(p.end_pauses_above(f[0].index as usize, || 0));
        assert_eq!(p.step_limit(), Some(1_060), "moved by 70 - 10");
        // An outer pause's end ends an inner one still in force.
        let (mut p, f) = metered_process(3);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 100, key));
        assert!(record.pause_meters(key, f[1], 0));
        assert!(record.pause_meters(key, f[2], 5));
        p.steps = 30;
        assert!(p.resume_pause(f[1].generation));
        let record = p.attempt.as_ref().unwrap();
        assert!(record.pauses.is_empty());
        assert_eq!((record.meters[0].paused, record.meters[0].limit), (0, 130));
    }

    #[test]
    fn a_charge_lowers_the_meters_carrying_its_key_and_reports_the_limit_reached() {
        // B.12 as amended again (T47): a charge lowers every live meter carrying its key, paused
        // or not, saturating; it reports the limit reached when a meter's limit falls to its
        // count — the steps taken, or `paused_at` for a paused meter —; a keyless meter and a
        // meter of another key are untouched.
        let key = Oop::from_address(0x4_0000);
        let other = Oop::from_address(0x4_0040);
        let (mut p, f) = metered_process(4);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 10_000, Oop::NULL));
        record.push_meter(StepMeter::new(f[1], 500, key));
        record.push_meter(StepMeter::new(f[2], 450, other));
        assert!(!record.charge_meters(key, 100, 200));
        assert_eq!(record.meters[1].limit, 400);
        assert_eq!(
            p.step_limit(),
            Some(400),
            "the charged meter is the least now"
        );
        let record = p.attempt.as_deref_mut().unwrap();
        assert!(!record.charge_meters(key, 0, 200));
        assert!(
            record.charge_meters(key, 200, 200),
            "400 - 200 reaches 200 steps"
        );
        assert_eq!(record.meters[0].limit, 10_000);
        assert_eq!(record.meters[2].limit, 450);
        assert!(record.charge_meters(key, u64::MAX, 0), "saturating at zero");
        assert_eq!(record.meters[1].limit, 0);
        // Inside a pause: the frozen count is `paused_at`.
        let (mut p, f) = metered_process(2);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 300, key));
        assert!(record.pause_meters(key, f[1], 100));
        assert!(
            !record.charge_meters(key, 150, 9_000),
            "300 - 150 is above 100"
        );
        assert!(record.charge_meters(key, 50, 9_000), "100 reaches 100");
        assert!(!record.charge_meters(Oop::NULL, 50, 0), "no key, no meter");
        p.steps = 9_000;
        assert!(p.resume_pause(f[1].generation));
        assert_eq!(p.attempt.as_ref().unwrap().meters[0].limit, 9_000);
    }

    #[test]
    fn a_meter_of_words_has_a_clock_of_its_own_and_stands_until_it_is_ended() {
        let key = Oop::from_address(0x4_0000);
        let (mut p, f) = metered_process(3);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 500, key));
        record.push_meter(StepMeter::of_words(f[1], 1_000, key, 0));
        assert_eq!((p.step_limit(), p.has_live_meter()), (Some(500), true));
        let record = p.attempt.as_deref_mut().unwrap();
        assert_eq!(record.words_floor(), 1_000);
        // A charge of steps and the passing of steps leave it alone.
        record.charge_meters(key, 100, 0);
        record.count_words(300);
        assert_eq!((record.words_floor(), record.meters[0].limit), (1_000, 400));
        // In a pause neither counts; a meter of another key does, and moves the clock.
        assert!(record.pause_meters(key, f[2], 40));
        assert_eq!(record.words_floor(), StepMeter::NONE);
        record.push_meter(StepMeter::of_words(f[2], record.words + 50, Oop::NULL, 0));
        assert_eq!(record.words_floor(), 350);
        record.count_words(20);
        p.steps = 60;
        p.return_value(int(0));
        assert!(!p.end_word_meters(), "320 of 350");
        assert!(p.resume_pause(f[2].generation) || p.attempt.as_ref().unwrap().pauses.is_empty());
        p.prune_step_records();
        let record = p.attempt.as_deref_mut().unwrap();
        assert_eq!((record.words, record.words_floor()), (320, 1_020));
        // Its block has returned: it stands, for the steps that are still to come, until it is ended.
        record.count_words(701);
        p.return_value(int(0));
        p.prune_step_records();
        assert_eq!(p.step_limit(), Some(420));
        assert_eq!(p.attempt.as_ref().unwrap().words_floor(), 1_020);
        assert!(p.end_word_meters(), "1,021 of 1,020");
        p.attempt.as_deref_mut().unwrap().words = 1_020;
        assert!(!p.end_word_meters());
        assert_eq!(p.attempt.as_ref().unwrap().words_floor(), StepMeter::NONE);
        // What the heap refused ends an attempt with a limit, and no other.
        let record = p.attempt.as_deref_mut().unwrap();
        record.refused_words();
        assert_eq!(record.words, 1_020);
        record.push_meter(StepMeter::of_words(f[0], u64::MAX, key, 0));
        record.refused_words();
        assert!(record.words > record.words_floor());
    }

    #[test]
    fn the_stacks_are_charged_once_for_each_height() {
        let key = Oop::from_address(0x4_0000);
        let (mut p, f) = metered_process(3);
        let record = p.attempt.as_deref_mut().unwrap();
        // The outer one began at 1,000 bytes, and the stacks had reached 9,000 when the inner one began at 2,000, each of
        // these above what is free.
        const FREE: usize = attempt::STACKS_FREE;
        record.push_meter(StepMeter::new(f[0], 700, key));
        record.push_meter(StepMeter::of_words(f[0], 10_000, key, 1_000));
        let words = |p: &Process| {
            let meters = &p.attempt.as_ref().unwrap().meters;
            meters.iter().map(|m| m.words).collect::<Vec<_>>()
        };
        record.charge_stacks(FREE + 1_000);
        record.charge_stacks(FREE + 9_000);
        record.push_meter(StepMeter::of_words(f[1], 5_000, Oop::NULL, 2_000));
        record.charge_stacks(FREE + 2_000);
        assert_eq!(words(&p), [StepMeter::NONE, 9_000, 5_000]);
        // The same height again costs the outer one nothing, the inner one what it has not seen; the next both.
        let record = p.attempt.as_deref_mut().unwrap();
        record.charge_stacks(FREE + 9_000);
        record.charge_stacks(FREE + 3_000);
        assert_eq!(record.words_floor(), 4_125);
        record.charge_stacks(FREE + 9_800);
        assert_eq!(words(&p), [StepMeter::NONE, 8_900, 4_025]);
        // A paused one sees nothing, and pays for what still stands when it counts again.
        let record = p.attempt.as_deref_mut().unwrap();
        assert!(record.pause_meters(key, f[2], 0));
        record.charge_stacks(FREE + 17_800);
        assert!(record.resume_pauses(0, 0));
        assert_eq!(words(&p), [StepMeter::NONE, 8_900, 3_025]);
        let record = p.attempt.as_deref_mut().unwrap();
        record.charge_stacks(FREE + 10_600);
        assert_eq!(words(&p), [StepMeter::NONE, 8_800, 3_025]);
        // All that is left is within the limit, and a word more is not, whatever the attempt has allocated.
        let record = p.attempt.as_deref_mut().unwrap();
        record.charge_stacks(FREE + 17_800 + 8 * 3_025);
        assert_eq!((record.words_floor(), record.words), (0, 0));
        record.charge_stacks(FREE + 17_801 + 8 * 3_025);
        assert!(record.words > record.words_floor());
    }

    #[test]
    fn dead_pauses_end_and_dead_keys_are_not_traced() {
        // B.3 and B.12 as amended again (T47): a pause whose activation is gone without its end
        // ends where the records are pruned, and the tracing prunes first, so a dead meter's key
        // is never visited; the live meters' and pauses' keys are.
        let key = Oop::from_address(0x4_0000);
        let inner_key = Oop::from_address(0x4_0040);
        let (mut p, f) = metered_process(3);
        let record = p.attempt.as_deref_mut().unwrap();
        record.push_meter(StepMeter::new(f[0], 100, key));
        assert!(record.pause_meters(key, f[1], 10));
        record.push_meter(StepMeter::new(f[2], 50, inner_key));
        p.steps = 40;
        p.return_value(int(0));
        p.return_value(int(0));
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o: &mut Oop| seen.push(*o));
        assert!(seen.contains(&key));
        assert!(!seen.contains(&inner_key), "the dead meter's key");
        let record = p.attempt.as_ref().unwrap();
        assert!(record.pauses.is_empty());
        assert_eq!((record.meters.len(), record.meters[0].limit), (1, 130));
    }

    #[test]
    fn the_transaction_frames_trace_what_they_hold() {
        // ADR-019 A.4: an exiting boundary holds its pending transfer, a committed one running
        // its `afterCommit:` blocks the transfer it completes afterwards (WS-T1.3; the blocks
        // wait on its operand stack), a retrying one its storage — beside the age and the
        // retries it carries across the attempts (WS-T1.2), no oops —; a queued access holds
        // ids only. Neither variant grows a frame.
        let mut exit = NativeKind::AtomicBoundary {
            phase: AtomicPhase::Exit {
                transfer: ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(
                    int(40).into(),
                ))),
            },
        };
        let mut committed = NativeKind::AtomicBoundary {
            phase: AtomicPhase::Committed {
                transfer: ExitTransfer::Pending(Pending::Return {
                    home: FrameRef {
                        index: 1,
                        generation: 2,
                    },
                    value: int(39),
                }),
                deferred: 2,
            },
        };
        let mut normal = NativeKind::AtomicBoundary {
            phase: AtomicPhase::Committed {
                transfer: ExitTransfer::Normal,
                deferred: 1,
            },
        };
        normal.trace(&mut |_| panic!("the block's value lies on the operand stack"));
        let mut retry = NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry {
                wait: RetryWait::Grants {
                    storage: int(41),
                    slot: 4,
                    op: Access::Read,
                },
                age: mt_core::AttemptId(7),
                retries: 3,
                discards: 3,
                yields: Some(8),
            },
        };
        let mut wait = NativeKind::AccessWait {
            queue: AccessWaitIdx::new(1, 2),
            ticket: 3,
        };
        let mut seen = Vec::new();
        for kind in [&mut exit, &mut committed, &mut retry, &mut wait] {
            kind.trace(&mut |o| seen.push(*o));
        }
        assert_eq!(seen, [int(40), Oop::NULL, int(39), int(41)]);
        let mut body = NativeKind::AtomicBoundary {
            phase: AtomicPhase::Body,
        };
        body.trace(&mut |_| panic!("a running body's frame holds no oop of its own"));
        assert_eq!(
            std::mem::size_of::<NativeKind>(),
            48,
            "the new kinds fit the largest existing one (ScopeExit)"
        );
        // The boundary marker drops without a hook, like a scope's body.
        let mut p = process();
        p.push_native_fresh(body, Marker::AbortBoundary, int(1));
        p.push_native_fresh(wait, Marker::RuntimeCleanup, int(2));
        p.drop_all_frames();
        assert_eq!(p.cancel.mask_depth, 0);
    }

    /// An [`AccessExit`] that records the tickets, the retry waits, the lease waits, the pending
    /// registrations and the count waits that left (its capacity reserved, so that recording
    /// allocates nothing inside a zone).
    #[derive(Debug)]
    struct Recorded(
        std::sync::Mutex<Vec<(AccessWaitIdx, u64)>>,
        std::sync::Mutex<Vec<(Oop, Pid)>>,
        std::sync::Mutex<Vec<(LeaseIdx, Pid)>>,
        std::sync::Mutex<Vec<Pid>>,
        std::sync::Mutex<Vec<(PendingKey, Pid)>>,
    );

    impl Default for Recorded {
        fn default() -> Recorded {
            let recorded = Recorded(
                std::sync::Mutex::new(Vec::with_capacity(8)),
                std::sync::Mutex::new(Vec::with_capacity(8)),
                std::sync::Mutex::new(Vec::with_capacity(8)),
                std::sync::Mutex::new(Vec::with_capacity(8)),
                std::sync::Mutex::new(Vec::with_capacity(8)),
            );
            // A pthread mutex is boxed at its first lock: lock it once outside every zone.
            drop(recorded.0.lock());
            drop(recorded.1.lock());
            drop(recorded.2.lock());
            drop(recorded.3.lock());
            drop(recorded.4.lock());
            recorded
        }
    }

    impl AccessExit for Recorded {
        fn leave(&self, queue: AccessWaitIdx, ticket: u64) {
            self.0.lock().unwrap().push((queue, ticket));
        }

        fn leave_retry(&self, storage: Oop, pid: Pid) {
            self.1.lock().unwrap().push((storage, pid));
        }

        fn leave_lease(&self, lease: LeaseIdx, pid: Pid) {
            self.2.lock().unwrap().push((lease, pid));
        }

        fn leave_pending(&self, pid: Pid) {
            self.3.lock().unwrap().push(pid);
        }

        fn leave_count(&self, key: PendingKey, pid: Pid) {
            self.4.lock().unwrap().push((key, pid));
        }
    }

    #[test]
    fn a_wait_for_a_transaction_local_grant_leaves_its_registration_on_every_exit() {
        // ADR-019 F.3, A.4 (WS-A9.3): a `ReExecute` frame — a bytecode parked on another
        // attempt's transaction-local grant — and a boundary frame waiting at its retry point for
        // a grant's return (`RetryWait::Lease`) or for a storage's pending external state to clear
        // (`RetryWait::Pending`) leave their registration whenever they leave the stack — popped
        // (the wake, or the cancellation delivered at the frame's safepoint), dropped by an unwind,
        // or left on the stack at the fatal end —, once each and allocation-free. The frame
        // record keeps its size.
        assert_eq!(std::mem::size_of::<NativeKind>(), 48);
        let lease = |n| LeaseIdx::new(n, 1);
        let retrying = |wait| NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry {
                wait,
                age: AttemptId(3),
                retries: 1,
                discards: 1,
                yields: Some(0),
            },
        };
        let recorded = Arc::new(Recorded::default());
        let mut p = process();
        p.access_exit = Some(recorded.clone());
        p.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Lease(lease(1)),
            },
            Marker::RuntimeCleanup,
            int(1),
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.pop_frame();
        }
        p.push_native_fresh(
            retrying(RetryWait::Lease { lease: lease(2) }),
            Marker::None,
            int(1),
        );
        p.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Lease(lease(3)),
            },
            Marker::RuntimeCleanup,
            int(1),
        );
        p.drop_frames_above(0);
        p.push_native_fresh(
            retrying(RetryWait::Pending {
                key: PendingKey::Storage(int(9)),
                footprint: mt_authority::FootprintId(4),
            }),
            Marker::None,
            int(1),
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.leave_access_waits();
        }
        p.drop_all_frames();
        assert_eq!(
            *recorded.2.lock().unwrap(),
            [(lease(1), Pid(1)), (lease(3), Pid(1)), (lease(2), Pid(1))],
            "each lease wait once: popped, unwound, and the one the fatal end left"
        );
        assert_eq!(
            *recorded.4.lock().unwrap(),
            [(PendingKey::Storage(int(9)), Pid(1))],
            "the count wait (ADR-020 I.5), at the fatal end"
        );
        assert!(recorded.1.lock().unwrap().is_empty(), "no grants wait");
        assert!(recorded.0.lock().unwrap().is_empty(), "no ticket");
    }

    #[test]
    fn a_pending_registration_goes_when_the_transaction_or_the_process_ends() {
        // ADR-020 I.5 (WS-A10.1): a transaction's registration in a pending count is released when
        // the transaction ends — its boundary frame leaves the stack, whatever its phase, popped or
        // dropped by an unwind — and a process's at its fatal end; a count wait at the retry point
        // leaves with its frame. Each once, allocation-free; a frame of another kind releases
        // nothing.
        let key = PendingKey::Footprint(mt_authority::FootprintId(4));
        let recorded = Arc::new(Recorded::default());
        let mut p = process();
        p.access_exit = Some(recorded.clone());
        p.pending = Some(key);
        p.push_native_fresh(NativeKind::FaultScope, Marker::RuntimeCleanup, int(1));
        p.pop_frame();
        assert_eq!(p.pending, Some(key), "another frame releases nothing");
        p.push_native_fresh(
            NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry {
                    wait: RetryWait::Pending {
                        key,
                        footprint: mt_authority::FootprintId(4),
                    },
                    age: AttemptId(3),
                    retries: 1,
                    discards: 1,
                    yields: Some(0),
                },
            },
            Marker::None,
            int(1),
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.pop_frame();
        }
        assert_eq!(p.pending, None, "the transaction ended");
        assert_eq!(*recorded.3.lock().unwrap(), [Pid(1)]);
        assert_eq!(*recorded.4.lock().unwrap(), [(key, Pid(1))]);
        p.pending = Some(key);
        p.push_native_fresh(
            NativeKind::AtomicBoundary {
                phase: AtomicPhase::Body,
            },
            Marker::AbortBoundary,
            int(1),
        );
        p.drop_all_frames();
        assert_eq!(*recorded.3.lock().unwrap(), [Pid(1), Pid(1)], "unwound");
        p.pending = Some(key);
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.leave_access_waits();
        }
        assert_eq!(p.pending, None);
        assert_eq!(
            *recorded.3.lock().unwrap(),
            [Pid(1), Pid(1), Pid(1)],
            "the fatal end"
        );
    }

    #[test]
    fn a_boundary_waiting_for_grants_leaves_its_registration_on_every_exit() {
        // ADR-019 I.3 (WS-A9.2b): a transaction's boundary frame waiting at its retry point for
        // the grants over a storage leaves its registration whenever it leaves the stack — popped
        // (the cancellation the retry point delivers), dropped by an unwind, or left on the stack
        // at the fatal end (leave_access_waits) —, once each and allocation-free; a boundary in
        // any other phase, or retrying without a grant wait, tells nothing.
        let retrying = |wait| NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry {
                wait,
                age: AttemptId(3),
                retries: 1,
                discards: 1,
                yields: Some(0),
            },
        };
        let grants = |n| RetryWait::Grants {
            storage: int(n),
            slot: 4,
            op: Access::Write,
        };
        let recorded = Arc::new(Recorded::default());
        let mut p = process();
        p.access_exit = Some(recorded.clone());
        p.push_native_fresh(retrying(grants(7)), Marker::None, int(1));
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.pop_frame();
        }
        p.push_native_fresh(retrying(RetryWait::None), Marker::None, int(1));
        p.push_native_fresh(
            NativeKind::AtomicBoundary {
                phase: AtomicPhase::Body,
            },
            Marker::AbortBoundary,
            int(1),
        );
        p.push_native_fresh(retrying(grants(8)), Marker::None, int(1));
        p.drop_frames_above(0);
        p.push_native_fresh(retrying(grants(9)), Marker::None, int(1));
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.leave_access_waits();
        }
        p.drop_all_frames();
        assert_eq!(
            *recorded.1.lock().unwrap(),
            [(int(7), Pid(1)), (int(8), Pid(1)), (int(9), Pid(1))],
            "each waiting boundary once, the one the fatal end left dropped silently afterwards"
        );
        assert!(recorded.0.lock().unwrap().is_empty(), "no ticket");
    }

    #[test]
    fn a_queued_access_frame_passes_its_turn_on_every_exit() {
        // ADR-019 I.2's baton at the frame: popping it (the access performed or refused), an
        // unwind dropping it (a cancellation delivered above it) and the fatal end's settlement
        // (leave_access_waits) each tell the session's queues once; without a hook installed the
        // frame drops silently. Allocation-free (§27.6.8).
        let queue = AccessWaitIdx::new(1, 2);
        let wait = |ticket| NativeKind::AccessWait { queue, ticket };
        let recorded = Arc::new(Recorded::default());
        let mut p = process();
        p.push_native_fresh(wait(1), Marker::RuntimeCleanup, int(1));
        p.pop_frame();
        p.access_exit = Some(recorded.clone());
        p.push_native_fresh(wait(2), Marker::RuntimeCleanup, int(1));
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.pop_frame();
        }
        p.push_native_fresh(NativeKind::FaultScope, Marker::RuntimeCleanup, int(1));
        p.push_native_fresh(wait(3), Marker::RuntimeCleanup, int(1));
        p.push_native_fresh(
            NativeKind::AfterFault(FaultCompletion::Discard),
            Marker::None,
            int(1),
        );
        p.drop_frames_above(0);
        p.push_native_fresh(wait(4), Marker::RuntimeCleanup, int(1));
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.leave_access_waits();
        }
        assert!(p.access_exit.is_none());
        p.drop_all_frames();
        assert_eq!(
            *recorded.0.lock().unwrap(),
            [(queue, 2), (queue, 3), (queue, 4)],
            "each exit once, the frame left by the fatal end dropped silently afterwards"
        );
        p.access_exit = Some(recorded);
        p.rearm(
            6,
            Oop::NULL,
            AuthorityContext::new(6, RegionId(1), SubdivisionId(3)),
        );
        assert!(
            p.access_exit.is_none(),
            "a re-armed process installs its own"
        );
    }

    #[test]
    fn a_join_accepts_under_its_own_mask_and_its_frames_release_it() {
        // ADR-018 E.5: the join raises the mask so no safepoint unwinds the owner out of its
        // wait, and accepts the request itself; the frames' drop hooks release the mask.
        let mut p = process();
        p.cancel.mask_depth = 1;
        p.cancel.request();
        assert!(!p.cancel.accept(), "masked: a safepoint does not deliver");
        assert!(
            p.cancel.accept_in_join(),
            "the join accepts under its own mask"
        );
        assert!(!p.cancel.is_requested() && !p.cancel.accept_in_join());
        let word = Arc::new(AtomicBool::new(true));
        let mut member = Cancellation::sticky(Arc::clone(&word));
        member.mask_depth = 1;
        assert!(member.accept_in_join());
        assert!(word.load(Ordering::Relaxed), "a sticky word stays set");
        p.stack.push(int(0));
        let scope = ScopeIdx::new(1, 0);
        p.push_native_fresh(
            NativeKind::StructuredJoin {
                scope,
                accepts: true,
                delivery: JoinDelivery::None,
            },
            Marker::RuntimeCleanup,
            int(1),
        );
        p.cancel.mask_depth += 1;
        p.push_native_fresh(
            NativeKind::ScopeExit {
                scope,
                phase: ScopePhase::Exit {
                    transfer: ExitTransfer::Pending(Pending::Return {
                        home: FrameRef {
                            index: 0,
                            generation: 0,
                        },
                        value: int(7),
                    }),
                    accepts: false,
                },
            },
            Marker::RuntimeCleanup,
            int(2),
        );
        assert_eq!(p.cancel.mask_depth, 2);
        let mut visited = Vec::new();
        p.frames[1].trace(&mut |oop| visited.push(*oop));
        assert!(visited.contains(&int(7)), "the pending transfer is a root");
        p.drop_all_frames();
        assert_eq!(p.cancel.mask_depth, 0, "both frames released their mask");
        p.push_native_fresh(
            NativeKind::ScopeExit {
                scope,
                phase: ScopePhase::Body,
            },
            Marker::ScopeBoundary,
            int(3),
        );
        p.drop_all_frames();
        assert_eq!(p.cancel.mask_depth, 0, "a body's exit frame holds no mask");
        assert!(!p.tag_credit);
    }

    #[test]
    fn a_join_below_the_handler_of_an_offer_holds_no_mask() {
        // ADR-041 J.2: the handler runs under the mask that the wait was entered with, so the
        // join's frame has given its own up and must not release it again as it leaves.
        for (delivery, held) in [
            (JoinDelivery::None, 1),
            (JoinDelivery::Join, 0),
            (JoinDelivery::Operation, 0),
        ] {
            let mut p = process();
            p.cancel.mask_depth = 1 + held;
            p.push_native_fresh(
                NativeKind::StructuredJoin {
                    scope: ScopeIdx::new(1, 0),
                    accepts: false,
                    delivery,
                },
                Marker::RuntimeCleanup,
                int(1),
            );
            p.drop_all_frames();
            assert_eq!(p.cancel.mask_depth, 1, "{delivery:?}");
        }
    }

    #[test]
    fn an_offer_is_handled_while_its_delivery_is_live() {
        // §19.12.9, ADR-041 J.2: innermost first, and not the activations that have ended with an
        // exit whose cleanup runs above them.
        let mut p = process();
        for (marker, receiver) in [
            (Marker::Delivery, 1),
            (Marker::None, 2),
            (Marker::Delivery, 3),
        ] {
            p.push_native_fresh(NativeKind::FaultScope, marker, int(receiver));
        }
        let handled = |p: &Process| p.handled_offers().collect::<Vec<_>>();
        assert_eq!(handled(&p), [int(3), int(1)]);
        p.push_native_fresh(NativeKind::FaultScope, Marker::CancellationCleanup, int(4));
        assert!(handled(&p).is_empty(), "the transfer has ended both");
        p.push_native_fresh(NativeKind::FaultScope, Marker::Delivery, int(5));
        assert_eq!(
            handled(&p),
            [int(5)],
            "one delivered in the cleanup is live"
        );
        p.drop_all_frames();
        assert!(handled(&p).is_empty());
    }

    #[test]
    fn the_closed_childrens_frames_and_waits_fit_and_drop_without_a_registration() {
        // ADR-020 A.2 (slice M6.0): the layer's and the member's boundary frames and the turn
        // wait fit the 48 bytes of the frame record's native state; an exit's pending transfer is
        // a root; a boundary drops without a hook, and a `ReExecute` frame waiting for a turn
        // leaves no lease registration (it holds none), allocation-free.
        assert_eq!(std::mem::size_of::<NativeKind>(), 48);
        let scope = ScopeIdx::new(3, 1);
        let transfer = ExitTransfer::Pending(Pending::Return {
            home: FrameRef {
                index: 0,
                generation: 1,
            },
            value: int(5),
        });
        let mut nested = NativeKind::NestedBoundary {
            phase: NestedPhase::Exit { transfer },
        };
        let mut child = NativeKind::ChildBoundary {
            phase: ChildPhase::Exit { transfer },
        };
        let mut seen = Vec::new();
        nested.trace(&mut |o| seen.push(*o));
        child.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(5), int(5)]);
        for phase in [
            ChildPhase::Body,
            ChildPhase::Awaiting,
            ChildPhase::Reexecute,
            ChildPhase::Restart,
            ChildPhase::Settling,
        ] {
            NativeKind::ChildBoundary { phase }.trace(&mut |_| panic!("no oop of its own"));
        }
        let recorded = Arc::new(Recorded::default());
        let mut p = process();
        p.access_exit = Some(recorded.clone());
        p.push_native_fresh(
            NativeKind::NestedBoundary {
                phase: NestedPhase::Body,
            },
            Marker::AbortBoundary,
            int(1),
        );
        p.push_native_fresh(
            NativeKind::ChildBoundary {
                phase: ChildPhase::Body,
            },
            Marker::AbortBoundary,
            int(1),
        );
        p.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Turn(scope),
            },
            Marker::RuntimeCleanup,
            int(1),
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.leave_access_waits();
        }
        p.access_exit = Some(recorded.clone());
        {
            let _zone = mt_core::NoAllocZone::enter();
            p.drop_all_frames();
        }
        assert!(recorded.0.lock().unwrap().is_empty());
        assert!(recorded.1.lock().unwrap().is_empty());
        assert!(
            recorded.2.lock().unwrap().is_empty(),
            "a turn holds no lease"
        );
        assert_eq!(p.cancel.mask_depth, 0);
        // A footprint's pending count, waited for at a retry point, leaves no retry registration:
        // the boundary frame's drop leaves the count's wait (ADR-020 I.5; slice WS-A10.1).
        let key = PendingKey::Footprint(mt_authority::FootprintId(4));
        p.push_native_fresh(
            NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry {
                    wait: RetryWait::Pending {
                        key,
                        footprint: mt_authority::FootprintId(4),
                    },
                    age: AttemptId(3),
                    retries: 1,
                    discards: 1,
                    yields: Some(0),
                },
            },
            Marker::None,
            int(1),
        );
        p.drop_all_frames();
        assert!(recorded.1.lock().unwrap().is_empty());
        assert_eq!(*recorded.4.lock().unwrap(), [(key, Pid(p.pid))]);
    }

    #[test]
    fn a_pending_registration_is_a_root_and_a_rearm_forgets_it() {
        // ADR-020 I.5 (slice M6.0): a process registered in a storage's pending count holds the
        // storage as a root; a footprint's key holds none; a re-armed process holds none.
        let mut p = process();
        let mut before = 0;
        p.trace(Visit::Read, &mut |_| before += 1);
        p.pending = Some(PendingKey::Storage(int(44)));
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        assert_eq!(seen.len(), before + 1);
        assert!(seen.contains(&int(44)));
        p.pending = Some(PendingKey::Footprint(mt_authority::FootprintId(2)));
        let mut count = 0;
        p.trace(Visit::Read, &mut |_| count += 1);
        assert_eq!(count, before);
        p.rearm(
            6,
            Oop::NULL,
            AuthorityContext::new(6, RegionId(1), SubdivisionId(3)),
        );
        assert_eq!(p.pending, None);
    }

    #[test]
    fn a_level0_table_is_traced_with_its_owner_and_goes_with_it() {
        // ADR-022 C.2, D.7 (slice M8.0): every process is logical and holds no table; a table,
        // when present, is traced with its owner — its snapshots, results and the shells in its
        // slots — and an emptied or re-armed process lets it go.
        let mut p = process();
        assert_eq!(p.kind, ProcessKind::Logical);
        assert!(!p.kind.is_shell() && p.level0.is_none());
        assert_eq!(ProcessKind::default(), ProcessKind::Logical);
        assert!(ProcessKind::Shell { owner: 1, slot: 0 }.is_shell());
        assert_eq!(
            ProcessKind::Shell { owner: 1, slot: 4 }.shell_slot(),
            Some(4)
        );
        assert_eq!(ProcessKind::Logical.shell_slot(), None);
        assert_eq!(WaitReason::Level0(3).kind(), "level0");
        let mut before = 0;
        p.trace(Visit::Read, &mut |_| before += 1);
        let table = Arc::new(Level0Table::new(p.pid));
        let mut shell = Process::new(
            p.pid,
            Oop::NULL,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        shell.kind = ProcessKind::Shell {
            owner: p.pid,
            slot: 0,
        };
        shell.stack.push(int(31));
        let r = table.issue(0, Box::new(shell), |issue| issue.temps.push(int(32)));
        p.level0 = Some(Arc::clone(&table));
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        assert!(seen.contains(&int(31)) && seen.contains(&int(32)));
        // The rooted shell's own object slot (`Oop::NULL`) is visited too.
        assert_eq!(seen.len(), before + 3);
        let held = table.claim(r, false).expect("claimed");
        assert!(!table.complete(r, held, int(33)), "nobody waits");
        p.empty();
        assert!(p.level0.is_none(), "an emptied process lets its table go");
        assert_eq!(
            Arc::strong_count(&table),
            1,
            "the test's own reference alone"
        );
        p.level0 = Some(Arc::clone(&table));
        p.rearm(
            8,
            Oop::NULL,
            AuthorityContext::new(8, RegionId(1), SubdivisionId(3)),
        );
        assert!(p.level0.is_none() && p.kind == ProcessKind::Logical);
        let attempt = attempt::Attempt::new(
            AttemptId(5),
            FrameRef::default(),
            5,
            0,
            0,
            attempt::EntryCheckpoint::default(),
        );
        assert_eq!(attempt.kind, AttemptKind::Transaction, "every constructor");
        assert_eq!(AttemptKind::default(), AttemptKind::Transaction);
    }
}
