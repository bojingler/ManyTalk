//! Closed-child families (ADR-020 B.3–B.5, C.6, D, E, F.1, F.3, H; §20.1–20.13, §16.7; Companion
//! §2.3–2.6, §4.6): transaction-compatible `parallelCollect:`, `parallelDo:` and reductions inside
//! a transaction, whose invocations are **members** of a family with their parent, the attempt
//! that admitted the operation. Implemented beside `structured`, whose admission, join and
//! delivery they extend, as `transactions` is beside the interpreter loop.
//!
//! # What slice WS-F4.1 builds (round 1, M6a: serial members, J.1)
//!
//! - **Admission inside an attempt** (H.2; `structured`'s transactional branch of
//!   `admit_positions`): the input snapshot, the result Array, the minimal failure and the
//!   members' `Process` objects — one per position, in an Array the scope record keeps (B.5,
//!   C-6-005) — allocated by the owner in the parent attempt's chunks; the parent's redo buffer and
//!   read set frozen into the family (P and R_P, `tm::FrozenRedo::freeze`), the family's `rv` the
//!   parent's, the transaction's `TxRoot` created at its first family, the family held by the
//!   parent's `Attempt::operation` and by the world for the drivers (`Interpreter::found_family`);
//!   the scope record `transactional`, its readiness serial (`Ledger::make_transactional`; the
//!   window's since WS-F4.2). The plan's grants are transaction-local grants of the transaction
//!   held by the invocations (H.2, I; slice WS-A10.2, `plans`' module documentation), returned by
//!   the owner at each member's establishment, the operation's own at its end, an abandoned
//!   operation's once every member has stopped (I.6, `Interpreter::return_member_grants`,
//!   `Interpreter::return_operation_grants`); `#collectTransfer` is refused with §11.9.6's message
//!   before its empty-input path (H.7).
//! - **Members** (H.3, B.3–B.5): a driver materialises a ready position with its preallocated
//!   `Process` object (no allocation), pushes a `NativeKind::ChildBoundary` frame below the corpus
//!   entry and begins the member's record (`Interpreter::begin_member`): a fresh label, the
//!   transaction's age, the parent's label, the family's `rv` and the parent's code epoch, the
//!   member's own `EntryCheckpoint`, its `MemberLink` (every member a head under M6a's window of
//!   0; the head or a candidate since WS-F4.2, below). Its reads go through the family's view
//!   (`transactions::tx`), its label opens with a nested first chunk.
//! - **Completion and hand-in** (D.1, F.1–F.3, B.4): the callback's value — validated for its
//!   recipient (ADR-018 F.4), the verdict a witness entry —, an exception crossing the boundary —
//!   encoded in the member's view by `TxHooks::export` (under its report label since WS-X2.1) —,
//!   or an accepted cancellation becomes the candidate outcome; the member arrives at
//!   `#childCompleted`, swaps its entry state back in (so its process refers into its chunks no
//!   more), detaches its labels, hands its record and outcome to its slot under the family's lock,
//!   wakes the owner and parks on `WaitReason::Turn` ([`Interpreter::hand_in`]).
//! - **The acceptor** (D.1–D.4; [`Interpreter::run_acceptor`]) in the owner's join step: while the
//!   frontier's slot is complete, the family extension and the validation
//!   (`tm::validate_contribution`: D.2's items 1 to 3 — item 2, a candidate's datums, since
//!   WS-T4.2 —, which no head fails; item 4, the code epoch, here), then the establishment — a
//!   success merged (its redo into D, its reads into R_est, its undo entries, `afterCommit:`
//!   blocks and quota charges appended to the parent's, its chunks relabelled into the parent's
//!   label, its result into the result Array), a failure or cancellation discarded with its reads
//!   kept as its witness and its entry in the aggregate, the derived decision taken (E.4), the
//!   next position made ready and a driver requested (K.4), `#childEstablished` — or the
//!   invalidation (`#childInvalidated`, E.1). Once every position is established and every member
//!   settled, the fold (C.6, `tm::Tx::fold`) and M4's delivery (H.4).
//! - **Recovery** (E): a member whose own read went stale re-executes itself with the same
//!   `Process` (E.1–E.2; `Interpreter::member_conflict`), an invalid contribution is re-executed
//!   after the owner's discard; a doom (`TxRoot::doom`, first writer wins) stops every member —
//!   in M6a the one that runs detects it itself, and the others meet it at their hand-in, their
//!   wake or their re-execution (no poll at the code epoch's sites: `code_changed`) — and the
//!   owner, once every member settled, releases the operation and retries its whole outer attempt with
//!   the root's wait (E.3), or abandons as a member when it is one (H.6); E.5's consumed request
//!   is noted in the attempt and re-armed by every rollback but the cancellation's own.
//! - **Nested operations** (H.6): a member admitting an operation is the parent of a nested family
//!   (`TxFamily::nested_in`), whose view chain reaches the outer family's D and P.
//!
//! # What slice WS-X2.1 adds: the member's failure (ADR-020 F.2, F.5, F.6)
//!
//! A member's exception is encoded in its view for `Recipient::AbortBoundary { attempt: its label,
//! receiving: the invoker's domain }` — a reference into its own chunks, a delegated allocation
//! under its lease included, is refused (F-34.3-103), its `Process` object, allocated in the
//! parent's chunks, survives with its identity (C-6-006) —, its boundary verdicts recorded in its
//! witness log (D.3), under a **report label** of its own: opened above the member's label for the
//! encoding and closed after it, kept in the record until the hand-in and in the contribution
//! after it; the establishment of the failure relabels it into the parent's label (§19.9), an
//! invalidation, an abandonment and every other outcome discard it. A member has no reservation:
//! under exhaustion its aggregate entry carries the minimal record (F.6), and a read of its export
//! past its read set's bound hands in an exhaustion.
//!
//! # What slice WS-F4.2 adds: the window, candidates and promotion (M6b; ADR-020 J, K, C.3, E.3)
//!
//! - **The window** (J.2, K.4): position *q* is ready once *q* ≤ frontier + W and its operands are
//!   established results — `--speculation-window N`, default [`crate::DEFAULT_SPECULATION_WINDOW`]
//!   (16, the drivers' claim chunk), 0 M6a's serial readiness, and 0 for an operation a sequential
//!   lending chains, whose members stay heads (H.5) — kept by the ledger
//!   (`Ledger::make_transactional`, `Ledger::establish_position`), which hands the ready positions
//!   to the drivers lowest first; an establishment that brings positions into the window requests
//!   drivers for them outside every lock (`Interpreter::request_family_drivers`).
//! - **Candidates** (C.3, D.5): a member starts as the head when every predecessor is established
//!   and as a **candidate** otherwise — under a window of 0 always as the head, since a position
//!   is ready there only once its predecessor's success is established (H.5; slice WS-K23) —, its
//!   mode decided and published in its slot under the slot lock (`start_running`), fixed until its
//!   promotion. A candidate reads its own redo, P, the parent's chain and the base — never D —
//!   recording a datum of every read its view answers (WS-T4.2's `tm::Tx::with_view`), keeps its
//!   `rv` private, completes, hands in and waits on `#turn` as a head does; its contribution is
//!   validated with D.2's item 2 too, and a failed one
//!   re-executes as the head (E.1–E.2). Its failure derives no cancellation before its
//!   establishment, and a completed candidate keeps its own outcome under a later derived decision
//!   (E.4, D35 stream default 13).
//! - **Its turn** (J.3): after each establishment the owner sets the turn flag of the frontier's
//!   running candidate and wakes it (`Interpreter::signal_turn`); the member validates at its next
//!   quantum's poll (`Interpreter::poll_member`, `Interpreter::promote`: `tm::validate_promotion`)
//!   and continues as the head — `#childPromoted` —, or discards itself and re-executes as the
//!   head, or dooms the transaction. A candidate spinning on what its predecessor writes is
//!   promoted or restarted at its turn, never left spinning. The frontier's position settled
//!   without running — the derived decision reached it unclaimed — is passed so that a later
//!   contribution never waits behind it (`pass_unstarted`).
//! - **The turn waits** (J.3, H.6): a candidate's nested admission parks on `WaitReason::Turn`
//!   until its promotion ([`Interpreter::park_for_turn`]); an access whose verdict a preceding
//!   position's grant decides parks before the verdict reaches its evaluation — the barrier's
//!   `AccessFault::Turn`, a bytecode under a `ReExecute { Turn }` frame
//!   (`Interpreter::wait_for_turn`), a primitive under its `Resend` frame, a `SharedStorage` access
//!   in `mt_facilities::shared` — and executes again after its promotion under the authority then
//!   applicable. `atomicNested:` does not park. A candidate's witness log past its bound discards
//!   the execution and waits for its turn to re-execute as the head (`ChildPhase::Restart`; F.6's
//!   first bullet).
//! - **The doom poll** (E.3's note): a member polls its transaction's doom — and a candidate its
//!   turn flag — once per quantum, the safepoint every running process reaches anyway, at the start
//!   of `Interpreter::run_for`: the sends and backward jumps of a head's and an outer attempt's
//!   loops pay nothing for it.
//!
//! # What slice WS-A11.2 adds: members establishing themselves
//!
//! ADR-020 D.1, C.2, J.3 and K.4 as amended by ADR-021 (the amendment at the end of ADR-020):
//!
//! - **The acceptor's role** (`TxFamily::acceptor`): under the parallel executor with no script
//!   installed (`self_establishing`), a member's hand-in marks its position complete in the
//!   operation's shared states and takes the role when it is free (`accept_as_member`): it
//!   establishes the frontier's complete successes — its own and those after it — that touch
//!   neither the parent's record nor a grant (`member_may_establish`) and are valid
//!   (`establish_by_member`), and leaves everything else to the owner, which it wakes; when the
//!   frontier's member has not completed it leaves the role and looks once more. The owner takes
//!   the role for each pass of its join step (`run_acceptor`) and sleeps in its join otherwise.
//!   Under the reference executor and under a script the owner establishes everything, as M6
//!   built it.
//! - **A member's wait** (`await_establishment`): one whose hand-in found the role taken — its
//!   contribution one a member may establish, its pool's workers at least half the window, its
//!   body at most `AWAIT_STEPS` steps — watches the frontier for at most `AWAIT_SPIN` while it is
//!   at most `AWAIT_DISTANCE` establishments away and settles unwoken once established; one that
//!   parks marks its slot parked
//!   (`TxFamily::parked`) under the slot's lock, and an establishment by a member wakes only a
//!   parked member.
//! - **The slots** are striped (`mt_process::family::Slots`); a member's mode is decided from the
//!   frontier under its own slot's lock (`start_running`), the head under a window of 0 (`is_head`,
//!   slice WS-K23); a transactional operation's driver
//!   claims one position at a time (`Executor::run_family_driver`); a claimed frontier position
//!   that settles without starting behind a started member wakes the owner
//!   (`unstarted_settled`).

use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use mt_authority::ModeFault;
use mt_authority::boundary::{Recipient, Violation, validate_result, validate_structured};
use mt_authority::tm::{
    self, Conflict, Decided, Decider, Tx, Validation, VerdictEntry, VerdictOp, VerdictOutcome,
    VerdictSubject, ViewRef,
};
use mt_core::layout::{process_object, well_known_classes as w};
use mt_core::no_alloc::NoAllocZone;
use mt_core::{AllocationClass, Oop, Pid, ScopeIdx, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{
    CancelSource, Establishment, FailureEntry, MinimalFailure, Reason, ScopeKind, ScopeState, flags,
};
use mt_process::attempt::{EntryCheckpoint, Labels};
use mt_process::family::{Contribution, FrozenView, MemberOutcome, Slot, TxFamily, TxRoot};
use mt_process::{
    Attempt, ChildPhase, ExitTransfer, Failed, FrameKind, Marker, MemberLink, MemberMode,
    NativeKind, Pending, Process, RetryWait, Termination, WaitReason,
};

use crate::answer_plans::{self, ChildEntry};
use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_set_slot, rt_slot, small};
use crate::structured::ResultRule;
use crate::transactions::Export;
use crate::{Interpreter, Step, VmError};

/// What a primitive answers.
type Out = Result<PrimResult, VmError>;

/// The owner's arrivals that a hold can interrupt (ADR-020 P; `TxFamily::arrival`): the join frame
/// keeps no phase (D.1), so the family records which arrival a released hold re-arrives at — the
/// scheduler records a held arrival's pass at its re-arrival.
/// How far behind its position the frontier may be for a member whose hand-in found the acceptor's
/// role taken to wait for its establishment without parking (`await_establishment`; slice
/// WS-A11.2): a few establishments.
const AWAIT_DISTANCE: u32 = 8;

/// How long such a member waits before it parks (`await_establishment`).
const AWAIT_SPIN: std::time::Duration = std::time::Duration::from_micros(30);

/// The longest body, in interpreter steps since its invocation began, whose member waits
/// unparked for its establishment (`await_establishment`): a park, its wake and the step to settle
/// cost a short body much of its own time, a long one little, and a long body's predecessors
/// finish late enough that its wait would keep a worker from a ready position.
const AWAIT_STEPS: u64 = 2048;

const ARRIVALS: [&str; 4] = ["", "childEstablished", "childInvalidated", "familyDoomed"];
const ARRIVAL_ESTABLISHED: u8 = 1;
const ARRIVAL_INVALIDATED: u8 = 2;
const ARRIVAL_DOOMED: u8 = 3;

/// `collectionRun` inside an attempt (ADR-020 H.1, H.2; the row's `fun_in_attempt`, slice
/// WS-F4.1): the transactional admission of a parallel collection's family — `#collectTransfer`
/// refused with §11.9.6's message before its empty-input path (H.7). Without an attempt record —
/// the rest of the step that ended an attempt, a `Process.txn` a test set by hand — the send is
/// ordinary execution's: the row's ordinary function. On the branch TESSERA (ADR-019 B.12 as
/// amended for ADR-T01 H3) refused before effect while a step limit is live
/// (`refuse_family_under_step_limit`), and (C.12 as amended for ADR-T01 H14) while the attempt
/// records its owned reads (`refuse_family_while_recording_reads`).
pub fn prim_collection_run_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if process.attempt.is_none() {
        return crate::structured::prim_collection_run(interp, heap, process, call);
    }
    // ADR-019 B.12 as amended for ADR-T01 H3 (TESSERA): no family starts under a step limit,
    // paused or not (B.12 as amended again, T47).
    if process.has_live_meter() {
        return refuse_family_under_step_limit(
            interp,
            heap,
            process,
            call,
            "parallelCollect: and parallelDo: (primitive collectionRun)",
        );
    }
    // ADR-019 C.12 as amended for ADR-T01 H14 (TESSERA): nor while the attempt records its owned
    // reads.
    if records_owned_reads(process) {
        return refuse_family_while_recording_reads(
            interp,
            heap,
            process,
            call,
            "parallelCollect: and parallelDo: (primitive collectionRun)",
        );
    }
    // H.6, J.3 (slice WS-F4.2): a candidate admits a nested operation only at its turn.
    if Interpreter::candidate_scope(process).is_some() {
        return Ok(interp.park_for_turn(process));
    }
    crate::structured::collection_run(interp, heap, process, call, true)
}

/// `reductionRun` inside an attempt (ADR-020 H.1, K.4; the row's `fun_in_attempt`, slice
/// WS-F4.1): the transactional admission of a reduction's family, whose combining nodes are members
/// established in left-to-right postorder (§12.5), as [`prim_collection_run_in_attempt`] — under
/// a live step limit (TESSERA, ADR-T01 H3) and while the attempt records its owned reads (H14)
/// refused as it is.
pub fn prim_reduction_run_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if process.attempt.is_none() {
        return crate::structured::prim_reduction_run(interp, heap, process, call);
    }
    if process.has_live_meter() {
        return refuse_family_under_step_limit(
            interp,
            heap,
            process,
            call,
            "parallelReduceFixed:initial: and parallelReduce:initial: (primitive reductionRun)",
        );
    }
    if records_owned_reads(process) {
        return refuse_family_while_recording_reads(
            interp,
            heap,
            process,
            call,
            "parallelReduceFixed:initial: and parallelReduce:initial: (primitive reductionRun)",
        );
    }
    if Interpreter::candidate_scope(process).is_some() {
        return Ok(interp.park_for_turn(process));
    }
    crate::structured::reduction_run(interp, heap, process, call, true)
}

/// The refusal of a family's start inside a step limit (ADR-019 B.12 as amended for ADR-T01 H3,
/// TESSERA; slice tessera-hood-steplimit): while a `Transaction stepLimit:during:` limit is live,
/// `collectionRun` and `reductionRun` — the two rows whose attempt functions admit a family
/// (H.1) — signal `TransactionEffectError` before effect, as `scopeRun` and `scopeFork` refuse a
/// task scope inside a transaction: a member runs in a process of its own, whose steps the limit
/// does not count (the recorded gap, ADR-T01 G item 3). Members started earlier in the attempt,
/// outside the region, ran uncounted; their operation's join returned before the region's send
/// ran.
fn refuse_family_under_step_limit(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    what: &str,
) -> Out {
    let message = format!(
        "{what} inside Transaction stepLimit:during: would start family members, whose steps the limit does not count (ADR-019 B.12)"
    );
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::TRANSACTION_EFFECT_ERROR,
        &message,
    )
}

/// Whether `process`'s attempt records its owned reads (ADR-019 C.12 as amended for ADR-T01 H14,
/// TESSERA; `Transaction recordReads`).
fn records_owned_reads(process: &Process) -> bool {
    process
        .attempt
        .as_deref()
        .is_some_and(|attempt| attempt.owned_reads.recording())
}

