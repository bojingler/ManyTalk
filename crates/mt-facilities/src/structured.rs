//! The primitives of structured execution (ADR-018 J; `corpus/PRIMITIVES.md` "Structured
//! execution"): task scopes, scoped results and child authorities, parallel collections and
//! reductions, leases, footprints and grants, their diagnostics, and `Array >> asReadOnlyCopy`.
//!
//! The implementations live below this crate, beside the machinery they share — the executor's
//! settlement of structured children (`mt_interp::structured`) and the barrier
//! (`mt_interp::primitives`' ownership module); this module is the table's view of them, as
//! `actors` is for ADR-017. Slice M4.0 registers every row failing into its method body (A.6, N);
//! the streams fill the implementations without changing a row.

use mt_interp::{primitives, structured};

use crate::PrimFn;

/// `TaskScope class >> privateRun:` (E.2, E.6).
pub(crate) const SCOPE_RUN: PrimFn = structured::prim_scope_run;
/// `TaskScope >> privateFork:plan:` and `privateForkAll:plan:` (E.3).
pub(crate) const SCOPE_FORK: PrimFn = structured::prim_scope_fork;
/// `TaskScope >> join` (E.5).
pub(crate) const SCOPE_JOIN: PrimFn = structured::prim_scope_join;
/// `TaskScope >> state` (E.2).
pub(crate) const SCOPE_STATE: PrimFn = structured::prim_scope_state;
/// `ScopedResult >> value` (E.7).
pub(crate) const SCOPED_RESULT_VALUE: PrimFn = structured::prim_scoped_result_value;
/// `ScopedResult >> outcome` (E.7).
pub(crate) const SCOPED_RESULT_OUTCOME: PrimFn = structured::prim_scoped_result_outcome;
/// `privateParallel:kind:plan:` of `Collection` and `ValueSequence` (F.2–F.5).
pub(crate) const COLLECTION_RUN: PrimFn = structured::prim_collection_run;
/// `privateReduce:initial:structure:plan:` of `Collection` and `ValueSequence` (F.6).
pub(crate) const REDUCTION_RUN: PrimFn = structured::prim_reduction_run;
/// `ChildAuthority >> allocationNamed:`, `allocations`, `leases` (E.1).
pub(crate) const CHILD_AUTHORITY_AT: PrimFn = structured::prim_child_authority_at;
/// `BorrowLease >> return`, `AllocationLease >> return` (B.6).
pub(crate) const LEASE_RETURN: PrimFn = primitives::lease_return;
/// `isReturned`, `footprint`, `destination`, `remainingRedelegationDepth` (B.2, C.5).
pub(crate) const LEASE_STATE: PrimFn = primitives::lease_state;
/// `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`
/// (C.7).
pub(crate) const LEASE_TEMPORARY_FOOTPRINTS: PrimFn = primitives::lease_temporary_footprints;
/// `FootprintDescriptor >> release` (C.7).
pub(crate) const FOOTPRINT_RELEASE: PrimFn = primitives::footprint_release;
/// `RegionControl >> wholeRegionFootprint` (B.3).
pub(crate) const REGION_WHOLE_FOOTPRINT: PrimFn = primitives::region_whole_footprint;
/// `SharedStorageControl >> footprint` (B.5).
pub(crate) const SHARED_STORAGE_FOOTPRINT: PrimFn = primitives::shared_storage_footprint;
/// `RuntimeDiagnostics class >> leases` (K).
pub(crate) const LEASES_SNAPSHOT: PrimFn = primitives::leases_snapshot;
/// `RuntimeDiagnostics class >> scopes` (K).
pub(crate) const SCOPES_SNAPSHOT: PrimFn = structured::prim_scopes_snapshot;
/// `OwnedRegion >> grants` (K).
pub(crate) const REGION_GRANTS: PrimFn = primitives::region_grants;
/// `Array >> asReadOnlyCopy` (F.7).
pub(crate) const ARRAY_AS_READ_ONLY_COPY: PrimFn = structured::prim_array_as_read_only_copy;
