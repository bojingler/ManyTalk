//! Structured execution (ADR-018 E, F, D.5–D.6; spec §10–12, §8.6–8.10, §27.6.4–27.6.7):
//! task scopes and their forks, joins and exits, parallel collections and reductions, and the
//! delivery of their outcomes — beside the executor's settlement of structured children, which
//! they share. `mt_facilities::structured` registers the primitives after the kernel table
//! (ADR-017's pattern for actors).
//!
//! # Task scopes (E.1–E.9)
//!
//! - `scopeRun` admits the scope (`FaultOperation::ScopeRun`, row 1 of §27.6.10 around the
//!   reservation): the runtime-protected `TaskScope`, the owner's dynamic-binding snapshot (E.9)
//!   and the preallocated minimal `ScopeFailure` of row 7 (D.5), then activates the block above a
//!   `NativeKind::ScopeExit` frame marked `Marker::ScopeBoundary`.
//! - `scopeFork` admits one fork (or every block of `forkAll:`, all or none) after the owner
//!   check (`OwnershipError` before inspection, §10.9), the state check (`ScopeStateError`) and
//!   the transaction check: the plan resolved and the captures judged for the structured recipient
//!   (`capture::build_template_structured`), `#scopeForkBeforeAcceptance`, the child records and
//!   their tag credits reserved (D.2), the `ScopedResult`s allocated, the forks accepted into the
//!   scope ([`mt_ledger::Ledger::accept_fork`]), row 2 (`AfterChildAcceptance`: the accepted fork
//!   settles with a minimal failure, §27.6.7), and each fork materialised: a process polling the
//!   scope's word as its own, sticky (E.4), in the owner's band and pool, with the inheritable
//!   bindings of the scope's snapshot.
//! - `scopeJoin` closes the scope and pushes a `NativeKind::StructuredJoin` frame, masked from
//!   its push to its pop: it accepts the owner's cancellation as C when the owner was unmasked as
//!   the join began, parks on `WaitReason::Scope` after `#scopeJoinParked`, and once the scope has
//!   settled delivers the recorded outcome by §8.9 — the scope, also where its owner cancelled it
//!   (§10.7), a fresh `ScopeFailure` over the identical failures Array (§10.7, F-34.3-074), or
//!   outcome-mediated cancellation (§8.8), as which the owner's own accepted cancellation is
//!   delivered whatever the scope recorded but a failure. A delivered failure names its retained
//!   failures by 1-based position and presents a minimal record (§27.6.4) as a `#minimal`
//!   `FailureDescription`, as a `Future`'s observation does.
//! - `scopeCancel` is the owner's cancellation of the scope itself (§10.5): it establishes the
//!   scope-cancellation condition and answers at once, the owner going on. It is contained in the
//!   scope: a join or an exit that finds it recorded returns.
//! - `scopeNextSettled` answers the forks one by one as they settle (§10.3), in a scope for which
//!   `scopeKeepSettled` was called before the first. It parks on `WaitReason::Scope` like a
//!   join, but unmasked, and closes nothing.
//! - The exit frame (E.6): a normal return, a valid non-local exit, an accepted cancellation and
//!   a body failure all reach it — the unwinder stops there as at an `ensure:` activation, and
//!   handler search for an `Error` stops at the boundary — and it runs the exit protocol masked:
//!   close, request cancellation of unfinished children for a body failure or cancellation,
//!   wait like a join, then §10.8's table: complete the transfer, signal a `ScopeFailure` from
//!   below the boundary (whose `cause` is the body's error, carrying only the child failures no
//!   join delivered, F-34.3-075), or deliver cancellation. The recorded outcome is copied into the
//!   `TaskScope` and the record freed.
//!
//! # Collections and reductions (F.1–F.6)
//!
//! `collectionRun` and `reductionRun` admit every position at once (Companion §4.4): the input
//! snapshot (an Array receiver read through the barrier, or an `Interval` of small integers
//! enumerated in its do: order, G.5; the corpus converts other receivers with `asArray`), the
//! common template built once (each invocation gets fresh private cells from it,
//! F-34.3-039), each input judged for its invocation, the bindings snapshot, the result Array — in
//! the invoker's allocation domain for `parallelCollect:`, runtime-protected for a reduction's
//! node results —, the pid block (`Scheduler::next_pids`), the tag credits, the minimal failure,
//! then the [`mt_ledger::Topology`] that says what each position combines and when it is ready.
//! Invocations are compact positions (F.3): a position's process is materialised when it is
//! claimed ([`Interpreter::materialise_invocation`], the interface WS-A7's drivers use with
//! [`mt_ledger::Ledger::claim_positions`]): the admission requests the operation's drivers, and a
//! settlement that makes a reduction position ready requests one when none is live
//! (`Interpreter::materialise_ready`; the drivers run in `Executor::run_driver`, G.1). What an
//! invocation reads of its operation comes from the worker's operation cache
//! (`crate::invocations`, G.4), and the native process is one the worker kept from a settled
//! invocation when it has one. An invocation enters at `SafeCallable >>
//! privateCallback:`… , which arrives at `#callbackStarted` before the callback runs. The join is
//! the `StructuredJoin` frame; it arrives at `#collectionAdmitted` on its first step (a hold there
//! cannot re-execute the admission).
//!
//! # Plans (B.3, B.7, C.1, E.1, F.4; WS-F3.6)
//!
//! A fork's, a `forkAll:`'s or an operation's plan is resolved by `crate::plans` before any
//! effect and installed with the children or the admission, all or none
//! (`plans::install_requests`): the children's leases are held by `Holder::Child`, the
//! positions' by `Holder::Invocation`, a collection's read-only footprint by the operation's pid
//! block (one grant whatever the width, returned when the operation ends, `end_operation_plan`),
//! and a sequential lending's record is granted to each invocation as it materialises — the
//! positions chained, each after its predecessor settled. A child's `ChildAuthority` holds the
//! handles of its leases. Under a selected allocation lease a collection's results are judged for
//! the lease's destination too ([`ResultRule::Collection`], F.4).
//!
//! # Fatal exits (D.6)
//!
//! [`Interpreter::settle_owned_operations`] is what the executor runs before settling a process
//! that ended in `Step::Error`: the word of every operation it owns is set, the operations closed
//! and their members woken; the settlement parks on `WaitReason::Scope` until every member has
//! settled; then the records are freed.
//!
//! # Transactions (ADR-019 C.11; ADR-020 H)
//!
//! Little here runs inside a transaction's attempt, so the trusted stores keep `rt_set_slot`,
//! whose debug check holds them to that (§16.6, §16.7.2): `scopeRun`, `scopeFork`, `scopeJoin`,
//! `scopeCancel`, `scopeKeepSettled`, `scopeNextSettled` and the observations of scopes and
//! scoped results are `Forbidden`, and the gate of
//! `Interpreter::send_in::<InAttempt>` refuses them before their functions run (with §10.6's
//! reason, ADR-020 H.7), so no scope's exit frame is pushed inside an attempt. Since slice
//! WS-F4.1 `collectionRun` and `reductionRun` are `Transactional` (ADR-020 H.1): inside an
//! attempt their admission founds a family (`mt_interp::families`) — the snapshot, the result
//! Array, the minimal failure and the members' `Process` objects allocated in the parent
//! attempt's chunks, which the trusted stores fill —, and their join, pushed inside the attempt,
//! is the owner's acceptor, which stores each established result into the result Array its
//! attempt owns. The drivers, the materialisation of positions and the settlement of members
//! still run with no attempt attached to the worker (B.8): a member's record is attached when the
//! executor takes the member. Inside an attempt otherwise only these run: [`Interpreter::is_error`]'s
//! class test (L.1's crossing and the export's `origin`) and the handles' readers, trusted loads
//! of runtime-protected objects and code metadata; `childAuthorityAt` and the diagnostic
//! `scopesSnapshot`, which fill fresh Arrays the attempt allocated; and `arrayAsReadOnlyCopy`,
//! which reads a region-0 or shared region's receiver slot by slot through the process's mode
//! (J.3; WS-A9.4's audit of `resolve_object`'s callers).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_authority::boundary::{
    LentStorage, Violation, validate_result, validate_shared_result, validate_structured,
};
use mt_authority::{Domain, Principal, RegionId, Selection, SubdivisionId, UnitId};
use mt_core::layout::{
    cancellation_description, child_authority, failure_description, scoped_result,
    structured_failure, task_scope, well_known_classes as w,
};
use mt_core::{
    AllocationClass, ChildIdx, FaultOperation, InjectionPoint, LeaseIdx, Oop, Pid, ScopeIdx, Tag,
};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_ledger::{
    CancelSource, ChildInit, EndpointInit, EndpointState, FailureEntry, Holder, Issuer, LEAF,
    LeaseInit, MinimalFailure, NO_POSITION, NextSettled, Plan, PlanLease, PositionState, Reason,
    Recipient as EndpointRecipient, RecordedOutcome, ResultMode, ScopeInit, ScopeKind, ScopeState,
    Settled, Topology, flags,
};
use mt_process::{
    Cancellation, ExitTransfer, Failed, FrameKind, JoinDelivery, Marker, NativeKind, Pending,
    Process, ProcessKind, ScopePhase, Termination, WaitReason,
};
use mt_sched::Reach;

use crate::answer_plans::{self, ChildEntry};
use crate::capture::{self, CaptureSite, TemplateError};
use crate::defaults::ChildDefault;
use crate::handed_off;
use crate::invocations::ResultsIn;
use crate::placeholders::global_names;
use crate::plans;
use crate::primitives::{
    BorrowAssignment, PrimCall, PrimResult, activate_safe_callable_for, read_arguments,
};
use crate::runtime::{rt_set_slot, rt_slot, small, symbol_is};
use crate::{Interpreter, Step, VmError};

/// What a primitive answers.
type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

// ---------------------------------------------------------------------------------------------
// Handles
// ---------------------------------------------------------------------------------------------

/// Whether `oop` is a `TaskScope` the runtime made (runtime-protected since slice WS-K34: a
/// `TaskScope basicNew` naming another process's scope id and pid forked into or joined it).
fn is_task_scope(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, w::TASK_SCOPE)
        && heap.len(oop) >= task_scope::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

/// The pid a handle's owner slot names (`task_scope::OWNER`, `scoped_result::OWNER`).
fn owner_slot(heap: &Heap, handle: Oop, slot: usize) -> Option<u64> {
    rt_slot(heap, handle, slot)
        .ok()?
        .small_integer_value()
        .and_then(Pid::from_small)
        .map(|pid| pid.0)
}

/// The scope a `TaskScope` names while its record lives; `None` after its exit.
pub fn scope_index(heap: &Heap, handle: Oop) -> Option<ScopeIdx> {
    rt_slot(heap, handle, task_scope::SCOPE)
        .ok()?
        .small_integer_value()
        .and_then(ScopeIdx::unpack)
}

/// The well-known class of the failure a structured operation of `kind` delivers.
fn failure_class(kind: ScopeKind) -> usize {
    match kind {
        ScopeKind::Forks => w::SCOPE_FAILURE,
        ScopeKind::Collect | ScopeKind::Do | ScopeKind::CollectTransfer => w::COLLECTION_FAILURE,
        ScopeKind::FixedTree | ScopeKind::Associative => w::REDUCTION_FAILURE,
    }
}

// ---------------------------------------------------------------------------------------------
// Shared admission steps
// ---------------------------------------------------------------------------------------------

impl Interpreter {
    /// What every structured child of the owner starts from (ADR-018 E.9: the scope snapshots it
    /// once), as a runtime-protected Array: the number of the owner's dynamic bindings, their
    /// key/value pairs, then the write-once facilities during whose rules the children are created
    /// (§4.9.4), each with 1 where the rule holds them to its restriction and 0 where it does not
    /// (§4.9.5; `Process::rules_in_progress`). `nil` when there is neither.
    fn binding_snapshot(&mut self, heap: &mut Heap, process: &mut Process) -> Result<Oop, VmError> {
        let n = process.dyn_bindings.len();
        let mut rules = 0;
        if process.kind == ProcessKind::Rule || !process.rules.is_empty() {
            process.rules_in_progress(&mut |_, _| rules += 1);
        }
        if n + rules == 0 {
            return Ok(self.nil);
        }
        let class = self.require_class(w::ARRAY)?;
        let snapshot = self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, 1 + 2 * (n + rules))
                .with_tag(Tag::RUNTIME)
                .in_class(AllocationClass::Admission),
        )?;
        rt_set_slot(heap, snapshot, 0, small(n as i64))?;
        for (i, &(key, value)) in process.dyn_bindings.iter().enumerate() {
            rt_set_slot(heap, snapshot, 1 + 2 * i, key)?;
            rt_set_slot(heap, snapshot, 2 + 2 * i, value)?;
        }
        if rules != 0 {
            // The allocation may have moved the facilities: read them again.
            let mut facilities = Vec::with_capacity(rules);
            process.rules_in_progress(&mut |facility, restricts| {
                facilities.push((facility, restricts));
            });
            for (i, (facility, restricts)) in facilities.into_iter().enumerate() {
                let at = 1 + 2 * (n + i);
                rt_set_slot(heap, snapshot, at, facility)?;
                rt_set_slot(heap, snapshot, at + 1, small(i64::from(restricts)))?;
            }
        }
        Ok(snapshot)
    }

    /// Adopts the inheritable bindings of `snapshot` for `child` (ADR-018 E.9, §6.2): a binding
    /// whose value passes the child's structured boundary rule is inherited; another is left
    /// out, so its default shows. The rules of the snapshot make the child part of their
    /// evaluations (§4.9.4). Allocates nothing in the heap.
    fn inherit_bindings(
        &self,
        heap: &Heap,
        child: &mut Process,
        snapshot: Oop,
    ) -> Result<(), VmError> {
        if snapshot.is_null() || snapshot == self.nil {
            return Ok(());
        }
        let pid = Pid(child.pid);
        let n = rt_slot(heap, snapshot, 0)?
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(VmError::Layout("a binding snapshot without its count"))?;
        for i in 0..n {
            let key = rt_slot(heap, snapshot, 1 + 2 * i)?;
            let value = rt_slot(heap, snapshot, 2 + 2 * i)?;
            if validate_structured(heap, &self.authority, value, pid, &[])
                .verdict
                .is_ok()
            {
                child.bind(key, value);
            }
        }
        for i in (1 + 2 * n..heap.len(snapshot)).step_by(2) {
            let restricts = rt_slot(heap, snapshot, i + 1)? == small(1);
            child.join_rule(rt_slot(heap, snapshot, i)?, restricts);
        }
        Ok(())
    }

    /// The tag credit of a materialised child (ADR-018 D.2, G.3): the child holds it
    /// (`Process::tag_credit`) until its first allocation in its default domain creates its
    /// region from it (`Interpreter::home_tag`, WS-A7), and settlement hands back an unspent one
    /// (D.3).
    pub(crate) fn credit_materialised(&self, child: &mut Process) {
        child.tag_credit = true;
    }

    /// Allocates the `SafeCallable` of a structured child over `built` (§6.9.3; as
    /// `childCreate`'s) — a fork's one-shot callable, or a collection's or reduction's common one
    /// every invocation enters: with `shares` (slice WS-K91; `capture::ResolvedPlan::
    /// shares_environment`, a template of immutable bindings only) the latter's one shared
    /// environment is built now, beside the template, which every invocation then runs in
    /// (`primitives::blocks::build_environment`). The block is read from
    /// `interp.scratch[closure_slot]`, so it may move.
    fn structured_callable(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        closure_slot: usize,
        built: capture::BuiltTemplate,
        shares: bool,
    ) -> Result<Oop, VmError> {
        let mark = self.scratch.len();
        self.scratch.push(built.receiver);
        self.scratch.push(built.template);
        self.scratch.push(built.names);
        let callable = (|| -> Result<Oop, VmError> {
            let environment = if shares {
                crate::primitives::build_environment(self, heap, process, None, mark + 1, true)?
            } else {
                Oop::NULL
            };
            self.scratch.push(if environment.is_null() {
                self.nil
            } else {
                environment
            });
            let class = self.require_class(w::SAFE_CALLABLE)?;
            self.alloc(
                heap,
                process,
                AllocRequest::pointers(class, mt_core::layout::safe_callable::SLOT_COUNT)
                    .with_tag(Tag::RUNTIME),
            )
        })();
        let roots = (self.scratch.len() == mark + 4).then(|| {
            (
                self.scratch[mark],
                self.scratch[mark + 1],
                self.scratch[mark + 2],
                self.scratch[mark + 3],
            )
        });
        self.scratch.truncate(mark);
        let callable = callable?;
        let (receiver, template, names, environment) =
            roots.ok_or(VmError::Layout("the safe callable's parts were not rooted"))?;
        let closure = self.scratch[closure_slot];
        let cb = rt_slot(
            heap,
            closure,
            mt_core::layout::block_closure::COMPILED_BLOCK,
        )?;
        let arity = rt_slot(heap, cb, mt_bytecode::layout::block::NUM_ARGS)?;
        use mt_core::layout::safe_callable as sc;
        rt_set_slot(heap, callable, sc::COMPILED_BLOCK, cb)?;
        rt_set_slot(heap, callable, sc::TEMPLATE, template)?;
        rt_set_slot(heap, callable, sc::RECEIVER, receiver)?;
        rt_set_slot(heap, callable, sc::ARITY, arity)?;
        rt_set_slot(heap, callable, sc::CAPTURE_NAMES, names)?;
        rt_set_slot(heap, callable, sc::ENVIRONMENT, environment)?;
        Ok(callable)
    }

    /// Preallocates the minimal failure of a structured operation (ADR-018 D.5, row 7 of
    /// §27.6.10): an instance of the failure class of `kind` without arrays, its `kind` set, its
    /// aggregate explicitly truncated, and the `CancellationDescription` (origin the owner) it
    /// carries when a delivery incorporates a cancellation (§8.9: failure over cancellation, the
    /// cancellation retained). Delivered only when the full failure cannot be allocated. Answers
    /// both unrooted: the caller roots them before it allocates again.
    fn preallocate_minimal_failure(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        kind: ScopeKind,
    ) -> Result<(Oop, Oop), VmError> {
        let class = self.require_class(failure_class(kind))?;
        let mark = self.scratch.len();
        let built = (|| -> Result<(), VmError> {
            let kind_symbol = self.intern(heap, process, kind.symbol().as_bytes())?;
            self.scratch.push(kind_symbol);
            let description =
                self.owner_cancellation_description(heap, process, AllocationClass::Admission)?;
            self.scratch.push(description);
            let failure = self.new_exception(
                heap,
                process,
                class,
                "the structured operation failed; its failures could not be described (the aggregate is truncated)",
            )?;
            self.scratch.push(failure);
            Ok(())
        })();
        let roots = (mark + 3 <= self.scratch.len()).then(|| {
            (
                self.scratch[mark],
                self.scratch[mark + 1],
                self.scratch[mark + 2],
            )
        });
        self.scratch.truncate(mark);
        built?;
        let (kind_symbol, description, failure) =
            roots.ok_or(VmError::Layout("the minimal failure was not rooted"))?;
        let (nil, truth) = (self.nil, self.true_object);
        rt_set_slot(heap, failure, structured_failure::KIND, kind_symbol)?;
        for slot in [
            structured_failure::FAILURES,
            structured_failure::POSITIONS,
            structured_failure::OPERATION_FAILURES,
            structured_failure::CANCELLATION,
        ] {
            rt_set_slot(heap, failure, slot, nil)?;
        }
        rt_set_slot(heap, failure, structured_failure::OMITTED, small(0))?;
        rt_set_slot(heap, failure, structured_failure::TRUNCATED, truth)?;
        Ok((failure, description))
    }

    /// A fresh `CancellationDescription` whose origin is `process` (the owner incorporating a
    /// cancellation, §8.9), read-only (tag VALUE), allocated in `class`.
    fn owner_cancellation_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: AllocationClass,
    ) -> Result<Oop, VmError> {
        let description_class = self.require_class(w::CANCELLATION_DESCRIPTION)?;
        // An object the runtime makes for the execution (ADR-018 C.2): the home region, never
        // fresh storage of a selected lease, and never charged to its quota.
        let tag = self.runtime_tag(process)?;
        let description = self.alloc(
            heap,
            process,
            AllocRequest::pointers(description_class, cancellation_description::SLOT_COUNT)
                .with_tag(tag)
                .in_class(class)
                .for_runtime(),
        )?;
        let nil = self.nil;
        rt_set_slot(heap, description, cancellation_description::REASON, nil)?;
        rt_set_slot(
            heap,
            description,
            cancellation_description::ORIGIN,
            small(Pid(process.pid).as_small()),
        )?;
        heap.set_tag(description, Tag::VALUE);
        Ok(description)
    }

    /// The `#minimal` `FailureDescription` of a minimal record (§27.6.4), as a `Future`'s
    /// observation materialises one (`mt_facilities::futures`, §9.8.4): `TAG` and `REASON` the
    /// reason Symbol, `DELIVERY` `#minimal`, the payload slots `nil`, `OMITTED` whether detail
    /// was omitted, `LAPSED_OFFER` `true` when an offer was, `ORIGIN` the failing process's pid.
    /// Allocated in the Reporting class. A record of a process out of memory is a typed
    /// `ResourceExhausted` instead ([`exhaustion_description`](Self::exhaustion_description); D199,
    /// slice WS-K96).
    fn minimal_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        minimal: MinimalFailure,
    ) -> Result<Oop, VmError> {
        if let Some(description) = self.exhaustion_description(heap, process, minimal)? {
            return Ok(description);
        }
        let class = self.require_class(w::FAILURE_DESCRIPTION)?;
        let reason = minimal.reason().map_or("minimal", Reason::symbol);
        let mark = self.scratch.len();
        let built = (|| -> Result<Oop, VmError> {
            let reason_symbol = self.intern(heap, process, reason.as_bytes())?;
            self.scratch.push(reason_symbol);
            let delivery = self.intern(heap, process, b"minimal")?;
            self.scratch.push(delivery);
            let tag = self.runtime_tag(process)?;
            self.alloc(
                heap,
                process,
                AllocRequest::pointers(class, failure_description::SLOT_COUNT)
                    .with_tag(tag)
                    .in_class(AllocationClass::Reporting)
                    .for_runtime(),
            )
        })();
        let symbols =
            (mark + 2 <= self.scratch.len()).then(|| (self.scratch[mark], self.scratch[mark + 1]));
        self.scratch.truncate(mark);
        let description = built?;
        let (reason_symbol, delivery) =
            symbols.ok_or(VmError::Layout("the reason symbols were not rooted"))?;
        let nil = self.nil;
        let omitted = self.boolean(minimal.flags & flags::DETAIL_OMITTED != 0);
        let truncated = self.false_object;
        let lapsed = if minimal.flags & flags::OFFER_OMITTED != 0 {
            self.true_object
        } else {
            nil
        };
        for (slot, value) in [
            (failure_description::LAPSED_OFFER, lapsed),
            (failure_description::TAG, reason_symbol),
            (failure_description::SCHEMA, nil),
            (failure_description::CLASS_NAME, nil),
            (failure_description::DELIVERY, delivery),
            (failure_description::MESSAGE_TEXT, nil),
            (failure_description::FIELDS, nil),
            (failure_description::CAUSES, nil),
            (failure_description::OMITTED, omitted),
            (failure_description::TRUNCATED, truncated),
            (failure_description::REASON, reason_symbol),
            (
                failure_description::ORIGIN,
                small(Pid(minimal.origin).as_small()),
            ),
        ] {
            rt_set_slot(heap, description, slot, value)?;
        }
        heap.set_tag(description, Tag::VALUE);
        Ok(description)
    }

    /// Arrives at a runtime-internal checkpoint from a native frame (ADR-018 I): `Some(step)`
    /// when the process must park there (a hold) or a script error is signalled; an unscripted
    /// yield is ignored, since the caller is about to park or deliver anyway. A transaction's
    /// boundary frame arrives at its `#atomic…` checkpoints through it (ADR-019 P).
    pub(crate) fn frame_checkpoint(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        name: &str,
    ) -> Option<Step> {
        let role = self.process_name(heap, process);
        let context = self.frame_context(heap, process);
        match self
            .sched
            .reach(Pid(process.pid), name, role.as_deref(), &context)
        {
            Reach::Proceed | Reach::Yield => None,
            Reach::Hold(id) if self.sched.slot(Pid(process.pid)).is_some() => {
                Some(Step::Parked(WaitReason::Checkpoint(id)))
            }
            Reach::Hold(_) => None,
            Reach::Error(message) => self.signal_named(
                heap,
                process,
                global_names::INVALID_SCHEDULE,
                &message,
                mt_process::FaultCompletion::PushValue,
            ),
        }
    }

    /// Requests the cancellation of `scope`'s unfinished members for `source` (E.4), waking the
    /// running members and, should that settle the scope, its owner. Answers whether the source
    /// was incorporated into the record (`false` once the outcome was recorded).
    pub(crate) fn cancel_structured(&self, scope: ScopeIdx, source: CancelSource) -> bool {
        let sched = Arc::clone(&self.sched);
        self.ledger
            .cancel_scope(
                scope,
                source,
                |pid| {
                    sched.wake(pid);
                },
                |waiters| sched.wake_all(waiters),
            )
            .unwrap_or(false)
    }
}