/// The refusal of a family's start while the attempt records its owned reads (ADR-019 C.12 as
/// amended for ADR-T01 H14, TESSERA; slice tessera-hood-readset): `collectionRun` and
/// `reductionRun` signal `TransactionEffectError` before effect, as under a step limit (B.12).
/// A member runs in a process of its own, with a record of its own that its hand-in gives to the
/// family: its reads would never reach the parent's owned reads, and a turn that read through its
/// members would answer a read set short of them. Members started earlier in the attempt, before
/// `recordReads`, ran unrecorded; their operation's join returned before it could be sent.
fn refuse_family_while_recording_reads(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    what: &str,
) -> Out {
    let message = format!(
        "{what} inside a transaction that records its owned reads (Transaction recordReads) would start family members, whose reads the record does not see (ADR-019 C.12)"
    );
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::TRANSACTION_EFFECT_ERROR,
        &message,
    )
}

/// `callbackLeaseGranted` inside an attempt (ADR-020 H.1, H.5, I.5, O; slices WS-F4.1, WS-A10.2):
/// a family member's acceptance of its sequential grant at its start — its corpus entry sends it
/// after `#callbackStarted`, inside the member's attempt — first installs the transaction-local
/// grant a sequential lending gives its position, doomed or held by a pending count
/// (`Interpreter::begin_sequential_grant`), then passes as outside, arriving at `#leaseGranted`;
/// anywhere else inside an attempt it stays refused before effect with `TransactionEffectError`,
/// as the effect gate refused it while the row was `Forbidden`.
pub fn prim_callback_lease_granted_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let member = process
        .attempt
        .as_deref()
        .is_none_or(|attempt| attempt.member.is_some());
    if member {
        // ADR-020 H.5, I.5 (slice WS-A10.2): a sequential lending's member installs its
        // transaction-local grant here, or is doomed or held by a pending count.
        if interp.is_instance_of_well_known(heap, call.receiver(process), w::SAFE_CALLABLE)
            && let Some(out) = interp.begin_sequential_grant(heap, process)
        {
            return out;
        }
        return crate::structured::prim_callback_lease_granted(interp, heap, process, call);
    }
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::TRANSACTION_EFFECT_ERROR,
        "#privateLeaseGranted (primitive callbackLeaseGranted) inside a transaction: the acceptance of a sequential grant belongs to a family member's start (ADR-020 H.1; §16.6)",
    )
}

/// How a member's outcome completed before its hand-in.
enum Completed {
    /// Normalised: the frame's transfer — the value on its operand stack, the exported failure
    /// (a description or a packed minimal record), the cancellation.
    Done(ExitTransfer),
    /// The completion ended otherwise: a conflict's recovery, an error.
    Step(Step),
}

impl Interpreter {
    // -----------------------------------------------------------------------------------------
    // Admission (H.2)
    // -----------------------------------------------------------------------------------------

    /// The members' `Process` objects of a transactional admission (ADR-020 B.5, H.2; C-6-005),
    /// allocated by the owner in the parent attempt's chunks before the compound acceptance — so
    /// the parent's rollback discards them with its structured-invocation state and a member's
    /// discard never takes one —, one per position with its pid (`base + i`) and band, in a
    /// runtime-protected Array the scope record keeps. Answers the Array.
    pub(crate) fn member_processes(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        base: Pid,
        count: u32,
        band: u8,
    ) -> Result<Oop, VmError> {
        let array = self.require_class(w::ARRAY)?;
        let mark = self.scratch.len();
        let built = (|| -> Result<Oop, VmError> {
            let processes = self.alloc(
                heap,
                process,
                AllocRequest::pointers(array, count as usize)
                    .with_tag(Tag::RUNTIME)
                    .in_class(AllocationClass::Admission),
            )?;
            self.scratch.push(processes);
            let Some(class) = self.well_known_class(w::PROCESS) else {
                return Ok(self.scratch[mark]);
            };
            for position in 0..count {
                let object = self.alloc(
                    heap,
                    process,
                    AllocRequest::pointers(class, process_object::SLOT_COUNT)
                        .with_tag(Tag::RUNTIME)
                        .in_class(AllocationClass::Admission),
                )?;
                let pid = Pid(base.0 + u64::from(position));
                rt_set_slot(heap, object, process_object::PID, small(pid.as_small()))?;
                rt_set_slot(heap, object, process_object::BAND, small(i64::from(band)))?;
                rt_set_slot(heap, self.scratch[mark], position as usize, object)?;
            }
            Ok(self.scratch[mark])
        })();
        self.scratch.truncate(mark);
        built
    }

    /// The parent's view frozen for its family (ADR-020 H.2, C.1): its redo buffer and its read
    /// set moved out, P and R_P — `None`, the parent's logs as they were, when the frozen forms
    /// could not be allocated (F.6), and the admission establishes nothing.
    pub(crate) fn freeze_parent(&self, process: &mut Process) -> Option<FrozenView> {
        let attempt = process.attempt.as_deref_mut()?;
        let redo = tm::FrozenRedo::freeze(&mut attempt.redo).ok()?;
        let reads = match tm::FrozenReads::freeze(&mut attempt.reads) {
            Ok(reads) => reads,
            Err(_) => {
                redo.thaw(&mut attempt.redo);
                return None;
            }
        };
        Some(FrozenView { redo, reads })
    }

    /// Founds the family of the transactional operation `scope` the parent `process` just admitted
    /// with `positions` positions under `window` (J.2: the record's, 0 for a chained operation)
    /// over its frozen view (ADR-020 H.2, C.2, H.6): the transaction's root — created at its first
    /// family, kept by its later ones and shared with its members —, the parent's innermost label
    /// and code epoch, the operation's pid block's base `base` (its members' pids, slice
    /// WS-A11.2), the family's `rv` the parent's, and, when the parent is itself a member, the
    /// nested link to its family. The parent's record holds the family in `Attempt::operation`
    /// (which traces it, M), the world for the drivers.
    pub(crate) fn found_family(
        &self,
        process: &mut Process,
        scope: ScopeIdx,
        positions: u32,
        window: u32,
        base: Pid,
        frozen: FrozenView,
    ) {
        let pid = Pid(process.pid);
        let Some(attempt) = process.attempt.as_deref_mut() else {
            return;
        };
        let (age, discards) = (attempt.age, attempt.discards);
        let root = Arc::clone(
            attempt
                .root
                .get_or_insert_with(|| Arc::new(TxRoot::new(age).discarded(discards))),
        );
        let mut family = TxFamily::new(
            root,
            attempt.innermost_label(),
            pid,
            scope,
            positions,
            window,
            attempt.rv,
            frozen,
        )
        .with_code_epoch(attempt.code_epoch)
        .with_base_pid(base);
        if let Some(link) = &attempt.member {
            family = family.nested_in(Arc::clone(&link.family), link.position);
        }
        let family = Arc::new(family);
        attempt.operation = Some(Arc::clone(&family));
        self.world.insert_family(scope, family);
    }

    // -----------------------------------------------------------------------------------------
    // Members (H.3, B.3–B.5)
    // -----------------------------------------------------------------------------------------

    /// A member's record (ADR-020 B.3) for position `position` of `family`, its boundary frame
    /// `boundary`: a fresh id and label, the transaction's age, the parent's label, the family's
    /// `rv`, the parent's code epoch at admission, its entry checkpoint, its link — in `mode`, the
    /// head or (M6b) a candidate, fixed at its start ([`mode_at`]; C.3, D.5's prior recording) —
    /// and the transaction's root.
    fn member_record(
        id: mt_core::AttemptId,
        boundary: mt_process::FrameRef,
        family: &Arc<TxFamily>,
        position: u32,
        checkpoint: EntryCheckpoint,
        mode: MemberMode,
    ) -> Attempt {
        let mut record = Attempt::new(
            id,
            boundary,
            id.0,
            family.rv.load(Ordering::SeqCst),
            family.code_epoch,
            checkpoint,
        )
        .retrying(family.root.age, 0);
        record.parent = Some(family.parent_label);
        record.member = Some(MemberLink {
            family: Arc::clone(family),
            position,
            mode,
        });
        record.root = Some(Arc::clone(&family.root));
        record
    }

    /// Begins the member at `position` of the transactional operation `scope` in `child`, whose
    /// stack ends with the receiver and `nargs` arguments of its corpus entry (ADR-020 H.3, B.3;
    /// called by the materialisation): pushes the `ChildBoundary` frame over them, marked
    /// `Marker::AbortBoundary`, begins the member's record in `child` (`Process.txn`, the
    /// attempt's epoch, the context's family) and pushes copies of the receiver and arguments,
    /// for the caller to activate the entry above the frame — which keeps the originals, so that
    /// a re-execution enters again from it (E.2). The record's label opens when the executor
    /// attaches it on the worker that runs the member. `false` when the family is gone (the
    /// operation abandoned meanwhile): the caller settles the position unstarted.
    pub(crate) fn begin_member(
        &mut self,
        heap: &Heap,
        child: &mut Process,
        scope: ScopeIdx,
        position: u32,
        nargs: usize,
    ) -> Result<bool, VmError> {
        let Some(family) = self.operation_family(heap, scope) else {
            return Ok(false);
        };
        if family.root.is_doomed() {
            return Ok(false);
        }
        let Some(id) = self.world.next_attempt_id() else {
            return Err(VmError::Layout(
                "the session's attempt ids are spent (ADR-019 A.1)",
            ));
        };
        let receiver_slot = child.stack.len() - nargs - 1;
        let name = if child.object.is_reference() {
            rt_slot(heap, child.object, process_object::NAME)?
        } else {
            Oop::NULL
        };
        child.epoch = id.0;
        let boundary = child.push_native(
            NativeKind::ChildBoundary {
                phase: ChildPhase::Body,
            },
            Marker::AbortBoundary,
            nargs,
        );
        let checkpoint = EntryCheckpoint::capture(child, receiver_slot, name);
        // ADR-020 C.3, J.2 (slice WS-F4.2): the head when every predecessor is established, a
        // candidate otherwise — decided and published in its slot under the slot lock, so that
        // the owner, which sets the turn flag of the frontier's running candidate under the same
        // lock after each establishment (J.3), never misses it.
        let mode = start_running(&family, position);
        let record = Self::member_record(id, boundary, &family, position, checkpoint, mode);
        child.attempt = Some(Box::new(record));
        child.txn = Some(id);
        child.authority.enter_transaction(family.root.age);
        for k in 0..=nargs {
            let value = child.stack[receiver_slot + k];
            child.stack.push(value);
        }
        Ok(true)
    }

