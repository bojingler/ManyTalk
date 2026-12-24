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
//!   [`Marker::CancellationCleanup`], which no ordinary transfer goes past.
//! - **Cancellation** (§8): `requested` is set by anyone, delivered only when `mask_depth == 0`
//!   at a safepoint; the runtime raises the mask while a cleanup runs, whether the unwinder or the
//!   `ensure:` activation itself runs it.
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
//!   transaction's root, the witness log, the layers' spare reservation, the consumed
//!   cancellation request and a member's deferred returns, all traced; the module [`family`]
//!   declares the family ([`family::TxFamily`]), its root, frozen view, delta, slots and
//!   contributions. Two boundary frames, [`NativeKind::NestedBoundary`] (a layer's, WS-T3.1) and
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

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_authority::AuthorityContext;
use mt_core::{
    AccessWaitIdx, ActorId, AttemptId, CheckpointId, ChildIdx, Deadline, EndpointIdx, LeaseIdx,
    Oop, Pid, ScopeIdx, ServiceId, Stack,
};
use mt_heap::{Roots, Visit};

pub use attempt::{
    Attempt, AttemptKind, ChainMarks, Labels, Layer, MemberLink, MemberMode, OwnedReads,
    ReadsExhausted, RetryWait, StepMeter, StepPause,
};
pub use frame::{
    AtomicPhase, ChildPhase, ExitTransfer, FaultCompletion, Frame, FrameKind, FrameRef, FrameStack,
    Level0Phase, Marker, NativeKind, NestedPhase, Pending, ReExecuteWait, ScopePhase, TempLocation,
    Termination,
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
            ProcessKind::Logical => None,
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
}

impl WaitReason {
    /// The logical kind of the wait, as `diag.processes` reports it ("waiting on a future"):
    /// `future`, `claim`, `lease`, `scope`, `mailbox`, `checkpoint`, `service`, `sleep`,
    /// `access`, `turn`, `level0` or `lowSpace`.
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
        }
    }
}