// ---------------------------------------------------------------------------------------------
// Task scopes (E.1–E.9)
// ---------------------------------------------------------------------------------------------

/// `TaskScope class >> privateRun: aBlock` (`scopeRun`, ADR-018 E.2, E.6): admits the scope with
/// its aggregate (`#scopeRun`), activates the block with the `TaskScope` above the scope's exit
/// frame and answers the block's value after the exit protocol.
pub fn prim_scope_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity != 1 || interp.block_arity(heap, call.arg(process, 0)) != Some(1) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "a task scope inside a transaction",
        );
    }
    // Row 1 of §27.6.10 around the reservation: a denied step establishes nothing.
    let ledger = Arc::clone(&interp.ledger);
    let exhausted = |interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, what| {
        interp.signal_well_known_from_primitive(heap, process, call, w::RESOURCE_EXHAUSTED, what)
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ScopeRun,
        )
        .is_err()
    {
        return exhausted(
            interp,
            heap,
            process,
            "the scope's admission bookkeeping could not be allocated",
        );
    }
    let scopes = Plan {
        scopes: 1,
        ..Plan::default()
    };
    let Ok(mut reservation) = ledger.reserve(scopes) else {
        return exhausted(
            interp,
            heap,
            process,
            "the admission ledger has no scope record left (--ledger-aggregates)",
        );
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::ScopeRun,
        )
        .is_err()
    {
        drop(reservation);
        return exhausted(
            interp,
            heap,
            process,
            "the scope's handle could not be allocated",
        );
    }
    // The handle, the binding snapshot and the minimal failure, rooted until acceptance.
    let mark = interp.scratch.len();
    let built = (|| -> Result<(), VmError> {
        let class = interp.require_class(w::TASK_SCOPE)?;
        let handle = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(class, task_scope::SLOT_COUNT)
                .with_tag(Tag::RUNTIME)
                .in_class(AllocationClass::Admission),
        )?;
        interp.scratch.push(handle);
        let bindings = interp.binding_snapshot(heap, process)?;
        interp.scratch.push(bindings);
        let (minimal, minimal_cancellation) =
            interp.preallocate_minimal_failure(heap, process, ScopeKind::Forks)?;
        interp.scratch.push(minimal);
        interp.scratch.push(minimal_cancellation);
        let open = interp.intern(heap, process, ScopeState::Open.symbol().as_bytes())?;
        interp.scratch.push(open);
        Ok(())
    })();
    if let Err(e) = built {
        interp.scratch.truncate(mark);
        return Err(e);
    }
    let (handle, bindings, minimal, minimal_cancellation, open) = (
        interp.scratch[mark],
        interp.scratch[mark + 1],
        interp.scratch[mark + 2],
        interp.scratch[mark + 3],
        interp.scratch[mark + 4],
    );
    // Acceptance: the record exists from here on, holding the oops.
    let owner = Pid(process.pid);
    let idx = ledger.accept_scope(
        &mut reservation,
        ScopeInit {
            kind: ScopeKind::Forks,
            owner,
            origin: Pid(process.origin),
            owner_actor: process.authority.actor,
            band: interp.base_priority(process),
            pool: interp.pool_of(process),
            cancel: Arc::new(AtomicBool::new(false)),
            base_pid: Pid(0),
            topology: Topology::default(),
            credits: 0,
            endpoints: Vec::new(),
            handle,
            results: Oop::NULL,
            inputs: Oop::NULL,
            minimal_failure: minimal,
            minimal_cancellation,
            callable: Oop::NULL,
            bindings,
            receiver: Oop::NULL,
        },
    );
    // ADR-037 C.4, G (slice WS-Y3): the record's oops entered the ledger.
    if heap.low_latency() {
        ledger.with_scope_mut(idx, |r| r.trace(&mut |o| heap.local_escape(*o)));
    }
    drop(reservation);
    interp.scratch.truncate(mark);
    let packed = idx
        .pack()
        .ok_or(VmError::Layout("scope index does not pack"))?;
    let (nil, falsity) = (interp.nil, interp.false_object);
    rt_set_slot(heap, handle, task_scope::SCOPE, small(packed))?;
    rt_set_slot(heap, handle, task_scope::OWNER, small(owner.as_small()))?;
    rt_set_slot(heap, handle, task_scope::STATE, open)?;
    rt_set_slot(heap, handle, task_scope::RECORDED, nil)?;
    rt_set_slot(heap, handle, task_scope::FAILURES, nil)?;
    rt_set_slot(heap, handle, task_scope::DELIVERED, falsity)?;
    // The exit frame over the receiver and the block, then the body above it (E.6).
    process.push_native(
        NativeKind::ScopeExit {
            scope: idx,
            phase: ScopePhase::Body,
        },
        Marker::ScopeBoundary,
        call.arity,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    let block = call.arg(process, 0);
    Ok(PrimResult::Control(interp.invoke_block(
        heap,
        process,
        block,
        &[handle],
    )))
}

/// The checks every scope control operation makes first (§10.9, F-34.3-076): a `TaskScope`, the
/// owner only — `OwnershipError` before anything about the scope is inspected —, then a scope
/// that has not exited (`ScopeStateError`). Answers the scope, or how the primitive ends.
pub fn checked_scope(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    operation: &str,
) -> Result<Result<ScopeIdx, PrimResult>, VmError> {
    let handle = call.receiver(process);
    if !is_task_scope(interp, heap, handle) {
        return Ok(Err(PrimResult::Fail));
    }
    if owner_slot(heap, handle, task_scope::OWNER) != Some(process.pid) {
        let message = format!("only the scope's owner may {operation} it");
        return interp
            .signal_well_known_from_primitive(heap, process, call, w::OWNERSHIP_ERROR, &message)
            .map(Err);
    }
    match scope_index(heap, handle) {
        Some(idx) => Ok(Ok(idx)),
        None => {
            let message = format!("the scope has exited: nobody can {operation} it any more");
            interp
                .signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    w::SCOPE_STATE_ERROR,
                    &message,
                )
                .map(Err)
        }
    }
}

/// `TaskScope >> privateFork: aBlock plan: aPlanOrNil` and `privateForkAll: blocks plan:
/// aPlanOrNil` (`scopeFork`, ADR-018 E.3, B.3; see the module documentation): answers the
/// `ScopedResult`, or for `forkAll:` an Array of them, every block accepted or none.
pub fn prim_scope_fork(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(interp, heap, process, call, "fork in")? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    let ledger = Arc::clone(&interp.ledger);
    if ledger.scope_state(scope) != Some(ScopeState::Open) {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            w::SCOPE_STATE_ERROR,
            "the scope is closed: a join or its exit closed it to further forks",
        );
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "a fork inside a transaction",
        );
    }
    if let Err(out) = plans::own_plan(interp, heap, process, call, 1) {
        return out;
    }
    // The blocks, rooted in the scratch holder: one, or the Array of forkAll: read through the
    // barrier with the owner's authority.
    let target = call.arg(process, 0);
    let all = interp.is_array(heap, target);
    let blocks = if all {
        let n = interp.logical_len(heap, target);
        match read_arguments(interp, heap, process, target, n) {
            Ok(blocks) => blocks,
            Err(f) => return Ok(crate::primitives::fault(interp, heap, process, call, f)),
        }
    } else {
        vec![target]
    };
    let n = blocks.len();
    let mut takes_authority = Vec::with_capacity(n);
    for &block in &blocks {
        match interp.block_arity(heap, block) {
            Some(0) => takes_authority.push(false),
            Some(1) => takes_authority.push(true),
            _ => {
                return interp.signal_from_primitive(
                    heap,
                    process,
                    call,
                    global_names::INVALID_ARGUMENT,
                    // ADR-018 E.1.
                    "a fork block takes no argument or its ChildAuthority",
                );
            }
        }
    }
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&blocks);
    drop(blocks);
    let out = fork_blocks(
        interp,
        heap,
        process,
        call,
        scope,
        mark,
        n,
        &takes_authority,
        all,
    );
    interp.scratch.truncate(mark);
    out
}

/// The admission of `n` fork blocks rooted at `interp.scratch[mark..mark + n]` (E.3, B.3, B.7,
/// C.1); the caller truncates the scratch holder to `mark` afterwards. The plan (argument 1) is
/// one for the whole operation: its snapshots resolve against each block's manifest, its borrow
/// and allocation requests are resolved for the children (`crate::plans`) and accepted with them,
/// all or none (§4.15.3, §4.21.3; C-6-012).
#[allow(clippy::too_many_arguments)]
fn fork_blocks(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    scope: ScopeIdx,
    mark: usize,
    n: usize,
    takes_authority: &[bool],
    all: bool,
) -> Out {
    let ledger = Arc::clone(&interp.ledger);
    // 1. Validate, without effect (B.3 step 1): a pid per child; the plan's requests resolved for
    //    the children (B.7, C.1); each block's captures judged for its child with the coverage
    //    of the footprints it is granted; the callables built once everything passed for a block.
    let mut pids = Vec::with_capacity(n);
    for _ in 0..n {
        let Some(pid) = interp.sched.next_pid().map(Pid) else {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                w::RESOURCE_EXHAUSTED,
                "the pid space is exhausted",
            );
        };
        pids.push(pid);
    }
    if plans::has_requests(interp, heap, call.arg(process, 1)) {
        interp.intern_handle_symbols(heap, process)?;
    }
    let assignment = if all {
        BorrowAssignment::ForkAll(n as u32)
    } else {
        BorrowAssignment::Fork
    };
    let mut requests = match plans::resolve_requests(
        interp,
        heap,
        &process.authority,
        call.arg(process, 1),
        assignment,
        |i| pids[i as usize],
    ) {
        Ok(requests) => requests,
        Err(refusal) => return plans::signal_refusal(interp, heap, process, call, refusal),
    };
    // The children's default allocation lease (§4.3, §4.21.2; ADR-018 A9.1): the owner's
    // selected allocation domain, validated with the plan's requests before any effect.
    let child_default = interp.children_default(process, requests.private)?;
    if let Err(refusal) =
        interp.validate_children_default(heap, process, child_default, &pids, &requests.borrows)
    {
        return plans::signal_refusal(interp, heap, process, call, refusal);
    }
    let roots = requests.root(interp);
    let callables = interp.scratch.len();
    let mut supervised = false;
    for (i, &pid) in pids.iter().enumerate().take(n) {
        requests.refresh(interp, roots);
        let closure = interp.scratch[mark + i];
        let snapshot = match capture::resolve_plan(
            interp,
            heap,
            process,
            closure,
            call.arg(process, 1),
            CaptureSite::Fork,
        )? {
            Ok(snapshot) => snapshot,
            Err(error) => {
                let text = capture::plan_failure_text(heap, CaptureSite::Fork, error);
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    error.signals(),
                    &text,
                );
            }
        };
        // One plan for the whole operation: it supervises all of them or none.
        supervised = snapshot.supervised;
        let lent = [&requests.lent_to_all(), &requests.lent_to(i as u32)];
        let verdict = |interp: &Interpreter, heap: &Heap, value: Oop| {
            validate_structured(heap, &interp.authority, value, pid, &lent).verdict
        };
        let built = match capture::build_template_structured(
            interp, heap, process, closure, &snapshot, &verdict,
        )? {
            Ok(built) => built,
            Err(TemplateError::Boundary(violation, captured)) => {
                let text = capture::boundary_failure_text(
                    interp,
                    heap,
                    CaptureSite::Fork,
                    violation,
                    captured,
                );
                return interp.signal_well_known_from_primitive(
                    heap,
                    process,
                    call,
                    w::BOUNDARY_VIOLATION,
                    &text,
                );
            }
            Err(TemplateError::NonLocalReturn) => {
                return Err(VmError::Layout("a structured template rejected a return"));
            }
        };
        let callable = interp.structured_callable(heap, process, mark + i, built, false)?;
        interp.scratch.push(callable);
    }
    // scratch[callables + i] is the callable of block i.
    // 2. The runtime-internal checkpoint before acceptance (I): a hold establishes nothing.
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "scopeForkBeforeAcceptance", true)
    {
        return out;
    }
    // 3. Reserve (row 1 around it): the child records and their tag credits (D.2), the plan's
    //    lease records, the tables' capacity for its grants and the tag credits of its
    //    allocation leases' fresh subdivisions (D.2, C.1).
    let exhausted = |interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, what| {
        interp.signal_well_known_from_primitive(heap, process, call, w::RESOURCE_EXHAUSTED, what)
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ScopeFork,
        )
        .is_err()
        || ledger.secure_forks(scope, n as u32).is_err()
    {
        return exhausted(
            interp,
            heap,
            process,
            "the fork's admission bookkeeping could not be allocated",
        );
    }
    let Ok(mut reservation) = ledger.reserve(Plan {
        children: n as u32,
        leases: requests.leases(),
        ..Plan::default()
    }) else {
        return exhausted(
            interp,
            heap,
            process,
            "the admission ledger has no child or lease record left (--ledger-children, --ledger-leases)",
        );
    };
    if interp.authority.reserve_tag_credits(n as u32).is_err() {
        drop(reservation);
        return exhausted(
            interp,
            heap,
            process,
            // ADR-018 G.3.
            "too many regions and loans at once: let some end first",
        );
    }
    let release = |interp: &Interpreter, credits: u32| interp.authority.return_tag_credits(credits);
    requests.refresh(interp, roots);
    if !requests.borrows.is_empty() {
        interp.reserve_borrows(&process.authority, &requests.borrows);
    }
    if interp.reserve_allocations(&requests.allocations).is_err() {
        drop(reservation);
        release(interp, n as u32);
        return exhausted(
            interp,
            heap,
            process,
            // ADR-018 G.3.
            "too many regions and loans at once for the plan's allocation leases: let some end first",
        );
    }
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::ScopeFork,
        )
        .is_err()
    {
        drop(reservation);
        release(interp, n as u32);
        interp.release_allocations(&requests.allocations);
        return exhausted(
            interp,
            heap,
            process,
            "the fork's handle could not be allocated",
        );
    }
    // 4. The handles (Admission class): a ScopedResult per fork, and forkAll:'s answer Array in
    //    the home region (C.2: an object the runtime makes for the execution, never fresh
    //    storage under a selected lease).
    let handles = interp.scratch.len();
    let allocated = (|| -> Result<(), VmError> {
        interp.ensure_outcome_symbols(heap, process)?;
        let class = interp.require_class(w::SCOPED_RESULT)?;
        for _ in 0..n {
            let handle = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(class, scoped_result::SLOT_COUNT)
                    .with_tag(Tag::RUNTIME)
                    .in_class(AllocationClass::Admission),
            )?;
            interp.scratch.push(handle);
        }
        if all {
            let answer = interp.new_runtime_array(heap, process, n)?;
            interp.scratch.push(answer);
        }
        Ok(())
    })();
    if let Err(e) = allocated {
        drop(reservation);
        release(interp, n as u32);
        interp.release_allocations(&requests.allocations);
        return Err(e);
    }
    // scratch[handles + i] is the ScopedResult of fork i; scratch[handles + n] forkAll:'s Array.
    // 5. Acceptance (B.3 step 4): the plan's grants and leases installed under one write lock —
    //    the acceptance point, the owner's caches flushed —, then every fork joins the scope, its
    //    record holding its ScopedResult, and the lease records name the forks.
    requests.refresh(interp, roots);
    if !requests.is_empty()
        && let Err(refusal) =
            plans::install_requests(interp, heap, process, &mut requests, &reservation, None)
    {
        // Nothing was installed; the allocation leases' credits went back with the refusal.
        drop(reservation);
        release(interp, n as u32);
        return plans::signal_refusal(interp, heap, process, call, refusal.into());
    }
    let lease_indices = reservation.lease_indices().to_vec();
    let Some((word, band, pool)) =
        ledger.with_scope(scope, |r| (Arc::clone(&r.cancel), r.band, r.pool))
    else {
        return Err(VmError::Layout("a scope without its record"));
    };
    let owner = Pid(process.pid);
    let mut accepted = Vec::with_capacity(n);
    for (i, &pid) in pids.iter().enumerate() {
        let handle = interp.scratch[handles + i];
        let Some((idx, position)) = ledger.accept_fork(
            &mut reservation,
            scope,
            ChildInit {
                pid,
                handle,
                requested: Arc::clone(&word),
                hash: 0,
                id: None,
                pool,
                base_priority: band,
                control_principal: owner,
                origin: Pid(process.origin),
                result_mode: ResultMode::Repeated,
                parent: process.child,
                actor: None,
            },
        ) else {
            // The owner runs this primitive, so nothing closes its scope meanwhile.
            return Err(VmError::Layout("a fork refused by its open scope"));
        };
        accepted.push((idx, position));
    }
    if supervised {
        // The scope's one channel, for this fork and every later supervised one (§19.12.12).
        let channel = ledger.channel_of_scope(scope).unwrap_or_else(|| {
            let channel = ledger.open_channel(owner);
            ledger.supervise_scope(scope, channel);
            channel
        });
        for &(idx, _) in &accepted {
            ledger.supervise_child(idx, channel);
        }
    }
    // One default allocation lease per accepted fork (A9.1), each discounted when its child
    // settles.
    if let Some(lease) = child_default.lease() {
        interp.begin_default_group(lease, n as u32, false);
    }
    if !requests.is_empty() {
        let holders = &requests.borrow_holders;
        interp.accept_borrows(
            &process.authority,
            &requests.borrows,
            &mut reservation,
            |j| Holder::Child(accepted[holders[j].0 as usize].0),
        );
        let holders = &requests.allocation_holders;
        interp.accept_allocations(
            &process.authority,
            &requests.allocations,
            &mut reservation,
            |k| Holder::Child(accepted[holders[k].0 as usize].0),
        );
    }
    drop(reservation);
    let symbols = interp.outcome_symbols();
    let (nil, pending) = (
        interp.nil,
        if symbols.pending.is_null() {
            interp.nil
        } else {
            symbols.pending
        },
    );
    let scope_handle = call.receiver(process);
    for (i, &(idx, position)) in accepted.iter().enumerate() {
        let handle = interp.scratch[handles + i];
        interp.bind_handle_child(heap, handle, idx)?;
        rt_set_slot(heap, handle, scoped_result::STATE, pending)?;
        rt_set_slot(heap, handle, scoped_result::OUTCOME, nil)?;
        rt_set_slot(heap, handle, scoped_result::ORIGIN, nil)?;
        rt_set_slot(heap, handle, scoped_result::SCOPE, scope_handle)?;
        rt_set_slot(
            heap,
            handle,
            scoped_result::POSITION,
            small(i64::from(position)),
        )?;
        rt_set_slot(heap, handle, scoped_result::OWNER, small(owner.as_small()))?;
        if all {
            let answer = interp.scratch[handles + n];
            rt_set_slot(heap, answer, i, handle)?;
        }
    }
    // 6. Row 2 of §27.6.10 for each accepted fork, else its materialisation with its leases. An
    //    accepted child that cannot begin still settles (§27.6.7), with a minimal failure, and its
    //    leases return: an application exhaustion for a heap that refused it, and a fault for
    //    anything else, which is reported and ends nobody but the child.
    let plan = call.arg(process, 1);
    let answering = answer_plans::answering(interp, heap, plan);
    interp.scratch.extend([plan, answering]);
    let plan_slot = interp.scratch.len() - 2;
    for (i, &(idx, _)) in accepted.iter().enumerate() {
        let reason = if ledger
            .check(
                InjectionPoint::AfterChildAcceptance,
                AllocationClass::Application,
                FaultOperation::ScopeFork,
            )
            .is_err()
        {
            release(interp, 1);
            Reason::ApplicationExhaustion
        } else {
            // The materialisation spends its credit, or hands it back when it fails.
            let leases = requests.leases_of(i as u32, &lease_indices);
            match interp.materialise_fork(
                heap,
                process,
                scope,
                idx,
                pids[i],
                callables + i,
                takes_authority[i],
                (i as u32, &leases, plan_slot),
                child_default,
            ) {
                Ok(()) => continue,
                Err(error) => interp.reason_not_to_start("a fork of a TaskScope", &error),
            }
        };
        let failed = Settled::Failed(
            Oop::NULL,
            MinimalFailure::new(reason, pids[i].0).with_flag(flags::DETAIL_OMITTED),
        );
        interp.settle_fork_without_running(heap, idx, failed, child_default.lease());
    }
    let answer = if all {
        interp.scratch[handles + n]
    } else {
        interp.scratch[handles]
    };
    ret(answer)
}