    /// Activates a member's corpus entry over the receiver and `nargs` arguments on top of its
    /// stack (`SafeCallable >> privateCallback:` and its siblings, `#callbackStarted` first; a
    /// hand-built image without it enters the callable directly), above its `ChildBoundary`. With
    /// an answer plan (§19.12.6) the first argument is the plan, and the entry carries it.
    fn activate_member_entry(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        nargs: usize,
    ) -> Result<(), VmError> {
        let callable = process.stack[process.stack.len() - nargs - 1];
        let plan = process
            .invocation
            .and_then(|(scope, _)| self.operation(heap, scope))
            .map_or(Oop::NULL, |op| op.view.plan);
        if answer_plans::of_operation(self, heap, plan) != self.nil {
            return self.activate_governed(heap, process, nargs, ChildEntry::Callback);
        }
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
                crate::send::activate_method(self, heap, process, method, nargs, Marker::None)
            }
            None => crate::primitives::activate_safe_callable_for(self, heap, process, nargs, None),
        }
    }

    /// The `ChildBoundary` frame at `index` of a member, if any: where its record's boundary is.
    fn child_boundary(process: &Process) -> Option<usize> {
        let index = process
            .attempt
            .as_ref()
            .and_then(|attempt| process.live_index(attempt.boundary))
            .or_else(|| {
                process.frames.iter().position(|frame| {
                    matches!(
                        frame.kind,
                        FrameKind::Native(NativeKind::ChildBoundary { .. })
                    )
                })
            })?;
        matches!(
            process.frames[index].kind,
            FrameKind::Native(NativeKind::ChildBoundary { .. })
        )
        .then_some(index)
    }

    /// Records the transfer that reached a member's `ChildBoundary` frame at `index` (ADR-020 B.3,
    /// D.1, F.1, F.3): its phase becomes `Exit { transfer }`, replacing an earlier one — an
    /// exception escaping a cleanup replaces a cancellation, a candidate failure under F.1 (F.3's
    /// last paragraph) —; the frame stays the member's abort boundary until its outcome is
    /// complete.
    pub(crate) fn begin_child_exit(
        &mut self,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) {
        process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
            phase: ChildPhase::Exit { transfer },
        });
    }

    /// Steps a member's `ChildBoundary` frame, which is on top (ADR-020 B.3–B.4, D.1, E.1–E.3):
    /// the callback returned its value — the exit begins —, the outcome completes and is handed
    /// in, the member waits for its turn, re-executes, settles, or abandons a doomed transaction.
    pub(crate) fn step_child_boundary(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        phase: ChildPhase,
    ) -> Step {
        match phase {
            ChildPhase::Body => {
                let frame = process.frames[index];
                if process.stack.len() > frame.operand_base() {
                    // The entry returned the callback's value onto the frame's operand stack.
                    self.begin_child_exit(process, index, ExitTransfer::Normal);
                    return self.step_child_exit(heap, process, index, ExitTransfer::Normal);
                }
                let nargs = frame.num_temps as usize;
                for k in 0..=nargs {
                    let value = process.stack[frame.receiver_slot() + k];
                    process.stack.push(value);
                }
                match self.activate_member_entry(heap, process, nargs) {
                    Ok(()) => Step::Continue,
                    Err(e) => Step::Error(e),
                }
            }
            ChildPhase::Exit { transfer } => self.step_child_exit(heap, process, index, transfer),
            ChildPhase::Awaiting => self.step_child_awaiting(heap, process, index),
            ChildPhase::Reexecute => self.step_child_reexecute(heap, process, index),
            ChildPhase::Restart => self.step_child_restart(process, index),
            ChildPhase::Settling => self.step_child_settling(process, index),
            ChildPhase::Abandoning { detector } => {
                self.step_child_abandoning(heap, process, index, detector)
            }
        }
    }

    /// The exit of a member's callback (ADR-020 D.1, F.1–F.3, D.3): while the frame is still the
    /// member's abort boundary its candidate outcome completes in its view — a value validated for
    /// its recipient (ADR-018 F.4), an exception encoded by the export under the member's report
    /// label (F.2), a cancellation as it is —, recorded in the frame's transfer; then
    /// `#childCompleted` (a hold keeps the owner from establishing it, and a released hold
    /// re-arrives here) and the hand-in.
    fn step_child_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        if process.frames[index].marker == Marker::AbortBoundary {
            let completed = match transfer {
                ExitTransfer::Normal => self.complete_member_result(heap, process, index),
                ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(failed))) => {
                    self.complete_member_failure(heap, process, failed)
                }
                ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled)) => {
                    Ok(Completed::Done(transfer))
                }
                ExitTransfer::Pending(_) => {
                    return Step::Error(VmError::Layout(
                        "a transfer to a target below a member's boundary (ADR-020 B.3)",
                    ));
                }
            };
            let transfer = match completed {
                Ok(Completed::Done(transfer)) => transfer,
                Ok(Completed::Step(step)) => return step,
                Err(e) => return Step::Error(e),
            };
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Exit { transfer },
            });
            process.frames[index].marker = Marker::None;
        }
        // Unscripted under the parallel executor the pass needs neither the member's name nor its
        // frame (slice WS-A11.2, as `Checkpoint reach:`'s primitive passes, ADR-018 G.4).
        if !self.sched.pass_if_unscripted("childCompleted")
            && let Some(step) = self.frame_checkpoint(heap, process, "childCompleted")
        {
            return step;
        }
        self.hand_in(heap, process)
    }

    /// A member's success (ADR-018 F.4, E.7; ADR-020 D.3): its value judged for its recipient —
    /// the invoker, a reduction's consuming invocation, a lease's destination —, the verdict
    /// recorded as a witness entry (`record_verdict_of`); an inadmissible value is the member's
    /// safe boundary failure, exported as a crossing exception.
    fn complete_member_result(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Result<Completed, VmError> {
        let operand_base = process.frames[index].operand_base();
        let value = process.stack.get(operand_base).copied().unwrap_or(self.nil);
        let rule = self.result_rule(heap, process);
        let (verdict, recipient) = self.judge_member_result(heap, value, rule);
        if let Some(recipient) = recipient
            && value.is_reference()
        {
            crate::local_grants::record_verdict_of(
                process,
                VerdictEntry {
                    subject: VerdictSubject::Tag(heap.tag(value)),
                    op: VerdictOp::Boundary(recipient),
                    verdict: match verdict.verdict {
                        Ok(()) => VerdictOutcome::Admitted,
                        Err(violation) => VerdictOutcome::Boundary(violation),
                    },
                    decider: verdict.decider,
                },
            );
        }
        match verdict.verdict {
            Ok(()) => Ok(Completed::Done(ExitTransfer::Normal)),
            Err(violation) => {
                process.stack.truncate(operand_base);
                let class = self.require_class(w::BOUNDARY_VIOLATION)?;
                let exception = self.new_exception(heap, process, class, violation.describe())?;
                self.complete_member_failure(heap, process, exception.into())
            }
        }
    }

    /// `judge_result` with the decider and the recipient of the verdict (ADR-020 D.3): what a
    /// member's success is checked against.
    fn judge_member_result(
        &mut self,
        heap: &Heap,
        result: Oop,
        rule: ResultRule,
    ) -> (Decided<Result<(), Violation>>, Option<Recipient>) {
        let admitted = Decided::new(Ok(()), Decider::None);
        match rule {
            ResultRule::Discard => (admitted, None),
            ResultRule::Repeated => (
                mt_authority::boundary::validate(
                    heap,
                    &self.authority,
                    result,
                    Recipient::Repeated,
                    mt_authority::boundary::Mode::RepeatedSharing,
                ),
                Some(Recipient::Repeated),
            ),
            ResultRule::Invoker(invoker) => (
                validate_result(heap, &self.authority, result, invoker),
                Some(Recipient::Owner(invoker.domain())),
            ),
            ResultRule::Consumer(pid) => (
                validate_structured(heap, &self.authority, result, pid, &[]),
                Some(Recipient::Child(pid)),
            ),
            ResultRule::Collection(invoker, scope) => {
                let first = validate_result(heap, &self.authority, result, invoker);
                if first.verdict.is_err() {
                    return (first, Some(Recipient::Owner(invoker.domain())));
                }
                let results = match self.operation(heap, scope) {
                    Some(op) if op.results_fresh => op.view.results,
                    _ => return (first, Some(Recipient::Owner(invoker.domain()))),
                };
                let fresh = self.authority.read().fresh_storage_of(heap.tag(results));
                match fresh {
                    Some((_, destination)) => (
                        mt_authority::validate_store_into(
                            heap,
                            &self.authority,
                            result,
                            destination,
                            heap.tag(results),
                        ),
                        Some(Recipient::Owner(destination)),
                    ),
                    None => (first, Some(Recipient::Owner(invoker.domain()))),
                }
            }
        }
    }

    /// A member's candidate failure (ADR-020 F.1–F.2): the exception encoded in the member's view
    /// by `TxHooks::export` before anything is discarded — its reads of shared locations join the
    /// member's read set and witness, validated with them at its establishment, and its boundary
    /// verdicts its witness log (D.3) —, with `Recipient::AbortBoundary { attempt: the member's
    /// label, receiving: the invoker's domain }` ([`member_receiving_domain`]).
    ///
    /// **The report label** (F.2; slice WS-X2.1): the description is allocated under a fresh
    /// label opened above the member's own on its worker for the encoding and closed after it
    /// (A.5), so the member's discard, which takes its own label, never takes it; the record keeps
    /// it ([`Attempt::report`]) until the hand-in moves it into the contribution, whose
    /// establishment relabels it into the parent's label and whose invalidation or abandonment
    /// discards it. A minimal record and a retry keep nothing in it, which is discarded at once.
    /// A member has no reservation of its own: under exhaustion its export answers the minimal
    /// record its aggregate entry carries (F.5's last paragraph, F.6). A read the export could not
    /// make consistent recovers the member as the same conflict of its own does — a stale read of
    /// its own runs it again, one its parent's view holds (`Conflict::Doomed`) abandons it and
    /// retries the transaction (E.1–E.3) —, and one that could not join its read set hands in an
    /// exhaustion (F.6).
    ///
    /// [`member_receiving_domain`]: Interpreter::member_receiving_domain
    fn complete_member_failure(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Completed, VmError> {
        let Some(hooks) = self.tx_hooks else {
            return Err(VmError::Layout(
                "a member's boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        let Some(report) = self.world.next_attempt_id() else {
            return Err(VmError::Layout(
                "the session's attempt ids are spent (ADR-019 A.1)",
            ));
        };
        let worker = heap.worker();
        heap.begin_nested_attempt(worker, report);
        if let Some(attempt) = process.attempt.as_deref_mut() {
            attempt.report = Some(report);
        }
        let exported = (hooks.export)(self, heap, process, failed);
        let _ = heap.end_attempt(worker, report);
        // A layout error ends the member fatally, and its rollback discards the report label.
        let exported = exported?;
        if !matches!(exported, Export::Description { .. }) {
            if let Some(attempt) = process.attempt.as_deref_mut() {
                attempt.report = None;
            }
            let discarded = heap.discard_attempt(report);
            debug_assert!(discarded.is_ok(), "the report label is open on no worker");
        }
        Ok(match exported {
            Export::Description { description, .. } => Completed::Done(ExitTransfer::Pending(
                Pending::Terminate(Termination::Unhandled(description.into())),
            )),
            Export::Minimal { minimal, .. } => Completed::Done(ExitTransfer::Pending(
                Pending::Terminate(Termination::Unhandled(small(minimal.pack()).into())),
            )),
            Export::Retry(conflict) => Completed::Step(self.member_conflict(
                heap,
                process,
                RetryWait::None,
                Some(conflict),
            )),
            Export::Exhausted => Completed::Step(self.member_conflict(
                heap,
                process,
                RetryWait::None,
                Some(Conflict::Exhausted),
            )),
        })
    }

    /// The domain a family member's failure is delivered in (ADR-020 F.2; §19.4, §19.9): the
    /// invoker's — the operation's owner, its actor's during a turn —, whose aggregate entry it
    /// becomes and whose storage from before the operation may cross the member's abort as a
    /// surviving reference. `None` outside a family member or once its operation is gone.
    pub fn member_receiving_domain(
        &mut self,
        heap: &Heap,
        process: &Process,
    ) -> Option<mt_authority::Domain> {
        let (scope, _) = process.invocation?;
        process.attempt.as_deref()?.member.as_ref()?;
        let view = &self.operation(heap, scope)?.view;
        Some(
            mt_authority::Principal {
                pid: view.owner.0,
                actor: view.owner_actor,
            }
            .domain(),
        )
    }

    /// A member's hand-in (ADR-020 D.1, B.4; hand-over H9): its outcome complete — its unwinding
    /// and export done, `#childCompleted` passed —, it takes its candidate outcome off its
    /// boundary frame, hands its record and outcome to its slot under the family's lock, wakes the
    /// owner and parks on `WaitReason::Turn`. Before the hand-in it swaps its entry state back in,
    /// so that its process refers into its own chunks no more — a discard of the contribution
    /// would leave nothing dangling —, and detaches its labels from its worker, so that the next
    /// process there allocates in committed state and the owner may relabel or discard them. A
    /// member whose transaction is doomed by then — asked under the slot lock, after which an
    /// abandonment that dooms first and then empties the slots finds every hand-in — discards its
    /// contribution itself and settles abandoned (E.3), so that no contribution waits in a slot
    /// nobody empties any more.
    pub fn hand_in(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        let Some(index) = Self::child_boundary(process) else {
            return Step::Error(VmError::Layout(
                "a member's hand-in without its boundary frame (ADR-020 D.1)",
            ));
        };
        let FrameKind::Native(NativeKind::ChildBoundary {
            phase: ChildPhase::Exit { transfer },
        }) = process.frames[index].kind
        else {
            return Step::Error(VmError::Layout(
                "a member's hand-in before its exit (ADR-020 D.1)",
            ));
        };
        let operand_base = process.frames[index].operand_base();
        let pid = process.pid;
        let (outcome, payload, minimal) = match transfer {
            ExitTransfer::Normal => (
                MemberOutcome::Succeeded,
                process.stack.get(operand_base).copied().unwrap_or(self.nil),
                None,
            ),
            ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(failed))) => {
                let held = failed.exception;
                match held.small_integer_value() {
                    Some(packed) => (
                        MemberOutcome::Failed,
                        Oop::NULL,
                        Some(
                            MinimalFailure::unpack(packed)
                                .unwrap_or_else(|| {
                                    MinimalFailure::new(Reason::EncodingExhaustion, pid)
                                })
                                .with_origin(pid),
                        ),
                    ),
                    None => (MemberOutcome::Failed, held, None),
                }
            }
            ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled)) => {
                (MemberOutcome::Cancelled, Oop::NULL, None)
            }
            ExitTransfer::Pending(_) => {
                return Step::Error(VmError::Layout(
                    "a transfer to a target below a member's boundary (ADR-020 B.3)",
                ));
            }
        };
        process.stack.truncate(operand_base);
        self.hand_in_outcome(heap, process, index, outcome, payload, minimal)
    }

    /// The hand-in proper (see [`hand_in`](Self::hand_in)): `payload` is a root while it lies in
    /// the slot (the family is traced through its parent's record).
    fn hand_in_outcome(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        outcome: MemberOutcome,
        payload: Oop,
        minimal: Option<MinimalFailure>,
    ) -> Step {
        let Some((scope, position)) = process.invocation else {
            return Step::Error(VmError::Layout(
                "a member without its position (ADR-020 B.3)",
            ));
        };
        let Some(mut record) = process.attempt.take() else {
            return Step::Error(VmError::Layout("a member's hand-in without its record"));
        };
        // The entry state back into the process (C.4's checkpoint), the tentative vectors into
        // the record, which goes with them; the `Process` object's name is restored by whoever
        // discards the contribution.
        record.checkpoint.restore_into(process);
        let worker = heap.worker();
        for label in record
            .layers
            .iter()
            .rev()
            .map(|layer| layer.label)
            .chain(std::iter::once(record.id))
        {
            if heap.current_attempt(worker) == Some(label) {
                let _ = heap.end_attempt(worker, label);
            }
        }
        process.txn = None;
        process.epoch = 0;
        process.authority.leave_transaction();
        process.frames[index].marker = Marker::None;
        let Some(family) = record.member.as_ref().map(|link| Arc::clone(&link.family)) else {
            return Step::Error(VmError::Layout("a member's record without its link"));
        };
        // F.2 (slice WS-X2.1): the report label travels with the contribution from here on.
        let report = record.report.take();
        let contribution = Box::new(Contribution {
            record,
            outcome,
            payload,
            minimal,
            report,
        });
        // Who waits unparked for its establishment (slice WS-A11.2, `await_establishment`): a
        // member a member may establish — the owner, which establishes the others, needs a
        // worker —, after a short body, on a pool whose workers fill at least half the window — on
        // fewer a waiting member keeps a worker from the ready positions the window still holds.
        let self_establishing = self.self_establishing();
        let pool = self.operation(heap, scope).map(|op| op.view.pool);
        let may_wait = self_establishing
            && process.steps <= AWAIT_STEPS
            && self.member_may_establish(&family, position, &contribution)
            && pool.is_some_and(|pool| {
                let workers = self.sched.pool_workers(pool);
                workers > 1 && workers.saturating_mul(2) >= family.window
            });
        let refused = {
            let mut slot = family.slots.lock(position);
            match slot.as_deref_mut() {
                Some(slot) if !family.root.is_doomed() => {
                    *slot = Slot::Complete(contribution);
                    None
                }
                _ => Some(contribution),
            }
        };
        if let Some(contribution) = refused {
            self.discard_contribution(heap, &contribution.record, process.object);
            discard_report(heap, contribution.report);
            drop(contribution);
            return self.step_child_settling(process, index);
        }
        // ADR-020 D.1 as amended (slice WS-A11.2; Q.2's first lever): under the parallel executor
        // and no script, the member takes the acceptor's role itself — its own contribution and
        // the complete successes after it established without waking the owner, which keeps the
        // rest —; under the reference executor or a script the owner is woken, as D.1 had it.
        if self_establishing {
            if let Some(op) = self.operation(heap, scope) {
                op.view.states.mark_complete(position);
            }
            if self.accept_as_member(heap, scope, &family, position)
                || (may_wait && self.await_establishment(heap, scope, &family, position))
            {
                return self.step_child_settling(process, index);
            }
            // The awaiting step parks it with its slot marked parked, or finds it established,
            // handed back or abandoned meanwhile.
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Awaiting,
            });
            return Step::Continue;
        } else {
            let sched = Arc::clone(&self.sched);
            self.ledger
                .complete_position(scope, position, |waiters| sched.wake_all(waiters));
        }
        process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
            phase: ChildPhase::Awaiting,
        });
        Step::Parked(WaitReason::Turn(scope))
    }

    /// Whether a family member that hands its outcome in takes the acceptor's role itself (ADR-020
    /// D.1 as amended, slice WS-A11.2): under the parallel executor while no script is installed.
    /// Under the reference executor a hand-in wakes the owner as D.1 had it — one worker gains
    /// nothing, and every seed keeps the schedule it had —, and under a script too, so that each
    /// `#childEstablished` a script may hold is the owner's arrival (P).
    fn self_establishing(&self) -> bool {
        !matches!(self.sched.mode(), mt_sched::Mode::Reference { .. })
            && !self.sched.script_installed()
    }

    /// **The acceptor's role in a member** (ADR-020 D.1 as amended by ADR-021, slice WS-A11.2;
    /// Q.2's first lever, its model `family_model.rs`): a member that has handed its contribution
    /// in at `position` takes the family's acceptor's role when nobody holds it
    /// (`TxFamily::try_accept`; a holder, the owner or a member, sees the contribution in its
    /// slot), and while it holds it establishes the frontier's complete contributions in logical
    /// order with the owner's validation — the code epoch, then `tm::validate_contribution`: the
    /// family extension when a contribution's `rv` exceeds the family's, D.2's items 1 to 3 — as
    /// long as each is a success it may establish ([`member_may_establish`]): its own first when
    /// it is the head, then the candidates' that wait after it. It leaves the role — then waking
    /// the owner, parked in its join — at a contribution for the owner (a failure, a
    /// cancellation, an exhaustion, one holding grants or entries for the parent's record, an
    /// invalid one, one whose family extension fails, a frontier position that settled without
    /// running), when the transaction is doomed, or once every position is established; and
    /// without a wake when the frontier's member has not completed, after which it looks at the
    /// frontier once more and takes the role again should a hand-in have found it taken
    /// meanwhile. Answers whether its own contribution was established, for it to settle at once.
    ///
    /// [`member_may_establish`]: Interpreter::member_may_establish
    fn accept_as_member(
        &mut self,
        heap: &mut Heap,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
    ) -> bool {
        let mut own = false;
        loop {
            if !family.try_accept() {
                return own;
            }
            let mut wake_owner = false;
            let mut look_again = false;
            loop {
                if family.root.is_doomed() || self.sched.script_installed() {
                    wake_owner = true;
                    break;
                }
                let frontier = family.frontier.load(Ordering::Acquire);
                if frontier >= family.positions {
                    wake_owner = true;
                    break;
                }
                // Taken out of its slot as the owner's acceptor takes it (the slot lock is a leaf
                // lock: the checks below take others), and put back for the owner when it is not
                // this member's to establish.
                let mut unstarted = false;
                let taken = {
                    let mut slot = family.slots.lock(frontier);
                    match slot.as_deref_mut() {
                        Some(slot @ Slot::Complete(_)) => match std::mem::replace(
                            slot,
                            Slot::Running {
                                mode: MemberMode::Head,
                            },
                        ) {
                            Slot::Complete(contribution) => Some(contribution),
                            _ => None,
                        },
                        Some(Slot::Unstarted) => {
                            unstarted = true;
                            None
                        }
                        None => {
                            wake_owner = true;
                            None
                        }
                        Some(_) => {
                            look_again = true;
                            None
                        }
                    }
                };
                if unstarted {
                    // Not started yet — its member hands in later —, or settled without running
                    // (the derived decision or the owner's cancellation reached it unclaimed),
                    // which the owner passes (`pass_unstarted`).
                    let settled = self
                        .operations
                        .cached(scope)
                        .and_then(|op| op.view.states.state(frontier))
                        .is_none_or(|state| state.is_settled());
                    if settled {
                        wake_owner = true;
                    } else {
                        look_again = true;
                    }
                }
                let Some(contribution) = taken else {
                    break;
                };
                let record = &contribution.record;
                let valid = self.member_may_establish(family, frontier, &contribution)
                    && record.code_epoch == self.code_epoch()
                    && tm::validate_contribution(
                        &self.authority,
                        heap,
                        &**family,
                        record.rv,
                        &record.reads,
                        &record.witness,
                        record
                            .member
                            .as_ref()
                            .is_some_and(|link| link.mode == MemberMode::Candidate),
                        |s, j| family.precedes(s, j, frontier),
                    ) == Validation::Valid;
                let established = valid
                    && self
                        .establish_by_member(heap, scope, family, frontier, &contribution, position)
                        .is_ok();
                if !established {
                    // The owner's to invalidate, to doom or to end the operation with (E.1, E.3,
                    // F.6): back into its slot, the owner woken.
                    if let Some(mut slot) = family.slots.lock(frontier) {
                        *slot = Slot::Complete(contribution);
                    }
                    wake_owner = true;
                    break;
                }
                drop(contribution);
                own |= frontier == position;
            }
            family.leave_acceptor();
            if wake_owner {
                let sched = Arc::clone(&self.sched);
                self.ledger
                    .wake_scope_waiters(scope, |waiters| sched.wake_all(waiters));
                return own;
            }
            if !look_again {
                return own;
            }
            // The last look: a hand-in that found the role taken while this member held it relies
            // on it (the model's `Recheck`).
            let frontier = family.frontier.load(Ordering::Acquire);
            let arrived = family
                .slots
                .lock(frontier)
                .is_some_and(|slot| matches!(*slot, Slot::Complete(_)));
            if !arrived || family.accepting() {
                return own;
            }
        }
    }

    /// Whether a member holding the acceptor's role may establish the contribution `c` at
    /// `position` itself (slice WS-A11.2), or must leave it to the owner: a success whose
    /// establishment touches nothing of the parent's record and no grant — no undo entries,
    /// `afterCommit:` blocks, quota charges or temporary footprints, no open layer, no report
    /// label, no lease its member holds —, which the owner's establishment would append to the
    /// parent's record or return in the owner's name (D.4, I.6).
    fn member_may_establish(&self, family: &TxFamily, position: u32, c: &Contribution) -> bool {
        let r = &c.record;
        c.outcome == MemberOutcome::Succeeded
            && c.report.is_none()
            && r.undo.is_empty()
            && r.after_commit.is_empty()
            && r.quota.is_empty()
            && r.temporaries.is_empty()
            && r.local_grants.is_empty()
            && r.layers.is_empty()
            && !self.holds_leases(family.member_pid(position))
    }

    /// The establishment of a valid success at `position` by a member holding the acceptor's
    /// role (ADR-020 D.4 as amended, slice WS-A11.2): its redo into D and its reads into R_est
    /// (an exhaustion there is the owner's: `Err`, the contribution untouched), its chunks
    /// relabelled into the parent's label — the parent's record reads its ranges again at the
    /// fold (`fold_family`), the relabel's stamp being this worker's —, its result into the result
    /// Array, its member's default allocation lease ended, the position established in the ledger
    /// and the window's positions made ready, the slot established, the frontier moved, the next
    /// running candidate told of its turn (J.3), the member woken to settle, drivers requested
    /// (K.4), and `#childEstablished` passed in the owner's name — no script is installed, so the
    /// pass holds nothing (P). Nothing of the parent's record is touched: `member_may_establish`
    /// admitted no contribution that would append to it. The member at `establishing`, the one
    /// that holds the role, is not woken: it settles at once.
    fn establish_by_member(
        &mut self,
        heap: &mut Heap,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
        contribution: &Contribution,
        establishing: u32,
    ) -> Result<(), ()> {
        let record = &contribution.record;
        let (results, band, pool) = match self.operation(heap, scope) {
            Some(op) => (op.view.results, op.view.band, op.view.pool),
            None => return Err(()),
        };
        // The reads join R_est first: an exhaustion establishes nothing (F.6).
        family
            .delta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .establish(heap, Some(&record.redo), &record.reads)
            .map_err(|_| ())?;
        let relabelled = heap.commit_attempt(record.id, Some(family.parent_label));
        debug_assert!(
            relabelled.is_ok(),
            "the member's label is open on no worker"
        );
        if results.is_reference() {
            let stored = rt_set_slot(heap, results, position as usize, contribution.payload);
            debug_assert!(stored.is_ok(), "the result Array holds every position");
        }
        let member_pid = family.member_pid(position);
        self.end_default_of(member_pid);
        let sched = Arc::clone(&self.sched);
        let done = self.ledger.establish_position(
            scope,
            position,
            Establishment::Succeeded,
            family.parent_label.0,
            |pid| {
                sched.wake(pid);
            },
        );
        // The parked mark is taken with the slot's establishment, under its lock: a member that
        // waited without parking is not woken (`await_establishment`).
        let parked = match family.slots.lock(position) {
            Some(mut slot) => {
                *slot = Slot::Established(MemberOutcome::Succeeded);
                family
                    .parked
                    .get(position as usize)
                    .is_some_and(|flag| flag.swap(false, Ordering::Relaxed))
            }
            None => false,
        };
        family.frontier.store(position + 1, Ordering::Release);
        self.signal_turn(family, position + 1);
        if position != establishing && parked {
            self.sched.wake(member_pid);
        }
        // K.4 as amended (slice WS-A11.2): a driver for every position ready now, up to the
        // pool's workers.
        if let Some(done) = done.filter(|done| done.ready > 0) {
            let want = done
                .ready_total
                .max(done.ready)
                .min(self.sched.pool_workers(pool))
                .max(1);
            self.sched.request_drivers(scope, want, band, pool);
        }
        if !self.sched.pass_if_unscripted("childEstablished") {
            let _ = self.sched.pass(
                family.parent,
                "childEstablished",
                None,
                &mt_sched::FrameContext::none(),
            );
        }
        Ok(())
    }

    /// A member waiting for its turn, stepped after a wake (ADR-020 D.1, E.1, E.3): established —
    /// it settles —, invalid — its record handed back, it re-executes —, its transaction doomed —
    /// it abandons —, or still waiting, a spurious wake: it parks again.
    fn step_child_awaiting(&mut self, heap: &Heap, process: &mut Process, index: usize) -> Step {
        let Some((scope, position)) = process.invocation else {
            return Step::Error(VmError::Layout(
                "a member without its position (ADR-020 B.3)",
            ));
        };
        let set = |process: &mut Process, phase: ChildPhase| {
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary { phase });
            Step::Continue
        };
        let Some(family) = self.operation_family(heap, scope) else {
            return set(process, ChildPhase::Abandoning { detector: false });
        };
        if family.root.is_doomed() {
            return set(process, ChildPhase::Abandoning { detector: false });
        }
        let Some(mut slot) = family.slots.lock(position) else {
            return Step::Error(VmError::Layout("a member outside its family"));
        };
        match &mut *slot {
            Slot::Established(_) => {
                drop(slot);
                set(process, ChildPhase::Settling)
            }
            Slot::Reexecute(_) => {
                let old = std::mem::replace(
                    &mut *slot,
                    Slot::Running {
                        mode: MemberMode::Head,
                    },
                );
                drop(slot);
                drop(old);
                set(process, ChildPhase::Reexecute)
            }
            Slot::Complete(_) | Slot::Running { .. } => {
                // Marked parked under the slot's lock, so that a member establishing it, which
                // takes the mark when it sets the slot established, wakes it (slice WS-A11.2).
                if let Some(flag) = family.parked.get(position as usize) {
                    flag.store(true, Ordering::Relaxed);
                }
                drop(slot);
                Step::Parked(WaitReason::Turn(scope))
            }
            Slot::Unstarted => {
                drop(slot);
                set(process, ChildPhase::Abandoning { detector: false })
            }
        }
    }

    /// A member whose hand-in left its contribution to the acceptor's current holder waits a
    /// moment for its establishment before it parks (slice WS-A11.2): while the frontier is close
    /// — a few establishments away, [`AWAIT_DISTANCE`] —, for at most [`AWAIT_SPIN`], it watches
    /// the frontier pass its position (established: it settles at once, and nobody wakes it, the
    /// slot holding no parked mark), a doom, and the role left with a contribution at the
    /// frontier, which it takes up (`accept_as_member`), waiting on when that did not establish its
    /// own position. Answers whether its position was established meanwhile. A park costs the
    /// member its park, its wake by the establishment — on the one-at-a-time path of the
    /// establishments — and a step to settle; under a window that keeps the workers busy the wait
    /// is short. Only a contribution a member may establish waits so, after a short body, on a
    /// pool of more than one worker whose workers fill at least half the window
    /// (`hand_in_outcome`): the owner, which establishes the others, needs a worker, and on a
    /// smaller pool a waiting member keeps a worker from the ready positions the window holds.
    fn await_establishment(
        &mut self,
        heap: &mut Heap,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
    ) -> bool {
        let start = std::time::Instant::now();
        loop {
            let frontier = family.frontier.load(Ordering::Acquire);
            if frontier > position {
                return true;
            }
            if family.root.is_doomed()
                || position - frontier > AWAIT_DISTANCE
                || start.elapsed() > AWAIT_SPIN
            {
                return false;
            }
            if !family.accepting()
                && family
                    .slots
                    .lock(frontier)
                    .is_some_and(|slot| matches!(*slot, Slot::Complete(_)))
                && self.accept_as_member(heap, scope, family, position)
            {
                return true;
            }
            for _ in 0..64 {
                std::hint::spin_loop();
            }
        }
    }

    /// A member's re-execution (ADR-020 E.1–E.2; Companion §2.4): with the same `Process` — its
    /// identity and pid —, a fresh record and label, the family's `rv`, its entry state captured
    /// afresh (the discard restored it: the member's own rollback, or the owner's discard after the
    /// member swapped it back at its hand-in), its acceptance of the operation's word forgotten
    /// (E.5), its context's caches empty, its label attached, and its callback re-entered from its
    /// boundary — `#callbackStarted` again, every private cell fresh from the template. No
    /// exception, no aggregate entry, no derived decision; no `ensure:` block of the discarded
    /// execution ran.
    fn step_child_reexecute(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
    ) -> Step {
        let Some((scope, position)) = process.invocation else {
            return Step::Error(VmError::Layout(
                "a member without its position (ADR-020 B.3)",
            ));
        };
        if process.attempt.is_some() {
            process.drop_frames_above(index);
            self.rollback_attempt(heap, process);
        }
        let Some(family) = self.world.family(scope).filter(|f| !f.root.is_doomed()) else {
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Abandoning { detector: false },
            });
            return Step::Continue;
        };
        let Some(id) = self.world.next_attempt_id() else {
            return Step::Error(VmError::Layout(
                "the session's attempt ids are spent (ADR-019 A.1)",
            ));
        };
        // ADR-020 N.1 (slice WS-E7.1): the diagnostics' count of the member's re-executions.
        family.note_reexecution(position);
        let frame = process.frames[index];
        process.drop_frames_above(index);
        process.stack.truncate(frame.operand_base());
        process.cancel.forget_acceptance();
        let name = if process.object.is_reference() {
            match rt_slot(heap, process.object, process_object::NAME) {
                Ok(name) => name,
                Err(e) => return Step::Error(e),
            }
        } else {
            Oop::NULL
        };
        process.epoch = id.0;
        let checkpoint = EntryCheckpoint::capture(process, frame.receiver_slot(), name);
        let boundary = process.frame_ref(index);
        // ADR-020 E.1, J.2 (slice WS-F4.2): the head once every predecessor is established — an
        // invalidated member, which re-executes at its turn —, a candidate again for one whose own
        // read went stale ahead of its turn.
        let mode = start_running(&family, position);
        let record = Self::member_record(id, boundary, &family, position, checkpoint, mode);
        process.attempt = Some(Box::new(record));
        process.txn = Some(id);
        process.authority.flush();
        // ADR-020 E.1, H.3 (slice WS-A10.2): the position's leases again, as its materialisation
        // gave them — the grants kept —, with empty caches.
        process.authority.leases = self.member_leases(scope, position);
        process.authority.enter_transaction(family.root.age);
        self.attach_attempt(heap, process);
        self.ledger.restart_position(scope, position);
        process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
            phase: ChildPhase::Body,
        });
        process.frames[index].marker = Marker::AbortBoundary;
        let nargs = frame.num_temps as usize;
        for k in 0..=nargs {
            let value = process.stack[frame.receiver_slot() + k];
            process.stack.push(value);
        }
        match self.activate_member_entry(heap, process, nargs) {
            Ok(()) => Step::ModeSwitch,
            Err(e) => Step::Error(e),
        }
    }

    /// A member's settlement after its establishment or its abandonment (ADR-020 H.3): its
    /// boundary frame goes and the process finishes; the executor settles it
    /// (`Executor`'s family-member settlement: the unsettled count, its credit, its retirement).
    fn step_child_settling(&mut self, process: &mut Process, index: usize) -> Step {
        process.drop_frames_above(index);
        if let Some(frame) = process.pop_frame() {
            process.stack.truncate(frame.receiver_slot());
        }
        process.stack.clear();
        let nil = self.nil;
        self.finish(process, nil)
    }

    /// A member of a doomed transaction (ADR-020 E.3): the detector arrives at `#familyDoomed`
    /// first (P; a released hold re-arrives here); then whatever the member still holds is
    /// discarded — its record, rolled back allocation-free, or its contribution, taken back from
    /// its slot when the owner has not discarded it there — and it settles abandoned.
    fn step_child_abandoning(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        detector: bool,
    ) -> Step {
        if detector {
            if let Some(step) = self.frame_checkpoint(heap, process, "familyDoomed") {
                return step;
            }
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Abandoning { detector: false },
            });
        }
        process.drop_frames_above(index);
        if process.attempt.is_some() {
            self.rollback_attempt(heap, process);
        }
        if let Some((scope, position)) = process.invocation
            && let Some(family) = self.world.family(scope)
            && let Some(contribution) = take_complete(&family, position)
        {
            self.discard_contribution(heap, &contribution.record, process.object);
            discard_report(heap, contribution.report);
        }
        self.step_child_settling(process, index)
    }

    /// Every contribution handed in and not yet established in `family` (ADR-020 E.3, D.6: its
    /// transaction doomed, or its owner ended), taken from its slot one at a time and discarded
    /// — its `Process` object's name restored — before its member is woken to settle, its position
    /// then `Cancelled` (`Ledger::settle_established`). Allocation-free but for the wakes.
    fn abandon_contributions(&mut self, heap: &mut Heap, scope: ScopeIdx, family: &TxFamily) {
        for position in 0..family.positions {
            if let Some(contribution) = take_complete(family, position) {
                let member_object = self.member_object(heap, scope, position);
                self.discard_contribution(heap, &contribution.record, member_object);
                discard_report(heap, contribution.report);
                drop(contribution);
                if let Some(pid) = self.member_pid(scope, position) {
                    self.sched.wake(pid);
                }
            }
        }
    }

    /// A conflict of a family member's attempt (ADR-020 C.4, D.2 item 4, E.1–E.3, F.6, I.4; from
    /// `retry_attempt_for`): a member never retries as an outer attempt does.
    ///
    /// - **A doom** — its transaction's root already doomed, a stale retained read
    ///   (`Conflict::Doomed`), a code change, or a wait it would make on another transaction's or an
    ///   ordinary grant (`wait`, I.4; the root keeps the first such wait for the outermost
    ///   attempt's retry point) — drops its frames above its boundary without their cleanups and
    ///   abandons ([`ChildPhase::Abandoning`], the detector arriving at `#familyDoomed`);
    /// - **a witness exhaustion** (`Conflict::Exhausted`, F.6) drops them too: a candidate's
    ///   exhausted witness log ([`ChildPhase::Restart`], since WS-F4.2) discards its record and
    ///   waits for its turn to re-execute as the head; any other — a read set's — hands an
    ///   exhaustion in place of an outcome, whose contribution the owner discards at its turn;
    /// - **every other conflict** — a read of its own gone stale (E.1–E.2) — re-executes it: its
    ///   frames above its boundary dropped without their cleanups, its record rolled back
    ///   allocation-free (undo replayed, entry state and name restored, chunks discarded), then
    ///   [`ChildPhase::Reexecute`] — unless conflicts have discarded so much of the transaction by
    ///   now that it asks for the session's token, which it does at its retry point: then this one
    ///   dooms it (§16.8.2; `Interpreter::member_discarded`).
    pub(crate) fn member_conflict(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        wait: RetryWait,
        conflict: Option<Conflict>,
    ) -> Step {
        let Some(index) = Self::child_boundary(process) else {
            return Step::Error(VmError::Layout(
                "a member's conflict without its boundary frame (ADR-020 E.1)",
            ));
        };
        let Some((root, code_changed)) = process.attempt.as_deref().map(|attempt| {
            (
                attempt.root.clone(),
                attempt.code_epoch != self.code_epoch(),
            )
        }) else {
            return Step::Error(VmError::Layout("a member's conflict without its record"));
        };
        let mut doomed = root.as_deref().is_some_and(TxRoot::is_doomed)
            || conflict == Some(Conflict::Doomed)
            || code_changed
            || wait != RetryWait::None;
        // §16.8.2 (`crate::progress`): what discards the member's execution is named before its logs
        // go, and discards the outermost attempt once its transaction has to ask for the token.
        if doomed {
            if wait == RetryWait::None {
                self.blame_conflict(heap, process, conflict);
            }
        } else if conflict != Some(Conflict::Exhausted)
            && let Some(root) = root.as_deref()
            && let Some(attempt) = process.attempt.as_deref_mut()
        {
            doomed = self.member_discarded(heap, root, attempt, conflict);
        }
        process.drop_frames_above(index);
        let operand_base = process.frames[index].operand_base();
        process.stack.truncate(operand_base);
        if doomed {
            let detector = root.as_deref().is_some_and(|root| root.doom(Some(wait)));
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Abandoning { detector },
            });
            return Step::Continue;
        }
        if conflict == Some(Conflict::Exhausted) {
            // F.6's first bullet (slice WS-F4.2): a candidate whose witness log passed its bound
            // stops recording, is discarded and waits for its turn, then re-executes as the head,
            // which records no datum; an exhaustion of a read set is the second bullet's, handed
            // in in place of an outcome for the owner to end the operation with.
            let witness = process.attempt.as_deref().is_some_and(|attempt| {
                attempt.witness.exhausted()
                    && attempt
                        .member
                        .as_ref()
                        .is_some_and(|link| link.mode == MemberMode::Candidate)
            });
            if witness {
                self.rollback_attempt(heap, process);
                process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
                    phase: ChildPhase::Restart,
                });
                return Step::ModeSwitch;
            }
            return self.hand_in_outcome(
                heap,
                process,
                index,
                MemberOutcome::Exhausted,
                Oop::NULL,
                None,
            );
        }
        self.rollback_attempt(heap, process);
        process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary {
            phase: ChildPhase::Reexecute,
        });
        Step::ModeSwitch
    }

    // -----------------------------------------------------------------------------------------
    // Candidates, their turn and their promotion (J.2–J.3, E.3; slice WS-F4.2)
    // -----------------------------------------------------------------------------------------

    /// A family member's poll at the start of each quantum (ADR-020 E.3 and its note, J.3; slice
    /// WS-F4.2): the safepoint a running member reaches anyway — at most a quantum's steps
    /// apart, and first thing after every wake —, so the sends and backward jumps of a head's
    /// and an outer attempt's loops pay nothing for it. While its callback runs (its boundary in
    /// `ChildPhase::Body`) and it is no family's parent itself — a parent meets a doom in its
    /// operation's join, which abandons its nested family first —:
    ///
    /// - its transaction **doomed** (`TxRoot::is_doomed`): it drops its frames above its
    ///   boundary without their cleanups and abandons (E.3), as at any conflict that dooms;
    /// - a **candidate whose turn has come** (`TxFamily::turns`, set by the owner when the
    ///   frontier reached it): it is promoted, or re-executes as the head ([`promote`]).
    ///
    /// `None` when there is nothing to do — one load of the record's link for an outer attempt —,
    /// else the step that ends the poll's change; a valid promotion answers `None` and the member
    /// runs on as the head.
    ///
    /// [`promote`]: Interpreter::promote
    // Out of line: `run_for`, whose loop the bytecode dispatch is inlined into, keeps one call.
    #[inline(never)]
    pub(crate) fn poll_member(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        let attempt = process.attempt.as_deref()?;
        let link = attempt.member.as_ref()?;
        if attempt.operation.is_some() {
            return None;
        }
        let doomed = link.family.root.is_doomed();
        let turn = link.mode == MemberMode::Candidate
            && link
                .family
                .turns
                .get(link.position as usize)
                .is_some_and(|flag| flag.load(Ordering::Acquire));
        if !doomed && !turn {
            return None;
        }
        Self::running_boundary(process)?;
        if doomed {
            return Some(self.member_conflict(
                heap,
                process,
                RetryWait::None,
                Some(Conflict::Doomed),
            ));
        }
        self.promote(heap, process)
    }

    /// The index of the boundary of the member `process` while its callback runs — the frame
    /// still its abort boundary, in `ChildPhase::Body` —, where a doom or its turn reaches it;
    /// `None` once its callback has completed or it re-executes, restarts or abandons.
    fn running_boundary(process: &Process) -> Option<usize> {
        let index = Self::child_boundary(process)?;
        let open = process.frames[index].marker == Marker::AbortBoundary
            && matches!(
                process.frames[index].kind,
                FrameKind::Native(NativeKind::ChildBoundary {
                    phase: ChildPhase::Body
                })
            );
        open.then_some(index)
    }

    /// A cancellation's unwinding in a member of a doomed transaction (ADR-020 E.3, slice
    /// WS-F4.2; from [`unwind`]): the word the member accepted at a cancellation point may be its
    /// owner's abandonment of the doomed operation (`abandon_family`), which a candidate running
    /// beside the detector meets before its next quantum's poll. While its callback runs and it is
    /// no family's parent itself — a parent meets the doom in its operation's join —, it abandons
    /// through [`member_conflict`], as at its poll: its frames above its boundary dropped without
    /// their cleanups. `None` otherwise, and the cancellation unwinds, running the cleanups.
    ///
    /// [`unwind`]: Interpreter::unwind
    /// [`member_conflict`]: Interpreter::member_conflict
    #[cold]
    #[inline(never)]
    pub(crate) fn abandon_doomed_member(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Option<Step> {
        // The word was read relaxed: the doom, set before the owner's abandonment set the word,
        // is read after it.
        std::sync::atomic::fence(Ordering::Acquire);
        let attempt = process.attempt.as_deref()?;
        let link = attempt.member.as_ref()?;
        if attempt.operation.is_some() || !link.family.root.is_doomed() {
            return None;
        }
        Self::running_boundary(process)?;
        Some(self.member_conflict(heap, process, RetryWait::None, Some(Conflict::Doomed)))
    }

    /// A candidate's promotion at its turn (ADR-020 J.3, D.1 step 1, D.2 items 1–2, E.2; slice
    /// WS-F4.2): its turn flag cleared, it validates through `tm::validate_promotion` — the family
    /// extension when its private `rv` exceeds the family's, its datums against D, stable now
    /// that every predecessor is established, its base reads current —:
    ///
    /// - **valid**: its link's mode and its slot's become `Head`, so its reads consult D from its
    ///   next access on (`transactions::tx` reads the mode at every access), and it passes
    ///   `#childPromoted` (P: recorded without a hold, `Scheduler::pass`); it keeps its datums and
    ///   verdicts, which its establishment checks again (D.2 items 2–3);
    /// - **invalid**: it discards itself and re-executes as the head (E.2), its frames above its
    ///   boundary dropped without their cleanups;
    /// - **a stale retained read**: it dooms the transaction (E.3).
    ///
    /// `None` after a valid promotion.
    fn promote(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        let attempt = process.attempt.as_deref()?;
        let link = attempt.member.as_ref()?;
        let family = Arc::clone(&link.family);
        let position = link.position;
        if let Some(flag) = family.turns.get(position as usize) {
            flag.store(false, Ordering::Release);
        }
        let validation = tm::validate_promotion(
            &self.authority,
            heap,
            &*family,
            attempt.rv,
            &attempt.reads,
            &attempt.witness,
        );
        match validation {
            Validation::Valid => {
                if let Some(link) = process
                    .attempt
                    .as_deref_mut()
                    .and_then(|attempt| attempt.member.as_mut())
                {
                    link.mode = MemberMode::Head;
                }
                if let Some(mut slot) = family.slots.lock(position) {
                    *slot = Slot::Running {
                        mode: MemberMode::Head,
                    };
                }
                if !self.sched.pass_if_unscripted("childPromoted") {
                    let name = self.process_name(heap, process);
                    let context = self.frame_context(heap, process);
                    let _ = self.sched.pass(
                        Pid(process.pid),
                        "childPromoted",
                        name.as_deref(),
                        &context,
                    );
                }
                None
            }
            Validation::Invalid => Some(self.member_conflict(heap, process, RetryWait::None, None)),
            Validation::Doomed => {
                Some(self.member_conflict(heap, process, RetryWait::None, Some(Conflict::Doomed)))
            }
        }
    }

    /// The scope of the family `process` runs a candidate of (ADR-020 J.3, H.6): `Some` while its
    /// record links it as a `MemberMode::Candidate`.
    pub(crate) fn candidate_scope(process: &Process) -> Option<ScopeIdx> {
        let link = process.attempt.as_deref()?.member.as_ref()?;
        (link.mode == MemberMode::Candidate).then_some(link.family.scope)
    }

    /// Whether the candidate `process`, last parked on `WaitReason::Turn(scope)`, still lies where
    /// it parked (J.3, H.6; slice WS-WK): a candidate of that family under the `ReExecute` frame of
    /// its access or the `Resend` frame of its send. A member that waits for its turn to restart,
    /// or after its hand-in, lies under its boundary frame, whose own step looks and parks again.
    pub(crate) fn still_waits_for_turn(process: &Process, scope: ScopeIdx) -> bool {
        Self::candidate_scope(process) == Some(scope)
            && process.frames.last().is_some_and(|frame| {
                matches!(
                    frame.kind,
                    FrameKind::Native(NativeKind::ReExecute { .. } | NativeKind::Resend { .. })
                )
            })
    }

    /// Whether its family has something for `process` to do that no hold and no wait for a turn
    /// puts off (slice WS-WK; `Executor::waits_on`): its transaction is doomed, so a member
    /// abandons at its next quantum's poll and an owner in its operation's join (E.3), or a
    /// candidate's turn has come, at which the poll promotes it (J.3).
    pub(crate) fn family_calls(process: &Process) -> bool {
        process
            .attempt
            .as_deref()
            .and_then(|attempt| attempt.root.as_deref())
            .is_some_and(TxRoot::is_doomed)
            || Self::turn_has_come(process)
    }

    /// Whether the candidate `process` runs as has its turn flag set already (J.3): it is woken
    /// at once instead of waiting, and its next quantum's poll promotes it.
    fn turn_has_come(process: &Process) -> bool {
        process
            .attempt
            .as_deref()
            .and_then(|attempt| attempt.member.as_ref())
            .is_some_and(|link| {
                link.family
                    .turns
                    .get(link.position as usize)
                    .is_some_and(|flag| flag.load(Ordering::Acquire))
            })
    }

    /// **A candidate waits for its turn before a primitive's operation** (ADR-020 J.3, H.6; slice
    /// WS-F4.2): its nested admission — a transaction-compatible operation of its own, which only
    /// a head admits (D35, stream default 12) — or an access whose verdict a preceding position's
    /// grant decides (`mt_authority::AccessFault::Turn`; the `fault` of the primitives, the
    /// `SharedStorage` accesses), before any effect, its receiver and arguments in place: the
    /// primitive parks on `WaitReason::Turn` under the send's `Resend` frame, holding no
    /// registration and no worker, and the send is issued again from its start when the member is
    /// woken — by the owner setting its turn flag, or a doom's abandonment —, its quantum's poll
    /// having promoted it first (`Interpreter::poll_member`), so the operation runs under
    /// the authority then applicable. A flag set already wakes the member before it parks.
    /// Outside a candidate the primitive fails, which no caller lets happen.
    #[cold]
    #[inline(never)]
    pub fn park_for_turn(&mut self, process: &mut Process) -> PrimResult {
        let Some(scope) = Self::candidate_scope(process) else {
            return PrimResult::Fail;
        };
        if Self::turn_has_come(process) {
            self.sched.wake(Pid(process.pid));
        }
        PrimResult::Park(WaitReason::Turn(scope))
    }

    /// **A candidate's bytecode access meets a preceding position's grant** (ADR-020 J.3, D.3;
    /// ADR-019 F.3's `ReExecute` frame; slice WS-F4.2): the instruction, its `pc` left at it, parks
    /// under a `NativeKind::ReExecute { wait: ReExecuteWait::Turn }` frame on
    /// `WaitReason::Turn` — no registration, so the frame's drop hook leaves nothing — before
    /// the verdict reaches the candidate's evaluation; woken, the member's poll promotes it and
    /// the frame executes the instruction again from its start (`step_re_execute`), under the
    /// authority of its actual entry state, in which that grant has returned. Outside a
    /// candidate — which the barrier never answers `Denied::Turn` — the instruction executes
    /// again at once.
    #[cold]
    #[inline(never)]
    pub(crate) fn wait_for_turn(&mut self, process: &mut Process) -> Step {
        let Some(scope) = Self::candidate_scope(process) else {
            return Step::Continue;
        };
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: mt_process::ReExecuteWait::Turn(scope),
            },
            Marker::RuntimeCleanup,
            nil,
        );
        if Self::turn_has_come(process) {
            self.sched.wake(Pid(process.pid));
        }
        Step::Parked(WaitReason::Turn(scope))
    }

    /// A candidate's witness log passed its bound (ADR-020 F.6's first bullet, J.3;
    /// `ChildPhase::Restart`, slice WS-F4.2): its record rolled back, it waits for its turn —
    /// its slot still `Running` as a candidate, where the owner sets its turn flag and wakes it
    /// —, then re-executes as the head; a doom abandons it.
    fn step_child_restart(&mut self, process: &mut Process, index: usize) -> Step {
        let Some((scope, position)) = process.invocation else {
            return Step::Error(VmError::Layout(
                "a member without its position (ADR-020 B.3)",
            ));
        };
        let set = |process: &mut Process, phase: ChildPhase| {
            process.frames[index].kind = FrameKind::Native(NativeKind::ChildBoundary { phase });
            Step::Continue
        };
        let Some(family) = self.world.family(scope).filter(|f| !f.root.is_doomed()) else {
            return set(process, ChildPhase::Abandoning { detector: false });
        };
        if is_head(&family, position) {
            return set(process, ChildPhase::Reexecute);
        }
        Step::Parked(WaitReason::Turn(scope))
    }

    /// J.3 (slice WS-F4.2): the frontier has reached `position` of `family`: when its member runs
    /// there as a candidate — its slot `Running { Candidate }`, read under the slot's lock that
    /// its start publishes its mode under —, its turn flag is set and it is woken, should it wait
    /// for its turn (at a nested admission, an access, or to restart); a running one finds the
    /// flag at its next quantum's poll. A wake of a running member is at worst a spurious wake of
    /// its next park, which every wait tolerates. The member's pid is the family's pid block's
    /// (`TxFamily::member_pid`, slice WS-A11.2: no ledger lookup). Called after the frontier's
    /// store, which a starting member reads under the same slot's lock (`start_running`).
    fn signal_turn(&self, family: &TxFamily, position: u32) {
        let candidate = {
            let Some(slot) = family.slots.lock(position) else {
                return;
            };
            let candidate = matches!(
                *slot,
                Slot::Running {
                    mode: MemberMode::Candidate
                }
            );
            if candidate && let Some(flag) = family.turns.get(position as usize) {
                flag.store(true, Ordering::Release);
            }
            candidate
        };
        if candidate {
            self.sched.wake(family.member_pid(position));
        }
    }

    /// Drivers for `ready` positions of the transactional operation `scope` made ready (ADR-020
    /// K.4, J.2; slice WS-F4.2): as many as its pool has workers, at most `ready` — one in
    /// reference mode —, requested outside the family's and the ledger's locks.
    pub(crate) fn request_family_drivers(&self, scope: ScopeIdx, ready: u32) {
        if let Some((band, pool)) = self.ledger.with_scope(scope, |r| (r.band, r.pool)) {
            let want = ready.min(self.sched.pool_workers(pool)).max(1);
            self.sched.request_drivers(scope, want, band, pool);
        }
    }

    /// The frontier's position settled without running (ADR-020 D.1, E.4, J.2; Companion §4.5;
    /// slice WS-F4.2): the derived decision — or the owner's cancellation — settled it cancelled
    /// before it was materialised, so no contribution will ever come for it, while a later
    /// member started ahead of it and its contribution may wait. The owner passes it — its slot
    /// `Established(Cancelled)`, the frontier moved on and the next position's candidate told of
    /// its turn — without an arrival, since no contribution was established; its grants return
    /// with the operation's when the operation ends, as a never-started position's always do
    /// (I.6; `return_operation_grants`). Answers whether it passed one. While no later member has
    /// started — always under a window of 0 — nothing is passed, and the operation simply
    /// settles, as in M6a.
    fn pass_unstarted(&mut self, scope: ScopeIdx, family: &Arc<TxFamily>, position: u32) -> bool {
        if !self.unstarted_passable(scope, family, position) {
            return false;
        }
        {
            let Some(mut slot) = family.slots.lock(position) else {
                return false;
            };
            if !matches!(*slot, Slot::Unstarted) {
                return false;
            }
            *slot = Slot::Established(MemberOutcome::Cancelled);
        }
        family.frontier.store(position + 1, Ordering::Release);
        self.signal_turn(family, position + 1);
        true
    }

    /// Whether `pass_unstarted` would pass the frontier's `position` of `family`, the operation
    /// `scope`: its slot unstarted, a later member started and the position settled. Only the
    /// window's positions past the frontier can have started — a position is ready once it lies
    /// within the window, and the frontier only grows —, so a window of 0 never passes, and the
    /// position's slot alone answers the common case, a slot that is not unstarted. The slots are
    /// read one at a time under their stripes' locks (leaf locks; slice WS-A11.2): a later
    /// member, once started, stays so until an abandonment empties its slot.
    fn unstarted_passable(&self, scope: ScopeIdx, family: &TxFamily, position: u32) -> bool {
        let unstarted = family
            .slots
            .lock(position)
            .is_some_and(|slot| matches!(*slot, Slot::Unstarted));
        if !unstarted || !started_later(family, position) {
            return false;
        }
        self.ledger
            .with_scope(scope, |r| {
                r.position_state(position)
                    .is_some_and(|state| state.is_settled())
            })
            .unwrap_or(false)
    }

    /// A claimed position of the transactional operation `scope` settled without starting
    /// (`settle_unstarted`; Companion §4.5): when it is the frontier and a later member started,
    /// its owner is woken to pass it (`pass_unstarted`) — a settlement that does not settle the
    /// whole operation wakes nobody else, and the later member waits for its turn (slice
    /// WS-A11.2; a hand-in that came before the settlement had woken the owner too early). Under
    /// the reference executor's one driver, which materialises its claimed positions in order, no
    /// later member has started then.
    pub(crate) fn unstarted_settled(&self, scope: ScopeIdx, position: u32) {
        let Some(family) = self.world.family(scope) else {
            return;
        };
        if family.frontier.load(Ordering::Acquire) == position && started_later(&family, position) {
            let sched = Arc::clone(&self.sched);
            self.ledger
                .wake_scope_waiters(scope, |waiters| sched.wake_all(waiters));
        }
    }

    // -----------------------------------------------------------------------------------------
    // The acceptor (D)
    // -----------------------------------------------------------------------------------------

    /// The acceptor (ADR-020 D.1; §20.2, §16.7.8): the owner's step of the transactional
    /// operation `scope`'s join frame at `index`, establishing the frontier's complete
    /// contributions in logical order — family extension, validation, merge or discard, the
    /// aggregate entry, the derived decision, the member woken and a driver requested for the
    /// next position —, then the fold and the delivery once every position is established and
    /// every member settled; else it parks on `WaitReason::Scope` after `#scopeJoinParked`,
    /// registered as the scope's waiter before it looks at the slots once more, so that no
    /// hand-in's wake is lost. A doomed transaction abandons the operation (E.3). The join accepts
    /// its owner's cancellation as C when the owner was unmasked as it began (`accepts`), as M4's
    /// does; the owner's transfer begins there, noted in the attempt (E.5).
    pub fn run_acceptor(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        accepts: bool,
    ) -> Step {
        let Some(family) = process
            .attempt
            .as_ref()
            .and_then(|attempt| attempt.operation.clone())
            .filter(|family| family.scope == scope)
        else {
            return Step::Error(VmError::Layout(
                "an acceptor's step without its family (ADR-020 D.1)",
            ));
        };
        if accepts && process.cancel.is_requested() && process.cancel.accept_in_join() {
            process.begin_cancellation();
            self.cancel_structured(scope, CancelSource::OwnerAccepted);
            self.cancel_bodies_above(process, 0);
        }
        // An acceptance is not undone (§8.9): a step that accepted may have ended at a hold, after
        // the scope settled, and this one delivers what that one accepted. The transfer can only
        // have begun in this join, which began unmasked: whatever a transfer runs is masked.
        let c_now = accepts && process.cancel.is_under_way();
        // Slice WS-K29 (ADR-011 A.1, B.4): a step after a park at a checkpoint hold — at
        // `#scopeJoinParked` or one of the owner's arrivals — leaves the hold list first, since
        // the step may end the join without arriving there again: settled, or abandoned after a
        // doom. A step that arrives again while the hold stands is held and listed again. Since
        // slice WS-WK only the release, a cancellation request and a doom let the step run while
        // the owner is listed: the executor parks a held owner that anything else woke, a
        // member's hand-in included, whose contribution waits for the hold as one handed in
        // before the owner registered always has (`Executor::waits_on`; ADR-011's fix notes
        // "WS-WK").
        if let Some(WaitReason::Checkpoint(_)) = process.last_wait {
            process.last_wait = None;
            self.sched.withdraw_checkpoint_waits(Pid(process.pid));
        }
        // A hold at one of the owner's arrivals: the released step re-arrives there first.
        let pending = family.arrival.load(Ordering::Relaxed);
        if pending != 0 {
            if let Some(step) = self.frame_checkpoint(heap, process, ARRIVALS[pending as usize]) {
                return step;
            }
            family.arrival.store(0, Ordering::Relaxed);
        }
        loop {
            if family.root.is_doomed() {
                return self.abandon_family(heap, process, scope, &family);
            }
            // ADR-020 D.1 as amended (slice WS-A11.2): the owner establishes while it holds the
            // acceptor's role, taken for each pass and left before it returns or parks; a member
            // that holds it establishes meanwhile and wakes the owner for what is the owner's.
            if family.try_accept() {
                let frontier = family.frontier.load(Ordering::Acquire);
                if frontier < family.positions {
                    if self.pass_unstarted(scope, &family, frontier) {
                        family.leave_acceptor();
                        continue;
                    }
                    if let Some(contribution) = take_frontier_contribution(&family, frontier) {
                        let held = self.accept_contribution(
                            heap,
                            process,
                            scope,
                            &family,
                            frontier,
                            contribution,
                        );
                        family.leave_acceptor();
                        if let Some(step) = held {
                            return step;
                        }
                        continue;
                    }
                }
                family.leave_acceptor();
            }
            match self.ledger.scope_state(scope) {
                Some(ScopeState::Settled) => {
                    // A member that doomed the transaction after the check above and settled
                    // abandoned — under the parallel executor, between the two — leaves an
                    // abandoned operation, never one to deliver: its doom precedes its settlement,
                    // which the ledger's lock orders before this read (slice WS-A10.2's finding).
                    if family.root.is_doomed() {
                        return self.abandon_family(heap, process, scope, &family);
                    }
                    return self.finish_family(heap, process, index, scope, &family, c_now);
                }
                None => return Step::Error(VmError::Layout("a join without its scope")),
                Some(_) => {}
            }
            if let Some(step) = self.frame_checkpoint(heap, process, "scopeJoinParked") {
                return step;
            }
            if !self.ledger.push_scope_waiter(scope, Pid(process.pid)) {
                continue;
            }
            // Registered first, then a last look: a contribution at the frontier while nobody
            // holds the role is the owner's to establish now; one a member's role sees is that
            // member's, which wakes the owner should it leave anything to it (slice WS-A11.2). A
            // frontier settled without running behind which a later member started is the
            // owner's to pass: its settlement wakes only a registered owner
            // (`unstarted_settled`).
            let frontier = family.frontier.load(Ordering::Acquire);
            let ready = family.root.is_doomed()
                || (!family.accepting()
                    && family
                        .slots
                        .lock(frontier)
                        .is_some_and(|slot| matches!(*slot, Slot::Complete(_))))
                || self.unstarted_passable(scope, &family, frontier);
            if !ready {
                return Step::Parked(WaitReason::Scope(scope));
            }
        }
    }

    /// The owner's arrival at one of its checkpoints after an event (ADR-020 P): `code` records it
    /// in the family while a hold may interrupt it, so the released step re-arrives.
    fn owner_arrival(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        family: &TxFamily,
        code: u8,
    ) -> Option<Step> {
        family.arrival.store(code, Ordering::Relaxed);
        let step = self.frame_checkpoint(heap, process, ARRIVALS[code as usize]);
        if step.is_none() {
            family.arrival.store(0, Ordering::Relaxed);
        }
        step
    }

    /// D.1 steps 1–3 for the contribution `contribution` at the frontier `position` (ADR-020
    /// D.2–D.4, E.1, E.3, F.6): an exhaustion ends the operation; otherwise the family extension
    /// and the validation — the code epoch (item 4), then `tm::validate_contribution` (items 1 to
    /// 3; a head's verdicts hold by construction, and it holds no datum) — decide its
    /// establishment, its invalidation, or the transaction's doom. `Some` when a checkpoint holds
    /// the owner.
    fn accept_contribution(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
        mut contribution: Box<Contribution>,
    ) -> Option<Step> {
        if contribution.outcome == MemberOutcome::Exhausted {
            return self.establish_exhaustion(heap, process, scope, family, position, contribution);
        }
        let record = &contribution.record;
        let validation = if record.code_epoch != self.code_epoch() {
            Validation::Doomed
        } else {
            tm::validate_contribution(
                &self.authority,
                heap,
                &**family,
                record.rv,
                &record.reads,
                &record.witness,
                record
                    .member
                    .as_ref()
                    .is_some_and(|link| link.mode == MemberMode::Candidate),
                |s, j| family.precedes(s, j, position),
            )
        };
        let validation =
            self.weigh_contribution(heap, &family.root, &mut contribution.record, validation);
        match validation {
            Validation::Valid => {
                self.establish_member(heap, process, scope, family, position, *contribution)
            }
            Validation::Invalid => {
                self.invalidate(heap, process, scope, family, position, *contribution)
            }
            Validation::Doomed => {
                // The contribution goes back into its slot, where the abandonment discards it.
                if let Some(mut slot) = family.slots.lock(position) {
                    *slot = Slot::Complete(contribution);
                }
                if family.root.doom(None) {
                    return self.owner_arrival(heap, process, family, ARRIVAL_DOOMED);
                }
                None
            }
        }
    }

    /// The establishment of a valid contribution (ADR-020 D.4, E.4, I.6, K.4; §16.7.8): a success
    /// merged into the family and the parent — its reads into R_est and its redo into D (an
    /// exhaustion there ends the operation, F.6), its undo entries, `afterCommit:` blocks and quota
    /// charges appended to the parent's, its chunks relabelled into the parent's label (which may
    /// allocate the label's list: no rollback), its result into the result Array —; a failure or a
    /// cancellation discarded — its reads kept in R_est as its witness, its entry in the
    /// aggregate, a failure's report label relabelled into the parent's label, so that its
    /// description belongs to the parent transaction (F.2, §19.9) —; the member's default
    /// allocation lease ended (its fresh storage the parent's from now on), the position's state,
    /// the derived decision, the next position ready; the member woken to settle, a driver
    /// requested, and `#childEstablished`, the step's last effect.
    fn establish_member(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
        contribution: Contribution,
    ) -> Option<Step> {
        let Contribution {
            mut record,
            outcome,
            payload,
            minimal,
            report,
        } = contribution;
        let success = outcome == MemberOutcome::Succeeded;
        let joined = family
            .delta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .establish(heap, success.then_some(&record.redo), &record.reads);
        if joined.is_err() {
            return self.establish_exhaustion(
                heap,
                process,
                scope,
                family,
                position,
                Box::new(Contribution {
                    record,
                    outcome: MemberOutcome::Exhausted,
                    payload: Oop::NULL,
                    minimal: None,
                    report,
                }),
            );
        }
        let member_pid = self.member_pid(scope, position);
        let member_object = self.member_object(heap, scope, position);
        let established = if success {
            // A success encoded no failure (F.2).
            discard_report(heap, report);
            if let Some(parent) = process.attempt.as_deref_mut() {
                parent.undo.append(record.undo.entries());
                parent.after_commit.append(&mut record.after_commit);
                for (lease, words) in record.quota.charges() {
                    parent.quota.charge(lease, words);
                }
            }
            let relabelled = heap.commit_attempt(record.id, Some(family.parent_label));
            debug_assert!(
                relabelled.is_ok(),
                "the member's label is open on no worker"
            );
            let results = self
                .ledger
                .with_scope(scope, |r| match r.kind {
                    ScopeKind::Collect | ScopeKind::FixedTree | ScopeKind::Associative => r.results,
                    _ => Oop::NULL,
                })
                .unwrap_or(Oop::NULL);
            if results.is_reference()
                && let Err(e) = rt_set_slot(heap, results, position as usize, payload)
            {
                return Some(Step::Error(e));
            }
            Establishment::Succeeded
        } else {
            self.discard_contribution(heap, &record, member_object);
            match (outcome, report) {
                // F.2 (slice WS-X2.1): an established failure's description belongs to the
                // parent transaction (§19.9) — its report label relabelled into the parent's, so a
                // parent retry discards it with the rest of the attempt's structured-invocation
                // state; nothing is allocated for it.
                (MemberOutcome::Failed, Some(report)) => {
                    let relabelled = heap.commit_attempt(report, Some(family.parent_label));
                    debug_assert!(relabelled.is_ok(), "the report label is open on no worker");
                }
                (_, report) => discard_report(heap, report),
            }
            match outcome {
                MemberOutcome::Failed => {
                    let origin = member_pid.map_or(0, |pid| pid.0);
                    Establishment::Failed(FailureEntry {
                        minimal: minimal.unwrap_or_else(|| {
                            MinimalFailure::new(Reason::EncodingExhaustion, origin)
                                .with_flag(flags::DETAIL_OMITTED)
                        }),
                        description: payload,
                    })
                }
                _ => Establishment::Cancelled,
            }
        };
        drop(record);
        // ADR-020 I.6, D.4 condition 5 (slice WS-A10.2): the member's grants return after the
        // merge or the discard, before the outcome is recorded, and its default allocation lease
        // ends.
        self.return_member_grants(heap, process, scope, position);
        if let Some(pid) = member_pid {
            self.end_default_of(pid);
        }
        let epoch = process.attempt.as_ref().map_or(0, |attempt| attempt.id.0);
        let sched = Arc::clone(&self.sched);
        let done = self
            .ledger
            .establish_position(scope, position, established, epoch, |pid| {
                sched.wake(pid);
            });
        if let Some(mut slot) = family.slots.lock(position) {
            *slot = Slot::Established(match established {
                Establishment::Succeeded => MemberOutcome::Succeeded,
                Establishment::Failed(_) => MemberOutcome::Failed,
                Establishment::Cancelled => MemberOutcome::Cancelled,
            });
        }
        family.frontier.store(position + 1, Ordering::Release);
        // J.3 (slice WS-F4.2): the frontier's running candidate is told that its turn has come.
        self.signal_turn(family, position + 1);
        if let Some(pid) = member_pid {
            self.sched.wake(pid);
        }
        // K.4: the positions the window now holds get drivers, outside the family's and the
        // ledger's locks — one for every position ready now, up to the pool's workers (slice
        // WS-A11.2).
        if let Some(done) = done.filter(|done| done.ready > 0) {
            self.request_family_drivers(scope, done.ready_total.max(done.ready));
        }
        self.owner_arrival(heap, process, family, ARRIVAL_ESTABLISHED)
    }

    /// An invalid contribution (ADR-020 D.2 items 1, 3, 4's code change aside; E.1): discarded —
    /// its undo replayed, its chunks discarded, its quota refunded, the member's name restored, its
    /// redo, reads, witness and outcome dropped — while its grants stay; its slot hands the drained
    /// record back, `#childInvalidated`, and the member is woken to re-execute as the head. The
    /// owner reaches the checkpoint before the wake (0.8.1's release gate): woken first, the
    /// member could re-execute on another worker of the parallel executor and pass its own
    /// checkpoints and notes before the owner's `#childInvalidated` (F-34.3-058's witness failed
    /// in 1 of 15 soaks over seeds 1..1000 on 0.8.0's tree and in 14 of 20 on the candidate's,
    /// where WS-L1c's library had widened the window; 0 of 20 with the wake after).
    fn invalidate(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
        contribution: Contribution,
    ) -> Option<Step> {
        let member_object = self.member_object(heap, scope, position);
        let Contribution {
            mut record, report, ..
        } = contribution;
        self.discard_contribution(heap, &record, member_object);
        // F.2: an invalid candidate's report label goes with its contribution.
        discard_report(heap, report);
        drain(&mut record);
        if let Some(mut slot) = family.slots.lock(position) {
            *slot = Slot::Reexecute(record);
        }
        // ADR-020 N.1 (slice WS-E7.1): the diagnostics' count of invalidations.
        family.note_invalidation();
        self.ledger.invalidate_position(scope, position);
        let step = self.owner_arrival(heap, process, family, ARRIVAL_INVALIDATED);
        if let Some(pid) = self.member_pid(scope, position) {
            self.sched.wake(pid);
        }
        step
    }

    /// A member's or R_est's witness exhaustion at its turn (ADR-020 F.6): its contribution
    /// discarded — nothing depends on it (D.6) —, the operation's unfinished positions cancelled
    /// and the operation ended with an operation-level `ResourceExhausted` failure (ADR-018 D.4 row
    /// 2's), delivered in the parent's valid transactional execution; the member's position
    /// established cancelled, so that it settles.
    fn establish_exhaustion(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        position: u32,
        contribution: Box<Contribution>,
    ) -> Option<Step> {
        let member_object = self.member_object(heap, scope, position);
        self.discard_contribution(heap, &contribution.record, member_object);
        discard_report(heap, contribution.report);
        drop(contribution);
        // F.6, I.6 (slice WS-A10.2): its grants return at its turn, after the discard.
        self.return_member_grants(heap, process, scope, position);
        let entry = FailureEntry {
            minimal: MinimalFailure::new(Reason::ApplicationExhaustion, process.pid)
                .with_flag(flags::DETAIL_OMITTED),
            description: Oop::NULL,
        };
        self.cancel_structured(scope, CancelSource::Operation(entry));
        let epoch = process.attempt.as_ref().map_or(0, |attempt| attempt.id.0);
        let sched = Arc::clone(&self.sched);
        self.ledger
            .establish_position(scope, position, Establishment::Cancelled, epoch, |pid| {
                sched.wake(pid);
            });
        if let Some(mut slot) = family.slots.lock(position) {
            *slot = Slot::Established(MemberOutcome::Cancelled);
        }
        family.frontier.store(position + 1, Ordering::Release);
        self.signal_turn(family, position + 1);
        if let Some(pid) = self.member_pid(scope, position) {
            self.sched.wake(pid);
        }
        self.owner_arrival(heap, process, family, ARRIVAL_ESTABLISHED)
    }

    /// The discard of a member's contribution (ADR-020 D.4, E.1, E.3, F.1–F.3): its undo entries
    /// replayed backwards, its labels' chunks discarded, its quota charges refunded, the name of
    /// the member's `Process` object `member_object` restored to its value at the member's entry
    /// — the name is per-process state the checkpoint restores (ADR-019 C.4), and a name the
    /// member allocated would dangle once its chunks go. Allocation-free, inside a `NoAllocZone`;
    /// the member's labels are open on no worker (it detached them at its hand-in).
    pub(crate) fn discard_contribution(
        &self,
        heap: &mut Heap,
        record: &Attempt,
        member_object: Oop,
    ) {
        let _zone = NoAllocZone::enter();
        crate::transactions::replay_undo(heap, record.undo.entries());
        // A fatal member's stand-in record (`settle_family_member`) has no label: its own was
        // discarded with its rollback.
        if record.id.is_valid() {
            for label in record
                .layers
                .iter()
                .rev()
                .map(|layer| layer.label)
                .chain(std::iter::once(record.id))
            {
                let discarded = heap.discard_attempt(label);
                debug_assert!(discarded.is_ok(), "the member's label is open on no worker");
            }
        }
        for (lease, words) in record.quota.charges() {
            self.ledger.refund_quota(lease, words);
        }
        // ADR-020 H.5 (F-34.3-135; slice WS-A10.2): its temporary footprints die with it.
        self.invalidate_temporaries(&record.temporaries);
        let name = record.checkpoint.name;
        if member_object.is_reference() && !name.is_null() {
            heap.set_slot(member_object, process_object::NAME, name);
        }
    }

    /// The pid of position `position` of `scope` (its operation's pid block).
    fn member_pid(&self, scope: ScopeIdx, position: u32) -> Option<Pid> {
        self.ledger.invocation_pid(scope, position)
    }

    /// The `Process` object of position `position` of the transactional operation `scope`, from
    /// the Array its admission allocated (B.5), or `Oop::NULL`.
    fn member_object(&self, heap: &Heap, scope: ScopeIdx, position: u32) -> Oop {
        self.ledger
            .with_scope(scope, |r| r.processes)
            .filter(|processes| processes.is_reference())
            .and_then(|processes| rt_slot(heap, processes, position as usize).ok())
            .unwrap_or(Oop::NULL)
    }

    /// Ends the default allocation lease of the settled or established member `pid` (ADR-018 A9.1,
    /// ADR-020 I.6): its fresh storage stops excluding everyone else and consolidates into its
    /// parent. Idempotent and allocation-free. By the member's pid: a member never takes its
    /// record from a worker's batch (ADR-021 E.4 f), so the map holds it.
    pub(crate) fn end_default_of(&self, pid: Pid) {
        if self
            .authority
            .read()
            .end_default_shared(pid, None)
            .is_none()
        {
            self.authority.write().end_default(pid);
        }
    }

    /// The abandonment of a doomed transaction's operation by its owner (ADR-020 E.3, I.6): every
    /// contribution handed in discarded in its slot and its member woken, the operation's word set
    /// so that its unstarted positions settle without running and its running members are woken —
    /// they abandon at their next quantum's poll or cancellation point, without their cleanups
    /// ([`Interpreter::abandon_doomed_member`]) —; once every member has settled, the operation's
    /// grants returned and its record released, and the owner's own attempt retried from its
    /// outermost boundary, performing the root's wait at its retry point — or, when the owner is
    /// itself a member, abandoned as its members were, so that the outermost attempt retries.
    fn abandon_family(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
    ) -> Step {
        self.abandon_contributions(heap, scope, family);
        self.cancel_structured(scope, CancelSource::Fatal);
        if self.ledger.scope_state(scope) != Some(ScopeState::Settled) {
            if let Some(step) = self.frame_checkpoint(heap, process, "scopeJoinParked") {
                return step;
            }
            if self.ledger.push_scope_waiter(scope, Pid(process.pid)) {
                return Step::Parked(WaitReason::Scope(scope));
            }
        }
        // I.6 (slice WS-A10.2): every grant of the abandoned operation — its own, and its
        // members' — returns only now, every member having stopped and discarded its contribution,
        // and before the retry; `#leaseReturned` after `#familyDoomed` and the discards.
        self.return_operation_grants(heap, process, scope);
        if let Some(credits) = self.ledger.free_scope(scope) {
            self.authority.return_tag_credits(credits);
        }
        self.world.remove_family(scope);
        if let Some(attempt) = process.attempt.as_deref_mut() {
            attempt.operation = None;
        }
        if process
            .attempt
            .as_deref()
            .is_some_and(|attempt| attempt.member.is_some())
        {
            return self.member_conflict(heap, process, RetryWait::None, Some(Conflict::Doomed));
        }
        let wait = family.root.take_wait();
        self.retry_attempt(heap, process, wait)
    }

    /// The end of a transactional operation (ADR-020 C.6, H.4): every position established, every
    /// member settled — the fold of the family into the parent's record (`tm::Tx::fold`: R_P and
    /// R_est into its read set, P back into its redo, D applied in logical order, in place for an
    /// object a label of the record owns — undo-logged unless the innermost label does — and into
    /// the innermost layer otherwise, its `rv` the family's) —, the family released, the outcome
    /// arbitrated afresh from the aggregate the owner's establishments filled, and M4's delivery
    /// in the parent's valid transactional execution. A witness exhaustion at the fold aborts an
    /// outer attempt without retrying and makes a parent member hand in an exhaustion (F.6).
    fn finish_family(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        family: &Arc<TxFamily>,
        c_now: bool,
    ) -> Step {
        if let Err(conflict) = self.fold_family(heap, process, family) {
            self.world.remove_family(scope);
            if let Some(attempt) = process.attempt.as_deref_mut() {
                attempt.operation = None;
            }
            self.return_operation_grants(heap, process, scope);
            if let Some(credits) = self.ledger.free_scope(scope) {
                self.authority.return_tag_credits(credits);
            }
            return self.retry_attempt_for(heap, process, RetryWait::None, Some(conflict));
        }
        // I.6 (slice WS-A10.2): the operation's own grants return when it ends, before its
        // outcome is delivered; its members' returned at their establishments.
        self.return_operation_grants(heap, process, scope);
        self.world.remove_family(scope);
        if let Some(attempt) = process.attempt.as_deref_mut() {
            attempt.operation = None;
        }
        let Some(kind) = self.ledger.with_scope_mut(scope, |r| {
            r.recorded = Some(r.aggregate.arbitrate());
            r.kind
        }) else {
            return Step::Error(VmError::Layout("a delivery without its scope"));
        };
        self.deliver_structured(heap, process, index, scope, kind, c_now)
    }

    /// C.6's fold of `family` into the record of its parent `process`, under the family's delta
    /// lock (a leaf lock: the fold allocates no heap object).
    fn fold_family(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        family: &Arc<TxFamily>,
    ) -> Result<(), Conflict> {
        let Some(record) = process.attempt.as_deref_mut() else {
            return Ok(());
        };
        let Attempt {
            id,
            age,
            rv,
            reads,
            redo,
            chunks,
            layers,
            undo,
            marks,
            member,
            witness,
            ..
        } = record;
        // Slice WS-A11.2: members that established themselves relabelled their chunks into the
        // parent's label on their own workers, whose stamps this record never reads (A.5, C.6):
        // its ranges, and its layers', are read again at their next test.
        chunks.invalidate();
        for layer in layers.iter_mut() {
            layer.chunks.invalidate();
        }
        let mut labels = Labels::new(*id, chunks, layers);
        let tx = Tx::new(*age, rv, reads, redo).in_layer(marks.redo);
        let mut tx = match member {
            None => tx,
            Some(link) => tx.with_view(
                ViewRef {
                    family: &*link.family,
                    head: link.mode == MemberMode::Head,
                },
                witness,
            ),
        };
        let heap: &Heap = heap;
        let mut delta = family.delta.lock().unwrap_or_else(PoisonError::into_inner);
        let family_rv = family.rv.load(Ordering::SeqCst);
        tx.fold(
            heap,
            (&family.frozen.redo, &family.frozen.reads),
            &mut delta,
            family_rv,
            |entry| {
                let object = entry.location.object();
                if !labels.owns(heap, object) {
                    return false;
                }
                if !labels.owns_innermost(heap, object) {
                    let old = crate::transactions::old_contents(heap, entry.location);
                    undo.log(entry.location, old, |object| heap.ident_hash(object));
                }
                true
            },
        )
        .map_err(|fault| match fault {
            ModeFault::Conflict(conflict) => conflict,
            _ => Conflict::Exhausted,
        })
    }

    /// An owner that ends fatally while its family lives (ADR-020 E.3, M; D.6): the transaction
    /// doomed, so that its members abandon wherever they meet the doom, every contribution handed in
    /// discarded and its member woken, and the family orphaned — traced by the world from now on,
    /// its parent's record going with the rollback — until the operation's record is freed
    /// (`settle_owned_operations`).
    pub(crate) fn orphan_family_at_fatal_end(&mut self, heap: &mut Heap, process: &mut Process) {
        let Some(family) = process
            .attempt
            .as_ref()
            .and_then(|attempt| attempt.operation.clone())
        else {
            return;
        };
        family.root.doom(None);
        let scope = family.scope;
        self.abandon_contributions(heap, scope, &family);
        self.world.orphan_family(scope);
        if let Some(attempt) = process.attempt.as_deref_mut() {
            attempt.operation = None;
        }
    }

    /// Whether `scope` is a live transactional operation (the worker's operation cache).
    pub(crate) fn is_transactional_operation(&mut self, heap: &Heap, scope: ScopeIdx) -> bool {
        self.operation(heap, scope)
            .is_some_and(|op| op.view.transactional)
    }

    /// The settlement of a family member's process (ADR-020 H.3; `Executor`'s settlement of a
    /// transactional operation's invocation): ADR-018 D.3's minus what its establishment did. A
    /// member settles after its establishment or abandoned. One that ended fatally — a VM error
    /// ending it before it handed its outcome in — hands in a failure (`VmFault`) on its own
    /// behalf — `ApplicationExhaustion` marked out of memory when `out_of_memory` (D199, slice
    /// WS-K96) —, for its owner to establish in order, and its settlement waits on `#turn` until
    /// its position is established or abandoned (`Some`: the executor parks it, as D.6 parks an
    /// owner's), as one that ended with its outcome handed in does. Then its default allocation
    /// lease ends and its unsettled count drops (`Ledger::settle_established`, waking the owner at
    /// zero and for an abandonment). Allocation-free but for the fatal hand-in's box.
    pub(crate) fn settle_family_member(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        scope: ScopeIdx,
        position: u32,
        out_of_memory: bool,
    ) -> Option<WaitReason> {
        if let Some(family) = self.operation_family(heap, scope) {
            let mut guard = family.slots.lock(position);
            // Asked under the slot's lock, as at a hand-in (`hand_in_outcome`): an abandonment
            // dooms first and empties the slots after, each under its own lock, so it finds the
            // stand-in handed in below.
            let doomed = family.root.is_doomed();
            if doomed {
                // E.3: a record handed back for a re-execution that never ran holds the family's
                // `Arc` through its link; the slot gives it up, or the family would leak.
                let dropped = guard.as_deref_mut().and_then(|slot| {
                    matches!(slot, Slot::Reexecute(_))
                        .then(|| std::mem::replace(slot, Slot::Unstarted))
                });
                drop(guard);
                drop(dropped);
            } else if guard
                .as_deref()
                .is_some_and(|slot| matches!(slot, Slot::Complete(_)))
            {
                return Some(WaitReason::Turn(scope));
            } else if let Some(slot) = guard.as_deref_mut()
                && matches!(slot, Slot::Running { .. } | Slot::Reexecute(_))
            {
                let checkpoint = EntryCheckpoint {
                    name: Oop::NULL,
                    ..EntryCheckpoint::default()
                };
                let mut record = Box::new(Attempt::new(
                    mt_core::AttemptId(0),
                    mt_process::FrameRef {
                        index: 0,
                        generation: 0,
                    },
                    0,
                    family.rv.load(Ordering::SeqCst),
                    family.code_epoch,
                    checkpoint,
                ));
                record.member = Some(MemberLink {
                    family: Arc::clone(&family),
                    position,
                    mode: MemberMode::Head,
                });
                *slot = Slot::Complete(Box::new(Contribution {
                    record,
                    outcome: MemberOutcome::Failed,
                    payload: Oop::NULL,
                    // D199 (slice WS-K96): out of memory outside a lease hands in the record
                    // its first observation makes a typed `ResourceExhausted`.
                    minimal: Some(if out_of_memory {
                        crate::executor::out_of_memory(process.pid)
                    } else {
                        MinimalFailure::new(Reason::VmFault, process.pid)
                            .with_flag(flags::DETAIL_OMITTED)
                    }),
                    report: None,
                }));
                drop(guard);
                let sched = Arc::clone(&self.sched);
                self.ledger
                    .complete_position(scope, position, |waiters| sched.wake_all(waiters));
                return Some(WaitReason::Turn(scope));
            }
        }
        self.end_default_lease(process);
        // An established member's settlement drops the unsettled count without the scope slab's
        // lock, through the operation's shared states from this worker's operation cache (slice
        // WS-A11.2; `Ledger::settle_established_member`); an abandonment takes the locked path.
        let sched = &self.sched;
        match self.operations.cached(scope) {
            Some(op) => {
                self.ledger.settle_established_member(
                    scope,
                    &op.view.states,
                    position,
                    |waiters| sched.wake_all(waiters),
                );
            }
            None => {
                self.ledger
                    .settle_established(scope, position, |waiters| sched.wake_all(waiters));
            }
        }
        None
    }
}

