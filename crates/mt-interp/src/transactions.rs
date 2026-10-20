//! Transactions (§16–19; ADR-019 B, H, L, O): `Transaction atomic:` and its abort boundary, the
//! effect gate, deferred effects and failure export, implemented beside the interpreter loop they
//! switch — as `structured` is for ADR-018 — and registered by `mt-tx`
//! (`mt_tx::PRIMITIVES`, as `mt_facilities::structured` registers `structured`'s rows).
//!
//! **Slice M5.0 lands the vocabulary** (ADR-019 A.6): the primitives of O implemented here —
//! `atomicRun`, `transactionIsActive`, `afterCommit`, `attemptsSnapshot` — as stubs that fail
//! into their method bodies, which say that transactions are not available yet; the hooks the
//! boundary calls ([`TxHooks`], whose bodies live above this crate: the interim ones are
//! WS-T1.1's, the export's WS-X1.1's); and the signature of the retry transition
//! ([`Interpreter::retry_attempt`]). The streams fill the bodies without changing a row:
//!
//! - **WS-T1.1** entry (B.4) and the boundary frame (`mt_process::NativeKind::AtomicBoundary`),
//!   the `InAttempt` mode with the undo log, commit and abort through interim hooks, normal exit
//!   and transfers, cancellation through the boundary (B.5, B.7); **WS-T1.2** the retry (B.6)
//!   with TL2 inside attempts; **WS-T1.3** the effect gate (H.1, `PrimitiveEntry::tx`), the
//!   abort boundary's interception (L.1), `afterCommit:` and the `Transcript`'s deferral (H.4),
//!   code changes dooming attempts (B.10), `attemptsSnapshot` (N).
//! - **WS-X1.1** the export, the reconstruction and the reserved failure (L.3–L.7) behind
//!   [`TxHooks`].
//!
//! Until then no attempt exists: `Process.txn` and `Process.attempt` stay `None`, the run loop
//! dispatches to `Plain` alone (`Interpreter::run_for`), and nothing answers
//! [`Step::ModeSwitch`].

use mt_core::Oop;
use mt_heap::Heap;
use mt_ledger::MinimalFailure;
use mt_process::{Process, RetryWait};

use crate::primitives::{PrimCall, PrimResult};
use crate::{Interpreter, Step, VmError};

/// What the export at an abort boundary produced (ADR-019 L.3, L.7): the `TxHooks::export`
/// result the boundary hands to `TxHooks::reconstruct` after the rollback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    /// A `FailureDescription` for the receiving domain, allocated outside the attempt's chunks
    /// (`AllocationClass::Reporting`, `AllocRequest::outside_attempt`; L.3).
    Description(Oop),
    /// The encoding could not allocate, or a fault hook fired (§27.6.10 row 3): the receiving
    /// domain gets the reserved `TransactionFailure` filled with this record, without allocating
    /// (L.7; §27.6.4).
    Minimal(MinimalFailure),
    /// A read of the export could not be made consistent: the attempt retries instead of
    /// exporting (L.3; §19.2: "internal conflict retries do not export application failure
    /// descriptions").
    Retry,
}

/// `TxHooks::reserve_failure` (ADR-019 B.4 step 1, L.7): secures the reporting reservation of an
/// attempt's entry in `Process.reserved_failure` — the one held when it was allocated with the
/// tag `Interpreter::runtime_tag` answers now, else a `TransactionFailure` allocated with that
/// tag outside any attempt (`AllocationClass::Reporting`, after the fault hook
/// `(BeforeCompoundAcceptance, Reporting, AttemptEntry)`). `Ok(false)` when it cannot: the entry
/// signals `ResourceExhausted` before any effect.
pub type ReserveFailure = fn(&mut Interpreter, &mut Heap, &mut Process) -> Result<bool, VmError>;