/// The session's access queues, as the drop hook of a queued waiting access's
/// [`NativeKind::AccessWait`] frame reaches them (ADR-019 I.2, slice WS-A9.2): the frame names its
/// queue and ticket, and whatever ends the access pops it — the access performed, a revalidation
/// that failed, a cancellation delivered at the `Resend` frame above it, the process's fatal end
/// ([`Process::leave_access_waits`]) —, so its ticket leaves the queue and the access whose turn it
/// is then is woken: the baton passes on every exit. The primitive that queues the access
/// installs the session's implementation in [`Process::access_exit`]; `mt-process` knows neither
/// the tables nor the scheduler.
///
/// **The retry wait of an attempt** (ADR-019 I.3, slice WS-A9.2b): a transaction's boundary frame
/// waiting at its retry point for the grants over a storage (`AtomicPhase::Retry` with
/// [`RetryWait::Grants`]) is registered among that storage's retry waiters — beside the FIFO, with
/// no ticket —, and whatever takes the frame off the stack while it waits there — the cancellation
/// the retry point delivers, the fatal end — leaves the registration through
/// [`leave_retry`](Self::leave_retry), so no registration outlives its wait and wakes the process
/// later for another one. The retry-wait hook that registers the process installs the session's
/// implementation here too.
pub trait AccessExit: Send + Sync + std::fmt::Debug {
    /// The access `ticket` of `queue` has ended: its ticket leaves, and the first access left whose
    /// wait has ended is woken. Idempotent; allocates nothing (§27.6.8: a fatal end's settlement
    /// runs it).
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
        if self.mask_depth != 0 {
            return false;
        }
        self.accept_in_join()
    }

    /// Re-arms a request this process accepted (ADR-020 E.5; slice WS-F4.1): a join of a
    /// transaction's attempt consumed its owner's request and the attempt rolled back otherwise
    /// than by that cancellation's own exit, or a member re-executes after it accepted its
    /// operation's word. A plain word is recorded again, so that the next cancellation point
    /// delivers it; on a sticky word this process's acceptance is cleared, so that it meets the
    /// word again. Allocation-free.
    pub fn rearm_request(&mut self) {
        if self.sticky {
            self.accepted = false;
        } else {
            self.requested.store(true, Ordering::Relaxed);
        }
    }

    /// Clears this process's acceptance of a sticky word (ADR-020 E.5: a member's re-execution
    /// meets its operation's word again); a plain word is left as it is. Allocation-free.
    pub fn forget_acceptance(&mut self) {
        if self.sticky {
            self.accepted = false;
        }
    }

    /// The acceptance of a structured join or a scope's exit (ADR-018 E.5, §10.7): the join
    /// raised the mask itself so that no safepoint unwinds the owner out of its wait, and accepts
    /// a recorded request as C — consumed like [`accept`](Self::accept) — when the owner was
    /// unmasked as the join began (the caller decides that). `true` iff a request was recorded and
    /// not accepted yet.
    pub fn accept_in_join(&mut self) -> bool {
        if !self.is_requested() {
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
    /// the process's); a local ticket of a storage's FIFO registers with its ticket instead. A root
    /// while it names a storage.
    pub pending: Option<PendingKey>,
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
    /// the block — its return, a non-local return, an unwind, a cancellation.
    pub level0_off: u16,
    /// The record a process keeps after its first chain of broader Level 0 (ADR-028 B.3; slice
    /// WS-L2.1): its logs cleared — no oop left in them, nothing to trace —, their capacity kept up
    /// to ADR-019 M's `KEPT_ENTRIES`, taken for the next chain's opening instead of a fresh
    /// allocation. `None` before the first chain and in every session but `--level0=broad`'s.
    pub level0_spare: Option<Box<Attempt>>,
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
            handlers: Vec::new(),
            txn: None,
            attempt: None,
            reserved_failure: Oop::NULL,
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
            tag_credit: false,
            access_exit: None,
            pending: None,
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
            handlers: _,
            txn,
            attempt,
            reserved_failure,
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
            tag_credit,
            access_exit,
            pending,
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
        *tag_credit = false;
        *access_exit = None;
        *pending = None;
        *level0 = None;
        *level0_off = 0;
    }

    /// Empties the vectors that hold oops — frames, stack, authorities, bindings, locals,
    /// handlers — keeping their capacity, and drops the `Process` object reference and the
    /// attempt table: a settled process kept for re-arming holds no oop a collection would have
    /// to know of.
    pub fn empty(&mut self) {
        self.frames.clear();
        self.stack.clear();
        self.alloc_authorities.clear();
        self.dyn_bindings.clear();
        self.proc_local.clear();
        self.handlers.clear();
        self.object = Oop::NULL;
        self.reserved_exhaustion = Oop::NULL;
        // No attempt outlives its process (ADR-019 B.7); the reservation goes with it.
        self.attempt = None;
        self.reserved_failure = Oop::NULL;
        // Nor a speculative one (ADR-022 C.8): the table goes with its owner, a helper's hand-back
        // the last to let it go.
        self.level0 = None;
        self.state = ProcessState::Runnable;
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
            if live {
                return meter.floor;
            }
            attempt.meters.pop();
        }
        None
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
        while attempt.meters.last().is_some_and(|m| !live(m.frame)) {
            attempt.meters.pop();
        }
    }

    /// Ends the pauses of the attempt's record whose activations lie above frame `index`, at the
    /// current step count (ADR-019 B.12 as amended again for ADR-T01 H3, T47, TESSERA): a handler
    /// search moving below a pause's activation — to ask an `on:do:` frame below it, or to end at
    /// a boundary or the bottom of the stack — ends it as an unwinding through it would, so that
    /// no handler, predicate or default action outside the pause runs uncounted. Answers whether
    /// one ended (the caller then answers `Step::ModeSwitch`, so that the clamp is read again).
    /// One load without a pause.
    pub fn end_pauses_above(&mut self, index: usize) -> bool {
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
        attempt.resume_pauses(first, steps)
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
    /// cleanup), passes a queued waiting access's turn on (ADR-019 I.2: its ticket leaves the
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
                NativeKind::UnwindContinue(_)
                | NativeKind::StructuredJoin { .. }
                | NativeKind::ScopeExit {
                    phase: ScopePhase::Exit { .. },
                    ..
                } => {
                    self.cancel.mask_depth = self.cancel.mask_depth.saturating_sub(1);
                }
                NativeKind::AllocateDuring { depth } => self.restore_allocation(depth as usize),
                // The governor `faultInject` installed is removed on every exit of its block.
                NativeKind::FaultScope => mt_ledger::clear_governor(),
                // ADR-022 N.1 (slice WS-L1.2): `withoutLevelZeroDo:`'s extent ends, whatever ends
                // it — the block's return, a non-local return, an unwind, a cancellation.
                NativeKind::Level0Without => {
                    self.level0_off = self.level0_off.saturating_sub(1);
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
                            wait: RetryWait::Pending { key },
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
        let Some(exit) = self.access_exit.take() else {
            return;
        };
        if self.pending.take().is_some() {
            exit.leave_pending(Pid(self.pid));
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
                            wait: RetryWait::Pending { key },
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

    /// The innermost [`Marker::CancellationCleanup`] frame at or above `floor`: the continuation
    /// of a cleanup that an accepted cancellation runs (§8.3; slice WS-CX).
    pub fn cancellation_cleanup_above(&self, floor: usize) -> Option<usize> {
        (floor..self.frames.len())
            .rev()
            .find(|&i| self.frames[i].marker == Marker::CancellationCleanup)
    }

    /// Arms the cleanup of the `Unwind` frame `index` for the pending transfer: drops the frames
    /// above it, marks it done, raises the cancellation mask and pushes an `UnwindContinue`
    /// native frame (receiver slot `nil`) that will continue `pending` when the cleanup returns,
    /// marked [`Marker::CancellationCleanup`] when an accepted cancellation runs it: `pending` is
    /// the cancellation, or a failure that took its place (§8.5), which is one that finds such a
    /// frame above `index`: it left that cleanup unhandled, or a cleanup it ran has ended, whose
    /// frame the unwinder leaves on the stack until here. Answers the
    /// location of the frame's first argument, the cleanup block.
    pub fn arm_cleanup(
        &mut self,
        index: usize,
        pending: Pending,
        nil: Oop,
        context_named_slots: usize,
    ) -> TempLocation {
        let cancelling = match pending {
            Pending::Terminate(Termination::Cancelled) => true,
            Pending::Terminate(Termination::Unhandled(_)) => {
                self.cancellation_cleanup_above(index).is_some()
            }
            _ => false,
        };
        self.drop_frames_above(index);
        self.frames[index].marker = Marker::Unwind { done: true };
        self.cancel.mask_depth += 1;
        let location = self.temp_location(index, 0, context_named_slots);
        self.push_native_fresh(
            NativeKind::UnwindContinue(pending),
            if cancelling {
                Marker::CancellationCleanup
            } else {
                Marker::RuntimeCleanup
            },
            nil,
        );
        location
    }

    /// Pushes a native continuation frame over the receiver and `nargs` arguments already on
    /// the stack (the receiver-slot convention: the receiver sits below the arguments). Answers
    /// the frame's reference.
    pub fn push_native(&mut self, kind: NativeKind, marker: Marker, nargs: usize) -> FrameRef {
        let base = self.stack.len() - nargs;
        let receiver = self.stack[base - 1];
        let mut frame = Frame::new(
            FrameKind::Native(kind),
            Oop::NULL,
            base,
            nargs as u16,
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

    /// Records a handler activation.
    pub fn push_handler(&mut self, activation: HandlerActivation) {
        self.handlers.push(activation);
    }

    /// The innermost activation handling `exception`.
    pub fn find_handler(&self, exception: Oop) -> Option<HandlerActivation> {
        self.handlers
            .iter()
            .rev()
            .copied()
            .find(|h| h.exception == exception)
    }

    /// Removes activations whose `HandlerRun` frame is gone, and re-arms their handler frames.
    pub fn prune_handlers(&mut self) {
        let mut i = 0;
        while i < self.handlers.len() {
            let h = self.handlers[i];
            if self.is_live(h.run) {
                i += 1;
                continue;
            }
            if let Some(hi) = self.live_index(h.handler)
                && let Marker::Handler { active } = &mut self.frames[hi].marker
            {
                *active = false;
            }
            self.handlers.remove(i);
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
        for h in &mut self.handlers {
            visitor(&mut h.exception);
        }
        if !self.reserved_exhaustion.is_null() {
            visitor(&mut self.reserved_exhaustion);
        }
        // ADR-019 M: the attempt record with its logs and copies, and the reserved failure. On the
        // branch TESSERA (B.3 as amended again for ADR-T01 H3, T47) the dead step meters and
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
        // ADR-020 I.5: a storage's pending count registration names its storage.
        if let Some(pending) = &mut self.pending {
            pending.trace(visitor);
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
        if let ProcessState::Terminated(Termination::Unhandled(e)) = &mut self.state {
            visitor(e);
        }
    }
}

impl Roots for Process {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.trace_from(visit, 0, 0, visitor);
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
        // Slice WS-CX (§8.3, §8.5; ADR-003's amendment): the cancellation's own cleanups, and those
        // a failure runs that left one unhandled; no other transfer's, a failure's inside such a
        // cleanup included.
        let cancelled = Pending::Terminate(Termination::Cancelled);
        let unhandled = Pending::Terminate(Termination::Unhandled(int(9)));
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
        // A failure stays inside: the cleanup it runs there is not the cancellation's.
        let inner = ensure(&mut p);
        p.arm_cleanup(inner, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames[inner + 1].marker, Marker::RuntimeCleanup);
        assert_eq!(p.cancellation_cleanup_above(0), Some(middle + 1));
        // It leaves: the next cleanup's continuation carries the mark on, and that one's to the
        // cleanup after it, once it has ended.
        p.arm_cleanup(outer, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames.len(), outer + 2);
        assert_eq!(p.cancellation_cleanup_above(0), Some(outer + 1));
        p.arm_cleanup(outermost, unhandled, Oop::NULL, 10);
        assert_eq!(p.frames.len(), outermost + 2);
        assert_eq!(p.cancellation_cleanup_above(0), Some(outermost + 1));
        assert_eq!(p.cancel.mask_depth, 1, "the dropped frames' masks went");
        p.pop_frame().unwrap();
        assert_eq!(p.cancel.mask_depth, 0, "the marked frame holds a mask");
        for pending in [
            unhandled,
            Pending::Return {
                home: FrameRef {
                    index: 0,
                    generation: p.frames[0].generation,
                },
                value: int(7),
            },
        ] {
            let mut p = process();
            let only = ensure(&mut p);
            p.arm_cleanup(only, pending, Oop::NULL, 10);
            assert_eq!(p.frames[only + 1].marker, Marker::RuntimeCleanup);
            assert_eq!(p.cancellation_cleanup_above(0), None);
        }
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
        let kinds: Vec<&str> = [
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
        ]
        .iter()
        .map(|r| r.kind())
        .collect();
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
                "lowSpace"
            ]
        );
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
        p.state = ProcessState::Terminated(Termination::Unhandled(int(9)));
        let mut visited = 0;
        p.trace(Visit::Read, &mut |_| visited += 1);
        // object + 1 stack slot + 7 frame fields + 1 authority + 1 binding pair (2) + 1 local
        // pair (2) + the terminating exception.
        assert_eq!(visited, 1 + 1 + 7 + 1 + 2 + 2 + 1);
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
    fn an_attempt_record_and_a_reserved_failure_are_roots_while_held() {
        // ADR-019 M (slice M5.0): the record is traced with its process, and so is the reserved
        // TransactionFailure; a re-armed or emptied process holds neither.
        let mut p = process();
        let mut before = 0;
        p.trace(Visit::Read, &mut |_| before += 1);
        let checkpoint = attempt::EntryCheckpoint {
            name: int(30),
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
        p.attempt = Some(Box::new(record));
        p.txn = Some(AttemptId(1));
        p.reserved_failure = int(32);
        let mut seen = Vec::new();
        p.trace(Visit::Read, &mut |o| seen.push(*o));
        assert_eq!(seen.len(), before + 3);
        assert!([int(30), int(31), int(32)].iter().all(|o| seen.contains(o)));
        p.empty();
        assert!(p.attempt.is_none() && p.reserved_failure.is_null());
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
        assert!(p.end_pauses_above(f[0].index as usize));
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
                transfer: ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(int(
                    40,
                )))),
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
                    op: Access::Read,
                },
                age: mt_core::AttemptId(7),
                retries: 3,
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
        assert_eq!(seen, [int(40), int(39), int(41)]);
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
                    wait: RetryWait::Pending { key },
                    age: AttemptId(3),
                    retries: 1,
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
                yields: Some(0),
            },
        };
        let grants = |n| RetryWait::Grants {
            storage: int(n),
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
                    wait: RetryWait::Pending { key },
                    age: AttemptId(3),
                    retries: 1,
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
