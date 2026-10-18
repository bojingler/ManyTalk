//! Structured execution (ADR-018 E, F; spec §10–12): task scopes and their forks, joins and
//! exits, parallel collections and reductions, and the delivery of their outcomes — beside the
//! executor's settlement of structured children, which they share. `mt_facilities::structured`
//! registers the primitives after the kernel table (ADR-017's pattern for actors).
//!
//! **Slice M4.0** (ADR-018 A.6, N) lands the vocabulary only: every primitive of this module is
//! registered and fails into its method body, which signals that structured execution is not
//! available yet. WS-F3 replaces the bodies (scopes, forks and joins in F3.1–F3.2, collections in
//! F3.3, reductions in F3.4, transfer collections in F3.5); the façades of the corpus
//! (`Kernel-Structured`) already send them, so no registration or corpus selector changes when
//! they land. The lease and footprint primitives of the same table live in
//! [`crate::primitives`]'s ownership module (WS-A6, WS-A8).

use mt_heap::Heap;
use mt_process::Process;

use crate::primitives::{PrimCall, PrimResult};
use crate::{Interpreter, VmError};

/// What a primitive answers.
type Out = Result<PrimResult, VmError>;

/// The interim answer of every primitive of slice M4.0: fail into the method body.
fn unavailable() -> Out {
    Ok(PrimResult::Fail)
}

/// `TaskScope class >> privateRun: aBlock` (`scopeRun`, ADR-018 E.2, E.6): admits the scope
/// with its aggregate, activates the block above the scope's exit frame and answers the
/// block's value after exit. Fails into its body until WS-F3.
pub fn prim_scope_run(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    unavailable()
}

/// `TaskScope >> privateFork: aBlock plan: aPlanOrNil` and `privateForkAll:plan:`
/// (`scopeFork`, ADR-018 E.3, B.3): one compound acceptance per fork, or of every block of
/// `forkAll:`. Fails into its body until WS-F3.
pub fn prim_scope_fork(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    unavailable()
}

/// `TaskScope >> join` (`scopeJoin`, ADR-018 E.5): closes the scope, waits on
/// `WaitReason::Scope` and delivers the recorded outcome. Fails into its body until WS-F3.
pub fn prim_scope_join(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    unavailable()
}

/// `TaskScope >> state` (`scopeState`, ADR-018 E.2): the owner's view of the scope's state.
/// Fails into its body until WS-F3.
pub fn prim_scope_state(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    unavailable()
}

/// `ScopedResult >> value` (`scopedResultValue`, ADR-018 E.7). Fails into its body until
/// WS-F3.
pub fn prim_scoped_result_value(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `ScopedResult >> outcome` (`scopedResultOutcome`, ADR-018 E.7). Fails into its body until
/// WS-F3.
pub fn prim_scoped_result_outcome(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `Collection >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil` and
/// `ValueSequence`'s (`collectionRun`, ADR-018 F.2–F.5). Fails into its body until WS-F3.
pub fn prim_collection_run(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `Collection >> privateReduce: aBlock initial: v structure: aSymbol plan: aPlanOrNil` and
/// `ValueSequence`'s (`reductionRun`, ADR-018 F.6). Fails into its body until WS-F3.
pub fn prim_reduction_run(_: &mut Interpreter, _: &mut Heap, _: &mut Process, _: &PrimCall) -> Out {
    unavailable()
}

/// `ChildAuthority >> allocationNamed:`, `allocations`, `leases` (`childAuthorityAt`, ADR-018
/// E.1). Fails into its body until WS-F3.6.
pub fn prim_child_authority_at(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `RuntimeDiagnostics class >> scopes` (`scopesSnapshot`, ADR-018 K): the live structured
/// operations by kind and state. Fails into its body until WS-F3.
pub fn prim_scopes_snapshot(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}

/// `Array >> asReadOnlyCopy` (`arrayAsReadOnlyCopy`, ADR-018 F.7): a fresh read-only identity
/// Array (tag 1) with the receiver's elements, the kernel's slices for `parallelSort:`. Fails
/// into its body until ADR-018's round 2.
pub fn prim_array_as_read_only_copy(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Out {
    unavailable()
}
