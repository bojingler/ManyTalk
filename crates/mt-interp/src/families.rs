//! Closed-child families (ADR-020 B.3–B.5, D, E, H; §20.1–20.13, §16.7; Companion §2.3–2.6, §4.6):
//! transaction-compatible `parallelCollect:`, `parallelDo:` and reductions inside a transaction,
//! whose invocations are **members** of a family with their parent, the attempt that admitted the
//! operation. Implemented beside `structured`, whose admission, join and delivery they extend, as
//! `transactions` is beside the interpreter loop.
//!
//! **What WS-F4.1 builds here** (round 1, M6a): the transactional admission's family
//! (`mt_process::family::TxFamily`, the parent's view frozen into it, H.2), the members' lifecycle
//! — a `ChildBoundary` frame below the corpus entry, the member's attempt record with its
//! `MemberLink`, the hand-in of its record and candidate outcome to its slot after its labels are
//! detached, the turn wait, the re-execution with the same `Process` and the settlement after its
//! establishment (B.3–B.5, D.1, E.1–E.2, H.3) —, the **acceptor** in the owner's join step, which
//! establishes the frontier's contribution in logical order after validating it (D.1–D.4), the
//! derived decision (E.4), the doom and the whole-outer-attempt retry (E.3), and the fold at the
//! operation's end (C.6). WS-F4.2 adds the window and the candidates (M6b, J).
//!
//! **Slice M6.0 declares the module** (ADR-020 A.6): the stubs below — the acceptor's step and a
//! member's hand-in, each a fatal error of the process should anything call it, since no family
//! exists — and the attempt functions of the rows `collectionRun` and `reductionRun`
//! (`PrimitiveEntry::fun_in_attempt`, declared, still refusing). The rows stay `Staged`, so the
//! effect gate refuses them inside an attempt before either function runs, with the message that
//! names stage 6; without an attempt record — the rest of the step that ended an attempt, a
//! `Process.txn` a test set by hand — the send is ordinary execution's, and the attempt functions
//! call the rows' ordinary functions, as the rows did before they had a second one.

use mt_core::ScopeIdx;
use mt_heap::Heap;
use mt_process::Process;

use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult};
use crate::{Interpreter, Step, VmError};

/// The refusal of a transaction-compatible operation inside an attempt before WS-F4.1 (ADR-019
/// H.1's staging; ADR-020 H.1): `TransactionEffectError` before effect, naming the primitive and
/// the stage, as the effect gate's for a `Staged` row.
fn refuse_until_families(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let message = format!(
        "primitive {} inside a transaction: a structured transaction-compatible operation, available inside a transaction only through closed child transactions, which arrive with stage 6 (ADR-019 G, H.1; ADR-020 H.1, slice WS-F4.1)",
        call.name
    );
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::TRANSACTION_EFFECT_ERROR,
        &message,
    )
}

/// `collectionRun` inside an attempt (ADR-020 H.1, H.2; the row's `fun_in_attempt`): the
/// transactional admission of a parallel collection's family, WS-F4.1's — `#collectTransfer`
/// refused before its empty-input path with §11.9.6's message. **Slice M6.0**: declared and still
/// refusing; the row stays `Staged`, so the gate refuses first. Without an attempt record the send
/// is ordinary execution's: the row's ordinary function.
pub fn prim_collection_run_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if process.attempt.is_none() {
        return crate::structured::prim_collection_run(interp, heap, process, call);
    }
    refuse_until_families(interp, heap, process, call)
}

/// `reductionRun` inside an attempt (ADR-020 H.1, K.4; the row's `fun_in_attempt`): the
/// transactional admission of a reduction's family, whose combining nodes are members established
/// in left-to-right postorder (§12.5), WS-F4.1's. **Slice M6.0**: declared and still refusing, as
/// [`prim_collection_run_in_attempt`].
pub fn prim_reduction_run_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if process.attempt.is_none() {
        return crate::structured::prim_reduction_run(interp, heap, process, call);
    }
    refuse_until_families(interp, heap, process, call)
}

impl Interpreter {
    /// The acceptor (ADR-020 D.1; §20.2, §16.7.8): the owner's step of the transactional
    /// operation `scope`'s join, establishing the frontier's complete contributions in logical
    /// order — family extension, validation, merge or discard, the grants' return, the aggregate
    /// entry, the derived decision, the next members woken and drivers requested —, then the fold
    /// and the delivery once every position is established and every member settled.
    ///
    /// Slice M6.0 fixes the signature; WS-F4.1 builds the loop. Until then no family exists, and
    /// a call is a fatal error of the process.
    pub fn run_acceptor(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        scope: ScopeIdx,
    ) -> Step {
        let _ = (heap, process, scope);
        Step::Error(VmError::Layout(
            "an acceptor's step (ADR-020 D.1: no family exists before WS-F4.1)",
        ))
    }

    /// A member's completion (ADR-020 D.1, B.4): its candidate outcome complete — its in-scope
    /// unwinding and export done —, it arrives at `#childCompleted`, detaches its labels from its
    /// worker, hands its record and outcome to its slot under the family's lock, wakes the owner
    /// when its position is the frontier, and parks on `WaitReason::Turn`.
    ///
    /// Slice M6.0 fixes the signature; WS-F4.1 builds the hand-in. Until then no member exists,
    /// and a call is a fatal error of the process.
    pub fn hand_in(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        let _ = (heap, process);
        Step::Error(VmError::Layout(
            "a member's hand-in (ADR-020 D.1: no family member exists before WS-F4.1)",
        ))
    }
}