/// Whether a member at `position` of `family` runs as the head (ADR-020 C.3, J.2): every position
/// before it is established — the frontier has reached it, the establishment being in logical
/// order. The frontier is stored after the predecessor's slot is set established and before its
/// turn is signalled (`signal_turn`), so it tells what the predecessor's slot told under the one
/// slot lock before slice WS-A11.2.
///
/// **Under a window of 0** — M6a's serial readiness, and every operation a sequential lending
/// chains (H.5) — a member is always the head (slice WS-K23). There a position becomes ready only
/// at its predecessor's successful establishment (`Ledger::establish_position`, whose window opens
/// at the next position alone; a failure or a cancellation established derives the operation's
/// cancellation instead, E.4), which comes after the predecessor's merge into D and the return of
/// its grants, but before the acceptor stores the frontier (`establish_member`,
/// `establish_by_member`): a driver that claims the position in between would otherwise read the
/// old frontier and start a candidate, which reads past D, misses its predecessor's writes and is
/// re-executed (E.1) — against H.5's "a sequentially lent member therefore always runs as the
/// head". A re-execution under a window of 0 is the frontier's too. Under a wider window such a
/// member still starts as a candidate, which the window permits — so does a reduction's combining
/// node made ready by its operands' establishment —: its turn is signalled after the frontier's
/// store, and its validation decides; it may cost a re-execution, never a wrong result.
fn is_head(family: &TxFamily, position: u32) -> bool {
    family.window == 0 || family.frontier.load(Ordering::Acquire) >= position
}