impl Interpreter {
    /// Why an accepted child, `what`, that could not start for `error` settles without having run
    /// (§27.6.7): the heap refused it, or it met a fault, which is reported here, for the outcome
    /// holds the reason alone.
    pub(crate) fn reason_not_to_start(&mut self, what: &str, error: &VmError) -> Reason {
        if matches!(error, VmError::Allocation(_) | VmError::AllocFault(_)) {
            return Reason::ApplicationExhaustion;
        }
        let report = format!("{what} could not start: {error}");
        self.in_operating_system(|interp| interp.host_mut().report_unhandled(&report));
        Reason::VmFault
    }

    /// Settles the fork `idx`, whose leases have returned, with `outcome` (D.3;
    /// [`mt_ledger::Ledger::settle_fork`]). `false`, and no effect, for a child that is no fork.
    /// Allocates nothing.
    pub(crate) fn settle_fork(&self, heap: &mut Heap, idx: ChildIdx, outcome: &Settled) -> bool {
        let sched = &self.sched;
        self.ledger
            .settle_fork(
                idx,
                outcome,
                |handle, outcome, origin| self.publish_outcome(heap, handle, outcome, origin),
                |pid| {
                    sched.wake(pid);
                },
                |waiters| sched.wake_all(waiters),
            )
            .is_some()
    }

    /// Settles an accepted fork that never ran (row 2 of §27.6.10, §27.6.7) with `outcome`, a
    /// failure, as one that ran ([`settle_fork`](Self::settle_fork)); its default allocation lease,
    /// never materialised, leaves its group (A9.1).
    fn settle_fork_without_running(
        &mut self,
        heap: &mut Heap,
        idx: ChildIdx,
        outcome: Settled,
        default: Option<mt_authority::DefaultLease>,
    ) {
        self.return_all(Holder::Child(idx));
        if let Some(lease) = default {
            self.end_default_group(lease.region, lease.lease, false);
        }
        self.settle_fork(heap, idx, &outcome);
    }

    /// Materialises an accepted fork (E.3, E.9): its process polls the scope's word as its own,
    /// sticky (E.4), runs in the owner's band and pool, holds the leases its plan granted it
    /// (`plan`: its position, its leases and the scratch slot of the plan, its answer plan or `nil`
    /// in the next one; B.2: its
    /// `AuthorityContext.leases`), starts from the inheritable bindings of the scope's snapshot,
    /// and enters its one-shot callable (`self.scratch[callable_slot]`), with its
    /// `ChildAuthority` — its leases' handles — when the block takes one, and allocates under its
    /// default allocation lease (`default`, A9.1; private allocation when `None`). `owner` stays
    /// rooted. A failure after the credit was marked held hands it back (the child never
    /// existed).
    #[allow(clippy::too_many_arguments)]
    fn materialise_fork(
        &mut self,
        heap: &mut Heap,
        owner: &mut Process,
        scope: ScopeIdx,
        idx: ChildIdx,
        pid: Pid,
        callable_slot: usize,
        with_authority: bool,
        plan: (u32, &[(LeaseIdx, PlanLease)], usize),
        default: ChildDefault,
    ) -> Result<(), VmError> {
        let (position, leases, plan_slot) = plan;
        let ledger = Arc::clone(&self.ledger);
        let Some((word, band, pool)) =
            ledger.with_scope(scope, |r| (Arc::clone(&r.cancel), r.band, r.pool))
        else {
            return Err(VmError::Layout("a fork without its scope"));
        };
        let mut child = match self.new_child_process(heap, owner, pid, Arc::clone(&word), band) {
            Ok(child) => child,
            Err(error) => {
                self.authority.return_tag_credits(1);
                return Err(error);
            }
        };
        child.cancel = Cancellation::sticky(word);
        child.child = Some(idx);
        child.priority = band;
        default.give(&mut child);
        if owner.authority.awaits.is_some() {
            self.select_awaiting(&mut child, true);
        }
        child
            .authority
            .leases
            .extend(leases.iter().map(|&(lease, _)| lease));
        self.credit_materialised(&mut child);
        let mark = self.scratch.len();
        let started = (|| -> Result<(), VmError> {
            if with_authority {
                let mut roots: [&mut dyn Roots; 2] = [&mut *owner, &mut child];
                let authority =
                    self.plan_child_authority(heap, &mut roots, pid, position, leases, plan_slot)?;
                self.scratch.push(authority);
            }
            let bindings = ledger
                .with_scope(scope, |r| r.bindings)
                .unwrap_or(Oop::NULL);
            self.inherit_bindings(heap, &mut child, bindings)?;
            child.stack.push(self.scratch[callable_slot]);
            let mut nargs = 0;
            // §19.12.6: the answer plan that governs the fork, before what its block takes.
            let answering = self.scratch[plan_slot + 1];
            let governed = answering != self.nil;
            if governed {
                child.stack.push(answering);
                nargs += 1;
            }
            if with_authority {
                child.stack.push(self.scratch[mark]);
                nargs += 1;
            }
            self.scratch.truncate(mark);
            if governed {
                self.activate_governed(heap, &mut child, nargs, ChildEntry::Body)
            } else {
                activate_safe_callable_for(self, heap, &mut child, nargs, Some(&mut *owner))
            }
        })();
        self.scratch.truncate(mark);
        if let Err(error) = started {
            if child.tag_credit {
                self.authority.return_tag_credits(1);
            }
            return Err(error);
        }
        // ADR-037 C.4, G (slice WS-Y3): what the child starts with escapes.
        Interpreter::local_escape_process(heap, &mut child);
        self.sched.spawn(Box::new(child), band, pool);
        Ok(())
    }
}

/// `TaskScope >> join` (`scopeJoin`, ADR-018 E.5): the owner only; closes the scope and pushes
/// the masked `StructuredJoin` frame, which waits and delivers (see the module documentation).
pub fn prim_scope_join(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(interp, heap, process, call, "join")? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    interp.ledger.close_scope(scope);
    push_join(interp, process, call, scope);
    Ok(PrimResult::Pushed)
}

/// Pushes the `StructuredJoin` frame over the primitive's receiver and arguments, raising the
/// mask from here to its pop (E.5).
fn push_join(interp: &Interpreter, process: &mut Process, call: &PrimCall, scope: ScopeIdx) {
    let accepts = process.cancel.mask_depth == 0;
    process.cancel.mask_depth += 1;
    process.push_native(
        NativeKind::StructuredJoin {
            scope,
            accepts,
            delivery: JoinDelivery::None,
        },
        Marker::RuntimeCleanup,
        call.arity,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
}

/// `TaskScope >> cancel` (`scopeCancel`, §10.5; ADR-018's amendment "a scope's cancellation by its
/// owner, and the start of a child's body"): the owner only, before the scope has exited. The scope carries the scope-cancellation
/// condition from here on: its unfinished children are requested to cancel, a later fork is
/// accepted and does not begin, and without a failure the scope records that its owner cancelled
/// it. No effect once the outcome is recorded. It transfers no control and answers the scope: the
/// owner's own cancellation state is not touched.
pub fn prim_scope_cancel(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(interp, heap, process, call, "cancel")? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    interp.cancel_structured(scope, CancelSource::Scope);
    ret(call.receiver(process))
}

/// `TaskScope >> keepSettled` (`scopeKeepSettled`, §10.3): the owner only, before the scope has
/// accepted a child. From here on it keeps the handles of its settled children, in the order of
/// settlement, for [`prim_scope_next_settled`]. Answers the scope; `ScopeStateError` and no effect once a
/// child has been accepted, whether or not one has settled.
pub fn prim_scope_keep_settled(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(interp, heap, process, call, "send keepSettled to")? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    if interp.ledger.keep_settled(scope) {
        return ret(call.receiver(process));
    }
    interp.signal_well_known_from_primitive(
        heap,
        process,
        call,
        w::SCOPE_STATE_ERROR,
        "the scope has accepted a child: send keepSettled before the first fork",
    )
}

/// `TaskScope >> nextSettled` (`scopeNextSettled`, §10.3; ADR-018's amendment "the owner waits for the
/// next settled child"): the `ScopedResult` of the next fork that has settled, each once and in the
/// order of settlement; `nil` when every fork so far has been answered. Where forks are unfinished and
/// none is there to be answered the owner parks, as it does for a result: a managed wait with the mask
/// as it is, and the send is executed again when a fork has settled. In a scope with an offer channel
/// it fails into its method body instead, which waits for the offers too (§19.12.12).
///
/// Nothing follows the look that takes a fork: a wait that a cancellation or the handler of an offer
/// ends has taken none.
pub fn prim_scope_next_settled(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let scope = match checked_scope(
        interp,
        heap,
        process,
        call,
        "ask for the next settled child of",
    )? {
        Ok(scope) => scope,
        Err(out) => return Ok(out),
    };
    if interp.sched.slot(Pid(process.pid)).is_none() {
        return Ok(PrimResult::Fail);
    }
    match interp.ledger.next_settled(scope) {
        Some(NextSettled::Answered(handle)) => ret(handle),
        Some(NextSettled::AllAnswered) => ret(interp.nil),
        Some(NextSettled::Unfinished { offers: false }) => {
            Ok(PrimResult::Park(WaitReason::Scope(scope)))
        }
        Some(NextSettled::Unfinished { offers: true }) => Ok(PrimResult::Fail),
        Some(NextSettled::Undeclared) => interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            w::SCOPE_STATE_ERROR,
            "the scope keeps no settled children: send keepSettled before the first fork",
        ),
        None => Err(VmError::Layout("a scope without its record")),
    }
}

/// `TaskScope >> state`, `isCancelled` and `recordedOutcome` (`scopeState`, ADR-018 E.2, §10.9):
/// the owner only, without waiting. `state` is `#open`, `#settling`, `#settled` or `#exited`;
/// `isCancelled` whether the scope carries the scope-cancellation condition (§10.5);
/// `recordedOutcome` the recorded outcome's Symbol, `nil` before the scope has settled. After the
/// exit the last two answer from the outcome the handle keeps: a scope that carried the condition
/// recorded anything but success.
pub fn prim_scope_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let handle = call.receiver(process);
    if !is_task_scope(interp, heap, handle) {
        return Ok(PrimResult::Fail);
    }
    if owner_slot(heap, handle, task_scope::OWNER) != Some(process.pid) {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "only the scope's owner may inspect it",
        );
    }
    let record = scope_index(heap, handle).and_then(|idx| {
        interp
            .ledger
            .with_scope(idx, |r| (r.state(), r.recorded, r.is_cancelled()))
    });
    let selector = call.selector(interp);
    if symbol_is(heap, selector, b"isCancelled") {
        let cancelled = match record {
            Some((_, _, cancelled)) => cancelled,
            None => {
                let recorded = rt_slot(heap, handle, task_scope::RECORDED)?;
                !symbol_is(
                    heap,
                    recorded,
                    RecordedOutcome::Successful.symbol().as_bytes(),
                )
            }
        };
        return ret(interp.boolean(cancelled));
    }
    if symbol_is(heap, selector, b"recordedOutcome") {
        return match record {
            Some((_, Some(recorded), _)) => {
                ret(interp.intern(heap, process, recorded.symbol().as_bytes())?)
            }
            Some((_, None, _)) => ret(interp.nil),
            None => ret(rt_slot(heap, handle, task_scope::RECORDED)?),
        };
    }
    let state = record.map_or(ScopeState::Exited, |(state, _, _)| state);
    ret(interp.intern(heap, process, state.symbol().as_bytes())?)
}

// ---------------------------------------------------------------------------------------------
// The exit frame and the boundary (E.6)
// ---------------------------------------------------------------------------------------------

/// What a scope's exit does once its children have settled (§10.8).
#[derive(Clone, Copy)]
enum ExitAction {
    /// Complete the transfer that reached the frame.
    Complete,
    /// Signal this failure from below the boundary.
    Signal(Oop),
    /// Deliver cancellation.
    Cancel,
}

/// Whether an unwind stops at `frame` (E.6): a boundary. Four kinds — a
/// scope exit frame whose body still runs, the join of a collection or a reduction whose invoker
/// handles an offer above it (§19.12.9; ADR-041 J.3), a transaction's boundary frame while its
/// attempt is open, which keeps `Marker::AbortBoundary` from the entry to the commit or the rollback
/// (ADR-019 B.5, B.7), and an `atomicNested:` layer's boundary frame while its layer is open, which
/// keeps the marker from the layer's entry to its merge or discard (ADR-020 B.2, G.3–G.5; WS-T3.1):
/// `Interpreter::unwind` hands each one the transfer.
fn is_boundary(frame: &mt_process::Frame) -> bool {
    match frame.kind {
        FrameKind::Native(NativeKind::ScopeExit {
            phase: ScopePhase::Body,
            ..
        })
        | FrameKind::Native(NativeKind::StructuredJoin {
            delivery: JoinDelivery::Operation,
            ..
        }) => true,
        FrameKind::Native(
            NativeKind::AtomicBoundary { .. }
            | NativeKind::NestedBoundary { .. }
            | NativeKind::ChildBoundary { .. },
        ) => frame.marker == Marker::AbortBoundary,
        _ => false,
    }
}

/// Where an unwind acts next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextStop {
    /// The `ensure:` or `ifCurtailed:` activation at this index, whose cleanup has not run.
    Cleanup(usize),
    /// The boundary at this index.
    Boundary(usize),
}

/// The innermost cleanup or boundary at or above `floor`, whichever comes first from the top. The walk ends
/// there, so that an unwinding through many cleanups looks at each frame once.
pub(crate) fn next_stop(process: &mut Process, floor: usize) -> Option<NextStop> {
    let top = process.frames.len();
    let mut walk = (floor..top).rev();
    let stop = walk.find_map(|i| {
        let frame = &process.frames[i];
        if frame.marker == (Marker::Unwind { done: false }) {
            Some(NextStop::Cleanup(i))
        } else {
            is_boundary(frame).then_some(NextStop::Boundary(i))
        }
    });
    #[cfg(debug_assertions)]
    {
        process.frames_looked_at += (top.saturating_sub(floor) - walk.len()) as u64;
    }
    #[cfg(debug_assertions)]
    if top <= mt_process::COMPARED_FRAMES {
        // What two walks to `floor` find, of which the answer further up acts.
        let cleanup = process.next_cleanup_above(floor);
        let boundary = (floor..top)
            .rev()
            .find(|&i| is_boundary(&process.frames[i]));
        let expected = match (cleanup, boundary) {
            (cleanup, Some(b)) if cleanup.is_none_or(|i| b > i) => Some(NextStop::Boundary(b)),
            (cleanup, _) => cleanup.map(NextStop::Cleanup),
        };
        assert_eq!(stop, expected, "one walk from the top answers as two do");
    }
    stop
}

impl Interpreter {
    /// Begins the exit protocol of the frame at `index` (E.6), that of a task scope's exit, or the
    /// join of a collection or a reduction which the invoker leaves from the handler of an offer
    /// (§19.12.9; ADR-041 J.3) and which becomes such a frame. The transfer that reached it is
    /// recorded in the frame and the mask raised (the frame's drop hook releases it); the frame is
    /// no longer a boundary.
    ///
    /// Then in this order: the cancellation of the unfinished children has been requested, for a
    /// body that failed or was cancelled, or is requested here, for every other exit from an
    /// operation; the channel closes; the scope closes, which may record its outcome. A child that
    /// waits for an answer is therefore cancelled and its offer withdrawn, where the channel's closing
    /// would abandon the offer and the child fail (§19.12.10).
    ///
    /// The end of a body asks where it begins, not here: a failure in `Interpreter::end_signal` and
    /// `Interpreter::end_unhandled`, the owner's cancellation where it is accepted
    /// ([`cancel_bodies_above`](Self::cancel_bodies_above)). What the unwinding meets on its way here
    /// may wait for a child, a cleanup as the exit of an operation. A failure that took the place of
    /// the owner's cancellation is F with C, so the scope's failure retains the cancellation (§8.9).
    ///
    /// `mark` is that of a cleanup in the frame's place (`Process::cleanup_mark`), taken while the
    /// frames above were there. The exit of an operation keeps it where the body around is ending, by a
    /// failure or by the owner's cancellation: the operation is left on the way, and what the body had
    /// established has ended (§10.8, §5.4, §8.3). A task scope contains the failure of its body, and the
    /// body around it has not failed.
    pub(crate) fn begin_scope_exit(
        &mut self,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
        mark: Marker,
    ) {
        let (scope, operation) = match process.frames[index].kind {
            FrameKind::Native(NativeKind::ScopeExit { scope, .. }) => (scope, false),
            FrameKind::Native(NativeKind::StructuredJoin { scope, .. }) => (scope, true),
            _ => return,
        };
        let ending = matches!(transfer, ExitTransfer::Pending(Pending::Terminate(_)));
        debug_assert!(
            !ending
                || (self.ledger)
                    .with_scope(scope, |r| r.is_cancelled() || r.recorded.is_some())
                    .unwrap_or(true),
            "a body ends whose children nobody has asked: {transfer:?}"
        );
        let accepts = process.cancel.mask_depth == 0;
        process.cancel.mask_depth += 1;
        process.frames[index].kind = FrameKind::Native(NativeKind::ScopeExit {
            scope,
            phase: ScopePhase::Exit { transfer, accepts },
        });
        process.frames[index].marker = if operation && ends_body(mark) {
            mark
        } else {
            Marker::RuntimeCleanup
        };
        // The invoker's exit cancels the operation and nothing else, as an owner its scope.
        if operation && !ending {
            self.cancel_structured(scope, CancelSource::Scope);
        }
        // §19.12.10: a task scope's channel closes with its body, an operation's when it settles. An
        // invocation that reaches its offer point meanwhile finds the channel open and its request
        // set, and ends as cancelled: a closed one would make it fail, and the failure would take the
        // place of the transfer that leaves.
        if !operation {
            self.close_scope_channel(scope);
        }
        self.ledger.close_scope(scope);
    }

    /// A failure that nobody has handled begins to unwind from the top of the stack and ends the body
    /// of the first task scope that it leaves. The cancellation of the scope's unfinished children is
    /// requested here, before anything on the way runs that may wait for one to end. The scopes around
    /// it are not asked, for a handler between may take the `ScopeFailure` (§10.8; E.6). Every collection
    /// and reduction on the way, whose offer a handler that is left has handled, is left for certain, and
    /// its invocations are asked as well (§19.12.9; J.3).
    pub(crate) fn cancel_failing_body(&self, process: &Process) {
        for frame in process.frames.iter().rev() {
            match frame.kind {
                FrameKind::Native(NativeKind::ScopeExit {
                    scope,
                    phase: ScopePhase::Body,
                }) => {
                    self.cancel_structured(scope, CancelSource::Body { cancelled: false });
                    return;
                }
                FrameKind::Native(NativeKind::StructuredJoin {
                    scope,
                    delivery: JoinDelivery::Operation,
                    ..
                }) => {
                    self.cancel_structured(scope, CancelSource::Scope);
                }
                // What leaves a transaction is another signal, outside it (§18.2).
                _ if frame.marker == Marker::AbortBoundary => return,
                _ => {}
            }
        }
    }

    /// The cancellation of `process` ends the body of every task scope that its transfer leaves:
    /// those whose exit frame lies at or above `floor`, which is 0 but for a cancellation that ends
    /// one cleanup only (§8.4). Nobody can stop it, so the unfinished children of all of them are
    /// asked to end where it begins (§8.6, §10.8), and a cleanup of an inner body may wait for the
    /// children of an outer one. So are those of a collection or a reduction, if the cancellation is
    /// accepted while its invoker handles an offer (§19.12.9; J.3); while the invoker waits, the
    /// join asks them (E.5). A scope that a cleanup opens later is not concerned (§8.4).
    pub(crate) fn cancel_bodies_above(&self, process: &Process, floor: usize) {
        for frame in process.frames.get(floor..).into_iter().flatten() {
            if let FrameKind::Native(
                NativeKind::ScopeExit {
                    scope,
                    phase: ScopePhase::Body,
                }
                | NativeKind::StructuredJoin {
                    scope,
                    delivery: JoinDelivery::Operation,
                    ..
                },
            ) = frame.kind
            {
                self.cancel_structured(scope, CancelSource::Body { cancelled: true });
            }
        }
    }

    /// Whether `exception` is an `Error` (the boundary of E.6 stops handler search for errors
    /// only; `Notification` and `Warning` pass it with their ordinary semantics). A class test
    /// that runs no application method, `isResumable` included: also what decides a
    /// `TransactionFailure`'s `origin` at an abort boundary (ADR-019 L.6; §19.11.5).
    pub fn is_error(&self, heap: &Heap, exception: Oop) -> bool {
        self.is_kind_of_global(heap, exception, "Error")
    }