/// `TxHooks::export` (ADR-019 L.3; §18.2 step 4, §19.3–19.6, §19.11.5): encodes the exception
/// crossing the boundary for the receiving domain before the rollback, through the trusted
/// encoder with `Recipient::AbortBoundary`, reading the attempt's view. The exception is the
/// argument; the implementation roots it across its allocations.
pub type ExportFailure =
    fn(&mut Interpreter, &mut Heap, &mut Process, Oop) -> Result<Export, VmError>;

/// `TxHooks::reconstruct` (ADR-019 L.4; §18.2 steps 5–8, §19.9): after the rollback, the fresh
/// exception the `atomic:` send signals — a typed reconstruction, or a `TransactionFailure`
/// (descriptive delivery, or the reserved one under exhaustion, L.6–L.7) — built with the tag
/// `Interpreter::runtime_tag` answers, after the fault hook `(DuringFailureEncoding, Reporting,
/// FailureReconstruct)`.
pub type Reconstruct =
    fn(&mut Interpreter, &mut Heap, &mut Process, Export) -> Result<Oop, VmError>;

/// The transaction hooks (ADR-019 A.6, L): function pointers that `mt_tx::install` sets, as
/// `mt_facilities::install` sets the `FailureEncoder`, because their bodies need the facilities'
/// encoder and reconstructor, which live above this crate. Copied into every sibling interpreter.
#[derive(Clone, Copy, Debug)]
pub struct TxHooks {
    /// The reporting reservation of an entry ([`ReserveFailure`]).
    pub reserve_failure: ReserveFailure,
    /// The export at the boundary ([`ExportFailure`]).
    pub export: ExportFailure,
    /// The reconstruction after the rollback ([`Reconstruct`]).
    pub reconstruct: Reconstruct,
}

/// `Transaction class >> privateAtomic: aBlock` (ADR-019 B.1–B.7, L; §16.1, §18.1): one attempt
/// of the transaction, flattened inside an attempt (B.2). Slice M5.0: fails into the method body,
/// which signals that transactions are not available yet (WS-T1.1 builds it).
pub fn prim_atomic_run(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `Transaction class >> isActive` (ADR-019 B.1): whether the active process runs in an attempt.
/// Slice M5.0: fails into the method body (WS-T1.3).
pub fn prim_transaction_is_active(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `Transaction class >> afterCommit: aBlock` (ADR-019 H.4; §30.3): registers a deferred effect
/// with the attempt, or evaluates the block at once outside one. Slice M5.0: fails into the
/// method body (WS-T1.3).
pub fn prim_after_commit(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `RuntimeDiagnostics class >> attempts` (ADR-019 N; §31): the live attempts, counts and pids
/// only. Slice M5.0: fails into the method body (WS-T1.3).
pub fn prim_attempts_snapshot(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

impl Interpreter {
    /// The internal retry of an attempt (ADR-019 B.6; §16.5, §17.1): drops every frame above
    /// the boundary without running `ensure:` or `ifCurtailed:` blocks — only the bounded
    /// `RuntimeCleanup` hooks of native frames run —, rolls back (C: the undo log replayed, the
    /// redo buffer and the read set dropped, the entry checkpoint restored, the transaction-local
    /// grants returned, the quota charges credited back, the chunks discarded), and enters the
    /// boundary's `Retry { wait }` phase, whose `#atomicRetrying` is a cancellation point and
    /// whose next attempt takes a fresh id with the same age. Answers the step's end,
    /// `Step::ModeSwitch` (C.1). The triggers: a failed commit (D.5), a read whose extension
    /// failed (D.3), a changed code epoch (B.10), a waiting access inside the attempt (I.3,
    /// `RetryWait::Grants`), a transaction-local conflict with an older attempt (F.3, M6).
    ///
    /// Slice M5.0 fixes the signature; WS-T1.2 builds the transition and hands it to WS-A9 with
    /// [`RetryWait`]. Until then no attempt exists, and the call is a fatal error of the process.
    pub fn retry_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        wait: RetryWait,
    ) -> Step {
        let _ = (heap, process, wait);
        Step::Error(VmError::Layout(
            "an attempt to retry (ADR-019 B.6: no attempt exists before WS-T1.2)",
        ))
    }
}