/// A member starting — at its materialisation or a re-execution — at `position` of `family`
/// (ADR-020 B.3, C.3, J.2–J.3; slice WS-F4.2): its mode, the head when every predecessor is
/// established and a candidate otherwise, decided under its slot's lock and published there as
/// `Slot::Running { mode }`, where an establishment looks for a running candidate after it moves
/// the frontier (`signal_turn`), so a candidate's turn is never missed — the frontier read here
/// under the slot's lock is either the one before that establishment (and its signal finds the
/// candidate) or the one after (the head) —; a stale turn flag of an earlier execution is
/// cleared. The mode is fixed from here to the member's promotion (D.5: "prior recording", one
/// interpretation for the whole execution).
fn start_running(family: &TxFamily, position: u32) -> MemberMode {
    let mut guard = family.slots.lock(position);
    let mode = if is_head(family, position) {
        MemberMode::Head
    } else {
        MemberMode::Candidate
    };
    if let Some(slot) = guard.as_deref_mut() {
        *slot = Slot::Running { mode };
    }
    if let Some(flag) = family.turns.get(position as usize) {
        flag.store(false, Ordering::Release);
    }
    if let Some(flag) = family.parked.get(position as usize) {
        flag.store(false, Ordering::Relaxed);
    }
    drop(guard);
    mode
}