    /// Steps a scope's exit frame (E.6): while the body ran, its return begins the exit; during
    /// the exit, the frame accepts the owner's cancellation as a join does, waits until the scope
    /// has settled and then finishes the exit.
    pub(crate) fn step_scope_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        phase: ScopePhase,
    ) -> Step {
        let accepts = match phase {
            ScopePhase::Body => {
                // The block returned: its value is on the frame's operand stack.
                self.begin_scope_exit(process, index, ExitTransfer::Normal, Marker::RuntimeCleanup);
                return Step::Continue;
            }
            ScopePhase::Exit { accepts, .. } => accepts,
        };
        match self.await_settled(heap, process, scope, accepts, None) {
            Ok(c_now) => self.finish_scope_exit(heap, process, index, scope, c_now),
            Err(step) => step,
        }
    }

    /// The wait of a join or an exit (E.5): accepts the owner's cancellation as C when the owner
    /// was unmasked as the wait began (`accepts`) — incorporated into the record while the scope
    /// settles, or this observation's alone once its outcome is recorded (`Ok(true)`) — and parks
    /// until the scope has settled, after `#scopeJoinParked`. `Ok(c_now)` once settled. The wait of
    /// the join whose frame is at `join` is a delivery point for the children's offers (§19.12.12),
    /// that of an exit is none (§19.12.9).
    fn await_settled(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        accepts: bool,
        join: Option<usize>,
    ) -> Result<bool, Step> {
        let mut c_now = false;
        let accepted = accepts && process.cancel.is_requested() && process.cancel.accept_in_join();
        if accepted {
            // §8.3, §8.9: the owner's own transfer begins here; the settlement is its first part.
            process.begin_cancellation();
            c_now = !self.cancel_structured(scope, CancelSource::OwnerAccepted);
            self.cancel_bodies_above(process, 0);
        }
        if let Some(step) = self.resume_join_hold(process, accepted) {
            return Err(step);
        }
        let ledger = Arc::clone(&self.ledger);
        match ledger.scope_state(scope) {
            Some(ScopeState::Settled) => return Ok(c_now),
            None => return Err(Step::Error(VmError::Layout("a join without its scope"))),
            Some(_) => {}
        }
        if let Some(index) = join
            && let Some(step) = self.deliver_from_join(heap, process, index, scope)
        {
            return Err(step);
        }
        if let Some(step) = self.frame_checkpoint(heap, process, "scopeJoinParked") {
            return Err(step);
        }
        if ledger.push_scope_waiter(scope, Pid(process.pid)) {
            return Err(Step::Parked(WaitReason::Scope(scope)));
        }
        // Settled between the check and the registration.
        Ok(c_now)
    }

    /// A join's or an exit's step after a park at a checkpoint hold — `#scopeJoinParked`, held by
    /// a script (ADR-011 A.1, B.4; ADR-018 E.5; slice WS-K29): the step looks at the scope before
    /// it would arrive at the checkpoint again, so a wake that is not the release would end the
    /// hold once the scope has settled, its hold-list entry left behind. The owner's cancellation,
    /// `accepted` in the join, ends the hold: its entry is withdrawn
    /// (`Scheduler::withdraw_checkpoint_waits`), and should the step arrive at the checkpoint
    /// again, it is held there again. Any other wake finds the hold standing and parks there
    /// again, as a held settlement does since WS-K28 (`Scheduler::holds_at_checkpoint`); a release
    /// between the look and the park is that park's `WokenMeanwhile`. Since slice WS-WK the
    /// executor makes that look for every held process before its step (`Executor::waits_on`), so
    /// what is left to this one is a request the join does not accept. Nothing without a
    /// checkpoint park, and without a script the look is one load.
    pub(crate) fn resume_join_hold(&self, process: &mut Process, accepted: bool) -> Option<Step> {
        let Some(WaitReason::Checkpoint(id)) = process.last_wait else {
            return None;
        };
        let pid = Pid(process.pid);
        if !self.sched.holds_at_checkpoint(pid, id) {
            // Released, or no hold (an `await:` before the join): the step goes on.
            process.last_wait = None;
            return None;
        }
        if accepted {
            process.last_wait = None;
            self.sched.withdraw_checkpoint_waits(pid);
            return None;
        }
        Some(Step::Parked(WaitReason::Checkpoint(id)))
    }

    /// Finishes a scope's exit (E.6, §10.8) once its children have settled: decides the exit's
    /// outcome from the transfer and the undelivered recorded outcome, allocates what it
    /// delivers, copies the recorded outcome into the `TaskScope`, frees the record, pops the
    /// frame and completes, replaces or delivers. The symbols of the scope's last states come
    /// first: making one may collect, so the transfer is read from the frame and the failure
    /// allocated after them, and nothing allocates between the failure and its signal.
    ///
    /// The exit from a collection or a reduction (§19.12.9; ADR-041 J.3) ends the same way, with the
    /// authority of its plan returned and its endpoints disposed of first (§11.9.8): the handler's
    /// transfer completes unless the operation has failed, whose failure then replaces it. An error
    /// that leaves the handler is a transfer like the others, not a failure of the operation.
    fn finish_scope_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        c_now: bool,
    ) -> Step {
        let ledger = Arc::clone(&self.ledger);
        let Some((recorded, kind)) = ledger.with_scope(scope, |r| (r.recorded, r.kind)) else {
            return Step::Error(VmError::Layout("a scope exit without its scope"));
        };
        let recorded = recorded.unwrap_or(RecordedOutcome::Failed);
        if kind != ScopeKind::Forks {
            // Before the outcome becomes visible, as in `deliver_structured`.
            self.end_operation_plan(scope);
            self.dispose_endpoints(heap, process, scope);
        }
        // The record's last words into the handle, below; on the scratch list over the failure's
        // allocation.
        let mark = self.scratch.len();
        for name in [ScopeState::Exited.symbol(), recorded.symbol()] {
            match self.intern(heap, process, name.as_bytes()) {
                Ok(symbol) => self.scratch.push(symbol),
                Err(e) => {
                    self.scratch.truncate(mark);
                    return Step::Error(e);
                }
            }
        }
        let FrameKind::Native(NativeKind::ScopeExit {
            phase: ScopePhase::Exit { transfer, .. },
            ..
        }) = process.frames[index].kind
        else {
            self.scratch.truncate(mark);
            return Step::Error(VmError::Layout("a scope exit without its frame"));
        };
        let Some((delivered, delivered_failure, aggregate_c, accepted)) =
            ledger.with_scope(scope, |r| {
                (
                    r.delivered,
                    r.delivered_failure,
                    r.aggregate.cancellation.any(),
                    r.observed_acceptance(),
                )
            })
        else {
            self.scratch.truncate(mark);
            return Step::Error(VmError::Layout("a scope exit without its scope"));
        };
        let undelivered = (!delivered).then_some(recorded);
        let body_failure = match transfer {
            ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(failed)))
                if kind == ScopeKind::Forks =>
            {
                Some(failed)
            }
            _ => None,
        };
        // The owner's own cancellation is delivered whatever the scope recorded: one its owner
        // had cancelled contains that cancellation and no other (§10.5, §10.8).
        let cancelled = c_now
            || accepted
            || matches!(
                transfer,
                ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled))
            );
        let failed_children = undelivered == Some(RecordedOutcome::Failed);
        let incorporate = cancelled || aggregate_c;
        let action = if let Some(failed) = body_failure {
            let b = failed.exception;
            if !delivered_failure.is_null() && b == delivered_failure {
                // The failure the scope's own join delivered escaped the body: not duplicated
                // as a body failure and a second copy of the aggregate (§10.8). It is the scope's
                // failure, which has no offer of its own.
                Ok(ExitAction::Signal(b))
            } else {
                self.keep_lapsed_offer(heap, process, failed);
                self.scratch.push(b);
                let body = self.describe_failure_of_body(heap, process, failed);
                let b = self.scratch.pop().unwrap_or(b);
                body.and_then(|body| {
                    let of_body = (b, body);
                    self.structured_failure(
                        heap,
                        process,
                        scope,
                        of_body,
                        failed_children,
                        incorporate,
                    )
                })
                .map(ExitAction::Signal)
            }
        } else if failed_children {
            let no_body = (Oop::NULL, self.nil);
            self.structured_failure(heap, process, scope, no_body, true, incorporate)
                .map(ExitAction::Signal)
        } else if cancelled || undelivered == Some(RecordedOutcome::Cancelled) {
            Ok(ExitAction::Cancel)
        } else {
            Ok(ExitAction::Complete)
        };
        let (exited, recorded_symbol) = (self.scratch[mark], self.scratch[mark + 1]);
        self.scratch.truncate(mark);
        let action = match action {
            Ok(action) => action,
            Err(e) => return Step::Error(e),
        };
        // No allocation from here to the signal.
        let handle = ledger.with_scope(scope, |r| r.handle).unwrap_or(Oop::NULL);
        if handle.is_reference() {
            let nil = self.nil;
            let delivered_now = delivered || undelivered.is_some();
            let delivered_now = self.boolean(delivered_now);
            for (slot, value) in [
                (task_scope::SCOPE, nil),
                (task_scope::STATE, exited),
                (task_scope::RECORDED, recorded_symbol),
                (task_scope::DELIVERED, delivered_now),
            ] {
                if let Err(e) = rt_set_slot(heap, handle, slot, value) {
                    return Step::Error(e);
                }
            }
        }
        if let Some(credits) = ledger.free_scope(scope) {
            self.authority.return_tag_credits(credits);
        }
        if ends_body(process.frames[index].marker) {
            return self.go_on_ending(heap, process, index, action, transfer);
        }
        match (action, transfer) {
            (ExitAction::Complete, ExitTransfer::Normal) => {
                let value = process
                    .stack
                    .last()
                    .copied()
                    .filter(|_| process.stack.len() > process.frames[index].operand_base())
                    .unwrap_or(self.nil);
                self.return_from_top(heap, process, value)
            }
            (ExitAction::Complete, ExitTransfer::Pending(pending)) => {
                pop_frame(process);
                self.unwind(heap, process, pending)
            }
            (ExitAction::Cancel, _) => {
                pop_frame(process);
                self.unwind(heap, process, Pending::Terminate(Termination::Cancelled))
            }
            (ExitAction::Signal(failure), _) => {
                pop_frame(process);
                self.signal_failure(heap, process, failure)
            }
        }
    }

    /// The exit of an operation at `index` is over, which the end of the body around has left on its
    /// way ([`begin_scope_exit`](Self::begin_scope_exit)). The frame becomes that of a cleanup which
    /// has ended and hands its mark on, as `Interpreter::end_cleanup` leaves one. A failure that the
    /// exit delivers takes the outcome's place and does not undo the end of the body: it is signalled
    /// above the frame, where no handler and no restart of the body is found (§10.8, §5.4, §8.9). A
    /// failure that was leaving stands where the owner's cancellation is accepted meanwhile (§8.9: "An
    /// established failure takes precedence").
    fn go_on_ending(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        action: ExitAction,
        transfer: ExitTransfer,
    ) -> Step {
        let failing = |failure: Oop| Pending::Terminate(Termination::Unhandled(failure.into()));
        let pending = match (action, transfer) {
            (ExitAction::Signal(failure), _) => failing(failure),
            (ExitAction::Complete, ExitTransfer::Pending(pending))
            | (
                ExitAction::Cancel,
                ExitTransfer::Pending(pending @ Pending::Terminate(Termination::Unhandled(_))),
            ) => pending,
            (ExitAction::Cancel, _) => Pending::Terminate(Termination::Cancelled),
            (ExitAction::Complete, ExitTransfer::Normal) => {
                return Step::Error(VmError::Layout("a body that ends without a transfer"));
            }
        };
        let frame = &mut process.frames[index];
        frame.kind = FrameKind::Native(NativeKind::UnwindContinue(pending));
        if process.cancel.is_under_way() {
            frame.marker = Marker::CancellationCleanup;
        }
        let operands = frame.operand_base();
        process.stack.truncate(operands);
        match action {
            ExitAction::Signal(failure) => self.signal_existing(
                heap,
                process,
                failure,
                mt_process::FaultCompletion::PushValue,
            ),
            _ => self.unwind(heap, process, pending),
        }
    }
}

/// Whether `mark` is that of a cleanup which the end of a body runs, by a failure or by the owner's
/// cancellation (`Process::cleanup_mark`).
fn ends_body(mark: Marker) -> bool {
    matches!(mark, Marker::CancellationCleanup | Marker::FailureCleanup)
}

/// How a transfer collection's handoff went (F.5).
enum Handoff {
    /// The units are the invoker's; the result collection is the record's `results`.
    Done,
    /// Held at a checkpoint: the join parks there.
    Held(Step),
    /// The handoff could not be prepared: an operation-level failure was recorded.
    Failed,
}

/// Pops the native frame on top and drops its receiver and arguments (its drop hook runs).
fn pop_frame(process: &mut Process) {
    if let Some(frame) = process.pop_frame() {
        process.stack.truncate(frame.receiver_slot());
    }
}

// ---------------------------------------------------------------------------------------------
// Joins and delivery (E.5, D.5, F.4)
// ---------------------------------------------------------------------------------------------

impl Interpreter {
    /// Steps a `StructuredJoin` frame (E.5): a collection's arrives at `#collectionAdmitted` on
    /// its first step; every step accepts the owner's cancellation as C when the owner was
    /// unmasked as the join began, parks until the operation has settled, and then delivers. An
    /// offer of a child met on the way is handled above the frame (`delivery`), which is stepped
    /// again when the handler has returned (§19.12.9).
    pub(crate) fn step_structured_join(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        accepts: bool,
        delivery: JoinDelivery,
    ) -> Step {
        if delivery != JoinDelivery::None {
            self.resume_join_after_delivery(process, index, scope, accepts);
        }
        let ledger = Arc::clone(&self.ledger);
        let Some((kind, arrived)) = ledger.with_scope(scope, |r| (r.kind, r.arrived)) else {
            return Step::Error(VmError::Layout("a join without its scope"));
        };
        if kind != ScopeKind::Forks && !arrived {
            // The arrival after the collection's acceptance (I), once: a hold here parks the
            // join, never re-executes the admission.
            if let Some(step) = self.frame_checkpoint(heap, process, "collectionAdmitted") {
                return step;
            }
            ledger.with_scope_mut(scope, |r| r.arrived = true);
        }
        // ADR-020 D.1 (slice WS-F4.1): a transactional operation's join is its owner's acceptor.
        if ledger.with_scope(scope, |r| r.transactional) == Some(true) {
            return self.run_acceptor(heap, process, index, scope, accepts);
        }
        match self.await_settled(heap, process, scope, accepts, Some(index)) {
            Ok(c_now) => self.deliver_structured(heap, process, index, scope, kind, c_now),
            Err(step) => step,
        }
    }

    /// Delivers a settled operation's outcome from its join frame at `index` (E.5, §8.9, §10.7,
    /// §11.6, §12.7): a recorded failure as a fresh failure over the recorded entries (the
    /// cancellation incorporated), signalled to the owner's handlers unless its own cancellation is
    /// under way ([`signal_failure`](Self::signal_failure)), a recorded cancellation — or any other
    /// outcome observed with a cancellation of the owner this join accepted — as outcome-mediated
    /// cancellation (§8.8), a success as the operation's answer. A task scope its owner cancelled
    /// answers as a successful one: that cancellation is contained in the scope (§8.9, §10.5,
    /// §10.7). A task scope's outcome is marked delivered and stays for repeated joins; a
    /// collection's record is freed.
    pub(crate) fn deliver_structured(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        kind: ScopeKind,
        c_now: bool,
    ) -> Step {
        let ledger = Arc::clone(&self.ledger);
        let Some((recorded, aggregate_c, accepted)) = ledger.with_scope(scope, |r| {
            (
                r.recorded,
                r.aggregate.cancellation.any(),
                r.observed_acceptance(),
            )
        }) else {
            return Step::Error(VmError::Layout("a delivery without its scope"));
        };
        let mut recorded = recorded.unwrap_or(RecordedOutcome::Failed);
        // Only an exit cancels a collection or a reduction so (J.3), and no exit comes back.
        debug_assert!(
            kind == ScopeKind::Forks || recorded != RecordedOutcome::CancelledByOwner,
            "the join of an operation that its invoker has left"
        );
        // Authority returns before the outcome becomes visible (D.3): the operation's own grants,
        // a sequential lending's record, and the leases of positions that never started
        // (§4.16.2) — for a transfer collection before its handoff, which allocates in the
        // invoker's selected region: a grant of the operation's plan over it has returned by then
        // (§11.9.9). Idempotent, for a handoff that re-steps.
        self.end_operation_plan(scope);
        // A transfer collection (F.5, §11.9.3–11.9.4): after every callback succeeded, the
        // handoff; otherwise — or once it cannot be prepared — every endpoint is abandoned and
        // every escrowed unit discarded before the outcome is delivered.
        if kind == ScopeKind::CollectTransfer {
            if recorded == RecordedOutcome::Successful && !c_now {
                match self.transfer_handoff(heap, process, scope) {
                    Ok(Handoff::Done) => {}
                    Ok(Handoff::Held(step)) => return step,
                    Ok(Handoff::Failed) => recorded = RecordedOutcome::Failed,
                    Err(e) => return Step::Error(e),
                }
            }
            if recorded != RecordedOutcome::Successful || c_now {
                self.dispose_endpoints(heap, process, scope);
            }
        }
        match (recorded, c_now || accepted) {
            (RecordedOutcome::Failed, _) => {
                let failure = match self.structured_failure(
                    heap,
                    process,
                    scope,
                    (Oop::NULL, self.nil),
                    true,
                    aggregate_c || c_now,
                ) {
                    Ok(failure) => failure,
                    Err(e) => return Step::Error(e),
                };
                ledger.with_scope_mut(scope, |r| {
                    r.delivered = true;
                    r.delivered_failure = failure;
                });
                self.mark_scope_delivered(heap, scope);
                self.release_operation(scope, kind);
                pop_frame(process);
                self.signal_failure(heap, process, failure)
            }
            (RecordedOutcome::Cancelled, _)
            | (RecordedOutcome::Successful | RecordedOutcome::CancelledByOwner, true) => {
                ledger.with_scope_mut(scope, |r| r.delivered = true);
                self.mark_scope_delivered(heap, scope);
                self.release_operation(scope, kind);
                pop_frame(process);
                self.unwind(heap, process, Pending::Terminate(Termination::Cancelled))
            }
            (RecordedOutcome::Successful | RecordedOutcome::CancelledByOwner, false) => {
                let answer = match self.successful_answer(heap, process, index, scope, kind) {
                    Ok(answer) => answer,
                    Err(e) => return Step::Error(e),
                };
                ledger.with_scope_mut(scope, |r| r.delivered = true);
                self.mark_scope_delivered(heap, scope);
                self.release_operation(scope, kind);
                self.return_from_top(heap, process, answer)
            }
        }
    }

    /// The handoff of a transfer collection whose callbacks all succeeded (F.5, §11.9.3): row 4
    /// of §27.6.10 (`DuringTransferCollectionAssembly`, `Application`, `CollectionHandoff`)
    /// before the result collection is allocated — in the invoker's selected allocation domain,
    /// which the admission examined (§11.9.9: a region of its own, or its default) and which can
    /// refuse now only if its state has changed since —,
    /// `#collectionHandoffBeforeAcceptance`, then in one world stop every unit leaves escrow for
    /// the invoking domain, every endpoint becomes `Claimed` and the roots are installed in input
    /// order, all or none; `#collectionHandoffAccepted` follows, and a hold there re-steps into
    /// the accepted handoff. A collection that cannot be prepared is an operation-level failure
    /// (`#resultAssemblyExhaustion`).
    fn transfer_handoff(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
    ) -> Result<Handoff, VmError> {
        let ledger = Arc::clone(&self.ledger);
        let (handed_off, count) = ledger
            .with_scope(scope, |r| (r.handed_off, r.count))
            .ok_or(VmError::Layout("a handoff without its scope"))?;
        if !handed_off {
            let collection = if ledger
                .check(
                    InjectionPoint::DuringTransferCollectionAssembly,
                    AllocationClass::Application,
                    FaultOperation::CollectionHandoff,
                )
                .is_ok()
            {
                match self.new_array(heap, process, count as usize) {
                    Ok(collection) => Some(collection),
                    Err(VmError::Allocation(_) | VmError::AllocFault(_)) => None,
                    Err(e) => return Err(e),
                }
            } else {
                None
            };
            let Some(collection) = collection else {
                self.fail_assembly(process, scope);
                return Ok(Handoff::Failed);
            };
            let mark = self.scratch.len();
            self.scratch.push(collection);
            if let Some(step) =
                self.frame_checkpoint(heap, process, "collectionHandoffBeforeAcceptance")
            {
                self.scratch.truncate(mark);
                return Ok(Handoff::Held(step));
            }
            let recipient = Principal::of(&process.authority).domain();
            let endpoints = ledger
                .with_scope(scope, |r| r.endpoints.clone())
                .unwrap_or_default();
            // §11.9.3: what `regionAt:` answers from, before the acceptance. Without one it names regions that
            // are not the invoker's.
            let collection = self.scratch[mark];
            let noted = self.note_regions(heap, process, collection, recipient, &endpoints);
            match noted {
                Ok(collection) => self.scratch[mark] = collection,
                Err(VmError::Allocation(_) | VmError::AllocFault(_)) => {
                    self.scratch.truncate(mark);
                    self.fail_assembly(process, scope);
                    return Ok(Handoff::Failed);
                }
                Err(e) => return Err(e),
            }
            let accepted = {
                let mut stop = self.stop_world(heap, process);
                let heap: &mut Heap = &mut stop;
                // All or none: every endpoint holds its escrowed unit before anything moves.
                let units: Option<Vec<(RegionId, UnitId)>> = endpoints
                    .iter()
                    .map(|&ep| {
                        ledger
                            .with_endpoint(ep, |r| match (r.state(), r.region, r.unit) {
                                (EndpointState::Ready, Some(region), Some(unit)) => {
                                    Some((RegionId(region), UnitId(unit)))
                                }
                                _ => None,
                            })
                            .flatten()
                    })
                    .collect();
                match units {
                    Some(units) if units.len() == count as usize => {
                        let collection = self.scratch[mark];
                        for (i, (&ep, (region, unit))) in endpoints.iter().zip(units).enumerate() {
                            let claimed = self.authority.claim_escrow(region, unit, recipient);
                            debug_assert!(claimed.is_ok(), "checked inside the same stop");
                            let mut root = Oop::NULL;
                            ledger.with_endpoint_mut(ep, |r| {
                                r.state.store(
                                    EndpointState::Claimed as u8,
                                    std::sync::atomic::Ordering::Release,
                                );
                                root = r.root;
                                r.root = Oop::NULL;
                            });
                            rt_set_slot(heap, collection, i, root)?;
                        }
                        true
                    }
                    _ => false,
                }
            };
            let collection = self.scratch[mark];
            self.scratch.truncate(mark);
            if !accepted {
                self.fail_assembly(process, scope);
                return Ok(Handoff::Failed);
            }
            // The units' regions belong to the invoker now: its caches and the parked ones'
            // learn it (ADR-015 H4); the claimed endpoints' records go, their producers settled.
            process.authority.flush();
            mt_authority::Quiescer::quiesce(&*self.sched, &[recipient]);
            for &ep in endpoints.iter() {
                ledger.free_endpoint(ep);
            }
            ledger.with_scope_mut(scope, |r| {
                r.results = collection;
                r.handed_off = true;
                r.endpoints = Arc::default();
            });
        }
        if let Some(step) = self.frame_checkpoint(heap, process, "collectionHandoffAccepted") {
            return Ok(Handoff::Held(step));
        }
        Ok(Handoff::Done)
    }

    /// Notes for `collection`, the result of a handoff to `recipient`, the region of each position
    /// (`World::handed_off`), and answers its current oop: a GC point.
    fn note_regions(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        collection: Oop,
        recipient: Domain,
        endpoints: &[mt_core::EndpointIdx],
    ) -> Result<Oop, VmError> {
        let region = |&ep| {
            (self.ledger.with_endpoint(ep, |r| r.region).flatten()).map_or(RegionId(0), RegionId)
        };
        let regions = Arc::new(handed_off::Regions {
            recipient,
            regions: endpoints.iter().map(region).collect(),
        });
        self.record_weakly(
            heap,
            process,
            collection,
            |interp, collection| {
                (interp.world.handed_off).insert(&interp.shared_heap, collection, &regions)
            },
            |interp, table| (interp.world.handed_off).replace(&interp.shared_heap, table),
        )
    }

    /// Records that the result of `scope` could not be put together (`#resultAssemblyExhaustion`).
    fn fail_assembly(&self, process: &Process, scope: ScopeIdx) {
        self.ledger.fail_operation(
            scope,
            FailureEntry {
                minimal: MinimalFailure::new(Reason::ResultAssemblyExhaustion, process.pid)
                    .with_flag(flags::DETAIL_OMITTED),
                description: Oop::NULL,
            },
        );
    }

    /// The disposition of a transfer collection that delivers no result (§11.9.4, F.5): every
    /// endpoint is abandoned, every escrowed unit goes to managed discard (§4.20.1), the records
    /// are freed — before the outcome is delivered. Also the fatal owner's (D.6).
    fn dispose_endpoints(&mut self, heap: &mut Heap, process: &mut Process, scope: ScopeIdx) {
        let ledger = Arc::clone(&self.ledger);
        let endpoints = ledger
            .with_scope_mut(scope, |r| std::mem::take(&mut r.endpoints))
            .unwrap_or_default();
        let mut discarded = false;
        for &ep in endpoints.iter() {
            let ready = ledger
                .with_endpoint_mut(ep, |r| {
                    let state = r.state();
                    let ready = (state == EndpointState::Ready)
                        .then_some(r.region.zip(r.unit))
                        .flatten();
                    if matches!(state, EndpointState::Pending | EndpointState::Ready) {
                        r.state.store(
                            EndpointState::Abandoned as u8,
                            std::sync::atomic::Ordering::Release,
                        );
                    }
                    r.root = Oop::NULL;
                    ready
                })
                .flatten();
            if let Some((region, unit)) = ready
                && self
                    .authority
                    .discard(RegionId(region), UnitId(unit))
                    .is_ok()
            {
                ledger.note_discarded_unit();
                discarded = true;
            }
            ledger.free_endpoint(ep);
        }
        if discarded {
            self.quiesce(heap, process, &[mt_authority::Domain::Escrow]);
        }
    }

    /// The answer of a successful operation (§10.7, §11.4, §11.6, §12.2–12.4): the scope for a
    /// join, the result Array of `parallelCollect:`, the receiver of `parallelDo:`, the root's
    /// result of a reduction. Read after every allocation of the delivery: nothing allocates
    /// between this and the frame's pop.
    fn successful_answer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        kind: ScopeKind,
    ) -> Result<Oop, VmError> {
        let ledger = Arc::clone(&self.ledger);
        let (results, receiver, count) = ledger
            .with_scope(scope, |r| (r.results, r.receiver, r.count))
            .ok_or(VmError::Layout("a delivery without its scope"))?;
        Ok(match kind {
            // The join's receiver is the scope.
            ScopeKind::Forks => process.frames[index].receiver,
            ScopeKind::Collect | ScopeKind::CollectTransfer => results,
            ScopeKind::Do => receiver,
            ScopeKind::FixedTree | ScopeKind::Associative => {
                rt_slot(heap, results, count.saturating_sub(1) as usize)?
            }
        })
    }

    /// Marks a task scope's outcome delivered in its handle (§10.7).
    fn mark_scope_delivered(&self, heap: &mut Heap, scope: ScopeIdx) {
        if let Some(handle) = self.ledger.with_scope(scope, |r| r.handle)
            && handle.is_reference()
        {
            let truth = self.true_object;
            let _ = rt_set_slot(heap, handle, task_scope::DELIVERED, truth);
        }
    }

    /// A collection's or reduction's record is freed once its outcome is delivered (one-shot,
    /// §11.6); a task scope's stays until its exit.
    fn release_operation(&self, scope: ScopeIdx, kind: ScopeKind) {
        if kind != ScopeKind::Forks {
            self.end_operation_plan(scope);
            if let Some(credits) = self.ledger.free_scope(scope) {
                self.authority.return_tag_credits(credits);
            }
        }
    }

    /// The end of a collection's or reduction's plan (ADR-018 B.6, B.7; §4.16.2), once every
    /// position has settled and before its outcome becomes visible, or before a fatal owner's
    /// record is freed (D.6): the grants the operation holds itself return, a sequential
    /// lending's active grant returns and its record is freed, and the positions that never
    /// started return their leases. Idempotent; allocation-free.
    pub(crate) fn end_operation_plan(&self, scope: ScopeIdx) {
        let ended = self.ledger.with_scope_mut(scope, |r| {
            let stride = r.lease_stride;
            r.lease_stride = 0;
            r.position_leases = Arc::default();
            (
                std::mem::take(&mut r.operation_leases),
                stride,
                r.count,
                r.default_allocation.take(),
                r.transactional,
            )
        });
        let Some((operation, stride, count, default, transactional)) = ended else {
            return;
        };
        // The positions' default allocation leases leave their group (ADR-018 A9.1): every
        // position has settled.
        if let Some(default) = default {
            let region = mt_authority::RegionId(default.region);
            self.end_default_group(region, default.lease, transactional);
        }
        for &lease in operation.iter() {
            self.return_lease(lease);
        }
        if let Some(lending) = self.world.take_sequential(scope) {
            self.end_sequential(lending);
        }
        if stride > 0 {
            for position in 0..count {
                let started = self.ledger.with_scope(scope, |r| {
                    r.position_state(position)
                        .is_some_and(|s| !matches!(s, PositionState::Cancelled))
                });
                if started != Some(true) {
                    self.return_all(Holder::Invocation(scope, position));
                }
            }
        }
    }

    /// The failure a structured operation delivers (D.5): a fresh instance of its failure class
    /// with the retained child failures by position (when `children`; a task scope reuses its
    /// recorded failures Array, so repeated deliveries share it, §10.7), the operation-level
    /// failures apart, the omitted count, the incorporated cancellation and, of a body that failed
    /// (§10.8), its error as the cause and what [`Self::describe_failure_of_body`] has answered. Row 7 of §27.6.10 (`DuringAggregateConstruction`, `Reporting`,
    /// `AggregateBuild`) — or a heap that cannot allocate it — delivers the operation's
    /// preallocated minimal failure instead, explicitly truncated, and every later delivery of
    /// the outcome delivers it again.
    fn structured_failure(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        (cause, body): (Oop, Oop),
        children: bool,
        cancellation: bool,
    ) -> Result<Oop, VmError> {
        let ledger = Arc::clone(&self.ledger);
        let (mut cause, mut body) = (cause, body);
        let fallback = ledger.with_scope(scope, |r| r.fallback).unwrap_or(true);
        if !fallback
            && ledger
                .check(
                    InjectionPoint::DuringAggregateConstruction,
                    AllocationClass::Reporting,
                    FaultOperation::AggregateBuild,
                )
                .is_ok()
        {
            let mark = self.scratch.len();
            self.scratch.extend([cause, body]);
            let built = self.build_failure(heap, process, scope, mark, children, cancellation);
            // The minimal failure below carries them too, after what the attempt collected.
            (cause, body) = (self.scratch[mark], self.scratch[mark + 1]);
            self.scratch.truncate(mark);
            match built {
                Ok(failure) => return Ok(failure),
                Err(VmError::Allocation(_)) => {}
                Err(e) => return Err(e),
            }
        }
        // Row 7: the minimal failure preallocated at admission (no allocation from here),
        // carrying the preallocated cancellation description when this delivery incorporates a
        // cancellation (§8.9: failure over cancellation, the cancellation retained).
        let (minimal, minimal_cancellation, total) = ledger
            .with_scope_mut(scope, |r| {
                r.fallback = true;
                let total = r.aggregate.failures().len() as u64
                    + u64::from(r.aggregate.omitted)
                    + r.aggregate.operation_failures().len() as u64
                    + u64::from(r.aggregate.omitted_operation);
                (r.minimal_failure, r.minimal_cancellation, total)
            })
            .ok_or(VmError::Layout("a delivery without its scope"))?;
        if !minimal.is_reference() {
            return Err(VmError::Layout(
                "a structured operation without its minimal failure",
            ));
        }
        let cause = if cause.is_null() { self.nil } else { cause };
        rt_set_slot(
            heap,
            minimal,
            structured_failure::OMITTED,
            small(total.min(i64::MAX as u64) as i64),
        )?;
        rt_set_slot(heap, minimal, structured_failure::CAUSE, cause)?;
        let truth = self.true_object;
        rt_set_slot(heap, minimal, structured_failure::TRUNCATED, truth)?;
        let retained = if cancellation && minimal_cancellation.is_reference() {
            minimal_cancellation
        } else {
            self.nil
        };
        rt_set_slot(heap, minimal, structured_failure::CANCELLATION, retained)?;
        rt_set_slot(heap, minimal, structured_failure::BODY_FAILURE, body)?;
        Ok(minimal)
    }

    /// The failure of a scope's body as the scope failure contains it besides its cause (§10.8: "The scope
    /// failure contains the failure of the body, with its lapsed offer where it made one"): a
    /// `FailureDescription` made here, with the offer in it. The cause is the exception itself, and that can
    /// be out of reach, here or later: it lies in storage that a cleanup block has returned, or a further
    /// signal has cleared the offer in it. `nil` where neither can matter, because the body offered nothing
    /// and the exception lies in the process's own storage or in region 0: then the cause says it all.
    /// `true` where there was no memory for the description.
    fn describe_failure_of_body(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Oop, VmError> {
        let tag = heap.tag(failed.exception);
        let lasts =
            tag.0 == mt_core::layout::IMAGE_SHARED_TAG || tag == self.runtime_tag(process)?;
        let Some(encode) = self
            .failure_encoder
            .filter(|_| !failed.offer.is_null() || !lasts)
        else {
            return Ok(self.nil);
        };
        let described = encode(self, heap, process, failed, None, false)?;
        Ok(described.unwrap_or(self.true_object))
    }

    /// The first of the `count` child failures of `scope` for the text of its failure: "; in child 2:
    /// Error: no number", and why the operation's answer plan had no answer for it
    /// (`answer_plans::why_unanswered`). A task scope's record has no plan, since each fork brings its
    /// own. Nothing for a failure without a description. Allocates nothing in the heap.
    fn first_failure(&self, heap: &Heap, scope: ScopeIdx, count: usize) -> Result<String, VmError> {
        let first = self.ledger.with_scope(scope, |r| {
            let first = r.aggregate.failures().first()?;
            Some((first.minimal.position, first.description, r.plan))
        });
        let Some((position, description, plan)) = first.flatten().filter(|f| !f.1.is_null()) else {
            return Ok(String::new());
        };
        let text = |at: usize| -> Result<Option<String>, VmError> {
            let oop = rt_slot(heap, description, at)?;
            Ok(crate::declarations::is_text(self, heap, oop)
                .then(|| String::from_utf8_lossy(heap.bytes(oop)).into_owned()))
        };
        let Some(class) = text(failure_description::CLASS_NAME)? else {
            return Ok(String::new());
        };
        let told = told_failure(&class, text(failure_description::MESSAGE_TEXT)?);
        let which = if count > 1 { "the first, in" } else { "in" };
        let child = position.saturating_add(1);
        let plan = answer_plans::of_operation(self, heap, plan);
        let why = answer_plans::why_unanswered(self, heap, plan, description)?;
        let why = why.map(|why| format!("; {why}")).unwrap_or_default();
        Ok(format!("; {which} child {child}: {told}{why}"))
    }

    /// Allocates and fills the full failure (see [`Self::structured_failure`]); the cause is at
    /// `self.scratch[cause_slot]`, and the description of the body's failure behind it. Every allocation comes first; the aggregate is read after the
    /// last one, so its descriptions are current when they are stored.
    fn build_failure(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        cause_slot: usize,
        children: bool,
        cancellation: bool,
    ) -> Result<Oop, VmError> {
        let ledger = Arc::clone(&self.ledger);
        let (kind, failures, operations, omitted, handle) = ledger
            .with_scope(scope, |r| {
                (
                    r.kind,
                    if children {
                        r.aggregate.failures().len()
                    } else {
                        0
                    },
                    r.aggregate.operation_failures().len(),
                    r.aggregate.omitted,
                    r.handle,
                )
            })
            .ok_or(VmError::Layout("a delivery without its scope"))?;
        let class = self.require_class(failure_class(kind))?;
        let cause = self.scratch[cause_slot];
        let message = if cause.is_reference() {
            let mut text = format!("the {} failed: ", kind_noun(kind));
            let told = self.text_of_exception(heap, process, cause);
            text.push_str(&told_failure(&self.class_name_of(heap, cause), told));
            text
        } else {
            let count = failures + omitted as usize;
            let mut text = format!(
                "the {} failed: {count} child failure(s), {operations} operation failure(s)",
                kind_noun(kind),
            );
            if children {
                text.push_str(&self.first_failure(heap, scope, count)?);
            }
            text
        };
        let base = self.scratch.len();
        let failure = self.new_exception(heap, process, class, &message)?;
        self.scratch.push(failure);
        let kind_symbol = self.intern(heap, process, kind.symbol().as_bytes())?;
        self.scratch.push(kind_symbol);
        // A task scope's recorded failures Array is built once and kept in its handle (§10.7).
        let cached = if kind == ScopeKind::Forks && children && handle.is_reference() {
            let current = ledger.with_scope(scope, |r| r.handle).unwrap_or(Oop::NULL);
            let nil = self.nil;
            rt_slot(heap, current, task_scope::FAILURES)
                .ok()
                .filter(|a| a.is_reference() && *a != nil)
        } else {
            None
        };
        // The delivered failure's Arrays are the runtime's (C.2): in the home region whatever
        // allocation domain is selected, so a lease's quota never pays for them.
        let failures_array = match cached {
            Some(array) => array,
            None => self.new_runtime_array(heap, process, failures)?,
        };
        self.scratch.push(failures_array);
        let positions = self.new_runtime_array(heap, process, failures)?;
        self.scratch.push(positions);
        let operation_array = self.new_runtime_array(heap, process, operations)?;
        self.scratch.push(operation_array);
        // A minimal record (§27.6.4) is delivered as a `#minimal` `FailureDescription`, as a
        // `Future`'s observation materialises one (§9.8.4): one per entry without a
        // description — the child entries of an Array built now, then the operation-level ones.
        let minimal_records = ledger
            .with_scope(scope, |r| {
                let children =
                    r.aggregate
                        .failures()
                        .iter()
                        .take(if cached.is_none() { failures } else { 0 });
                children
                    .chain(r.aggregate.operation_failures().iter())
                    .filter(|entry| entry.description.is_null())
                    .map(|entry| entry.minimal)
                    .collect::<Vec<MinimalFailure>>()
            })
            .unwrap_or_default();
        for minimal in minimal_records {
            let description = self.minimal_description(heap, process, minimal)?;
            self.scratch.push(description);
        }
        let description = if cancellation {
            self.owner_cancellation_description(heap, process, AllocationClass::Reporting)?
        } else {
            self.nil
        };
        // No allocation below.
        let (failure, kind_symbol, failures_array, positions, operation_array) = (
            self.scratch[base],
            self.scratch[base + 1],
            self.scratch[base + 2],
            self.scratch[base + 3],
            self.scratch[base + 4],
        );
        let mut materialised = self.scratch.split_off(base + 5).into_iter();
        self.scratch.truncate(base);
        let cause = self.scratch[cause_slot];
        let nil = self.nil;
        let entries = ledger
            .with_scope(scope, |r| {
                let failures: Vec<FailureEntry> = r.aggregate.failures().to_vec();
                let operations: Vec<FailureEntry> = r.aggregate.operation_failures().to_vec();
                (
                    failures,
                    operations,
                    r.aggregate.omitted_operation,
                    r.handle,
                )
            })
            .ok_or(VmError::Layout("a delivery without its scope"))?;
        let (child_entries, operation_entries, omitted_operations, handle) = entries;
        let mut encode = |entry: &FailureEntry| {
            if !entry.description.is_null() {
                entry.description
            } else {
                // Materialised above in the same order; the packed record only if the
                // aggregate changed in between (it cannot once the operation has settled).
                materialised
                    .next()
                    .unwrap_or_else(|| Oop::small_integer(entry.minimal.pack()).unwrap_or(nil))
            }
        };
        if cached.is_none() {
            for (i, entry) in child_entries.iter().take(failures).enumerate() {
                rt_set_slot(heap, failures_array, i, encode(entry))?;
            }
            heap.set_tag(failures_array, Tag::VALUE);
            if kind == ScopeKind::Forks && children && handle.is_reference() {
                rt_set_slot(heap, handle, task_scope::FAILURES, failures_array)?;
            }
        }
        // Positions are 1-based, as the receiver's and the result's `at:` (the first fork, the
        // first input, the first node in postorder is 1).
        for (i, entry) in child_entries.iter().take(failures).enumerate() {
            rt_set_slot(
                heap,
                positions,
                i,
                small(
                    entry
                        .minimal
                        .position
                        .saturating_add(1)
                        .min(i64::MAX as u64) as i64,
                ),
            )?;
        }
        heap.set_tag(positions, Tag::VALUE);
        for (i, entry) in operation_entries.iter().enumerate() {
            rt_set_slot(heap, operation_array, i, encode(entry))?;
        }
        heap.set_tag(operation_array, Tag::VALUE);
        let truncated = omitted > 0 || omitted_operations > 0;
        let truncated = self.boolean(truncated);
        let cause = if cause.is_reference() { cause } else { nil };
        for (slot, value) in [
            (structured_failure::CAUSE, cause),
            (structured_failure::KIND, kind_symbol),
            (structured_failure::FAILURES, failures_array),
            (structured_failure::POSITIONS, positions),
            (structured_failure::OPERATION_FAILURES, operation_array),
            (
                structured_failure::OMITTED,
                small(i64::from(if children { omitted } else { 0 })),
            ),
            (structured_failure::TRUNCATED, truncated),
            (structured_failure::CANCELLATION, description),
            (
                structured_failure::BODY_FAILURE,
                self.scratch[cause_slot + 1],
            ),
        ] {
            rt_set_slot(heap, failure, slot, value)?;
        }
        Ok(failure)
    }
}

/// `class: text` for the text of another failure, a long text cut.
fn told_failure(class: &str, text: Option<String>) -> String {
    const MOST: usize = 300;
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return class.to_owned();
    };
    match text.char_indices().nth(MOST) {
        Some((cut, _)) => format!("{class}: {}…", &text[..cut]),
        None => format!("{class}: {text}"),
    }
}

/// The noun of a failure message.
fn kind_noun(kind: ScopeKind) -> &'static str {
    match kind {
        ScopeKind::Forks => "task scope",
        ScopeKind::Collect | ScopeKind::Do | ScopeKind::CollectTransfer => "parallel collection",
        ScopeKind::FixedTree | ScopeKind::Associative => "parallel reduction",
    }
}

// ---------------------------------------------------------------------------------------------
// Collections and reductions (F.1–F.6)
// ---------------------------------------------------------------------------------------------

/// `Collection >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil` and `ValueSequence`'s
/// (`collectionRun`, ADR-018 F.2–F.5): an Array receiver (the method body converts any other
/// with `asArray`); `#collect`, `#do` or `#collectTransfer`.
pub fn prim_collection_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    collection_run(interp, heap, process, call, false)
}

/// `collectionRun` outside an attempt, and inside one (`transactional`; ADR-020 H.1–H.2, H.7,
/// slice WS-F4.1: `mt_interp::families`' attempt function), where a transfer collection is refused
/// with §11.9.6's message before its empty-input path and every other kind admits a family.
pub(crate) fn collection_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    transactional: bool,
) -> Out {
    // The kind is read before the receiver is looked at, so a method of another arity that names
    // this primitive fails into its body here.
    if call.arity != 3 {
        return Ok(PrimResult::Fail);
    }
    let selector = call.arg(process, 1);
    let kind = if symbol_is(heap, selector, b"collect") {
        ScopeKind::Collect
    } else if symbol_is(heap, selector, b"do") {
        ScopeKind::Do
    } else if symbol_is(heap, selector, b"collectTransfer") {
        ScopeKind::CollectTransfer
    } else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "a parallel collection operation is #collect, #do or #collectTransfer",
        );
    };
    if kind == ScopeKind::CollectTransfer
        && (transactional || process.txn.is_some() || process.rule_restricts())
    {
        // ADR-020 H.7 (§11.9.6): region construction, escrow publication and handoff are no
        // closed-child merge — refused before effect, empty input included, and before the
        // selected domain is examined (§11.9.9).
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "parallelCollectTransfer: inside a transaction or the initialization rule of a write-once binding: region construction, escrow publication and the handoff of a transfer collection are no closed-child merge, so it is not transaction-compatible",
        );
    }
    // Before the receiver is converted: a refused operation allocates nothing.
    if kind == ScopeKind::CollectTransfer
        && let Some(refusal) = refuse_transfer_domain(interp, heap, process, call)
    {
        return refusal;
    }
    let receiver = call.receiver(process);
    if !interp.is_array(heap, receiver) && !is_interval(interp, heap, receiver) {
        return Ok(PrimResult::Fail);
    }
    admit_operation(interp, heap, process, call, kind, None, 2, transactional)
}