/// Whether a member of `family` past `position` has started (`unstarted_passable`): the slots of
/// the window's positions past it, each read under its stripe's lock.
fn started_later(family: &TxFamily, position: u32) -> bool {
    let last = position
        .saturating_add(family.window)
        .min(family.positions.saturating_sub(1));
    (position.saturating_add(1)..=last).any(|later| {
        family
            .slots
            .lock(later)
            .is_some_and(|slot| !matches!(*slot, Slot::Unstarted))
    })
}

/// Takes the contribution handed in at the frontier `position` of `family` for the acceptor's
/// establishment (ADR-020 D.1), its slot `Running { Head }` meanwhile; `None` when none is there.
fn take_frontier_contribution(family: &TxFamily, position: u32) -> Option<Box<Contribution>> {
    let mut slot = family.slots.lock(position)?;
    if !matches!(*slot, Slot::Complete(_)) {
        return None;
    }
    match std::mem::replace(
        &mut *slot,
        Slot::Running {
            mode: MemberMode::Head,
        },
    ) {
        Slot::Complete(contribution) => Some(contribution),
        _ => None,
    }
}

/// Discards a member's report label (ADR-020 F.2; slice WS-X2.1), if it has one: the chunks its
/// failure's description was encoded into, when the contribution is invalid or abandoned, or its
/// outcome is not established as a failure — the next collection drops their objects, which
/// nothing established refers to. Allocation-free; the label is open on no worker (it was closed
/// after the encoding).
fn discard_report(heap: &mut Heap, report: Option<mt_core::AttemptId>) {
    if let Some(report) = report {
        let discarded = heap.discard_attempt(report);
        debug_assert!(discarded.is_ok(), "the report label is open on no worker");
    }
}