/// The examination of the invoker's selected allocation domain by which a transfer collection is
/// admitted (§11.9.9; ADR-018 F.5), once, before anything of the operation exists and for every
/// input: the domain must be able to hold the claimed units and accept an allocation now.
/// `Some` answers the refusal, signalled.
///
/// Admitted without a look are the domains nobody can refuse: the invoker's home region, which
/// has no control to lend, seal or give it away with, and a structured child's default allocation
/// lease (§4.21.5, §4.23.5), selected again or not. An explicit lease and a shared region hold no
/// unit (`BoundaryViolation`); a region of the invoker's own must be held and unsealed
/// (`Interpreter::selected_target`: `OwnershipError`, `RegionSealed`) and not lent whole
/// (`AccessSuspended`). A grant of the operation's own plan is no part of it: it is not yet
/// live, and has returned when the collection is allocated (`Interpreter::deliver_structured`).
fn refuse_transfer_domain(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Option<Out> {
    let selection = process.authority.alloc_stack.last().copied()?;
    if process.authority.is_own_default(selection) {
        return None;
    }
    let message = if selection.lease.is_some() {
        "parallelCollectTransfer: under a selected allocation lease, whose fresh storage cannot hold the claimed units: select a region of the invoking execution around the operation, or use parallelCollect:"
    } else {
        // What the region is decides before whether it is lent: a shared one holds no unit either
        // way.
        let shared = match interp.selected_domain(process, selection) {
            Ok((target, _)) => target.is_shared(),
            Err(fault) => return Some(Err(fault.into())),
        };
        if !shared {
            return match interp.selected_target(heap, process, selection) {
                Ok(_) => None,
                Err(fault) => Some(Err(fault.into())),
            };
        }
        "parallelCollectTransfer: under a selected shared region, which cannot hold the claimed units: select a region of the invoking execution around the operation, or use parallelCollect:"
    };
    Some(interp.signal_well_known_from_primitive(
        heap,
        process,
        call,
        w::BOUNDARY_VIOLATION,
        message,
    ))
}

/// `Collection >> privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil`
/// and `ValueSequence`'s (`reductionRun`, ADR-018 F.6): `#fixedTree` or `#associative` (the fixed
/// tree in M4). The sequential fold was withdrawn from the baseline (§12.2 as revised on
/// 2026-10-19): an ordinary `inject:into:` is the fold.
pub fn prim_reduction_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    reduction_run(interp, heap, process, call, false)
}

/// `reductionRun` outside an attempt, and inside one (`transactional`; ADR-020 H.1, slice
/// WS-F4.1), where the reduction's nodes are members of a family established in left-to-right
/// postorder (§12.5).
pub(crate) fn reduction_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    transactional: bool,
) -> Out {
    let receiver = call.receiver(process);
    if !interp.is_array(heap, receiver) && !is_interval(interp, heap, receiver) {
        return Ok(PrimResult::Fail);
    }
    let structure = call.arg(process, 2);
    let kind = if symbol_is(heap, structure, b"fixedTree") {
        ScopeKind::FixedTree
    } else if symbol_is(heap, structure, b"associative") {
        ScopeKind::Associative
    } else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "a parallel reduction's structure is #fixedTree or #associative",
        );
    };
    admit_operation(interp, heap, process, call, kind, Some(1), 3, transactional)
}

/// The most positions an Interval receiver is enumerated into by the admission itself; a longer
/// one is converted by the method body (`asArray`), whose `Array new:` answers for its size.
const INTERVAL_POSITIONS: i128 = 1 << 26;

/// Whether `receiver` is an instance of `Interval` itself — not of a subclass, which may
/// enumerate otherwise — with its three fields (start, stop, step).
fn is_interval(interp: &Interpreter, heap: &Heap, receiver: Oop) -> bool {
    receiver.is_reference()
        && heap.format(receiver) == mt_core::Format::Pointers
        && heap.len(receiver) == 3
        && interp
            .global_class(heap, "Interval")
            .is_some_and(|class| heap.class_index_of(receiver) == Some(class))
}

/// The elements of the Interval `receiver` (`is_interval`) in its do: order — `start`, then
/// `start + step` while within `stop` — when its fields, read through the barrier, are small
/// integers and it has at most [`INTERVAL_POSITIONS`] (ADR-018 G.5, WS-A7: `(1 to: k)
/// parallelCollect:` converted its receiver at Smalltalk speed, about half a microsecond per
/// position on the invoker, which no worker shares); `None` otherwise, for the method body.
fn interval_elements(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    receiver: Oop,
) -> Option<Result<Vec<Oop>, mt_authority::AccessFault>> {
    if !is_interval(interp, heap, receiver) {
        return None;
    }
    let fields = match read_arguments(interp, heap, process, receiver, 3) {
        Ok(fields) => fields,
        Err(fault) => return Some(Err(fault)),
    };
    let [start, stop, step] =
        [fields[0], fields[1], fields[2]].map(|field| field.small_integer_value().map(i128::from));
    let (start, stop, step) = (start?, stop?, step?);
    let count = match step.signum() {
        1 if start <= stop => (stop - start) / step + 1,
        -1 if start >= stop => (start - stop) / -step + 1,
        1 | -1 => 0,
        _ => return None,
    };
    if count > INTERVAL_POSITIONS {
        return None;
    }
    (0..count)
        .map(|i| {
            i64::try_from(start + i * step)
                .ok()
                .and_then(Oop::small_integer)
        })
        .collect::<Option<Vec<Oop>>>()
        .map(Ok)
}

/// The one admission of a collection or reduction (F.2; Companion §4.4), the drivers of its
/// ready positions requested (G.1), then the join frame. `initial_arg` is a reduction's
/// `initial` argument index, `plan_arg` the plan's. `transactional`: admitted inside an attempt
/// as a family (ADR-020 H.2; slice WS-F4.1) — refused otherwise when the process runs one.
#[allow(clippy::too_many_arguments)]
fn admit_operation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    kind: ScopeKind,
    initial_arg: Option<usize>,
    plan_arg: usize,
    transactional: bool,
) -> Out {
    if process.txn.is_some() && !transactional {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "a parallel collection or reduction inside a transaction",
        );
    }
    if let Err(out) = plans::own_plan(interp, heap, process, call, plan_arg) {
        return out;
    }
    let block = call.arg(process, 0);
    let operands = if kind.is_reduction() { 2 } else { 1 };
    if !interp
        .block_arity(heap, block)
        .is_some_and(|n| n == operands || n == operands + 1)
    {
        let message = if kind.is_reduction() {
            "a reduction's block takes two arguments, and optionally its ChildAuthority"
        } else {
            "a collection's block takes one argument, and optionally its ChildAuthority"
        };
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            message,
        );
    }
    // The positions: the receiver's elements in order, read through the barrier (§11.2) — an
    // Array's, or an Interval's of small integers, which this snapshot enumerates as its do:
    // does (G.5) —; any other Interval fails into the method body, which converts it.
    let receiver = call.receiver(process);
    let elements = if interp.is_array(heap, receiver) {
        let n = interp.logical_len(heap, receiver);
        read_arguments(interp, heap, process, receiver, n)
    } else {
        match interval_elements(interp, heap, process, receiver) {
            Some(elements) => elements,
            None => return Ok(PrimResult::Fail),
        }
    };
    let elements = match elements {
        Ok(elements) => elements,
        Err(f) => return Ok(crate::primitives::fault(interp, heap, process, call, f)),
    };
    let n = elements.len();
    if n == 0 {
        // Empty input invokes nothing, once everything it declares is validated as for any other
        // input (§11.2 "Empty input"), and after the operation's own cancellation point (F.2,
        // F-34.3-079): a deliverable request is delivered, a masked one stays pending.
        if let Some(refusal) =
            refuse_without_positions(interp, heap, process, call, initial_arg, plan_arg)
        {
            return refusal;
        }
        if process.accept_cancellation() {
            process.stack.truncate(call.base - 1);
            return Ok(PrimResult::Control(interp.unwind(
                heap,
                process,
                Pending::Terminate(Termination::Cancelled),
            )));
        }
        // The validation may have collected: the receiver is read again from the frame.
        let receiver = call.receiver(process);
        return match (kind, initial_arg) {
            (_, Some(initial)) => ret(call.arg(process, initial)),
            (ScopeKind::Do, _) => ret(receiver),
            (ScopeKind::CollectTransfer, _) => {
                // The result of a handoff as well, of no units (`regionAt:`).
                let recipient = Principal::of(&process.authority).domain();
                let none = interp.new_array(heap, process, 0)?;
                ret(interp.note_regions(heap, process, none, recipient, &[])?)
            }
            _ => ret(interp.new_array(heap, process, 0)?),
        };
    }
    let count = n as u32;
    let topology = match kind {
        ScopeKind::FixedTree | ScopeKind::Associative => Topology::fixed_tree(count),
        _ => Topology::collection(count),
    };
    // The leaves: a reduction's input Array holds `initial` first (Topology's LEAF 0).
    let mark = interp.scratch.len();
    if let Some(initial) = initial_arg {
        interp.scratch.push(call.arg(process, initial));
    }
    interp.scratch.extend_from_slice(&elements);
    drop(elements);
    let leaves = interp.scratch.len() - mark;
    let out = admit_positions(
        interp,
        heap,
        process,
        call,
        kind,
        topology,
        mark,
        leaves,
        plan_arg,
        transactional,
    );
    interp.scratch.truncate(mark);
    out
}

/// The validation of an operation over empty input (§11.2 "Empty input"): what every other input
/// rejects before admission this one rejects too, by the same judgement ([`judge_operation`]) for
/// one position the input does not have. Its holder is pid 0, which no process has, so no pid is
/// drawn; nothing is reserved, granted or accepted, and the judgement is dropped. A reduction's
/// `initial` is the leaf operand of that position (§12.3). `Some` answers the refusal, signalled as
/// a non-empty operation signals it.
fn refuse_without_positions(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    initial_arg: Option<usize>,
    plan_arg: usize,
) -> Option<Out> {
    let mark = interp.scratch.len();
    if let Some(initial) = initial_arg {
        interp.scratch.push(call.arg(process, initial));
    }
    let consumers = vec![0; interp.scratch.len() - mark];
    let judged = judge_operation(
        interp,
        heap,
        process,
        call,
        plan_arg,
        BorrowAssignment::Collection(0),
        Pid(0),
        mark,
        &consumers,
    );
    interp.scratch.truncate(mark);
    judged.err()
}

/// What an operation's arguments were judged to be before its admission ([`judge_operation`]).
struct Judged {
    /// The plan's requests, resolved for the positions; their oops are rooted at `roots`
    /// (`Requests::refresh`).
    requests: plans::Requests,
    /// Where the requests' oops start in the scratch holder.
    roots: usize,
    /// The positions' default allocation lease (ADR-018 A9.1).
    child_default: ChildDefault,
    /// The scratch slot of the block, for `Interpreter::structured_callable`.
    closure_slot: usize,
    /// The captures' plan and the template built from it.
    captures: capture::ResolvedPlan,
    built: capture::BuiltTemplate,
}

/// Step 1 of ADR-018 B.3 for a collection or reduction, the one judgement of its arguments, which
/// an operation over empty input takes as well (§11.2): the plan's requests for `assignment`, the
/// children's default allocation domain, the block's captures and the leaves rooted at
/// `interp.scratch[mark..]`, leaf `i` crossing to position `consumers[i]`. Position `p` is held
/// by the pid `base + p`. Establishes nothing. `Err` answers the refusal, signalled in the
/// invoker, or the parking of an establishment that meets a transaction-local grant
/// (`plans::signal_refusal`). What it pushes on the scratch holder is the caller's to truncate.
#[allow(clippy::too_many_arguments)]
fn judge_operation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    plan_arg: usize,
    assignment: BorrowAssignment,
    base: Pid,
    mark: usize,
    consumers: &[u32],
) -> Result<Judged, Out> {
    let count = assignment.judged();
    let empty = assignment == BorrowAssignment::Collection(0);
    // §19.12.7, §19.12.8: no channel crosses an abort boundary, and creating one is an effect that
    // no transaction rolls back.
    if process.txn.is_some() && plans::supervises(interp, heap, call.arg(process, plan_arg)) {
        return Err(interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "a supervised collection or reduction inside a transaction",
        ));
    }
    // The plan's requests, resolved for the positions without effect (B.3 step 1, B.7, C.1): a
    // read-only footprint lent to every invocation one grant the operation holds, a lease per
    // invocation for an allocation request, a sequential lending validated whole.
    if plans::has_requests(interp, heap, call.arg(process, plan_arg)) {
        interp.intern_handle_symbols(heap, process).map_err(Err)?;
    }
    // ADR-020 H.2, I, D.3 (slice WS-A10.2): inside an attempt the plan's requests become
    // transaction-local grants of the transaction, held by the invocations, and a closed child's
    // admission records the plan's verdict in its witness.
    let plan = call.arg(process, plan_arg);
    let mut requests = plans::resolve_requests_of(interp, heap, process, plan, assignment, |i| {
        Pid(base.0 + u64::from(i))
    })
    .map_err(|refusal| plans::signal_refusal(interp, heap, process, call, refusal))?;
    // The positions' default allocation lease (§4.3, §4.21.2; ADR-018 A9.1): the invoker's
    // selected allocation domain, validated with the plan's requests before any effect; one
    // group for the whole operation, ended with its plan. An empty operation with nothing
    // selected needs no look, which would create the invoker's own storage: its home region and
    // its default lease refuse nobody.
    let private = requests.private || (empty && process.authority.alloc_stack.is_empty());
    let child_default = interp
        .children_default(process, private)
        .map_err(|fault| Err(fault.into()))?;
    let holders: Vec<Pid> = (0..count.min(2))
        .map(|i| Pid(base.0 + u64::from(i)))
        .collect();
    interp
        .validate_children_default(heap, process, child_default, &holders, &requests.borrows)
        .map_err(|refusal| plans::signal_refusal(interp, heap, process, call, refusal))?;
    let roots = requests.root(interp);
    // The common template, built once for every invocation and judged for each (F.2, B.4).
    let closure_slot = interp.scratch.len();
    interp.scratch.push(call.arg(process, 0));
    let captures = capture::resolve_plan(
        interp,
        heap,
        process,
        call.arg(process, 0),
        call.arg(process, plan_arg),
        CaptureSite::Callback,
    )
    .map_err(Err)?
    .map_err(|error| {
        let text = capture::plan_failure_text(heap, CaptureSite::Callback, error);
        interp.signal_well_known_from_primitive(heap, process, call, error.signals(), &text)
    })?;
    let closure = call.arg(process, 0);
    requests.refresh(interp, roots);
    // A capture covered by what every invocation is granted — the operation's footprints and a
    // sequential lending's — passes for all of them; one that is not must lie in each
    // invocation's own footprints (`exclusiveEach:` ranges of one Array, say), checked position
    // by position.
    let common = requests.lent_to_all();
    let per_position = !requests.borrow_holders.is_empty();
    // `exclusiveEach:` with no footprint, as empty input asks for it, does not say which storage
    // it would lend: a capture or a leaf of the issuer's own storage is what such a plan covers
    // for every other input, so it is not refused here. Every other violation is.
    let coverable = requests.lends_to_no_position;
    let judge = |interp: &Interpreter, heap: &Heap, value: Oop, pid: Pid, lent: &[&LentStorage]| {
        match validate_structured(heap, &interp.authority, value, pid, lent).verdict {
            Err(Violation::ProcessOwned { .. } | Violation::ActorOwned) if coverable => Ok(()),
            verdict => verdict,
        }
    };
    let verdict = |interp: &Interpreter, heap: &Heap, value: Oop| {
        let shared = judge(interp, heap, value, base, &[&common]);
        if shared.is_ok() || !per_position {
            return shared;
        }
        (0..count).try_for_each(|p| {
            let pid = Pid(base.0 + u64::from(p));
            judge(interp, heap, value, pid, &[&common, &requests.lent_to(p)])
        })
    };
    let built =
        capture::build_template_structured(interp, heap, process, closure, &captures, &verdict)
            .map_err(Err)?;
    let built = match built {
        Ok(built) => built,
        Err(TemplateError::Boundary(violation, captured)) => {
            let text = capture::boundary_failure_text(
                interp,
                heap,
                CaptureSite::Callback,
                violation,
                captured,
            );
            return Err(interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                w::BOUNDARY_VIOLATION,
                &text,
            ));
        }
        Err(TemplateError::NonLocalReturn) => {
            return Err(Err(VmError::Layout(
                "a structured template rejected a return",
            )));
        }
    };
    // Each leaf is crossing data for the invocation that takes it (§7.1, F.2).
    requests.refresh(interp, roots);
    let common = requests.lent_to_all();
    for (leaf, &consumer) in consumers.iter().enumerate() {
        let value = interp.scratch[mark + leaf];
        let lent = [&common, &requests.lent_to(consumer)];
        let pid = Pid(base.0 + u64::from(consumer));
        if let Err(violation) = judge(interp, heap, value, pid, &lent) {
            return Err(interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                w::BOUNDARY_VIOLATION,
                violation.describe(),
            ));
        }
    }
    Ok(Judged {
        requests,
        roots,
        child_default,
        closure_slot,
        captures,
        built,
    })
}

/// The admission proper over the leaves rooted at `interp.scratch[mark..mark + leaves]`.
///
/// **Inside an attempt** (`transactional`; ADR-020 H.2, B.5, C.1–C.2; slices WS-F4.1, WS-A10.2)
/// the same compound acceptance with these differences: the plan's requests are transaction-local
/// grants of the transaction, held by the invocations (`plans`' module documentation), a closed
/// child's validation recorded in its witness and each per-position grant's position recorded
/// after the acceptance (`plans::hold_for_positions`); the members' `Process` objects are
/// allocated by the owner beside the input snapshot, the result Array and the minimal failure, in
/// the parent attempt's chunks; the parent's redo buffer and read set are frozen into the family
/// before the acceptance (a failed freeze establishes nothing); after it the record is made
/// transactional under the session's speculation window (`Ledger::make_transactional`; ADR-020
/// J.2, slice WS-F4.2: positions 0 to the window ready, a chained operation's serial — M6a's
/// window of zero) and the family is founded (`Interpreter::found_family`) with the record's
/// window; as many drivers as the pool has workers for the window's positions are requested.
#[allow(clippy::too_many_arguments)]
fn admit_positions(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    kind: ScopeKind,
    topology: Topology,
    mark: usize,
    leaves: usize,
    plan_arg: usize,
    transactional: bool,
) -> Out {
    let ledger = Arc::clone(&interp.ledger);
    let count = topology.len() as u32;
    // The pid block: position i is pid base + i from acceptance on (F.2).
    let Some(base) = interp.sched.next_pids(u64::from(count)).map(Pid) else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            w::RESOURCE_EXHAUSTED,
            "the pid space is exhausted",
        );
    };
    // Each leaf is crossing data for the invocation that takes it (§7.1, F.2).
    let mut consumers = vec![0u32; leaves];
    for (position, operands) in topology.operands.iter().enumerate() {
        for &operand in operands {
            if operand != NO_POSITION && operand & LEAF != 0 {
                consumers[(operand & !LEAF) as usize] = position as u32;
            }
        }
    }
    let judged = judge_operation(
        interp,
        heap,
        process,
        call,
        plan_arg,
        BorrowAssignment::Collection(count),
        base,
        mark,
        &consumers,
    );
    let Judged {
        mut requests,
        roots,
        child_default,
        closure_slot,
        captures,
        built,
    } = match judged {
        Ok(judged) => judged,
        Err(refusal) => return refusal,
    };
    // A sequential lending runs the invocations one at a time in position order (B.7).
    let topology = if requests.sequential.is_some() {
        topology.chained()
    } else {
        topology
    };
    let callable = interp.structured_callable(
        heap,
        process,
        closure_slot,
        built,
        captures.shares_environment(),
    )?;
    interp.scratch.push(callable);
    let callable_slot = interp.scratch.len() - 1;
    let bindings = interp.binding_snapshot(heap, process)?;
    interp.scratch.push(bindings);
    let bindings_slot = interp.scratch.len() - 1;
    // The runtime-internal checkpoint before admission (I): a hold establishes nothing.
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "collectionBeforeAdmission", true)
    {
        return out;
    }
    // Reserve, row 1 around it: the scope record with its aggregate, the tag credits (D.2).
    let exhausted = |interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, what| {
        interp.signal_well_known_from_primitive(heap, process, call, w::RESOURCE_EXHAUSTED, what)
    };
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::CollectionAdmit,
        )
        .is_err()
    {
        return exhausted(
            interp,
            heap,
            process,
            "the operation's admission bookkeeping could not be allocated",
        );
    }
    // A transfer collection takes one endpoint record per position (F.5; open question 8).
    let endpoints = if kind == ScopeKind::CollectTransfer {
        count
    } else {
        0
    };
    let Ok(mut reservation) = ledger.reserve(Plan {
        scopes: 1,
        endpoints,
        leases: requests.leases(),
        ..Plan::default()
    }) else {
        return exhausted(
            interp,
            heap,
            process,
            "the admission ledger has no scope, endpoint or lease record left (--ledger-aggregates, --ledger-endpoints, --ledger-leases)",
        );
    };
    if interp.authority.reserve_tag_credits(count).is_err() {
        drop(reservation);
        return exhausted(
            interp,
            heap,
            process,
            // ADR-018 G.3.
            "too many regions and loans at once: let some end first",
        );
    }
    requests.refresh(interp, roots);
    if !requests.borrows.is_empty() {
        interp.reserve_borrows(&process.authority, &requests.borrows);
    }
    if let Some(request) = &requests.sequential {
        interp.reserve_borrows(&process.authority, std::slice::from_ref(request));
    }
    if interp.reserve_allocations(&requests.allocations).is_err() {
        drop(reservation);
        interp.authority.return_tag_credits(count);
        return exhausted(
            interp,
            heap,
            process,
            // ADR-018 G.3.
            "too many regions and loans at once for the plan's allocation leases: let some end first",
        );
    }
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::CollectionAdmit,
        )
        .is_err()
    {
        drop(reservation);
        interp.authority.return_tag_credits(count);
        interp.release_allocations(&requests.allocations);
        return exhausted(
            interp,
            heap,
            process,
            "the operation's result storage could not be allocated",
        );
    }
    // The input snapshot, the result Array and the minimal failure — and, inside an attempt, the
    // members' `Process` objects (ADR-020 B.5).
    let band = interp.base_priority(process);
    let allocated = (|| -> Result<(), VmError> {
        let array = interp.require_class(w::ARRAY)?;
        let inputs = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array, leaves)
                .with_tag(Tag::RUNTIME)
                .in_class(AllocationClass::Admission),
        )?;
        for i in 0..leaves {
            let value = interp.scratch[mark + i];
            rt_set_slot(heap, inputs, i, value)?;
        }
        interp.scratch.push(inputs);
        let results = match kind {
            // In the invoker's selected allocation domain (§11.4).
            ScopeKind::Collect => interp.new_array(heap, process, count as usize)?,
            // A transfer collection's result collection is allocated at its handoff (F.5).
            ScopeKind::Do | ScopeKind::CollectTransfer => interp.nil,
            // A reduction's node results wait in runtime-protected storage (F.6).
            _ => interp.alloc(
                heap,
                process,
                AllocRequest::pointers(array, count as usize)
                    .with_tag(Tag::RUNTIME)
                    .in_class(AllocationClass::Admission),
            )?,
        };
        interp.scratch.push(results);
        let (minimal, minimal_cancellation) =
            interp.preallocate_minimal_failure(heap, process, kind)?;
        interp.scratch.push(minimal);
        interp.scratch.push(minimal_cancellation);
        let processes = if transactional {
            interp.member_processes(heap, process, base, count, band)?
        } else {
            interp.nil
        };
        interp.scratch.push(processes);
        Ok(())
    })();
    if let Err(e) = allocated {
        drop(reservation);
        interp.authority.return_tag_credits(count);
        interp.release_allocations(&requests.allocations);
        return Err(e);
    }
    // ADR-020 H.2, C.1 (slice WS-F4.1): P and R_P frozen into the family before the acceptance —
    // nothing allocates on the heap from here to it —, so a freeze that cannot allocate establishes
    // nothing (F.6).
    let frozen = if transactional {
        match interp.freeze_parent(process) {
            Some(frozen) => Some(frozen),
            None => {
                drop(reservation);
                interp.authority.return_tag_credits(count);
                interp.release_allocations(&requests.allocations);
                return exhausted(
                    interp,
                    heap,
                    process,
                    // ADR-020 F.6.
                    "the parent's view could not be frozen into the operation's family",
                );
            }
        }
    } else {
        None
    };
    // The acceptance point of the plan (B.3 step 4): its grants and allocation leases installed
    // under one write lock, the invoker's caches flushed; a refusal — another acceptance took a
    // footprint since step 1 — establishes nothing. The operation's own grants are then held by
    // its pid block.
    requests.refresh(interp, roots);
    if !requests.is_empty() {
        if let Err(refusal) = plans::install_requests(
            interp,
            heap,
            process,
            &mut requests,
            &reservation,
            frozen.as_ref(),
        ) {
            drop(reservation);
            interp.authority.return_tag_credits(count);
            if let Some(frozen) = &frozen {
                plans::thaw_view(process, frozen);
            }
            return plans::signal_refusal(interp, heap, process, call, refusal.into());
        }
        let indices = reservation.lease_indices();
        let mut tables = interp.authority.write();
        for &lease in &indices[..requests.operation] {
            tables.set_holder_span(lease, count);
        }
    }
    let lease_indices = reservation.lease_indices().to_vec();
    let top = interp.scratch.len();
    let (inputs, results, minimal, minimal_cancellation, processes) = (
        interp.scratch[top - 5],
        interp.scratch[top - 4],
        interp.scratch[top - 3],
        interp.scratch[top - 2],
        interp.scratch[top - 1],
    );
    let results = if results == interp.nil {
        Oop::NULL
    } else {
        results
    };
    // Acceptance: every position is an obligation of the operation from here on — for a
    // transfer collection with its private endpoint, received by the invoking domain (§11.9.1:
    // the actor's for a turn).
    let recipient = match process.authority.actor {
        Some(actor) => EndpointRecipient::Actor(actor),
        None => EndpointRecipient::Process(Pid(process.pid)),
    };
    let endpoints = (0..endpoints)
        .map(|_| {
            ledger.accept_endpoint(
                &mut reservation,
                EndpointInit {
                    recipient,
                    handle: Oop::NULL,
                },
            )
        })
        .collect();
    let scope = ledger.accept_scope(
        &mut reservation,
        ScopeInit {
            kind,
            owner: Pid(process.pid),
            origin: Pid(process.origin),
            owner_actor: process.authority.actor,
            band: interp.base_priority(process),
            pool: interp.pool_of(process),
            cancel: Arc::new(AtomicBool::new(false)),
            base_pid: base,
            topology,
            credits: count,
            endpoints,
            handle: Oop::NULL,
            results,
            inputs,
            minimal_failure: minimal,
            minimal_cancellation,
            callable: interp.scratch[callable_slot],
            bindings: interp.scratch[bindings_slot],
            receiver: call.receiver(process),
        },
    );
    // The plan stays with the operation where its positions take something from it: a lease's handle,
    // or the answers that govern them (§19.12.6).
    let plan = call.arg(process, plan_arg);
    if !requests.is_empty() || answer_plans::answering(interp, heap, plan) != interp.nil {
        ledger.with_scope_mut(scope, |r| r.plan = plan);
    }
    // ADR-037 C.4, G (slice WS-Y3): the record's oops entered the ledger.
    if heap.low_latency() {
        ledger.with_scope_mut(scope, |r| r.trace(&mut |o| heap.local_escape(*o)));
    }
    let transactional = frozen.is_some();
    if captures.supervised {
        // §19.12.12: one channel for all invocations, which find it through their operation.
        ledger.supervise_scope(scope, ledger.open_channel(Pid(process.pid)));
    }
    if let Some(frozen) = frozen {
        // ADR-020 J.2 (slice WS-F4.2): the session's window, 0 for a chained operation (H.5).
        let window = ledger
            .make_transactional(scope, processes, interp.world.speculation_window())
            .unwrap_or(0);
        interp.found_family(process, scope, count, window, base, frozen);
        // ADR-020 D.3 (slice WS-A10.2): each per-position grant knows its position.
        plans::hold_for_positions(interp, scope, &requests, &lease_indices);
    }
    if process.authority.awaits.is_some() {
        ledger.with_scope_mut(scope, |r| r.awaits_access = true);
    }
    if let Some(shared) = child_default.shared() {
        let region = (shared.region.0, shared.subdivision.0);
        ledger.with_scope_mut(scope, |r| r.shared_allocation = Some(region));
    }
    if let Some(lease) = child_default.lease() {
        interp.begin_default_group(lease, 1, transactional);
        ledger.with_scope_mut(scope, |r| {
            r.default_allocation = Some(crate::defaults::to_raw(lease));
        });
    }
    if !requests.is_empty() {
        accept_operation_leases(
            interp,
            process,
            scope,
            &requests,
            &lease_indices,
            &mut reservation,
        );
        let stride = requests.leases_of(0, &lease_indices).len() as u32;
        let mut position_leases = Vec::with_capacity((stride * count) as usize);
        let mut stride_kinds = Vec::new();
        for position in 0..count {
            let leases = requests.leases_of(position, &lease_indices);
            if position == 0 {
                stride_kinds = leases.iter().map(|&(_, kind)| kind).collect();
            }
            position_leases.extend(leases.iter().map(|&(lease, _)| lease));
        }
        let operation = lease_indices[..requests.operation].to_vec();
        ledger.with_scope_mut(scope, |r| {
            r.lease_stride = stride;
            r.stride_kinds = stride_kinds.into();
            r.position_leases = position_leases.into();
            r.operation_leases = operation.into();
        });
    }
    drop(reservation);
    // The join frame over the receiver and arguments; the invocations start beneath it.
    push_join(interp, process, call, scope);
    interp.materialise_ready(process, scope);
    Ok(PrimResult::Pushed)
}

/// The ledger's half of a collection's plan acceptance (B.3 step 4), in the reservation's order:
/// the operation's own grants — a read-only footprint lent to every invocation, held by the
/// operation (its holder `Holder::Invocation(scope, NO_POSITION)`, chained under the invoker's
/// pid, so no invocation's settlement returns it; it returns when the operation ends) —, the
/// per-position borrows, the allocation leases (a lease per invocation), and a sequential
/// lending's one record, admitted returned and kept with the operation (B.7).
fn accept_operation_leases(
    interp: &mut Interpreter,
    process: &mut Process,
    scope: ScopeIdx,
    requests: &plans::Requests,
    lease_indices: &[LeaseIdx],
    reservation: &mut mt_ledger::Reservation<'_>,
) {
    let ledger = Arc::clone(&interp.ledger);
    let owner = Pid(process.pid);
    for request in &requests.borrows[..requests.operation] {
        ledger.accept_lease(
            reservation,
            LeaseInit {
                kind: request.kind,
                class: request.class,
                holder: Holder::Invocation(scope, NO_POSITION),
                holder_pid: owner,
                issuer: match request.parent {
                    Some(parent) => Issuer::Lease(parent),
                    None => Issuer::Owner {
                        pid: owner,
                        actor: process.authority.actor,
                    },
                },
                footprint: request.footprint.0,
                destination: request.region.map_or(u64::MAX, |r| r.0),
                delegable: true,
                parent: request.parent,
                sequential: false,
            },
        );
    }
    let holders = &requests.borrow_holders;
    interp.accept_borrows(
        &process.authority,
        &requests.borrows[requests.operation..],
        reservation,
        |j| Holder::Invocation(scope, holders[j].0),
    );
    let holders = &requests.allocation_holders;
    interp.accept_allocations(
        &process.authority,
        &requests.allocations,
        reservation,
        |k| Holder::Invocation(scope, holders[k].0),
    );
    if let Some(request) = &requests.sequential {
        debug_assert_eq!(
            reservation.lease_indices().get(requests.sequential_index()),
            lease_indices.get(requests.sequential_index())
        );
        let lending = interp.admit_sequential(&mut process.authority, request.clone(), reservation);
        interp.world.lend_sequentially(scope, lending);
    }
}

impl Interpreter {
    /// Starts the ready positions of `scope` through its drivers (ADR-018 G.1; WS-A7): at
    /// admission — `creator` the owner — the operation gets as many drivers as its pool has
    /// workers (one in reference mode); a settlement that makes a position ready (F.6) —
    /// `creator` the settled member — re-enqueues one if none is live. The drivers, entries of
    /// the scheduler's bands that are not processes, claim and materialise the positions when
    /// they are picked (`Executor`'s driver dispatch, [`Interpreter::materialise_claimed`]);
    /// nothing is materialised here, so nothing can fail here: an invocation that cannot start is
    /// its driver's to settle.
    pub(crate) fn materialise_ready(&self, creator: &Process, scope: ScopeIdx) {
        let Some((band, pool, transactional)) = self
            .ledger
            .with_scope(scope, |r| (r.band, r.pool, r.transactional))
        else {
            return;
        };
        let readiness = creator.invocation.is_some_and(|(s, _)| s == scope);
        // ADR-020 J.2, K.4 (slices WS-F4.1, WS-F4.2): a family's ready positions are its
        // window's — the frontier's and up to `window` after it —, as many drivers as its pool has
        // workers for them.
        if transactional && !readiness {
            let window = self.ledger.with_scope(scope, |r| r.window).unwrap_or(0);
            self.request_family_drivers(scope, window.saturating_add(1));
            return;
        }
        let want = if readiness || transactional {
            1
        } else {
            self.sched.pool_workers(pool)
        };
        self.sched.request_drivers(scope, want, band, pool);
    }