/// Empties the slot at `position` of `family` for an abandonment (ADR-020 E.3), leaving it
/// `Unstarted`: answers the contribution handed in there and not yet established, for its
/// discard, and drops the drained record an invalidation handed back for a re-execution that never
/// ran — each holds the family's `Arc` through its member link, so a slot keeping one would leak
/// the family. Nothing for any other slot.
fn take_complete(family: &TxFamily, position: u32) -> Option<Box<Contribution>> {
    let taken = {
        let mut slot = family.slots.lock(position)?;
        if !matches!(*slot, Slot::Complete(_) | Slot::Reexecute(_)) {
            return None;
        }
        std::mem::replace(&mut *slot, Slot::Unstarted)
    };
    match taken {
        Slot::Complete(contribution) => Some(contribution),
        _ => None,
    }
}

/// Drops what an invalid member's record holds (ADR-020 E.1): its logs, its witness, its
/// registrations and its checkpoint's copies — the record handed back carries nothing of the
/// discarded execution, so nothing of it refers into its discarded chunks.
fn drain(record: &mut Attempt) {
    record.undo.clear();
    record.reads.clear();
    record.redo.clear();
    record.witness.clear();
    record.after_commit.clear();
    record.layers.clear();
    record.quota.clear();
    record.checkpoint = EntryCheckpoint::default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_authority::shared;
    use mt_authority::tm::Location;
    use mt_core::layout::shared_storage_object as so;
    use mt_core::{AttemptId, ClassIndex, Format, WorkerId};
    use mt_heap::{HeapConfig, RootSet};
    use mt_ledger::{Plan, ScopeInit, Topology};
    use mt_process::FrameRef;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    /// A `SharedStorage`-shaped object of one cell holding 0, rooted in `roots`.
    fn storage(heap: &mut Heap, roots: &mut RootSet) -> Oop {
        let request = AllocRequest::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            so::slot_count(1),
        )
        .with_tag(Tag::RUNTIME);
        let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
        shared::initialise(heap, oop, 1, int(0), Oop::NULL);
        roots.push(oop);
        oop
    }

    /// An outer attempt's process, the owner of a transactional collection of `positions`
    /// positions whose family it founds over an empty frozen view, under M6a's window of 0.
    fn owner(interp: &mut Interpreter, positions: u32) -> (Process, ScopeIdx, Arc<TxFamily>) {
        owner_under(interp, positions, 0)
    }

    /// [`owner`] under the speculation window `window` (ADR-020 J.2).
    fn owner_under(
        interp: &mut Interpreter,
        positions: u32,
        window: u32,
    ) -> (Process, ScopeIdx, Arc<TxFamily>) {
        let ledger = Arc::clone(&interp.ledger);
        let mut reservation = ledger
            .reserve(Plan {
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        let scope = ledger.accept_scope(
            &mut reservation,
            ScopeInit {
                kind: ScopeKind::Collect,
                owner: Pid(1),
                origin: Pid(1),
                owner_actor: None,
                band: 1,
                pool: mt_core::PoolId::DEFAULT,
                cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                base_pid: Pid(100),
                topology: Topology::collection(positions),
                credits: 0,
                endpoints: Vec::new(),
                handle: Oop::NULL,
                results: Oop::NULL,
                inputs: Oop::NULL,
                minimal_failure: Oop::NULL,
                minimal_cancellation: Oop::NULL,
                callable: Oop::NULL,
                bindings: Oop::NULL,
                receiver: Oop::NULL,
            },
        );
        drop(reservation);
        assert_eq!(
            ledger.make_transactional(scope, Oop::NULL, window),
            Some(window)
        );
        let mut parent = Process::new(
            1,
            Oop::NULL,
            mt_authority::AuthorityContext::new(
                1,
                mt_authority::RegionId(1),
                mt_authority::SubdivisionId(3),
            ),
        );
        let id = AttemptId(10);
        parent.attempt = Some(Box::new(Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 0,
            },
            id.0,
            tm::read_version(),
            interp.code_epoch(),
            EntryCheckpoint::default(),
        )));
        parent.txn = Some(id);
        interp.found_family(
            &mut parent,
            scope,
            positions,
            window,
            Pid(100),
            FrozenView::new(),
        );
        let family = parent.attempt.as_ref().unwrap().operation.clone().unwrap();
        (parent, scope, family)
    }

    /// The candidate success of the member at `position`: it wrote `cell := position` into its
    /// redo buffer, and its witness holds a verdict decided by the grant of the position after it
    /// — which a head never meets as a preceding one — and an external one, both holding (D.2
    /// item 3, D.3).
    fn contribution(
        heap: &Heap,
        family: &Arc<TxFamily>,
        scope: ScopeIdx,
        position: u32,
        cell: Location,
    ) -> Box<Contribution> {
        let id = AttemptId(20 + u64::from(position));
        let mut record = Interpreter::member_record(
            id,
            FrameRef {
                index: 0,
                generation: 0,
            },
            family,
            position,
            EntryCheckpoint::default(),
            MemberMode::Head,
        );
        crate::transactions::tx(&mut record)
            .write(heap, cell, int(i64::from(position)))
            .unwrap();
        for decider in [
            Decider::Position {
                scope,
                position: position + 1,
            },
            Decider::External,
        ] {
            record.witness.record_verdict(VerdictEntry {
                subject: VerdictSubject::Tag(Tag::RUNTIME),
                op: VerdictOp::Read,
                verdict: VerdictOutcome::Admitted,
                decider,
            });
        }
        Box::new(Contribution {
            record: Box::new(record),
            outcome: MemberOutcome::Succeeded,
            payload: int(i64::from(position)),
            minimal: None,
            report: None,
        })
    }

    #[test]
    fn the_acceptor_establishes_in_logical_order_whatever_the_completion_order() {
        // ADR-020 D.1, D.4, R.4 (slice WS-F4.1): three members hand their contributions in, in
        // each of the six orders; the owner's acceptor, stepped after every hand-in, establishes
        // a position only once every earlier one is established — the frontier is always the
        // longest prefix of positions handed in —, its heads' verdict entries hold (D.2 item 3),
        // and the family's delta holds the last position's write, logical order deciding, never
        // the completion order.
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in orders {
            let mut heap = Heap::new(HeapConfig {
                initial_words: 1 << 12,
                max_words: 1 << 16,
                ..HeapConfig::default()
            });
            let mut roots = RootSet::new();
            let cell = Location::Cell {
                storage: storage(&mut heap, &mut roots),
                index: 0,
            };
            let mut interp = Interpreter::new(&heap);
            let (mut parent, scope, family) = owner(&mut interp, 3);
            let mut handed = [false; 3];
            for position in order {
                let handed_in = contribution(&heap, &family, scope, position, cell);
                *family.slots.lock(position).unwrap() = Slot::Complete(handed_in);
                interp.ledger.complete_position(scope, position, |_| {});
                handed[position as usize] = true;
                let step = interp.run_acceptor(&mut heap, &mut parent, 0, scope, false);
                assert_eq!(step, Step::Parked(WaitReason::Scope(scope)), "{order:?}");
                let prefix = handed.iter().take_while(|&&h| h).count() as u32;
                assert_eq!(
                    family.frontier.load(Ordering::Acquire),
                    prefix,
                    "{order:?} after {position}"
                );
                family.slots.for_each(|p, slot| {
                    assert_eq!(
                        matches!(slot, Slot::Established(MemberOutcome::Succeeded)),
                        p < prefix,
                        "{order:?}: position {p}"
                    );
                });
            }
            let delta = family.delta.lock().unwrap();
            assert_eq!(delta.redo.len(), 1);
            assert_eq!(delta.redo.entries()[0].value, int(2), "{order:?}");
            drop(delta);
            assert_eq!(
                interp.ledger.with_scope(scope, |r| r.derived),
                Some(None),
                "no derived decision"
            );
        }
    }

    #[test]
    fn candidates_learn_their_turn_and_a_position_that_never_started_is_passed() {
        // ADR-020 C.3, J.2–J.3, D.1 (slice WS-F4.2): a member starts as the head when its
        // predecessor is established and as a candidate otherwise, its mode published in its slot
        // under the slot lock; the owner sets the turn flag of the frontier's running candidate
        // only, and a re-execution clears a stale flag. A position the derived decision settled
        // without running is passed at the frontier only once a later member has started — its
        // contribution must not wait behind it —, never while none has (M6a's settlement), and
        // never under a window of 0, which lets no later member start.
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut interp = Interpreter::new(&heap);
        let (_parent, scope, family) = owner_under(&mut interp, 3, 2);
        assert_eq!(start_running(&family, 0), MemberMode::Head);
        assert_eq!(start_running(&family, 1), MemberMode::Candidate);
        assert_eq!(start_running(&family, 2), MemberMode::Candidate);
        let flag = |p: usize| family.turns[p].load(Ordering::Acquire);
        interp.signal_turn(&family, 0);
        assert!(!flag(0), "a head has no turn to wait for");
        interp.signal_turn(&family, 1);
        assert!(flag(1), "the frontier's running candidate");
        // Position 0 established as an establishment leaves it: its slot, then the frontier.
        *family.slots.lock(0).unwrap() = Slot::Established(MemberOutcome::Succeeded);
        family.frontier.store(1, Ordering::Release);
        assert_eq!(
            start_running(&family, 1),
            MemberMode::Head,
            "a re-execution at its turn"
        );
        assert!(!flag(1), "the stale flag cleared");
        // Position 1 settles cancelled without running (the word set before it was claimed),
        // while position 2 runs ahead.
        *family.slots.lock(1).unwrap() = Slot::Unstarted;
        *family.slots.lock(2).unwrap() = Slot::Unstarted;
        interp
            .ledger
            .cancel_scope(scope, CancelSource::Fatal, |_| {}, |_| {});
        assert!(
            !interp.pass_unstarted(scope, &family, 1),
            "no later member started: nothing waits behind it"
        );
        assert_eq!(start_running(&family, 2), MemberMode::Candidate);
        assert!(interp.pass_unstarted(scope, &family, 1));
        assert_eq!(family.frontier.load(Ordering::Acquire), 2);
        assert!(matches!(
            *family.slots.lock(1).unwrap(),
            Slot::Established(MemberOutcome::Cancelled)
        ));
        assert!(flag(2), "the next running candidate told of its turn");
    }

    #[test]
    fn under_a_window_of_0_a_member_made_ready_starts_as_the_head_before_the_frontier_moves() {
        // ADR-020 H.5, C.3, J.2 (slice WS-K23): under a window of 0 — every operation a
        // sequential lending chains — the ledger makes position 1 ready at position 0's
        // establishment, before the acceptor stores the frontier (`establish_member`), and a
        // driver may materialise it in between. Its member starts as the head: as a candidate it
        // would read past D, miss its predecessor's write and be re-executed (E.1) — the rare
        // failure "Expected 4 but was 5" of TransactionLocalGrantTest's sequential lending under
        // the parallel executor. Under a window of 1 the same gap still starts a candidate, which
        // the window permits: the frontier decides there.
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut interp = Interpreter::new(&heap);
        let (_parent, scope, family) = owner(&mut interp, 2);
        assert_eq!(start_running(&family, 0), MemberMode::Head);
        let done = interp
            .ledger
            .establish_position(scope, 0, Establishment::Succeeded, 0, |_| {});
        assert_eq!(
            done.map(|done| done.ready),
            Some(1),
            "position 1 made ready"
        );
        assert_eq!(
            family.frontier.load(Ordering::Acquire),
            0,
            "the frontier not stored yet"
        );
        assert_eq!(start_running(&family, 1), MemberMode::Head);

        let mut interp = Interpreter::new(&heap);
        let (_parent, scope, family) = owner_under(&mut interp, 3, 1);
        assert_eq!(start_running(&family, 0), MemberMode::Head);
        let done = interp
            .ledger
            .establish_position(scope, 0, Establishment::Succeeded, 0, |_| {});
        assert_eq!(
            done.map(|done| done.ready),
            Some(1),
            "position 2 made ready, position 1 ready from the start"
        );
        assert_eq!(family.frontier.load(Ordering::Acquire), 0);
        assert_eq!(start_running(&family, 1), MemberMode::Candidate);
        assert_eq!(start_running(&family, 2), MemberMode::Candidate);
    }

    #[test]
    fn a_doom_discards_the_contributions_handed_in_without_allocating() {
        // ADR-020 E.3, B.7 (slice WS-F4.1; R.4's abandonment allocation-free under the guard):
        // the transaction doomed while position 0's member, invalidated, has not re-executed yet
        // — the record handed back to it waits in its slot — and two later contributions wait in
        // theirs, the owner's step abandons the operation inside a `NoAllocZone` — each
        // contribution discarded, the slots emptied, so that no record keeps the family alive
        // through its link, the operation's word set, the positions that never started settled
        // cancelled — and waits for the member to settle.
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let cell = Location::Cell {
            storage: storage(&mut heap, &mut roots),
            index: 0,
        };
        let mut interp = Interpreter::new(&heap);
        let (mut parent, scope, family) = owner(&mut interp, 3);
        let holders = Arc::strong_count(&family);
        let mut claimed = [0u32; 1];
        assert_eq!(interp.ledger.claim_positions(scope, &mut claimed), 1);
        let Contribution {
            record: mut handed_back,
            ..
        } = *contribution(&heap, &family, scope, 0, cell);
        drain(&mut handed_back);
        *family.slots.lock(0).unwrap() = Slot::Reexecute(handed_back);
        for position in [1, 2] {
            let handed_in = contribution(&heap, &family, scope, position, cell);
            *family.slots.lock(position).unwrap() = Slot::Complete(handed_in);
        }
        assert_eq!(Arc::strong_count(&family), holders + 3);
        // The owner waits for position 0's member, parked as its join is when a doom comes (its
        // registration as the scope's waiter grows the waiter list, which keeps its capacity).
        assert_eq!(
            interp.run_acceptor(&mut heap, &mut parent, 0, scope, false),
            Step::Parked(WaitReason::Scope(scope))
        );
        assert!(family.root.doom(Some(RetryWait::None)));
        assert!(!family.root.doom(None), "first writer wins");
        // The owner's whole abandonment step under the guard: the debug global allocator panics
        // at any allocation inside the zone.
        let step = {
            let _zone = NoAllocZone::enter();
            interp.run_acceptor(&mut heap, &mut parent, 0, scope, false)
        };
        assert_eq!(step, Step::Parked(WaitReason::Scope(scope)));
        let mut unstarted = true;
        family
            .slots
            .for_each(|_, slot| unstarted &= matches!(slot, Slot::Unstarted));
        assert!(unstarted);
        assert_eq!(
            Arc::strong_count(&family),
            holders,
            "no slot keeps a record, and with it the family"
        );
        assert_eq!(
            interp.ledger.with_scope(scope, |r| r.is_cancelled()),
            Some(true)
        );
        assert_eq!(interp.ledger.with_scope(scope, |r| r.unsettled()), Some(1));
        assert_eq!(family.root.take_wait(), RetryWait::None);
        // The running member abandons and settles: the operation has settled, for the owner's
        // next step to release it.
        assert!(interp.ledger.settle_established(scope, 0, |_| {}));
        assert_eq!(interp.ledger.scope_state(scope), Some(ScopeState::Settled));
    }

    #[test]
    fn a_candidate_waits_for_its_turn_until_its_turn_or_a_doom_calls() {
        // ADR-020 J.3, E.3 (slice WS-WK; `Executor::waits_on`): a candidate woken from
        // `WaitReason::Turn` waits on while it lies under the frame of the access or the send it
        // waits with; its turn's flag and its transaction's doom call it out of the wait, each by
        // itself, before any wake or cancellation request that goes with them. A head waits for
        // no turn, nor does a candidate under any other frame.
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut interp = Interpreter::new(&heap);
        let (parent, scope, family) = owner_under(&mut interp, 2, 1);
        let nil = interp.nil;
        let candidate = |frame: Option<NativeKind>| {
            let mut member = Process::new(
                101,
                Oop::NULL,
                mt_authority::AuthorityContext::new(
                    101,
                    mt_authority::RegionId(1),
                    mt_authority::SubdivisionId(3),
                ),
            );
            let phase = ChildPhase::Body;
            let boundary = member.push_native_fresh(
                NativeKind::ChildBoundary { phase },
                Marker::AbortBoundary,
                nil,
            );
            let id = AttemptId(31);
            member.attempt = Some(Box::new(Interpreter::member_record(
                id,
                boundary,
                &family,
                1,
                EntryCheckpoint::default(),
                MemberMode::Candidate,
            )));
            member.txn = Some(id);
            if let Some(frame) = frame {
                member.push_native_fresh(frame, Marker::RuntimeCleanup, nil);
            }
            member
        };
        let access = NativeKind::ReExecute {
            wait: mt_process::ReExecuteWait::Turn(scope),
        };
        let send = NativeKind::Resend {
            selector: nil,
            arity: 0,
            lookup_class: Oop::NULL,
        };
        for frame in [access, send] {
            let mut member = candidate(Some(frame));
            assert!(Interpreter::still_waits_for_turn(&member, scope));
            assert!(!Interpreter::family_calls(&member));
            family.turns[1].store(true, Ordering::Release);
            assert!(Interpreter::family_calls(&member), "its turn");
            family.turns[1].store(false, Ordering::Release);
            let link = member.attempt.as_deref_mut().unwrap().member.as_mut();
            link.unwrap().mode = MemberMode::Head;
            assert!(!Interpreter::still_waits_for_turn(&member, scope));
        }
        assert!(!Interpreter::still_waits_for_turn(&candidate(None), scope));
        let member = candidate(Some(access));
        assert!(!Interpreter::family_calls(&parent));
        assert!(family.root.doom(None));
        assert!(
            Interpreter::family_calls(&member),
            "a doom, no word set yet"
        );
        assert!(Interpreter::family_calls(&parent), "and its owner");
    }

    #[test]
    fn a_doomed_members_cancellation_point_abandons_without_its_cleanups() {
        // ADR-020 E.3 (slice WS-F4.2): the owner's abandonment of a doomed operation sets the
        // operation's word while a candidate runs beside the detector, before its next quantum's
        // poll. At its next cancellation point the candidate accepts the word and, its
        // transaction doomed, abandons as at its poll: the frames above its boundary dropped
        // without their cleanups — never unwound —, its boundary abandoning, not the detector.
        // Undoomed, nothing abandons it, and the acceptance unwinds as everywhere.
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut interp = Interpreter::new(&heap);
        let (_parent, scope, family) = owner_under(&mut interp, 2, 1);
        let nil = interp.nil;
        let mut member = Process::new(
            101,
            Oop::NULL,
            mt_authority::AuthorityContext::new(
                101,
                mt_authority::RegionId(1),
                mt_authority::SubdivisionId(3),
            ),
        );
        let word = Arc::new(std::sync::atomic::AtomicBool::new(false));
        member.cancel = mt_process::Cancellation::sticky(Arc::clone(&word));
        let boundary = member.push_native_fresh(
            NativeKind::ChildBoundary {
                phase: ChildPhase::Body,
            },
            Marker::AbortBoundary,
            nil,
        );
        let id = AttemptId(31);
        member.attempt = Some(Box::new(Interpreter::member_record(
            id,
            boundary,
            &family,
            1,
            EntryCheckpoint::default(),
            MemberMode::Candidate,
        )));
        member.txn = Some(id);
        // A frame of the callback's whose drop hook an unwinding would run.
        member.push_native_fresh(
            NativeKind::ReExecute {
                wait: mt_process::ReExecuteWait::Turn(scope),
            },
            Marker::RuntimeCleanup,
            nil,
        );
        assert!(
            interp
                .abandon_doomed_member(&mut heap, &mut member)
                .is_none(),
            "undoomed, the cancellation unwinds"
        );
        assert_eq!(member.frames.len(), 2);
        // The detector, elsewhere, dooms the transaction; the owner's abandonment sets the word.
        assert!(family.root.doom(None));
        word.store(true, Ordering::Relaxed);
        assert!(member.accept_cancellation());
        assert_eq!(
            interp.unwind(
                &mut heap,
                &mut member,
                Pending::Terminate(Termination::Cancelled)
            ),
            Step::Continue
        );
        assert_eq!(member.frames.len(), 1, "the callback's frames dropped");
        assert!(matches!(
            member.frames[0].kind,
            FrameKind::Native(NativeKind::ChildBoundary {
                phase: ChildPhase::Abandoning { detector: false }
            })
        ));
    }
}