    /// Materialises the positions of `scope` a driver claimed (ADR-018 G.1, F.3): each in turn
    /// through [`materialise_invocation`](Self::materialise_invocation), as a process runnable on
    /// this worker ([`spawn_invocation`](Self::spawn_invocation)), so a driver keeps no claimed
    /// position unstarted; when one fails with a fault, the rest of the claim settles cancelled
    /// without running (every claimed position settles, §27.6.7) and the fault is answered.
    /// `anchor` is rooted across the allocations (a driver has no process of its own).
    pub(crate) fn materialise_claimed(
        &mut self,
        heap: &mut Heap,
        anchor: &mut Process,
        scope: ScopeIdx,
        claimed: &[u32],
        takes_authority: bool,
    ) -> Result<(), VmError> {
        for (k, &position) in claimed.iter().enumerate() {
            match self.materialise_invocation(heap, anchor, scope, position, takes_authority) {
                Ok(Some(child)) => self.spawn_invocation(heap, scope, child),
                Ok(None) => {}
                Err(error) => {
                    for &rest in &claimed[k + 1..] {
                        self.settle_unstarted(scope, rest);
                    }
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    /// Makes a materialised invocation of `scope` runnable on this worker (G.1; `spawn_local`):
    /// in the band it was materialised in, in the operation's pool.
    pub(crate) fn spawn_invocation(&mut self, heap: &Heap, scope: ScopeIdx, child: Box<Process>) {
        // ADR-037 C.4, G (slice WS-Y3): what the invocation starts with escapes.
        let mut child = child;
        Interpreter::local_escape_process(heap, &mut child);
        let band = child.priority;
        let pool = self
            .operation(heap, scope)
            .map_or(mt_core::PoolId::DEFAULT, |op| op.view.pool);
        self.sched.spawn_local(child, band, pool);
    }

    /// Materialises the claimed position `position` of `scope` (ADR-018 F.3; the interface of
    /// G.1's drivers, with [`mt_ledger::Ledger::claim_positions`]): a process with pid
    /// `base + position`, polling the operation's word as its own, sticky (E.4), in the owner's
    /// band and pool, with the inheritable bindings of the operation's snapshot,
    /// `Process.invocation` naming the position, entering `SafeCallable >> privateCallback:` —
    /// or `privateCallback:with:`, `privateCallback:with:with:` — on the common callable with the
    /// position's operands (and a fresh `ChildAuthority` when the block takes one), which
    /// arrives at `#callbackStarted` before the callback runs. Once the word is set the position
    /// settles cancelled without running; a materialisation the runtime cannot complete — row 2
    /// of §27.6.10 (`AfterChildAcceptance`, `Application`, `CollectionInvoke`) or a heap that
    /// cannot allocate the process — is an operation-level failure: the word is set, the
    /// positions that never started settle cancelled, this one included (Companion §4.5).
    /// `creator` — the owner at admission, the settled member at readiness — stays rooted.
    /// Answers the new process, which the caller makes runnable or runs; `None` when the position
    /// settled instead.
    pub fn materialise_invocation(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        scope: ScopeIdx,
        position: u32,
        takes_authority: bool,
    ) -> Result<Option<Box<Process>>, VmError> {
        match self.try_materialise(heap, creator, scope, position, takes_authority) {
            Ok(child) => Ok(child),
            Err(error) => {
                // A claimed position always settles (§27.6.7): a materialisation that failed is
                // an operation-level failure — an application exhaustion for a heap that refused
                // it, which is not fatal to anyone, a fault reported after the settlement for
                // anything else.
                let exhausted = matches!(error, VmError::Allocation(_));
                let reason = if exhausted {
                    Reason::ApplicationExhaustion
                } else {
                    Reason::VmFault
                };
                let owner = self.ledger.with_scope(scope, |r| r.owner.0).unwrap_or(0);
                let entry = FailureEntry {
                    minimal: MinimalFailure::new(reason, owner).with_flag(flags::DETAIL_OMITTED),
                    description: Oop::NULL,
                };
                self.cancel_structured(scope, CancelSource::Operation(entry));
                self.settle_unstarted(scope, position);
                if exhausted { Ok(None) } else { Err(error) }
            }
        }
    }

    fn try_materialise(
        &mut self,
        heap: &mut Heap,
        creator: &mut Process,
        scope: ScopeIdx,
        position: u32,
        takes_authority: bool,
    ) -> Result<Option<Box<Process>>, VmError> {
        // What the position reads of its operation comes from the worker's operation cache
        // (G.4, `invocations`): no lock. The oops are read again after the last allocation.
        let Some(op) = self.operation(heap, scope) else {
            return Ok(None);
        };
        let view = &op.view;
        let Some(operands) = view.operands.get(position as usize).copied() else {
            return Err(VmError::Layout("a claimed position outside its operation"));
        };
        // The word is read through the cache, never cloned: its reference count is shared by
        // every worker running the operation (G.4).
        let cancelled = view.cancel.load(Ordering::Acquire);
        let (base, band, owner, origin) = (view.base_pid, view.band, view.owner, view.origin);
        let transfer = view.endpoints.get(position as usize).copied();
        // ADR-020 B.5, H.3 (slice WS-F4.1): a family member takes the `Process` object its owner
        // allocated at admission in the parent attempt's chunks, so its identity survives its
        // re-executions and a parent's retry discards it; nothing is allocated for it here.
        let (transactional, processes) = (view.transactional, view.processes);
        // The position's leases (B.2, B.7, C.1): its own by the plan's stride, the operation's,
        // and a sequential lending's grant, made below — as the invocation is about to start, its
        // predecessor settled and returned (§4.16.4) —, which it arrives at `#leaseGranted` for.
        let stride = view.lease_stride as usize;
        let at = position as usize * stride;
        let mut leases: Vec<(LeaseIdx, PlanLease)> = view
            .position_leases
            .get(at..at + stride)
            .unwrap_or(&[])
            .iter()
            .copied()
            .zip(view.stride_kinds.iter().copied())
            .collect();
        if cancelled {
            self.settle_unstarted(scope, position);
            return Ok(None);
        }
        let failed_to_start = self
            .ledger
            .check(
                InjectionPoint::AfterChildAcceptance,
                AllocationClass::Application,
                FaultOperation::CollectionInvoke,
            )
            .is_err();
        let pid = Pid(base.0 + u64::from(position));
        let child = if failed_to_start {
            None
        } else if transactional {
            let object = rt_slot(heap, processes, position as usize)?;
            let mut child =
                self.invocation_process(pid.0, mt_authority::AuthorityContext::unbound(pid.0));
            child.object = object;
            Some(child)
        } else {
            match self.new_invocation_process(heap, creator, pid, band) {
                Ok(child) => Some(child),
                Err(VmError::Allocation(_)) => None,
                Err(e) => return Err(e),
            }
        };
        let Some(mut child) = child else {
            // An operation-level failure (Companion §4.5): the operation is cancelled, the
            // positions that never started settle cancelled — this one included.
            let entry = FailureEntry {
                minimal: MinimalFailure::new(Reason::ApplicationExhaustion, owner.0)
                    .with_flag(flags::DETAIL_OMITTED),
                description: Oop::NULL,
            };
            self.cancel_structured(scope, CancelSource::Operation(entry));
            self.settle_unstarted(scope, position);
            return Ok(None);
        };
        // Slice WS-K77: the invocation's work is its owner's — what it begins is cancelled with
        // what the owner's origin began. Its creator here is a driver's pid-0 anchor, never the
        // owner, so the origin comes from the operation, recorded at its admission.
        child.origin = origin.0;
        // An invocation holds no tag credit of its own: its default allocation lease's fresh
        // storage — or its home region under private allocation —, should it allocate in its
        // default domain, spends one of the operation's (`Interpreter::default_tag`; D.2, G.3,
        // A9.1).
        match self.operation(heap, scope) {
            Some(op) => {
                child.cancel.rearm_sticky(&op.view.cancel);
                child.authority.default = op.view.default_allocation.map(crate::defaults::from_raw);
                if let Some((region, root)) = op.view.shared_allocation {
                    let region = Selection::region(RegionId(region), SubdivisionId(root));
                    child.authority.allocate_directly_in(region);
                }
                if op.view.awaits_access {
                    self.select_awaiting(&mut child, true);
                }
            }
            None => {
                self.recycle_process(child);
                return Ok(None);
            }
        }
        child.invocation = Some((scope, position));
        child.priority = band;
        child.transfer_endpoint = transfer;
        if self.world.lends_sequentially(scope) {
            // A lending of shared storage marks the storage inside a world stop, as the
            // acceptance does (B.5; `plans::install_requests`): no `shared*` primitive is in
            // flight while the marks change. The stop is a GC point — the creator and the new
            // process are rooted, the plan read again after it — and no lock is held across it.
            // A lending of a shared region of ordinary objects is granted inside the same kind of
            // round, every process's authority caches flushed in it before its release (ADR-019
            // J.6): a process that cached the region's verdict while the lending was between two
            // invocations meets the grant at its next access.
            let (shared, region) = self
                .world
                .with_sequential(scope, |lending| {
                    (
                        lending.request.coverage.storage().is_some(),
                        lending
                            .request
                            .region
                            .is_some_and(|region| self.authority.is_shared_region(region)),
                    )
                })
                .unwrap_or((false, false));
            // ADR-020 H.5, I.5 (slice WS-A10.2): a transactional operation's member installs its
            // transaction-local grant itself at its start, where a pending count dooms or holds
            // it (`Interpreter::begin_sequential_grant`): here only the reused record is granted
            // again, so that its context and its `ChildAuthority` name the lease.
            let stop = if (shared || region) && !transactional {
                let mut roots: [&mut dyn Roots; 3] = [&mut *creator, &mut *child, &mut *self];
                Some(heap.stop_world(&mut roots))
            } else {
                None
            };
            let granted = self.world.with_sequential(scope, |lending| {
                let kind = lending.request.kind;
                let holder = Holder::Invocation(scope, position);
                let granted = if transactional {
                    self.regrant_sequential_record(lending, holder, pid)
                } else {
                    self.grant_sequential(lending, holder, pid)
                };
                if let (Ok(lease), Some(stop)) = (&granted, &stop) {
                    self.authority.write().mark_cells(stop, *lease);
                }
                granted.map(|lease| (lease, kind))
            });
            if region && !transactional && matches!(granted, Some(Ok(_))) {
                self.flush_every_cache_in_round();
                creator.authority.flush();
            }
            drop(stop);
            match granted {
                Some(Ok((lease, kind))) => {
                    let plan = self
                        .operation(heap, scope)
                        .map_or(Oop::NULL, |op| op.view.plan);
                    let request = plans::sequential_request(self, heap, plan).unwrap_or(0);
                    leases.push((
                        lease,
                        PlanLease::Borrow {
                            request,
                            each: false,
                            kind,
                        },
                    ));
                }
                Some(Err(_)) => {
                    // B.7: a grant that still fails — only row 1's injection can — is an
                    // operation-level failure that cancels the unstarted invocations.
                    let entry = FailureEntry {
                        minimal: MinimalFailure::new(Reason::ApplicationExhaustion, owner.0)
                            .with_flag(flags::DETAIL_OMITTED),
                        description: Oop::NULL,
                    };
                    self.recycle_process(child);
                    self.cancel_structured(scope, CancelSource::Operation(entry));
                    self.settle_unstarted(scope, position);
                    return Ok(None);
                }
                None => {}
            }
        }
        child
            .authority
            .leases
            .extend(leases.iter().map(|&(lease, _)| lease));
        if let Some(op) = self.operation(heap, scope) {
            child
                .authority
                .leases
                .extend(op.view.operation_leases.iter().copied());
        }
        let mark = self.scratch.len();
        if takes_authority {
            let plan = self
                .operation(heap, scope)
                .map_or(Oop::NULL, |op| op.view.plan);
            self.scratch.push(plan);
            let mut roots: [&mut dyn Roots; 2] = [&mut *creator, &mut *child];
            match self.plan_child_authority(heap, &mut roots, pid, position, &leases, mark) {
                Ok(authority) => self.scratch.push(authority),
                Err(error) => {
                    self.scratch.truncate(mark);
                    return Err(error);
                }
            }
        }
        // Nothing allocates from here to the spawn: the oops read now stay current.
        let Some(op) = self.operation(heap, scope) else {
            self.scratch.truncate(mark);
            return Ok(None);
        };
        let (callable, inputs, results, bindings, plan) = (
            op.view.callable,
            op.view.inputs,
            op.view.results,
            op.view.bindings,
            op.view.plan,
        );
        self.inherit_bindings(heap, &mut child, bindings)?;
        child.stack.push(callable);
        let mut nargs = 0;
        // §19.12.6: the answer plan that governs the invocation, before what its callback takes.
        let answering = answer_plans::of_operation(self, heap, plan);
        let governed = answering != self.nil;
        if governed {
            child.stack.push(answering);
            nargs += 1;
        }
        for operand in operands {
            if operand == NO_POSITION {
                continue;
            }
            let value = if operand & LEAF != 0 {
                rt_slot(heap, inputs, (operand & !LEAF) as usize)?
            } else {
                rt_slot(heap, results, operand as usize)?
            };
            child.stack.push(value);
            nargs += 1;
        }
        if takes_authority {
            child.stack.push(self.scratch[mark + 1]);
            nargs += 1;
        }
        self.scratch.truncate(mark);
        // ADR-020 H.3, B.3 (slice WS-F4.1): a family member's boundary frame over the entry's
        // receiver and arguments, its record begun, and copies of them for the entry above it.
        if transactional && !self.begin_member(heap, &mut child, scope, position, nargs)? {
            self.recycle_process(child);
            self.settle_unstarted(scope, position);
            return Ok(None);
        }
        if governed {
            self.activate_governed(heap, &mut child, nargs, ChildEntry::Callback)?;
            return Ok(Some(child));
        }
        // The corpus entry method (I: `#callbackStarted` first), through the method cache; a
        // hand-built image without it enters the callable directly.
        let entry = match self.callback_entry_selector(heap, nargs) {
            Some(selector) => {
                let class = self.class_of(heap, callable)?;
                self.lookup_cached(heap, class, selector)?
                    .map(|(method, _)| method)
            }
            None => None,
        };
        match entry {
            Some(method) => {
                crate::send::activate_method(self, heap, &mut child, method, nargs, Marker::None)?
            }
            None => activate_safe_callable_for(self, heap, &mut child, nargs, Some(creator))?,
        }
        Ok(Some(child))
    }

    /// Settles a claimed position that never started cancelled (Companion §4.5): its leases
    /// return, its tag credit stays with the operation, which hands it back when its record is
    /// freed. A transactional operation's owner is woken to pass it at its frontier
    /// (`unstarted_settled`; ADR-020 J.2, slice WS-A11.2).
    pub(crate) fn settle_unstarted(&self, scope: ScopeIdx, position: u32) {
        self.return_all(Holder::Invocation(scope, position));
        let sched = Arc::clone(&self.sched);
        let settled = self.ledger.settle_member(
            scope,
            position,
            &Settled::Cancelled(Oop::NULL),
            |pid| {
                sched.wake(pid);
            },
            |waiters| sched.wake_all(waiters),
        );
        if settled.is_some_and(|done| !done.settled) {
            self.unstarted_settled(scope, position);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Settlement support for the executor (D.3, D.6, E.7, F.4, F.6)
// ---------------------------------------------------------------------------------------------

/// How a structured child's result is judged at its result assembly (E.7, F.4, F.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultRule {
    /// Not a structured child: a future's result, for repeated sharing (§9.4).
    Repeated,
    /// A fork's result, a reduction's root: for the invoker (`validate_result`).
    Invoker(Principal),
    /// A collection's invocation (F.4): for the invoker, and — when the operation's result
    /// Array is fresh storage of a live allocation lease, allocated under the invoker's
    /// selected lease (§11.4) — for that lease's destination domain too (`Recipient::Owner`,
    /// B.4 step 5's premise for the runtime's write of the result into the Array). When the Array
    /// is an object of a shared region, allocated under the invoker's selected shared region, the
    /// result has to be admissible for repeated sharing as well (§4.21.2, §11.6).
    Collection(Principal, ScopeIdx),
    /// A reduction's intermediate: for the invocation that consumes it (`validate_structured`,
    /// §12.6).
    Consumer(Pid),
    /// A `parallelDo:` callback's result, discarded (§11.4).
    Discard,
}

impl Interpreter {
    /// The rule `process`'s result is judged by (see [`ResultRule`]), from the worker's
    /// operation cache (G.4).
    pub fn result_rule(&mut self, heap: &Heap, process: &Process) -> ResultRule {
        let scope = match (process.invocation, process.child) {
            (Some((scope, position)), _) => Some((scope, Some(position))),
            (None, Some(idx)) => self.ledger.fork_of(idx).map(|(scope, _)| (scope, None)),
            (None, None) => None,
        };
        let Some((scope, position)) = scope else {
            return ResultRule::Repeated;
        };
        let Some(op) = self.operation(heap, scope) else {
            return ResultRule::Repeated;
        };
        let r = &op.view;
        let invoker = Principal {
            pid: r.owner.0,
            actor: r.owner_actor,
        };
        match (r.kind, position) {
            (ScopeKind::Do, _) => ResultRule::Discard,
            (ScopeKind::Collect, Some(_)) => ResultRule::Collection(invoker, scope),
            (kind, Some(position)) if kind.is_reduction() => {
                match r.consumer.get(position as usize).copied() {
                    Some(consumer) if consumer != NO_POSITION => {
                        ResultRule::Consumer(Pid(r.base_pid.0 + u64::from(consumer)))
                    }
                    _ => ResultRule::Invoker(invoker),
                }
            }
            _ => ResultRule::Invoker(invoker),
        }
    }

    /// Judges a structured child's `result` by `rule` (B.4): `Ok` when it may reach its
    /// recipient.
    pub fn judge_result(
        &mut self,
        heap: &Heap,
        result: Oop,
        rule: ResultRule,
    ) -> Result<(), mt_authority::boundary::Violation> {
        match rule {
            ResultRule::Repeated => {
                mt_authority::boundary::validate(
                    heap,
                    &self.authority,
                    result,
                    mt_authority::Recipient::Repeated,
                    mt_authority::boundary::Mode::RepeatedSharing,
                )
                .verdict
            }
            ResultRule::Invoker(invoker) => {
                validate_result(heap, &self.authority, result, invoker).verdict
            }
            ResultRule::Collection(invoker, scope) => {
                let results_in = self.operation(heap, scope).map(|op| op.results_in);
                if results_in == Some(ResultsIn::Shared) {
                    // What may be shared repeatedly the invoker may have too.
                    return validate_shared_result(heap, &self.authority, result).verdict;
                }
                validate_result(heap, &self.authority, result, invoker).verdict?;
                // Only a result Array that was fresh storage when the worker read the operation
                // can be (storage allocated before never becomes fresh storage later); which
                // lease holds it, if any still does, is asked now.
                let results = match self.operation(heap, scope) {
                    Some(op) if op.results_in == ResultsIn::Fresh => op.view.results,
                    _ => return Ok(()),
                };
                let fresh = self.authority.read().fresh_storage_of(heap.tag(results));
                match fresh {
                    Some((_, destination)) => {
                        mt_authority::validate_store_into(
                            heap,
                            &self.authority,
                            result,
                            destination,
                            heap.tag(results),
                        )
                        .verdict
                    }
                    None => Ok(()),
                }
            }
            ResultRule::Consumer(pid) => {
                validate_structured(heap, &self.authority, result, pid, &[]).verdict
            }
            ResultRule::Discard => Ok(()),
        }
    }

    /// The settlement of member `position` of `scope` with `outcome`, after its leases returned
    /// and — for a fork — its outcome was published (D.3; inside settlement proper, allocating
    /// nothing): a collection's or reduction's result is written into its slot of the result
    /// Array by the runtime (F.4: the invoker cannot read the Array before the operation
    /// returns), then the scope records it (aggregate, word, readiness, count, owner's wake).
    /// Answers a reduction position this made ready. The result Array comes from the worker's
    /// operation cache (G.4); a collection's invocation that succeeded settles without the
    /// slab's lock unless it is the last ([`mt_ledger::Ledger::settle_succeeded`]), any other
    /// settlement under it.
    pub fn settle_structured_member(
        &mut self,
        heap: &mut Heap,
        scope: ScopeIdx,
        position: u32,
        outcome: &Settled,
    ) -> Option<u32> {
        if let Settled::Succeeded(value) = outcome
            && self.operation(heap, scope).is_some()
            && let Some(op) = self.operations.cached(scope)
        {
            let view = &op.view;
            let results = match view.kind {
                ScopeKind::Collect | ScopeKind::FixedTree | ScopeKind::Associative => view.results,
                _ => Oop::NULL,
            };
            if results.is_reference() {
                let _ = rt_set_slot(heap, results, position as usize, *value);
            }
            if matches!(view.kind, ScopeKind::Collect | ScopeKind::Do)
                && !view.chained
                && view.consumer.get(position as usize) == Some(&NO_POSITION)
            {
                let sched = &self.sched;
                self.ledger
                    .settle_succeeded(scope, &view.states, position, |waiters| {
                        sched.wake_all(waiters)
                    });
                return None;
            }
        }
        let sched = &self.sched;
        self.ledger
            .settle_member(
                scope,
                position,
                outcome,
                |pid| {
                    sched.wake(pid);
                },
                |waiters| sched.wake_all(waiters),
            )
            .and_then(|done| done.ready)
    }

    /// Whether `scope`'s block takes a `ChildAuthority` beyond its operands (from the worker's
    /// operation cache).
    pub(crate) fn takes_authority(&mut self, heap: &Heap, scope: ScopeIdx) -> bool {
        self.operation(heap, scope)
            .is_some_and(|op| op.takes_authority)
    }

    /// D.6: the structured operations `pid` owns when it ended fatally (`Step::Error`) are
    /// cancelled and closed — their members woken —, and the settlement waits until every member
    /// has settled: `Some(reason)` to park on (the settlement registered as the scope's waiter),
    /// `None` once nothing is unsettled, the records then freed (their recorded outcomes dropped:
    /// no continuation of the owner observes them) and their tag credits handed back.
    pub fn settle_owned_operations(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        pid: Pid,
    ) -> Option<WaitReason> {
        let owned = self.ledger.scopes_owned_by(pid);
        if owned.is_empty() {
            return None;
        }
        for &scope in &owned {
            self.ledger.close_scope(scope);
            self.cancel_structured(scope, CancelSource::Fatal);
        }
        for &scope in &owned {
            if self.ledger.scope_state(scope) != Some(ScopeState::Settled)
                && self.ledger.push_scope_waiter(scope, pid)
            {
                return Some(WaitReason::Scope(scope));
            }
        }
        for scope in owned {
            // A transfer collection's endpoints are abandoned and its escrowed units discarded
            // (§11.9.4) before its record goes; its plan's leases return (B.6).
            self.dispose_endpoints(heap, process, scope);
            self.end_operation_plan(scope);
            // ADR-020 M (slice WS-F4.1): a family orphaned at its owner's fatal end goes with it.
            self.world.remove_family(scope);
            if let Some(credits) = self.ledger.free_scope(scope) {
                self.authority.return_tag_credits(credits);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Child authorities and diagnostics
// ---------------------------------------------------------------------------------------------

/// `ChildAuthority >> allocationNamed:`, `allocations`, `leases` (`childAuthorityAt`, ADR-018
/// E.1): the holder only (`OwnershipError`). `allocationNamed: aSymbol` answers the
/// `AllocationLease` the plan named so (`KeyNotFound` otherwise), `allocations` the allocation
/// leases in plan order, `leases` every lease the child holds — its `BorrowLease`s, then its
/// `AllocationLease`s. The Arrays answered are fresh, in the holder's home region (C.2: never
/// fresh storage of a selected lease, which could not hold the runtime-protected handles).
pub fn prim_child_authority_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let authority = call.receiver(process);
    // Slice WS-RG: the runtime's own handle (runtime-protected), never a look-alike naming the
    // caller as its holder, whose Arrays name any object: its protected slots were answered.
    if !interp.is_instance_of_well_known(heap, authority, w::CHILD_AUTHORITY)
        || heap.len(authority) < child_authority::SLOT_COUNT
        || heap.tag(authority) != Tag::RUNTIME
    {
        return Ok(PrimResult::Fail);
    }
    if owner_slot(heap, authority, child_authority::HOLDER) != Some(process.pid) {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            w::OWNERSHIP_ERROR,
            "a ChildAuthority is usable by its holder only",
        );
    }
    let nil = interp.nil;
    let array_len = |heap: &Heap, slot| {
        rt_slot(heap, authority, slot)
            .ok()
            .filter(|a| a.is_reference() && *a != nil)
            .map_or(0, |a| heap.len(a))
    };
    if call.arity == 1 {
        let wanted = call.arg(process, 0);
        let names = rt_slot(heap, authority, child_authority::NAMES)?;
        let found = (0..array_len(heap, child_authority::NAMES)).find(|&i| {
            rt_slot(heap, names, i).is_ok_and(|name| interp.same_name(heap, name, wanted))
        });
        return match found {
            Some(i) => {
                let allocations = rt_slot(heap, authority, child_authority::ALLOCATIONS)?;
                ret(rt_slot(heap, allocations, i)?)
            }
            None => interp.signal_from_primitive(
                heap,
                process,
                call,
                "KeyNotFound",
                "the plan named no allocation lease so",
            ),
        };
    }
    let all = symbol_is(heap, call.selector(interp), b"leases");
    let borrows = if all {
        array_len(heap, child_authority::BORROWS)
    } else {
        0
    };
    let allocations = array_len(heap, child_authority::ALLOCATIONS);
    let answer = interp.new_runtime_array(heap, process, borrows + allocations)?;
    // The receiver is on the process's stack: current after the allocation.
    let authority = call.receiver(process);
    let mut at = 0;
    for (slot, len) in [
        (child_authority::BORROWS, borrows),
        (child_authority::ALLOCATIONS, allocations),
    ] {
        if len == 0 {
            continue;
        }
        let from = rt_slot(heap, authority, slot)?;
        for i in 0..len {
            let handle = rt_slot(heap, from, i)?;
            rt_set_slot(heap, answer, at, handle)?;
            at += 1;
        }
    }
    ret(answer)
}

/// `SafeCallable >> privateLeaseGranted` (`callbackLeaseGranted`, ADR-018 B.7, I): an invocation
/// of an operation that lends sequentially arrives at `#leaseGranted` as it starts, after
/// `#callbackStarted` — its grant was made as it was materialised, once its predecessor had
/// settled and returned —; a hold re-executes the primitive. Any other process passes at once.
/// Answers the receiver.
pub fn prim_callback_lease_granted(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if !interp.is_instance_of_well_known(heap, call.receiver(process), w::SAFE_CALLABLE) {
        return Ok(PrimResult::Fail);
    }
    if let Some((scope, _)) = process.invocation
        && interp.world.lends_sequentially(scope)
        && let Some(out) = interp.runtime_checkpoint(heap, process, call, "leaseGranted", true)
    {
        return out;
    }
    ret(call.receiver(process))
}

/// scope, collection or reduction — counts and pids, never contents.
pub fn prim_scopes_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let rows = interp.ledger.scopes_snapshot();
    let outer = interp.new_array(heap, process, rows.len())?;
    let mark = interp.scratch.len();
    interp.scratch.push(outer);
    for (i, row) in rows.iter().enumerate() {
        let kind = interp.intern(heap, process, row.kind.symbol().as_bytes())?;
        interp.scratch.push(kind);
        let state = interp.intern(heap, process, row.state.symbol().as_bytes())?;
        interp.scratch.push(state);
        let array = interp.new_array(heap, process, 6)?;
        let state = interp.scratch.pop().expect("pushed above");
        let kind = interp.scratch.pop().expect("pushed above");
        let cancelled = interp.boolean(row.cancelled);
        for (slot, value) in [
            (0, kind),
            (1, state),
            (2, small(row.owner.as_small())),
            (3, small(i64::from(row.positions))),
            (4, small(i64::from(row.unsettled))),
            (5, cancelled),
        ] {
            rt_set_slot(heap, array, slot, value)?;
        }
        heap.set_tag(array, Tag::VALUE);
        let outer = interp.scratch[mark];
        rt_set_slot(heap, outer, i, array)?;
    }
    let outer = interp.scratch[mark];
    interp.scratch.truncate(mark);
    heap.set_tag(outer, Tag::VALUE);
    ret(outer)
}

// ---------------------------------------------------------------------------------------------
// Not in round 1
// ---------------------------------------------------------------------------------------------

/// The interim answer of the primitives ADR-018's round 2 fills: fail into the method body.
fn unavailable() -> Out {
    Ok(PrimResult::Fail)
}

/// `ScopedResult >> value` (`scopedResultValue`, ADR-018 E.7): implemented by
/// `mt_facilities::structured`, beside the future observation it shares (the materialisation of
/// packed records and the reconstruction of descriptions live there); this entry fails.
pub fn prim_scoped_result_value(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `ScopedResult >> outcome` (`scopedResultOutcome`, ADR-018 E.7): implemented by
/// `mt_facilities::structured`; this entry fails.
pub fn prim_scoped_result_outcome(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `Array >> regionAt:` (`arrayRegionAt`; §11.9.3, §4.17.5): a handle on the region of the unit that was handed
/// over at a position of the receiver, for the domain that has received it and owns it still. Reads
/// nothing of the receiver, so that no grant over it suspends the answer. `nil` for an index that the
/// result doesn't have. Fails for an Array that is no result of a handoff (a copy, for example) and for
/// every other execution; the body signals `OwnershipError`.
pub fn prim_array_region_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !receiver.is_reference() {
        return Ok(PrimResult::Fail);
    }
    let noted = (interp.world.handed_off).of(&interp.shared_heap, receiver);
    let Some(noted) =
        noted.filter(|noted| noted.recipient == Principal::of(&process.authority).domain())
    else {
        return Ok(PrimResult::Fail);
    };
    let index = (call.arg(process, 0).small_integer_value())
        .and_then(|index| usize::try_from(index.checked_sub(1)?).ok());
    let Some(&region) = index.and_then(|index| noted.regions.get(index)) else {
        return Ok(PrimResult::Return(interp.nil));
    };
    if !interp.authority.has_control_of(&process.authority, region) {
        return Ok(PrimResult::Fail);
    }
    (interp.region_handle(heap, process, region)).map(PrimResult::Return)
}

/// `Array >> asReadOnlyCopy` (`arrayAsReadOnlyCopy`, ADR-018 F.7; WS-C5): a fresh read-only
/// identity Array (tag 1) holding the receiver's elements, the kernel's
/// slices for `parallelSort:` and the read-only Arrays a composed `CapturePlan` or a value may
/// hold (ADR-013 open question 4). The receiver is read through the barrier as a whole
/// (`resolve_object`, range-aware: `OwnershipError` before any effect when the process may not
/// read every slot). The copy is allocated as a runtime object in the process's home region
/// whatever allocation domain is selected (ADR-018 C.2) and then marked read-only: it belongs to
/// no domain, every process may read it, its writes fail with `ImmutableError`, and the boundary
/// engine validates its elements one by one wherever it crosses (rule 2 of
/// `mt_authority::boundary`) — so it launders nothing: a process-owned element still stops it at
/// every boundary, and a store of it into fresh or borrowed storage still validates each element
/// for the destination (B.4 step 5). An allocation the heap refuses is `ResourceExhausted` at the
/// send (C.6). Fails into the method body for a receiver that is not an `Array`.
pub fn prim_array_as_read_only_copy(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !receiver.is_reference() || !interp.is_instance_of_well_known(heap, receiver, w::ARRAY) {
        return Ok(PrimResult::Fail);
    }
    if let Err(f) = crate::local_grants::resolve_object_of(
        interp,
        heap,
        process,
        receiver,
        mt_authority::Access::Read,
    ) {
        return Ok(crate::primitives::fault(interp, heap, process, call, f));
    }
    let len = interp.logical_len(heap, receiver);
    let copy = interp.new_runtime_array(heap, process, len)?;
    // The allocation may have moved the receiver: re-read it from the frame.
    let receiver = call.receiver(process);
    // ADR-019 C.11: inside an attempt the copy is the attempt's own allocation, and the elements
    // of an owner-only receiver are read with the plain loads the attempt's mode itself makes
    // (C.1). A region-0 receiver, which `resolve_object` admits as `Resolution::Plain`, and a
    // shared region's (`Resolution::Shared`) hold shared locations, read slot by slot through the
    // process's mode — `Plain`'s versioned reads, an attempt's view, a conflict retrying it
    // (J.3; `resolve_object`'s audit, WS-A9.4).
    let shared = mt_authority::shares(&interp.authority, heap, receiver);
    if shared {
        // The allocation was a point at which this worker may have stopped, and a loan may have begun.
        let read = mt_authority::Access::Read;
        if let Err(f) = crate::local_grants::resolve_again(interp, heap, process, receiver, read) {
            interp.refund_refused(heap, process, copy);
            return Ok(crate::primitives::fault(interp, heap, process, call, f));
        }
        // No resize reaches an object of a shared region; if one did, the copy would begin again.
        if interp.logical_len(heap, receiver) != len {
            interp.refund_refused(heap, process, copy);
            return prim_array_as_read_only_copy(interp, heap, process, call);
        }
    }
    for i in 0..len {
        let element = if shared {
            let read = mt_authority::read_shared_location_trusted(
                &mut <crate::transactions::InAttempt as crate::transactions::Mode>::access(
                    &mut process.attempt,
                ),
                &interp.authority,
                heap,
                receiver,
                i,
                mt_authority::Trusted::primitive(),
            );
            match read {
                Ok(element) => element,
                Err(f) => return Ok(crate::primitives::fault(interp, heap, process, call, f)),
            }
        } else {
            rt_slot(heap, receiver, i)?
        };
        rt_set_slot(heap, copy, i, element)?;
    }
    heap.set_tag(copy, Tag::VALUE);
    ret(copy)
}
