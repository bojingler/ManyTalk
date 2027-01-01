# ADR-018: M4 runtime interfaces — structured execution: grants and borrows, allocation leases, compound acceptance, task scopes, parallel collections and reductions, cheaper children

Status: Accepted (the administrator's approval 2026-10-19 after the acceptance review: "ADR-018
accepted as built, with the departures in its implementation notes and the amendments made at M4's
close; open questions as recommended; reissuing retired tags and the in-image compiler's
parallelCollect: in M7"). Written as the design round of milestone M4 (2026-10-18) and revised
twice the same day after an independent review of the specification and the code and its
re-check ("Review and revision"), implemented by its streams (see the implementation notes, whose
departures are part of the accepted record) and closed with M4 on 2026-10-19 (see "Verification
at M4's close", which also records the decisions on the streams' questions). Its two
amendments of 2026-10-19 are accepted as built (the administrator's approval 2026-10-19: "ADR-018
(as in file ADR-018-m4-structured-execution-runtime-interfaces.md) approved"): "Amendment: default
allocation leases and redelegation without a depth", which changes C.1–C.5, C.7 and G.3, and
"Amendment: scoped results observed per fork", which changes E.7. "Amendment: no parallel sequential
fold", which changes F.1 and F.6, is accepted as built (the administrator's approval 2026-10-19:
"D25, D26, ADR-011-A11 and ADR-018-A12 approved"). Date: 2026-10-18
Spec: §4.7–4.8 and §4.11 (borrowing and the minimum protocol), §4.13.4 (disjointness),
§4.15–4.16 (ordinary grants: requests, establishment, exclusive and read-only borrows,
conflicting access, return, disjoint plans, sequential lending; §4.16.5–4.16.7 only as the hooks
M5 needs), §4.21–4.23 (allocation leases, bounded redelegation, temporary footprints, the corpus
patterns of §4.22.11, §4.22.12.5 and §4.23.9), §6.2 (inheritance), §6.8.5–6.8.7 (cell policies,
capture plans, authority plans), §7 (boundary validation), §8.6 and §8.8–8.10 (scope
propagation, outcome-mediated cancellation, structured arbitration, established child
cancellation), §10 (task scopes), §11 including §11.9 (parallel and transfer-result collections),
§12 (reductions), §14 (structured work in actor turns), §15.4–15.7, §27.2–27.4 (service,
helping, obstruction), §27.6 (the full admission ledger; §27.6.10 rows 4, 5 and 7), §31, §33.6
examples 1–3, 8, 12–14, 23, 27–29, §34.3 (stage 4); Companion §2 (callback identity, the
nontransactional variant), §4 (structured admission and partial progress), §6; ADR-002, ADR-003,
ADR-006 (the day-one hooks), ADR-011, ADR-013, ADR-015 (H3), ADR-016, ADR-017

## Context

Milestone M4 is spec stage 4: "task scopes, collections, borrowing, settlement, and reduction
contracts" (§34). Its exit is the 75 stage-4 rows of `conformance/matrix.toml`, with every row of
stages 1 to 3 (98) staying green, under both executors and over the 1000-seed soak, and the
criterion that M2's close moved here: `parallelCollect:` scales on 16 cores down to bodies of
about 10 µs, the granularity that futures created by one process did not reach (ADR-011,
"The administrator's decisions at M2's close", item 1). The design round found 77 rows staged 4; the
review re-staged two whose text needs later stages (M.1), leaving these 75:

- the borrow bullets of §34.3: F-34.3-018 to F-34.3-024 (read-only capabilities versus read-only
  borrows, exclusive and read-only borrows through retained aliases, establishment without a
  partial child, return under cancellation and cleanup failure, disjoint plans, sequential
  lending);
- the §6.8 and §11.9 bullets: F-34.3-005, F-34.3-039, F-34.3-040, F-34.3-044 to F-34.3-046;
- the structured-outcome bullets: F-34.3-012, F-34.3-067 to F-34.3-077, F-34.3-079;
- "Delegated allocation" (F-34.3-092 to F-34.3-101, F-34.3-104), the stage-4 part of "Required
  illustrative outcome" (F-34.3-134, F-34.3-136, F-34.3-137, F-34.3-140, F-34.3-141) and
  "Recursive allocation delegation" (F-34.3-158 to F-34.3-167, F-34.3-170 to F-34.3-172);
- Companion §6's structured-admission bullets C-6-011 to C-6-014;
- §27.6.10 rows 4, 5 and 7 (X-27.6.10-04, -05, -07);
- the §33.6 examples 1–3, 8, 12–14, 23, 27–29 (E-33.6-…) and the corpus patterns R-4.22.12.5-01
  and R-4.23.9-01.

The roadmap adds the fault-injection rows, a region and lease inspector, and two items of D17:
an `#actorClosed` checkpoint after the closing transition and per-turn roles for schedule
scripts (ADR-017, WS-D3 notes). **Slice 0 of M4 is WS-A5** (D17; ADR-017 open question 4),
done and merged (fd163e2; ADR-017 "Amendment (M4 slice 0, D17)"): `ActorId { slot, generation }`
packed in one SmallInteger, `Domain::Actor` carrying the whole id, runtime layout version 4 with
`actor_reference::STATE` removed, `RuntimeDiagnostics actorCounts`, and `manytalk test` closing
the idle actors a test leaves. This record builds on it and does not redesign the actor table.
WS-A5 also found that region and subdivision records are never freed — one per spawned actor or
process (its question 2 for the administrator) —, which G.3 takes on.

What already exists and is reused, verified in the code on fef329d (WS-A5 changed the actor ids,
the layout version and the actor table only; the revision is based on fd163e2):

- **The lease vocabulary, unused.** `mt_authority::tables` declares `LeaseId(u32)`, `LeaseKind {
  Exclusive, ReadOnly, Alloc { dest } }` and a typed `Lease` stub; `AuthorityTables::lease`
  answers `BorrowConflict` and `return_lease` answers `InvalidFootprint` for every call.
  `SubdivisionKind::Fresh(LeaseId)` exists and nothing creates one. `Subdivision.range_grants`
  exists and `AuthorityTables::check` refuses every access to a subdivision whose count is not
  zero ("until M4 adds per-object range checks"). `Region` carries no grant tree, and
  `AuthorityContext` (`context.rs`) carries `pid`, `actor`, `home`, `alloc_stack` and the two
  per-operation caches but no lease list. `mt_process::WaitReason::Lease(LeaseId)` ("a lease
  return (M4)") is declared and never parked on.
- **Registration** (§4.13; M1c): `RegionControl >> registerSubregionContaining:`,
  `registerRangeOf:from:length:`, `registerDisjointRanges:`, `unregister:` and
  `FootprintDescriptor unionOf:` (`mt_interp::primitives::ownership`) over
  `AuthorityTables::register_subregion`, `register_range`, `create_union`, `invalidate`. A range
  record keeps the target's identity hash, layout version 0 and the bounds; the descriptor object
  keeps the target. Only an explicit `OwnedRegion create` region has a control; a process's
  default region has none.
- **Shared-storage grants, prepared.** `shared_storage_object::STATE` holds `READONLY_COUNT_MASK`,
  `EXCLUSIVE_ACTIVE` and `PENDING_EXTERNAL`, the orec encoding has `OREC_GRANTED`, and
  `mt_authority::shared::state_permits_write` answers `CellError::ReadOnlyGranted` or
  `ExclusiveActive`; nothing sets either.
- **Plans** (ADR-013): the value `CapturePlan` with `snapshotting`, `borrowing`, `allocating`
  and the derived `snapshotKey`; the façades of independent operations reject requests
  (`CapturePlan >> asIndependentPlan`); `mt_interp::capture::resolve_plan` answers
  `PlanError::Borrowing` or `Allocating` for a non-empty request facet; `CapturePlanBuilder`
  knows `snapshot:` and `snapshotAll:` only; `AllocationDomain select:during:` already documents
  "a RegionControl, an allocation lease, or nil" as its argument.
- **The ledger** (ADR-011 C.3, ADR-017 A.2): `ChildRecord` with the placeholders `parent`,
  `scope: Option<ScopeIdx>` (`ScopeIdx(pub u32)`, "M4 placeholder") and `settle_next`;
  `MinimalFailure.position` ("position within an aggregate (M4), not packed"); `Capacities {
  children, endpoints, actors }`; `Plan { children: u16, endpoints: u16 }`; child records in 16
  shards with atomic admission; `Ledger::settle_child` inside a `NoAllocZone`. No lease,
  aggregate or scope record exists.
- **Children** (ADR-011 C.4): `child_create` (`mt_interp::primitives::concurrency`) resolves the
  plan and builds the one-shot template per child (`capture::resolve_plan`,
  `capture::build_template` with `Recipient::Child`), reserves one record, allocates a `Future`
  (and a `Task`), accepts, and materialises the process with `Interpreter::new_child_process`,
  which creates a `Domain::Process(pid)` region under the authority tables' write lock and
  allocates the `Process` object with that region's tag; `Executor::settle_from` and `assemble`
  settle it. A settled child is forgotten (`Scheduler::forget_settled`); its region is not:
  `AuthorityTables` keeps every region and subdivision in a `Vec` for the life of the session.
  `Process::snapshot_bindings` exists, but `child_create` never calls it, so children start
  without dynamic bindings.
- **Abrupt ends.** A failed heap allocation is `VmError::Allocation`, so any `alloc(...)?` on an
  interpreter or primitive path ends its process with `Step::Error`, which `Executor::assemble`
  settles `Failed(VmFault)` without unwinding: no frame of the process runs again.
- **Trusted fills.** Primitives that build objects (for example `shallowCopy` in
  `mt_interp::primitives::objects`) allocate with the process's current allocation tag and fill
  the new object with trusted writes (`rt_set_slot`), the rule of ADR-002 for storage "the
  primitive has just allocated"; bulk primitives authorize a tag once.
- **Scheduling.** `Scheduler::next_pid` is a monotonic `u32` counter; `Scheduler::helper_hint`
  answers only for `WaitReason::Future`; `Scheduler::flush_parked_caches` flushes every process
  that is not running (waiting or queued); `Interpreter::stop_world` and `Interpreter::quiesce`
  are the world stop and the quiescence round of ADR-015 H2/H7.
- **Boundaries and frames.** `Marker::AbortBoundary` stops handler search
  (`mt_interp::unwind`, `step_handler_search`), reserved for M5; native frames with
  `RuntimeCleanup` hooks (`AllocateDuring`, `FaultScope`) restore their state on every exit.
- **Fault injection.** The seven `InjectionPoint`s of §27.6.10 exist in `mt_core::categories`;
  `DuringTransferCollectionAssembly`, `DuringNestedLeaseReturn` and
  `DuringAggregateConstruction` have no runtime call site (only `mt-conformance`'s governor tests
  name them); `FaultOperation` has 13 entries; `RuntimeFaultInjection
  failAt:class:operation:nth:during:` installs a `CountingGovernor`.
- **The corpus.** `BorrowConflict` and `InvalidFootprint` exist (`Kernel-Exceptions`);
  `TestRunner isolated` runs a `Task` per test ("the independent tasks of M2 become a TaskScope in
  M4"); no collection has a parallel protocol (`Iterable`'s comment assigns them to `Collection`
  and below); `Interval` is a `ValueSequence`, not a `Collection`; the corpus `Compiler` offers
  `evaluate:` only, so no in-image compiler compiles packages yet.
- **What bounds short children** (ADR-011, "M2 exit measurements"): about 3.9 µs of overhead per
  future on one worker and about 5 µs of the creating process's own time per future on 15
  workers; on 15 workers child creation took 13 % of the samples, settlement 6 %, workers parked
  for garbage collections 7 %, the ledger's shards 3 %, the authority tables' lock — written by
  every child's region creation — 2 %.

Constraints that are not reopened: the accepted records (roadmap D16, D17) — std-only Rust with
`unsafe` confined to `mt-core` and `mt-heap` (ADR-007), one access barrier per logical location
(ADR-002), settlement never allocates (§27.6.8), the reference executor is the product until
stage 7, standard Smalltalk syntax (ADR-004, D6) with immutable temporaries (ADR-012), one
`under:` plan per operation (ADR-013), sealed class-side state (ADR-014), data-race freedom
through ownership with listed hand-overs (ADR-015), the declarative failure export (ADR-016),
quiescent image saves through stage 6 (assumption A7). Where the specification leaves a choice
this record takes the simplest option that keeps M5–M6 (transactions, closed parallel
transactions) open and says why; corpus selectors are corpus choices and are marked as such.

## Decision

### A. Vocabulary and slice M4.0

The shared vocabulary lands first, in one integrator slice (M4.0) after WS-A5, as ADR-011's slice
0 and ADR-017's A4.0 did; every stream compiles against it. M4 adds no syntax (D6): every protocol
below is ordinary unary, binary and keyword messages, and every operation that takes a plan takes
it as its one `under:` argument (ADR-013).

**A.1 Ids** (`mt_core::ids`, packed like `ChildIdx`: slot and generation in one non-negative
SmallInteger): `LeaseIdx { slot, gen }` replaces `mt_authority::LeaseId` (the ledger record and
the grant entry share it), `ScopeIdx { slot, gen }` replaces the ledger's placeholder.
`WaitReason::Lease(LeaseIdx)` keeps its kind `#lease`; `WaitReason::Scope(ScopeIdx)` (kind
`#scope`) is new: an owner waiting for its structured operation to settle. **`Pid` widens to 48
bits** (`Pid(pub u64)`, below 2⁴⁸, the width of the object-ID counter, D5; the integrator's
decision at the review): bulk operations draw a pid per invocation, and pids are never reused, so
`u32` would be reachable in a long run. The layouts already hold pids in SmallIntegers;
`Domain::Process`, `AuthorityContext.pid`, `Principal.pid`, the scheduler's slots and the ledger's
records follow, and exhausting the space is a resource failure at admission, never a wrap.

**The minimal failure record keeps the pid unpacked** (the second review). `MinimalFailure.origin`
widens with `Pid`, and the packed SmallInteger of §27.6.4 (ADR-011 C.3) keeps `category |
reason << 8 | flags << 16` only, 24 bits: with the origin at bit 24, as `MinimalFailure::pack`
puts it today, a 48-bit pid would need 72 bits where a SmallInteger holds 62. Every handle whose
outcome slot can hold a packed record gains an `ORIGIN` slot (A.2), which settlement writes with
the outcome, before the state's release store, without allocating; materialisation
(`failure_payload`, `cancellation_payload`) reads it. `FailureDescription of:` answers the 24-bit
form, its origin being the caller. The Rust record grows from 16 to 24 bytes. Repacking into all
62 bits (4-bit category, 6-bit reason, 4-bit flags, 48-bit origin) would fit but leave no spare
bit for M5–M8; capping pids below 2³⁸ instead would bound a session at about three days of
invocations at 10⁶ per second.

**Tags stay 32-bit** (H1, ADR-001) and are never reissued, so the tag space, not the pid space,
bounds a long-running image; G.3 states the limit and how exhausting it fails.

**A.2 Layouts** (`mt_core::layout`, runtime-protected unless stated). `RUNTIME_LAYOUT_VERSION`
advances from WS-A5's 4 to 5; `actor_reference::STATE` is already gone (WS-A5, D17).

```text
task_scope         SCOPE (packed ScopeIdx; nil after exit), OWNER (SmallInteger pid),
                   STATE (#open #settling #settled #exited), RECORDED (#successful #failed
                   #cancelled or nil), FAILURES (the recorded failure Array, kept for repeated
                   joins), DELIVERED (Boolean)                                     -- owner-bound
future_object      + ORIGIN at slot 3 (SmallInteger pid of a packed outcome, A.1); KIND moves to 4
scoped_result      CHILD, STATE, OUTCOME, ORIGIN (slots 0-3 as future_object, so publish_outcome
                   serves both), SCOPE (the task_scope), POSITION (SmallInteger), OWNER
                                                                                   -- owner-bound
transfer_receiver  + ORIGIN after RESULT (A.1)
child_authority    HOLDER (pid), BORROWS (Array of borrow_lease, request order), ALLOCATIONS
                   (Array of allocation_lease), NAMES (Array of Symbols)            -- holder-bound
borrow_lease       LEASE (packed LeaseIdx; nil once returned), HOLDER, FOOTPRINT (descriptor),
                   MODE (#exclusive #readOnly), STATE (#active #returned)          -- holder-bound
allocation_lease   LEASE, HOLDER, DESTINATION (RegionDescriptor), NAME (Symbol), DEPTH
                   (SmallInteger, the accepted remaining depth), STATE             -- holder-bound
borrow_request     MODE, FOOTPRINT, DELEGATION, ASSIGNMENT         -- corpus value classes whose
allocation_request DESTINATION, NAME, DEPTH, QUOTA, SOURCE         -- fields the resolver reads
                                                                   -- by position, as CapturePlan's
structured_failure the exception_object prefix (MESSAGE_TEXT, SIGNAL_CONTEXT, CAUSE), then KIND,
                   FAILURES, POSITIONS, OPERATION_FAILURES, OMITTED, TRUNCATED, CANCELLATION;
                   since runtime layout version 16 BODY_FAILURE (ADR-041 H.4)
footprint_descriptor_object  + LEASE (the issuing allocation lease of a temporary footprint, or nil)
```

The well-known classes after `ActorSpec`, in this order: `TaskScope`, `ScopedResult`,
`ChildAuthority`, `BorrowRequest`, `AllocationRequest`, `BorrowLease`, `AllocationLease`,
`StructuredFailure`, `ScopeFailure`, `CollectionFailure`, `ReductionFailure` (the runtime
instantiates the three at delivery), `NoResult`, `ScopeStateError`,
`AllocationDelegationDepthExceeded`.
`BoundaryKinds`: `TaskScope`, `ScopedResult`, `ChildAuthority`, `BorrowLease` and
`AllocationLease` are owner-bound (§7.5: a lease is "usable only by its designated execution";
§8.11.2: a task-scope handle is owner-bound); `BorrowRequest` and `AllocationRequest` are values
judged by their fields (§7.5: "descriptive only").

**A.3 Fault operations** (`FaultOperation`, corpus symbols in parentheses): `ScopeRun`
(`#scopeRun`), `ScopeFork` (`#scopeFork`), `CollectionAdmit` (`#collectionAdmit`, reductions
included), `CollectionInvoke` (`#collectionInvoke`, the materialisation of one invocation),
`CollectionHandoff` (`#collectionHandoff`), `LeaseGrant` (`#leaseGrant`, a sequential-lending
grant), `LeaseReturn` (`#leaseReturn`), `TemporaryFootprint` (`#temporaryFootprint`),
`AggregateBuild` (`#aggregateBuild`). The call sites are D.4's.

**A.4 Processes and frames** (`mt-process`): `Process.invocation: Option<(ScopeIdx, u32)>` (a
callback's operation and position; a fork child keeps `Process.child` and its record names the
scope); `Cancellation` gains the sticky linkage of E.4; `Marker::ScopeBoundary` and
`NativeKind::ScopeExit { scope }` (E.6); `NativeKind::StructuredJoin { scope }` (E.5).

**A.5 Ledger types and capacities** (`mt-ledger`, declarations only in M4.0): `LeaseRecord`,
`ScopeRecord` with its inline `Aggregate`, `Capacities { leases: 16_384, aggregates: 4_096 }`
beside the existing three (ADR-003's published defaults; flags `--ledger-leases`,
`--ledger-aggregates`), and `Plan` widened to `{ children: u32, endpoints: u32, leases: u32,
scopes: u16 }` — M2's `u16` cannot describe a bulk plan.

**A.6 Corpus skeletons**: the package `Kernel-Structured` (`#requires : [ #'Kernel-Concurrency',
#'Kernel-Ownership', #'Kernel-Collections' ]`) with the classes of E and F, the new classes of
`Kernel-Ownership` (B, C), every new primitive registered as failing into its method body, and
`corpus/PRIMITIVES.md`; `tools/stage_plan.py` gains `STAGES[4]` (M.4).

**A.7 Shared signatures and storage, so that the streams start apart** (the review's build-order
finding). M4.0 also lands what three streams would otherwise each rewrite:

- **The boundary signatures with interim verdicts** (`mt_authority::boundary`):
  `Recipient::Owner(Domain)` for stores under a lease (B.4) — values, shared and protocol objects
  and identity objects of that domain —, `validate_result(heap, tables, root, invoker)` for the
  results of structured children (B.4) — interim: the verdicts of `Recipient::Child` plus the
  invoker's own domain —, and `validate_structured(heap, tables, root, child, coverage)` for their
  captures, arguments and bindings — interim: the verdicts of `Recipient::Child`. WS-A6 (A6.2) adds
  grant coverage to both, WS-A8 the fresh-storage ancestry of the result check; callers never
  change.
- **The authority tables' storage**: regions, subdivisions and footprints held by id in maps
  instead of vectors, a tag below the high-water mark without a record meaning "retired, no
  region" (A4.6's `NO_REGION` semantics, now without a record per tag), one bit per retired tag
  recording the kind of its former owner, process or actor, one bit per freed footprint id
  recording its validity, and the tag budget's two counters, tags issued and tag credits held
  (G.3). WS-A6 owns `check` and the grants, WS-A7 the creation and retirement calls, WS-A8 the
  fresh subdivisions; none rewrites the storage.
- **The `Pid` widening** of A.1 with the unpacked origin of the minimal failure record and the
  `ORIGIN` slots, and the lease-return entry point `Interpreter::return_all(holder)` as a stub that
  WS-A6 fills, which settlement calls (N: WS-F3 owns settlement).
- **The allocation path's dispatch**: `Interpreter::alloc_tag` becomes fallible
  (`Result<Tag, AllocFault>`) and dispatches on the current selection — the default domain to
  `Interpreter::home_tag(process)`, an explicit region as today, an allocation lease to the lease
  branch — with interim bodies that keep today's behaviour. WS-A8 owns the path (the lease branch,
  the quota charge, and a failed allocation signalled as `ResourceExhausted`, C.6); WS-A7 fills the
  one hook it calls, `home_tag`, which creates the lazy home region from the admission's tag
  credit (G.3). Either may merge first.

### B. Grants and borrows (§4.15–4.16)

#### B.1 Requests (the open items of ADR-013)

`BorrowRequest` is a value class (`Kernel-Ownership`); its constructors are the specification's
own selectors plus two plan forms for collections (corpus choices marked *):

```smalltalk
BorrowRequest exclusive: aFootprint.                      "§4.15.1; delegation #none"
BorrowRequest readOnly: aFootprint.                       "delegation #none"
BorrowRequest exclusive: aFootprint delegation: #partition. "#none #readOnly #partition (§4.15.2)"
BorrowRequest readOnly: aFootprint delegation: #readOnly.
BorrowRequest exclusiveEach: footprints.                  "* disjoint plan: footprint i to invocation i (§4.16.3)"
BorrowRequest sequential: aFootprint.                     "* sequential lending in input order (§4.16.4)"
```

`AllocationRequest` likewise:

```smalltalk
AllocationRequest into: anOwnedRegionOrDescriptor named: #growth.                 "§4.21.2; depth 0"
AllocationRequest into: aRegion named: #growth redelegationDepth: 3.              "§4.22.2"
AllocationRequest fromLease: anAllocationLease named: #growth.                    "§4.22.3; depth d - 1"
AllocationRequest fromLease: anAllocationLease named: #growth redelegationDepth: 1.
(AllocationRequest into: aRegion named: #growth) withQuota: 100000.               "* words, C.6"
```

A request records descriptors, never controls: `into:` stores the region's `RegionDescriptor`, so
a request over an `OwnedRegion` grants nothing and is deeply shareable when its footprint and
descriptors are (descriptors are read-only identity objects, ADR-011 C.5); a `fromLease:` request
holds the lease, which is owner-bound, so such a request is used by its creator (§7.5,
"Redelegable allocation lease: no ordinary independent passage"). Creating a request reads no
protected contents and grants nothing (§4.15.1, §4.21.2); authority is checked at acceptance.

*Value keys.* The fields are the keys: two requests over the same descriptor with the same mode,
delegation and assignment are equal (a descriptor contributes its identity, §1.4). `CapturePlan`
keeps its three Array fields for the resolver and replaces the identity of its request Arrays in
its key by a fifth, derived field `requestKey`: the requests in plan order as a chain of
`Association` values (`Association key: request value: rest`, `nil` at the end), so plans holding
equal requests are equal and print alike (ADR-013 open question 3; a corpus choice that needs no
new value class). Composed plans stay creator-owned, as ADR-013's notes record.

`CapturePlanBuilder` gains `exclusive:`, `readOnly:`, `exclusiveEach:`, `sequential:`, `borrow:`
(any `BorrowRequest`), `allocate: aSymbol into: aRegion`, `allocate: aSymbol fromLease: aLease`
and `request:` (any `AllocationRequest`), so ADR-013's §2 example holds as written. The façades of
structured operations convert their argument with `asCapturePlan` and validate it for the
operation (`asStructuredPlanFor: #fork | #collection`; B.7 says which assignments each operation
takes); `asIndependentPlan` is unchanged.

#### B.2 The grant table and the lease records

The authority of an accepted lease and its bookkeeping are two records under one `LeaseIdx`:

```rust
// mt-ledger (leases module): the admission and settlement obligation (§27.6.2, §27.6.9)
pub enum LeaseKind { Exclusive, ReadOnly, Allocation }
pub enum GrantClass { Ordinary, TransactionLocal(AttemptId) }   // ADR-006 hook 6; TransactionLocal unused before M5
pub enum LeaseState { Reserved, Active, Returning, Returned }
pub enum Holder { Child(ChildIdx), Invocation(ScopeIdx, u32) }
pub struct LeaseRecord {
    pub state: AtomicU8, pub kind: LeaseKind, pub class: GrantClass,
    pub holder: Holder, pub holder_pid: Pid,
    pub issuer: Issuer,                       // Owner { pid, actor } | Lease(LeaseIdx)
    pub footprint: u32,                       // FootprintId of a borrow; the fresh SubdivisionId of an allocation lease
    pub destination: u32,                     // RegionId of an allocation lease
    pub depth: u8, pub quota: Option<LeaseIdx>, // remaining redelegation depth; the lease carrying the tree's quota (C.6)
    pub parent: Option<LeaseIdx>, pub first_child: Option<LeaseIdx>, pub next_sibling: Option<LeaseIdx>, // the lease tree
    pub holder_next: Option<LeaseIdx>,        // the holder's other leases
    pub temporaries: Option<u32>,             // the first temporary FootprintId (chained in the tables)
    pub saved_version: u64,                   // an exclusive shared-storage grant (B.5)
    pub waiters: WaitList,                    // processes waiting for this lease to return (B.6)
    pub handle: Oop,                          // the borrow_lease or allocation_lease, NULL until materialised (a ledger root)
}

// mt-authority (grants module): what the barrier consults
pub enum Coverage {
    Subtree(SubdivisionId),                   // a registered subregion, or the whole region (its root)
    Range { target: Oop, first: u32, len: u32, layout: u32, sub: SubdivisionId }, // a root of the tables
    Union(Vec<Coverage>),                     // built before acceptance, never inside it
    Fresh(SubdivisionId),                     // an allocation lease's fresh storage (C.2)
    SharedCells { storage: Oop },             // a whole SharedStorage (B.5)
}
pub struct Grant { pub lease: LeaseIdx, pub kind: LeaseKind, pub class: GrantClass, pub holder: Pid,
                   pub delegation: Delegation, pub coverage: Coverage, pub parent: Option<LeaseIdx> }
```

The grant table lives in `AuthorityTables` (`grants` module): the grants by lease, the active
grants per region (the "grant tree" of ADR-002, here a small list per region), and the range
grants per target identity hash, confirmed by the target oop the grant holds — an identity hash is
not unique, so a hash alone would let a lease reach an unrelated object of the same subdivision.
Grant entries hold oops (range targets, shared storages) and are traced as roots of the tables,
like the `RegionControl`s; they live only while the lease does. `AuthorityContext` gains `leases:
Vec<LeaseIdx>`, the leases its process holds, filled when the process materialises and shrunk at
return. The ledger keeps raw ids only (`mt-ledger` depends on `mt-core` alone), as its endpoint
records do.

#### B.3 Establishment: one compound acceptance (§4.15.3, §4.21.3)

Every operation whose plan carries requests — a fork, `forkAll:`, a collection or reduction
admission — accepts in these steps (§4.15.3, §4.21.3, §4.22.4); a later sequential-lending grant
repeats step 4 alone on what admission secured (B.7):

1. **Validate, no effect** (`AuthorityTables::validate_grants`, read lock), in §4.15.3 step 1's
   order — except that a temporary descriptor whose issuing lease has returned answers
   `InvalidFootprint` before anything else (§4.23.6–4.23.7; its death is fixed at the return, not by
   retirement; slice A8.5) — first the issuer's authority over each footprint's region, which the descriptor object
   names (`REGION`), so that no footprint record is needed — the issuer must be the owner, the
   active turn of its actor, the holder of a live lease whose delegation permits the request
   (§4.15.2) or the manager of the shared storage (`OwnershipError`); then that every footprint
   is a valid registration (`InvalidFootprint`); the requests are pairwise compatible
   (overlapping mutable footprints are `InvalidFootprint`, §4.16.3, under §4.13.4's overlap rules:
   a whole object overlaps its ranges, an ancestor subregion its descendants); every request is
   compatible with the live grants (`BorrowConflict`, §4.11.3: an ordinary grant is never waited
   for); allocation destinations are eligible (C.1); captures and arguments pass the structured
   boundary rule (B.4). A refusal establishes nothing.
2. **Reserve** (`ledger.reserve(plan)`, and the grant table's capacity for the new entries),
   after the fault hook `(BeforeCompoundAcceptance, Admission, op)`; then the handles (Admission
   class) after `(BeforeCompoundAcceptance, Application, op)`.
3. **The runtime-internal checkpoint** of the operation (I), before acceptance; a hold leaves
   nothing established and the re-executed primitive repeats steps 1–2.
4. **Accept.** Under the authority tables' write lock the grants are validated once more —
   another holder may have installed one since step 1 — and installed
   (`AuthorityTables::install_grants`, allocation-free on the reserved capacity): this is the
   acceptance point. The reserved ledger records are then accepted, which cannot fail, and the
   handles bound; the child materialises only afterwards. The issuer flushes its own caches. Under
   ownership no other process can hold a verdict the new grants suspend: a process-owned region
   is reached by its owner and by lease holders only, an actor-owned one by the active turn, and
   a new grant is either compatible with every live grant (it suspends none of them) or refused —
   so the issuer, who may be the owner, the turn or a holder delegating part of its lease, is
   the one affected principal of ADR-002's quiescence. **A grant over shared storage** is the
   exception: any holder of a `SharedReference` may be writing a cell, so its acceptance runs
   inside a world stop (`Interpreter::stop_world`), where no `shared*` primitive is in flight
   while B.5's marks are set (§4.15.3 step 5, "coordinates incompatible in-flight accesses").

An accepted child therefore never runs without its grants and no grant exists for a child that
was not accepted (§4.15.3); a retained alias of the issuer reaches the slow path at its next use
(§4.15.6). Only shared-storage grants stop the world; forks and collections without requests, the
exit benchmark among them, touch the grant table not at all.

#### B.4 The barrier with grants

The fast path is unchanged: the per-operation tag caches, two loads and one compare (ADR-002). The
slow path (`AuthorityTables::check`, extended) decides, for the process's context, a tag and an
operation — and, when the tag's subdivision has live range grants, the object and the slot index,
which the barrier now passes on a miss:

1. Unknown or retired tag: `OwnershipError`.
2. **Fresh storage** (C.2): the nearest ancestor-or-self subdivision of kind `Fresh(l)` with `l`
   live admits only `l`'s holder, subject to the range grants of temporary footprints (step 4).
3. **Ownership**: the owner (or the active turn of the owning actor) is admitted unless a live
   grant covering the subdivision suspends it — an exclusive grant to another holder, or any
   read-only grant for a write (§4.15.4–4.15.5); a non-owner is admitted when a lease in its
   context covers the subdivision with the operation's mode, a delegated sub-lease taking
   precedence over its parent for the part it covers.
4. **Range grants** (`range_grants > 0`): the same rules per `(target, index)`, the target
   confirmed by identity; the verdict is never cached, so every access to that subdivision is
   checked per object and index while any range of it is lent (ADR-002's `RangeChecked`).
   `mt_authority::resolve`, which primitives call once per tag before a bulk access, becomes
   range-aware: on such a subdivision it answers for an object and a slot interval, and a bulk
   access is admitted only when the whole interval is covered. A structural operation that the
   grant forbids — `basicResize:` of an object with a lent range, `unregister:` of a registration a
   live lease depends on, any layout change of borrowed storage — fails with `BorrowConflict`
   before effect (§4.13.4, §4.13.5).
5. **Store validation under a lease.** A write admitted by a lease rather than by ownership — into
   borrowed storage or fresh storage — validates the stored value against the domain that owns
   the target (`boundary::validate` with the new `Recipient::Owner(domain)`): immediates, values
   whose identity references pass, shared and protocol objects, and identity objects of that very
   domain pass without the walk descending; a reference into the writer's own private region or
   any other domain fails with `BoundaryViolation` before the store (§4.21.7; F-34.3-092,
   F-34.3-096). Such write verdicts are not cached: every write under a lease takes the slow
   path, and a bulk primitive's `resolve` answers "validate each stored reference against this
   domain", which the primitive honours per reference. Admitting an identity object of the target
   domain without descending is sound only because every reference that ever enters fresh or
   borrowed storage is validated: bytecode stores here, primitive fills by C.3's amendment of the
   trusted-write rule, the runtime's writes of results into a result collection by F.4 and F.5,
   and runtime-internal objects never under a lease (C.2). Writes under
   ownership stay unvalidated: an owner obtains no reference into another domain's private storage
   to store (every passage to it is validated), so the rule closes the one path a lease opens.

Verdicts of steps 2 and 3 are cached as today; a grant's acceptance and a lease's return flush as
B.3 and B.6 say. `boundary` gains (with M4.0's interim verdicts, A.7):

- `Recipient::Owner(Domain)` for stores under a lease (step 5): a test of the stored reference's
  domain, right for stores, because what a lease installs belongs to the destination's graph.
- `validate_result(heap, tables, root, invoker)` for the result of a structured child (E.7, F.4),
  judged by the **invoker's authority as it will be once the child's grants are returned**, not by
  a domain: values, shareable and protocol objects pass; so does an identity object whose storage
  the invoker may then access — its own domain, storage a borrow lease of the invoker covers, and
  storage whose subdivision descends from a `Fresh(l)` whose lease `l` the invoker holds (an
  ancestry walk over subdivision parents). A builder at depth *k* of a recursive construction is a
  lease holder whose descendants' nodes live in the root owner's region, a different domain from
  its own; the ancestry arm admits them (§11.4: "references returned through bounded allocation
  redelegation are admissible"; §4.22.7), which a domain test would refuse.
- `validate_structured(heap, tables, root, child, coverage)` for a structured child's captures,
  arguments and dynamic bindings: the verdicts of `Recipient::Child`, except that a reference whose
  storage lies in a footprint the accepted plan grants to that child — or in a read-only footprint
  granted to every invocation — passes and stops the walk (§6.8.7: "an accepted authority plan may
  authorize captures of storage within its borrowed footprints"; §7.2: "scoped borrow" is a
  boundary protocol).

#### B.5 Shared-storage borrows (§4.14.1, §4.15.2)

*Since:* a storage is lent in parts as well (the amendments on its ranges and on the loans of a part), a
transaction lends parts too, and what the descriptor tells is in the amendment on what a footprint's
descriptor holds. What follows is the loan of the whole.

`SharedStorageControl >> footprint` (corpus choice) answers a `FootprintDescriptor` of kind
`#sharedStorage` covering every cell; only the manager may issue a borrow over it (§4.15.2). A
read-only lease increments `STATE`'s `readonly_count`: every write through any `SharedReference`
fails with `OwnershipError` while it lives (§4.15.5–4.15.6, an ordinary grant; F-34.3-018,
F-34.3-020), reads proceed. An exclusive lease sets `EXCLUSIVE_ACTIVE` and marks every cell's orec
`Granted(lease slot)` inside the acceptance stop, recording the highest version it replaced in the
lease record: the `shared*` primitives admit only a process holding that lease (or a delegated
sub-lease) and refuse everyone else, the manager included, with `OwnershipError` (§4.15.4); the
return restores every orec to `Unlocked(saved_version + 1)`, so versions only grow and M5's TL2
validation sees the change. This is ADR-006 hook 6's `Granted` orec in use; M5's
transaction-local grants reuse the encoding and the `PENDING_EXTERNAL` bit for the waits of
§4.16.6. Cell-range footprints over shared storage are not provided in M4 (open question).

#### B.6 Return: explicit and mandatory, allocation-free, without a stop (§4.16.1–4.16.2)

- **Explicit**: `aBorrowLease return` and `anAllocationLease return` (designated holder only,
  `OwnershipError` for anyone else; a second return by the holder is a no-op, §4.16.1). A return
  first waits — a managed wait on `WaitReason::Lease`, with the mask raised so cancellation cannot
  abandon it (§4.16.1) — until every lease issued beneath it has returned; their holders are
  structured descendants of the returner and settle on their own. Returning an allocation lease
  that the caller is running on fails with `OwnershipError`, and so does returning a default one
  (*amended for the Foundation's 0.10.0*: "Amendment: the explicit return of a lease", at the end).
- **Mandatory**: settlement of a structured child returns every lease it still holds (its
  `holder_next` chain) through `Interpreter::return_all(holder)`, WS-A6's entry point that
  settlement calls (A.7), and an operation's settlement returns the leases of invocations that
  never started (§4.16.2: "an unused lease granted to a child that is cancelled before application
  execution is still returned"). No exit of a holder escapes it, a fatal one included (D.6).
- **The steps**, each under its own lock and never nested (D.1's lock order): the ledger record
  becomes `Returning` (no new delegation), the tables remove the grant — consolidating an
  allocation lease (C.4), invalidating its temporary footprints (C.7), restoring shared-storage
  marks — and the ledger record becomes `Returned`, wakes its waiters and is freed once its holder
  has settled. Nothing allocates (the records, the grant capacity and every link were secured at
  acceptance, §27.6.8; the debug `NoAllocZone` guard proves it in the Rust tests) and nothing stops
  the world: a return only *restores* authority, and a restored verdict was never cached as a
  denial; the returning holder flushes its own caches. The borrower's writes are ordered before
  the issuer's next access by the tables' lock and the issuer's wake at join (ADR-015 H3).
  *Amended by slice WS-RA:* removing an ordinary grant, or ending a default allocation lease (A9.1),
  first records the global clock's position on each subdivision it gives back, so that an attempt
  of the issuer's takes the authority under a view that contains the return (ADR-019's amendment).
  *Amended 2026-12-26:* the return of a grant over a shared storage wakes, for each slot that accesses
  wait for, the one whose turn it is, once. They are found under the lock that removes the grant, those
  of more than 32 slots under a new one, and nothing is allocated for them (ADR-019's amendment on a turn
  for each slot).

#### B.7 Disjoint plans and sequential lending (§4.16.3–4.16.4, §14.2)

Where each request assignment is accepted:

| Assignment | `fork:under:` | `forkAll:under:` | collection, reduction |
|---|---|---|---|
| `exclusive:` / `readOnly:` (single) | the one child | every child (exclusive: `InvalidFootprint` unless one) | every invocation (exclusive: `InvalidFootprint` unless one position) |
| `exclusiveEach:` | `InvalidArgument` | footprint *i* to block *i* | footprint *i* to position *i*; sizes must match (`InvalidArgument`) |
| `sequential:` | `InvalidArgument` | `InvalidArgument` | lent in input order |
| `AllocationRequest` | a lease for the child | a lease per child | a lease per invocation (distinct fresh footprints, §4.21.6) |

A disjoint plan is accepted with its operation in one acceptance: every grant and every logical
child at once, or none (§4.16.3; C-6-012).

Sequential lending is validated whole at the operation's admission, before any callback begins
(§4.16.3, Companion §4.5): the footprint and the issuer's authority are checked, one lease record
is reserved to be reused for every turn, and the owner's caches are flushed. The owner's access
to the footprint stays suspended from admission until the operation ends, which costs nothing
because the owner is parked in the operation's join meanwhile. The reused record's generation
advances at each grant, so a predecessor's `BorrowLease`, whose `LEASE` names the earlier
generation, reads as returned (`isReturned` true, `return` a no-op) and reaches nothing of its
successor's grant. Each grant keeps its own
acceptance point (§4.16.4, Companion §4.4): once the predecessor has settled and returned, the
lease is granted to the next invocation as it is about to start, by whichever worker starts it,
and the invocation arrives at `#leaseGranted`. That worker cannot flush the parked owner's caches
and need not: the owner's verdicts were flushed at admission and nobody else holds any. A grant
that still fails — only the injected row 1, `(BeforeCompoundAcceptance, …, LeaseGrant)`, can,
everything else having been secured at admission — is an operation-level failure that cancels
the unstarted invocations. Cancellation or failure stops further lending; the active lease still
returns.

#### B.8 Delegation

A borrow's `delegation:` bounds what its holder may lend on: `#none` (default), `#readOnly`
(read-only sub-borrows of registered footprints inside its own), `#partition` (disjoint exclusive
sub-borrows or read-only ones, suspending the holder's own access to each part while lent,
§4.15.2). A sub-lease is a child of its parent in the lease tree and returns first. A borrower
gains no structural authority (§4.22.10): the footprints it lends on must already be registered.

#### B.9 Lexical cells are not borrowed in M4

A plan may borrow objects, never a lexical cell: a borrowed-binding entry for a `var` cell is
rejected before acceptance with `InvalidCapture` ("borrowed bindings of lexical cells are not
supported"), which §6.8.5 permits ("A facility need not support every live-cell representation").
A cell lives in a runtime-protected `Context` slot that no registration can describe, ADR-012 makes
mutable cells rare, and snapshot capture plus `SharedStorage` cover the uses. F-34.3-040 tests the
distinction this leaves: borrowing the object a cell refers to authorizes its contents, while the
child's binding is a snapshot (open question, the administrator's).
*Note (2026-10-19, roadmap D28):* the Foundation's revision of that day makes live shared and
borrowed bindings extensions of §6.8.5 and requires snapshot capture only, so this rejection is
the minimum protocol rather than a use of "need not support"; an extension lending cells would
have to define their region and subdivision, the suspension of the activation's own accesses,
their lifetime and their rollback. ManyTalk provides neither extension.

### C. Allocation leases, redelegation and temporary footprints (§4.21–4.23)

**C.1 Acceptance.** An allocation request is validated at its operation's acceptance (B.3): the
destination is an existing, unsealed region of the issuer's process or actor domain — shared,
escrowed and runtime regions are not eligible (§4.21.2) — no live exclusive whole-region grant to
another holder covers it, and no read-only whole-region grant covers it at all, since read-only
forbids membership growth (§4.21.6, F-34.3-100); a `fromLease:`
request must come from its source lease's holder and fit the remaining depth, else
`AllocationDelegationDepthExceeded` before anything is accepted (§4.22.12.4; F-34.3-158,
E-33.6-13); names are unique within the plan (`InvalidArgument`). Each accepted lease gets a fresh
subdivision `Fresh(lease)` of the destination region — the child of the destination's root, or of
the issuing lease's fresh subdivision for a descendant — so its footprint grows only by fresh
allocation (ADR-002) and siblings' footprints are distinct by construction (§4.21.6). Its tag is
one of the session's tag space, secured at reservation (D.2, G.3).

**C.2 Fresh storage.** `anAllocationLease allocateDuring: aBlock` selects the lease through
`AllocationDomain select:during:` (the existing native `AllocateDuring` frame restores it on every
exit, §4.21.4); every allocation in the block — constructors included (F-34.3-094) — carries the
fresh subdivision's tag and belongs to the destination region from allocation onward (§4.21.5,
F-34.3-093). Selecting requires the lease to be live and the caller to be its holder
(`OwnershipError`; F-34.3-160). While the lease lives only its holder reaches the fresh storage
(B.4 step 2): the destination owner, siblings and descendants are excluded through every alias
(F-34.3-098, F-34.3-099, F-34.3-162, F-34.3-163). Allocations outside the block stay child-owned
(F-34.3-095). A selection applies to the objects the program allocates; the objects the runtime
creates for the execution itself — block closures, contexts, `Process` objects, the exceptions it
signals — are allocated in the process's own home region whatever is selected, so nothing that
holds the process's private state is ever destination-owned (a closure stored into fresh storage
is then child-private and refused there, as §6.8.11 wants).

**C.3 Installing references.** A fresh object stored into a borrowed slot of the destination owner
passes B.4's store validation (same domain); a child-private object does not (F-34.3-092,
F-34.3-096). Ordinary failure rolls nothing back (§4.21.8; F-34.3-101, F-34.3-167).

*Fills by primitives* (an amendment of ADR-002's trusted-write rule, from the review). Storage
allocated under a live `Fresh` subdivision is not "storage the primitive has just allocated" in the
sense of that rule: the destination owns it from allocation on. A primitive that fills such an
object — a shallow copy, a fill, a bulk replace, a growing collection or stream, any object a
primitive builds with references it read elsewhere — validates each reference it stores with
`Recipient::Owner(destination's domain)` before the store, as B.4 step 5 validates bytecode stores;
immediates and reference-free values pass without a walk. Otherwise `aChildPrivateObject
shallowCopy` inside `allocateDuring:` would hand the owner a destination-owned object full of
child-private references, which B.4 step 5 then admits unwalked (§4.21.7; F-34.3-096). WS-A8 audits
every primitive that allocates with the current allocation tag and writes with trusted accessors,
as WS-K1 audited the barrier, and each fix carries a regression test.

**C.4 Return and consolidation.** A lease returns descendant-first (its sub-leases' holders settle
before it can) and consolidates by ending: its fresh subdivision already hangs under the issuing
lease's (C.1), so once the lease is returned B.4's walk passes that subdivision and reaches the
issuing lease's — the issuing holder now reaches the surviving objects (§4.22.6; F-34.3-164) — or,
past the outermost lease, no live lease at all: the destination region and its owner (F-34.3-165).
No object is relabelled and nothing is re-parented at return (ADR-002 placed the re-parenting at
return; parenting at creation makes the transition one state change), so identity, region
membership and ownership are unchanged. Results that reference fresh objects reach the parent
only after this transition and the outcome's establishment (§4.22.7; E.7, F.4).

**C.5 Depth.** `anAllocationLease remainingRedelegationDepth` answers the accepted remaining depth
to its holder only (§4.22.12.3); creating siblings does not decrease it. The depth bounds lease
edges only — not allocations, siblings or memory (§4.22.12.1; F-34.3-140).

**C.6 Quotas** (corpus choice, the one quota protocol M4 provides): `withQuota: words` on an
owner-issued request bounds the words of fresh storage the whole lease tree may allocate. The
counter lives in the root lease (descendants charge it, §4.22.2: "must not multiply an ancestor's
quota"; F-34.3-171); the selection carries a reference to it, so an unquoted allocation pays one
branch; the count is of allocations, not of live memory.

*Exhaustion under a lease is an exception, never a fatal error.* An allocation under a lease that
exceeds the quota, or that the heap refuses, signals `ResourceExhausted` in the allocating process
at every allocation site — a primitive through its failure path, an allocation inside a bytecode
through the `AfterFault` frame of runtime-raised exceptions — so the process unwinds, runs its
cleanups and settles its scopes as for any failure (§27.6.1: application execution resources).
A quota failure leaves the heap free, so its exception is allocated in the home region (C.2); for
heap exhaustion a lease holder keeps one `ResourceExhausted` reserved, allocated when the process
materialises with its leases and replenished after use, so signalling needs no allocation (§27.6.5).
Before M4 such a failure was `VmError::Allocation`, a fatal `Step::Error`; with quotas it becomes
routine, and D.6 covers what remains fatal.

**C.7 Temporary footprints** (§4.23). `anAllocationLease temporaryDisjointRangesOf: anObject
specifications: specs` (`{ first. count }` pairs, 1-based) and `temporarySlotsOf: anObject
indices: anArray` (corpus choices for §4.23.4's two operations) establish, all or none
(F-34.3-134), range footprints over an object in the lease's current fresh footprint — consolidated
storage included, live descendants' fresh storage excluded (§4.23.3). The descriptors are
`FootprintDescriptor`s with `isTemporary` true and the lease in `LEASE`, chained from the lease
record; they are borrowable through `exclusiveEach:`, `exclusive:` and `readOnly:` (range grants on
the target object's subdivision, B.4 step 4; F-34.3-136, R-4.23.9-01) and grant no allocation
authority.
They become invalid when their lease returns and never migrate to an ancestor (§4.23.6;
F-34.3-137); `aDescriptor release` invalidates an unused one and fails with `BorrowConflict` while
it is lent. An invalidated temporary footprint's record is freed in the same step, its id
answering invalid from then on (G.3).
*Note (0.10.0; §4.11.4).* The holder reads the specifications under its own authority: what it may not
read, the Array or a pair in it, is an `OwnershipError`, and `InvalidFootprint` says that a
specification it can read is malformed. An unreadable pair answered `InvalidFootprint` until 0.9.2.
The specifications, the indices and each pair are an `Array` or an array literal, asked by class, and a
pair has exactly two elements. Until 0.9.2 any object with slots was read as one: `{ 2 to: 4 }` gave the
range from 2 with 4 elements. A mutable Array is taken: it is read at once and not kept.
*Note (M6; ADR-020 H.5, I.6; D35, question 8; slice WS-A10.2).* Inside a transaction temporary
footprints are established only over an allocation lease of the current transaction — a member's
transaction-local lease, explicit or default —, as attempt-local runtime bookkeeping: the attempt
records them (`Attempt::temporaries`) and the member's witness their verdict, and besides their
lease's return (at the member's establishment, by the owner) the discard of the attempt or
`atomicNested:` layer that established them invalidates them — a re-execution, an abandonment, a
discarded layer, a failed member's discard (F-34.3-135). Over an ordinary lease, held from outside
the transaction, `leaseTemporaryFootprints` signals `TransactionEffectError` before effect.

**C.8 Structural restrictions** (§4.22.10, §4.17, §4.13.4–4.13.5): `TransferUnit define:`,
registration, `unregister:` of a registration a live lease depends on, `basicResize:` of an object
with a lent range and any other layout change of borrowed storage fail with `BorrowConflict` before
effect while a grant or an allocation lease covers the storage (B.4 step 4); lease holders have no
structural authority; allocation into a sealed region is refused at selection (F-34.3-172) and, as
amended by slice WS-RG, at each allocation of a region sealed while it is selected.

### D. The full ledger and compound acceptance (§27.6)

**D.1 Records.** Child records (M2), endpoint records (M2), the actor table (M3, freed by WS-A5),
lease records (B.2) and scope records (E.2), each in its slab with generations. A scope record
carries its operation's aggregate inline, so `--ledger-aggregates` (4096, ADR-003) bounds the
structured operations alive at once; `--ledger-leases` (16384) the live leases. Lock order:
actor → scope → child shard → lease → endpoint; the authority tables' lock is never taken while a
ledger lock is held, except inside a world stop, where no other worker runs (ADR-017 A.2's rule,
extended).

**D.2 Reservation** secures, before acceptance, everything settlement and return need (§27.6.2):
child records for forks, one scope record per operation, lease records, endpoint records for a
transfer collection, and, for a collection or reduction, its per-position state (E.2) and its
result and input Arrays, allocated with `AllocationClass::Admission`. A collection's invocations
take no child records (F.3); `Plan` counts them as positions, which no capacity bounds but memory
(a denied allocation is `ResourceExhausted` before acceptance, X-27.6.10-01) and the pid space,
48 bits since M4.0 (A.1): an admission that would exhaust it fails with `ResourceExhausted`.
Reservation also secures the **tag space** (G.3): a tag credit for each fork, invocation and
independent child — the tag of the home region it creates should it ever allocate — and a tag for
each allocation lease's fresh subdivision. An admission the tag space cannot cover fails with
`ResourceExhausted` before acceptance, as one the pid space cannot; a child that settles without
having allocated hands its credit back.

**D.3 Settlement order** of a structured child, all after result assembly and inside the ledger's
`NoAllocZone`: return its leases (B.6, descendant-first by structure), hand back its tag credit if
it never allocated (one atomic decrement, G.3), publish its outcome (its record and
`ScopedResult` with `ORIGIN`, or its result slot and state byte), record a failure or cancellation
in the aggregate and raise the scope's cancellation (E.4), decrement the scope's count and, at
zero, wake the owner. Authority returns before the outcome becomes visible (§4.22.7, §10.3). Nested
operations settle innermost first, because each is synchronous in its owner; a fatal end of the
owner keeps that order (D.6).

**D.4 The seven injection points** (ADR-011 G, the operation discriminator of A.3):

| Row | Point in M4 | Required result |
|---|---|---|
| 1 | `(BeforeCompoundAcceptance, Admission \| Application, ScopeRun \| ScopeFork \| CollectionAdmit \| LeaseGrant \| TemporaryFootprint)` | nothing established (C-6-011, C-6-012) |
| 2 | `(AfterChildAcceptance, Application, ScopeFork \| CollectionInvoke)` | a fork: the accepted child settles with a minimal failure (§27.6.7); an invocation: an operation-level failure, unstarted invocations settle cancelled without running (Companion §4.5; C-6-013, C-6-014) |
| 3 | the encoder's existing row | a structured child's failure that cannot be described is a `MinimalFailure` entry (E-33.6-29); the transactional half is M5's |
| 4 | `(DuringTransferCollectionAssembly, Application, CollectionHandoff)` before the handoff allocates its result collection | no unit claimed, every endpoint abandoned, every escrowed unit discarded, operation-level failure `#resultAssemblyExhaustion` (X-27.6.10-04) |
| 5 | `(DuringNestedLeaseReturn, Admission, LeaseReturn)`, a probe at each step of a nested return where a naive return would allocate a traversal stack | the return completes descendant-first and consolidates; a fired probe changes nothing (X-27.6.10-05) |
| 6 | Level 0 (M8) | — |
| 7 | `(DuringAggregateConstruction, Reporting, AggregateBuild)` before the delivered failure is allocated | the operation's preallocated minimal failure is delivered, `isTruncated` true, failure over cancellation (X-27.6.10-07) |

Row 5's probe is the one call site that is not an allocation: it marks where bookkeeping would be
allocated, so a governor fires there (an injection test never passes vacuously) and the return
must be indifferent to it; the Rust companion test proves under the debug allocator guard that the
nested return allocates nothing (§27.6.8). ADR-011 G's rule — no `Settlement`-class allocation to
inject — stands.

**D.5 The aggregate and the minimal safe failure record** (§27.6.4–27.6.6, ADR-003 `K = 16`):

```rust
pub const AGGREGATE_ENTRIES: usize = 16;             // K
pub struct FailureEntry { pub minimal: MinimalFailure /* position = aggregation order */, pub description: Oop }
pub struct Aggregate {
    pub failure_present: bool, pub cancellation: CancelInfo,   // owner's accepted, a child cancelled, body cancelled
    pub entries: [FailureEntry; AGGREGATE_ENTRIES], pub len: u8, // kept sorted by position
    pub omitted: u32 /* saturating */, pub truncated: bool,
    pub operation: [FailureEntry; 2], pub operation_len: u8, pub reporting: u32,
}
```

The retention rule is the earliest entries in aggregation order (§27.6.6): failures arrive in
completion order, are inserted by position, and a full aggregate evicts its largest position into
`omitted` — so the retained entries are ordered by position however the failures arrive, while
which children failed may vary with the schedule (E-33.6-25's point, M6). Operation-level and
reporting failures are kept apart from child failures (Companion §4.5, §4.7). An entry's
description is the trusted encoder's `FailureDescription`, or nothing: its `MinimalFailure` alone
is the minimal safe record. At delivery the owner allocates the
`StructuredFailure` (Reporting class, row 7); the operation also allocated, at admission, a minimal
`StructuredFailure` without arrays, which row 7's fallback fills in and signals. Once the fallback
is in effect for an outcome, every delivery of that outcome — repeated joins included — signals
that one preallocated failure, its signal context rewritten each time: the declared exception to
E.5's "a fresh `ScopeFailure` per delivery", which would need the allocation that failed.

**D.6 No abrupt exit with structured obligations** (Companion §1.1, §13.1, §4.16.2). A process that
owns an open scope or a running collection or reduction never settles abruptly. When it ends with
`Step::Error` — a fatal interpreter error, a broken layout, an allocation the runtime needed for
itself (C.6 turned exhaustion under a lease into an exception) — the executor does not settle it at
once: it sets the cancellation word of each structured operation the process owns, innermost
first (the scope records whose owner is the process), wakes their members, and parks the
settlement on `WaitReason::Scope` until every member has settled; the members unwind as usual, run
their cleanups and return their leases descendant-first. Then it frees each of those scope
records, as E.2's exit would — a fatal owner never reaches that exit, so otherwise
`--ledger-aggregates` would lose one record per abandoned operation — dropping the recorded
outcome, which no continuation of the owner will observe. Then the process's own leases return
(B.6) and it settles `Failed` with the minimal `VmFault`. Its own continuation does not run again —
it is not trusted after a fatal error — but no runtime obligation is skipped: children never keep
sub-leases while their parent's leases return, G.3 never retires a region a grant still names, and
an actor's next turn cannot start while the failed turn's descendants run (the turn stays active
until this settlement ends). WS-F3 builds it in `settle_from`, which it owns (N).

### E. Task scopes (§10)

**E.1 Protocol** (`Kernel-Structured`; corpus choices):

```smalltalk
TaskScope run: [ :scope |
    | first second |
    first := scope fork: [ self computeFirst ].
    second := scope fork: [ :authority | self grow: authority ] under: (AllocationRequest into: region named: #growth).
    scope join.
    self combine: first value with: second value ]
```

`TaskScope class >> run: aBlock` answers the block's value after scope exit; the instance protocol
is `fork:`, `fork:under:`, `forkAll:`, `forkAll:under:` (an atomic plan over an Array of blocks,
answering an Array of `ScopedResult`s, §4.16.3), `join`, `state` and `isSettled`. A fork block
takes no argument or one, the child's `ChildAuthority` (`allocationNamed:`, `allocations`,
`leases`). `cancel`, `isCancelled` and `recordedOutcome` joined in 0.10.0 (the amendment "a scope's
cancellation by its owner"); until then no `cancel` was exposed.

**E.2 The scope record** (`mt-ledger`, `scopes` module): state (`Open`, `Settling`, `Settled`,
`Exited`), kind (`Forks`, `Collect`, `Do`, `CollectTransfer`, `Fold`, `FixedTree`,
`Associative`), owner (pid and turn actor), the cancellation word (E.4), its members — for forks
the chain of their `ChildRecord`s through `settle_next` with a `position` each, for a collection
the base pid, the count, a per-position state byte (unstarted, ready, running, succeeded, failed,
cancelled) and the per-position lease ids — the unsettled count, the aggregate (D.5), the recorded
outcome and its delivered flag, the owner's `WaitList`, and its oops (the `TaskScope`, the result
and input Arrays, the preallocated minimal failure). `scopeRun` reserves it with the aggregate
(`#scopeRun`); the record is freed at exit, after the recorded outcome was copied into the
`TaskScope` object, which keeps it for repeated joins and owner inspection (§10.7, §10.9).

**E.3 Fork** (`#scopeFork`): owner only (`OwnershipError` before inspection), scope `Open`
(`ScopeStateError` once closed), not in a transaction (`TransactionEffectError`, §10.6); the
plan resolved for the structured recipient (B.4); then B.3's compound acceptance — the child's
record (scope, position, parent), its leases and grants, its `ScopedResult` — and the child's
materialisation (fault row 2). Each fork is admitted on its own (Companion §4.2): a refused fork
is no child, earlier children run on, and a caught failure leaves the scope open (C-6-011).
`#scopeForkBeforeAcceptance` is arrived at before acceptance, `#scopeForkAccepted` by the façade.

**E.4 Cancellation linkage** (§8.6, §8.10, §10.5, §11.6). Every structured child polls its
scope's cancellation word as its own request word, *sticky*: delivery records that this process
accepted it instead of clearing the shared word (`Cancellation`, A.4). A structured child has no
other source of requests — no `Task`, no capability — so the shared word costs the poll nothing;
a fork's `ChildRecord` holds the same word (`ChildInit.requested`), and no handle can cancel one
fork apart from its siblings: a request for a single fork is optional (§8.11.4) and not provided.
The runtime sets the word when a child failure or cancellation is established, when the owner's
cancellation is accepted, at body failure or cancellation (E.6), and on an operation-level
failure; it then ends the members' pending restart offers (since 0.10.0; ADR-041 I.3) and wakes
every parked member (an allocation-free walk over the fork chain or the
running positions; a wake is idempotent), and unstarted invocations settle cancelled without
running (Companion §4.5). Nested scopes propagate level by level: a cancelled child's own scope
exit cancels its children. Membership grants no authority to cancel (§8.6).

**E.5 Join** (`scope join`, owner only): the first join closes the scope (`Settling`) and waits
on `WaitReason::Scope` until every child has settled, with the owner's mask raised so that the
generic safepoint cannot unwind it out of the wait. Whether the join accepts the owner's
cancellation depends on the mask the owner had when the join began: unmasked, a request arriving
meanwhile is *accepted as C* by the join itself — recorded, propagated through E.4 — and the join
keeps waiting (§10.7: "does not abandon the join"); already masked — a join inside an `ensure:`
cleanup — the request stays pending and is neither accepted nor counted as C (§8.4: masking defers
delivery, not the request). Helping applies (`Scheduler::helper_hint` learns `WaitReason::Scope`,
G.1). Settled, the scope records once its child settlement outcome by §10.5 and §8.9 — failure (F,
with or without C) over cancellation (C) over success — and the join delivers it: the scope, a
non-resumable `ScopeFailure`, or outcome-mediated cancellation (§8.8), marking it delivered.
Repeated joins re-observe the record: a fresh `ScopeFailure` per delivery over the identical
`failures` Array, in the same order, with no child re-run (§10.7 asks the corpus to choose;
F-34.3-074; D.5 states the exception). A repeated join stays a cancellation point for a newly
pending request (§10.7), with the same mask rule: an accepted request does not rewrite the record,
and §8.9 arbitrates that observation — a recorded failure is delivered with the cancellation
incorporated, a recorded success or cancellation delivers cancellation. Collections and
reductions run the same join in a `NativeKind::StructuredJoin` frame their primitive pushes: the
frame parks on `WaitReason::Scope`, is stepped again on every wake, and delivers the outcome once
the scope has settled.

**E.6 Scope exit and the scope boundary** (§10.8). `TaskScope run:` activates its block above a
`NativeKind::ScopeExit` frame marked `Marker::ScopeBoundary`. The unwinder stops at that frame as
it stops at an `ensure:` activation — never discarding it with a bounded `RuntimeCleanup` hook,
because the exit waits and may allocate — and hands it the pending transfer; the frame runs the
exit protocol with the mask raised, then lets the transfer continue or replaces it:

- **Return or non-local return** reaching the frame: close, settle, then the table of §10.8 — an
  undelivered failed or cancelled outcome replaces the pending return.
- **Body failure.** Handler search for an `Error` that reaches the boundary — no handler inside
  the body accepted it — does not continue below it, as M5's abort boundary will not
  (`Marker::AbortBoundary`, ADR-006 hook 3): the scope requests cancellation of unfinished
  children, unwinds the body (its cleanups run), waits until every child has settled, and signals
  from below the boundary a `ScopeFailure` whose `cause` is the body's error B and whose
  `failures` are the undelivered child failures (§10.8: "signal scope failure containing B";
  F-34.3-075: a failure already delivered by a join is not added again). Where B escaped a cleanup
  that an accepted cancellation of the body ran, the failure's `cancellation` is set (§8.9: it
  "retains applicable cancellation information"; slice WS-CX, 2026-12-23: until then it was only
  where a child had been cancelled too). Where the owner's own cancellation was accepted, in the body
  or in a join, the failure asks no handler of the owner: it takes the cancelled outcome's place, and
  the owner ends as failed (§8.9; slice NF1, 2026-12-24, ADR-003's amendment). Resumable exceptions
  that are not errors (`Notification`, `Warning`) pass the boundary with their ordinary semantics
  (corpus choice).
- **Accepted cancellation**: close, propagate, settle, then deliver cancellation, or the scope
  failure when a child failed (§10.8, last two rows).

*Amended for the Foundation's 0.10.0 (ADR-041 I.4; §10.5, §19.12.10).* A body that fails or is
cancelled requests the children's cancellation first; then the scope's offer channel closes, then the
scope. Until 0.9.2 the scope was closed before the request. Two things follow. The offer of a waiting
child ends as withdrawn by the request, not as abandoned by the closing. And a body that is cancelled
after its last child has completed records the scope as `Cancelled`: closed first, the scope settled at
once and as `Succeeded`, before the request could reach it. A body that returns closes the channel and
then the scope, and a child that still waits for an answer fails.

*Which body fails, and when its children are asked (0.10.0).* Until 0.9.3 the search requested the
cancellation, for the scope at whose boundary it ended. That need not be the scope whose body the failure
unwinds first. A handler of a body can open a scope and forward its exception from there with `pass` or
`outer`: the search goes on below the handler and ends at the outer scope, and the unwinding meets the
inner one, whose `ScopeFailure` the outer body may take. The outer scope's children were then cancelled
although its body went on, and the inner scope's were not asked before the inner body's cleanups ran. Nor
were those of a scope whose body ends by an exception that is no `Error` and that nobody handles, whose
search passes the boundary; a cleanup that waited for such a child waited for ever.

Now the failure asks in one place, where its unwinding begins (`Interpreter::begin_failure`): nobody has
handled the signal, its offer point is over, and the process goes on with `Termination::Unhandled`. An `Error`
comes there from its search, which has met the scope's boundary (`end_signal`), every other exception from
its default action (`end_unhandled`). The next scope that the failure leaves is asked, and the operations
before it (`Interpreter::cancel_failing_body`), whatever the unwinding meets first: a cleanup, the exit of an
operation in whose handler the body has failed (ADR-041 J.3), the scope's own exit. Each of them may wait for a
child: an operation's exit for an invocation, and that one's cleanup for a child of the scope around. So neither
the unwinder nor the exit frame of a scope asks on the way; a debug assertion at the exit says that somebody
has. What leaves a transaction is another signal outside it (§18.2), and begins there if nobody takes it. An
offer that waits asks nobody. An operation that is left by a return, a `retry` or a restart asks at its exit,
since a cleanup can still choose another way.

The owner's cancellation differs in one point: nobody can stop it, so it ends the body of every scope that the
owner is in. Where it is accepted, at a cancellation point or by a join, the unfinished children of all of
them are asked (`Interpreter::cancel_bodies_above`; §8.6, §10.8: "A body failure or accepted body cancellation
requests cancellation of unfinished children"). Until 0.9.3 each exit frame asked as the unwinding reached it,
after the cleanups of its body had run: one that waited for a child whose work has no end did not end either,
and the owner with it. A cleanup that joins now finds the scope cancelled: the join waits for the children to
settle and delivers the cancellation, which ends that cleanup, and the owner's transfer goes on (§8.4, §8.9). A
cancellation that ends one cleanup only asks for the scopes which that cleanup opened. The children of a
collection or a reduction are asked by its join (E.5), or here where the invoker handles an offer above that
join (ADR-041 J.3).

*A body that fails cancels the scope, not its owner (§10.8; 0.10.0).* What the failure cancelled was recorded
as a child's cancellation only, and by §10.5's table the scope as `Cancelled`. A `join` in a cleanup of the
failing body then delivered it: the owner ended as cancelled, and its failure was lost. So did the exit, where
a restart or the completion of a handler outside had taken the failure's place. The aggregate now records that
the body has failed (`CancelInfo::body_failed`, set for `CancelSource::Body { cancelled: false }`), and
arbitrates it as the owner's `cancel`: `CancelledByOwner`, below a failure of a child, and only while no
cancellation of the owner itself has been accepted (§8.9). It does not matter whether a child was unfinished
when the body failed, as it does not for `cancel` (§10.5). A `ScopeFailure` retains no cancellation on that
account (`CancelInfo::any` leaves it out), but that of a child which was cancelled, as before.

The frame waits for settlement like a join (`WaitReason::Scope`). The scope reaches `Exited`;
afterwards `fork:`, `join` and the other control operations signal `ScopeStateError`, and owner
inspection reads the recorded outcome (§10.9).

**E.7 Scoped result handles** (§10.3; *amended 2026-10-19*: a result is observed once its fork
has settled, waiting for it before — see "Amendment: scoped results observed per fork" at the
end of this record): `aScopedResult value` before the scope has settled signals
`ScopeStateError`; after it, a succeeded child answers its result, a failed or cancelled one
signals `NoResult` (`isFailed`, `isCancelled`, `failureDescription`, `cancellationDescription`) —
an observation error, never a new child failure and never the aggregate again; `outcome` answers
the child's `Outcome` as data; owner only. A child's result is validated at its result assembly
with `validate_result` for the owner (B.4): values, shareable and protocol objects, and
references into storage the owner may access once the child's grants are returned — its own
domain, what its borrow leases cover, fresh storage descending from its allocation leases — pass;
a child-private object fails the child with a typed `BoundaryViolation` (§10.3: "use after scope
exit requires a completed, boundary-valid result"; "borrowed authority must not escape").

**E.8 Authority** (§10.9): the scope, its results and the child authorities are owner-bound
(A.2). A child reaching the scope through storage the owner lent it receives `OwnershipError` from
every control operation before any inspection (F-34.3-076); runtime propagation and settlement are
not application calls.

**E.9 Context** (§6.2, §10.4, §11.3): the scope snapshots the owner's dynamic bindings once, and
every child starts from that snapshot. A binding is inheritable when its value passes the child's
boundary rule (B.4); another binding is not inherited and its default shows — the corpus
documents this as the meaning of §6.2's "inheritable bindings", and independent children take the
same snapshot, closing M2's gap (open question, the administrator's). Handlers and process-local
state are fresh; children inherit the owner's pool and band (§6.2: "scope association"); no override
is offered in M4.

### F. Parallel collections and reductions (§11, §12)

**F.1 Operations** (`Kernel-Structured`, extensions of `Collection` and of `ValueSequence`, so
`(1 to: n) parallelCollect: …` works; corpus choices where the specification names no selector):

| Operation | Plain | With a plan (ADR-013) | Answers |
|---|---|---|---|
| map | `parallelCollect: aBlock` | `parallelCollect: aBlock under: aPlan` | an Array in input-position order (§11.4) |
| iterate | `parallelDo: aBlock` | `parallelDo:under:` | the receiver (§11.6 "corpus-defined successful completion value") |
| transfer map | `parallelCollectTransfer: aBlock` | `parallelCollectTransfer:under:` | an Array of the claimed roots (§11.9) |
| sequential fold | `parallelFold: aBlock initial: v` | `parallelFold:initial:under:` | the final accumulator (§12.2) — *withdrawn 2026-10-19, see "Amendment: no parallel sequential fold"* |
| fixed tree | `parallelReduceFixed: aBlock initial: v` | `parallelReduceFixed:initial:under:` | the root (§12.3) |
| associative | `parallelReduce: aBlock initial: v` | `parallelReduce:initial:under:` | the selected tree's root (§12.4) |

Callback blocks take their arguments and, optionally, one more: the invocation's
`ChildAuthority`. Positions follow the receiver's `do:` order, snapshot at admission into a
runtime-protected input Array — structural stability by snapshot (§11.2); for an unordered
receiver the order need not be reproducible. `parallelSort:` (`SequenceableCollection`) is the
kernel's first user (F.7).

**F.2 Admission** (`#collectionAdmit`; Companion §4.4): one admission point after establishing the
positions, the common snapshots — the capture template is built once, each invocation gets its
own private cells from it (§6.8.6; F-34.3-039) —, each position's arguments validated with
`validate_structured` (inputs are crossing data, §7.1; a process-owned item passes only inside a
footprint the plan grants to that position), the bindings snapshot, the plan's grants (B.3) and
the per-position state, the result Array — allocated in the invoker's selected allocation domain,
so under an allocation lease it is fresh storage of that lease (§11.4) — and the minimal failure.
Then the operation's pid block is drawn (`base`, `count`: one `fetch_add`), and position *i*'s
logical process identity is `base + i` from acceptance on, stable and never reused (Companion
§2.2, §11.7). Empty input invokes nothing and answers `#()`, the receiver or `initial` — after
the operation's own cancellation point, so a deliverable pending request is delivered as accepted
cancellation and a masked one is not (F-34.3-079). Before that point an empty operation judges
what every other operation judges: the plan's requests, the children's default allocation domain,
the captures and a reduction's `initial` ("Amendment: empty input judged as any other, and the
place of a transfer collection's result", which replaces round 3's narrower check).
`parallelCollectTransfer:`, collections, reductions and task scopes signal
`TransactionEffectError` inside a transaction (§10.6, §11.9.6; collections and reductions until
M6's closed children).

**F.3 Invocations are compact; their processes are lazy.** An invocation is not a `ChildRecord`:
its admission obligation — identity, lifecycle, outcome slot, cancellation and settlement linkage
(§27.6.2) — is the position's state byte, its result slot, the operation's aggregate and the
scope's cancellation word, all secured at admission ("an implementation may compress these
records", §27.6.2). Its `Process` materialises when the invocation starts (§11.7, Companion
§4.4): pid `base + i`, the operation's context — template, bindings snapshot, cancellation word,
the owner's pool and band, the position's leases in its `AuthorityContext` and `ChildAuthority` —
and `Process.invocation = (scope, i)`. A materialisation that fails is an operation-level failure
(row 2). This revisits ADR-003's closed question ("Process objects of children are created
eagerly at acceptance") for callbacks only; forks and independent children keep eager processes.

**F.4 Results and outcomes** (§11.4–11.6). A result is validated with `validate_result` for the
invoker at the invocation's result assembly (B.4) — a child-private result fails the invocation;
a reference to the invoker's own storage, to storage its borrow leases cover, or to fresh storage
descending from its allocation leases passes, so a builder at any depth receives its
descendants' nodes (§11.4; R-4.22.11-01's pattern, E-33.6-12) — and written into its slot
at settlement by the runtime: the invoker cannot read the Array before the operation returns.
When the result Array is fresh storage — its tag a live `Fresh(l)` subdivision, because the invoker
allocated it under a selected lease (§11.4: "result-collection allocation participates in that
lease's fresh-storage grant") — each result is also validated with `Recipient::Owner` of `l`'s
destination domain, the check B.4 step 5 applies to every store under a lease: a reference the
invoker may access but the destination's graph may not hold, such as an invoker-owned object lent
to the callback and handed back, fails the invocation with `BoundaryViolation`, as a
child-private result does. The runtime's write of a result into the Array therefore keeps B.4
step 5's premise. *Amended 2027-01-01:* when the result Array is an object of a shared region, because
the invoker has one selected, each result is validated with `Recipient::Repeated` instead, as an
ordinary store into the Array is (§4.21.2, §11.6; `validate_shared_result`). Up to 0.11.0 it was
judged for the invoker alone, and the runtime's write put owned objects into shared storage. The
children of such a collection still allocate in the invoker's domain (the deviation "direct shared
allocation by children"), so a callback selects the region itself for an object that it answers.
The outcome follows §11.6's table through E.5's join: a `CollectionFailure`
(child failures by input position, operation-level failures apart, cancellation information),
cancellation without a partial result (F-34.3-068, F-34.3-069), or the completed result. A
callback's `^` is `CannotReturn`, a child failure (§11.5). A callback cancelled by an observed
outcome cancels the operation (§8.8, §8.10; F-34.3-067).

**F.5 Transfer-result collections** (§11.9). Each position has an endpoint record (reserved at
admission; recipient the invoker's domain, the actor's for a turn) and its callback publishes its
`TransferResult` into escrow at its settlement exactly as a transfer-mode child (ADR-011 C.3, the
existing `Executor::assemble_transfer`). After every callback succeeded, the invoker allocates the
result collection (row 4) — in its selected allocation domain, which the admission has examined
(below) — and performs the handoff in one world stop: every unit leaves escrow for the receiving
domain, every endpoint becomes `Claimed`, the ordered collection is installed — all or none
(§11.9.3);
`#collectionHandoffBeforeAcceptance` precedes the stop, `#collectionHandoffAccepted` follows it,
and a cancellation delivered after acceptance leaves the handoff in place. Any failure,
cancellation or operation-level failure before the handoff abandons every endpoint and sends every
escrowed unit to managed discard before the outcome is delivered (§11.9.4, X-27.6.10-04, C-6-014;
F-34.3-045, F-34.3-077). One endpoint record per position: the endpoint capacity bounds one
transfer collection (16384 by default; open question).

The operation is admitted only where the invoker's selected allocation domain can hold the units
(§11.9.9): a region of the receiving domain, or a structured child's default allocation lease,
where the result collection is then allocated. Under a selected shared region or explicit lease it
is `BoundaryViolation`, in a sealed region `RegionSealed`, in one that was handed over
`OwnershipError`, in one lent as a whole `AccessSuspended`: before admission, for empty input too.
Until 0.10.0 the collection was made in the invoker's home region whatever was selected, and the
refusal under a lease was the rejected alternative; "Amendment: empty input judged as any other,
and the place of a transfer collection's result" says why that was turned round.

**F.6 Reductions** (§12): the same operation with readiness. A fold's invocation *i* + 1 is ready
when *i* settled with an admissible accumulator (§12.6: intermediates pass `validate_structured`
for the next invocation, else the producing node fails); a fixed tree's node is ready when its two
operands are (leaves `initial, input₀ … inputₙ₋₁`, pairs left to right, an unpaired last element
promoted, independent of the worker count); the associative contract selects the fixed tree in M4
— a tree that preserves leaf order, which §12.4 permits and which keeps §12.5's transactional
order trivial for M6 (the runtime may later regroup within the contract). A cancelled or failed
node makes its dependents unrunnable: they settle cancelled, nothing substitutes `initial` or an
operand (§12.7; F-34.3-070), and failures aggregate in fold position or left-to-right postorder.
*Amended 2026-10-19 ("Amendment: no parallel sequential fold"):* the fold and its readiness rule
are withdrawn; failures aggregate in left-to-right postorder.
A mutable accumulator uses `sequential:` lending (§12.6). Node results wait in a
runtime-protected Array, never in fresh storage (C.2); the final value is answered, not stored,
and passes `validate_result` as a collection's result does (F.4).

**F.7 Kernel uses** (ManyTalk-native corpus, roadmap M4 row):

- `SequenceableCollection >> parallelSort: aSortBlock` (corpus choice): the comparator, a block of
  two arguments (`InvalidArgument` otherwise, before anything runs; ADR-011's amendment on the
  arguments of a child's block), converted with `asSafeCallable` (§6.9; ADR-011 H.6); the elements cut into slices, each a read-only copy
  (`Array >> asReadOnlyCopy`, a new primitive that answers a fresh read-only identity Array, tag 1,
  which crosses boundaries with its elements validated one by one); the
  slices sorted by `parallelCollect:`, each callback answering its sorted slice as a read-only copy;
  the sorted slices merged in the invoking process into a new Array. No region is created, so an
  actor that sorts can still be saved (a region made by `OwnedRegion create` never travels, L).
  Elements must be values or shareable objects (the callbacks read them); the class comment says
  so. The same primitive lets a composed `CapturePlan` hold read-only Arrays (ADR-013 open
  question 4).
- `TestRunner isolated` runs each test as the single fork of its own `TaskScope`, so a test's
  structured descendants are settled before its outcome is recorded; one scope per test, not one
  per run, because a scope cancels its unfinished children when one fails (§10.5).
- The graph-building examples (E rows) are the kernel patterns of allocation leases and temporary
  footprints.
- The roadmap's "the in-image compiler compiles packages with `parallelCollect:`" moves to M7:
  the corpus `Compiler` only evaluates doits until M7's in-image compiler exists (the
  administrator's question 5).

### G. Cheaper children: M2's deferred futures (WS-A7)

**G.1 Drivers.** A collection's invocations are started by *drivers*: scheduler entries that are
not processes (a slot whose kind is `Driver(scope)`, invisible to logical reflection and omitted
from `RuntimeDiagnostics processes`; §11.1: "a physical chunk is only a scheduling batch"). At
admission the operation enqueues D drivers — the number of workers of the invoker's pool in
parallel mode, one in reference mode — and the owner, parked on `WaitReason::Scope`, helps by
running a driver of its own scope first (`helper_hint`). A picked driver claims positions only
to materialise them at once: it claims the next ready positions (a chunk the runtime sizes,
§11.8; one in reference mode, so a seed decides every interleaving), materialises every one of
them as a process runnable on its own worker, where thieves may take it, and requeues itself while
ready positions remain. It never keeps claimed, unstarted positions while an invocation of its
runs: a position it cannot materialise now goes back to the ready pool (§27.4). Once the
cancellation word is set, a driver settles the positions it claims cancelled without
materialising them. Drivers are ordinary runnable entries in the bands, so unstarted invocations
always receive service while any is ready (§27.2) and no parked or spinning invocation can keep a
later one from starting (§27.4). A settlement that makes a position ready
(F.6) re-enqueues a driver if none is queued. Before G.1 lands, WS-F3 materialises every ready
position at admission and at readiness behind the same interface (N, round 1).

**G.2 Process objects are runtime-protected** (Companion §2.1: "The `Process` object uses
runtime-protected storage. It is not an ordinary mutable allocation in the callback's default
process-owned region"): every child's `Process` object is allocated with `Tag::RUNTIME`, which
the corpus already assumes ("My storage is runtime-protected, so the accessors are primitives").
A child's process then needs no region of its own.

**G.3 Regions: lazy and retired** (WS-A5's finding: region and subdivision records are never
freed, one per spawned process or actor). A child's default region is created at its first
allocation in its default domain, not at materialisation (`AuthorityContext.home` unbound until
then; one predictable branch on the allocation path, `Interpreter::home_tag`, A.7), from the tag
credit its admission secured (D.2), so creating it cannot fail for want of a tag; a child that
settles without having allocated hands the credit back. A callback that only computes, writes
borrowed storage or allocates under a lease never takes the tables' write lock.

*Retirement.* The unsealed regions of a domain that nobody can ever hold authority over again are
retired: removed from the tables (held by id in maps since M4.0, A.7) with their subdivisions,
their tags never reissued — a tag below the high-water mark without a record belongs to no region,
A4.6's `NO_REGION` semantics, now without a record per tag. Two moments retire:

- a child process once it has settled and been forgotten (`Scheduler::forget_settled`) — after
  D.6's structured settlement when it ended fatally, so no grant names its regions: its default
  region and any unsealed region of its `Domain::Process(pid)`; a hosted process, which its host
  re-arms under the same pid (`Executor::readmit`), keeps its regions;
- a reclaimed actor (`Ledger::release_actor`, WS-A5): every unsealed region of its
  `Domain::Actor(id)` — the home region, regions its turns created, units claimed into it.

Sealed, escrowed, discarded, transferred and shared regions are untouched, so a unit's
descriptor keeps answering as before.

*Amended by the integrator's decision (round 2; WS-A7, slice A7.4):* a forgotten owner's sealed
regions — units it defined and never dissolved, units claimed into its domain and never unsealed;
only their owner could unseal them (§4.17.3) — retire with its other regions, and every managed
discard retires with any batch (nobody can ever hold it again, §4.20.1). Escrowed and shared
regions stay. A retired tag then keeps two bits, its region's kind — a process's, an actor's or a
discard's —, and a third, whether the region was sealed; a retired region id keeps one bit,
sealed. So the boundary engine classifies a retired discard's objects `Discarded`, `isSealed`
answers true for a retired sealed region's tags and its `RegionDescriptor`, and every verdict and
descriptor answer stays the same ("Implementation notes (WS-A7, slice A7.4)").

*Verdicts do not change.* WS-A5 rejected moving a reclaimed actor's regions to
`Domain::Discarded` because the boundary engine would then answer `Discarded` where it answered
`ActorOwned`, making reclamation observable. Retirement therefore keeps one bit per retired tag,
the kind of its former owner (process or actor), and a retired tag classifies exactly as before:
`ProcessOwned` or `ActorOwned` from the boundary engine (an unknown tag already classifies
`ProcessOwned` today), `OwnershipError` from the barrier, `isSealed` false from a descriptor of an
unsealed region. One bit per tag replaces a region and a subdivision record ("a few dozen bytes
per spawned actor or process", WS-A5), so a long-running server or soak keeps only its live
regions. This answers WS-A5's question 2 for the administrator without a collector census: what is
retired is authority that can never return, whatever the reachability of the objects that carry the
tags, which the collector reclaims as before.

*Descriptors and footprints do not change either* (the second review). Retirement is batched, so
nothing a program can ask may depend on when it ran. A `RegionDescriptor` of a retired region
answers `isSealed` false, as before (only unsealed regions retire; as amended above for slice
A7.4, a retired region id keeps one bit, sealed, and its descriptor answers what it answered when
it retired). Footprint records are held by
id (A.7), and like tags their ids are never reissued; retirement frees a retired region's
footprint records with it and keeps one bit per freed id, its validity at that moment, which
nobody can change afterwards (only the owner could `unregister:`), so `FootprintDescriptor
isValid` answers as it did. A temporary footprint's record is freed when its lease returns, in the
step that invalidates it (C.7), and an unregistered one at `unregister:`; their ids answer
invalid. `validate_grants` checks the issuer's authority over the region named by the descriptor
object before the footprint's validity (B.3 step 1): a footprint of a retired region is
`OwnershipError` for every issuer before retirement (its owner is gone and no lease over it
survives, D.6) and after it (no region), and an issuer's own invalid footprint stays
`InvalidFootprint`.

Retirement runs after settlement proper, batched, never inside the `NoAllocZone`;
`ledgerCounts`' `regions` counts live regions, so X-27.6.10-01's test may compare the whole record
again.

*The tag space is the long-run limit* (the second review). Tags are 32-bit in H1 (ADR-001) and
never reissued, and the high-water mark travels with a saved image (ADR-017 H), so an image and
the sessions restored from it issue at most 2³² − 2 subdivision tags: retirement frees records,
not tags. Every allocating child or invocation (its lazy home region), every actor (its home
region), every allocation lease (its fresh subdivision), every `OwnedRegion create`, registered
subregion and `TransferResult build:` takes one for good. At 10⁵ to 10⁶ allocating children per
second the space lasts between about twelve hours and a little over one hour of sustained bulk
work: hours, not years. *Amended on 2026-12-27:* since M8 a full collection brings back the tags
that no live object carries (ADR-022 J row 5). Nothing brings back the ids of the regions, the footprints
and the transfer units. They had 32 bits, and nothing checked them: at 10⁵ regions a second they lasted
twelve hours, and in the release profile the id after the last was 0, that of the shared region, which
then belonged to a process, while the descriptor of an ended registration could be valid again. **These
ids have 64 bits now**, of which a descriptor's slot, a SmallInteger, holds 62 (`NUMBER_LIMIT`): more
than a hundred thousand years at a million a second. So an assertion guards their end (`take_number`),
and an image whose count leaves a session less than half of them is refused as malformed. Neither the
image format nor the layout changes, since the slots and the counts of an image were SmallIntegers
before. The key of a region's range index has 16 bytes where it had 12: with 100,000 ranges the index
takes 41 bytes a range instead of 34 when they are registered in order, and 33 instead of 28 when they
are scattered. The comparisons for a registration stay the same.

What is kept for each id grows with what a session has given out, not with where it began. The bits of
the ids, such as whether a freed footprint was valid, are in pages that exist where one is set
(`PagedBits`). And the regions that an image has given out are in no table when it is opened, as after a
retirement batch; before, each had a record until the first batch.

Exhausting the tag space never ends a process through D.6. Admission secures a tag credit for
every child and invocation and a tag for every lease (D.2), as a spawn's reservation does for the
actor's home region (ADR-017), so an admission the space cannot cover fails with
`ResourceExhausted` before acceptance, and a lazy home region, created from its credit, cannot
fail for want of a tag. Creation in a running process — `OwnedRegion create`, a registration,
`TransferResult build:` — fails with `ResourceExhausted` before any effect; its exception is
allocated in the home region, created from the process's credit if it does not exist yet. The
remedy, reissuing retired tags that a full collection proves absent, is the administrator's question
6, assigned to M7.

**G.4 Not built**, each with its trigger: a per-value cache of boundary verdicts (ADR-011's open
question assigned to M4) — reference-free values already pass in O(1) (ADR-016 §2), a bulk
operation validates its common captures once (F.2), and a cache keyed by object identity would
need rebuilding at every collection and invalidation whenever an embedded identity reference's
region changes domain (Companion §5.5); built only if the exit profile shows the walk above 5 %.
Sharding the authority tables' lock, per-worker ledger reservation caches and parallel copying by
the parked workers follow the same rule: levers taken only if the exit measurement needs them.
Should the per-invocation overhead miss G.5's criterion, WS-A7 first takes two local levers that
change nothing observable:

- *A re-armed native process per driver.* A driver keeps one `mt_process::Process` and re-arms it
  for the next position it claims once the previous invocation has settled, as
  `Executor::readmit` re-arms a hosted process — with a fresh pid and invocation record each time,
  so logical identity is per invocation as before (§11.1). An invocation that parks keeps the
  native process; the driver requeues and materialises its next position afresh (G.1's rule
  against holding claimed, unstarted positions is unchanged). A short body then allocates no stack
  and frame vectors.
- *A `Process` object created only when observed.* `mt_process::Process.object` already admits
  `Oop::NULL` "before one exists"; an invocation's runtime-protected `Process` object (G.2) is
  allocated at the first request that answers it — `Processor activeProcess`, the debugger, the
  process inspector — and never for a body that only computes; listings such as
  `RuntimeDiagnostics processes` read the native record and tolerate its absence already. The
  allocation, and a failure of it, is the requester's (C.6, D.6).

**G.5 The exit measurement** (§34.4 "explicit scheduling overhead"), on the machine of ADR-011's
Evidence, medians of three, under the reference executor and 1, 2, 4, 8 and 15 parallel workers:

```smalltalk
| k l t0 inline t1 results elapsed var total |
k := 100000. l := 50.
t0 := SystemClock monotonicMillis.
total := 0.
1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ].
inline := SystemClock monotonicMillis - t0.
t1 := SystemClock monotonicMillis.
results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ].
elapsed := SystemClock monotonicMillis - t1.
{ inline. elapsed. total = (results inject: 0 into: [ :a :b | a + b ]) }
```

with L = 5, 50 and 500 (bodies of about 1, 10 and 100 µs; K = 200 000, 100 000 and 10 000), the
same with `parallelDo:`, and ADR-011's futures demo re-run to show what G.2–G.3 did for
independent children. **The criterion** (the administrator's to confirm): 10 µs bodies reach at
least 8× on 15 workers from one invoking process, and the per-invocation overhead on one parallel
worker — elapsed minus inline over K — is at most 1 µs. The numbers go into this record's
Evidence.

### H. Structured work inside actor turns (§14)

A turn opens scopes and runs collections like any process: the turn's process is the owner, its
principal (pid and actor) the issuer of grants over actor-owned regions it registered and of
allocation leases into actor regions (§4.21.2, §14.2). Its structured children run with plain
contexts (`actor: None`) plus their leases — lexical nesting grants nothing — and stores under
those leases are validated against `Domain::Actor` (B.4). Scopes and collections are synchronous
in the turn, so the turn's structured descendants have settled and their borrows returned before
the turn settles — a fatal end of the turn's process included, which keeps the turn active until
D.6's structured settlement ends: §15.4's "after cleanup and structured settlement", §15.5's
request settlement and step 6 of §15.7, which ADR-017 E.2 left to M4, hold by construction. A
reclaimed actor's unsealed regions retire with its record (G.3). Closing requests the
active turn's cancellation; a turn waiting in a join accepts it as C, propagates it and settles
its children before the actor terminates. A transfer collection run by a turn delivers to the
actor's domain (§11.9.1). Independent work in a turn is unchanged (§14.3).

### I. Checkpoints and scripts (D17)

**Runtime-internal checkpoints of M4**, each before or after an acceptance, never inside one
(ADR-011 A.1 rule 5): `#scopeForkBeforeAcceptance`, `#scopeForkAccepted` (façade),
`#scopeJoinParked` (the owner, before each park in a join or at exit), `#collectionBeforeAdmission`,
`#collectionAdmitted` (façade), `#callbackStarted` (each invocation's process, first, from the
corpus entry method, as `#actorTurnStarted`), `#leaseGranted` (a sequential-lending grant,
arrived at by the invocation), `#leaseReturnBeforeAcceptance` and `#leaseReturned` (an explicit
return arrives at both and may hold at either; a mandatory return arrives at the first during its
child's result assembly, where a hold parks the settlement with the mask kept as the escrow
checkpoints do, and records the second without holding once the holder's leases returned and
before its outcome becomes visible, since the settled process can no longer park — a script
orders other processes after it, never it after them, and a process the outcome wakes arrives
after it; WS-F3.6), `#collectionHandoffBeforeAcceptance` and `#collectionHandoffAccepted`. Since
0.10.0 `#offerPoint`, `#offerPosting` and `#offerPosted`: a supervised child arrives at its offer
point, is about to post its offer, and has posted it (ADR-041 I.2).

**`#actorClosed`** is arrived at inside `actorClose` right after `Closing` is linearized, the
queue drained and the waiting senders woken, before the primitive answers. A hold there
re-executes the primitive, which finds the actor closing and is a no-op; a closing turn's arrival
is recorded even when its own cancellation is delivered at the hold. Scripts order sends after
the transition with it (C-6-009's release point, ADR-017 WS-D3 notes).

**Per-turn roles are occurrence-qualified bindings**: `ScheduleScript >> checkpoint: aName for:
aRole occurrence: n` binds the *n*-th arrival of that role at that name; the role's other
arrivals there pass unconstrained, as at an undeclared name. Every turn of an actor keeps the
actor's name as its role, so "the third turn of 'A' at `#actorTurnStarted`" needs neither a
relabelling nor a send form chosen by the sender, and the same binding serves collections'
unnamed invocations (`checkpoint: #callbackStarted for: nil occurrence: 2`). `mt_sched::schedule`
counts arrivals per (role, name); validation is unchanged.

### J. Primitives

Implemented beside the machinery they share — the executor's settlement of structured children,
the barrier — in `mt_interp::structured` and `mt_interp::primitives::ownership`, and registered by
`mt_facilities::structured` (ADR-017's pattern for actors). "Signals" means before any effect.
§30.1 has no category for structured creation: creation and grants are classified `authority`,
an operation that parks its invoker `suspension`; both are Level 0 barriers.

| Name | Corpus | Semantics | Signals | Effect |
|---|---|---|---|---|
| `scopeRun` | `TaskScope class >> privateRun: aBlock` | E.2, E.6 | `TransactionEffectError`, `ResourceExhausted` | authority |
| `scopeFork` | `TaskScope >> privateFork: aBlock plan: aPlanOrNil` (and `privateForkAll:plan:`) | E.3, B.3 | `OwnershipError`, `ScopeStateError`, `InvalidCapture`, `BoundaryViolation`, `InvalidFootprint`, `BorrowConflict`, `RegionSealed` (an allocation request into a sealed destination, C.1; WS-F3.6), `AllocationDelegationDepthExceeded`, `InvalidArgument`, `ResourceExhausted`, `TransactionEffectError` | authority |
| `scopeJoin` | `TaskScope >> join` | E.5 | `OwnershipError`, `ScopeStateError` | suspension |
| `scopeCancel` (0.10.0) | `TaskScope >> cancel` | E.4 as amended | `OwnershipError`, `ScopeStateError`, `TransactionEffectError` | authority |
| `scopeKeepSettled` (D246) | `TaskScope >> keepSettled` | The amendment "the owner waits for the next settled child" | `OwnershipError`, `ScopeStateError`, `TransactionEffectError` | authority |
| `scopeNextSettled` (D246) | `TaskScope >> nextSettled` | The same | `OwnershipError`, `ScopeStateError`, `TransactionEffectError` | suspension |
| `scopeState` | `TaskScope >> state`; since 0.10.0 `isCancelled` and `recordedOutcome`, told apart by the selector | E.2 | `OwnershipError` | process state |
| `scopedResultValue`, `scopedResultOutcome` | `ScopedResult >> value`, `outcome` | E.7 | `OwnershipError`, `ScopeStateError`, `NoResult` | process state |
| `collectionRun` | `Collection >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil` (and `ValueSequence`) | F.2–F.5 | as `scopeFork`, plus `TransferStateError` | suspension |
| `reductionRun` | `privateReduce: aBlock initial: v structure: aSymbol plan: aPlanOrNil` | F.6 | as `collectionRun` | suspension |
| `childAuthorityAt` | `ChildAuthority >> allocationNamed:`, `allocations`, `leases` | E.1 | `OwnershipError`, `KeyNotFound` | process state |
| `callbackLeaseGranted` | `SafeCallable >> privateLeaseGranted` (sent by the callback entry methods after `#callbackStarted`) | B.7, I: an invocation of an operation that lends sequentially arrives at `#leaseGranted`; every other process passes on (WS-F3.6) | never | suspension |
| `leaseReturn` | `BorrowLease >> return`, `AllocationLease >> return` | B.6 | `OwnershipError` | authority |
| `leaseState` | `isReturned`, `footprint`, `destination`, `remainingRedelegationDepth` | B.2, C.5 | `OwnershipError` | process state |
| `leaseTemporaryFootprints` | `AllocationLease >> temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:` | C.7 | `OwnershipError`, `InvalidFootprint`, `ResourceExhausted` | authority |
| `footprintRelease` | `FootprintDescriptor >> release` | C.7 | `BorrowConflict`, `InvalidFootprint` | authority |
| `regionWholeFootprint` | `RegionControl >> wholeRegionFootprint` | B.3 (§4.13.4 whole-region grants) | `OwnershipError` | authority |
| `sharedStorageFootprint` | `SharedStorageControl >> footprint` | B.5 | `OwnershipError` | authority |
| `allocationDomainSelect` | (existing) now also an `AllocationLease` | C.2 | `OwnershipError`, `RegionSealed` | authority |
| `leasesSnapshot`, `scopesSnapshot` | `RuntimeDiagnostics class >> leases`, `scopes` | K | never | diagnostics |
| `regionGrants` | `OwnedRegion >> grants` | K (ordinary inspection) | `OwnershipError` | process state |
| `arrayAsReadOnlyCopy` | `Array >> asReadOnlyCopy` | F.7: a fresh read-only identity Array (tag 1) with the receiver's elements | `OwnershipError`, `ResourceExhausted` | managed write |

`ledgerCounts` appends `{ leases. leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints
}` after its ten elements, so existing indices keep their meaning. `processesSnapshot` reports
`#scope` and `#lease` wait kinds; `waitChainsSnapshot` follows a `#scope` wait as a known edge to
the scope's first unsettled member and a `#lease` wait to the holder of the first unreturned
sub-lease.

### K. Diagnostics and the region and lease inspector (WS-E5)

**Two kinds, labelled apart** (ADR-008's namespaces; §31; §4.16.7 requires an ordinary inspection
protocol to say how it treats transaction-local grants):

- **Ordinary authority state** (`lifecycle.regions`): the session task's own regions — each
  `OwnedRegion` it created, its registrations (kind, bounds, validity) and the ordinary grants
  currently lent from it (mode, footprint kind, holder pid, state, as `OwnedRegion grants` answers
  them) — and the leases it holds. Only the owner inspects, through the ordinary protocol, and
  only ordinary grants appear: §4.16.7's second treatment ("report the underlying ordinary
  authority state without claiming immediate access availability"). From M5 transaction-local
  grants are omitted here.
- **Diagnostics** (`diag.grants`): `RuntimeDiagnostics leases` and `scopes` and the ledger
  counts: live leases by kind and grant class, range-granted subdivisions, temporary footprints,
  lease-tree depths, scopes by kind and state with their unsettled counts — counts and pids, never
  contents or other processes' storage, bounded like `diag.actors` (a `limit`, the live first).

The page gains a **Regions** item in the main menu with `<mt-regions>` (`web/mt-regions.js`),
showing the two parts under their badges (*lifecycle*, *diagnostics*); `tools/browser_check.py
--regions` creates a region and registers a range from the workspace and finds them under
*lifecycle*, then holds a lease in one tab and finds it under *diagnostics* from another (a
throw-away server, as `--actor-cycle` uses). ADR-008's original "sessions live in `SharedStorage`
from stage 4" is superseded by M3's listener actor, which owns the connection table; M4 does not
move the sessions.

### L. Persistence

Saves stay quiescent (assumption A7, roadmap D17): after the build's drain no scope, lease,
invocation or temporary footprint can be live, and `persist_actors` refuses one defensively ("a
structured operation is still live"). An image holds no lease, grant or scope. A region with child
subdivisions — registered ones (M3's rule) or the fresh subdivisions returned leases leave (C.4) —
still does not travel, so an actor whose turns grew a graph under an allocation lease refuses the
save; persisting subdivision trees waits for a use (open question). Region retirement (G.3)
changes nothing here: a save records the region and tag high-water marks as before, the kind bits
are not saved, and a restored session treats every tag it does not restore as a retired tag of
no region, as ADR-017 H already does. Images of layout version 5 are rebuilt by `manytalk build`
with slice M4.0.

### M. Tests and the stage-4 gate

#### M.1 The 75 rows

The tests of the conformance packages are WS-D4's, the examples and patterns WS-C5's; the
stream named is the one whose code makes the row pass. Interleaving rows name their orders (one
test method each).

**Conformance-Borrowing** (7):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-018 | borrowing | sunit | A6 | a read-only `SharedReference` stops its holder only; a read-only borrow of `SharedStorageControl footprint` stops every writer (`OwnershipError`) until the child settles |
| F-34.3-019 | borrowing | interleaving `ownerAliasDuringExclusiveBorrow` | A6 | the owner's retained alias into the lent subregion faults while the child holds; works after join |
| F-34.3-020 | borrowing | interleaving `writersDuringReadOnlyBorrow` | A6 | while a read-only lease lives no alias writes — the owner's, a shared reference's, the borrower's; reads work |
| F-34.3-021 | borrowing | sunit | A6 | overlap, a live conflicting grant, an invalid descriptor, a non-owner issuer, an inadmissible capture: no child, no lease, `ledgerCounts` and the log unchanged |
| F-34.3-022 | borrowing | interleaving `cancelWhileBorrowing`, `cleanupFailsDuringReturn` | A6 | a cancelled child's lease returns (`#leaseReturned`) before the owner's join answers; a cleanup failure is reported once and does not keep the lease |
| F-34.3-023 | disjoint-plans | sunit | A6 | `exclusiveEach:` over overlapping ranges: `InvalidFootprint` before any callback (log empty, no lease) |
| F-34.3-024 | disjoint-plans | sunit | A6 | `sequential:` grants never overlap: each `#leaseGranted` follows the predecessor's return |

**Conformance-Closures** (2): F-34.3-039 (capture-boundary, sunit, F3: one snapshot at
admission, a private cell per callback, the source unchanged) and F-34.3-040 (capture-boundary,
sunit, A6: borrowing a cell's referent authorizes its contents, the child's binding is a snapshot,
a borrowed-binding request is `InvalidCapture`, B.9).

**Conformance-Structured** (17, stream F3):

| Row | Facility | Form | Assertion |
|---|---|---|---|
| F-34.3-005 | parallel-collections | sunit | callbacks' `Processor activeProcess` and pids distinct from each other and the invoker, stable across a park, also under the reference executor |
| F-34.3-012 | task-scopes | interleaving `cancelOwnerWhileChildrenRun`, `cancelOwnerWhileJoining` | the owner's task cancelled: children cancelled, their `ensure:` blocks run, leases returned, all before the owner's outcome |
| F-34.3-044 | transfer-collections | sunit | roots in input order, every unit the invoker's and writable, producers' aliases fault, endpoints `#claimed` |
| F-34.3-045 | transfer-collections | sunit | one callback fails: `CollectionFailure` naming its position, every successful unit discarded |
| F-34.3-046 | transfer-collections | interleaving `cancelBeforeHandoff`, `cancelAfterHandoff` | held before the handoff: units discarded, cancellation; after it: the units stay the invoker's, cancellation follows |
| F-34.3-067 | parallel-collections | sunit | a callback observing a cancelled future cancels the operation; the invoker had no request (*since the Foundation revision of 2026-10-19 the observation signals `ProducerCancelled`, so the callback fails the operation and the invoker is not cancelled — ADR-011, "Amendment (2026-10-19): observing a cancelled producer"*) |
| F-34.3-068 | parallel-collections | sunit | cancellation-only `parallelCollect:` answers nothing and signals no failure |
| F-34.3-069 | parallel-collections | sunit | cancellation-only `parallelDo:` never answers the receiver |
| F-34.3-070 | reductions | sunit | a cancelled fold or tree node: cancellation, and no node received `initial` or a substitute operand |
| F-34.3-071 | task-scopes | interleaving `failureThenOwnerCancelled` | a failure established, then the owner cancelled in join: `ScopeFailure` incorporating the cancellation |
| F-34.3-072 | task-scopes | interleaving `cleanupFailsAfterCancellation` | a cleanup failing during cancellation settlement: failure delivered |
| F-34.3-073 | task-scopes | sunit | a caught join failure is not signalled again at exit |
| F-34.3-074 | task-scopes | sunit | repeated joins: fresh `ScopeFailure`s over the identical `failures`, same order, children ran once |
| F-34.3-075 | task-scopes | sunit | a new body failure after a caught join failure: `ScopeFailure` with that cause and no child entries |
| F-34.3-076 | task-scopes | sunit | the scope never crosses (`BoundaryViolation`); a child reaching it through lent storage gets `OwnershipError` from `fork:`, `join`, `state` |
| F-34.3-077 | transfer-collections | sunit | a callback cancelled, others successful: cancellation, every unit discarded |
| F-34.3-079 | parallel-collections | sunit | empty operations succeed with a request masked (inside an `ensure:` cleanup) and deliver cancellation when it is deliverable |

**Conformance-Allocation** (29, stream A8): F-34.3-092 to F-34.3-097, F-34.3-100, F-34.3-101,
F-34.3-134, F-34.3-137, F-34.3-140, F-34.3-141, F-34.3-158 to F-34.3-162, F-34.3-164, F-34.3-166,
F-34.3-167, F-34.3-171, F-34.3-172 are `sunit` (the assertions are C's, row by row); seven are
interleavings, because each needs a holder to stay alive while another process looks:

| Row | Facility | Orders | Assertion |
|---|---|---|---|
| F-34.3-098 | allocation-leases | `ownerReadsInstalledFreshNode` | the slot borrow returned, the lease not yet: the owner reads the installed reference and faults on its contents |
| F-34.3-099 | allocation-leases | `siblingReadsInstalledFreshNode` | a sibling with a read-only borrow of the slot faults on the other child's fresh node |
| F-34.3-104 | allocation-leases | `cancelledChildHoldsLeaseInCleanup` | a cancelled child held in its `ensure:` keeps its lease (`RuntimeDiagnostics leases`) and the owner faults until the cleanup ends |
| F-34.3-136 | temporary-footprints | `builderAliasDuringRangeBorrow` | the builder's alias into a lent range faults, outside the ranges it works |
| F-34.3-163 | redelegation | `siblingReadsDescendantFreshNode` | descendants' fresh footprints exclude each other |
| F-34.3-165 | redelegation | `ownerExcludedUntilOutermostReturn` | the owner faults on consolidated nodes until the root lease returns |
| F-34.3-170 | redelegation | `cancelTreeWhileDescendantsHold` | cancelling the root child returns the tree descendant-first (`#leaseReturned` order), owner access last |

**Conformance-Exhaustion** (7, `fault-injection`, skipped without the cargo feature): C-6-011,
C-6-012, C-6-013, C-6-014, X-27.6.10-04 and X-27.6.10-07 (stream F3), X-27.6.10-05 (stream A8,
with the Rust companion `mt-conformance::lease_rows::nested_return_allocates_nothing` linked by
hand; D.4).

**Examples-ProgrammingModel** (13, stream C5, each example with its narrative in
`docs/understand/programming-model/`): E-33.6-01, -02, -03, -08, -12, -13, -14, -23, -27, -28 and the
patterns R-4.22.12.5-01 and R-4.23.9-01 are `sunit`; E-33.6-29 needs injected reporting
exhaustion and is `fault-injection`, skipped without the feature like `Conformance-Exhaustion`.

**Re-staged rows** (the review, through the matrix's hand-maintained `stage` and `notes` fields
and `tools/spec_matrix.py`, never by editing generated files). F-34.3-142 moves to stage 8: every
scenario of §27.6.10 includes row 3 (transactional, stage 5) and row 6 (stage 8), so the row
cannot pass before M8; its stage-4 rows 4, 5 and 7 are X-27.6.10-04, -05 and -07 above, rows 1
and 2 passed at stage 2. R-4.22.11-01 moves to stage 6: the pattern includes transactional
rollback, which needs closed parallel transactions (§4.22.9); its ordinary parts are E-33.6-12,
-13 and -14 above. `TreeBuilder` is written in M4 all the same: R-4.22.12.5-01's pattern uses it.

**Counts.** By form: 53 `sunit` (12 of them examples and patterns), 14 `interleaving`, 8
`fault-injection`, no row in `rust-harness` form (one Rust companion). By primary stream: WS-A6
8, WS-A8 30, WS-F3 24, WS-C5 13. By package: Allocation 29, Structured 17, Examples 13,
Exhaustion 7, Borrowing 7, Closures 2.

#### M.2 Rows of earlier stages that gain legs

F-34.3-146 gains its borrowed leg (a safe callable built in a structured child cannot capture
borrowed storage), as the stage-2 plan announced; F-34.3-033 gains an in-image retained-alias leg
— a structured child keeps an alias into its owner's region after `lease return`, the owner
defines and publishes the region as a unit, the recipient abandons it, and the alias faults with
no descriptor or `Process` reference reviving it. C-6-001's alias leg stays as built: a structured
child cannot outlive its owner and no other legal path leaves a live process an alias into a
terminated process's region. That claim holds only with D.6 in place — before it, an owner ending
in `Step::Error` settled at once while its structured children still ran — so WS-F3's D.6 lands
before any stream's structured children can reach the soak. Every row of stages 1–3 is re-run in
both executors.

#### M.3 Runtime suites

`Kernel-Tests` gains `BorrowTest`, `AllocationLeaseTest`, `TaskScopeTest`,
`ParallelCollectionTest`, `ReductionTest` and `StructuredTurnTest` (H), and `HandOverTest` gains
the H3 legs of ADR-015 §6: a borrow and its return checked word by word on both sides, a fresh
graph read after consolidation. Rust: `mt-ledger` (lease trees, the aggregate's retention under
any arrival order, allocation-free return and settlement under the guard, the minimal failure
record with a 48-bit origin), `mt-authority` (verdicts of B.4 for every coverage, consolidation,
store validation, range targets confirmed by identity, the tag budget and its credits, verdicts
and descriptor answers identical before and after retirement), `mt-interp` executor tests
(settlement order of D.3, scope exit paths, D.6 with its scope records freed, a fresh result
Array refusing what its destination may not hold), `mt-sched` (drivers: fairness, no
obstruction, reference-mode determinism).

#### M.4 The stage-4 plan

`conformance/stage4-plan.toml` (one `[[row]]` per row, the fields of the stage-3 plan) and
`tools/stage_plan.py --stage 4` with `STAGES[4]`: facilities `borrowing`, `disjoint-plans`,
`capture-boundary`, `allocation-leases`, `temporary-footprints`, `redelegation`, `task-scopes`,
`parallel-collections`, `transfer-collections`, `reductions`, `structured-admission`,
`exhaustion`; packages `Conformance-Borrowing`, `Conformance-Allocation`,
`Conformance-Structured`, `Conformance-Closures`, `Conformance-Exhaustion`,
`Examples-ProgrammingModel`, `mt-conformance`; streams `WS-A6`, `WS-A7`, `WS-A8`, `WS-C5`,
`WS-D4`, `WS-E5`, `WS-F3`; checkpoints the runtime-internal names of I. `docs/maintain/conformance.md`
gains "Stage 4 plan" with the harness patterns (lenders and holders, test checkpoints inside
callbacks, occurrence-qualified roles) and the gate.

#### M.5 The gate

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --coverage -o build/results.json
./target/fi/release/manytalk test --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o build/results-fi.json
# 2. The Rust rows and companions
MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows
# 3. The soak (parallel executor); no --ledger-actors: WS-A5 frees actor records
./target/release/manytalk test --parallel --seeds 1..1000 --filter Conformance- \
    --filter Examples-ProgrammingModel --filter SchedulerTest --filter ConcurrencyFacilitiesTest \
    --filter HandOverTest --filter SharedCellLitmusTest --filter TaskSchedulingTest \
    --filter RuntimeTablesTest --filter ReferenceFreeValueTest --filter ExportProjectionTest \
    --filter ActorTest --filter PrimitiveBarrierTest --filter TranscriptServiceTest \
    --filter SystemChangeNotifierTest --filter BorrowTest --filter AllocationLeaseTest \
    --filter TaskScopeTest --filter ParallelCollectionTest --filter ReductionTest \
    --filter StructuredTurnTest --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 --filter Conformance-Exhaustion \
    --filter ExportProjectionTest --filter ActorTest --filter Example29 \
    --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance \
    --test ledger_rows --test lease_rows
# 4. Both executors, every row of stages 1 to 4 (173), every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 4 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage_plan.py --stage 4 --check   # and --stage 3, --stage 2
python3 tools/conformance_sync.py --check
```

The interleaving rows also run over reference seeds 1..300 (`--filter Conformance-Borrowing
--filter Conformance-Allocation --filter Conformance-Structured`): a fully constrained script is
seed-independent. The new tests run under `MANYTALK_GC_STRESS` in both executors before their
stream's merge, as M3's did. **M4's exit** is this gate, `manytalk test --parallel --timeout 120`
with the same counts as `manytalk test`, the browser checks including `--regions`, and G.5's
criterion.

### N. Streams, rounds and slices

**Slice M4.0, vocabulary** (integrator, after WS-A5): A.1–A.7 in `mt-core` (the 48-bit `Pid` and
the `ORIGIN` slots included), `mt-process`, `mt-ledger` (types and capacities only; the
minimal failure record's unpacked origin), `mt-authority` (`LeaseIdx`; the region, subdivision
and footprint maps with retired tags, the kind and validity bits and the tag budget's counters;
`Recipient::Owner`, `validate_result` and `validate_structured` with their interim verdicts),
`mt-interp` (`Interpreter::return_all` as a stub, the fallible `alloc_tag` dispatch with its
`home_tag` hook keeping today's eager region, the callers of the widened pid), `mt-facilities`
(materialisation reading `ORIGIN`), the primitive rows (failing), `corpus/Kernel-Structured`
and the new `Kernel-Ownership` classes as skeletons with class comments, `corpus/PRIMITIVES.md`,
`STAGES[4]` with an empty `stage4-plan.toml`, the amendments below, the flags. *Verifies*:
`scripts/check.sh` green, both suites with unchanged counts, the authority tables' tests unchanged
over the map storage, the image rebuilt at the new layout version, `manytalk inspect` unchanged
otherwise.

**Round 1** — five streams, four of them branching from M4.0 and WS-A8 from A6.2 (it needs the
store validation and the grant verdicts it extends):

- **WS-A6, grants and borrows**: `mt-authority` (`grants.rs` new; `check`, which A6 alone
  changes, `validate_grants` with the issuer's authority checked before footprint validity,
  `context.rs`, the grant coverage of M4.0's `boundary.rs` signatures, `barrier.rs` range path,
  range-aware `resolve` and store validation, `shared.rs`),
  `mt-ledger` (`leases.rs`, borrow records), `mt-interp` (`primitives/ownership.rs`: borrow,
  footprint and lease primitives; the acceptance and return APIs), corpus `Kernel-Ownership`
  (`BorrowRequest`, `BorrowLease`, `RegionControl wholeRegionFootprint`), `Kernel-Shared`
  (`footprint`), `Kernel-Closures` (`CapturePlan requestKey`, builder messages), `BorrowTest`.
  Slices: **A6.1** the grant table, subtree grants, the slow path, acceptance (B.3) and
  allocation-free return, over a Rust-level API (`establish(plan, holder) -> GrantSet`,
  `return_lease`), tested in `mt-authority` and with an executor test that grants a lease to a
  spawned process; **A6.2** range grants with identity-confirmed targets, range-aware `resolve`,
  the structural refusals of C.8 and store validation (the grant coverage of `Recipient::Owner`,
  `validate_result` and `validate_structured`); **A6.3** shared-storage borrows; **A6.4**
  delegation, disjoint-plan validation and the sequential-lending grant API (B.7: validation at
  admission, one reused lease record whose generation advances at each grant); **A6.5** parallel
  and `MANYTALK_GC_STRESS` runs, ADR-002
  and ADR-015 notes. Delivers to WS-F3 the API of B.3 and B.6 and fills
  `Interpreter::return_all(holder)`, which settlement calls.
- **WS-A8, allocation leases** (branches from A6.2): `mt-authority` (`fresh.rs`: fresh
  subdivisions, the `Coverage::Fresh` arm of A6's verdict, the ancestry walk of `validate_result`,
  consolidation, quotas, temporary footprints), `mt-ledger` (allocation records in `leases.rs`,
  the lease tree), `mt-interp` (the allocation path, which A8 owns past M4.0's dispatch:
  `allocationDomainSelect` for leases, the lease branch of `alloc_tag` with the quota charge,
  `ResourceExhausted` at every allocation site under a lease with its reserved instance (C.6); the
  audit of primitive fills (C.3), the temporary-footprint primitives, row 5's probe), corpus
  `AllocationRequest`, `AllocationLease`, `AllocationDelegationDepthExceeded`,
  `FootprintDescriptor` additions, `AllocationLeaseTest`, the Rust companion of X-27.6.10-05.
  Slices A8.1 leases, fresh storage and the primitive-fill audit, A8.2 consolidation, redelegation
  and the ancestry walk, A8.3 quotas and exhaustion as an exception, A8.4 temporary footprints.
- **WS-F3, structured execution**: `mt-ledger` (`scopes.rs`: the scope record, the aggregate, the
  position states, `record_scope`'s arbitration), `mt-interp` (`structured.rs` new: scope run,
  fork, join, exit and the scope boundary in `unwind.rs`, collections, reductions, transfer
  collections, delivery of outcomes and aggregates; structured settlement in `executor.rs`, whose
  `settle_from` and `assemble` F3 alone changes — D.6 with its freeing of scope records included —
  calling A6's `Interpreter::return_all(holder)`; `capture.rs` structured plans; binding snapshots
  in `child_create` too; the tag credits of D.2), `mt-facilities` (`structured.rs` registration),
  corpus `Kernel-Structured` (`TaskScope`, `ScopedResult`, `ChildAuthority`, `StructuredFailure`
  and its three subclasses, `NoResult`, `ScopeStateError`, the collection and reduction
  extensions), `TaskScopeTest`, `ParallelCollectionTest`, `ReductionTest`, `StructuredTurnTest`.
  Slices **F3.1** scopes and forks without plans, E.4–E.9, and D.6; **F3.2** the aggregate,
  arbitration, delivery, rows 2 and 7; **F3.3** collections without plans,
  invocations materialised at admission and at readiness (G.1's interim); **F3.4** reductions;
  **F3.5** transfer collections and row 4. Round 1 uses no plan with requests.
- **WS-A7, cheaper children**: `mt-interp` (`new_child_process`: runtime-protected `Process`
  objects, lazy default regions through the one hook it fills on A8's allocation path,
  `Interpreter::home_tag`, from the tag credit; driver dispatch in a function of its own in
  `executor.rs`, never `settle_from`), `mt-authority` (the creation and retirement calls over
  M4.0's map storage: creation that fails with `ResourceExhausted` once the tag budget is spent,
  the actor spawn's tag reserved with its record, retirement at `forget_settled` and
  `release_actor` with the kind bits of tags and the validity bits of footprints, G.3 — not the
  storage, not `check`), `mt-sched` (the
  `Driver` slot kind, drivers in the bands, `helper_hint(Scope)`),
  and the measurement of G.5, whose program is in this record as ADR-011's was. Round 1: **A7.1**
  G.2–G.3 with the M2 futures demo re-measured and a soak showing the region count bounded;
  **A7.2** drivers against F3.3's interface (`Ledger::claim_positions`,
  `Interpreter::materialise_invocation`), merged after F3.3.
- **WS-D4, conformance harness** (branches from M4.0):
  `ScheduleScript >> checkpoint:for:occurrence:` and its matching in `mt_sched::schedule`,
  `#actorClosed` in `mt_interp::actors`, the test skeletons of every row with `<conforms:>`
  pragmas in `Conformance-Borrowing`, `Conformance-Allocation`, `Conformance-Structured` and the
  additions to `Conformance-Exhaustion`, `-Closures`, `-SafeCallables` and `-Transfer`,
  `stage4-plan.toml`.

**Round 2** — integration of plans and the rest:

- **WS-F3.6** consumes A6 and A8: `fork:under:`, `forkAll:under:`, collection and reduction plans,
  `ChildAuthority` with its lease handles, sequential lending, structured work in turns (H), rows
  1 and 2 of D.4 for plans (C-6-012), the fresh result check of F.4 and the handoff collection of
  F.5.
- **WS-A7.3** the exit measurement and the profile-driven levers (G.4) once F3.6 is in.
- **WS-D4** brings every row green under both executors, `MANYTALK_GC_STRESS` and 300 reference
  seeds; `docs/maintain/conformance.md` "Stage 4 plan".
- **WS-C5, corpus and tooling**: the examples and patterns with narratives, `parallelSort:`,
  `TestRunner isolated` over scopes, `DynamicBinding`'s comment on inheritable bindings,
  `docs/learn/getting-started.md` (a structured-concurrency section), the `plan-selector` lint for the
  specification's illustrative M4 selectors (`fork:borrowing:`,
  `fork:snapshotting:borrowing:allocating:`, `parallelCollect:allocatingFrom:named:`,
  `parallelDo:snapshotting:borrowingDisjoint:`) rewritten to the `under:` forms, compatibility
  row 31 extended.
- **WS-E5, the inspector** (K): `corpus/Web-Tools` (`lifecycle.regions`, `diag.grants`), `web/`
  (`<mt-regions>`, the menu item), `web/embed.py`, `tools/browser_check.py --regions`,
  `docs/use/web-tools.md`, ADR-008's note.

**Round 3** (integrator): merge, the 1000-seed soaks and the gate (M.5), G.5's measurements into
Evidence, the browser checks, and M4's close in README, roadmap, architecture and CHANGELOG.

Every slice keeps `scripts/check.sh` green and both executors' suite counts equal, runs its new
tests under `MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it
merges, and carries its documentation: rustdoc, class comments, `corpus/PRIMITIVES.md`, the
CHANGELOG line and the roadmap progress, as every milestone's slices have.

## Consequences

- Borrowing and allocation delegation cost nothing on the fast path. Their costs are where the
  specification puts the protection: the tables' write lock and the issuer's cache flush at each
  compound acceptance (a world stop only for a shared-storage grant), a slow-path verdict for every
  write under a lease (store validation), and a per-access check for every access to a subdivision
  with lent ranges. Returns need no stop.
- A collection of N invocations costs one admission, one pid block, about 17 bytes per position
  and no child record; invocations materialise on the workers that run them, so creation is no
  longer the invoking process's sequential work. Forks and independent children keep their M2
  records and eager processes.
- Every structured facility shares one arbitration (§8.9), one aggregate with the K = 16 retention
  rule, one join that accepts the owner's cancellation without abandoning settlement, and one
  settlement order (authority before outcome).
- An `Error` escaping a `TaskScope` body reaches outer handlers as a `ScopeFailure` whose `cause`
  is the error (§10.8); code that relied on catching the original class outside a scope must catch
  `ScopeFailure` or handle inside the body. The boundary mechanism is the one M5's abort boundaries
  reuse.
- Region and subdivision records are freed with forgotten processes and reclaimed actors (G.3),
  so a long soak or server no longer grows the authority tables by a region per child or actor
  (WS-A5's finding); a retired tag costs one bit, is never reused, and no verdict or descriptor
  answer changes.
- The tag space becomes the long-run limit of an image lineage: 2³² − 2 tags, one per allocating
  child, actor, lease and explicit region, about one to twelve hours of sustained bulk allocation
  at 10⁶ to 10⁵ allocating children per second. Its exhaustion is a `ResourceExhausted` at
  admission or at region creation, never a fatal end; reissuing retired tags waits for M7 (the
  administrator's question 6). Pids, at 48 bits, are not the limit.
- A result collection in fresh storage holds only what the destination's graph may hold (F.4),
  and a transfer collection is refused where such a graph would have to hold its units (F.5).
- No structured obligation ends abruptly. An owner that ends in `Step::Error` cancels and settles
  its structured children before it settles (D.6), so it settles later than before; exhaustion
  under a lease is a catchable `ResourceExhausted`, not a fatal error (C.6). C-6-001's alias claim
  rests on D.6.
- Primitives are no longer trusted to fill storage under a live fresh subdivision: each reference
  they store there is validated (C.3), so `shallowCopy` and its kind cannot launder an
  inadmissible reference into fresh storage. Fills outside leases keep M3's cost.
- A structured child's result is judged by the invoker's authority — its domain, its borrow
  coverage, and fresh storage whose subdivision descends from a lease the invoker holds (B.4) —
  so a graph built under redelegated leases returns through every level that issued them.
- The image layout version advances to 5; images are rebuilt. Handles that can carry a packed
  minimal failure grow by one slot (`ORIGIN`, A.1).

## Evidence

No spike precedes this record: the M2 exit measurements and profile (ADR-011 Evidence, "M2 exit
measurements") are the baseline — about 3.9 µs of overhead per future on one worker, about 5 µs of
the creating process's time per future on 15 workers, and the shares listed in Context. WS-A7
records G.5's measurements here, before and after, with their load averages, as ADR-011's
Evidence does.

**Independent children after G.2–G.3 (WS-A7, slice A7.1, 2026-10-18).** ADR-011's futures demo
("M2 exit measurements": K futures of a loop of L iterations in batches of B, against the same
loops inline; the 20-producer variant spreads creation over 20 futures), run before (e26a62b) and
after slice A7.1 on the M4 Max of ADR-011's Evidence, `manytalk run [--parallel --workers N]`, the
two binaries interleaved run by run so that they share the machine's load, medians of three; each
run also answers the live regions at its end (`ledgerCounts`). Other agents built and tested on
the machine throughout; the one-minute load averages are given, and rows whose load rose above
about 6 are not comparable with ADR-011's figures.

| Body | Executor | Inline ms | Before: futures ms | speed-up | regions | After: futures ms | speed-up | regions | Load |
|---|---|---|---|---|---|---|---|---|---|
| 1 ms | reference | 1044 | 1038 | 1.00× | 1009 | 1043 | 1.00× | 9 | 2.3–2.3 |
|  | parallel, 1 worker | 1033 | 1027 | 1.00× | 1009 | 1044 | 0.99× | 9 | 2.3–2.2 |
|  | 2 workers | 1032 | 524 | 1.96× | 1009 | 525 | 1.97× | 9 | 2.2–2.4 |
|  | 4 workers | 1056 | 267 | 3.96× | 1009 | 270 | 3.91× | 9 | 2.4–2.5 |
|  | 8 workers | 1046 | 136 | 7.68× | 1009 | 138 | 7.59× | 9 | 2.5–2.4 |
|  | 15 workers | 1071 | 89 | 11.79× | 1009 | 87 | 12.56× | 9 | 2.4–2.3 |
| 100 µs | reference | 1029 | 1087 | 0.94× | 10009 | 1103 | 0.94× | 9 | 2.3–2.5 |
|  | parallel, 1 worker | 1020 | 1065 | 0.95× | 10009 | 1086 | 0.95× | 9 | 2.5–2.2 |
|  | 2 workers | 1020 | 541 | 1.88× | 10009 | 549 | 1.87× | 9 | 2.2–2.0 |
|  | 4 workers | 1061 | 279 | 3.87× | 10009 | 279 | 3.73× | 9 | 2.0–3.4 |
|  | 8 workers | 1022 | 150 | 6.75× | 10009 | 150 | 6.87× | 9 | 3.4–4.2 |
|  | 15 workers | 1038 | 101 | 10.19× | 10009 | 98 | 10.67× | 9 | 4.2–3.9 |
| 10 µs | reference | 1062 | 1493 | 0.70× | 100009 | 1489 | 0.73× | 9 | 3.9–3.3 |
|  | parallel, 1 worker | 1072 | 1540 | 0.69× | 100009 | 1843 | 0.59× | 9 | 3.3–5.1 |
|  | 2 workers | 1110 | 870 | 1.29× | 100009 | 920 | 1.19× | 9 | 5.1–5.6 |
|  | 4 workers | 1089 | 526 | 2.07× | 100009 | 519 | 2.10× | 9 | 5.6–5.5 |
|  | 8 workers | 1110 | 570 | 1.91× | 100009 | 584 | 1.94× | 9 | 5.5–5.7 |
|  | 15 workers | 1070 | 566 | 1.90× | 100009 | 564 | 1.88× | 9 | 5.7–5.2 |
| 1 µs | reference | 276 | 1106 | 0.24× | 200009 | 1081 | 0.26× | 9 | 5.2–4.9 |
|  | parallel, 1 worker | 271 | 1079 | 0.25× | 200009 | 1041 | 0.26× | 9 | 4.9–4.6 |
|  | 2 workers | 271 | 852 | 0.32× | 200009 | 856 | 0.32× | 9 | 4.6–5.4 |
|  | 4 workers | 272 | 891 | 0.30× | 200009 | 856 | 0.32× | 9 | 5.4–5.3 |
|  | 8 workers | 272 | 973 | 0.28× | 200009 | 966 | 0.28× | 9 | 5.3–5.1 |
|  | 15 workers | 272 | 953 | 0.28× | 200009 | 951 | 0.29× | 9 | 5.1–4.9 |
| 10 µs, 20 producers | reference | 1049 | 1518 | 0.68× | 100029 | 1517 | 0.70× | 18 | 4.9–4.5 |
|  | parallel, 1 worker | 1052 | 1473 | 0.71× | 100029 | 1479 | 0.71× | 29 | 4.5–5.0 |
|  | 2 workers | 1062 | 785 | 1.34× | 100029 | 786 | 1.36× | 17 | 5.0–5.0 |
|  | 4 workers | 1073 | 453 | 2.36× | 100029 | 462 | 2.33× | 11 | 5.0–5.6 |
|  | 8 workers | 1072 | 264 | 4.03× | 100029 | 255 | 4.23× | 12 | 5.6–7.3 |
|  | 15 workers | 1327 | 702 | 1.90× | 100029 | 817 | 1.62× | 10 | 7.3–10.5 |
| 1 µs, 20 producers | reference | 160 | 718 | 0.23× | 100029 | 725 | 0.22× | 16 | 10.5–12.9 |
|  | parallel, 1 worker | 160 | 710 | 0.23× | 100029 | 717 | 0.22× | 29 | 12.9–16.7 |
|  | 2 workers | 158 | 517 | 0.31× | 100029 | 489 | 0.31× | 17 | 16.7–18.9 |
|  | 4 workers | 170 | 413 | 0.42× | 100029 | 430 | 0.39× | 11 | 18.9–21.4 |
|  | 8 workers | 170 | 294 | 0.58× | 100029 | 265 | 0.64× | 11 | 21.4–23.1 |
|  | 15 workers | 168 | 346 | 0.46× | 100029 | 839 | 0.21× | 11 | 23.1–23.1 |

- *Regions.* Before, every future left its region in the tables for the rest of the session: K
  plus the session's nine at the end of every run. After, a future that only computes creates
  none, and the session ends with its nine (up to 29 while the producers' own regions wait for a
  batch).
- *Overhead per future.* Unchanged: on one parallel worker, from the 10 µs row re-run seven times
  on a quiet machine (load 3.6–3.1), 4.07 µs before (inline 1043 ms, futures 1450 ms) and 4.03 µs
  after (1051 and 1454 ms); the 1 µs row seven times, 5.2 and 4.9 µs, at a load of 17. The region
  a future no longer creates was not where its time went (the tables' lock was 2 % of the M2
  profile); what remains is G.4's and A7.3's.
- *Scaling.* 1 ms futures reach 11.8× before and 12.6× after on 15 workers, 100 µs futures 10.2×
  and 10.7× (ADR-011: 12.0× and 10.3×); 10 µs futures from one producer stay at about 1.9×
  (ADR-011: 2.0×). The 20-producer rows on 8 and 15 workers ran at loads of 6 to 25 and are not
  comparable with ADR-011's 6.1×; before and after agree within the noise there too (a seven-run
  re-run at a load of 17–25: 552 and 573 ms for 10 µs on 15 workers, 301 and 289 ms for 1 µs).

**G.5, the exit measurement (WS-A7, slice A7.3, 2026-10-18).** G.5's program verbatim but for k,
l and the operation — `inline` the loop in the invoking process, `elapsed` the operation over
`(1 to: k)`, both read with `SystemClock monotonicMillis` inside one `manytalk run [--parallel
--workers N]` —, before (main at e7f87a0) and after slice A7.3, on the M4 Max of ADR-011's
Evidence, the two binaries interleaved run by run so that they share the machine's load, medians
of three. µs/inv is G.5's per-invocation overhead, (elapsed − inline) / K, for the reference
executor and one parallel worker. The one-minute load average stayed between 1.6 and 3.8 (other
agents' sessions were open; no build or test ran during the measurement). The criterion: **10 µs
bodies on 15 workers reach 10.3× (`parallelCollect:`) and 10.3× (`parallelDo:`), against 2.9× and
2.7× before; an invocation costs 0.54 µs (`parallelCollect:`) and 0.89 µs (`parallelDo:`) on one
parallel worker, against 1.96 and 1.87 µs.** Met on this machine at this load; the administrator's
re-measurement on a quiet machine decides.

`parallelCollect:`:

| Body | Executor | Inline ms | Before: elapsed ms | speed-up | µs/inv | After: elapsed ms | speed-up | µs/inv | Load |
|---|---|---|---|---|---|---|---|---|---|
| 1 µs | reference | 266 | 655 | 0.40× | 1.95 | 442 | 0.60× | 0.88 | 1.6–3.1 |
|  | parallel, 1 worker | 267 | 621 | 0.43× | 1.77 | 387 | 0.69× | 0.59 | 1.6–3.1 |
|  | 2 workers | 266 | 441 | 0.61× |  | 221 | 1.20× |  | 1.6–3.1 |
|  | 4 workers | 266 | 371 | 0.72× |  | 120 | 2.22× |  | 1.9–3.0 |
|  | 8 workers | 266 | 556 | 0.48× |  | 85 | 3.16× |  | 1.9–3.0 |
|  | 15 workers | 267 | 627 | 0.43× |  | 73 | 3.66× |  | 1.9–3.0 |
| 10 µs | reference | 1029 | 1241 | 0.82× | 2.19 | 1138 | 0.91× | 1.05 | 2.8–3.0 |
|  | parallel, 1 worker | 1025 | 1220 | 0.84× | 1.96 | 1082 | 0.95× | 0.54 | 2.7–3.0 |
|  | 2 workers | 1036 | 674 | 1.54× |  | 559 | 1.85× |  | 2.5–3.2 |
|  | 4 workers | 1028 | 380 | 2.71× |  | 288 | 3.55× |  | 2.5–3.2 |
|  | 8 workers | 1026 | 330 | 3.12× |  | 158 | 6.49× |  | 2.4–3.1 |
|  | 15 workers | 1027 | 354 | 2.88× |  | 100 | 10.34× |  | 2.4–3.1 |
| 100 µs | reference | 1022 | 1046 | 0.98× | 2.20 | 1042 | 0.98× | 2.30 | 2.3–3.1 |
|  | parallel, 1 worker | 1010 | 1025 | 0.99× | 1.40 | 1018 | 0.99× | 1.00 | 2.4–3.1 |
|  | 2 workers | 1016 | 526 | 1.93× |  | 523 | 1.94× |  | 2.2–3.1 |
|  | 4 workers | 1010 | 272 | 3.71× |  | 260 | 3.88× |  | 2.2–3.1 |
|  | 8 workers | 1020 | 145 | 7.02× |  | 134 | 7.63× |  | 2.2–3.8 |
|  | 15 workers | 1016 | 96 | 10.52× |  | 84 | 12.24× |  | 2.2–3.8 |

`parallelDo:`:

| Body | Executor | Inline ms | Before: elapsed ms | speed-up | µs/inv | After: elapsed ms | speed-up | µs/inv | Load |
|---|---|---|---|---|---|---|---|---|---|
| 1 µs | reference | 268 | 645 | 0.41× | 1.89 | 438 | 0.61× | 0.85 | 2.1–3.8 |
|  | parallel, 1 worker | 267 | 609 | 0.44× | 1.70 | 381 | 0.70× | 0.58 | 2.1–3.5 |
|  | 2 workers | 266 | 436 | 0.61× |  | 212 | 1.27× |  | 2.1–3.5 |
|  | 4 workers | 267 | 356 | 0.75× |  | 116 | 2.30× |  | 2.1–3.5 |
|  | 8 workers | 267 | 533 | 0.50× |  | 79 | 3.37× |  | 2.1–3.5 |
|  | 15 workers | 267 | 604 | 0.44× |  | 56 | 4.86× |  | 2.1–3.4 |
| 10 µs | reference | 1028 | 1248 | 0.82× | 2.23 | 1142 | 0.90× | 1.12 | 2.1–3.4 |
|  | parallel, 1 worker | 1025 | 1220 | 0.85× | 1.87 | 1099 | 0.92× | 0.89 | 2.0–3.2 |
|  | 2 workers | 1026 | 668 | 1.53× |  | 569 | 1.80× |  | 1.9–3.5 |
|  | 4 workers | 1017 | 378 | 2.68× |  | 286 | 3.56× |  | 1.8–3.5 |
|  | 8 workers | 1034 | 306 | 3.36× |  | 160 | 6.46× |  | 1.8–3.5 |
|  | 15 workers | 1018 | 377 | 2.69× |  | 99 | 10.33× |  | 1.8–3.5 |
| 100 µs | reference | 1016 | 1057 | 0.96× | 3.80 | 1041 | 0.98× | 2.60 | 1.8–3.3 |
|  | parallel, 1 worker | 1009 | 1029 | 0.98× | 1.90 | 1016 | 0.99× | 0.80 | 1.8–3.1 |
|  | 2 workers | 1013 | 527 | 1.92× |  | 512 | 1.98× |  | 1.7–3.0 |
|  | 4 workers | 1018 | 271 | 3.77× |  | 260 | 3.85× |  | 1.7–3.0 |
|  | 8 workers | 1018 | 147 | 6.93× |  | 136 | 7.50× |  | 1.6–2.9 |
|  | 15 workers | 1006 | 95 | 10.60× |  | 84 | 11.96× |  | 1.6–2.9 |

`parallelCollect: … under: (BorrowRequest readOnly: cells)`:

| Body | Executor | Inline ms | Before: elapsed ms | speed-up | µs/inv | After: elapsed ms | speed-up | µs/inv | Load |
|---|---|---|---|---|---|---|---|---|---|
| 10 µs | reference | 1025 | 12787 | 0.08× | 117.65 | 1141 | 0.91× | 1.08 | 1.6–2.9 |
|  | parallel, 1 worker | 1023 | 12756 | 0.08× | 117.29 | 1110 | 0.91× | 0.99 | 1.8–2.7 |
|  | 15 workers | 1024 | 11962 | 0.09× |  | 103 | 9.94× |  | 1.6–3.4 |
| 100 µs | reference | 1016 | 1190 | 0.86× | 16.90 | 1045 | 0.97× | 3.30 | 1.6–3.4 |
|  | parallel, 1 worker | 1006 | 1164 | 0.86× | 16.10 | 1019 | 0.99× | 0.80 | 1.6–3.3 |
|  | 15 workers | 1020 | 234 | 4.36× |  | 85 | 11.98× |  | 1.6–3.3 |


- *Where the time went before.* With 15 workers the scope slab's lock took 43 % of the workers'
  samples (eight acquisitions per invocation); with every lock out of the way, a collection over
  an Interval still peaked at about 1.2 million invocations a second whatever the number of
  workers, because the method body snapshot `(1 to: k)` at Smalltalk speed — about half a
  microsecond per position on the invoker alone, 110 ms of 200 000 positions — before the
  primitive admitted the Array. Over an Array the same empty callbacks ran at 4.9 million a second.
  ("Implementation notes (WS-A7, slice A7.3)" lists the levers.)
- *1 µs bodies* do not pay for their invocation on any number of workers (3.7× and 4.9× on 15, from
  0.4×): the overhead per invocation, 0.6 µs on one worker, is of the order of the body.
- *100 µs bodies* scaled before and do a little better after (12.2× from 10.5× on 15 workers);
  their overhead figures, ten thousand invocations whose millisecond clock differs by a few
  milliseconds from run to run, are within the noise.
- *A read-only plan* (`BorrowRequest readOnly:` over a one-slot range, the operation's one grant)
  costs 0.99 µs per invocation on one worker and reaches 9.9× on 15 after; before, its admission
  validated a grant per position against every earlier one and took 12 s for 100 000 positions.
- *Independent children* are unchanged: ADR-011's futures demo, re-run the same way (reference,
  one and 15 workers), costs 4.04 µs per 10 µs future on one worker after and 3.92 µs before,
  2.02× and 1.97× on 15 workers; 1 µs futures 3.64 and 3.69 µs, 100 µs futures 9.9× and 10.2×.
- *What remains* on 15 workers (profile after, G.5's program): the interpretation itself — a
  quarter of a worker's step time is the bytecode fetch through the barrier (`bytes_trusted`),
  inline and in an invocation alike —, the entry method (`privateCallback:`, the
  `#callbackStarted` pass, the private environment's synthetic context), the slot table's insert
  and removal per invocation and the collector's stop-the-world pauses (about 3 % of the workers'
  time).

**Regions after A7.4 (WS-A7, slice A7.4, 2026-10-18).** The live regions (`ledgerCounts`,
element 9) a run keeps, before (the A7.3 commit) and after slice A7.4 (release builds; counts, not
times, though the machine carried other sessions' load):

| Run | Executor | Before: live regions | After: highest | After: at the end |
|---|---|---|---|---|
| 300 rounds of 20 units children left sealed, 20 transfers abandoned once ready, 20 units children claimed and left sealed (one `--eval`) | reference | 19 774 | 429 | 334 |
|  | 15 workers | 19 550 (end 18 612) | 453 (three runs: 453, 453, 452) | 333 |
| The suite of the A7.3 commit (895 tests) over parallel seeds 1..100, then a test reading the count | 15 workers | 8 010 | — | 5 |

Before, every round of the first run left about 66 regions behind for good; after, the live
regions stay within a retirement batch (at least 256 forgotten pids, each child here leaving up to
two regions) of where they were. With A7.3's 32-pid publication steps alone the 15-worker run
peaked at 849 (end 304); a worker now publishes its own forgotten pids whenever it asks the count.
That publication costs nothing measurable: G.5's program, the A7.3 commit and A7.4 interleaved,
medians of three at a load of 1.1–1.5 — `parallelCollect:` with 10 µs bodies 9.5× and 10.0× on
15 workers, 0.66 and 0.77 µs per invocation on one worker; `parallelDo:` 9.9× and 10.0×, 0.78
and 0.71 µs (run-to-run spread about 0.1 µs; the A7.3 rows above were measured at a load of
1.6–3.8) —, and ADR-011's futures demo stays within a run's spread (1 µs futures on 15 workers:
861–897 ms before, 851–889 ms after; 20 producers: 127–150 and 136–140 ms).
The suite kept the units its tests leave sealed and its discards — about 80 per seed — and keeps
only the session's live regions now. In both suite runs `RuntimeTablesTest >>
testDefinitionsAndInterningInterleave` failed once (seed 77 before, seed 10 after), a plain
`assert:` under the machine's load: it fails on e7f87a0 too (`--filter RuntimeTablesTest`,
parallel seeds 1..1000: seed 84; seed 175 after), rarely (2000 more seeds of the class and 3000 of
the test alone passed), and this slice does not touch it.

## Amendments to earlier ADRs (for the integrator, with slice M4.0)

- **ADR-001.** H1's tag stays 32 bits; its space is now the long-run limit of an image lineage
  (G.3), and M7 may reissue retired tags (the administrator's question 6).
- **ADR-002.** The grant table (B.2) with coverage kinds, range targets confirmed by identity, the
  context's lease list, the slow path of B.4 including store validation under leases; the
  quiescence of a grant's acceptance is the issuer's own flush, a world stop only for shared
  storage, and a return needs neither (B.3, B.6); fresh subdivisions are parented under the issuing
  lease at creation, so consolidation re-parents nothing (C.4); `Recipient::Owner`,
  `validate_result` by ancestry and `validate_structured` (A.7, B.4); `resolve` range-aware and
  `basicResize:`, `unregister:` and layout changes refused on borrowed storage (B.4, C.8); the
  trusted-write rule amended — a primitive's fill of storage under a live `Fresh` subdivision
  validates each stored reference (C.3) — and runtime-created objects allocated in the home region
  under any selection (C.2); regions stored by id, retired with forgotten processes and reclaimed
  actors, one kind bit per retired tag, the default region created lazily from a tag credit (G.3);
  footprint records stored by id and freed with a validity bit, and the issuer's authority checked
  before footprint validity (B.3, G.3); the tag budget (D.2, G.3); results written into a fresh
  result collection validated for its destination (F.4); `Process` objects runtime-protected (G.2).
- **ADR-003.** Lease records and scope records with the inline aggregate (D.1, D.5), the
  capacities `--ledger-leases` and `--ledger-aggregates`, `Plan` widened; collection invocations as
  compact positions with lazy processes (F.3), which revisits for callbacks only the closed
  question of eager `Process` objects; drivers as scheduler entries (G.1); `WaitReason::Scope`;
  `Pid` widened to 48 bits (A.1); no abrupt settlement of a process with structured obligations,
  its scope records freed after its members settle (D.6); region records freed with forgotten
  processes and reclaimed actors (G.3, WS-A5's finding); tag credits reserved at admission (D.2).
- **ADR-005.** Runtime layout version 5 (A.2): the new well-known classes and layouts and the
  `ORIGIN` slots of `future_object`, `scoped_result` and `transfer_receiver`; WS-A5's version 4
  already removed `actor_reference::STATE`.
- **ADR-006.** Hook 6 delivered: grant classes with `TransactionLocal` declared, `Granted` orecs
  used by exclusive shared-storage grants, lease wait queues as managed waits (B.2, B.5, B.6); hook
  3's interceptable handler search used by the scope boundary (E.6), which M5's abort boundary
  reuses.
- **ADR-008.** The inspector's operations and labels (K); the stage-4 sessions sentence superseded.
- **ADR-010.** The parallel protocols are defined on `Collection` and on `ValueSequence`, not on
  `Iterable` (F.1).
- **ADR-011.** Cheaper futures delivered by G; the boundary-verdict cache answered by G.4; the
  `ScopeIdx` placeholder replaced (A.1); binding snapshots for independent children (E.9); C.3's
  packed minimal failure record without its origin, which moves to the handle's `ORIGIN` slot
  (A.1).
- **ADR-013.** The request constructors and value keys (B.1), the builder messages, the structured
  façades' plan validation (B.7); open questions 1 and 3 answered, and 4 by `asReadOnlyCopy`
  (F.7).
- **ADR-015.** H3 built: acceptance under the tables' write lock with the affected principal's (the
  issuer's) caches flushed and the child handed over through H1, a world stop for shared-storage
  grants, return under the ledger and tables locks with the owner's wake; the visibility tests of
  M.3.
- **ADR-017.** `#actorClosed` and occurrence-qualified roles (I); structured work in turns and E.2
  step 6 (H), a fatal end of a turn included (D.6); WS-A5's question 2 for the administrator
  answered: a reclaimed actor's unsealed regions are retired without changing a verdict (G.3); a
  spawn reserves its home region's tag with its record (G.3).

## Open questions (answered at the acceptance review, 2026-10-19)

The administrator's questions:

1. **The exit criterion's number** (G.5): 10 µs bodies at least 8× on 15 workers from one invoking
   process, and at most 1 µs of overhead per invocation on one worker. If the measurement falls
   short, the administrator decides as at M2's close.
   *Closed (acceptance review, 2026-10-19; roadmap D18):* met — one `parallelCollect:` of 10 µs
   bodies 10.2× on 15 workers and 0.60 µs per invocation on one; `parallelDo:` 10.3× and 0.67 µs.
2. **Borrowed bindings of lexical cells** (B.9): rejected in M4, as §6.8.5 permits. Supporting
   them needs a registered footprint over a `Context` slot.
   *Closed:* rejected with `InvalidCapture`, as built; a registered footprint over a `Context` slot
   would be a later addition.
3. **Inheritable dynamic bindings** (E.9): a binding is inherited when its value may cross to the
   child, otherwise the child sees the default; the alternative is to reject the creation that
   would carry an inadmissible binding.
   *Closed:* as built — inherited when admissible, otherwise the default.
4. **A `Pool` class** (deferred from ADR-011 to M4's scopes): deferred again. No stage-4 row or
   corpus pattern creates a pool, structured children take the scope's pool by §6.2, and creating
   pools at run time needs dynamic worker sets in `mt-sched` whose design should follow a use
   (§27.4: an unsatisfiable configuration must be rejected). `#default` and `#secondary` stay the
   designators.
   *Deferred again:* until a use needs pools created at run time.
5. **The in-image compiler with `parallelCollect:`** moves from M4's corpus row to M7, where the
   in-image compiler appears (F.7).
   *Assigned to M7* (acceptance review, 2026-10-19; roadmap D18).
6. **The tag space** (G.3): an image lineage issues at most 2³² − 2 tags, never reissued — about
   one to twelve hours of sustained bulk allocation at 10⁶ to 10⁵ allocating children per second;
   M4 makes exhaustion a `ResourceExhausted` and nothing more. Default remedy, assigned to M7
   (performance): reissue retired tags that a full collection proves absent — the collector
   visits every live object, so a census of the tags live objects carry, taken while marking,
   shows which retired tags no object carries any more, and the tables issue those again with
   fresh records. The alternative is compaction: renumbering live tags densely in the
   collection's stop and remapping every structure that holds one (contexts, grants, lease
   records) with the caches flushed; recycling renumbers nothing live. Reissuing a tag before such
   a proof is unsound — a retained alias would gain its new owner's authority — and widening H1's
   tag is a header change (ADR-001). The administrator decides whether M7 is soon enough.
   *Assigned to M7* (acceptance review, 2026-10-19; roadmap D18): reissue retired tags that a full
   collection proves absent.

Questions with defaults that need no decision unless a stream raises them:

7. **Cell ranges of shared storage** (B.5): whole storage only; per-cell `Granted` orecs make ranges
   a registration change, not a layout change.
   *Closed:* whole storage only, as built. *Opened again* with §4.14.1's ranges: see the amendments
   on the ranges of a shared storage and on the loans of a part.
8. **Endpoint capacity and transfer collections** (F.5): one endpoint record per position;
   compacting them like invocations if a use needs more than `--ledger-endpoints`.
   *Closed:* one record per position, as built.
9. **Persisting subdivision trees** (L): refused saves until a boot-time actor needs one.
   *Closed:* as built.
10. **The associative tree** (F.6): the fixed tree; regrouping within the contract when a
    measurement shows a benefit.
    *Closed:* the fixed tree, as built.
11. **Showing the accepted plan per task** (ADR-013 open question 2): not shown; the leases, which
    carry the authority, are (K).
    *Closed:* not shown; the inspector shows the leases.
12. **Writes under a lease take the slow path** (B.4 step 5, C.3): filling a large fresh Array,
    by bytecode or by a primitive, costs a table lookup and a store check per write. A cache whose
    hit admits stores of immediates and reference-free values only would remove most of it; built
    when a corpus pattern shows the cost.
    *Closed:* as built; the cache comes when a corpus pattern shows the cost.
13. **Lendable storage lives in explicit regions**: a process's default region has no control, so
    nothing in it can be registered or lent; the corpus teaches building lendable data in an
    `OwnedRegion` and lending `wholeRegionFootprint` read-only. A control for the default region
    would be a later addition.
    *Closed:* as built.

## Review and revision (2026-10-18)

An independent review of the first draft (a04de1d) against the specification and the code found
five defects and three underspecified points; WS-A5 (fd163e2) was merged first. What changed:

1. **Fatal exits bypassed structured settlement.** New D.6: an owner that ends in `Step::Error`
   cancels and settles its structured children, innermost scope first, before its leases return
   and it settles `Failed`; a turn stays active through it (H). Quota and heap exhaustion under a
   lease signal `ResourceExhausted` at every allocation site, with a reserved instance for heap
   exhaustion (C.6).
2. **Laundering through trusted primitive fills.** C.3 amends ADR-002's trusted-write rule: a
   primitive that fills storage under a live `Fresh` subdivision (`shallowCopy` and its kind)
   validates each stored reference; runtime-created objects go to the home region under any
   selection (C.2); WS-A8 audits the primitives.
3. **Results judged by domain.** `validate_result` judges by the invoker's authority, fresh
   storage by subdivision ancestry up to a lease the invoker holds, so results built under
   redelegated leases return (B.4, E.7, F.4).
4. **Rows with later legs.** F-34.3-142 re-staged to 8 and R-4.22.11-01 to 6 through the matrix's
   hand-maintained fields and `tools/spec_matrix.py` (M.1): 75 stage-4 rows, a gate over 173. The
   administrator's question on it is withdrawn. C-6-001's claim rests on D.6 (M.2).
5. **Build order.** M4.0 lands the boundary signatures with interim verdicts, the authority
   tables' map storage, the 48-bit `Pid` (decided, no longer open) and the `return_all` stub
   (A.7); WS-A8 branches from A6.2; WS-F3 alone changes `settle_from` and `assemble`, WS-A6 fills
   `return_all(holder)`, WS-A7 dispatches drivers in a function of its own (N).
6. **Sequential lending** (B.7): validated and flushed at admission, one reusable lease record; a
   later grant fails only by injection, at operation level.
7. **Drivers** (G.1) claim only what they materialise at once and never hold claimed, unstarted
   positions.
8. **Joins** (E.5) do not accept a request whose owner was masked when the join began; repeated
   joins stay cancellation points under §8.9's arbitration; row 7's fallback answers every
   delivery (D.5).

Notes taken: range-aware `resolve` and the structural refusals of borrowed storage (B.4, C.8);
`parallelSort:` over read-only slice copies without a region (F.7, also answering ADR-013's open
question 4); G.3 retires the regions of forgotten processes and reclaimed actors with one kind bit
per tag, answering WS-A5's region finding without changing a verdict; G.4's levers of a re-armed
native process per driver and a `Process` object created only when observed. The layout version
becomes 5.

**Second review** (of cf09124). Findings 1, 3, 4 and 6–8 were confirmed resolved; the rest:

- **A. Result collections in fresh storage** (finding 2's remainder). A result written into a
  result Array that lies in fresh storage is also validated for the lease's destination
  (`Recipient::Owner`), failing that callback otherwise (F.4); a transfer collection's handoff
  collection is allocated in the invoker's home region, because its units are claimed into the
  invoker's domain, rather than refusing the operation under a selected lease (F.5; since 0.10.0
  the operation is refused, §11.9.9); reduction
  intermediates stay runtime-protected (F.6). B.4 step 5's premise lists these writes.
- **B. 48-bit pids and the packed failure record.** Pids stay 48-bit; the packed minimal record
  drops its origin, which moves to an `ORIGIN` slot beside each outcome slot that can hold one
  (A.1, A.2), in M4.0.
- **C. The tag space.** Stated as the long-run limit of an image lineage, with rates (G.3);
  admission secures tag credits and lease tags (D.2), so exhaustion is `ResourceExhausted` at
  admission or region creation, never D.6; reissuing retired tags is the administrator's question 6,
  defaulting to M7.
- **D.** D.6 frees the owner's scope records once its members have settled.
- **E. Descriptors and footprints.** Footprint records are freed with a validity bit, and
  `validate_grants` checks the issuer's authority, read from the descriptor, before footprint
  validity (B.3, G.3), so no answer depends on when retirement runs.
- **F. The allocation path.** M4.0 makes `alloc_tag` a fallible dispatch; WS-A8 owns the path,
  WS-A7 fills its `home_tag` hook (A.7, N).
- **G.** The reused sequential-lending record advances its generation at each grant (B.7).

*Integrator (merge, 2026-10-18):* the reviewer's final check of ac301ae found every item resolved
and no new must-fix issue. One spot for M4.0 to name: the ledger's `OutcomeSlot`
(`crates/mt-ledger/src/lib.rs`, where it stores `pack()`) keeps the packed failure value and so
loses the origin once it moves to the handles' `ORIGIN` slot. That is harmless, because
`settle_child` publishes the outcome it was given and never reads the slot back, but the ledger's
unit test of the packed value will flag the change.

## Implementation notes (M4.0, integrator, 2026-10-18)

Slice M4.0 builds the vocabulary of N on top of the WS-K2 merge (04fccdd): A.1–A.7 in
`mt-core`, `mt-process`, `mt-ledger`, `mt-authority`, `mt-interp` and `mt-facilities`, the
primitive rows of J registered failing, the `Kernel-Structured` package and the new
`Kernel-Ownership` classes as skeletons, `corpus/PRIMITIVES.md`, `STAGES[4]` with an empty
`conformance/stage4-plan.toml`, the amendments of the list above in each record, and the flags
`--ledger-leases` and `--ledger-aggregates`. Nothing of B–L's machinery runs yet: no lease, grant,
scope or invocation exists, and every new primitive fails into its method body, which signals that
structured execution is not available yet. Where the record left a choice or the code showed it
imprecise, the smallest choice the specification allows was taken:

**Ids, pids and the packed record (A.1).**

- `LeaseIdx` and `ScopeIdx` (`mt_core`) name their halves `slot` and `generation`, as `ChildIdx`
  and `ActorId` do (the record writes `gen`); both pack like them.
- `Pid(pub u64)` below `Pid::LIMIT` = 2⁴⁸, with `as_small`/`from_small` for the SmallInteger slots.
  `Process.pid`, `AuthorityContext.pid`, `Principal.pid` and `Domain::Process` widened to `u64`;
  the scheduler's slot table, its pid hasher and the world's pid-keyed tables follow.
  `Scheduler::next_pid` answers `Option<u64>`, `None` from the limit on, never wrapping: a
  `childCreate` signals `ResourceExhausted`, `actorSpawn` signals it too — the init message's pid is
  now drawn before the actor's acceptance (it was drawn just after, which could not fail then), an
  `actorSend` refuses with `ResourceExhausted`, a runtime-side delivery answers `Exhausted`, a
  host's process is `VmError::AdmissionExhausted`. On every path that succeeds the pids are those
  of M3 (no draw changed its order relative to another).
- `MinimalFailure.origin` is a `u64` and the record 24 bytes; `pack` keeps category, reason and
  flags in 24 bits (`PACKED_BITS`), `unpack` answers origin 0 and `with_origin` restores it.
- **The `ORIGIN` slot holds the origin of a packed record only**, `nil` beside any other outcome:
  the origin of a packed failure is its record's `origin`, that of a packed cancellation — whose
  payload is a SmallInteger with no room for it — the settled record's pid. `Ledger::settle_child`
  therefore hands the publisher the record's pid (`publish: FnOnce(Oop, &Settled, Pid)`), and
  `Interpreter::publish_outcome(heap, handle, outcome, origin)` writes `OUTCOME`, `ORIGIN`, `CHILD`
  and, behind the release fence, `STATE`, for a `future_object` or a `scoped_result` alike (a
  compile-time assertion keeps their four slots equal). The endpoint side (`settle_endpoint`,
  `end_endpoint`) writes `transfer_receiver::ORIGIN` the same way, taking the producer's pid.
  Materialisation (`failure_payload`, `cancellation_payload` in `mt-facilities`) takes the origin
  slot beside the outcome slot.
- **`OutcomeSlot`** (the integrator's note) keeps the origin in an atomic of its own beside the
  packed bits and the position, so `read` answers the whole record; its unit test now writes a
  41-bit origin. Settlement still never reads the slot back.
- **A stale reference fixed on the way.** `Future >> awaitOutcome` used the state Symbol it had
  read before materialising a packed record — which allocates — as the `Outcome`'s variant, so a
  moving collection at that allocation left `VARIANT` referring into the inactive semispace.
  `MANYTALK_GC_STRESS` over the fault-injection build's `ConformanceExhaustionTest`
  (F-34.3-027) stopped there, on 04fccdd as well. The variant is now the interpreter's Symbol (a
  root) read after the allocation, and the unit test of the 48-bit origin observes both packed
  outcomes under collector stress (without the fix it stops at the heap's assertion).

**Layouts (A.2).** `footprint_descriptor_object::LEASE` is a second hidden slot after
`FOOTPRINT_ID` (absolute slot 7; `SLOT_COUNT` 8), not a corpus instance variable, and holds the
**packed `LeaseIdx`** of the issuing allocation lease rather than the `AllocationLease` handle: the
handle is holder-bound (§7.5), and a descriptor holding it could no longer cross a boundary or be
named by a value request, while a descriptor must stay a read-only identity object that grants
nothing (§4.11.2). Every descriptor holds `nil` there until WS-A8. `session_marks::REGION_COUNT` is
documented as the region high-water mark, which the save now writes (`next_region_id`), since a
retired region leaves a gap in the live count.

**Ledger (A.5).** `Ledger::reserve` commits a plan's leases and scopes against
`Capacities::leases` (16384) and `Capacities::aggregates` (4096), all or none, and a dropped
`Reservation` releases them; nothing accepts them before WS-A6 and WS-F3 add their slabs.
`LeaseRecord` gains `quota_words`, C.6's counter in the root lease, which B.2's sketch omits; the
scope record carries `positions`, `position_leases`, `first_fork`, `forks`, `base_pid` and `count`
as E.2 lists them, its aggregate as D.5 (`AGGREGATE_ENTRIES` 16).

**Authority tables (A.7, G.3).**

- Regions (with their control), subdivisions and footprints are `HashMap`s keyed by id under a
  multiplicative hasher (std only), each with its high-water mark. `retire_tags` (a restore) now
  only raises the tag mark; `retire_regions` keeps a `Discarded` record per retired region id of
  a saved image, as before, so the tables' tests are unchanged except for the lease stubs below.
  (Since 2026-12-27 it raises the region mark alone and keeps no record: G.3 as amended.)
  `region_count` counts live regions; `next_region_id` is the mark.
- `retire_region` and `free_footprint` are the storage operations of G.3 and C.7 — removing the
  records, setting one kind bit per tag (`RetiredKind`) and one validity bit per footprint id —
  which WS-A7 and WS-A8 call; nothing calls them yet. Only an unsealed region of a process or
  actor domain outside escrow retires. The test that retires a process region and an actor
  region checks every other principal's verdicts, `isSealed` and every footprint's validity
  before and after.
- A retired actor tag classifies `ActorOwned` for every recipient, an assessment included, as its
  live region did; a retired process tag as an unknown tag always has.
- **The tag budget's limit is 2³² − 3 tags** (2 to 2³² − 2), not 2³² − 2: `u32::MAX` is the empty
  marker of the per-operation caches, so no subdivision may carry it (`TAG_LIMIT`). The counters
  are the tag high-water mark and an atomic credit count, reserved under the read lock
  (`reserve_tag_credits`, all or none) and returned with one atomic decrement
  (`return_tag_credits`); creation does not check the budget yet (a debug assertion, WS-A7).
- `LeaseIdx` replaces `LeaseId` in `SubdivisionKind::Fresh` and the `lease`/`return_lease` stubs;
  the `Lease` stub and the authority's own `LeaseKind` are gone, `mt_authority::LeaseKind` being
  the ledger's (B.2), so `later_slice_stubs_answer_their_failure_categories` lost its stub lines.
  `Selection` gains `lease: Option<LeaseIdx>` (and `Selection::region`), which marks the lease
  branch of the allocation path.

**Boundary (A.7).** `Recipient::Owner(domain)` stops the walk at an identity object of that very
domain only when the domain is a process's or an actor's (nothing else is ever a destination).
`validate_result(heap, tables, root, invoker: Principal)` is, in the interim, exactly the verdicts
of `Recipient::Owner(invoker.domain())` in `RepeatedSharing` mode — those of `Recipient::Child`
plus the invoker's own domain. `validate_structured(heap, tables, root, child: Pid, coverage:
&[CoveredFootprint])` takes the plan's footprints with the target of a range, identity-confirmed
(B.2), and a read-only flag; the interim ignores them. (*Since:* it takes the objects and subdivisions that the
plan lends, `LentStorage`; the amendment on what a large union costs.) The five structured handles join the
owner-bound classes of `BoundaryKinds`.

**Processes (A.4).** `Cancellation::sticky(word)` shares a scope's word: `accept` records per
process that it accepted the request and leaves the word set, and `is_requested` answers false for
that process afterwards. `Process.invocation`, `Marker::ScopeBoundary`, `NativeKind::ScopeExit` and
`NativeKind::StructuredJoin` are declared; stepping either native frame is a `VmError::Layout`,
since nothing pushes one before WS-F3. `WaitReason::Scope` and `Lease` are unknown edges in wait
chains until their streams follow them (J).

**Interpreter (A.7).** `alloc_tag(&self, process: &mut Process) -> Result<Tag, AllocFault>` takes
the process mutably so that WS-A7's lazy home region can bind `authority.home` without changing a
caller; 21 of its 23 call sites propagate the fault as the fatal `VmError::AllocFault`, and the
two reporting allocations of a cancellation description fall back to the packed record.
`AllocFault` has `QuotaExceeded` (C.6) and `TagSpaceExhausted` (G.3); the interim bodies of
`home_tag` and the lease branch never answer one. `return_all(holder: mt_ledger::Holder) ->
usize` is the stub WS-A6 fills, and the executor's settlement already calls it for every settled
child, before its endpoint and its outcome (D.3), so WS-A6 does not touch `settle_from`.

**Primitives (J).** The 19 new rows are registered by `mt_facilities::structured`: the scope,
collection, reduction, scoped-result, child-authority and scope-diagnostics rows over
`mt_interp::structured`, the lease, footprint, grant and lease-diagnostics rows over
`mt_interp::primitives`' ownership module (re-exported), and `arrayAsReadOnlyCopy` over
`mt_interp::structured`. Each is a named function answering `Fail`, so a stream replaces a body
without touching the table. `ledgerCounts` keeps its ten elements until the streams append
theirs; `processesSnapshot` reports `#scope` and `#lease` through `WaitReason::kind`.

**Corpus (A.6).** The façades of E.1, F.1, B.1 and C exist and send the private selectors the
primitives back (`privateRun:`, `privateFork:plan:`, `privateForkAll:plan:`,
`privateParallel:kind:plan:`, `privateReduce:initial:structure:plan:`); plans are passed through
unconverted until WS-A6 and WS-F3 add `asCapturePlan` and `asStructuredPlanFor:`. Failing bodies
signal an `Error` naming the primitive and the section. Corpus choices: a request's
`assignment` is `#single`, `#each` or `#sequential`; `exclusiveEach:` keeps an Array copy of the
footprints; `AllocationRequest into:` keeps an `OwnedRegion`'s descriptor; `NoResult` holds the
child's `Outcome` (`outcome`) and answers `isFailed`, `isCancelled`, `failureDescription` and
`cancellationDescription` from it; `StructuredFailure`'s instance variables follow the layout;
`AllocationDelegationDepthExceeded` is an `Error` of `Kernel-Ownership`, whose requirements are
unchanged because superclasses resolve across the corpus. `FootprintDescriptor >> release`,
`RegionControl >> wholeRegionFootprint`, `OwnedRegion >> grants`, `SharedStorageControl >>
footprint`, `RuntimeDiagnostics class >> leases` and `scopes` and `Array >> asReadOnlyCopy` carry
the remaining rows. No SUnit test was added, so the suite's counts are unchanged.

**Tools (M.4).** `STAGES[4]` has the facilities, packages, streams and checkpoints of M.4 — the
checkpoints of I with `actorClosed`; the committed `stage4-plan.toml` holds the fields' comments
and no row, so `stage_plan.py --stage 4 --check` reports the 75 stage-4 rows as unplanned until
WS-D4 fills it (a tool test pins this).

**Tests and verification** (2026-10-18, 16-core Apple Silicon, other agents building meanwhile).
New Rust tests pin the vocabulary: the packing of the indices and the 48-bit pid (`mt-core`), the
layouts of version 5, the fault operations, the 24-bit packed record with its unpacked origin and
`OutcomeSlot`'s whole record, the lease and scope reservations all or none, the lease and scope
records (`mt-ledger`), retirement with unchanged verdicts, footprint validity and kind bits, the
tag budget, `Recipient::Owner`, the interim `validate_result` and `validate_structured`, the
owner-bound structured handles (`mt-authority`), the sticky word (`mt-process`), the 19 rows
failing into their bodies, a packed failure's and a packed cancellation's 48-bit origin carried
by the `ORIGIN` slot to Smalltalk's `origin` under collector stress, and the allocation path's
dispatch (`mt-facilities`). On the final tree: `scripts/check.sh` green; the whole suite 676
tests — 667 passing, the 9 fault-injection tests skipped — under `manytalk test` and under
`manytalk test --parallel`, as on 04fccdd; the seed-7 `--filter Scheduler` checkpoint trace
identical to 04fccdd's; the image rebuilt at layout version 5, `manytalk verify` ok, and
`manytalk inspect` different from 04fccdd's only in the layout version (and the layout byte of
the flags) and in the counts the new classes add (309 classes, 2904 methods, 211 primitives used,
74 of 74 well-known classes); the stage-3 soak selection of `docs/maintain/conformance.md` over 100
parallel seeds (297 tests, 288 passing, 9 skipped; 86.7 s beside the collector-stress runs, a
199 MB peak), the fault-injection build's soak over 100 seeds (65 tests, all passing; 16.7 s), the
Rust rows, and the gate `--stage 3 --require-mode reference,parallel --require-soak 100` with all
98 rows of stages 1 to 3 (87 for stage 2); `MANYTALK_GC_STRESS` in debug builds over the suites
around the moved origin, at every allocation under the reference executor and at every third
under the parallel executor over seeds 1–3: `Conformance-Transfer`, `Conformance-Concurrency`,
`Conformance-Schemas`, `SchedulerTest`, `ConcurrencyFacilitiesTest` and `ExportProjectionTest`
(110 tests, 109 passing and the fault-injection one skipped, in 404 s and 435 s), the actor
endpoints' `Conformance-Actors` and `ActorTest` (66 tests, 65 passing and the fault-injection one
skipped, in 605 s and 630 s), and the fault-injection build's `ConformanceExhaustionTest`,
`ExportProjectionTest` and `SchedulerTest`, which publish packed records (44 tests, all passing,
in 150 s and 157 s); `manytalk lint corpus` (no finding) and `manytalk convert corpus` (nothing to
change).

## Implementation notes (WS-A6)

WS-A6 builds grants and borrows (B, N) in five slices on M4.0. Where the record left a choice or
the code showed it imprecise, the smallest choice the specification allows was taken; the
departures are listed per slice.

**Slice A6.1 (2026-10-18): the grant table, subtree grants, the slow path, acceptance and return.**

- *Lease indices are known before acceptance.* B.3 step 4 installs the grants and only then
  accepts the ledger records, while a grant and its record share one `LeaseIdx`. `Ledger::reserve`
  therefore takes the plan's lease slots out of the slab's free list at reservation
  (`Reservation::lease_idx(i)`): the tables install the grants under those indices, and
  `Ledger::accept_lease` fills the records in the same order afterwards, which cannot fail. A
  reservation dropped unaccepted hands the slots back. The slab and the holders' chain heads grow
  at reservation, never at acceptance or return. The map of the heads keeps room for twice the live
  and reserved leases (`HEADS_ROOM`): an entry that was removed holds its place until the map is
  tidied, which happens in place only while at most half of the room is in use, and the regrants of a
  sequential lending (B.7) remove and enter heads any number of times.
- *The holder chain is headed by the holder's pid*, which is known before acceptance (a fork's pid
  is drawn first, an invocation's is `base + i`), whereas a fork's `ChildIdx` exists only after its
  record is accepted. `Interpreter::return_all(Holder::Child(idx))` reads the pid from the child
  record, which lives until `settle_child` frees it, right after `return_all`;
  `Holder::Invocation` is resolved by an allocation-free sweep of the lease records until WS-F3's
  scope slab can answer `base_pid + position`. One atomic load (`Ledger::has_leases`) answers
  every settlement while no lease lives anywhere, so plans without requests take no lock.
- *A returned record is freed at once*, not when its holder settles (B.6): a stale index — the
  holder's `BorrowLease`, its context's lease list — reads as returned through the slot's next
  generation, so nothing needs the record afterwards, and `ledgerCounts` shows only live leases. A
  sequential-lending record (`LeaseRecord.sequential`, B.7) is kept `Returned` for the next grant
  (`Ledger::regrant_lease`, which advances its generation) and freed at the operation's end
  (`Ledger::free_lease`); the API lands now, its use with A6.4.
- *The return walks without a stack.* `Interpreter::return_lease` is one step of B.6 (the record
  `Returning`, then — while a lease delegated from it lives — `LeaseReturn::Wait`, else the grant
  removed under the tables' write lock and the record finished under the lease lock, its waiters
  and its parent's woken), each lock taken alone (D.1). `return_all` returns every lease of the
  holder descendant-first by repeatedly returning the leaf reached through first children; every
  step runs in a `NoAllocZone`, and the executor test below runs it under the debug allocator
  guard.
- *Store validation lands with the slow path* (B.4 step 5, listed under A6.2 in N): the verdict of
  a write admitted by a lease is never cached, and the barrier's slow path validates the stored
  reference with `Recipient::Owner(domain)` before the store (`Verdict::Lease`). Byte and word
  stores carry no reference. Primitives use `resolve_object`, whose `Resolution::ValidateStores`
  tells a bulk writer to validate each reference (`validate_store`); the tag-only `resolve`
  answers `OwnershipError` for a write under a lease, which it cannot validate. A6.2 moves the
  primitives' call sites to `resolve_object` with ranges.
- *Whole-region footprints are a footprint kind* (`FootprintKind::WholeRegion`), not a
  registration: in no registration list, never unregistered, valid while the region lives. (Since
  2026-12-27 a region has one record of it. Each `wholeRegionFootprint` makes a descriptor of its own, and
  made a record of its own before, which stayed as long as the region.)
- *The issuer's authority* is the owner's, the active turn's, or a lease of the issuer's context
  that contains the request and whose delegation permits it (B.8: `#readOnly` lends read-only,
  `#partition` lends disjoint exclusive parts of an exclusive lease or read-only ones); the
  delegating lease becomes the request's `parent`. A live grant that overlaps a request is
  compatible when both are read-only or when it is the request's parent lease or one of that
  lease's ancestors. Requests of one plan conflict when they overlap and one is exclusive
  (`InvalidFootprint`, §4.16.3) — read-only requests over one footprint may coexist. A lease's
  holder is suspended where a sub-lease it issued covers the subdivision (B.4 step 3). The shared
  storage manager's check reads the storage object, so it is the caller's (`GrantRequest.manager`).
  `mt_core::ErrorCategory` has no `InvalidArgument`; a request that is not a borrow is
  `InvalidFootprint` (allocation requests are C.1's).
- `unregister:` of a lent registration answers `BorrowConflict` (§4.13.5) and `retire_region`
  refuses a region a live grant names (G.3) from this slice on; the other structural refusals of
  C.8 are A6.2's. `AuthorityTables::lease` and `return_lease`, M1's stubs, are gone.
- *The checkpoints of a mandatory return* (I) are arrived at by settlement, which WS-F3 owns
  (`#leaseReturnBeforeAcceptance` during result assembly, `#leaseReturned` after settlement
  proper); `Interpreter::holds_leases(pid)` tells it whether the settling process holds any.
- *The API delivered to WS-F3* (B.3, B.6): `Interpreter::validate_borrows` (step 1, read lock),
  `reserve_borrows` (the tables' part of step 2; the ledger's is the caller's `Plan::leases`),
  `install_borrows` (step 4, the acceptance point, flushing the issuer's caches), `accept_borrows`
  (the records, once the holders' records exist) or `establish` for both when they do, answering
  a `GrantSet`; `return_lease` (an explicit return's step) and `return_all`. A child's
  `AuthorityContext.leases` starts from `GrantSet::of(pid)`.
- *Verification.* Rust tests: the lease slab (pre-assigned indices, descendant-first returns that
  wake the waiting parent, chain unlinking, the sequential record's re-grant), the grant table
  (exclusive and read-only subtree verdicts, validation order, plan overlaps, live conflicts,
  delegation with the lender's part suspended, overlap and containment), the barrier (lease reads
  cached, lease writes validated and never cached, the tag-only `resolve` refusing), and an
  executor test over the kernel image in which the owner's alias faults while a spawned process
  holds an exclusive lease, the holder's store of its own private Array is refused, settlement
  returns the lease and the owner reads the holder's write — also under collector stress at every
  allocation.

**Slice A6.2 (2026-10-18): range grants, range-aware resolution, structural refusals, coverage.**

- *Range grants* (B.2, B.4 step 4). A grant's range parts are indexed by their target's identity
  hash and confirmed by the target the grant holds (a root of the tables); each part raises its
  object's subdivision's `range_grants` count, which takes the whole subdivision off the cached
  path: every access to it, by anyone, is decided per object and slot and never cached
  (`Verdict::RangeChecked`). `AuthorityTables::verdict_at` takes the access's `SlotProbe` — the
  object, the logical indexed slots touched and whether named slots are touched (ranges cover
  indexed slots only) — and admits the holder of a range lease that contains every slot touched
  (unless a sub-lease it issued covers one), or else the subdivision's own verdict unless a range
  over a slot touched suspends the context (an exclusive range lent to another, a read-only range
  for a write). A bulk access is admitted only when its whole interval is. The barrier builds the
  probe on a miss only, from the physical index (the class's fixed fields are the named slots);
  a check by tag alone (`verdict`, `check`, `resolve`) refuses such a subdivision.
- *Range-aware resolution.* `resolve_object` decides a primitive's bulk access for the whole
  object, so the primitives that resolved a tag before a bulk access now resolve the object:
  `shallowCopy`, `ValueObject >> complete`, the `StringBuilder` primitives, the host operations'
  byte arguments, the graph reads of `authorize_graph_read`, `Error >> defaultAction`, the signal
  of an exception (a `Context` is stored into it: under a lease that is a `BoundaryViolation`, a
  `Context` never entering borrowed storage) and, in `mt-facilities`, the failure encoder's and the
  export projection's reads (one line each; WS-F's files). The tag-only `resolve` stays for code
  that has no object and refuses what it cannot decide.
- *Structural refusals* (C.8, §4.13.4). While a live grant covers some of an object's storage, a
  structural operation on it answers `BorrowConflict` before any effect to the owner and to a
  holder of a lease over it (a holder has no structural authority, §4.22.10) and `OwnershipError`
  to anyone else: `basicResize:`, `ValueObject >> complete` (completion relabels the storage as a
  value), `registerRangeOf:from:length:` and `registerDisjointRanges:` over a lent object,
  `registerSubregionContaining:` of a lent member; `unregister:` of a registration a live lease
  depends on (A6.1); `TransferUnit define:` of a region a live grant covers (`AuthorityTables::seal`;
  the primitive in `mt-facilities` signals it, a minimal change there).
- *Coverage of the structured validations* (B.4). `validate_result` admits, besides the
  invoker's own domain, an identity object some of whose storage a live grant the invoker holds
  covers (a subtree containing its subdivision, or a range of it) and stops the walk there, as for
  the invoker's own objects; WS-A8 adds the fresh-storage ancestry. `validate_structured` admits a
  reference whose storage lies in a footprint of the plan's coverage — a subregion or whole region
  containing its subdivision, a range whose object the entry's `target` confirms by identity, a
  union's parts (a union of ranges over several objects is passed as one entry per part) — and
  stops the walk. `Recipient::Owner` is unchanged: M4.0 gave it its final verdict.
- *Resolving a plan's footprints* for WS-F3: `Interpreter::footprint_coverage(heap, descriptor)`
  answers the footprint id, the region the descriptor's `REGION` names (so the issuer's authority
  is checked before validity, G.3) and the coverage. A coverage holds oops: a caller resolves its
  requests after the operation's last allocation before acceptance, or traces them
  (`GrantRequest::trace`); installed grants are roots of the tables.
- *Verification.* Rust tests: range verdicts per slot for owner and holder, a bulk access over a
  lent slot refused, identity confirmation against an object of the same hash, the cached path
  restored at return, a range lent on from a subtree lease (grant table); slot, byte and
  whole-object accesses through the barrier (barrier); `validate_result` through a borrowed
  subregion and a borrowed range, `validate_structured` through every footprint kind (boundary);
  and an executor test over the kernel image — an owner process lends a range of its Array while
  it waits at a checkpoint, then reaches the other slots and objects but not the lent ones, sees
  every structural operation refused with `BorrowConflict`, and reads the holder's write once the
  holder, which reached the lent slots only and could neither resize nor store its own private
  Array, has settled — also under collector stress at every allocation.

**Slice A6.3 (2026-10-18): shared-storage borrows.**

- *The footprint* (B.5, J). `SharedStorageControl >> footprint` answers, to the control's
  principal only (`OwnershipError`), a fresh read-only `FootprintDescriptor` of kind
  `#sharedStorage` whose `target` is a read-only `SharedReference` to the storage — the storage
  object itself is never answered (§4.14.1) — and whose `region` is nil; its record
  (`FootprintKind::SharedStorage`, by the storage's identity hash, filed under the shared
  region) is no registration. `RegionControl >> wholeRegionFootprint` answers the owner's `#region`
  descriptor (A6.1's `FootprintKind::WholeRegion`). `FootprintDescriptor` gains `isWholeRegion`
  and `isSharedStorage` (corpus choices). `Interpreter::footprint_coverage` resolves a
  shared-storage descriptor to `Coverage::SharedCells` with the storage's manager pid
  (`FootprintCoverage::manager`), from which a caller sets `GrantRequest::manager`.
- *Acceptance inside a world stop* (B.3). `Interpreter::install_borrows` now takes the issuing
  process and the heap: when a request covers shared cells it roots the requests' oops in the
  interpreter's scratch holder, stops the world, re-reads them, installs the grants and sets the
  marks — `readonly_count + 1` for a read-only grant; `EXCLUSIVE_ACTIVE` and every orec
  `Granted(lease slot)` for an exclusive one, the highest version replaced kept in the grant
  (`Grant::saved_version`, not in the ledger record as B.2 sketched: the return reads the grant it
  removes) — and then lets the world go. Requests without shared cells take no stop.
- *Return without a stop* (B.6). The return restores the marks after removing the grant:
  `readonly_count - 1`, or every orec `Unlocked(saved_version + 1)` and then `EXCLUSIVE_ACTIVE`
  cleared, by compare-exchange on `STATE`. The settlement that runs `return_all` receives no heap,
  so the interpreter keeps the session's `SharedHeap` (`Interpreter::shared_heap`, never used to
  allocate) for these writes.
- *The shared primitives* (`mt-facilities`, a minimal change in WS-F's file). `sharedAt` and
  `sharedAtPut` ask the tables only when `STATE` records a grant
  (`AuthorityTables::shared_access`): an exclusive grant admits its holder alone — a holder of a
  read-only sub-lease of it to read, the exclusive holder's own writes suspended while it lends
  read-only — and refuses everyone else, the manager included; read-only grants admit every reader
  and no writer; a refusal is `OwnershipError` before any cell is touched (§4.15.6). The holder of
  an exclusive grant writes in place (`write_granted_cell`): its cell's orec stays `Granted`.
- *Verification.* Rust tests: the marks and their restoration with growing versions (shared),
  the manager-only issue, the exclusive holder alone, a read-only sub-lease, coexisting
  read-only grants and the storage as a root (grant table), and an executor test over the kernel
  image in which a manager lends its storage exclusively, its own reference reaches no cell while
  the holder writes and reads one, and after the holder's settlement the manager reads the write
  and writes again — also under collector stress at every allocation. `BorrowTest` (4 tests): the
  two footprints, their crossing of a boundary, and the lease handles made by acceptance only.

**Slice A6.4 (2026-10-18): plans with requests, disjoint plans, sequential lending, delegation,
the lease primitives.**

- *Plans resolved for their operation* (B.1, B.7). `Interpreter::resolve_borrows(heap, issuer,
  borrowing, assignment, holder)` reads a plan's `BorrowRequest`s by position, resolves their
  descriptors and applies B.7's table for `BorrowAssignment::Fork`, `ForkAll(n)` or
  `Collection(n)`: `#single` exclusive for one child or position only (`InvalidFootprint`
  otherwise), read-only to every one — one grant per position, which the lease capacity bounds:
  a read-only footprint lent to a collection of more positions than `--ledger-leases` is
  `ResourceExhausted` at its reservation (a question for the administrator below) —; `#each`
  footprint *i* to position *i*, as many as there are, never for a single fork (`InvalidArgument`);
  `#sequential` for a collection only, at most once. Then the whole plan, the sequential request
  included, is validated at once in §4.15.3's order: overlapping exclusive footprints of a disjoint
  plan are `InvalidFootprint` before any child (§4.16.3, F-34.3-023's runtime half). It answers a
  `BorrowPlan` (the grants with their holder positions and request indices; `leases()` for the
  plan's reservation). `BorrowRefusal` distinguishes `InvalidArgument`, `InvalidFootprint` and the
  tables' refusals.
- *Delegation* (B.8) is the tables' (A6.1): a request a holder issues from its own lease takes
  that lease as parent; the slice exercises it end to end.
- *Sequential lending* (B.7, §4.16.4). `admit_sequential` fills the operation's one record
  `Returned` — under its parent, in no holder's chain — and flushes the issuer's caches;
  `grant_sequential` re-grants it to the invocation about to start under the slot's next
  generation (a predecessor's handle reads as returned) and installs the grant against the
  issuer's authority as admitted; the probe `(BeforeCompoundAcceptance, Application,
  LeaseGrant)` precedes it, and a grant asked for while the predecessor's lives is refused (§4.7:
  never two at once); the invocation's settlement returns it through `return_all`, which keeps the
  record; `end_sequential` frees it. `#leaseGranted` is the invocation's to arrive at (WS-F3).
- *The lease handles* (A.2, J). `Interpreter::new_borrow_lease` makes a `BorrowLease` (WS-F3.6
  puts them into `ChildAuthority`). `leaseReturn` is the explicit return of B.6: the holder only;
  while a lease delegated from it lives it parks on `WaitReason::Lease` with the cancellation mask
  raised for the wait (lowered when the re-executed send resumes it), so cancellation cannot
  abandon it (§4.16.1); then the handle reads as returned, the holder's lease list shrinks, its
  caches are flushed; `#leaseReturnBeforeAcceptance` and `#leaseReturned` are arrived at, and a
  second return is a no-op. `leaseState` answers `isReturned` and `footprint` (the allocation
  lease's `destination` and `remainingRedelegationDepth` are WS-A8's).
- *Inspection and diagnostics* (K). `OwnedRegion >> grants` lists, to the owner, the ordinary
  grants it lends from the region — not what a holder lends on, which is the holder's (§4.16.7's
  ordinary treatment); `RuntimeDiagnostics leases` lists every live lease as `{ kind. class.
  state. holderPid. depth. coverage }`; `ledgerCounts` appends `{ leases. leasesCapacity. scopes.
  aggregatesCapacity. temporaryFootprints }` (J), `scopes` and `temporaryFootprints` 0 until
  WS-F3's and WS-A8's slabs count them. `SchedulerTest` and the executor's diagnostics test check
  the fifteen elements (a one-line change in each).
- *The corpus* (B.1). `CapturePlan` keeps its three Array fields and gains `requestKey`, its
  requests in plan order as a chain of `Association` values: plans holding equal requests are
  equal (ADR-013 open question 3). `BorrowRequest` gains a fifth field, `key` — the descriptor, or
  the footprints of an `exclusiveEach:` as such a chain — because the Array an `exclusiveEach:`
  holds is an identity object, which would make equal requests unequal (`mt_core::layout::
  borrow_request::KEY`, a layout addition the resolver does not read). `CapturePlanBuilder`
  gains `exclusive:`, `readOnly:`, `exclusiveEach:`, `sequential:`, `borrow:`, `allocate:into:`,
  `allocate:fromLease:` and `request:`; `CapturePlan >> asStructuredPlanFor:` checks the
  assignments an operation takes (`#fork`, `#forkAll`, `#collection`) for the façades WS-F3
  owns.
- *Verification.* Rust tests: the sequential record filled returned, re-granted, kept and freed
  (ledger); an executor test resolving three plans — `exclusiveEach:` by position and size,
  overlapping footprints refused before any child, `sequential:` only for a collection — and
  lending one subregion sequentially to two invocations through one record; an executor test in
  which H's explicit return of its `#partition` lease parks, masked, until G — to whom H lent it
  on — settles, with a stranger refused, a second return a no-op, and the owner's inspection and
  the diagnostics listing the grants meanwhile. `BorrowTest` gains four tests: request values,
  plans holding equal requests, structured assignments, grants and diagnostics.

**Slice A6.5 (2026-10-18): H3 across workers, borrowed bindings, the hand-over notes.**

- *H3 under the parallel executor* (ADR-015 §6's leg for borrows). `mt-interp`'s executor test
  `borrows_hand_storage_over_between_workers_word_by_word` lends eight subregions exclusively in
  one acceptance (a disjoint plan) to eight holders running in a pool of four workers, each
  rewriting its Array word by word under its lease (6464 stores, every one through the slow
  path); their settlements return the leases on whichever worker settles them, and the owner
  then reads every word — also under collector stress (a collection at every third allocation of
  each worker). The test thread waits for a process to park inside the executor, so it answers
  the other workers' world stops. ADR-002 and ADR-015 record the slow path and the hand-over in
  their implementation notes.
- *One lock at a time.* The diagnostics primitives (`leasesSnapshot`, `regionGrants`) now read
  the grants under the tables' lock and the lease records under the ledger's afterwards, as the
  acceptance and return paths do. D.1 would allow the ledger's lock under the tables'; no WS-A6
  path needs it, and none takes the tables' lock under a ledger lock.
- *Borrowed bindings* (B.9; WS-D4's question to WS-A6 and WS-F3.6). A borrowing entry that names
  a lexical cell — a Symbol in the borrowing facet (F-34.3-040's form), or a `BorrowRequest`
  whose footprint is a Symbol or an `exclusiveEach:` Array holding one — is `InvalidCapture`
  before acceptance: `CapturePlan >> asStructuredPlanFor:` signals it, and
  `Interpreter::resolve_borrows` answers `BorrowRefusal::InvalidCapture`. Any other entry that is
  not a request stays `InvalidArgument`.
- *Requests are plans* (ADR-013 §2, B.1). `BorrowRequest >> asCapturePlan` answers the
  one-element plan, so `under:` takes a request and `,` composes one
  (`#(box) asCapturePlan , (BorrowRequest exclusive: footprint)`). `AllocationRequest >>
  asCapturePlan` is C.1's (WS-A8).
- *The checkpoints of a return* (I; WS-D4's question to WS-A6 and WS-F3). The explicit
  `BorrowLease >> return` arrives at `#leaseReturnBeforeAcceptance` and `#leaseReturned` once per
  lease it returns, under the returning holder's name. The mandatory return is one walk inside
  settlement's `NoAllocZone` (`return_all`), where no process can hold at a checkpoint, so WS-A6
  proposes that settlement (WS-F3) arrive at each of the two once per settling child that holds
  a lease (`Interpreter::holds_leases`) — `#leaseReturnBeforeAcceptance` during result assembly,
  `#leaseReturned` after settlement proper —, under the child's name. Every invocation of a
  sequential lending then passes `#leaseReturned` before the next `#leaseGranted`, since
  `grant_sequential` refuses while the predecessor's grant lives (B.7, F-34.3-024).
- *Verification of every slice* (A6.1–A6.5): `scripts/check.sh`; the whole suite under both
  executors with equal counts; `BorrowTest`, `CapturePlanTest` and `SchedulerTest` under
  `MANYTALK_GC_STRESS=1` in a debug build under both executors and over parallel seeds 1..100;
  the seed-7 Scheduler checkpoint trace unchanged. With a collection at every allocation in a
  debug build, a test takes up to about 35 s under the parallel executor's 15 workers on a loaded
  machine, beyond the 10 s that `manytalk test` allows a parallel test by default, so those runs
  pass `--timeout 600`. No stage-4 skeleton of WS-D4 waits for WS-A6 alone (each needs WS-F3.6
  too), so none is unskipped.

**Questions for the administrator (WS-A6).**

1. *A read-only footprint lent to a collection* (B.7) takes one grant and one ledger record per
   position, so a collection wider than the lease capacity (`--ledger-leases`, 16384 by default)
   is `ResourceExhausted` at its reservation although its read-only grants never conflict. One
   grant held by the operation's pid block (`base .. base + n`) would cost one record at any width,
   but it changes B.2's holder (one pid) and the holder chains (keyed by pid). Keep one grant per
   position, or add the block grant in round 2 together with WS-F3's scope slab?
2. *A returned lease record is freed at its return* (A6.1 above), not at its holder's settlement
   as B.6 describes: a stale handle reads as returned through the slot's next generation, and
   `ledgerCounts` counts live leases only. Confirm, or keep returned records until settlement?

## Implementation notes (WS-A8)

WS-A8 builds allocation leases (C, N) in four slices on A6.2. Where the record left a choice or
the code showed it imprecise, the smallest choice the specification allows was taken; the
departures are listed per slice.

**Slice A8.1 (2026-10-18): leases, fresh storage and the primitive-fill audit.**

- *An allocation lease in the tables* (`mt_authority::fresh`) is a record — fresh subdivision,
  destination, holder, accepted depth, the lease carrying its tree's quota, parent —
  (`AllocationLeaseRecord`) beside a grant in WS-A6's table: kind `Allocation`, coverage
  `Coverage::Fresh(subdivision)`, no footprint (`NO_FOOTPRINT`, an id never issued). The grant
  machinery therefore serves both kinds unchanged: a region a lease names neither retires nor
  becomes a transfer unit (`region_has_grants`, C.8), a structural operation on a fresh object
  answers `BorrowConflict` to its owner and to the holder, which has no structural authority
  (`storage_is_lent`), a whole-region borrow that would overlap a live lease is refused
  (`compatible_with_live`), and `validate_result` sees the invoker's leases through
  `grants_held_by`.
- *Acceptance* (B.3, C.1). `validate_allocations` checks, in order, the destination's
  eligibility and the issuer's authority, a redelegation's source lease and depth, and the growth
  against whole-region grants, live and in the same plan; `reserve_allocations` secures a tag
  credit per lease and the tables' capacity; `install_allocations` creates each fresh subdivision
  from its credit — under the destination's root, or under the source's fresh subdivision — and
  allocates nothing (the Rust tests install under the debug guard). Categories the record does
  not name: an unknown or ineligible destination (shared, escrowed, discarded, runtime) is
  `OwnershipError`, since the issuer holds no allocation authority over it (§4.21.2); a sealed one
  `RegionSealed` — which J does not list for `scopeFork` and `collectionRun` (WS-D4's question);
  a live whole-region grant `BorrowConflict`, a whole-region borrow of the same plan
  `InvalidFootprint` (the plan-internal category of §4.16.3); a depth above 255 (the ledger's
  byte) `InvalidArgument`. Names, unique within a plan (`InvalidArgument`), are the caller's
  check: the tables hold no oops. The interpreter's `install_plan` is a whole plan's acceptance
  point: under one write lock the allocation requests are validated once more, the borrows
  installed (`install_grants`, which validates them once more) and then the leases, so a plan is
  established all or none; a refusal hands the tag credits back. The reservation's lease indices
  take the borrows first, then the allocation requests, and `accept_allocations` fills their
  ledger records after `accept_borrows`.
- *The fresh arm* (B.4 step 2) is a three-line hook in WS-A6's `subtree_verdict`, before the
  ownership rules: the nearest live `Fresh` subdivision admits its lease's holder — a lease
  verdict of the destination's domain, so its writes are validated (step 5) — and refuses
  everyone else; one map lookup while no lease lives. A lease ends in `remove_grant` (C.4): its
  record leaves, the walk passes its fresh subdivision. Nothing is re-parented or relabelled.
- *Selection* (C.2). `allocationDomainSelect` takes an `AllocationLease` for its designated
  holder while it lives and signals `OwnershipError` (another process, a returned lease) or
  `RegionSealed` itself; the lease branch of `alloc_tag` answers the fresh tag in one branch (the
  quota charge is A8.3's). `Interpreter::allocation_lease_handle` materialises the handle
  (`Tag::RUNTIME`, the ledger record's root); WS-F3.6 calls it for a `ChildAuthority`.
- *Runtime objects in the home region* (C.2) through `Interpreter::runtime_tag`, which is
  WS-A7's `home_tag` hook: closures, the exceptions the runtime signals, the `Message` and
  arguments of `doesNotUnderstand:`, capture templates, the descriptor and handle of `OwnedRegion
  create`, the results of `registerDisjointRanges:` and `registeredFootprints` and the parts of
  `registerSubregionContaining:` and `unionOf:` (so that a registration under a lease cannot fail
  after its effect), the `TransferUnit define:` and `TransferResult root:unit:` descriptors
  (`mt-facilities`, one line each), and values the runtime completes at once (byte values, large
  integers, `fromFields:`). As C.2 says, this holds under any selection, an `OwnedRegion
  allocateDuring:` included; no test of earlier stages depended on it. **Departure**: every
  *exception* the program instantiates while a lease is selected also takes the home region
  (`Interpreter::instance_tag`, used by `basicNew` and `basicNew:`; `instance_target` since slice
  WS-RG). Signalling records the
  signalling `Context` in the exception (§19.11.1), which WS-A6's `exceptionSignal` refuses for
  storage under a lease (a `Context` never enters the destination's graph), so an exception
  created inside `allocateDuring:` could not otherwise be signalled; an exception holds
  process-private state exactly as the runtime's own do, which is C.2's reason.
- *Completion in one's own fresh storage*. WS-A6's C.8 refuses `complete` of storage a live grant
  covers, and fresh storage is covered by its lease's grant, so a value constructed under a lease
  (`Association key:value:` inside `allocateDuring:`) could not complete. The lease's holder
  completes such storage like any value (`completes_in_own_fresh_storage`; §4.21.4: the binding
  "does not change value-construction semantics") unless a range of the object is lent (a
  temporary footprint's borrow, §4.23.7); everyone else still meets C.8.
- *The fill audit* (C.3). Every primitive that allocates with the current allocation tag and
  stores references with the trusted accessors was classified:

  | Primitives | What the fill stores | Disposition |
  |---|---|---|
  | `shallowCopy` | the receiver's slots | each reference validated (`Interpreter::fill_slot`) |
  | `copy_array` (`Behavior` names, a safe callable's capture names, `SystemDictionary keys`), `methodPragmas` | Symbols, completed `Association`s | validated (they pass) |
  | `doesNotUnderstand:`, capture templates, `OwnedRegion create`, registration results and parts, transfer descriptors, `fromFields:`, large integers, byte values | arguments, captured values, descriptors, fields | moved to the home region (above) |
  | diagnostics rows (`processesSnapshot`, `actorsSnapshot`, wait chains, `ledgerCounts`) | SmallIntegers, Symbols | safe: no identity reference |
  | `StringBuilder` growth | bytes | safe: no reference |
  | `Future` outcome and description materialisation, the failure encoder, export projections (`mt-facilities`) | results admissible for repeated sharing, encoder values, Symbols | safe: `Recipient::Owner` admits whatever repeated sharing admits |
  | the cancellation descriptions of settlement (`executor.rs`, `actors.rs`) | `nil`, SmallIntegers | safe; any fault falls back to the packed record |

  A refused fill ends the primitive with `VmError::FillRefused`, which the send signals as
  `BoundaryViolation` (`Interpreter::primitive_error`: receiver and arguments dropped, the
  resumption value the send's value; an error after the primitive pushed frames stays fatal) —
  the path A8.3 extends to allocation faults. Bytes that are no UTF-8 take it as well (2026-12-27):
  where a primitive is to make a String or a Symbol of them, `Interpreter::new_byte_value` and
  `intern` answer `VmError::NotText`, and the send signals `ValueConstructionError`, as `complete`
  does for the object that holds them (§1.9.1).
- *Verification.* Rust tests: fresh verdicts for the holder, the owner, a sibling and a stranger,
  consolidation into the region at removal, the acceptance's refusals in order, whole-region
  grants live and in the plan, a turn issuing into its actor's region, the tag credit spent per
  lease, a fresh grant holding no oops (`mt-authority`); an executor test over the kernel image
  (`mt-interp/tests/allocation_leases.rs`, also under collector stress at every allocation) in
  which an owner lends a slot and grants a lease into its region in one plan, and the holder —
  fifteen checks — allocates fresh objects, constructors and their internal storage included, keeps
  its other allocations and its closures in its home region, has a child-private reference
  refused by a bytecode store, a constructor and `shallowCopy`, completes a value, sends
  `doesNotUnderstand:`, signals an `Error`, creates a safe callable, a region, registrations and
  a transfer unit inside `allocateDuring:`, installs a fresh node into the lent slot; the owner
  is excluded from the fresh storage while the lease lives and reads the installed graph after
  the settlement returned both leases. `AllocationLeaseTest` (`Kernel-Tests`) covers the request
  values and the refusal of anything but a control or a lease as an allocation domain.

**Slice A8.2 (2026-10-18): redelegation, consolidation, the explicit return and the ancestry
walk.**

- *Redelegation* (C.1, §4.22.2–4.22.4) is the `fromLease:` arm of `validate_allocations`: the
  source must live and be held by the issuer, in its context (`OwnershipError` otherwise — a
  copied or retained handle grants nothing, F-34.3-160); the default depth is the source's less
  one, and a depth-0 source or a larger request is `DepthExceeded` before acceptance (the corpus
  signals `AllocationDelegationDepthExceeded`, never memory exhaustion; §4.22.12.4); a quota on a
  redelegation is `InvalidArgument`, the tree's quota being the owner's (§4.22.2). The destination
  is inherited, the fresh subdivision hangs under the source's, and the ledger record, issued by
  `Issuer::Lease(source)`, is the source's child in the lease tree, so returns are
  descendant-first. Siblings do not decrease a depth (F-34.3-140).
- *Consolidation* needed no code beyond A8.1's removal: the Rust tests and an executor scenario
  walk a tree of depth 2 — the issuer excluded from a live descendant's storage, a descendant from
  its issuer's, siblings from each other; a returned descendant's storage reachable by its issuer
  but not by the owner; everything the owner's after the outermost return (F-34.3-161 to
  F-34.3-165). Nothing is re-parented; every fresh subdivision stays where its acceptance put it.
- *The ancestry walk of `validate_result`* needed none either: the allocation grant the invoker
  holds covers its fresh subdivision and everything beneath it (WS-A6's `covers_sub`), and its
  descendants' fresh subdivisions hang beneath it, so a builder at any depth receives the nodes
  its descendants built, live or consolidated (§4.22.7, §11.4); the executor scenario checks the
  builder, the owner and a stranger against a grandchild's node.
- *The explicit return and the lease's state* (`leaseReturn`, `leaseState`, B.6, C.5) for an
  `AllocationLease`; the primitives dispatch on the receiver's class and leave the `BorrowLease`
  halves to WS-A6. The holder only (`OwnershipError`); `BorrowConflict` while the lease is
  selected as the allocation domain. The return arrives at `#leaseReturnBeforeAcceptance` as it
  begins and at `#leaseReturned` after it; while a lease issued beneath it lives it parks on
  `WaitReason::Lease` of the returning lease (registered with `push_lease_waiter`, woken by the
  last sub-lease's return). **Cancellation is masked from the moment the return begins until it
  ends** (§4.16.1): the execution that moves the record to `Returning` raises the mask, and the
  one that completes the return — a re-executed send finds the record `Returning` — lowers it; a
  request arriving meanwhile wakes the process, is not delivered, and is delivered once the
  return has ended. The holder's caches are flushed, the lease leaves its context, and the handle
  reads returned (`LEASE` nil, `STATE` `#returned`); a second return is a no-op. `isReturned`
  answers whether the grant is gone — a `Returning` lease has not returned yet —, and a returned
  lease has no remaining depth to answer (`OwnershipError`: "a live allocation lease provides",
  §4.22.12.3).
- *WS-D4's questions* (stage4-plan, "Implementation notes (WS-D4)"): an ineligible destination
  is `OwnershipError`, growth refused by a live grant `BorrowConflict`, a sealed destination
  `RegionSealed`, a duplicate name `InvalidArgument` (the caller's check: the tables hold no
  names) — as WS-D4 assumed; the others are answered with A8.3 and A8.4.
- *Verification.* Rust tests: redelegation's depth, holder and quota rules and the
  consolidation of a tree of depth 2 (`mt-authority`), an allocation lease tree's depths and its
  leaf-first return (`mt-ledger`); executor scenarios, each also under collector stress at every
  allocation: the consolidation chain owner → builder → grandchild with the result check; an
  explicit return that waits for a descendant's lease, masked against a cancellation requested
  meanwhile, whose `ensure:` block finds the lease returned before the cancellation is delivered;
  a copied handle unusable by another process, and the holder's inspection, `BorrowConflict`
  while selected, explicit return, faulting alias and second return.

**Slice A8.3 (2026-10-18): quotas and exhaustion as an exception.**

- *The quota* (C.6). The counter is the root lease's ledger record's `quota_words` (M4.0); every
  lease of a tree records the root as its quota lease (`Ledger::set_lease_quota` at acceptance),
  and a selection carries it (`Selection.quota`, a field added to WS-A6's context), so an
  unquoted allocation pays one branch. The charge is made in `Interpreter::alloc`, where the size
  is known — `alloc_tag` cannot know it —, for a request that carries the selected lease's fresh
  tag (`alloc_under_lease`): the object's header and body words (`Ledger::charge_quota`, one lock
  of the lease table, check and subtract in one atomic step). **A refused allocation charges
  nothing** (WS-D4's question): the counter is not touched when it cannot cover a request, and a
  charge the heap then refuses is refunded. So is the charge of a primitive that allocates and is
  refused after that, since it answers no object (`Interpreter::refund_refused`; in 0.10.0): a
  `shallowCopy` whose fill refuses a reference or whose read of a shared receiver meets a fault, and
  a `StringBuilder`'s larger buffer that the builder may not hold. Inside an attempt the record of
  its charges loses the words too (`QuotaCharges::take_back`), so that a discard does not credit
  them twice. What a method written in Smalltalk allocated before it was refused stays charged:
  each object was made (`deepCopy`, `copyFrom:to:`). The lock per quoted allocation is the simplest
  counter M4.0's record admits; a tree with many parallel invocations contending on it would
  move the counter beside the tables' read lock — taken only if a measurement asks for it.
  Values the runtime completes at once and the objects it creates for the execution are never
  charged: they take the home region's tag (A8.1).
- *Exhaustion is an exception* (C.6, §27.6.1). `AllocFault` gains `HeapExhausted`, the heap's
  refusal of a lease allocation (out of memory, a length beyond the heap's limit, an injected
  failure; a missing class stays the fatal error it is). `Interpreter::primitive_error` signals
  every `AllocFault` at the send as `ResourceExhausted` — receiver and arguments dropped, the
  resumption value the send's value — so every primitive's allocation fault, M4.0's call sites
  included, reaches the send through `?` and the allocating process unwinds and settles as for
  any failure. The allocations outside primitives are the runtime's own (closures, contexts,
  signalled exceptions, settlement's descriptions with their fallback), which take the home
  region and are never a lease's, so the instruction loop needs no such path; an allocation the
  runtime needs for itself stays fatal (D.6). **The reserved
  instance** (§27.6.5) is `Process.reserved_exhaustion` (a field added to `mt-process`, traced
  with the process): allocated in the home region when the process selects a lease, signalled
  with `signal_existing` — no allocation of the exception — when the heap refuses, and
  replenished at the next selection or after the next successful lease allocation (the new object
  rooted meanwhile). Signalling still materialises the signalling `Context`, so a heap that cannot
  hold even that ends the process through D.6; a refused large request, the common case, leaves
  room for it. A quota failure leaves the heap free and allocates its exception in the home
  region.
- *Resolving a corpus request* for WS-F3.6: `Interpreter::resolve_allocation_request` reads an
  `AllocationRequest` by position (B.1) into the tables' request — a destination from its
  `RegionDescriptor`, a source lease from its handle, the depth and the quota — and its name; a
  malformed one is `InvalidArgument`, a source whose holder returned it `OwnershipError`.
- *Verification.* Rust tests: one counter for a tree, a charge it cannot cover taking nothing, a
  refund (`mt-ledger`); executor scenarios, each also under collector stress: a request built in
  Smalltalk with `withQuota: 100` and resolved for the acceptance, a builder and a grandchild under
  a redelegated lease charging the one counter (68, then 36 words left), refused allocations
  caught as `ResourceExhausted` and charging nothing, allocations outside the lease uncharged; a
  heap refusal under an unquoted lease signalling exactly the instance reserved at selection, a
  second refusal a fresh one, and the same request outside a lease ending the process as before.

**Slice A8.4 (2026-10-18): temporary footprints, row 5's probe and its Rust companion.**

- *Temporary footprints* (C.7, §4.23) are range footprint records of the destination region —
  over the object's identity hash, layout version 0 — listed by their lease's record and mapped
  to it, in no registration list; `unregister:` refuses them (`InvalidFootprint`).
  Establishment (`check_temporaries`, `establish_temporaries`) needs the holder of a live lease
  (`OwnershipError`), an object of the lease's *current* fresh storage — the nearest live `Fresh`
  ancestor of its subdivision is the lease, so storage consolidated from returned descendants
  counts and a live descendant's does not (§4.23.3) —, pairwise disjoint slots and no live grant
  over one of them (`BorrowConflict`). An object outside the fresh storage is `InvalidFootprint`
  (WS-D4 accepted either category). The primitive checks the specifications against the object's
  layout, runs row 1's hook at `(BeforeCompoundAcceptance, Admission | Application,
  TemporaryFootprint)`, allocates the descriptors and the answer, and only then establishes under
  the write lock, all or none; the descriptors are read-only and their hidden `LEASE` slot holds
  the packed lease index (M4.0's layout).
- *Named slots* (§4.23.3 "ordinary managed reference slots"; WS-D4's question):
  `temporarySlotsOf:indices:` takes 1-based named-slot positions — the `instVarAt:` index — and
  answers `#slot` descriptors (`first` the index, `length` 1); indexed slots stay
  `temporaryDisjointRangesOf:specifications:`'s. A range's slot numbers gain a named space, named
  slot k being `NAMED_SLOTS` (2³¹) + k, through two one-line hooks in WS-A6's code: the barrier's
  probe numbers a named slot so (it was `(0, 0, named)`, which no range covered), and
  `range_overlaps` lets an access to the whole object overlap every named range, so a builder's
  bulk access to a node one of whose slots is lent is suspended. Indexed ranges never reach the
  named space, so WS-A6's verdicts are unchanged wherever no named range exists.
- *Lending them* is WS-A6's borrow machinery with one hook in `issuer_authority`: the holder of
  an allocation lease lends the temporary footprints it issued, exclusively or read-only, the
  borrows becoming children of the allocation lease in the lease tree, so it returns only after
  them (§4.23.6 steps 2–3). The builder is suspended on the lent slots through every alias and
  keeps the rest (B.4 step 4, F-34.3-136); the destination's owner, though it owns the region,
  cannot lend them while the lease lives (`BorrowConflict` against the allocation grant), and
  afterwards they are invalid.
- *Release and invalidation* (§4.23.6): `release` by the holder of the issuing lease
  (`OwnershipError` otherwise), refused while lent (`BorrowConflict`) and for a registration or an
  invalid footprint (`InvalidFootprint`); the lease's end, inside the return's settlement zone,
  invalidates and frees each of its temporaries, their ids answering invalid — nothing migrates to
  an ancestor (F-34.3-137). `FootprintDescriptor >> isTemporary` reads the hidden `LEASE` slot
  (`basicAt: 2`; no new primitive), `isSlot` the kind; `ledgerCounts`' fifteenth element counts the
  live temporary footprints, which WS-D4's tests read.
- *Row 5's probe* (D.4) is `(DuringNestedLeaseReturn, Admission, LeaseReturn)` at each step of
  WS-A6's `return_lease_tree`, through the governor-only `mt_ledger::check` — the ledger's attempt
  log would allocate inside the settlement zone. Its Rust companion,
  `mt-conformance::lease_rows::nested_return_allocates_nothing`
  (`crates/mt-conformance/tests/lease_rows.rs`), builds a lease tree of depth 2 with a temporary
  footprint lent beneath its root and returns it through `Interpreter::return_all` under the
  debug allocator guard: every lease returns descendant-first, the temporaries are freed, every
  fresh subdivision consolidates into the region; with the `fault-injection` feature the governor
  fires and changes nothing. The test was checked to fail on an allocation planted in the walk.
  `tools/stage_plan.py` admits `mt-conformance::` tests on `rust-harness` rows only, so listing it
  beside the `fault-injection` row is round 2's (WS-D4's note).
- *Plans* (B.1, C.1): `AllocationRequest >> asCapturePlan` (left to WS-A8 by WS-A6) answers the
  one-element plan, and `CapturePlan >> asStructuredPlanFor:` refuses an allocation entry that is
  not an `AllocationRequest` and duplicate lease names (`InvalidArgument`, before any effect).
- *The merge of WS-A6's A6.3–A6.5* (29d7707, between A8.3 and A8.4) brought WS-A6's own
  `leaseReturn` and `leaseState` for both lease kinds, equivalent to A8.2's for an allocation
  lease — the holder only, `BorrowConflict` while selected, the mask raised across the wait (the
  re-executed send lowers it from `last_wait`, where A8.2 read the record's `Returning` state),
  the handle marked returned and the holder's caches flushed. WS-A6's is kept; WS-A8's
  `leaseState` now answers `destination` and `remainingRedelegationDepth` only, and A8.2's
  executor scenarios pass unchanged on the merged primitive.
- *Verification.* Rust tests: establishment all or none over own and consolidated fresh storage
  and refused elsewhere, invalidation and freeing at the lease's end, a lent range and a lent named
  slot suspending the builder there only and admitting each borrower to its own slots, release
  refused while lent or for another process (`mt-authority`); an executor scenario, also under
  collector stress at every allocation: bad batches establishing nothing (`ledgerCounts`
  unchanged), ranges and named slots established, one range lent by the builder to a worker
  through the acceptance API, the builder's alias faulting there and writing elsewhere, a lent
  descriptor unreleasable and an unused one released, the worker confined to its range, its writes
  read back after its settlement, nothing left after the builder's; the Rust companion of row 5,
  with and without the `fault-injection` feature; `AllocationLeaseTest` (`asCapturePlan`, plan
  names, a registration that is no temporary footprint).

**The merge of main's 12b2e57 (WS-A7, WS-F3's F3.1–F3.3; after A8.4).** `home_tag` is WS-A7's
hook on WS-A8's allocation path: `runtime_tag` delegates to it, so the objects the runtime creates
under a selected lease (C.2) — closures, exceptions, handles, the reserved `ResourceExhausted` of
A8.3 — create a child's lazy home region at the first need, from its admission's tag credit; a
spent budget for a process without a credit (`AllocFault::TagSpaceExhausted`) reaches the send
as every `AllocFault` does, as `ResourceExhausted`. `Process` carries both `tag_credit` (WS-A7)
and `reserved_exhaustion` (WS-A8). A fresh subdivision's tag comes from a credit as WS-A7's
`create_region_from_credit` takes one (the credit returned, the tag issued under the write lock).
`unregister:` frees a registration's record (WS-A7) and still refuses a temporary footprint; a
temporary footprint freed at its lease's end is invalidated before WS-A7's `free_footprint`, so its
freed-validity bit is clear and the return's settlement zone allocates nothing (row 5's companion
passes on the merged tree). A region a live allocation grant names never retires
(`AuthorityTables::retirable`), so a lease's fresh subdivisions and temporaries outlive no region.
For WS-F3.6: a scope's failure Arrays and cancellation descriptions (`structured.rs`) are allocated
in the invoker's allocation domain — in fresh storage, charged to the quota, under a selected
lease — before they become values; C.2 would put them in the home region (`new_runtime_array`,
`runtime_tag`).

**The merge of main's 4395f96 (WS-F3's round 1).** An invocation's pid is now read from its
operation's scope record (`Ledger::invocation_pid`) rather than from a lease it holds, so the
mandatory return of an invocation's leases needs the record: row 5's Rust companion names its
holders as the positions of a real collection record of five (pid block 10–14, no member driven)
instead of an invented scope index. `ledgerCounts` keeps WS-F3's `scopes` and WS-A8's
`temporaryFootprints`. X-27.6.10-05's corpus test stays a skeleton until WS-F3.6 accepts
allocation plans in `fork:under:`.

**Slice A8.5 (round 2, 2026-10-18): a dead temporary descriptor is `InvalidFootprint` for every
issuer.** §4.23.6 makes a temporary descriptor invalid no later than its issuing lease's return and
§4.23.7 has later use of an invalid descriptor fail with `InvalidFootprint`; WS-A6's
`validate_grants` checked the issuer's authority first (B.3 step 1, G.3) and so answered
`OwnershipError` to a builder lending a returned descendant's descriptor — the dead id names no
lease of its context — which kept F-34.3-137's test skipped (WS-F3.6's question 1 for the
administrator). §4.15.3 step 1 validates the issuer's authority and every footprint together without
ordering them; B.3 puts the issuer first so that no answer depends on when a batch of retirements
runs, and a temporary descriptor's death is fixed at its lease's return or its release, never at a
retirement. So `validate_grants` now first asks whether a request names a temporary footprint that
no longer lives (`AuthorityTables::temporary_alive_for`, one line in WS-A6's loop) and answers
`InvalidFootprint` whoever issues it: the ancestor holding the consolidated storage, the
destination's owner, a stranger. The tables keep one bit per footprint id ever established as a
temporary footprint (`FreshTable.issued`, WS-A7's `Bits`, now crate-visible), set at establishment
— outside every settlement — and never cleared, since footprint ids are never issued again, so the
return stays allocation-free and no lookup needs the freed record. A live temporary descriptor and
every other footprint keep the issuer-first order: a stranger lending a live one is
`OwnershipError`, a registration its owner unregistered is `OwnershipError` for a non-owner and
`InvalidFootprint` for the owner, as before. `FootprintDescriptor >> release` already answered
`InvalidFootprint` for a dead descriptor before its holder check. The same answer comes from a
plan's resolution (`resolve_borrows`) and from installation (`install_grants` validates again).
Verification: a Rust test (dead by its lease's return and by release, lent by each of those
issuers; a live one and a freed registration keeping the order) and
`ConformanceTemporaryFootprintTest >> testDescendantTemporaryDescriptorsDieWithTheirLease`
(F-34.3-137), no longer skipped, under both executors, over 100 parallel and 100 reference seeds,
under collector stress at every allocation in both executors and in the fault-injection build (866
tests, all passing).

## Implementation notes (WS-D4, round 1, 2026-10-18)

WS-D4 branched from M4.0 (e26a62b) and builds the harness side of I and M: occurrence-qualified
bindings, the `#actorClosed` checkpoint, the stage-4 plan and the test skeletons of the rows.
Where the record left a choice, the smallest one the specification allows was taken:

**Occurrence-qualified bindings (I).** `mt_sched::schedule::Checkpoint` gains an optional
`occurrence` (a `NonZeroU32`); `ScheduleScript::checkpoint_for_occurrence` declares one and
`checkpoint_full`, the form `scheduleInstall` uses, takes it as a fourth argument.
`ScheduleProgress::count_arrival` counts the arrivals at a declared name of the processes its
role matches — per (role, name), since a name is still declared once — and answers whether this
one is the bound arrival; `Scheduler::reach` calls it after the role and before the holder logic.

- A binding without an occurrence keeps M2's meaning: the role's first arrival binds and another
  process of the role at the consumed name is `AlreadyReached`. `occurrence: 1` binds the first
  arrival and lets the role's later ones pass unconstrained.
- The holding process's re-arrival (its re-executed primitive) is recognised before counting. Once
  the bound arrival has passed — at once, or released after a hold — the binding is spent: the
  holder entry is dropped, so the same process's later arrivals at the name are new ones, counted
  and unconstrained (a seeded decision point in reference mode). A plain binding keeps its holder,
  whose later arrivals pass as re-arrivals, as before.
- A `nil` role counts every process, which is how the unnamed invocations of a collection are
  bound (`checkpoint: #callbackStarted for: nil occurrence: 2`).
- The corpus checks the occurrence at declaration (`ScheduleScript >> checkpoint:in:for:occurrence:`
  signals `InvalidArgument` unless it is a positive integer); the primitive reads an optional
  fourth element of each checkpoint entry and fails on anything but `nil` or a SmallInteger in
  1..2³² − 1, as it fails on other malformed entries. The change is in
  `mt_interp::primitives::concurrency::schedule_install`, a file WS-F3 also edits (`child_create`
  for binding snapshots): another function, no shared lines.

**`#actorClosed` (I).** Arrived at in `mt_interp::actors::prim_close` after
`Interpreter::close_actor` returns, so after every step of the closing — the transition, the
senders' wake, the drained requests' settlement and reports, the active turn's cancellation
request — none of which parks. A hold re-executes the primitive, which takes its existing early
return for an actor that is no longer accepting and does not arrive again: the arrival is
recorded by the script, but its pass does not appear in `checkpointTrace` (a pass is recorded
when a process proceeds). A turn closing its own actor parks there with its own cancellation
pending (the close woke it), so the cancellation is delivered at the hold, after the arrival was
recorded. In reference mode the checkpoint is one more seeded decision point after every `close`
no script declares; the seed-7 `SchedulerTest` trace is unchanged (it closes no actor) and the
closing tests pass over 300 reference and 3000 parallel seeds. C-6-009's script now releases its
woken sender at `#actorClosed` (its own `#closed` is gone), so the stage-3 plan's C-6-009 row
names the checkpoint and `tools/stage_plan.py` admits `actorClosed` in `STAGES[3]` as well as
`STAGES[4]`.

**The stage-4 plan and the row skeletons (M.1, M.2, M.4).** `conformance/stage4-plan.toml` plans
the 75 rows with M.1's forms, packages, primary streams, orders and injections; a tool test pins
M.1's counts (53 `sunit`, 14 `interleaving`, 8 `fault-injection`; WS-A6 8, WS-A8 30, WS-F3 24,
WS-C5 13; Allocation 29, Structured 17, Examples 13, Exhaustion 7, Borrowing 7, Closures 2). The
62 rows of the conformance packages have 82 tests — `Conformance-Borrowing` (9),
`Conformance-Allocation` (38), `Conformance-Structured` (23), and in `Conformance-Exhaustion`
(10, `ConformanceStructuredExhaustionTest`) and `Conformance-Closures` (2) — one method per order
of an interleaving row, the scripts named after their orders; the 13 example and pattern rows are
WS-C5's and have none yet. Every test, and each of M.2's two legs (F-34.3-146 in
`SafeCallableTest`, F-34.3-033 in `ConformanceTransferTest`), is written as the specification
demands and calls `self skip: 'needs <slices> (ADR-018 N)'` first, naming the slices of N it
waits for; round 2 removes the skip. Children report through `SharedStorage` logs and class-side
helpers, never capturing the test case (B.4's structured boundary rule), and lendable data lives
in an explicit `OwnedRegion` (open question 13).

- **The skeletons' rows are `planned`.** `conformance_sync.py --sync` links every `<conforms:>`
  pragma and moves a row that gains tests from `missing` to `planned`, and `--check` fails on a
  pragma the matrix does not list and on a `missing` row with tests, so the rows cannot stay
  `missing` once their skeletons exist. Nothing is claimed early: `conformance_results.py` never
  counts a skip as passing, and the stage-4 gate needs every test passed. The legs sit on rows
  that are `passing`; a skip keeps a row's status and `--require-soak` accepts a skip with a
  message, so the stage-2 and stage-3 gates are unchanged.
- **X-27.6.10-05's Rust companion is not linked** (M.1 says it is linked by hand).
  `tools/stage_plan.py` admits `mt-conformance::` tests on `rust-harness` rows only, so listing
  `mt-conformance::lease_rows::nested_return_allocates_nothing` beside the `fault-injection` row
  would fail `--stage 4 --check`. When WS-A8 writes the companion, round 2 either admits one Rust
  companion beside a fault-injection row's corpus tests in the tool or runs it unlisted in the
  gate's step 2; the row's `ambiguity` says so.
- **F-34.3-033's leg cannot follow M.2's order.** A scope exits only after its children have
  settled and a producer publishes only at its own settlement, so the owner cannot publish its
  region while the borrowing child still holds an alias. The leg checks the borrower's retained
  alias right after its explicit `lease return`, publishes after the scope settled, and leaves a
  live alias into the discarded unit to the Rust row.
- **B.9's borrowed-binding request has no constructor.** F-34.3-040 names the cell in the plan's
  borrowing facet (`CapturePlan snapshotting:borrowing:allocating:` with a Symbol), the form M2's
  safe-callable test uses, and expects `InvalidCapture` before acceptance; WS-A6 and WS-F3.6 decide
  whether a `BorrowRequest` naming a binding is refused the same way.

The skeletons assume answers the owning streams give in round 1 or 2; each is the row's
`ambiguity` in the plan and is listed in docs/maintain/conformance.md "Stage 4 plan":

- *WS-F3:* `StructuredFailure >> positions` are 1-based input positions (F.2's pids `base + i`
  read 0-based); an `ensure:` block that completes normally runs unmasked, so F-34.3-079's masked
  leg unwinds through a cleanup the unwinder arms, and an empty scope's exit is a cancellation
  point; whether a request held at a transfer collection's handoff is delivered at the hold or
  accepted by the masked join is F3.5's (F-34.3-046 asserts only the outcome).
- *WS-A6 and WS-F3:* a mandatory return arrives at `#leaseReturnBeforeAcceptance` and
  `#leaseReturned` under the settled child's process name, and I leaves open whether it passes
  `#leaseReturned` once per child or once per lease, so scripts bind a role's first pass only;
  F-34.3-024 expects each `#leaseReturned` before the next `#leaseGranted` in the trace (B.7).
- *WS-A8 and WS-A6:* the exceptions C does not name — an ineligible destination is
  `OwnershipError` and a duplicate lease name `InvalidArgument` (C.1, B.3 step 1), growth refused
  by a live grant `BorrowConflict`, an object outside the lease's fresh storage `InvalidFootprint`
  or `OwnershipError` (F-34.3-134 accepts either), a sealed destination at acceptance
  `RegionSealed`, which J does not list for `scopeFork` (F-34.3-172); `FootprintDescriptor >>
  isTemporary` (C.7) and `temporarySlotsOf:indices:` taking 1-based named-slot positions; a
  refused allocation charging nothing to a quota (C.6; F-34.3-171).
- *Observation:* `Process` answers no pid and no query answers an object's region, so callbacks
  find their pids through `RuntimeDiagnostics processes` (F-34.3-005) and membership is observed
  through registration and the owner's access after the outermost return (F-34.3-093, -164);
  `RuntimeDiagnostics leases` has no specified layout, so the tests read `ledgerCounts` elements
  11 to 15 (J).

**Eager failure texts** (ADR-017, WS-K2 question 2 for the administrator; slice D4.0, a commit of
its own). `TestCase >> assert:equals:` builds its description only when it fails; printing large
operands had been most of the suite's time (12.6 s → 1.6 s under each executor).

## Implementation notes (WS-A7, slice A7.1, 2026-10-18)

Slice A7.1 builds G.2 and G.3 on M4.0 (e26a62b): runtime-protected `Process` objects, lazy default
regions through `Interpreter::home_tag`, the creation calls counted against the tag budget, and
retirement at `forget_settled` and at an actor's reclamation over M4.0's map storage. Where the
record left a choice or the code showed it imprecise, the smallest choice the specification
allows was taken:

- **Every `Process` object is runtime-protected** (G.2), not only a child's: a host's process
  (`Interpreter::new_process`) and a turn's (`materialise_turn`) allocate theirs with
  `Tag::RUNTIME` too, so the corpus's "my storage is runtime-protected" holds for every instance
  (Companion §2.1). Nothing changes for a program: `Process` was already a protocol object of the
  boundary engine, and its primitives read and write it trusted.
- **The unbound home** is `AuthorityContext::unbound(pid)`: the home names `NO_REGION` and the
  runtime tag until `Interpreter::home_tag` creates the region and binds it
  (`AuthorityContext::has_home`, `bind_home`; three additive methods in `context.rs`, WS-A6's
  file). The tag a leak would give an object is the runtime tag, which grants nothing, never the
  caches' empty marker. `home_tag` is one `#[inline]` branch while the region exists; the creation
  is `#[cold]`. Children are the only lazy processes: a host's process and a turn have their
  regions from the start, and an actor's home is created at its spawn.
- **The credit a child holds is WS-F3's `Process::tag_credit`** (D.2, D.3). A7.1 first kept it
  in a value with a destructor; merged with WS-F3 (F3.1–F3.3, which reserve the credits of
  independent children, forks and invocations at admission and hand back an unspent one in
  settlement, before the outcome is published), the child's flag is the one representation:
  `credit_materialised` marks the credit held (its interim body handed it back at once, the
  region being eager), `Interpreter::home_tag` spends it on the lazy region
  (`SharedTables::create_region_from_credit`), and `return_unspent_credit` in settlement returns
  it when the child never allocated. `mt_authority::TagCredit`, a credit with a destructor, stays
  for a local scope: `actorSpawn` keeps its home region's credit in one from its reservation,
  after the actor and child reservations, to the region's creation right after acceptance, so
  every path that refuses the spawn in between returns it.
- **Creation counted against the budget.** `AuthorityTables::try_create_region` takes a tag only
  when the tags issued and the credits held leave one, `create_region_from_credit` spends a held
  credit, and `register_subregion` checks the budget after the owner and validity checks
  (`ErrorCategory::ResourceFailure`, which the primitive signals as `ResourceExhausted`).
  `OwnedRegion create` (and so `TransferResult build:`) signals `ResourceExhausted` before any
  effect, a host's process is `VmError::AdmissionExhausted`, `childCreate` and `actorSpawn` refuse
  at their reservation. `create_region` stays the uncounted form of the boot, a restore and the
  tests (its debug assertion guards the space).
- **Retirement is batched in `mt_interp::retirement`.** `Scheduler::forget_settled` records the
  pid in its slot shard under the write lock it takes anyway; `Interpreter::retire_settled` takes
  the pids, collects the candidate regions under the tables' read lock (one pass over the live
  regions: unsealed process regions of a taken pid, and unsealed actor regions when the ledger's
  reclaim count moved since the last scan), asks the ledger which of those actors are gone
  (`with_actor` answers `None` for a reclaimed id, which never names a record again) with no
  tables lock held — D.1's lock order —, and retires the confirmed regions under one write lock
  (`AuthorityTables::retire`, of which M4.0's `retire_region` is now the one-region case),
  freeing all their footprint records in one pass. The ledger keeps no queue of reclaimed actors:
  the scan finds every region of the actor's domain, units claimed into it included, which the
  actor record's `regions` list does not hold. A batch runs when the forgotten pids reach
  `max(256, live regions / 8)` or the reclaims `max(16, live regions / 16)` — at most eight region
  visits per forgotten process, sixteen per reclaimed actor —, asked at the top of
  `Executor::run_one` (a few relaxed loads while nothing is due; `settle_from` is untouched), and
  is forced whenever a host forgets a process (`Executor::forget`), so `manytalk test` retires at
  every test's end. WS-A6's guard that a region a live grant names does not retire
  (`region_has_grants`, in `retire_region` on its branch) lives in `AuthorityTables::retirable`
  since main's 29d7707 was merged into WS-A7, so every batch consults it.
- **Descriptors answer as before.** `regionIsSealed` answers `false` for a region id below the
  mark without a record (only unsealed regions retire). A `FootprintDescriptor` never leaves its
  owner's domain — a range holds its target, a subregion its members, a union its parts, all
  owner-private, so the boundary engine refuses it everywhere else — so after the owner is gone
  only `isValid`, which the validity bits keep, could have been asked of it.
- **An unregistered footprint's record is freed at `unregister:`** (G.3), its id answering
  invalid; a subregion's subdivision stays, since its members keep the tag. The primitive checks
  the owner through the control first, so the tables' answer for an id without a record
  (`InvalidFootprint`) is the one an owner met before for an invalid registration. A temporary
  footprint's record is WS-A8's (C.7).
- **What remains of a child.** A forgotten child that never allocated leaves nothing in the
  tables; one that did leaves its regions until the next batch, then one bit per tag.
  `ledgerCounts`' `regions` counts the live ones.
- **What a soak keeps** (an observation and a question for the administrator). G.3 leaves sealed,
  escrowed, discarded, transferred and shared regions alone, and a unit a recipient claims stays
  sealed in its domain until the recipient unseals it (§4.17.3), so the units programs never
  unseal and every managed discard stay live after their owners are gone. The stage-3 soak
  selection over 100 parallel seeds (tests run seed by seed within each test, so every earlier
  test has run 100 times when `ConcurrencyFacilitiesTest` starts) holds about 4000 live regions
  there — 1400 managed discards among them, the rest units claimed and left sealed — against
  144 709 on e26a62b, where every child's and actor's region stayed: about 40 regions per round
  of the selection instead of about 1450. The residue grows with the transfers a program leaves
  sealed or discards, no longer with its processes and actors. Retiring it would keep one sealed
  bit per retired region id (for `isSealed`) and a third kind per retired tag (a discarded unit's
  objects classify `Discarded`), two bitsets beside M4.0's; this slice does not change the
  storage. *Question for the administrator (WS-A7):* retire a forgotten owner's sealed units and
  every managed discard too, with those two bitsets, so that a soak's live regions stop growing with
  its transfers? Default: no, G.3 as written.

Tests: `mt-authority` (run-time creation against the budget and from credits, the batch with its
candidates and skipped regions, a credit spent or handed back, `retire_owners` with the
actors judged outside the lock, an unregistered footprint's record freed, the unbound home),
`mt-sched` (each forgotten pid recorded once and taken by one batch), `mt-facilities` (children
creating their regions lazily from credits and retiring with them under collector stress,
runtime-protected `Process` objects of a host, a child and a turn, a spent budget refusing a
future, a spawn and `OwnedRegion create` before any effect, a reclaimed actor's regions retiring
with the actor kind bit and its `RegionDescriptor` answering `isSealed` false), and
`ConcurrencyFacilitiesTest` (children that only compute create no region; 1000 allocating
children keep the live regions within a batch and a round of where they were — the batch being
256 in a plain run of the suite and growing with what a soak leaves; a `RegionDescriptor` answers
as before its region retires); the first two of these three fail on e26a62b.

## Implementation notes (WS-F3, round 1, 2026-10-18)

WS-F3 builds task scopes, parallel collections, reductions and transfer collections without
plans (N: F3.1–F3.5) on M4.0. F3.1 and F3.2 land in one commit — a join cannot exist without the
delivery of F3.2 —, F3.3, F3.4 and F3.5 in one each, their notes below added as they land. Where
the record left a choice or the code showed it imprecise, the smallest choice the specification
allows was taken:

**Records (E.2, D.1, D.5).**

- A task scope's members are held **by position in the scope record** — the forks' pids
  (`ScopeRecord::members`) beside the per-position state bytes —, not as a chain of `ChildRecord`s
  through `settle_next`: a fork's record is freed at its settlement, which would break the chain,
  and a cancellation wakes the running members by walking the positions, allocation-free. A fork's
  `ChildRecord` names its scope and gains `position` (`Ledger::fork_of`); `first_fork` and `forks`
  are gone (`members.len()` counts the forks).
- A collection's or reduction's record is **`Settling` from its admission**: every member is
  established there and nothing joins it later, so its last settlement records the outcome. A task
  scope is `Open` until its first join or its exit.
- What each position combines and when it becomes ready is the record's **`Topology`**: per
  position two operands, `LEAF | k` for element `k` of the runtime-protected input Array (a
  reduction's `initial` is element 0) or `j` for position `j`'s result, and the position that
  consumes its result. A fold's position `i` combines the accumulator of `i − 1` with input `i`; a
  fixed tree's `count` nodes are built level by level (pairs left to right, an unpaired last element
  promoted) and numbered in left-to-right postorder, the root last — the aggregation order of
  §12.7. The ready positions form an intrusive stack, so a claim allocates nothing; a collection
  admitted at once claims in ascending order. A settlement that brings a consumer's last operand
  pushes it, unless the word is set.
- The aggregate keeps the retention rule of D.5 (sorted insertion by position, the largest evicted
  into `omitted`) and two operation-level entries, more counted (`omitted_operation`). §8.9's
  arbitration is `Aggregate::arbitrate`. Setting the word (`cancel_members`) wakes every running
  member and settles every position that has not started cancelled in the same critical section, so
  no driver ever claims one after a failure. A recorded outcome never changes (`cancel_scope`
  answers `false` once it is recorded: a cancellation a repeated join accepts is that observation's
  alone, E.5), except through `fail_operation`, F.5's handoff failure before delivery.
- Lock order: the scope lock is taken before a child shard (a fork's acceptance) and is held while
  the members are woken; the scheduler never calls into the ledger, so the wakes cannot invert it.

**Task scopes (E.3–E.9).**

- `TaskScope >> join` pushes the same **`StructuredJoin` frame** a collection's primitive pushes;
  the frame raises the mask from its push to its pop (the drop hook releases it) and remembers
  whether the owner was unmasked when the join began (`accepts`). A request is then accepted by the
  join itself (`Cancellation::accept_in_join`, which ignores the join's own mask): while the scope
  settles it is recorded as C and propagated; once the outcome is recorded it is this
  observation's C. The **exit waits like a join** with the same rule (E.6 says so; a scope exited
  without a join is joined there), the owner's request accepted there as C.
- **The boundary.** The unwinder stops at the innermost exit frame whose body runs (or the
  innermost `ensure:`, whichever is above), hands it the transfer and returns; the frame's marker
  becomes `RuntimeCleanup` once the exit begins. Handler search for an exception of the global
  `Error` stops at a `ScopeBoundary` marker: the unfinished children's cancellation is requested,
  then the body unwinds with `Terminate(Unhandled(error))`, which the exit treats as the body
  failure B. A `Terminate(Unhandled)` that reaches the boundary otherwise is a body failure too.
  `Notification` and `Warning` pass with their ordinary semantics. SUnit's `TestFailure` and
  `TestSkipped` are errors, so an assertion failing inside a scope's body reaches the test as a
  `ScopeFailure` whose cause is the failure (the kernel tests skip before they open a scope;
  WS-C5's `TestRunner` over scopes may unwrap it).
- **§10.8's "must not duplicate".** A `ScopeFailure` the scope's own join delivered that escapes the
  body is signalled again as itself from below the boundary (the record keeps the last delivered
  failure, `delivered_failure`), not wrapped as a body failure carrying the aggregate a second time.
- `#scopeForkAccepted` is arrived at by the façades through `TaskScope >> accepted:`, one send after
  the primitive; `#scopeJoinParked` before every park of a join or an exit, arrived at before the
  owner registers as the scope's waiter, so a hold never doubles as a wait.
- A fork block of one argument receives a fresh, empty `ChildAuthority` (no plan carries a request
  in round 1); `childAuthorityAt` answers `#()` for `allocations` and `leases` and signals
  `KeyNotFound` for `allocationNamed:` (the holder only).
- **Bindings (E.9).** `scopeRun`, `collectionRun` and `reductionRun` snapshot the owner's dynamic
  bindings once into a runtime-protected Array of key/value pairs in the record; each child adopts
  the pairs whose value passes `validate_structured` for it. `childCreate` adopts the creator's
  bindings that pass `Recipient::Child` (closing M2's gap). Keys are adopted by identity, unchecked:
  the child only compares them.
- A fork whose materialisation fails after its acceptance settles with a minimal failure
  (`ApplicationExhaustion` for a refused heap, `VmFault` otherwise, §27.6.7), so no accepted member
  is left unsettled.
- The scoped-result observations (`scopedResultValue`, `scopedResultOutcome`) are **implemented in
  `mt_facilities::structured`** instead of `mt_interp::structured` (a departure from J): they share
  the future observation's materialisation of packed minimal records and its `Outcome`
  (`futures::outcome_of_receiver`, extracted from `awaitOutcome`). `NoResult` carries the child's
  `Outcome` in its `outcome` slot.

**Delivery (D.5, row 7).** The delivered failure is allocated by the owner (Reporting class), its
`failures` holding `FailureDescription`s — a minimal record as a `#minimal` one, materialised at
delivery (after the round; round 1 delivered the packed SmallInteger, see "WS-D4's questions"
below) —, its `positions` parallel and 1-based, its `operationFailures` apart, `omitted`, and a
fresh `CancellationDescription` (origin the owner) when C was incorporated. `isTruncated` is true
for row 7's stand-in and also when failures were omitted (§27.6.6: an explicit truncation
indicator). A task scope's failures Array is built at its first delivery and kept in the
`TaskScope`'s `FAILURES` slot, so repeated joins share it (F-34.3-074). Row 7 — and a heap that
cannot allocate the failure (`VmError::Allocation`) — signals the minimal failure preallocated at
admission with its kind, `isTruncated`, the total count as `omitted` and, when C was incorporated,
the `CancellationDescription` preallocated beside it; every later delivery of the outcome signals
it again.

**D.6.** `Executor::settle_from` asks `Interpreter::settle_owned_operations` before it assembles a
process that ended in `Step::Error`: the scopes the process owns (a walk over the slab by owner
pid) are closed and cancelled, and the settlement parks on `WaitReason::Scope` of the first that has
not settled (`SettlePhase::Structured`), re-checking at every wake; then the records are freed —
transfer collections disposed of first — and the process settles `Failed(VmFault)`.

**Tag credits (D.2).** Forks, invocations and independent children reserve their credits at
admission (`reserve_tag_credits`, `ResourceExhausted` when the space cannot cover them) and hand
them back on every refusal. Since M4.0's `home_tag` still created the home region at
materialisation, which takes a tag of its own, `Interpreter::credit_materialised` handed the credit
back at once in round 1 — the one place WS-A7 changes to keep it: since main's 12b2e57 it marks the
credit held (`Process::tag_credit`), `home_tag` spends it at the child's first allocation, and
settlement hands back an unspent one (D.3). A collection's credits for positions that never
materialised are counted in its record and handed back when the record is freed.

**Diagnostics.** `RuntimeDiagnostics scopes` answers read-only rows `{ kind. state. ownerPid.
positions. unsettled. cancelled }`. `ledgerCounts` kept its ten elements in round 1 (WS-A6 appends
the lease counts too; the five elements of J are appended once at the merge).

**Collections (F.1–F.4, G.1's interim; F3.3).**

- The primitives take an **Array receiver**: the corpus methods snapshot any other receiver with
  `asArray` (its `do:` order) and send the private selector again, which is the structural
  stability of §11.2 by snapshot; the elements are read through the barrier and copied into the
  runtime-protected input Array. Each input is judged with `validate_structured` for the pid of the
  invocation that takes it.
- The pid block is drawn before the template is judged (`Scheduler::next_pids`, one `fetch_add`,
  `None` past the 48-bit limit — an addition to `mt-sched`), since the template's judge takes a pid;
  a refused admission leaves a gap in the pids, which are never reused anyway.
- `Ledger::claim_positions(scope, &mut [u32]) -> usize` and
  `Interpreter::materialise_invocation(heap, creator, scope, position, takes_authority)` are the
  interface WS-A7's drivers use (with `Interpreter::materialise_ready`, which claims in chunks of 64
  and materialises each). The materialisation takes a `creator` process to keep rooted — the owner
  at admission, the settled member at readiness —, which a driver, having no process, will replace.
  Until G.1, the owner materialises every ready position at admission and the worker whose
  settlement made a reduction position ready materialises it after settlement proper; since
  main's 12b2e57 WS-A7's drivers do both (`materialise_ready` requests them, A7.2). A
  materialisation the runtime cannot complete is an operation-level failure (Companion §4.5): the
  word is set and the claimed position settles cancelled with the others that never started.
- **`#callbackStarted`** is arrived at by the corpus entry methods `SafeCallable >>
  privateCallback:`, `privateCallback:with:` and `privateCallback:with:with:` (a `Kernel-Structured`
  extension), which the runtime activates without a send, as a turn's `runOn:`; a cancellation the
  operation received before the invocation began is delivered at their first send.
  `#collectionAdmitted` is arrived at by the join frame's first step (`ScopeRecord::arrived`), since
  the primitive includes the join and a hold at the façade would follow the whole operation.
- Results: a `parallelCollect:` callback's result is judged with `validate_result` for the invoker
  and written into the result Array at settlement proper; a `parallelDo:` callback's is discarded
  unjudged. The empty operation's cancellation point is `Process::accept_cancellation`.

**Reductions (F.6; F3.4).** `reductionRun` is `collectionRun`'s admission over the fold's or the
fixed tree's `Topology` (`#associative` selects the fixed tree), its input Array holding `initial`
and then the elements, its node results in a runtime-protected Array. A node's intermediate result
is judged with `validate_structured` for the pid of the node that consumes it (§12.6) — a refusal
fails the producing node —, the root's with `validate_result` for the invoker, and the delivery
answers the root's result. A settlement that brings a consumer its last operand makes it ready and
the settling worker materialises it after settlement proper (since main's 12b2e57 it requests a
driver when none is live); a failed or cancelled node sets the
word, so its dependents settle cancelled without running and nothing substitutes an operand
(F-34.3-070). Empty input answers `initial` after the operation's cancellation point.

**Transfer collections (F.5, row 4; F3.5).** One endpoint record per position (`Plan.endpoints`), the
recipient the invoking domain, no `TransferReceiver` handle. A callback publishes into escrow
through the existing `assemble_transfer` (its result mode is now taken from
`Process.transfer_endpoint` alone, which only invocations hold without a child record). The handoff
runs in the join: row 4's hook, the result Array allocated with `home_tag` (the home region,
whatever is selected), `#collectionHandoffBeforeAcceptance`, then one world stop in which every
endpoint is checked `Ready` before any unit moves, every unit is claimed into the invoking domain
and every root installed; then the caches are flushed, the records freed, and the collection kept in
the record (`handed_off`) so that a hold at `#collectionHandoffAccepted` re-steps into the accepted
handoff. Any other outcome — and a handoff that cannot be prepared, recorded as an operation-level
`#resultAssemblyExhaustion` that turns the recorded outcome into a failure before anyone observed it
— abandons every endpoint and discards every escrowed unit first. A fatal owner's transfer
collection is disposed of the same way in D.6.

**Tests and verification (round 1).** `Kernel-Tests` gains `TaskScopeTest` (28),
`ParallelCollectionTest` (23) and `ReductionTest` (9) with the fixture `StructuredTestFixture` —
54 passing in the plain build, the 6 injection tests too in the fault-injection build; `mt-ledger`
tests the aggregate's retention under any arrival order, arbitration, the topologies, the slab and
`fail_operation`'s absence of effect after delivery; `mt-process` the join's acceptance under its
own mask and the frames' drop hooks; `mt-sched` the pid block; `mt-interp/tests/structured.rs`
runs structured settlement under the debug allocation guards, D.6 with an injected fatal error,
and the operations under collector stress. The whole suite counts 736 tests (721 passing, 15
skipped) under each executor; the seed-7 `Scheduler` trace is unchanged; every new test passes
over 300 reference and 300 parallel seeds (and 1000 parallel seeds before the slices were
carved), in the fault-injection build over 100 parallel seeds, and under `MANYTALK_GC_STRESS` in
debug builds (each slice's tests at every allocation under the reference executor, every third
under the parallel executor over seeds 1–3, and in the fault-injection build).

**WS-D4's questions (after the round, 2026-10-18).** WS-D4's skeletons assumed three answers of
WS-F3 (WS-D4's notes below); WS-F3 gives them here, in its code and in its tests.

- *Failure positions are 1-based.* `StructuredFailure >> positions` names the n-th fork of the
  scope, input position n, the fold step of input n or the n-th node in left-to-right postorder as
  n — as `at:` reads the receiver and the result. The ledger keeps positions 0-based (F.2's pids
  `base + i`, `MinimalFailure.position`); the delivery adds one. WS-F3's own tests, which read
  them 0-based in round 1, changed with it.
- *A scope's exit is a cancellation point, empty or not.* The exit waits as a join does (E.5):
  when the owner was unmasked as the exit began, a pending request is accepted as C before the
  wait — also when the scope settled at close because it has no child — and §8.9 delivers the
  cancellation over the success; a request pending when the exit began masked (inside a cleanup)
  stays pending and the scope completes. An empty collection or reduction has its own point before
  its empty answer (F.2). F-34.3-079's two legs pass.
- *A request held at a transfer collection's handoff is accepted by the join, not delivered at
  the hold.* The join frame is masked from its push to its pop; released, it re-steps and accepts
  the request as C when the invoker was unmasked as the join began. Held at
  `#collectionHandoffBeforeAcceptance` nothing is claimed yet: every endpoint is abandoned, every
  unit discarded, and the cancellation delivered. Held at `#collectionHandoffAccepted` the handoff
  stands, nothing is discarded, and the cancellation follows it (F-34.3-046's two orders).

Two departures of round 1 changed with them, since WS-D4's skeletons read the delivered failure
as the specification describes it:

- *A minimal record is delivered as a `#minimal` `FailureDescription`.* A child failure that
  could not be described and every operation-level failure (`#applicationExhaustion`,
  `#resultAssemblyExhaustion`) reach `failures` and `operationFailures` as descriptions answering
  `reason` and `origin`, materialised by the delivering owner in the Reporting class as a
  `Future`'s observation materialises one (§9.8.4); the packed SmallInteger stays the ledger's
  form. A delivery that cannot allocate them falls back to row 7's stand-in.
- *Row 7's stand-in keeps an incorporated cancellation.* The minimal failure preallocated at
  admission has a `CancellationDescription` (origin the owner) preallocated beside it
  (`ScopeRecord::minimal_cancellation`, a ledger root): a fallback delivery that incorporates a
  cancellation carries it in `cancellation`, one that does not carries `nil` (§8.9: failure over
  cancellation, the cancellation retained; X-27.6.10-07). One more small object per admission.

**WS-D4's skeletons that run.** 25 of the 84 skeleton tests pass and no longer skip:
`ConformanceScopeTest`'s F-34.3-071 to -075 and -076's boundary leg (6), every
`ConformanceCollectionTest` (9) and `ConformanceTransferCollectionTest` (5) test,
`ConformanceClosuresTest`'s F-34.3-039, and `ConformanceStructuredExhaustionTest`'s C-6-011 (2) and
X-27.6.10-07 (2), which run in the fault-injection build. Five needed one of three changes of the
test, not of the runtime: the three injection tests that open a scope skip before it opens
(`requireFaultInjection`), since a skip inside a scope's body ends the body with an unhandled
exception, which the exit delivers as a `ScopeFailure` (§10.8); F-34.3-071's failer fails only once
the sleeper runs inside its protected block (a flag) — under the reference executor's seed 1 the
scope cancelled the sleeper at its first send, before its `ensure:` existed, and the script
deadlocked; F-34.3-070's tree test logs the node (2, 3) apart from the other nodes, since two
callbacks appending to one `SharedStorage` log at once lose an entry (an append is three cell
accesses). C-6-013, C-6-014 and X-27.6.10-04 pass but for `ledgerCounts`' elements 11 to 15, which
arrive with WS-A6's merge; the rest wait for WS-A6, WS-A8 and F3.6. Verification: the whole suite
827 tests (749 passing, 78 skipped) under each executor; the 25 and WS-F3's 60 over 300 reference
and 300 parallel seeds, in the fault-injection build over 100 parallel seeds, and under
`MANYTALK_GC_STRESS` in debug builds (every allocation under the reference executor, 183 s; every
third under the parallel executor over seeds 1–3, 240 s; the fault-injection build at every
allocation, 201 s).

**Main's 12b2e57 merged (WS-A6, WS-A7).** `ledgerCounts`' element 13 counts the live scope records —
task scopes, collections and reductions (`LedgerCounts::scopes`) —, which WS-A6's fifteen elements
left 0, so C-6-013, C-6-014 and X-27.6.10-04, which compare elements 1, 11 and 13 before and after
an operation, run in the fault-injection build. An invocation's pid as a lease holder comes from its
operation's pid block in the scope record (`Ledger::invocation_pid`, `base + position`), which
`Interpreter::holder_pid` reads instead of the sweep of the lease slab WS-A6 used until the scope
slab existed. Reductions and transfer collections run on WS-A7's drivers: `materialise_ready`, whose
signature A7.2 kept, requests them at admission and at a reduction's readiness, so nothing of F3.4
or F3.5 materialises outside a driver. *The mandatory return's checkpoints* (WS-D4's third question;
WS-A6's proposal in its notes above): WS-F3 adopts the proposal. A settling child or invocation that
holds a lease (`Interpreter::holds_leases`) arrives at `#leaseReturnBeforeAcceptance` once during
its result assembly, where a hold parks the settlement as the escrow checkpoints do, and records
`#leaseReturned` once after settlement proper without holding, under its own name — once per
settling holder, not once per lease, so a script binds a role's first pass. No structured child the
corpus makes holds a lease in round 1 (forks and invocations take plans with requests with F3.6), so
both arrivals land with F3.6, together with the record of a pass that cannot hold, which I describes
and `Scheduler::reach` does not offer yet; `Executor::settle_from` calls `return_all(holder)` once
per settling child or invocation before its outcome is published (D.3), as before. Verification: the
whole suite 839 tests (761 passing, 78 skipped) under each executor; the seed-7 `Scheduler` trace
unchanged; WS-F3's tests and the skeletons it runs (106) over 300 reference and 300 parallel seeds,
in the fault-injection build over 100 parallel seeds (99 passing, the 7 others waiting for F3.6, one
also for WS-A8), and under `MANYTALK_GC_STRESS` in debug builds (every allocation under the
reference executor, 187 s; every third under the parallel executor over seeds 1–3, 278 s; the
fault-injection build at every allocation, 210 s), and the scope, collection and reduction tests
over 1000 reference and 1000 parallel seeds.

## Implementation notes (WS-A7, slice A7.2, 2026-10-18)

Slice A7.2 builds G.1's drivers on WS-F3's F3.3 (ffd6260, merged with F3.1–F3.2 into WS-A7's
branch, and main's 58ea526 before it): `Ledger::claim_positions` and
`Interpreter::materialise_invocation` are the interface, as F3.3 left it. Where the record left a
choice, the smallest choice the specification allows was taken:

- **A driver is a slot of kind `Driver(scope)`** (`mt_sched::SlotKind`) in the scheduler's slot
  table, without a process, whose id lies beyond the 48-bit pid space (`Pid::LIMIT` upwards, a
  counter of its own): drivers take no pid, `Scheduler::is_driver` tells them apart without a
  lookup, and `Scheduler::pids` — and with it `snapshot` (`RuntimeDiagnostics processes`), the wait
  chains, the deadlock report and the root and cache walks — lists processes only. A driver is
  counted live while it exists, so a host never sees quiescence while an invocation waits to
  start. The live drivers of each operation are kept by scope (`Scheduler::drivers_of`).
- **Dispatch** is `Executor::run_driver`, a function of its own that `run_one` calls for a picked
  driver id before it would take a process (`settle_from` is untouched). A step claims up to
  `DRIVER_CHUNK` (16) ready positions under the parallel executor and one under the reference
  executor — so a seed decides every interleaving —, materialises each at once
  (`Interpreter::materialise_claimed`, F3.3's loop body for one claim, which settles the rest of a
  claim cancelled when a materialisation faults) and goes back into its band behind the
  invocations it spawned, which `Scheduler::spawn` hands to spinning idle workers or the pool's
  injection queue. A driver has no process; an empty one stands in as the rooted creator.
- **How many.** `Interpreter::materialise_ready`, F3.3's interim entry, now requests drivers
  instead of materialising (`Scheduler::request_drivers`, which adds only the missing ones): at
  admission — its creator is the owner — as many as the pool has workers (`pool_workers`, one in
  reference mode); at readiness — its creator is the settled invocation of that very operation —
  one, which is G.1's "re-enqueues a driver if none is queued". Its signature is F3.3's, so the
  admission in `collectionRun` and the readiness after settlement in `settle_from` call it
  unchanged. (Since 2026-12-27 it takes the creator and the scope alone and answers nothing: a
  request for drivers cannot fail.)
- **Retiring without losing a readiness.** A step that claims nothing retires its driver through
  `Scheduler::retire_driver`, which asks for one more position under the driver table's lock —
  the lock `request_drivers` takes — and keeps the driver if one became ready meanwhile; a
  readiness that comes later finds no driver and requests one. Lock order: the driver table's
  lock is taken before an operation's lock in the ledger (`claim_positions`) and never while a
  ledger lock is held; the scheduler still never calls into the ledger itself.
- **Helping.** `Scheduler::helper_hint` answers, for a `WaitReason::Scope` wait — an owner joining
  its collection or reduction —, a runnable driver of that operation, which `run_one` then
  prefers (§27.3: the owner's worker starts the invocations first).
- **Not built (G.4):** a re-armed native process per driver and a `Process` object created only
  when observed wait for A7.3's measurement.

Tests: `mt-sched` (drivers are entries of the bands that no reflection lists — FIFO with the
processes of their band, helped by the owner's scope wait, retiring only when nothing became
ready, ids never reused — and an operation starts with its pool's worker count), and
`mt-facilities` (one seed gives one interleaving of a collection's callbacks, the drivers retire;
a spinning callback cannot keep a later one from starting, §27.2, §27.4; a driver materialises
under collector stress at every allocation). `ParallelCollectionTest` and `TaskScopeTest` pass over
reference and parallel seeds 1..300, the fault-injection build's over 50 seeds, and
`ParallelCollectionTest` under `MANYTALK_GC_STRESS` in debug builds (every allocation under the
reference executor, every third under the parallel one over seeds 1..3, both in the
fault-injection build too).

## Implementation notes (WS-E5, round 2, 2026-10-18)

WS-E5 builds K on main's 4395f96 (`corpus/Web-Tools`, `web/`, `tools/browser_check.py`; the
protocol's details are in ADR-008's notes "M4, the region and lease inspector"). It adds no
primitive and changes no runtime file. Where K left a choice or could not be built as written:

- **The session's own regions are the ones its evaluations answered.** No primitive enumerates
  the regions a process created, so `ToolSession` keeps every `OwnedRegion` an `eval.evaluate`
  answers (at most 16, the oldest dropped, for the connection's lifetime) and `lifecycle.regions`
  describes them as their owner sees them: id, sealing, the valid registrations (kind, bounds, the
  range's target class, a union's parts, validity) and `OwnedRegion >> grants` — §4.16.7's second
  treatment, as K says.
- **No lease part under lifecycle.** "The leases it holds": a connection task is an independent
  child, which no plan with requests reaches (ADR-013), so it holds none; every lease is in
  `diag.grants`. A grant lent from a session's region lives while the lending evaluation runs,
  which keeps that session busy, so the page sends the user to a second tab and its diagnostics.
- **`diag.grants` is generic.** It names the elements of `RuntimeDiagnostics leases` (`kind
  class state holderPid depth coverage`) and `scopes` (`kind state ownerPid positions unsettled
  cancelled`) and ledger elements 9 and 11–15, answers any element appended later as `field<n>`
  (`count<n>`) and any value other than nil, a Boolean, a number, a String, a Symbol or an Array of
  those as its class name only; `<mt-regions>` renders unknown keys as columns. WS-A8's
  allocation leases (kind `#allocation`, coverage `#fresh`) and temporary-footprint count therefore
  appear with no change here; a field WS-A8 adds shows as `field7`, … until a one-line addition to
  `ToolSession class >> leaseFieldNames` names it. The holders' and owners' process names come
  from `RuntimeDiagnostics processes`. "Range-granted subdivisions" are counted per lease
  (`byCoverage.range`), the snapshot being per lease; "lease-tree depths" are `byDepth` and
  `maxDepth`.
- **The browser check** follows K's plan — a region and its registrations under *lifecycle* in
  one tab, a lease under *diagnostics* from another — with the brief's lending scenario: a scope's
  child holding a subregion lent by `fork:under: (BorrowRequest exclusive: footprint)`, returning
  it explicitly while the scope lives, and gone after the answer. That scenario needs WS-F3.6:
  on 4395f96 the plan is refused (`InvalidCapture`), and the check reports the lease leg
  unavailable (`regions.complete` false) and watches a plain scope's child instead; the lease leg
  runs unchanged once F3.6 is merged (round 3's browser checks). Synthetic answers rendered
  through the component cover the lease and grant rows meanwhile.
- **Holds use the monotonic clock.** Under `manytalk serve` (reference executor) a
  `clockSleepMillis` ends on the virtual clock, which advances only while no service operation is
  pending, so a sleep in a served image may never end (ADR-008's notes); the tests and the check
  hold with `[ SystemClock monotonicMillis < until ] whileTrue: [ Processor yield ]`.
  *Since WS-K3 (ADR-011 "Fix notes (WS-K3, M4)")* `serve` sleeps on the monotonic clock and a
  sleep there lasts its duration; the holds keep their loop, which works on either clock.

Verification: `ToolSessionTest` (27 tests, 5 new) under both executors; `cargo test -p manytalk
--test serve` (8 tests, 1 new); `tools/browser_check.py` single, `--two-tabs`, `--actor-cycle` and
`--regions` against a throw-away server; the whole suite under each executor (counts in the
CHANGELOG entry).

## Implementation notes (WS-F3, round 2: slice F3.6, 2026-10-18)

F3.6 adds the plans of structured operations (N) on WS-A6's acceptance API and WS-A8's. It is
merged with main's 2120a15 (WS-E5's inspector, WS-K3's sleep fix). Where the record left a choice,
the smallest the specification allows was taken:

**Plans (`mt_interp::plans`, B.3, B.7, C.1, E.1).** A fork, a `forkAll:` and a collection or
reduction resolve their plan before any effect: the borrows through `resolve_borrows` with the
operation's assignment, each allocation request through `resolve_allocation_request` once per child
or position (a lease per invocation, distinct fresh footprints, §4.21.6), the allocation requests
validated against the plan's borrows. The reservation's leases are ordered — the operation's own
grants, the per-holder borrows request by request, the allocation leases, a sequential lending's
one record —, so a position's leases are found by stride, without a search, and its
`ChildAuthority` lists them in plan order (borrows first). The acceptance is one `install_plan`, all
or none, the ledger records following once the holders' records exist (`Holder::Child` for a fork,
`Holder::Invocation(scope, i)` for a position). *Departure*: `install_plan` installs grants over
shared storage without marking the storage, so a plan's shared-storage borrow suspended no writer;
`plans::install_requests` runs it inside a world stop and sets the marks as `install_borrows` does
(B.5), and a sequential lending of shared storage marks the storage at each grant the same way.
Captures and inputs are judged by `validate_structured` with the coverage the plan grants: a
fork's by its own footprints, a collection's common template by the operation's footprints first
and, failing that, position by position (an `exclusiveEach:` of ranges of one Array lends each
invocation the Array object through its own range).

**The integrator's decisions.** (1) A read-only `#single` footprint lent to a collection is one grant
held by the operation's pid block — `Grant::span` pids from its first (`set_holder_span` right after
the acceptance; `grants_held_by` includes such blocks) — and one ledger record held by
`Holder::Invocation(scope, NO_POSITION)` with the invoker's pid, returned when the operation ends
(`end_operation_plan`, before the outcome is delivered): a collection of any width borrows
(`--ledger-leases 8` and 64 positions: `crates/manytalk/tests/run.rs`). Exclusive and `#each`
borrows stay per position. (2) `Scheduler::pass` records a checkpoint that never holds;
`#leaseReturned` passes once per settling holder, under its name. *Departure from I's first text*:
the pass is recorded once the holder's leases returned and **before its outcome becomes visible**,
not after settlement proper — under the parallel executor a process the outcome wakes (an owner's
join, a parent's cleanup) otherwise arrived first (F-34.3-170's order failed on 1 seed in 10). It
allocates no heap object. (3) Scope failure Arrays and cancellation descriptions take the runtime
allocation in the home region (C.2). (4) A sealed destination refuses `scopeFork` and `collectionRun`
with `RegionSealed` (J). (5) See *the soak* below.

**Plans built under a selected lease.** §4.22.11's builder describes its descendant requests while
it allocates under its lease. A request holds a lease handle or descriptors of the issuer's storage,
which fresh storage of the destination may not hold, so `AllocationRequest`'s and `BorrowRequest`'s
constructors (WS-A8's and WS-A6's classes) and the operations' conversion of their `under:`
argument (`TaskScope class >> plan:for:`) make them in the process's own region whatever is
selected (`AllocationDomain select: nil during:`); a brace Array or a `CapturePlan` the program
builds itself under a lease is still fresh storage and refuses them. The operation's result Array
still takes the selected lease (F.4); a transfer collection is refused there (F.5, §11.9.9).

**F.4 and F.5.** A collection's invocation is judged for the invoker and, when the result Array is
fresh storage of a live lease (`fresh_storage_of`), for its destination (`ResultRule::Collection`),
so an invoker-owned object a callback hands back fails it with `BoundaryViolation`
(`StructuredPlanTest`). The handoff collection was home-region from F3.5 until 0.10.0 (F.5).

**H.** `StructuredTurnTest` runs scopes, collections and transfer collections in turns, lends an
actor-owned range to a child (stores validated against `Domain::Actor`; a fork without a plan cannot
capture it), grants an allocation lease into an actor region, and closes an actor whose turn waits
in a join: the child settles — its cleanup logged — before the actor terminates.

**Deadlock detection.** The parallel executor's confirmed deadlock check counted processes only, so
a driver materialising an invocation across a GC point or a world stop — the process not spawned
yet — looked like a deadlock (seen under `MANYTALK_GC_STRESS` and with sequential shared lending).
`Scheduler::deadlock_report` answers none while a driver lives (WS-A7's G.1: a driver retires once
nothing is ready).

**The soak (decision 5).** Element 13 and the aggregates stay bounded: after 20 seeds of the soak's
filters no scope record is live and `aggregatesCapacity` is unchanged. What grew was elsewhere:
(a) `World::non_resumable` (ADR-011 F.3) held every reconstructed exception as a root — with its
signal context and everything that reached — for the session, about 340 objects per seed of the
soak, more with the structured operations' failures; it is now a weak table (a runtime object of
format `Weak`, compacted before it grows), so a reconstruction lasts as long as the exception
(`a_reconstruction_is_recorded_while_it_lives`); (b) sealed, escrowed and discarded regions, which
G.3 never retires, about 47 per seed with their `RegionControl`s (3 objects each) — WS-A7's to
decide (a question for the administrator below); (c) classes the schema tests define at run time, by
design. The soak's filters over 1000 parallel seeds — now with the 55 skeletons F3.6 runs — peaked
at 324 MB resident before the weak record and at 222 MB after it (400 s).

**Skeletons.** F3.6 un-skips WS-D4's 56 skeletons of Conformance-Allocation, -Borrowing, -Structured,
-Exhaustion, -Closures, -SafeCallables and -Transfer; 55 pass under both executors and in the
fault-injection build. Minimal test changes, reported for WS-D4's round 2: the owner-cancellation
helper of `ConformanceScopeTest` and `ConformanceTreeBuilder` log per child or callback, merged by
the owner (two writers of one `SharedStorage` log lose an entry, which the parallel executor showed);
`testFailedEstablishmentLeavesNoChildAndNoLease` takes a foreign whole-region footprint (a
subregion's descriptor does not cross a future's result boundary); the overlapping footprint of
`testOverlappingDisjointPlanIsRefusedBeforeAnyCallback` is the whole region (registration refuses
overlapping ranges); `testAtomicForkPlanFailureAcceptsNothingOfThePlan` skips before its scope opens
without the fault hook. `testDescendantTemporaryDescriptorsDieWithTheirLease` stays skipped: a borrow
of a dead temporary descriptor is `OwnershipError` (the issuer is checked first against a footprint
whose record is gone), the test expects `InvalidFootprint` (§4.23.6).

**Verification.** `scripts/check.sh`; the whole suite 866 tests (838 passing, 28 skipped) under each
executor, 865 and 1 in the fault-injection build; the seed-7 `Scheduler` trace unchanged; F3.6's
tests and the skeletons it runs (133) over 100 reference and 100 parallel seeds and in the
fault-injection build over 100 of each, their packages over 500 parallel seeds; under
`MANYTALK_GC_STRESS` in debug builds (every allocation under the reference executor, every third
under the parallel executor over seeds 1–3, the fault-injection build at every allocation): the new
tests 54, 116 and 48 s, Conformance-Allocation 223, 260 and 221 s, Conformance-Borrowing (with
the first new tests) 94, 111 and 95 s, the scope, closure, safe-callable, transfer and exhaustion
classes 223, 320 and 252 s.
GC stress found a stale `nil` in the weak table's growth (read before its allocation), fixed.

**Questions for the administrator.** (1) The dead temporary descriptor's category, above. (2) Should
G.3 retire a discarded region (its control dropped) and a sealed one whose domain can no longer
unseal it, keeping one bit for `isSealed`? (3) A plan the program assembles itself under a selected
lease — a brace Array or a `CapturePlan` of requests — is fresh storage, which refuses the requests:
is "assemble plans outside the selection, or inside `AllocationDomain select: nil during:`" the
rule, or should the requests' home-region construction extend to plans?

## Implementation notes (WS-D4, round 2, 2026-10-18)

WS-D4's round 2 starts from main's 942cbf5 (round 1 and WS-F3.6), where every skeleton runs but
F-34.3-137's.

**WS-F3's changes of the skeletons, reviewed.** Each is kept; none weakens what its row asserts:

- *Per-child logs merged by the owner* (`ConformanceScopeTest`'s owner of F-34.3-012,
  `ConformanceTreeBuilder` of F-34.3-141, F-34.3-070's node log). An append is three cell
  accesses of one `SharedStorage`, atomic only per cell (§4.14.2) until M5's transactions, so two
  children appending at once may lose an entry. One log per child, merged by the owner after the
  children settled, keeps every assertion: an entry present at the merge was logged before the
  owner's cleanup, which is the order F-34.3-012 asserts.
- *F-34.3-021's foreign footprint is a whole region's.* A subregion's or a range's descriptor
  holds objects of its region — a range's `TARGET`, and a subregion's members, of which
  `registerSubregionContaining:` keeps a runtime copy in `PARTS` (whose layout comment names only
  a union's parts) — so it is not deeply shareable and crosses no future's result boundary
  (`BoundaryViolation`, checked in an image); nothing in §4.13 or §7 asks it to. (Since the revision of
  2026-12-24 the text does: §7.5's table and §19.12.3 pass a footprint descriptor whatever it covers.
  ADR-041 H.2 states the known limit and what would lift it.) The row's leg is a
  non-owner issuer (§4.15.2), which a whole-region footprint of a region the future created — a
  descriptor that holds only its `RegionDescriptor` and crosses — exercises as well.
- *F-34.3-023's overlapping footprint is the whole region.* Registration refuses a range
  overlapping a registered one, so registered footprints overlap only as §4.13.4 describes —
  a whole object or region over its ranges, an ancestor over its descendants —; `exclusiveEach:`
  over a range and the whole region is the overlap §4.16.3 refuses with `InvalidFootprint`, and
  the duplicate leg stands.
- *The injection tests that open a scope skip before it opens* (`requireFaultInjection`): a skip
  inside the body is a body failure, which the exit delivers as a `ScopeFailure` (§10.8).
- *F-34.3-071's failer fails once the sleeper runs inside its protected block*: the row needs the
  sleeper cancelled in its cleanup, not before its `ensure:` exists.

**A race of a test, closed.** F-34.3-022's `cleanupFailsDuringReturn` failed at reference seed 265
(`IndependentFailure: ScopeFailure`): the script let the test cancel the owner once the borrower
held, but not necessarily once the owner waited in its join, and a request delivered in the body
is the body's accepted cancellation, which with the failed child is a `ScopeFailure` signalled out
of `TaskScope run:` (§10.8, "accepted cancellation, failed") — the runtime answered as the
specification demands for the order it was given. The script now binds `#scopeJoinParked` for the
owner (occurrence 1) before the test cancels, and the test waits for the owner's `#scope` wait,
as F-34.3-012's join order does; the plan row names the checkpoint. 1000 reference and 300
parallel seeds of `ConformanceBorrowTest` pass.

**X-27.6.10-05's companion is linked.** `tools/stage_plan.py` admits an `mt-conformance::` test on
a row that is not `rust-harness` when the row's plan entry declares it in `companions`, and checks
both ways (every listed Rust test declared, every declared companion listed); interleaving rows
count their corpus tests against their orders. The matrix lists
`mt-conformance::lease_rows::nested_return_allocates_nothing` beside the corpus test (the `tests`
field is hand-maintained for Rust names; `conformance_sync.py` keeps it). The companion ran once
under `MT_SOAK_SEEDS` (`RowTest::run`), so the gate's `--require-soak` found no `seeds_run`; it
now runs as `run_seeds(1, …)`, as the deterministic ledger rows do.

**The gate prepared.** The soak selection of docs/maintain/conformance.md "Stage 4 plan" adds M4's runtime
suites, `StructuredPlanTest` included. Over 100 seeds the dry run reported 159 of 173 rows
passing — the 13 examples and patterns (WS-C5, round 2) and F-34.3-137 (A8.5) missing — and the
soak gate passed; the files were then ingested through `conformance_results.py`, so the matrix
records the 61 stage-4 rows of the conformance packages `passing`.

## Implementation notes (WS-C5, round 2, 2026-10-18)

WS-C5 builds the corpus side of round 2 (N): the 13 example and pattern rows, the kernel's use of
the structured facilities (F.7, E.9), the plan lint, plans composed under a selected lease (the
integrator's decision on WS-F3.6's question 3) and the getting-started section. Where the record
left a choice, the smallest the specification allows was taken.

**The examples and patterns (M.1; `corpus/Examples-ProgrammingModel`, narratives in
`docs/understand/programming-model/`).** One class per example, each test carrying its row's pragma:
`Example01PrivateNodeInBorrowedSlot`, `Example02AllocationLeaseGrowth`,
`Example03FailureKeepsInsertedNode`, `Example08SafeCallableInCollection`,
`Example12RecursiveConstruction`, `Example13DepthExhaustion`, `Example14PartialProgress`,
`Example23PartitionedInitialization` (E-33.6-23 and R-4.23.9-01), `Example27DelegationPolicies`,
`Example28LocalConstruction` (E-33.6-28, two tests, and R-4.22.12.5-01) and
`Example29MinimalFailureUnderExhaustion` (`fault-injection`, skipped without the feature before its
scope opens). The pattern class keeps the specification's name, `TreeBuilder`: `build:allocating:`
is §4.22.12.5's pattern (the depth checked before the branch, `buildLocally:` the synchronous
recursion), `parallelBuild:allocating:` §4.22.11 as written; the fixtures are `ExampleGraphNode`
(a variable class with a payload: its indexed child slots are §4.21.1's receiving slot, lent as a
one-slot range or a temporary footprint), `ExampleTreeNode` (records `Processor activeProcess` at
`new` and counts its subtree in `children:` by reading the child nodes, so a test observes which
logical process built every node and that a builder read its consolidated children),
`ExampleTreePlan` (a value whose children sit in a read-only Array, so a plan crosses into every
callback), `ExampleFault` (a child reports a refusal as a Symbol) and `ExampleContext` (a boot-time
`DynamicBinding`). Choices:

- *Example 1* lends an exclusive range (the row's form): the child's private node is refused with
  `BoundaryViolation` before the store, slot 2 (not lent) is `OwnershipError`, a value may be
  stored. *Example 2* observes region membership by registering a range of the installed node and
  identity by `==` with the child's result. *Example 3* fails after the insertion; its `ensure:`
  runs before the join's `ScopeFailure`.
- *Example 8* answers Associations from its callbacks: a fresh Array of the callback's own is not
  admissible for the invoker (§11.4), which the first draft showed as a `CollectionFailure`.
- *Example 12* grants the plan's height (the known-depth policy); every one of the fifteen nodes is
  built by its own callback process, and ranges of the result collections register in the owner's
  region. *Example 13* gives the builder depth 0: `parallelBuild:` and a logging collection are both
  refused before acceptance, leases and scopes unchanged, the lease intact, the local fallback
  succeeds.
- *Example 14* cannot use `TreeBuilder`, which installs only results: its builder installs every
  node at once into a slot its parent lent it as a temporary footprint (§4.23 inside §4.22), with
  the plan `(BorrowRequest exclusiveEach: slots) , (AllocationRequest fromLease: growth named:
  #growth)` composed under the lease. The failing builder waits until its siblings have installed
  their nodes: a failure cancels unfinished siblings (§11.6), so without the wait the partial
  progress shown would depend on the schedule.
- *Example 23*'s pattern method is §4.23.9's code with one `under:` plan (`buffer` and `input` are
  assign-once bindings) and Intervals as partitions, their `{ first. size }` pairs as
  specifications; the out-of-range write of R-4.23.9-01 is refused with `OwnershipError` (the slot
  is lent to the next callback) and every callback completes.
- *Example 28*'s second test demonstrates five of §4.22.12.6's differences (process identity,
  dynamic context, handler boundaries, failure aggregation, non-local return); which of several
  failing callbacks failed before the others were cancelled is schedule-dependent, so the test
  asserts the form of the `CollectionFailure`, not its membership (E-33.6-25's point, stage 6).
- *Example 29*'s minimal record answers `reason` `#encodingExhaustion` and `origin` the child's pid;
  the lease count is back where it was when the join's `ScopeFailure` is handled.

**Kernel adoption (F.7, E.9).**

- `arrayAsReadOnlyCopy` (`mt_interp::structured`): the receiver read through the barrier as a whole
  (`resolve_object`, `OwnershipError` before any effect), the copy allocated as a runtime object of
  the home region whatever is selected (C.2) and then tagged `Tag::VALUE`. It belongs to no domain
  and launders nothing: the boundary engine descends into a tag-1 object, so each element is
  validated wherever the copy crosses, a store of it under a lease included. A read-only object is
  its own `copy` (the `shallowCopy` primitive answers a tag-1 receiver), which `Array`'s class
  comment had said otherwise; it now names `Array withAll:` for a writable copy.
- `SequenceableCollection >> parallelSort:` (Kernel-Structured): the sort block converted with
  `asSafeCallable` (`SafeCallable >> asSafeCallable` answers itself), at most 64 read-only slices of
  at least 64 elements sorted by `parallelCollect:` callbacks with `sorted:` (each answering
  `asReadOnlyCopy`), and a pairwise stable merge in the invoking process. A process-owned element
  is refused at the admission (`BoundaryViolation`), an error of the sort block is a
  `CollectionFailure`.
- `TestRunner isolated` runs each test as the single fork of a `TaskScope` of its own and records
  the fork's `Outcome` (`ScopedResult >> outcome`; the join's `ScopeFailure` caught, so the exit does
  not signal it again). **Departure:** the scope's owner is a `Task` the runner awaits as data
  (`TestRunner class >> outcomeOfCase:selector:`), not the runner's process. A scope delivers a
  cancelled child's outcome to its owner as outcome-mediated cancellation (§10.7, §8.8), which no
  handler stops, so a test that ends cancelled would cancel the run; through the task it is
  recorded as an error and the run goes on (`TestRunnerTest`, with `TestRunnerScopeFixture`).
  `TestCase >> runCase` reports a `ScopeFailure` whose cause is a `TestFailure` or a `TestSkipped`
  — an assertion or a skip inside a scope the test opens (§10.8) — as that failure or skip, in
  every runner and under `manytalk test`'s host driver. SUnit requires Kernel-Structured. *(Since D245 it reads
  the children's failures too: the amendment of 2026-12-31.)*
- `DynamicBinding`'s class comment states E.9's inheritable bindings: a binding whose value passes
  the child's boundary rule is inherited (for a structured child, storage its plan lends counts),
  any other shows its default; independent children snapshot at creation, structured children
  start from their operation's one snapshot.

**The plan lint (N; compatibility row 31).** `plan-selector` covers the specification's M4 forms on
the structured operations (`fork:`, `forkAll:`, the parallel collection operations and the
reductions), with or without a snapshot facet: `fork:borrowing:` (§4.15.3),
`fork:snapshotting:borrowing:allocating:` (§4.21.11), `parallelCollect:allocatingFrom:named:`
(§4.22.11; two keyword parts, one facet) and `parallelDo:snapshotting:borrowingDisjoint:` (§4.23.9).
`--fix` makes one `under:` plan: a brace array's elements as they are, `borrowingDisjoint: r` →
`BorrowRequest exclusiveEach: r`, `allocatingFrom: g named: n` → `AllocationRequest fromLease: g
named: n`, composed with `,` in plan order, a remaining snapshot first as `#(n) asCapturePlan`; a
facet that is no brace array keeps `CapturePlan snapshotting:borrowing:allocating:`; an empty
facet gives the plain message. Unknown facet keywords, mixed opaque facets and effect-reordering
rewrites are reported without a fix; `TreeBuilder build: plan allocating: growth` and other
non-operations stay unreported. The corpus has no such selector.

**Plans assembled under a selected lease (the integrator's decision; found unsound as stated).**
The decision asked `under:` to read a plan's container with the issuer's authority and copy its
requests, so that a brace Array or a `CapturePlan` assembled inside `allocateDuring:` works. The
refusal is not in `under:`: a request from a lease (holding a holder-bound `AllocationLease`) or a
disjoint plan's request (holding an Array the issuer owns) is refused at the program's own store
into the fresh container — `{ request }` is `Array with:`, an `at:put:` into storage of the
destination, validated by B.4 step 5 — before `under:` runs. Making that store succeed would put an
owner-bound capability or the issuer's private storage into the destination's graph (§4.21.7: not
"owner-bound capabilities disguised as ordinary data"), and B.4 step 5's unwalked admission of the
destination's own objects rests on every such store being validated. So the refusal stays, and:

- every plan the kernel makes is made in the process's own region whatever allocation domain is
  selected, as the requests already were (WS-F3.6): `CapturePlan snapshotting:borrowing:allocating:`
  (and so `snapshotting:` and `Array >> asCapturePlan`), `CapturePlan >> ,`, `CapturePlan build:`
  with the `CapturePlanBuilder`'s collections (its block runs in the caller's domain), and the
  requests' `asCapturePlan`; `BorrowRequest >> ,` and `AllocationRequest >> ,` compose from a
  request, so ADR-013 §2's `(BorrowRequest exclusive: q) , (AllocationRequest into: r named: #g)`
  holds as written — a builder composes its descendants' plans while it allocates (example 14);
- a plan's facets are read-only Arrays (`asReadOnlyCopy`), so a plan of names is a shareable
  constant however it was made (ADR-013 open question 4, answered as F.7 announced), and nobody can
  change a facet under a plan;
- the refused store of a plan or a request under a lease reports `Violation::PlanUnderLease`
  (`mt_authority::boundary`, a reporting variant: the verdict is the walk's), whose text says
  "assemble the plan outside the lease selection — compose it with , or CapturePlan build: …";
  `BoundaryKinds` lists the request classes and `CapturePlan` (added by name, as `RegionControl`
  is).

**Getting started.** `docs/learn/getting-started.md` section 8 shows a scope with forks (and a child's
failure delivered as a `ScopeFailure`), a collection under a read-only whole-region borrow (and
the same collection refused without it) and an allocation lease growing an owner's Array; every
snippet was run with `manytalk run --eval`.

**What the examples revealed.** No example needed the runtime to answer differently. Two
observations for the owning streams: (1) an empty collection or reduction does not validate its
plan — `#() parallelCollect: b under: (BorrowRequest exclusive: anUnregisteredFootprint)` and an
`exclusiveEach:` of two footprints over no position answer `#()`, where one position is refused
(`InvalidFootprint`, `InvalidArgument`); §11.2 establishes the plan "before callbacks begin" and
F.2 answers empty input after the cancellation point only, so whether an empty operation must
refuse an invalid plan is WS-F3's (or the administrator's) to decide — at depth 0, `#()
parallelCollect: … under: (AllocationRequest fromLease: …)` answering `#()` is what §4.22.11's
builder needs at its leaves; (2) a callback's unhandled exception prints its report to standard
error before the collection's failure is delivered, which every structured example shows in
`manytalk test`'s output.

**Verification** (2026-10-18, on main's d9ff12b, 16-core Apple Silicon, other streams building
meanwhile). `scripts/check.sh`; the whole suite 892 tests — 864 passing, 28 skipped (27 without
the cargo feature, and example 29) — under `manytalk test` and under `manytalk test --parallel`,
and all 892 passing in the fault-injection build; `Examples-ProgrammingModel`, `ParallelSortTest`,
`TestRunnerTest` and `CapturePlanTest` (45 tests) over 100 reference and 100 parallel seeds, in
the plain and in the fault-injection build; the same 45 under `MANYTALK_GC_STRESS` in debug
builds — at every allocation under the reference executor (`ParallelSortTest` and
`TestRunnerTest` 388 s), at every third under the parallel executor over seeds 1–3 (848 s) — and
example 29 in the fault-injection build both ways; the seed-7 `manytalk test --filter Scheduler`
output, checkpoint trace included, identical to d9ff12b's; `manytalk lint corpus` (no finding)
and `manytalk convert corpus` (nothing to change); `conformance_sync.py --check`,
`spec_matrix.py --check` and `stage_plan.py --stage 4 --check` (the tool test that pinned the 13
example rows as unlinked now expects every row linked). The stage-4 gate of docs/maintain/conformance.md
at 100 seeds, as a dry run — the plain and fault-injection reference runs, the Rust rows, both
soaks (499 and 78 tests) and `MT_SOAK_SEEDS=100` — reported `stage gate 4 passed: all 173 row(s)
passing` and `soak gate passed`, the 13 rows of WS-C5 and F-34.3-137 moving `planned → passing`;
nothing was written: round 3 ingests the 1000-seed gate.

**Questions for the administrator (WS-C5).** (1) An empty structured operation does not validate its
plan (observation 1 above): should it refuse an invalid plan as a non-empty one does? (2)
`TestRunner isolated` gives each test's scope a `Task` of its own so that a cancelled test cannot
cancel the run; the alternative — the runner's process owning the scope, a cancelled test then
ending the run as it does in the in-process mode — is the administrator's to prefer. (3) The
integrator's reading of WS-F3.6's question 3 could not be built soundly (above): is "plans made by
the kernel in the own region, the program's own containers refused with a message" the rule to keep?

## Implementation notes (WS-A7, slice A7.3, 2026-10-18)

Slice A7.3 is G.5's exit measurement and the levers it needed, on main's 942cbf5 (WS-F3.6), then
d9ff12b and e7f87a0 (WS-C5) merged before the commit. The figures are in Evidence ("G.5, the exit
measurement"); the criterion is met: 10 µs bodies reach 10.3× on 15 workers from one invoking
process (2.9× before), and an invocation costs 0.54 µs on one parallel worker (1.96 µs before).

*What the profile showed* (macOS `sample` of G.5's program on 1 and 15 workers, before):

- the scope slab's one lock, taken eight times per invocation — four times to materialise it,
  once to spend its tag credit, once each for its result rule, its judgement and its settlement —:
  43 % of the workers' samples waited for it on 15 workers;
- per invocation, scheduler-wide state every worker wrote: the pool's injection queue (`spawn`
  sends a non-spinning creator's children there), the live and forgotten counts, a checkpoint
  pass's shared name record (its reference count and arrival epoch), the retirement batches that
  every worker finding one due ran at once, each taking the slot table's 64 shard locks; the symbol
  lock of the entry selector's lookup; a fresh native process, slot, slot mutex and cancellation
  word per invocation;
- and, behind all of it, the invoker's snapshot of `(1 to: k)`: the method body's `asArray`, at
  Smalltalk speed about half a microsecond per position, serial on the invoker. With every other
  lever in place a collection over an Interval peaked at about 1.2 million invocations a second
  whatever the number of workers; over an Array it reached 4.9 million.

*What changed* — none of it observable but the corrections named:

- **The operation cache** (`mt_interp::invocations`): each worker's interpreter keeps the
  `OperationView` of the few operations it materialises or settles — kind, owner, band, pool,
  cancellation word, pid block, the per-position operands, consumers, endpoints and plan leases
  (`Arc` slices the record shares, never copied) and the operation's oops — read once under the
  slab's lock (`Ledger::operation_view`) and emptied at every collection, as the method cache is.
  Materialisation, `result_rule`, `judge_result` (which asks the tables which lease holds the
  result Array only when it was fresh storage at the read: storage allocated before cannot become
  fresh later) and `settle_structured_member` read it without the lock. The entry selectors are
  interned once per collection cycle and their method comes from the method cache (whose code
  epoch sees a redefinition), where every invocation looked the selector up in the symbol table.
- **Successes settle without the lock.** A collection's or reduction's per-position states and
  every scope's unsettled count (`MemberStates`) are shared by the record and the views; a
  `parallelCollect:`'s or `parallelDo:`'s invocation that succeeded settles by one
  compare-and-swap of its position (`Running` to `Succeeded`, which no other step changes) and one
  decrement (`Ledger::settle_succeeded`); only the settlement that takes the count to zero locks
  the slab, to record the outcome and wake the owner. Failures, cancellations, reductions and
  chained (sequentially lent) positions settle under the lock as before, and whichever step finds
  the count at zero there records once.
- **An invocation holds no tag credit of its own.** Its home region, should it allocate in its
  default domain, spends one of its operation's credits (`Interpreter::create_home`,
  `Ledger::spend_scope_credit`), so no credit moves per invocation; the operation hands its unspent
  ones back when its record is freed, as before. The budget's `credits` count stays higher while
  an operation runs (it never was observable from Smalltalk).
- **The re-armed native process** (G.4's first lever): a settled invocation's
  `mt_process::Process` stays with the worker that settled it (up to 32) and is re-armed for the
  next invocation it materialises (`Process::rearm`, exhaustive over the fields, keeping the vectors'
  capacity and counting frame generations on; `Cancellation::rearm_sticky` keeps the operation's
  word rather than cloning it again — its reference count, like every count the workers of one
  operation share, is not touched per invocation). G.4 put the process with the driver; it sits
  with the worker, which is where a driver runs.
- **A driver runs what it claims** (parallel mode; `Executor::run_claimed`): each claimed
  position is materialised just before it runs, at once on the driver's worker, for one quantum,
  in a slot that is `Running` from the start (`Scheduler::install_running`), so a wake is
  remembered and every listing shows it as any running process. One that settles within the
  quantum is done; one that yields or parks becomes an ordinary scheduled process and the
  positions the driver still held are materialised at once as processes runnable on its worker
  (`Scheduler::spawn_local`), where thieves take them — G.1's rule that no claimed position waits
  behind an invocation that waits or spins. The reference executor keeps A7.2's driver step (one
  position, materialised as a runnable process), so a seed decides every interleaving as before
  and the seed-7 trace is unchanged. An inline run is not one of the scheduler's `live` count
  while it runs — its driver, live and running, stands for it —; it is counted the moment it
  yields or parks (`requeue`, `park`), before anything can queue it.
- **Scheduler state per worker.** A forgotten slot is re-used by its thread's next spawn (64
  kept); the forgotten count is published per worker in steps of 32 (the retirement threshold is
  approximate; a forced batch takes whatever is pending); the counters every spawn, pick and
  settlement writes and each worker's deque sit alone on 128-byte lines; one retirement batch
  runs at a time (a forced one waits for it) — *amended at M4's close*: one more per further
  threshold of pending pids, see "Implementation notes (integrator, M4 close)"; a parallel-mode
  pass of an unscripted checkpoint (`Scheduler::pass_if_unscripted`, from `Checkpoint reach:`
  before the process's name and frame are worked out) meets its name in the worker's own log, writes the shared arrival epoch only when it
  changes and keeps a per-worker copy of the spelling.
- **Leases.** A settling child or invocation returns its leases by its own pid
  (`Interpreter::return_all_of`) instead of looking it up in its record, and the lease table keeps
  its holders in a bucket filter (`HolderFilter`, 4096 buckets, counted where chain heads come and
  go), so a pid that holds nothing — every invocation under a read-only plan, whose footprint is the
  operation's one grant held under the invoker's pid — is answered without the lease lock, where
  each settlement took it three times.
- **The admission enumerates an Interval** (`collectionRun`, `reductionRun`): an instance of
  `Interval` itself (a subclass may enumerate otherwise) whose fields are small integers is
  snapshot by the primitive in its do: order — start, then start + step while within stop —,
  up to 2²⁶ positions; any other receiver is converted by the method body as before. A
  correction follows: `parallelDo:` answers its receiver, the corpus-defined completion value
  (§11.6), also for an Interval — and the method bodies now answer the receiver for every
  receiver they snapshot (`Collection >> privateParallel:kind:plan:`, `ValueSequence`'s), where
  they answered the snapshot Array.
- **A collection's read-only footprint is resolved once** (`resolve_borrows`): it is the one grant
  WS-F3.6 made of it, and the per-position copies were validated each against every earlier one
  for the same verdict — quadratic in the positions (12 s to admit 100 000 positions under
  `BorrowRequest readOnly:`, 0.1 s after). `BorrowPlan` lists the one grant;
  `plans_are_resolved_by_assignment_and_sequential_lending_reuses_one_record` (WS-A6's test) says
  so.

*Not taken.* G.4's second lever, a `Process` object created only when observed: every invocation
of G.5's program captures `l`, so its private environment is a synthetic `Context` whose
`PROCESS` slot names the `Process` object, which the non-local-return checks compare; deferring
the object would need an indirection in every context, and the criterion is met without it (the
object costs one 40-byte allocation per invocation). G.4's other levers — a per-value verdict
cache, sharding the authority tables' lock, per-worker reservation caches, parallel copying —
were not needed either: the judgement of a result, the tables and the collector were not in the
profile's top entries after the changes above.
(Since slice WS-K91, ADR-011's amendment governs: G.5's callback, over the immutable binding `l`,
runs every invocation in one shared, read-only environment, built with the template, of no process.)

*What remains* on 15 workers (profile after): the interpretation itself — the bytecode fetch
through the barrier (`bytes_trusted`) is a quarter of a worker's step time, inline and in an
invocation alike —, the entry method (`privateCallback:`, the `#callbackStarted` pass, the
activation's private environment), the slot table's insert and removal per invocation, and the
collector's stop-the-world pauses (about 3 % of the workers' time).

*Touched outside WS-A7's files:* WS-F3's `structured.rs` (materialisation, the settlement
helpers, the admission's Interval) and scope records (`Arc` slices, `MemberStates`,
`OperationView`), the corpus's `privateParallel:kind:plan:` fallbacks and
`ParallelCollectionTest`; WS-A6's `resolve_borrows`, `return_all_leases` and lease table
(`HolderFilter`), and its test `plans_are_resolved_by_assignment_and_sequential_lending_reuses_one_record`.

Tests: `mt-ledger` (a collection's successes settle without the lock, the last records, a failure
among them arbitrates under it), `mt-process` (a re-armed process is new but for its capacities
and generations), `mt-sched` (an inline run joins the live count only when it outlives its driver
step; a forgotten slot is re-used; a local spawn stays on its worker), `mt-interp`'s executor tests
under the parallel executor — four workers, one worker, three workers under collector stress at
every third allocation: collections, `parallelDo:` answering its Interval, a fold, an invocation
that sleeps and looks for a flag a later one sets, and afterwards no record, driver, live process
or tag credit left —, and `ParallelCollectionTest` (+3: an Interval enumerated in its do: order,
including a fraction step and the reductions; `parallelDo:` answering any receiver itself; an
invocation that waits letting the rest of its driver's claim start). The suite passes under both
executors, over parallel seeds 1..200, in the fault-injection build, and the new tests under
`MANYTALK_GC_STRESS` in debug builds; `manytalk test --filter Scheduler --seed 7` prints the same
trace as e7f87a0.

## Implementation notes (WS-A7, slice A7.4, 2026-10-18)

The integrator's decision on slice A7.1's question for the administrator ("What a soak keeps") and
on WS-F3's measurement (about 47 such regions per soak seed kept with their controls): G.3 also
retires **managed discards** and **sealed regions whose owner can no longer unseal them**, each
retired tag keeping what its answers need.

- **What retires.** A batch's candidates (`AuthorityTables::retirement_candidates`) are the
  regions of the forgotten processes' and gone actors' domains outside escrow — sealed ones
  included now: a unit is unsealed by its owner only (§4.17.3), so a unit a gone owner defined and
  never dissolved, or claimed into its domain and never unsealed, is sealed for good — and every
  managed discard, whoever owned it, since nobody can ever hold it again (§4.20.1). A region in
  escrow stays (its endpoint may still be claimed; an abandoned one discards it, and the discard
  retires at the next batch), and so do shared and runtime regions and every region a live grant
  names (WS-A6's guard). A restore's placeholder regions (`retire_regions`, discards owning no
  subdivision) retire with the first batch (since 2026-12-27 there are none: G.3 as amended); a
  region's retirement removes only the subdivisions that are its own.
- **What a retired tag keeps.** Two bits, its region's kind — a process's, an actor's or a
  discard's (`RetiredKind::Discarded`, new) — and a third, whether the region was sealed; a retired
  region id keeps one bit, sealed. So the boundary engine classifies a retired discard's objects
  `Discarded` and a retired sealed region's as its owner's kind, as before; the barrier answers
  `OwnershipError` for every retired tag, as it did for those regions (escrowed and discarded units
  and other owners' regions all fail before contents); `AuthorityTables::is_sealed` answers true
  for a tag of a region that retired sealed (the allocation and structural-change checks that ask
  it run after an ownership check anyway); and `AuthorityTables::region_is_sealed` — what
  `RegionDescriptor >> isSealed` (`regionIsSealed`) asks — answers a retired region's bit, so a
  `TransferUnit`'s `isSealed` and the error bodies that consult it (`unseal`'s,
  `TransferResult root:unit:`'s) answer as before. A managed discard repeated on a retired sealed
  region is the no-op it was (`AuthorityTables::discard`); two of its answers differ once a
  region retired, neither reachable — only endpoint records call it, for a unit in escrow or of
  its live producer —: a restore's placeholder id answers `TransferStateError` (it was the
  no-op), and a gone owner's sealed unit the no-op whatever unit id is given (the discard was
  for its own id only). An actor envelope naming a retired region's unit is refused with
  `OwnershipError`, as before the batch ran (`check_envelope`: the sender is not the gone
  owner), where an id never issued stays `TransferStateError`. The bits are not saved with an
  image: as for A7.1's kind bit, a restored image's retired tags read as a process's, as unknown
  tags always have.
- **The batch's trigger.** A7.3 publishes each worker's forgotten pids to the scheduler's count in
  steps of 32; a worker that asks the count (`Scheduler::forgotten_count`, at every scheduling
  decision) now publishes its own first, so a batch that is due starts at most what the other
  workers forgot since their last decision late. With the steps alone, Evidence's soak peaked at
  849 live regions on 15 workers (453 now), and under collector stress the new SUnit test
  overshot its bound.
- **What a soak keeps.** Escrowed units and the live programs' regions. The program of
  Evidence's "Regions after A7.4" — rounds of 20 units children left sealed, 20 transfers
  abandoned once ready (managed discards) and 20 units children claimed and left sealed — keeps
  its live regions within a batch of where they were (at most 429 under the reference executor,
  453 on 15 workers, over 300 rounds) where they grew by about 66 a round before (19 774 after 300
  rounds); the whole suite over 100 parallel seeds ends with 5 live regions, where it kept 8 010.

Tests: `mt-authority` (sealed units and discards retire keeping every answer — the barrier,
`is_sealed`, the kinds, a descriptor's `isSealed` —, an escrowed unit stays, a restore's
placeholders own no subdivision; the batch of A7.1's test now takes the forgotten owner's sealed
region; the boundary engine classifies a retired discard `Discarded` and a retired sealed region
as before; `retire_owners` retires discards with any batch and sealed regions with their owner),
`mt-facilities` (a unit a child left sealed and a managed discard retire with the next batch; the
unit's `isSealed`, its region's and `unseal`'s `OwnershipError` answer as before),
`mt-sched` (a worker asking the forgotten count publishes its own pids) and
`ConcurrencyFacilitiesTest` (30 rounds of 20 sealed units, 20 discards and 20 claimed units keep
the live regions less than twice a batch and 200 above where they were — a child here leaves up to
two regions; the kept unit answers `isSealed` — it fails on the A7.3 commit, at 1905 live
regions). The suite (896 tests: 868 passing, 28 skipped) passes under both executors and whole
in the fault-injection build under both, and over parallel seeds 1..100;
`ConcurrencyFacilitiesTest` passes over seeds 1..100 under each executor and the new test under
`MANYTALK_GC_STRESS=3` in debug builds under each; `manytalk test --filter Scheduler --seed 7`
prints the same trace as e7f87a0.

## Implementation notes (integrator, round 3, 2026-10-18)

Round 3 merged WS-C5 (main e7f87a0) and WS-A7's round 2 (main 60a614e), each after the whole
verification — `scripts/check.sh`, the suite under both executors and in the fault-injection
build, the seed-7 `--filter Scheduler` trace (unchanged), the new tests over 100 seeds of each
executor, `stage_plan.py --stage 4 --check` and `conformance_sync.py --check` — and answered the
questions those streams left to the integrator.

**An empty operation checks what its plan declares** (WS-C5's question 1; *superseded in 0.10.0* by
"Amendment: empty input judged as any other, and the place of a transfer collection's result"; the
delegation depth its argument rests on went with A9.3). §11.2 establishes "a
declared authority plan" and the "captured callback inputs" before callbacks begin, whatever the
input's size; F.2 answered empty input after the cancellation point only, so `#()
parallelCollect: b under: (BorrowRequest exclusiveEach: { f. g })` answered `#()` where `#(1)` is
refused. A first cut checked the whole plan over empty input, each footprint and request for a
stand-in holder; it broke §4.22.11 as written. The pattern's builder runs `plan children
parallelCollect: … allocatingFrom: growth named: #growth` at every node, the leaves included, and
the bound counts the delegation edges below the accepted lease (§4.22.12.1: a depth-zero lease
"cannot issue another allocation lease" — it may still do everything else), so a tree of height
*h* is built under depth *h*, its leaves holding depth-zero leases while they run an empty
collection under a descendant request. Checked for a stand-in, that request is
`AllocationDelegationDepthExceeded` at every leaf, and the pattern would need depth *h* + 1. The
rule built separates what a plan *declares* from what it would *lend or issue*:

- Checked over empty input as over any input (`refuse_plan_without_positions` in
  `mt-interp`'s `structured.rs`, before the cancellation point): the requests' form (a
  `BorrowRequest`, its mode, delegation and assignment, no lexical cell, one sequential lending
  at most), `exclusiveEach:`'s one footprint per position — none over empty input
  (`BorrowAssignment::Collection(0)` in `resolve_borrows`) —, and the capture plan's names and
  snapshots (`resolve_structured_plan`): `InvalidArgument`, `InvalidCapture`.
- Judged for a holder only, so never over empty input: the issuer's authority over a footprint
  and the footprint's validity (§4.15.3 step 1 — validation of a grant, and an empty operation
  makes none), an exclusive footprint lent to several positions (none), an allocation request's
  source, depth, quota and destination (§4.21.3, §4.22.12: conditions of issuing a lease), and
  the captures' admissibility (§7: nothing crosses). `#() parallelCollect: b under:
  (BorrowRequest exclusive: aDeadFootprint)` answers `#()`, as `#() parallelDo: b under:
  (AllocationRequest into: aSealedRegion named: #g)` does; `#(1)` refuses both before any
  callback runs.

`forkAll: #()` is unchanged: it accepts no child and its plan's requests resolve for none (an
exclusive `#single` footprint is refused there with B.7's message for several children, as
before). `StructuredPlanTest >> testAnEmptyOperationChecksWhatItsPlanDeclares` covered both sides,
the leaf of §4.22.11 included (a fork whose lease has no depth left: an empty collection under a
descendant request answers, `#(1)` is `AllocationDelegationDepthExceeded`); it fails on main
60a614e. The suite is 897 tests: 869 passing and 28 skipped under each executor, all 897 passing
in the fault-injection build. *Question for the administrator:* should an empty operation also judge
what its plan would lend or issue? The default is no: the spec's recursive pattern depends on it.

**WS-C5's question 3, the plan rule — accepted.** The integrator's reading of WS-F3.6's question 3
(`under:` reading a container assembled under a lease with the issuer's authority) could not be
built: the program's own store of a request into fresh storage is refused first, as B.4 step 5
requires — the destination's graph may not hold a holder-bound lease handle or the issuer's
private storage (§4.21.7). The rule WS-C5 built stands: the kernel makes every plan in the
process's own region whatever allocation domain is selected, a container the program allocates
under the lease stays refused, with `Violation::PlanUnderLease`'s message.

**WS-C5's question 2** (`TestRunner isolated`: a `Task` owns each test's scope, so a cancelled
test is recorded as an error and the run goes on) is the administrator's to prefer; as built until
then.

## Implementation notes (integrator, M4 close: the overloaded soak, 2026-10-19)

The stage-4 gate's 1000-seed soak passed but for `RuntimeTablesTest >>
testDefinitionsAndInterningInterleave` (seeds 137, 319 and 636, a bare "Assertion failed"). A
reproduction ran two soaks of the selection at once on the 16 cores, 30 worker threads and a load
near 100, and found four more things, none of them a matrix row:

1. **A timed-out seed's processes kept running.** `manytalk test` shares one session across every
   test and seed, and a test whose process did not settle — a timeout, a deadlock, an exhausted
   step budget — left its processes where they were. `ConcurrencyFacilitiesTest >>
   testUnitsLeftSealedAndDiscardsRetireWithTheirOwners` stops the world for every claim and
   managed discard (about 1800 times a seed). Under the load one seed passed the 10 s limit, its
   processes went on stopping the world beside the next seed, the next one timed out too, and the
   pile grew faster than it drained: both runs spun for two hours in `Heap::quiesce` and
   `Handshake` without printing a line. With a short `--timeout` on a quiet machine the effect is
   visible as failing seeds in clusters. Now the runner cancels what such a test left — its own
   process and every independent child started after it (`Ledger::request_cancel_since`, actor
   messages excepted), §8.1: delivered at each process's next cancellation point, `ensure:` blocks
   running — and runs them for the test's time limit again; should some still live then, the
   test's remaining seeds are not run and its message says so (`crates/manytalk/src/test.rs`).
2. **The handshake's waits never yielded.** ADR-011 A.2's waiters spin and never sleep, which is
   right while every worker has a core. With more runnable threads than cores the thread a round
   waits for may be off its core, and the waiters spinning on theirs keep it there: under 32
   busy loops the test above took 0.3 s a seed and timed out now and then (0.05 s on a quiet
   machine). The waits — a parked worker's, the leader's for the parked ones and for their
   release, a requester's for leadership, an idle worker's wake — now spin 256 looks and then
   yield the thread between looks, as the idle loop and the versioned cell's hold wait already
   did (`mt_heap::handshake::Backoff`; ADR-011 amended). Under the same busy loops the test passed
   1000 seeds; on a quiet machine the stage-2 to stage-4 concurrency selection and G.5's criterion
   case (10 µs bodies: about 10× on 15 workers, 0.6 µs per invocation on one) time as before.
3. **A retirement batch held the next one back while its worker was away.** Batches run one at
   a time (slice A7.3) and take about 16 µs; under the busy loops the system descheduled a
   batch's worker for up to 21 ms, every other worker skipped its batch meanwhile, and
   `testRegionsOfForgottenChildrenRetire` saw 449 to 749 live regions where it allows a batch and
   a round (406). G.3 is amended: while a batch runs another may start once the pending pids reach
   twice the threshold, and one more per further threshold (`Interpreter::retire_settled`); a
   forced batch still runs alone. A stalled worker now holds retirement back by a threshold, not
   for as long as it is away, and both retirement tests allow for one batch held back that way —
   two batches and a round, or four and a round where every child leaves two regions — which
   still tells retirement from the leak they guard against (a region per child, 1000 and 1800).
4. **A test's own race.** `ActorTest >> testRejectingMailboxRefusesWhenFull` sent its last
   message to the rejecting mailbox of capacity 1 and settled the actor at once with requests:
   until that message's turn started a request was refused, as C-6-007 requires, and nothing
   handled the `MailboxFull`. It now waits for the message in the log.

`RuntimeTablesTest >> testDefinitionsAndInterningInterleave` is not explained: the reproductions
never reached it (16,000 filtered seeds and 200 instrumented suite runs passed), and the code it
exercises — interning under the world's symbol lock, class publication with the world stopped,
the class table — was re-read without finding a fault. Its assertions now say what they saw, so
a recurrence names the check; the gate re-run at M4's close records whether it recurs.

## Verification at M4's close (integrator, 2026-10-19)

Main 49d9a9a, after the merges of WS-A5, M4.0, WS-K2, WS-A6, WS-D4 (rounds 1 and 2), WS-A7
(A7.1–A7.4), WS-F3 (F3.1–F3.6), WS-A8 (A8.1–A8.5), WS-E5, WS-K3 and WS-C5 and the integrator's
round 3, on a quiet 16-core Apple Silicon machine: `scripts/check.sh` green; the whole suite 897
tests, 869 passing and 28 skipped (the fault-injection tests), under `manytalk test` and under
`manytalk test --parallel`, all 897 passing in the fault-injection build; the seed-7 scheduler
trace unchanged; the stage-4 gate of `docs/maintain/conformance.md` at `--require-soak 1000` — the soak
selection of 500 tests over 1000 parallel seeds in 818 s with a 233 MB peak, the fault-injection
build's 78 tests over 1000 seeds in 47 s, the Rust rows and the companion with `MT_SOAK_SEEDS=1000`
— passing all 173 rows of stages 1 to 4, ingested (14 rows `planned → passing`); `stage_plan.py
--check` for stages 2 to 4 and `conformance_sync.py --check` agree; `tools/browser_check.py`
single, `--two-tabs` (the second tab answered in 22 ms while the first evaluated for 3.4 s),
`--actor-cycle` and `--regions` against a server of its own. G.5's exit measurement, the criterion
case of open question 1 (10 µs bodies, 100 000 invocations of 50 additions each, medians of three
at a load of 2.5–3): one `parallelCollect:` 10.2× on 15 workers and 0.60 µs of overhead per
invocation on one worker; `parallelDo:` 10.3× and 0.67 µs. The first gate run, on a machine loaded
by two concurrent reproductions, and what those reproductions found are in "Implementation notes
(integrator, M4 close)".

The questions for the administrator, beside the open questions above (defaults apply):

- **The six open questions** — the G.5 number (met: 10.2× and 0.6 µs against 8× and 1 µs),
  borrowed lexical cells rejected (B.9), the inheritance rule of dynamic bindings (E.9), `Pool`
  deferred again, the in-image compiler's `parallelCollect:` in M7, reissuing retired tags in M7.
- **The empty operation** (round 3; WS-C5's question 1): it checks what its plan declares;
  should it also judge what the plan would lend or issue? Default no — §4.22.11's builders depend
  on it at their leaves.
- **`TestRunner isolated`** (WS-C5's question 2): a `Task` owns each test's scope, so a cancelled
  test is recorded and the run goes on; the runner's process could own the scope instead.
- **Plans assembled under a lease** (WS-C5's question 3, WS-F3.6's question 3): the kernel makes
  every plan in the process's own region; a container the program allocates under the lease stays
  refused, with `Violation::PlanUnderLease`'s message. Accepted by the integrator.
- **Lease records** (WS-A6's question 2): a returned lease's record is freed at its return, not at
  its holder's settlement. As built. Its question 1 — one read-only grant per collection — was
  built in F3.6.
- **A callback's unhandled exception** (WS-C5's observation 2) prints its report to standard error
  before the collection's failure is delivered, as every structured example shows in `manytalk
  test`'s output: keep, or report only the failure the invoker receives?
- **The test runner's clean-up** (M4 close): a test that does not settle has its process and every
  independent child started after it cancelled before the next seed, and its remaining seeds are
  skipped if some outlive the cancellation by the time limit.
- **The handshake's waits yield after 256 spins** (M4 close; ADR-011 amended): nobody sleeps, and
  quiet-machine timings are unchanged.
- **A second retirement batch** may start beside one whose worker was descheduled (M4 close; G.3
  amended); the two retirement tests allow for one batch held back.
- **`RuntimeTablesTest >> testDefinitionsAndInterningInterleave`** failed at 3 of 1000 seeds on the
  loaded machine and passed all 1000 of the closing soak; its cause is not known, and its
  assertions now describe what they see.
- From earlier records, still open: WS-A5's (ADR-017 "Amendment (M4 slice 0)": the runner closing
  idle test actors, endpoint holds, `actorCounts` beside `ledgerCounts`; its region records are
  answered by G.3), WS-K2's (ADR-017 "Fix notes (WS-K2)": constant-time `at:` on long ASCII
  strings; the value classes a soak defines per seed) and WS-K3's (ADR-011 "Fix notes (WS-K3)":
  a cancelled sleep dropping its timer; a virtual-clock flag for `manytalk run`).

*Decided at the acceptance review (2026-10-19; roadmap D18), with the record as built and the
amendments made at M4's close:* the six open questions as recommended — the G.5 number met,
borrowed lexical cells rejected, the inheritance rule of dynamic bindings kept, `Pool` deferred,
the in-image compiler's `parallelCollect:` and the reissue of retired tags in M7; an empty
operation judges only what its plan declares; `TestRunner isolated` keeps a `Task`-owned scope per
test; plans are made in the process's own region and containers allocated under a lease stay
refused; a lease record is freed at its return; a callback's unhandled error keeps its report,
revisited with the debugger in M7; the test runner's clean-up, the handshake's yielding waits
(ADR-011) and the second retirement batch (G.3) are accepted; the `RuntimeTablesTest` failure is
watched in M5's soaks. From the earlier records: the runner keeps closing a test's idle actors,
endpoints keep their hold on actor records, `actorCounts` stays beside `ledgerCounts`, and G.3
answered region records (WS-A5); constant-time string indexing goes to M7's performance baseline,
the per-seed value classes are accepted (WS-K2); a cancelled sleep will drop its timer in a later
small fix, and `manytalk run` gets no virtual-clock flag (WS-K3). *The runner's clean-up ended on
2026-10-31 with slice WS-W2.3, by the administrator's decision D47 (question 6): collections reclaim
the idle actors nothing reaches (ADR-023 D.4; ADR-017's amendment of that date).*

**After the specification's revision of 2026-10-19.** The administrator's editorial revision of the
Foundation added eleven bullets to §34.3 (F-34.3-189 to F-34.3-199; `tools/spec_matrix.py` now
keeps every existing identifier). Two belong to stage 4 and join M.1's rows, which are 77 now:
F-34.3-193 (a cancelled future and a scoped result observed before the join) and F-34.3-197 (an
actor terminating while its turn's child borrows actor storage and a transfer is pending),
tested in `ConformanceScopeTest` with the fixture `ConformanceStructuredActor`. The gate passes
with all 177 rows of stages 1 to 4 (`docs/maintain/conformance.md`, "After the specification's revision
of 2026-10-19", which also records a rare leaked endpoint record its first soak met).

## Amendment: default allocation leases and redelegation without a depth (Accepted, 2026-10-19)

Status: Accepted as built (the administrator's approval 2026-10-19, with the record as it stands).
It follows the administrator's review of the ownership facilities (2026-10-19: "child-private
allocations not transferred are garbage by construction"; "the depth bound has a weak rationale")
and the Foundation revision drafted with it, which the administrator approved (2026-10-19: "Changes
in Companion and Foundation approved") and which `spec/` now holds (§4.3, §§4.21–4.23 with §4.22.12
removed, §6.8.11, §7.5's table, §11.4, §11.9.1, §16.6, §27.6.2–27.6.3, §33.1, §33.6, §34.3, §35,
§36; Companion §2.1). It is built as M4's follow-up slice A9 by the integrator ("Implementation
notes (slice A9)" below), and its notes' departure and measurements are part of the accepted record.

**Context.** Since M4 a structured child allocates in a region of its own, which nothing can reach
once it ends unless a transfer carries it out, so a child that grows its owner's graph needs an
allocation plan (C.1–C.4), and recursion needs redelegation bounded by a depth that, by §4.22.12.1's
own account, bounds no resource (C.5; the depth exhaustion of §4.22.12.4–4.22.12.6 and its local
fallback pattern). The revision makes the useful case the default: a structured child allocates
under a **default allocation lease** in the allocation domain its invoker has selected, from which
the invoker reaches what survives after the child settles; private allocation becomes a request;
redelegation is bounded by structured lifetimes alone, and an owner may make a lease
**nondelegable**.

**A9.1 The default allocation lease (§4.3, §4.21.2).** At a structured operation's acceptance
(B.3; a fork, a `forkAll:`, a collection or a reduction) the invoker's current selection decides
each child's default: its innermost explicit selection, or its own default lease, or its home
region (`AuthorityContext::current_selection`). A selected allocation lease that is delegable
makes the default lease its descendant (the parent lease and its quota lease are recorded); a
nondelegable one, and a plan's `AllocationRequest private`, give the children private allocation
(A9.2). The destination is validated with C.1's growth rules at the acceptance, before any effect:
`RegionSealed` for a sealed region, `BorrowConflict` for a live whole-region grant over it that is
read-only or exclusive to another holder, `InvalidFootprint` for such a borrow in the same plan.

*No ledger record and no grant entry.* A collection's positions have no child records (F.3), and a
lease record per child would undo G.4's bulk creation. The default lease is a destination recorded
with the child — `AuthorityContext.default` for a fork's child at materialisation, the operation's
view (G.4) for a collection's or reduction's positions, one per operation — and its fresh storage
is created at the child's first allocation in its default domain, from the tag credit its
admission secured (D.2), exactly as G.3 creates a lazy home region: a subdivision of kind
`Default(pid)` under the recorded parent — the destination region's root, the issuing lease's fresh
subdivision, or the invoker's own default subdivision — with a `DefaultLeaseRecord` (subdivision,
region, domain, `live`, `escaped`, temporary footprints) keyed by the holder's pid. A child that
only computes, writes borrowed storage or allocates under an explicit lease still takes neither a
tag nor the tables' write lock; an allocating child takes one tag, as before. When a default child
forks before it allocated, its default subdivision is created then, from its own credit, so its
children's hang beneath it.

*The barrier* (B.4 step 2, amended). The fresh arm's walk finds the nearest live `Fresh(l)` or
`Default(pid)` subdivision. A `Default` one admits its holder alone, with an ownership verdict
(`Verdict::Owner`, cached as today), and refuses everyone else — the invoker, siblings,
descendants — through every alias, as a lease's fresh storage does (§4.21.5). The holder's stores
there are not validated (§4.21.5 and §4.21.7 as revised): a child's default storage is the
storage it works in, where it keeps what any process keeps in its own — result handles of its
scopes, its leases' handles, blocks, exceptions —, and B.4 step 5's `Recipient::Owner` would
refuse every holder-bound or runtime-protected one of them. Nothing it may store there is unsafe
once the storage passes to the invoker: capabilities stay bound to their principal, a dead
child's closures and contexts are guarded at use (below), and storage the child owned privately
becomes inaccessible when it ends (Companion §1.2). Stores into borrowed storage and into an
explicit lease's fresh storage keep B.4 step 5 (F-34.3-092, F-34.3-096), and so do primitive
fills under a selected lease (C.3); under the default lease `fill_rule` answers `Plain`, as it
did for a child's own region. The fast path is unchanged: no new cache, no new probe.

*Execution objects follow the default domain* (C.2, amended). `Interpreter::runtime_tag` answers
the default lease's tag for a child that has one: its closures, the exceptions it creates or the
runtime signals, a `doesNotUnderstand:` message, capture templates, the descriptors of regions and
units it creates and its reserved `ResourceExhausted` are default storage, never charged to a
quota; a child with a default lease has no home region at all. Contexts and `Process` objects stay
runtime-protected (`Tag::RUNTIME`). `exceptionSignal` records the signal context into an exception
in the signaller's own default storage (it still refuses an explicit lease's). C.2's reason —
nothing that holds a process's private state becomes destination-owned — gives way to two checks
at use, which close a latent race of M2–M4 as well (a borrower evaluating an owner's block found
in a lent slot, or writing an owner's activation through a lent `Context`):

- `Interpreter::activate_block` refuses a closure whose outer context belongs to another process
  when its compiled block's manifest captures a mutable cell — `OwnershipError` before the body
  begins (§6.8.1: a closure's representation grants no authority over its captured cells; §6.8.11
  as revised); a closure whose captures are immutable bindings runs with the evaluating process's
  own authority, and its non-local return finds a foreign home (`CannotReturn`, as before; since
  0.10.0 before the body begins, see "Amendment (A9.1: another process's block)");
- `Context >> tempAt:` and `tempAt:put:` refuse another process's context (`OwnershipError`).

The runtime's own writes into these objects — a closure's receiver, an exception's signal context
— are trusted, so they may refer to storage the child owns privately (a region it created or
claimed); such storage is inaccessible once the child ends (Companion §1.2), through those
references as through any other (§4.21.5 as revised).

*Settlement and consolidation* (C.4). The default lease ends with the child's other leases, inside
settlement proper and allocation-free: `live` cleared (the record stays until the retirement
batch), its temporary footprints invalidated and freed (C.7), and the issuing explicit lease's
count of live default descendants decremented — the ledger record's `default_children`, which
`begin_lease_return`, `push_lease_waiter` and `finish_lease_return` treat like a live sub-lease, so
an explicit return waits for them as for its explicit descendants (B.6), its waiters woken at
zero. The walk then passes the ended subdivision to its parent: the invoker's own default
subdivision, the issuing lease's fresh subdivision, or the region's root, where ownership decides.
Nothing is relabelled or re-parented.

*Results* (E.7, F.4). `validate_result`'s ancestry arm admits the invoker's own default
subdivision and everything beneath it, as it admits an explicit lease's (WS-A8): a builder at any
depth receives its children's nodes, and a root receives them in its region. A reduction's
intermediates are judged for their consumer as before (§12.6): a mutable one is refused.

*Escape and retirement* (G.3, amended). Most children's storage never leaves them: kept as
subdivision records it would grow every long-lived destination by one record per allocating child,
which G.3 exists to prevent. The boundary engine therefore marks a default subdivision **escaped**
whenever it admits an identity object of it — or of a subdivision beneath it — for a target above
it: `validate_result` for the invoker, and `Recipient::Owner` for a store into borrowed storage, an
explicit lease's fresh storage or a default lease's storage of another tag (the marking walks up
from the object's subdivision and stops at the first subdivision on the target's own chain;
`escaped` is atomic, so the read lock suffices). These are the only paths by which a reference into
a child's default storage can leave its subtree: shared storage, actor messages, captures and
transfers refuse process- and actor-owned references, a failure is exported by value, and an
unvalidated store into the child's own default storage only ever stores a reference the child
obtained through one of these paths or allocated itself. The retirement batch of a forgotten child
(`Scheduler::forget_settled`) then retires a default subdivision that never escaped together with
its subtree — records freed, each tag keeping its bits — and drops the record of one that escaped,
which stays a subdivision of its destination until the region retires. A parent's list of children
compacts lazily (in place, when half of it names retired subdivisions), so retiring costs O(1)
amortised.

**A9.2 Private allocation** (`AllocationRequest private`, §4.21.2). A plan element (B.1) whose
`mode` is `#private`: each child of the operation receives no default lease and allocates as before
the revision — a lazy home region (G.3), C.2 unchanged. It may stand beside explicit requests; a
plan names it at most once (`InvalidArgument`).

**A9.3 Nondelegable leases replace the depth** (§4.22.1–4.22.4). `AllocationRequest >>
nondelegable` sets the request's `mode` to `#nondelegable` (the field `allocation_request::DEPTH`
becomes `MODE`: `nil`, `#nondelegable` or `#private`). The tables' `AllocationLeaseRecord.depth`
and the ledger record's depth byte become a `delegable` flag; a `fromLease:` request through a
nondelegable lease is `OwnershipError` before acceptance (§4.22.2 as revised); children accepted
while one is selected receive private allocation (A9.1). Removed: `redelegationDepth:`,
`remainingRedelegationDepth`, `AllocationDelegationDepthExceeded`, `MAX_REDELEGATION_DEPTH` and
`AllocationRefusalKind::DepthExceeded`; the allocation lease handle's `DEPTH` slot becomes `KIND`
(`#explicit`, `#nondelegable` or `#default`). C.5 is withdrawn; C.1's depth check is gone; C.6's
quota is unchanged, and a default lease beneath a quoted lease charges its tree's counter for the
program's allocations (A8.3's `alloc_under_lease`, the selection's quota recorded with the
default).

**A9.4 The corpus** (C.7, §4.23). `AllocationDomain defaultLease` answers a handle of the active
process's default lease (`KIND` `#default`, `LEASE` nil), or signals `OwnershipError` for a process
without one (nil until the amendment for 0.10.0): its holder establishes temporary footprints through it as through an explicit lease
(`temporaryDisjointRangesOf:specifications:`, `temporarySlotsOf:indices:`; the tables' temporaries
are issued by a lease or a default lease), `allocateDuring:` selects it again inside another
selection, `destination` answers its region's descriptor, and `return` is `OwnershipError` (it
returns at its holder's settlement; `BorrowConflict` until the amendment for 0.10.0). `parallelCollect:allocatingFrom:named:` stays: it builds one
`fromLease:` request per callback. The kernel's class comments, `PRIMITIVES.md` and the examples
follow: Example01 asks for private allocation, Example12 is §4.22.11's builder without a plan,
Example13, Example27 and Example28 go with their requirements, and Example30 grows a borrowed
graph under the default lease.

**A9.5 Rows.** Withdrawn (their numbers are never reused): F-34.3-095 (rewritten as "allocations
outside an explicit lease binding following the child's default allocation lease"), F-34.3-140,
F-34.3-141, F-34.3-158 and F-34.3-159; E-33.6-13, E-33.6-27 and E-33.6-28; R-4.22.12.5-01; and
R-4.22.11-01, replaced by R-4.22.11-02 without the depth exhaustion. New: the eight §34.3 bullets
the revision adds (stage 4) and E-33.6-30 (stage 4). Kept with rewritten tests: F-34.3-092 and
F-34.3-096 under private allocation; E-33.6-01 under private allocation; E-33.6-12 without a plan.

**A9.6 Measurement.** G.5's program runs again after the slice (its callbacks allocate nothing,
so it checks that the default costs a compute-only child nothing), and so does a variant whose
callbacks each allocate and return a small mutable object, which before the revision failed
result validation and now returns through the default lease.

**Consequences.** A structured child's results and installed nodes reach its invoker without a plan;
transfers remain for private allocation and for results that must become units of their own.
Admission is unchanged — no record, no write lock, one tag per allocating child — and so is the
store path of a child's own objects. A reference a child kept in its default storage to a region it
created privately points into inaccessible storage once the child ends, where before the revision
the store itself would have been refused under an explicit lease; under the default lease it is not.
A destination keeps one subdivision record per child whose storage joined its graph until the region
retires; a full collection's census of live tags, with the reissue of retired tags (open question 6,
M7), would reclaim them. Blocks became reachable by other processes after their creator ends; their
environments are guarded at evaluation instead of by placement.

**Amendments to earlier ADRs** (in the same change): ADR-002 (the subdivision kind `Default` and
the `default` destination of `AuthorityContext`), ADR-003 (the ledger lease record's `delegable`
flag and `default_children` count), ADR-005 (runtime layout version 6: the request's `MODE`, the
lease handle's `KIND`, one well-known class fewer), ADR-013 (the plan elements
`AllocationRequest private` and `nondelegable`).

### Implementation notes (slice A9, integrator, 2026-10-19)

Built on main's bcbe133 after the administrator approved the Foundation and Companion revision,
which this change consumes into `spec/` (the edit files are gone). In the terms of A9.1–A9.5:

- **`mt-authority`.** `SubdivisionKind::Default(Pid)`; `fresh::DefaultLeaseRecord` keyed by the
  holder's pid, created by `create_default_from_credit` (`try_create_default` for a holder
  without a credit, from what the tag budget has left) and ended by `end_default_shared` under
  the read lock — `end_default` under the write lock when it issued temporary footprints;
  `FreshHolder { Lease, Default }`, so temporary footprints are issued by either and the end
  invalidates a default lease's; the holder's
  `Verdict::Owner` in `fresh_verdict`; `default_covers` for result ancestry; `note_escape` (the
  walk from an object's subdivision to the target's chain) and `retire_defaults`, which
  `SharedTables::retire_owners` calls first; `validate_default_destination` (A9.1's growth
  rules); the region's count (`RegionEntry.default_leases`, `add_default_leases`,
  `end_default_lease_of`, which never goes below zero; since ADR-019's amendment on refusals and
  grants a second count for a transaction's operations), which `region_has_grants` and
  `compatible_with_live` consult. `grants::issuer_authority` lets a default lease's holder lend
  the temporaries it established; the destination's owner is `BorrowConflict`, anyone else
  `OwnershipError`. The boundary engine's `Extra::Store` and `validate_store_into` mark escapes for
  stores (B.4 step 5); a `Borrowed` recipient admits the invoker's own default subtree.
  `AuthorityContext.default` holds `DefaultLease { region, parent, lease, quota, sub }`.
- **`mt-ledger`.** `LeaseRecord.delegable` and `default_children` (A9.3, B.6); `DefaultAllocation`
  in `ScopeRecord` and `OperationView`.
- **`mt-heap`.** `AllocRequest::for_runtime`: an allocation the runtime makes for the program's
  execution, never charged to a quota.
- **`mt-interp`.** The module `defaults` (the children's default at acceptance, its validation,
  the groups' counts, the lazy creation and the end at settlement); `Interpreter::alloc` charges a
  quota for the program's allocations under a selected lease or a default lease beneath a quoted
  one; `structured` computes and validates the default in `fork_blocks` and `admit_positions`,
  stores it in the scope record and sets `AuthorityContext.default` at materialisation; the
  executor's settlement ends the default lease and, for a fork, its group's count;
  `VmError::ForeignEnvironment` from `activate_block` (`foreign_cells`, `manifest_reaches_out`)
  and from the context primitives on a foreign context, both `OwnershipError`; the primitive
  `allocationDomainDefaultLease`; `leaseReturn` of a default handle is `BorrowConflict`;
  `leaseState` answers `isDefault` and `isDelegable`.
- **Corpus.** `AllocationRequest` (`private`, `nondelegable`, `isPrivate`, `isNondelegable`;
  fields `destination name mode quota source`), `AllocationLease` (`isDelegable`, `isDefault`),
  `AllocationDomain defaultLease`, `CapturePlan >> asStructuredPlanFor:` (one private request at
  most), `TreeBuilder class >> build:` and `build:allocating:`; the conformance tests and examples
  of A9.5; `PRIMITIVES.md` and the package comments.

**Departures.** One, recorded in A9.1 as revised before the administrator's approval: the holder's
stores into its default storage are not validated, where the first draft validated them for the
destination's domain — that refused every holder-bound handle a child keeps in its own storage
(a scope's result handles, its leases' handles), so §4.21.5 and §4.21.7 were revised with it.

**Tests.** `mt-authority`: six unit tests of default leases in `fresh` — the holder's ownership
verdict and everyone else's refusal before and after the end, the end under the read lock, nesting
and consolidation, escape and retirement, the destination's validation and the region's count,
default-issued temporary footprints — and `redelegation_needs_a_delegable_source_and_its_holder` in
place of the depth tests; `mt-ledger`: `a_return_waits_for_the_default_leases_beneath_it`;
`mt-core`: `layout_version_6_drops_the_redelegation_depth`; `mt-interp/tests/allocation_leases.rs`
and `mt-conformance/tests/lease_rows.rs` adapted. In the corpus, the rows of A9.5 with
`ConformanceDefaultAllocationTest` and `Example30DefaultAllocationGrowth` new, and the tests of
`Kernel-Tests` that asserted child-private allocation by default (`AllocationLeaseTest`,
`StructuredPlanTest`, `CapturePlanTest`, `ParallelCollectionTest`, `ReductionTest`,
`StructuredTurnFixture`) asking for private allocation or asserting the default.

**A9.6, the measurement** (2026-10-19, 15:19–15:20; the M4 Max of ADR-011's Evidence; G.5's
program for 10 µs bodies, K = 100 000 and L = 50, read as in "G.5, the exit measurement"; the
binary and image of main's bcbe133 and of this slice interleaved run by run; medians of three;
one-minute load 2.5–4.6, other sessions open). µs/inv is (elapsed − inline) / K.

| Operation | Executor | Before: inline ms | elapsed ms | speed-up | µs/inv | After: inline ms | elapsed ms | speed-up | µs/inv |
|---|---|---|---|---|---|---|---|---|---|
| `parallelCollect:` | reference | 1041 | 1175 | 0.89× | 1.34 | 1047 | 1152 | 0.91× | 1.05 |
|  | parallel, 1 worker | 1040 | 1104 | 0.94× | 0.64 | 1037 | 1109 | 0.94× | 0.72 |
|  | 15 workers | 1059 | 102 | 10.4× |  | 1029 | 102 | 10.1× |  |
| `parallelDo:` | reference | 1046 | 1164 | 0.90× | 1.18 | 1030 | 1148 | 0.90× | 1.18 |
|  | parallel, 1 worker | 1041 | 1106 | 0.94× | 0.65 | 1022 | 1085 | 0.94× | 0.63 |
|  | 15 workers | 1062 | 101 | 10.5× |  | 1038 | 102 | 10.2× |  |

The administrator asked about the small declines. Seven interleaved runs per side (15:44, load
3.0–6.5) show none: `parallelCollect:` with 10 µs bodies costs 0.64 µs per invocation on one worker
before and after (medians of the runs' elapsed − inline), takes 103 and 100 ms on 15 workers (10.1×
and 10.4×), and with 1 µs bodies (K = 200 000, L = 5) costs 0.62 µs before and 0.62 µs after. The
three-run differences were the spread of the runs and of their sequential baselines: on 15
workers the elapsed times had been equal (102 and 102 ms) and the speed-up moved with the inline
loop, which the slice does not touch. In the code, a compute-only invocation gains a copy of its
operation's default into its context at materialisation and one test at settlement; its callback
runs through the operation's safe callable, so the foreign-closure guard of `activate_block` is
not on its path, and its `to:do:` is inlined.

**Allocating callbacks** are where the default costs something. Variants of G.5's program whose
callbacks allocate `Array with: acc` and answer its first element (`allocKeep`), the same under
`AllocationRequest private` (`allocPrivate`, the region-per-callback path of before the revision)
and one answering the Array (`allocCollect`, before the slice a `BoundaryViolation` of every
callback), on 15 workers, medians of three to five runs (elapsed ms; inline 1120–1160 ms):

| Build | `allocKeep` | `allocPrivate` | `allocCollect` |
|---|---|---|---|
| main bcbe133 (a home region per callback) | 145–147 (7.8×) | — | fails |
| slice A9 as first built | 175 (6.5×) | 146 | 177 |
| + the default lease ended under the read lock | 168 | — | 173 |
| + no sealed lookup for a live lease's storage | 163 (7.0×) | 146 | 165 |

On one worker the default lease is not slower than a region per callback (three runs with a wide
spread: about 0.6 µs per invocation against 1.1 µs before). On 15 the difference is contention for
the authority tables' one `RwLock`, which `sample` profiles show: every allocating callback takes it
for writing once — its fresh storage, as its home region was before — and for reading several times.
The first build added an acquisition at the end (`end_default` under the write lock); the default
lease now ends under the read lock (`AuthorityTables::end_default_shared`; `live` and the live count
are atomic, the write lock only when the lease issued temporary footprints). `new_instance` looked
up whether the tag's region was sealed on every instantiation, under the read lock; a live lease's
fresh storage — default or explicit — is never sealed (C.8, A9.1), so the lookup is skipped for it
(`AuthorityContext::holds_fresh_tag`). The remaining 12 % are spread over the default path's work
under the same lock (its record map keyed by pid, the fresh-storage walk the barrier makes while any
default lease lives): leaving out the append to the destination root's children, which every
creation makes, gained 2 ms. The remedy is structural and belongs to M7's §34.4 baseline ("ownership
checks"): create fresh subdivisions without the tables' global write lock — a worker's batch of
reserved subdivisions, or a sharded table — which would lift allocating callbacks beyond the 7.8× of
before the revision as well. Neither fix touches a compute-only invocation's path, whose numbers
above stand.

**Verification** (the slice with both fixes; the M4 Max, other sessions open, one-minute load
2.7–7.6). The whole suite is 903 tests, 875 passing and 28 skipped, under each executor, all 903
passing in the fault-injection build. The stage-4 gate: the soak selection — 515 tests, 487 passing
and 28 skipped — passed 1000 parallel seeds in 860 s with a 230 MB peak; the fault-injection build's
78 tests passed 1000 seeds in 46 s; the Rust rows and the companion passed with
`MT_SOAK_SEEDS=1000`. The gate passed with all 179 rows of stages 1 to 4 at `--require-soak 1000`
and was ingested: the nine new stage-4 rows and R-4.22.11-02 are `passing`, the ten withdrawn ones
(nine of stage 4, R-4.22.11-01 of stage 6) `withdrawn`. Under `MANYTALK_GC_STRESS` the 162 tests of
`Conformance-Allocation` and `Conformance-Exhaustion`, examples 1, 2, 12, 14, 23 and 30 and the
kernel's structured tests pass in reference mode and over 20 parallel seeds at 3 and at 7. The
seed-7 scheduler trace is unchanged. The first build had passed the same gate (its soak in 865 s)
before the two fixes.

## Amendment: scoped results observed per fork (Accepted, 2026-10-19)

Status: Accepted as built (the administrator's approval 2026-10-19, with the record as it stands).
Built as the integrator's slice A10 after the administrator's question of 2026-10-19 and the
Foundation revision drafted with it, which the administrator approved (2026-10-19: "Foundation edits
approved"; §10.2, §10.3; §34.3 F-34.3-210 to F-34.3-212).

**Context.** E.7 read §10.3's "a successful result is observed only after the scope has
settled" as Java's rule for `Subtask.get()` before `join()`: `value` and `outcome` before the
scope settled signal `ScopeStateError`. A waiting reading would deadlock the owner, whose own
join begins scope settlement. The rule kept the model strictly bulk-synchronous — no result is
consumed before every child has finished — although what it protects is per child here: a
fork's authority returns before its outcome becomes visible (D.3, §4.22.7), its default storage
joins its owner's (A9.1), and its result is validated for the owner when it is assembled (E.7,
B.4). For a task scope, which §10.6 keeps out of transactions, §4.22.9's "ordered child-outcome
establishment" is that fork's settlement.

**Decision (E.7 as amended).**

- `aScopedResult value` and `outcome` answer once the fork has settled — a terminal outcome, its
  authority returned —, before or after the scope settles. Before, they park the owner on the
  fork's record (`WaitReason::Future`, through `futures::park_while_pending`: the handle's first
  four slots are a future's), a managed wait and so a cancellation point (§8.4), with no
  runtime-internal checkpoint; the fork's settlement wakes the owner (`Ledger::settle_child`'s
  waiters) and the primitive runs again. The wait neither closes the scope nor begins its
  settlement: the scope stays open to further forks.
- `aScopedResult state` (`scopedResultState`) answers `#pending`, `#completed`, `#failed` or
  `#cancelled` without waiting; `isSettled` is `state ~~ #pending`. Owner only, like every
  observation (§10.9, `OwnershipError` first).
- `scopedResultValue` and `scopedResultOutcome` are suspensions (§30.1), `scopedResultState`
  process state; the facilities' table has 60 rows.
- Unchanged: `NoResult` for a failed or cancelled fork, never the aggregate again; the scope's
  arbitration, recorded outcome and delivery (E.4–E.6); `ScopeStateError` for control operations
  on a closed or exited scope (E.3, E.6).

**Consequences.** An owner may consume one fork's result while its siblings run and fork more
children afterwards — work lists and pipelines without nested scopes. An early observation does
not change arbitration: a later sibling failure still fails the scope at its join, and what the
owner did with an observed result stays done. A result observed early may refer to storage
another fork still borrows; the owner's access to it faults until that fork returns its
authority (§4.15.6), which cannot happen after the join. Waiting for one fork is a special case
of the join's wait for all of them, and a fork never needs its owner's join to settle, so no
new kind of deadlock arises. A transactional task-scope extension (§10.6) would have to define
result visibility itself; collections keep their ordered establishment.

**Rows.** F-34.3-193's test expects the wait; F-34.3-166's builder consumes its descendant's
result before its join (the lease still returns first); F-34.3-210 to F-34.3-212 are new at
stage 4, in `ConformanceScopeTest`; `TaskScopeTest >> testAResultIsObservedOnceItsForkHasSettled`
replaces `testAResultIsObservedOnlyAfterSettlement`, and is part of F-34.3-210's test since
2026-12-24.

### Implementation notes (slice A10, integrator, 2026-10-19)

- **`mt-facilities`.** `futures::park_while_pending` serves both handles (its runtime-internal
  checkpoint a parameter: a future's observer arrives at `#awaitOutcomeParked`, a scoped
  result's owner at none); `structured::checked_observation` is the owner check followed by
  that wait, where it was the owner check followed by the scope-state test; `scoped_result_state`
  is the new primitive. The scope's own state no longer enters an observation.
- **Corpus.** `ScopedResult >> state` and `isSettled`; the comments of `ScopedResult`,
  `TaskScope` and `ScopeStateError`; `PRIMITIVES.md` (the two observations are suspensions,
  `scopedResultState` process state).
- **Tests.** `ConformanceScopeTest` gains the three rows' tests; F-34.3-193's test reads its
  fork's value and outcome before the join; F-34.3-166's builder asks for its descendant's
  result before its join and finds the descendant's `#leaseReturned` before its own
  `#parentConsumes`; `TaskScopeTest >> testAResultIsObservedOnceItsForkHasSettled` reads one
  fork while another waits, forks a third over the value read and checks `state` and
  `isSettled`. The stage-4 plan has 89 entries.

**Verification** (the M4 Max, other sessions open, one-minute load 3.5–7.6). The whole suite is
906 tests, 878 passing and 28 skipped, under each executor, all 906 passing in the
fault-injection build. The stage-4 gate: the soak selection — 518 tests, 490 passing and 28
skipped — passed 1000 parallel seeds in 864 s with a 230 MB peak; the fault-injection build's 78
tests passed 1000 seeds in 47 s; the Rust rows and the companion passed with
`MT_SOAK_SEEDS=1000`. The gate passed with all 182 rows of stages 1 to 4 at `--require-soak
1000` and was ingested (the three new rows `passing`). `ConformanceScopeTest`,
`ConformanceRedelegationTest` and `TaskScopeTest` pass 300 seeds of each executor and, under
`MANYTALK_GC_STRESS`, in reference mode at 3 and over 20 parallel seeds at 3 and at 7, as does
the GC-stress selection of slice A9; the seed-7 scheduler trace is unchanged.

## Amendment: no parallel sequential fold (Accepted, 2026-10-19)

Status: Accepted as built (the administrator's approval 2026-10-19: "D25, D26, ADR-011-A11 and ADR-018-A12 approved"). Built as the integrator's slice
A12 after the administrator's review of `parallelFold:` (2026-10-19: "let’s remove it from the
baseline. Level 0 will rather try on a inject:into:") and the Foundation revision drafted with it,
which the administrator approved in the same words (§12.2, §12.5, §12.7; no §34.3 bullet changed).

**Context.** F.6 built §12.2's sequential fold as a reduction whose invocation *i* + 1 is ready
when *i* has settled: one logical process per element, each started only after its predecessor,
the accumulator judged at every step (§12.6). The recurrence has no available parallelism, so
the operation paid a structured child per element — admission, a process, boundary validation,
settlement — for an order that `inject:into:` gives in the invoking process for nothing, and §12.2
itself warned that it was not equivalent to an ordinary fold. Speculating on such a fold is Level
0's business (Part VI), where the ordinary fold is the reference.

**Decision (F.1 and F.6 as amended).**

- `parallelFold:initial:` and `parallelFold:initial:under:` are not defined on `Collection` or
  `ValueSequence`; `reductionRun` accepts the structures `#fixedTree` and `#associative` only
  and fails into its method body for anything else ("a parallel reduction's structure is
  #fixedTree or #associative").
- `mt-ledger` loses `ScopeKind::Fold` and `Topology::fold`; `Topology::collection(n).chained()`
  stays (sequential lending of a collection or tree). `StructuredFailure >> kind` no longer
  answers `#fold`, nor `positions` a fold step.
- `ConformanceStructuredCase >> emptyOperation:` (F-34.3-079's helper) runs the six remaining
  kinds: the five operations and the scope.

**Consequences.** A program that wants a sequential fold writes `inject:into:`; one that wants
parallelism writes an associative or a fixed-tree reduction, or restructures the recurrence. A
mutable accumulator threaded through a fold is ordinary sequential code. No layout changes:
`ScopeKind` and `Topology` are runtime-internal, and no image holds a live reduction (A7).

### Implementation notes (slice A12, integrator, 2026-10-19)

- **Rust.** `mt-ledger::scopes` (the variant, the topology and three tests adapted — the
  sequential-run and failure-cancellation tests use a chained collection), `mt-interp::structured`
  (the structure names), `mt-compiler::plans` (`STRUCTURED` has seven selectors; its lint test
  uses `parallelReduceFixed:`), `mt-core::layout` (a comment), and the interpreter's tests (an
  `inject:into:` and a tree over `parallelCollect:`).
- **Corpus.** The four methods; the comments of `Collection >> privateReduce:…`,
  `StructuredFailure`, `ReductionFailure`, `RuntimeDiagnostics >> scopes`, `Kernel-Structured`'s
  package, `PRIMITIVES.md` and the corpus README; `ConformanceStructuredCase`'s empty operations.
- **Tests.** `ReductionTest`: the fold's own test removed, and the failed-node, intermediate and
  cancelled-node tests over the leaves 0 1 2 3 4 of a fixed tree (the failed node waits until the
  node (0 1) has run, so that both executors see the same log); `StructuredPlanTest`'s reduction
  plans over a fixed tree, the sequential plan logging the nodes' right operands 1, 3, 5, 4 in
  postorder; `ParallelCollectionTest` loses its fold line; `ConformanceCollectionTest` its fold
  test for F-34.3-070, whose tree test stays.

**Verification** (the M4 Max, other sessions open, one-minute load 3.2–5.0). The whole suite is
907 tests, 879 passing and 28 skipped, under each executor, all 907 passing in the
fault-injection build. The stage-4 gate: the soak selection — 518 tests, 490 passing and 28
skipped — passed 1000 parallel seeds in 855 s with a 230 MB peak and a clean ledger watch; the
fault-injection build's 78 tests passed 1000 seeds in 46 s; the Rust rows passed with
`MT_SOAK_SEEDS=1000`. The dry run passed with all 184 rows of stages 1 to 4 at `--require-soak
1000`. `ReductionTest`, `StructuredPlanTest`, `ParallelCollectionTest` and
`ConformanceCollectionTest` pass 300 seeds of each executor and, under `MANYTALK_GC_STRESS`, in
reference mode at 3 and over 20 parallel seeds at 3 and at 7; the seed-7 scheduler trace is
unchanged.

## Amendment (ADR-019: grants and boundaries under transactions, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends this record:

- **E.6**: the scope boundary keeps passing non-`Error` exceptions on, while the abort boundary
  keeps an unforwarded `Warning` or `Notification` inside (ADR-019 L.1); E.6's boundary mechanism —
  the unwinder's stop at the innermost boundary, the handed transfer — serves the abort boundary
  too (`structured::innermost_boundary` learns both kinds; B.5, L.1).
- **B.3**: an establishment that meets only a transaction-local grant parks before acceptance
  (F.3), and a grant over a shared region is accepted inside `Interpreter::quiesce`, with every
  cache flushed in the same round (J.6).
- **B.4 and B.5**: the verdicts of suspension are `AccessSuspended`, an `OwnershipError` (I.1).
  B.5's `Granted` cells are owner-only for their holder inside its attempts (C.2), and an exclusive
  return — B.5 and the implementation note "Return without a stop (B.6)" — releases
  `Unlocked(max(GVC, saved_version) + 1)`, the version at which "M5's TL2 validation sees the
  change" (D.3).
- **B.6**: a return wakes the storage's access queue (I.2): the first access whose wait it has ended
  (ADR-019's amendment on the waiting accesses' turn), since 2026-12-26 the first for each slot.
- **C.2**: the reserved failure and the reconstruction take `runtime_tag`'s tag (L.4, L.7).
- **K**: the inspector lists shared regions under `lifecycle.regions` (J.9).

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* `AccessFault::Suspended`,
which `raise_fault` signals as `AccessSuspended`; `sharedAtPut`'s holder of an exclusive grant
writes its `Granted` cell after the mode's owned-write hook (`Plain`: nothing), so an attempt's
mode can log it; nothing else of the list changes before the streams (WS-A9, WS-T1, WS-T2,
WS-X1). *Built in slice WS-T2.1 (2026-10-20; ADR-019 "Implementation notes (WS-T2.1)"):* the
exclusive return releases `Unlocked(max(GVC, saved_version) + 1)` (`return_exclusive`), the B.5
item of the list. *Built in slice WS-A9.3 (2026-10-21; ADR-019 F.3, A.5 as amended):* the B.3
item — an establishment that only another attempt's transaction-local grant conflicts with is
refused with `GrantRefusal::local` set, after every independent check, and parks before
acceptance, validating again from step 1 when woken; a structural operation (C.8) and an
unregistration wait the same way (`Lent::Local`). B.2's tables gain `Grant::pending_external`,
F.3's fairness flag of a transaction-local grant's entry, and lease queues beside the storages'
access queues, which `Interpreter::return_lease` takes under the lock that removes the grant;
`Holder` gains `Attempt(AttemptId)`. Ordinary grants behave as before.

## Amendment (ADR-020: structured operations inside transactions, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record:

- **E.2**: the per-position states gain `complete` and `reexecuting`, and the lock-free success
  settlement of WS-A7.3's notes (`settle_succeeded`) is not used for a transactional operation's
  members (ADR-020 H.3). **E.4**: the word gains the derived decision. **E.5**: a join inside a
  transaction consumes its owner's accepted request as M4's does and notes it in the attempt record,
  which a retry re-arms.
- **F.2–F.4** inside attempts (H.2–H.4): F.3's lazy `Process` object becomes, inside an attempt,
  one allocated at admission in the parent attempt's chunks, the native process still materialising
  when the invocation starts (B.5); B.2's `Holder::Invocation` holds transaction-local grants (H.2);
  B.3's acceptance inside an attempt grants transaction-locally (H.2).
- **G.1**: readiness by window, and drivers requested at an establishment (K.4); G.4's re-armed
  native process stays with a member that waits for its turn, as with any parked invocation, and
  the `Process` object created only when observed stays not taken.
- **A9**'s default leases and **C.7**'s temporary footprints inside transactions, the latter over
  the transaction's own leases only (H.5); **D.3**'s settlement order for members (H.3); **D.4** row
  3's transactional half (F.5).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* `PositionState::Complete` and `Reexecuting`; `ScopeRecord.transactional`, `derived` (E.4's
derived decision, `DerivedCancel` moved from `ChildRecord`) and `processes`, all unset;
`settle_succeeded`'s exclusion of transactional members, documented on it; the declared
`fun_in_attempt` slots of `collectionRun` and `reductionRun` (`mt_interp::families`), which stay
`Staged`, so the effect gate refuses them first: inside an attempt every structured operation
refuses as in M5. The rest is WS-F4.1's, WS-A10.2's and WS-X2.1's.

## Amendment (ADR-021: F.7's `parallelCollect:`, the tag space, the unhandled report, A9.6, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: F.7's "the in-image compiler compiles packages with
`parallelCollect:`" is built in `Recompiler` (ADR-021 B.5; WS-B6.3) — the methods of a package as
the callbacks of one plain `parallelCollect:`, assembly and installation serial with the one writer
—; G.3's open question 6, reissuing retired tags a full collection proves absent, is decided per the
administrator's question 10 (D37): the budget's horizon measured by `RuntimeDiagnostics tagBudget`
(E.4 h) and published as a known limit in 0.1, the census in `Heap::collect` and the reissue built
in M8; a callback's unhandled error under `manytalk serve` is reported to the `Transcript` service
instead of standard error, so the Transcript tool shows it where the user is (D.5; the debugger
stays M10's); A9.6's remedy — fresh subdivisions without the authority tables' global write lock,
through worker-local batches of reserved subdivision records and tag credits — is decided by E.4
(f)'s rule (adopted when allocating callbacks reach 90 % of compute-only callbacks' speed-up on 15
workers with no row slower; A11.2). M4's quadratic footprint registration (ADR-020 Q.2, WS-F4.3's
finding) is a defect fixed in A11.1 (E.4 e: registrations sorted per indexed object, O(log n)).

*Declared in slice M7.0 (2026-10-23):* `tagBudget` as an always-failing placeholder with its row in
`corpus/PRIMITIVES.md`, built by WS-A11.1; nothing else changed here.

*Built in slice WS-A11.5 (2026-10-27; ADR-021 E.4 f and its "Implementation notes of slice A11.5";
ADR-002's amendment "worker-local batches of subdivision records"):* A9.6's remedy. A9.1's fresh
subdivision of a child's default allocation lease is still created at the child's first allocation
in its default domain from the tag credit its admission secured (D.2), but its record comes from
the worker's batch of reserved subdivision records, without the tables' write lock, which is taken
once per batch of 64 tags; the credit is spent on the slot's tag, so G.3's guarantee holds — the
creation cannot fail for want of a tag — and a child that never allocates hands its credit back as
before. G.3's retirement retires such a record with its holder's batch under the read lock when it
never escaped, keeping its region's kind bits, and an escaped one stays a subdivision of its
destination, moved into the tables' map; the budget counts a batch's unused tags as reserved. A9.6's
measurement, G.5's allocating callbacks against compute-only ones on 15 workers, is in ADR-021's
notes.

## Amendment (ADR-022: helpers beside the drivers, A12's levers and census, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: G.1's drivers and Level 0's helpers share
the idle workers (H.4); slice A12.1 amends K.4's driver supply for families (J row 1); G.3's census
and reissue are built by slice A12.3 (J row 5).

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the helper entries
beside the drivers in the slot table (`SlotKind::Helper`, ids from `mt_sched::HELPER_IDS` up, beyond
the drivers'); no driver function changed — `request_drivers`, `requeue_driver`, `retire_driver` and
the drivers' arms stay WS-A12's (L.7) —; `Scheduler::is_driver` is true for a helper's id too, since
both lie beyond the pid space, so an executor that dispatches on the id tests `is_helper` first
(WS-L1.1); the deadlock report treats a live helper entry as progress, as it treats a live driver.

*Measured in slice WS-A12.1 (2026-10-30; ADR-022 "Implementation notes of slice A12.1"):* G.1's
drivers stay as built, and so does K.4's supply for families (ADR-020): a driver whose first claim
of a step finds nothing ready retires, and an establishment's request adds drivers only while the
ready positions outnumber the live ones. Both halves of J row 1's lever were built and measured
and are not kept. A transactional operation's driver waiting on its operation for the next ready
position, for a bounded time, while nothing else waits for its worker and acknowledging a world
stop, moved nothing: on D38's row the operation keeps about 11 live drivers of 15, all busy, so a
claim rarely finds nothing. The supply raised to the admission's, `min(window + 1, pool workers)`,
at every establishment created a driver at every other establishment (about 55 000 to 68 000 for
100 000 positions) and doubled the row's time; kept at 15 live drivers without churn, it claimed
every position at once and made the family's serial establishment dearer (ADR-020's amendment by
ADR-022, "Measured in slice WS-A12.1").

*Built in slice WS-A12.3 (2026-10-30; ADR-022 "Implementation notes of slice A12.3"):* G.3's remedy,
open question 6's default. Retirement is unchanged — the records leave the tables when nobody can
hold authority over them again, each tag keeping its kind and seal bits — but a retired tag now
**awaits a census**: every full collection while one awaits notes the H1 tag of every survivor in a
bitmap over the issued range (`mt_heap::census`), and inside the collection's round the tables turn
each awaiting tag the census proves absent into a free tag, its bits cleared, and every authority
cache the scheduler holds is flushed with the shared epoch advanced (`mt_authority::TagReissue`).
A free tag is issued again before the high-water mark grows, with a fresh record — by the map's
creations and by the workers' batches, which take a run of free tags —, and a free run that reaches
the mark lowers it. A tag a live object carries — a retained alias's — stays retired and awaits the
next census, so the alias keeps failing; a tag in a batch the tables still hold waits until the
batch leaves them; grants and leases name live subdivisions only. The tag budget's limit now bounds
the tags held at once, not the tags a lineage ever issues: `TagBudget` gains `free`, `reissued` and
`held`, `issued` counts every issue (64 bits), and `RuntimeDiagnostics tagBudget` answers
`reissued` as its fifth field. The image format and the runtime layout are unchanged.

## Amendment (ADR-022 J row 4: the range index and the plan's pairwise check, 2026-10-29)

ADR-022's hand-over 4 amends B.2 and B.3 step 1; built by slice WS-A12.2 (ADR-022 "Implementation
notes of slice A12.2"; ADR-002's amendment "the grant tree's range index"). **B.2:** the range
grants per target identity hash are a sorted index instead of a list per hash — one tree per hash
ordered by first slot, a node per range part of every live grant, each confirmed by the target its
grant holds —, and a region's list keeps only the grants with a part that is not a range, so B.4
step 4's per-object decision finds the grants over the slots it touches in O(log n). **B.3 step
1:** `validate_grants` checks the plan's pairwise restrictions (§4.16.3) for the whole plan at once
and answers the request M4's loop over every earlier request refused: a plan of at most 16 requests
(of at most 16 parts, since the amendment on what a large union costs) pair by pair as before, a
larger one by sorting its ranges by object and first slot and sweeping
each object (the earliest overlapping earlier request found in min-heaps by request), the pairs
with a part that is not a range compared by the overlap rule as before (looked up in a sorted list,
since that amendment); a request's compatibility
with the live grants reads its region's list and the index over its ranges. Validation, the
refusals and their order are unchanged; step 2 (`reserve_grants`) also secures the index's nodes
and the sweep's room, so the acceptance's re-validation and installation allocate nothing, and each
holder's list is reserved by the grants it takes — M4 reserved the plan's length for every holder,
the square of a family's size —, a holder's list leaving the table with its last grant.

## Amendment (ADR-028: D.1's lock order restored in the termination's sweep, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: D.1's lock order — actor,
scope, child shard, lease, endpoint — is restored in the termination's sweep,
`Ledger::abandon_endpoints_of` deciding whether an endpoint awaits its producer without taking a
child shard's lock inside the endpoint slab's (ADR-028 O.4 item 1, M row 3f; the administrator's
decision D73), by slice WS-K12 with its test.

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here.

*Built by slice WS-K12 (2026-11-08; ADR-028's "Implementation notes of slice WS-K12", item 1):*
the sweep decides on each record's own word — a bound producer that has not taken its endpoint
step keeps the record — and only then, with the endpoint slab's lock released, asks the caller's
`producer_settled` (the executor's reads a child shard) about the records it kept, sixteen at a
time, freeing under the lock again each whose producer has settled and whose record is still the
one it read; `Ledger::counts` reads the lease table before it takes the endpoint lock, which it
read under it before. Tested by `mt-ledger`'s
`the_termination_sweep_reads_the_producers_outside_the_endpoint_slabs_lock` (failing before) and
`the_sweeps_second_pass_reads_its_producers_batch_by_batch`; WS-K11's tests unchanged. Not
changed: a `Ready` unit's managed discard, which the executor's `on_abandoned` makes under the
slab's lock through the authority tables' write lock (D.1's second sentence; no path takes the
endpoint lock under the tables' lock, so no cycle), left to the integrator.

## Implementation notes of slice WS-J5b (G.5's bodies sized by duration, 2026-12-06)

The administrator's decision D171 ("Fix tonight", 2026-12-06): G.5's "10 µs" bodies are 10 µs in
the arm being read. Since M4 they were L = 50 iterations, the interpreter's 10 µs then; the first
hold on 0.8's candidate (WS-P14) read one at 5.19 µs without the JIT (T0's interpreter) and 0.51 µs
with it, so that the operation's fixed costs weighed ten times more against the inline loop and the
ratified check read 2.55× (8.80× without the JIT, 10.49× on 0.7.0) — no regression, other bodies.
`family_costs`' `scaling` now chooses L per body and worker count before the timed runs, in the
same binary, settings and worker count, so that one body's median in the inline loop is the
nominal duration within ±5 % (about 1 000 for 10 µs under the JIT, 100 without it, on the release
machine), and prints L and the row's body duration beside each speed-up; the inline loop runs as
one future the doit waits for, since `manytalk run`'s step budget counts the doit's own steps. The
check's definition — the inline loop of K = 100 000 bodies against the operation on 15 workers, at
least 8× — and its number are unchanged; `tools/baseline_check.py` fails a check from 0.8 on whose
recorded body lies outside 10 µs ± 10 % (ADR-021's notes of the slice).

## Amendment (ADR-036: the quantum under the JIT, slices WS-J6 and WS-J6b, 2026-12-08)

ADR-036 B.3 as amended by slices WS-J6 and WS-J6b amends this record's driver (A7.3's notes, "A
driver runs what it claims"; G.4's levers as built): the one quantum for which
`Executor::run_claimed` runs a claimed invocation inline, like every quantum of the parallel
executor, is `mt_interp::jit::JIT_QUANTUM_SCALE` (8) times the scheduler's steps while the
session's JIT is on — 8 192 —, outside Level 0; the reference executor's driver step, the JIT off
and Level 0 keep the scheduler's 1 024. Inside a transaction's attempt — a transactional
operation's member, which `Executor::run_family_driver` runs, begins in its attempt — the scaled
quantum runs as 8 sub-quanta of 1 024 steps (slice WS-J6b), each a `run_for` whose entry polls the
member's doom and turn (ADR-020 E.3's note), as does a member outside its attempt, whose next
attempt may begin inside a `run_for` (a re-execution; the slice's review); a sub-quantum that
spent its budget goes on to the next without the scheduler, so only the scaled quantum's end
passes it (slice WS-J6 had kept the scheduler's 1 024 there). The run-on bound counts the scheduler's quanta, a scaled quantum as 8
and a sub-quantum as 1, so it is unchanged in steps.
**Why**: the quantum is the share of time a process runs before its worker looks at the others,
counted in steps because a step was the interpreter's unit of time. Compiled code charges the
interpreter's steps (ADR-036 B.3) and runs about ten times as many a µs outside an attempt (about
18 on x86-64), so at 1 024 a 10 µs body of G.5's operation spanned 14 quanta with the JIT where it
spans 2 without, and every quantum's end after a claim's first invocation yielded — the claim's
other positions then runnable on the worker — was a round trip through the scheduler: 13 an
element with the JIT against 1 without, on shared lines whose cost grows with the workers (G.5
read 7.20× with the JIT against 10.19× without at 0.8.0; ADR-036's notes of slice WS-J6). Scaled,
a compiled quantum of such code lasts about as long in time as an interpreted one, as G.4's one
inline quantum meant it, and G.5's operation passes one round trip an element in both arms. Inside
an attempt compiled code gains 2 to 3 times only (ADR-036 D.3), but a quantum's end costs there
what it costs outside — where another member is runnable a requeue, a pick and the attempt
detached and attached again —, so the scaled quantum runs there too, as sub-quanta that keep
ADR-020's poll 1 024 steps apart (slice WS-J6b; ADR-036's notes of the slice).

**What changes and what does not.** The claim of the same time holds for code the JIT speeds up
about 8 times or more. Under `--jit on` a process that runs interpreted — a method not yet
compiled or refused, the bottom return —, compiled code bound by its entries and its helpers'
sends, or compiled `InAttempt` code gets a quantum up to 8 times longer in time: for interpreted
`Plain` code at worst about 58–75 µs, against 7.3 µs before, and more for interpreted code inside
an attempt, whose steps cost more (ADR-036 D.3); a member's doom and turn are still polled every
1 024 steps.
§27.2 promises eventual service only. Unchanged: the steps a process counts and every budget below
the executor's quantum (the interpreter's steps), the time to a safepoint and ADR-031's pauses
(attention, cancellation and yields are polled at every send and backward jump whatever the
budget, and `run_quanta` parks mid-quantum), the run-on bound in steps, and the claim's rule
(§27.4: no claimed position waits behind an invocation that waits or spins).

## Amendment (E.5 in a cleanup after a normal end; slice WS-EN, 2026-12-22)

E.5's owner "already masked — a join inside an `ensure:` cleanup" was masked only when the
unwinder ran the cleanup. Since ADR-003's amendment of slice WS-EN the cleanup is masked as well
when the `ensure:` activation runs it after its receiver completed. A join, a scope's exit or a
structured operation there therefore begins with `accepts` false on both paths: the request stays
pending, is not counted as C and cancels no child of the scope, and the owner's first cancellation
point after the cleanup delivers it. E.5 and E.6 are unchanged.

## Amendment (allocation under a region sealed or handed over; slice WS-RG, 2026-12-24)

Amended below ("a lent region, the working domain and empty footprints"): exceptions, reports,
`Warning >> defaultAction`, the selection of a sealed region, and a region lent as a whole.

**The defect.** `AllocationDomain privateSelect:` checked the owner and the seal once, and
`alloc_tag` answered the selected region's tag from then on. §4.12.2 asks for both at the
allocation: "The caller must hold the region's allocation authority" and "Allocation into a sealed
region is rejected before allocation". In 0.9.1 a block of `allocateDuring:` that sealed its region
with `TransferUnit define:`

- never ended at its next instantiation. `basicNew` alone looked at the seal and failed into its
  method body, `self error: 'cannot instantiate ', self name`, whose `Error new` and whose
  concatenation were refused in the same region and failed into the same body;
- allocated copies (`shallowCopy`), the Arrays that primitives answer and the string builder's
  growth in the sealed region;
- and, once the unit was sent, allocated everything in the new owner's region, instantiation
  included, where the sender could not read it; the children of a structured operation did as well.

**A.7, C.2 as amended.** Under a selection every allocation the program makes is decided in one
place, `Interpreter::selected_target`, with one look at the tables: a selected owned region admits
it only while the process, or its actor during a turn, holds the region
(`AllocFault::RegionNotHeld`, `OwnershipError`) and no unit seals it (`AllocFault::RegionSealed`,
`RegionSealed`), in that order. The selection stays in force; after `unseal` the next allocation
succeeds. `alloc_tag`, `alloc_target`, `instance_target` and `copy_target` ask it, and A9.1's
`children_default`, before a child is accepted. A shared region, a selected lease and the holder's
own default lease selected again are decided as before, the last two without a look (A9.6); without
a selection nothing is asked, and `basicNew` no longer looks for a seal there. A primitive that
fills what it allocates takes the rule of C.3 from the same answer (`new_array_to_fill`), so the
look is not made twice.

**The refusal is signalled at the send**, by `primitive_error`, as C.6's exhaustion is; the
primitive's body does not run.

**Exceptions and values.** While the region accepts allocations an exception made there is its
member, and so is a value's construction storage until it is completed, as before. Where the region
refuses, both go to the process's default domain (`refused_instance`), as they do under a selected
shared region (ADR-019 J.2): the binding does not override value-construction rules (§4.12.2), a
completed value is no member of a region, and a refusal could not be reported if its exception were
refused as well. The class is looked at on that path alone. What reports an outcome follows the
same rule (`reporting_tag`: a future's `Outcome`, the descriptions, a typed failure rebuilt): it is
made by the runtime, charged to a selected lease as before, and completed at once but for the
exception.

**The restore.** `select:during:` restored the previous domain with `privateSelect:`, which refuses
a sealed region: a region sealed, or handed over, inside a nested selection was not selected again,
and the refusal left the block. Its cleanup now sends `privateRestore:`, the same primitive, which
takes a region back whatever became of it (§4.12.2 "Exit"); each allocation asks. A region already
retired with its new owner is selected as a region that admits nothing. The selection is made inside
the block that `ensure:` protects (after 0.9.2): made before it, it stayed when `ensure:` was sent to
what is no block, and when a cancellation arrived between the two.

**What stays refused.** Smalltalk code that allocates for its caller allocates under the caller's
selection: a concatenation's and `printString`'s builder, and the argument Array of `send:with:`.
An error whose message is built that way in such a region is therefore reported as the refusal.

**Reports from a handler (the review of the slice).** A handler runs on the signaller's stack,
before the selection is left, so in such a region its own allocations are refused, and one that
reported a failure lost it: `TestResult >> runCase:` let the refusal out of the run, an evaluation
answered `RegionSealed` in place of the failure. The code that reports on a program's code now
builds the report inside `AllocationDomain reporting: [ … ]`, around the report alone, never around
the program's code, its handlers or its cleanups. `reporting:` evaluates its block once: under the
selection where that admits allocations, exactly as before, and in the process's default domain only
where it refuses them. It asks first, with the primitive `allocationDomainAdmits`
(`AllocationDomain admitsAllocation`), which answers by the decision each allocation takes
(`Interpreter::selected_target`) and adds nothing to the path of an allocation. The condition
matters because a report prints the program's objects, and a `printOn:` may keep a collection it
makes in its receiver: made at home while the region admits allocations, as the slice's first form
did, that collection made the region's unit impossible to send (`BoundaryViolation`). In a sealed
region this remains: the collection cannot be made in the region, the owner may still store it
there, and the unit is refused with `BoundaryViolation` while the slot holds it; 0.9.1 did not
finish such a report. `reporting:` is used by `TestResult >> runCase:`,
`TestRunner class >> runCase:selector:stackInto:`, the texts of `assert:equals:`, `should:raise:`
and `shouldnt:raise:`, `ToolSession`'s `evaluationFailure:warnings:`, `failureText:` and
`printStringOf:`, and `PackageManager`'s report on a class-side `initialize` that failed. The
failure an actor's turn, a task or a structured child reports is encoded by the runtime and was
kept already. A program's own handler uses `reporting:` the same way, and it makes an exception set
before the block, since `,` allocates it. `Warning >> defaultAction` writes
on the `Transcript` under the program's selection and is refused there.

**The runtime's own objects (§4.17.1, §4.11.2, §28.2; the same review).** `transferUnitDefine` read
the region from the descriptor in the handle's slot, asking for the classes alone. An `OwnedRegion`
and a `RegionDescriptor` made by `basicNew` and filled by `instVarAt:put:` therefore sealed the
process's home region, and sending the unit handed it to an actor. The sender's next exception lay
in a region the sender could not write, so `begin_signal` was refused; `fault` built that refusal in
the same region and signalled it in the same native call, and so on until the native stack ended. No
way to that recursion was found without a forged object: a program holds no handle, control or
descriptor of its home region, and an exception it made in a region it gave away is refused once,
the refusal being made at home. `define:` now takes the region from the control the handle holds,
which must be runtime-protected, and requires the descriptor to be that control's own
(`Interpreter::owned_region_parts`). The same question was asked of every primitive that takes an
object the runtime made; these had omitted it and ask now, each with one comparison of the tag, for
`Tag::RUNTIME` on a handle and `Tag::VALUE` on a read-only descriptor:

- `transferUnitUnseal`, the unit of `transferResultCreate`, and a `TransferResult` in an envelope or
  at a settlement (`transfer_unit_parts`, `transfer_result_parts`);
- the `TransferReceiver` of `actorSend`; `actorMessageSelector` and `actorMessageRun`; `actorClose`,
  `actorState` and `actorControlReference` for an `ActorControl`; `childAuthorityAt`;
- every use of a `FootprintDescriptor` (`footprint_of`, `footprintRelease`) and `regionIsSealed`;
- `processName`, which the boundary engine's admission of a `Process basicNew:` by its class let
  read in another process what its maker kept in the slot (0.9.1 too);
- the destination of an `AllocationRequest`, which read any object with a slot as a descriptor: an
  Integer there ended the run, and a `RegionControl` was taken for a region. Both are
  `InvalidArgument`; `into:` takes an `OwnedRegion` or a `RegionDescriptor`, as it is documented. A
  `SharedRegion`, which names a region nobody can lease, is `OwnershipError` as before.

Two properties remain. The boundary engine admits an instance of a protocol class by its class
before it looks at the tag, so a forged one crosses a boundary. Read class by class, every primitive
that takes one of the admitted classes and reads its slots asks for the runtime's own object, or
compares it with the active process: the slots of a forged one stay its maker's. A method of the
class that reads its instance variables by bytecodes, as `Outcome`'s do, goes through the barrier,
which refuses another process's object. (From 0.10.0 on a forged one does not cross: the class
passes only what is runtime-protected, ADR-011's amendment of 2026-12-24.) The walk over a union's
parts has no bound of its depth: 60 000 unions nested in each other, which a program can make
without forging anything, end the native stack; 20 000 do not.

No layout and no image format changes. Allocation by an owner into a region it has lent as a whole
is not part of this amendment.

## Amendment: the explicit return of a lease (Foundation 0.10.0; slice leases, 2026-12-24)

The Foundation's 0.10.0 says what an explicit return may not do (§4.16.1, §4.21.4, §4.21.9): "An
execution cannot return a lease that it is running on", and "An ordinary grant does not end while a
transaction of its holder is open". The second is ADR-020 H.7's, as amended there. This record
changes in B.6, A9.4 and B.4 step 5.

**B.6 as amended: a lease in use.** `leaseReturn` of an allocation lease signals `OwnershipError`
before effect, where B.6 had `BorrowConflict` for the selected lease alone:

- for a **default** lease always: its fresh storage is its holder's working heap, and it returns
  when the holder settles;
- for an **explicit** lease while its holder is running on it (§4.21.9): an `allocateDuring:` body of
  it has not ended, whatever an inner binding selects; an activation of a block in its fresh storage
  is live; or a signal of an exception in it is active — its handler searched for or running, or its
  default action running.

A refused return changes nothing. The holder's own blocks lie in its default domain (C.2), so the
last two arise for a settled descendant's, whose storage consolidated into the lease (C.4).

*How it is asked.* `AuthorityContext::alloc_stack` holds the innermost selection alone, and
`AllocationDomain class >> select:during:` keeps the outer ones in its own activations. The three
conditions are facts about the holder's activations, so `allocation_lease_in_use` reads them there:
one walk of the frames, at an explicit return of an allocation lease and nowhere else, that neither
allocates nor changes anything. An activation of `select:during:` whose receiver is `AllocationDomain`
answers for the lease its first argument is a handle of; a block's activation for its closure; the
native frames of a handler's search and run, and an activation of `Exception >> signal` or `outer` for
which no handler was found, for their exception. Whether an object lies in the lease's fresh storage,
consolidated storage included, is `AuthorityTables::live_fresh_lease` of its subdivision (C.4). No
layout, no frame and no fast path changes. *Not built:* a list of the bound leases in
`AuthorityContext`, which every selection would write and every rollback, retry and re-execution
would have to restore.

*What it settles.* 0.9.2 returned an outer lease inside a nested selection and left the inner region
selected after the outer body had ended; the return is now refused.

**A9.4 as amended.** `AllocationDomain defaultLease` signals `OwnershipError` for a process without a
default lease, where it answered nil. §4.21.4 says so of a child with private or direct shared
allocation; a root, an independent child and a turn, of which it says nothing, are treated alike,
since they too allocate in a region of their own (§4.3) and hold no lease to answer.

**B.4 step 5 as amended: the signal of an exception in lent storage.** §4.21.9 lets the holder of an
explicit lease signal a settled descendant's exception that lies there. `signal` records the
signalling `Context` in the exception, which no store validated for another owner admits, and refused
the signal with `BoundaryViolation`. `begin_signal` now leaves the context out: the exception is
signalled, handled, resumed and returned from like any other, and its `signalContext` is `nil`. The
same holds of an exception the process borrows exclusively. An exception in a shared region is
refused as before (ADR-019 J.4).

**Tests.** `ConformanceAllocationLeaseReturnTest` (F-34.3-503 to 506, 510, 515),
`ConformanceAllocationLeaseTest` (F-34.3-507 to 509, 511 to 514, 516, 517, which held before),
`ConformanceDefaultAllocationTest` (`defaultLease` under private allocation; F-34.3-550 waits for direct
shared allocation) and `ConformanceLeaseReturnTest` (F-34.3-237 to 244, the transactions of a holder);
`mt-interp`'s `an_allocation_lease_is_its_holders_alone`, under collector stress too.

## Amendment: a scope's cancellation by its owner, and the start of a child's body (Foundation 0.10.0; slice scope, 2026-12-24)

**Context.** The Foundation makes two things of a task scope baseline that E had left out or got
wrong.

- §10.5: the owner cancels its own scope, to stop the children it no longer needs, and goes on. The
  cancellation is contained in the scope. 0.9.2 had no such operation. The only means were an
  outcome that the join then delivered to the owner: a failure signalled for the purpose, or the
  owner's own cancellation, which ends it.
- §8.2, §10.5: the start of a task-scope child's body is a cancellation point, so a child forked
  into a scope that carries the scope-cancellation condition does not begin. 0.9.2 accepted the
  fork, as it must, and met the condition at the body's first send or backward jump. A body
  without either (`[ 42 ]`, a store into a borrowed slot) ran to its end and settled as completed.

**E.1.** `cancel` answers the scope; it requests, waits for nothing and transfers no control. For
inspection (§10.9) `isCancelled` tells whether the scope carries the condition, whatever
established it, and `recordedOutcome` answers the recorded outcome's Symbol, `nil` before the scope
has settled. Neither marks the outcome delivered.

**E.2.** The condition is no fifth state beside `Open`, `Settling`, `Settled` and `Exited`: an open
scope that carries it stays open and accepts forks (§10.2). It lives where it did, in the scope's
cancellation word (`ScopeRecord::cancel`), and its causes in the aggregate's `CancelInfo`, which
gains the flag `scope_cancelled`, the O of §8.9. The recorded outcome gains its fourth value,
`RecordedOutcome::CancelledByOwner`, `#cancelledByOwner` in the `TaskScope`'s slot. No object layout
and no image format changes.

A scope is *being cancelled* from the moment its word is set until it is `Settled`. The word goes
from clear to set in one place, `ScopeRecord::cancel_members`, under the scope slab's lock, whatever
the cause. What else must end with the children's right to go on is to be withdrawn there.

**D.3 as amended.** A fork's settlement published its outcome and recorded it in the scope
afterwards. An owner on another worker could read the failed fork's outcome in between and fork into
a scope that did not carry the condition yet; a soak of F-34.3-411's test under the parallel
executor met this once. The settlement of a fork that failed or was cancelled now sets the word first
(`Ledger::cancel_for_member`), then publishes, then records and counts as before. The scope cannot
settle in between, the fork being unsettled. A fork that succeeds takes the path it took. The window
is too narrow for a soak to find reliably, so `Ledger::settle_child` asserts the order in builds with
debug assertions, at every settlement of a fork that did not succeed, one that could not start
included. It reads the word through the child's record, which shares it (E.4), and so takes no lock
of the scope's (D.1). A member of a collection or a reduction needs no such order: its outcome and
the word become visible in one step under the scope slab's lock (`Ledger::settle_member`,
`Ledger::establish_position`), and its owner, inside the operation, evaluates nothing until it has
settled.

**E.4.** `cancel` is one more source of the condition (`CancelSource::Scope`). On a scope that
carries it already the request wakes nobody again, and still makes the scope one its owner has
cancelled. After the outcome is recorded it changes nothing (`Ledger::cancel_scope` answers false),
the word included; after the exit it is `ScopeStateError`. No cancellation state of the owner is
touched. The owner alone may ask, and not inside a transaction (§10.6, §10.9).

**The start of a body.** The executor's first dispatch of a fork (`Executor::run_one`, where the
child's record is marked running) takes the interpreter's safepoint before anything of the body
runs. An accepted request settles the child as cancelled there: no `ensure:` of its body has been
established, its grants return as at any settlement. It is asked once in a fork's life; no send,
jump or allocation does more than before. A member of a collection or a reduction needs no such
point: it enters its callback by a send. An independent child's first cancellation point stays its
first send (§8.2 names the task scope's child alone).

**E.5, E.6.** By §10.5's table the scope records failure over the owner's cancellation of the scope
over cancellation over success. A join answers the scope for `#cancelledByOwner` as for
`#successful`, and the exit completes the pending return. What is not contained passes as before: a
failure, one of a child's cancellation cleanup included, and the owner's own cancellation. The
latter can no longer be read off the recorded outcome, since a scope that its owner cancelled
records that whatever happens to the owner. The first observation therefore asks whether the owner's
request was accepted while the scope settled (`ScopeRecord::observed_acceptance`); a repeated one
knows of the request it accepts itself.

**Tests.** `ConformanceScopeTest` (F-34.3-411 to F-34.3-418, F-34.3-420 to F-34.3-423,
F-34.3-425), `TaskScopeTest`, `TransactionTest`,
`mt_ledger::scopes`' unit tests, and `mt-interp/tests/structured.rs`, where a test's own primitive
cancels one fork alone: the join delivers that scope's cancellation to the owner, and returns where
the owner has cancelled the scope as well (§8.8, §10.5).

## Amendment (a lent region, the working domain and empty footprints; 0.10.0, 2026-12-24)

It completes the amendment of slice WS-RG for §4.12.2 "Allocation into a lent region", §4.14.5
"Execution-bound objects" and "Exceptions", §4.17.1 and §4.21.4, and settles §4.13.4 "Empty
footprints". Where the two differ this one holds.

**A lent region.** 0.9.2 allocated into a region whose owner had lent it as a whole, exclusively or
read-only; for a shared region everybody could. `Interpreter::selected_target` now refuses such an
allocation before it is made (`AllocFault::RegionLent`, signalled as `AccessSuspended` at the send),
the selection staying in force. An exclusive borrow of the whole region excludes everybody but its
holder, the innermost one where it was delegated; a read-only one excludes everybody, its holder
included, since growth is a change of the region (§4.15.5). A borrow of a range or a subregion
excludes no allocation: it protects its own footprint alone.

- **The authority structure.** `Region` has a new field `lent_whole: u32`, the number of live grants
  whose coverage holds the region's root. `install_grants` and `remove_grant` keep it, under the
  write lock they hold. `selected_target` reads the region's record under a selection as before and
  compares this field, so an allocation makes no second look unless there is such a grant. Then
  `AuthorityTables::growth_verdict` decides: the write verdict at the region's root with the range
  grants left out.
- **Transactions.** The verdict is classified like an access's (ADR-020 D.3, J.3). An ordinary grant
  suspends. Where another transaction's grant is the only reason, the allocation waits for its
  return: the primitive parks or its attempt runs again, before any effect
  (`Interpreter::allocation_waits`; §4.16.6). A grant of the execution's own transaction is
  `OwnershipError` (§4.15.6), and a closed child's verdict enters its witness.
- **Children.** A structured child whose default domain would be a lent owned region is refused at
  acceptance as before (`BorrowConflict`, §4.21.6). `children_default` therefore asks for the domain
  without the grants (`selected_domain`).
- **A transaction that allocated before the grant.** An allocation into a selected shared region
  records the state of the grants over the whole region in the attempt's view, as a write of a slot
  does. An attempt that commits after the region was lent runs again and meets the borrow, so its
  objects never join the region during it (ADR-019's amendment "Refusals and grants in an attempt's
  view").

**The working domain.** An exception goes to the domain the process has with nothing selected
(`runtime_tag`), whatever is selected and whatever state the region is in. 0.9.2 did so under a
lease, a shared region and an owned region that refused, and made it a member of an owned region
that accepted it. The class decides, so it holds for `basicNew`, `basicNew:` and `shallowCopy`
alike, and `copy_target` is `instance_target` of the original's class. Under a selected owned region
an instantiation walks the class's superclasses once more than before; without a selection nothing
is added. The objects that report an outcome (an `Outcome`, descriptions, an exception rebuilt from
one) follow the same rule and are no longer charged to a selected lease. `refused_instance` and
`reporting_tag` are gone.

- An exception is therefore no root of a unit of the region it was made under:
  `TransferResult build: [ ZeroDivide new ]` ends in `BoundaryViolation`. One can still lie in an
  owned region: a structured child's exceptions are allocated under its default lease, whose
  destination is the domain its invoker had selected.
- What the constructor of an exception allocates besides it follows the selection.
- `Warning >> defaultAction` writes its line with nothing selected, and works in a region that
  refuses.

**Selecting a sealed region.** `privateSelect:` refused one with `RegionSealed`. It selects a region
of the process's in any state now, and each allocation is refused instead, as after `define:` inside
the block. A body that allocates nothing in the region runs.

**Empty footprints.** A zero-length range has no location and overlaps nothing (§4.13.4). 0.9.2
refused one strictly inside a registered range, and a range around a registered empty one.
`range_conflict` answers no conflict for a length of 0 and passes over empty registrations.
`Subdivision` has a new field `memberless: bool`, set when a subregion is registered without
members, which never gains one; `coverages_overlap` leaves both kinds out, so either may be lent
beside what surrounds it. Two consequences needed a rule of their own:

- **A duplicate.** One empty registration named by two requests of a plan, by itself or in a union,
  is refused with `InvalidFootprint` where one of the two is exclusive (§4.16.3), though they share
  no location. 0.9.2 accepted it. The check is by registration, in the pairwise path and in the
  sweep; two registrations at one position are two footprints.
- **A resize.** `basicResize:` that would invalidate an empty registration which is lent is refused
  with `BorrowConflict`. No grant covers a slot there, so the check of the object's slots does not
  see it.

Tests: `ConformanceSelectedRegionTest` (F-34.3-255 to F-34.3-266, F-34.3-459, F-34.3-523, F-34.3-525
to F-34.3-530), `ConformanceDisjointPlanTest` (F-34.3-235, F-34.3-236),
`ConformanceLocalGrantTest >> testAnAllocationWaitsForAnotherTransactionsGrant`, `mt-authority`'s
`a_grant_over_the_whole_region_excludes_growth_by_the_table_of_4_12_2`,
`a_transactions_own_grant_excludes_growth_as_it_excludes_an_access` and
`an_empty_registration_overlaps_nothing_and_is_a_duplicate_of_itself`, `mt-facilities`'
`a_selected_region_admits_allocations_while_it_is_held_unsealed_and_not_lent`. No image format and
no object layout changes.

## Amendment (sub-leases of a shared storage, 2026-12-24)

B.5 describes one exclusive grant over a `SharedStorage`. The holder of one that permits it
(`delegation: #partition`) may lend the storage on (§4.15.2). Its footprint covers every cell, so the
grants over one storage nest: each exclusive one is lent on from the one outside it, and read-only
ones may follow the innermost. The code took a storage to have one exclusive grant, with three
effects, in every release so far:

- the access rule took the first exclusive grant it found, the outermost as a rule, and refused the
  sub-lease's holder, a closed child too, its own reads and writes (§4.15.4: "an exclusive lease
  authorizes reads and writes within its footprint");
- the sub-lease's return unlocked the cells and cleared `EXCLUSIVE_ACTIVE`, so everybody reached the
  cells while the outer lease was live (§4.15.4, §4.16.1);
- a transaction-local grant's return cleared the bit as well, also under an ordinary exclusive
  grant, whose holder writes its cells in place: others could read what its transaction had written
  before it lent them to a closed child, and not committed (§16.1). Both transaction-local cases can
  be reached, a closed child under an ordinary borrow and a closed child of a closed child.

**The access rule** is one function, `AuthorityTables::suspending_among`: which live grants suspend
an operation by a context. `shared_access` and `shared_verdict` ask whether there is none,
`suspending_grants` answers them. An access that waits (ADR-019 I.2) waits for what suspends it, and
behind an earlier access only if nothing suspends that one either: the grants nest, and what suspends
the earlier one may be the grant whose holder waits behind it (ADR-019's amendment on the waiting
accesses' turn). What the context holds decides first: the holder of an exclusive grant is suspended only
by what was lent on from it. For anyone else every exclusive grant suspends the access, the
outermost included, and every read-only one a write; the holder of a read-only sub-lease reads.

**The return** (B.6). The step that removes an exclusive grant looks up the grant it was lent on
from (`outer_storage_grant`, one lookup by the grant's `parent`). If that is an exclusive grant over
the same storage, it is the innermost one left, since a lease returns after everything beneath it.
The marks become that grant's: `return_to_outer_exclusive` sets the orecs to `Granted(outer lease)`
and leaves the bit; a transaction-local grant, which marked no orec, leaves everything. Without an
outer grant the return is B.6's. All of it happens under the tables' write lock and allocates
nothing.

**Versions.** A sub-lease finds no `Unlocked` orec, saves no version and releases none. The outermost
grant keeps the highest version it replaced and releases the cells above it and above the clock
(ADR-019 D.3), so an attempt that read a cell before the first lending cannot validate after the last
return.

**The holder's open transaction** (§3.4.1, §16.3; ADR-019's amendment of slice WS-RA). The cells a
holder gets back are `Granted`, a state without a version. Before this amendment an exclusive
sub-lease's return showed itself by the versions it wrongly released, and a read-only one's not at
all, a case WS-RA's amendment lists as not covered. Now the return of an ordinary sub-lease records its
clock position in the outer grant's entry (`Grant::returned`, the `ReturnPositions` of a
subdivision; a read-only one's for writes alone), before the grant leaves the tables. An attempt's
access to a lent storage asks for the position with its verdict, under the same lock
(`storage_returned_since`), and extends its view past it before it touches the cell
(`AccessMode::takes_cells_back`, `Tx::extend_past`); a stale read retries the attempt.

- *Who extends.* Only an attempt whose process holds a grant over the storage: the position is the
  newest one in the grants the accessor holds, of either kind, and in every grant outside them, and
  is 0 for everyone else, whose access meets a versioned cell or is refused. The outer grants belong
  to the question because a closed child's grant stands under the one the cells came back to: they
  came back to the transaction as a whole (§16.7.2), and a member that takes them needs the return
  in its view as its parent does. The walk does not stop at the first ordinary grant. Beyond it are
  returns from before that grant was accepted, and so from before the holder's attempt began; one
  of them, not yet reached by the clock, costs that attempt one extension or one retry. The
  extension samples the clock, validates every read the attempt has kept, those of its family
  included, and raises the read version only then. The cell is read or written after that. No
  attempt has the cell's new contents beside a read that was not current at the new position.
- *Two returns in one attempt.* The holder cannot open a scope inside its attempt, so these are
  sub-leases lent before it: read-only ones side by side, or a chain. The write is admitted when the
  last one beside it has returned, and the position is the highest recorded (`fetch_max`), so one
  extension covers all. In a chain the inner return is recorded in the middle grant and the middle
  one in the outer; the middle one comes later and covers both. Nothing is remembered between two
  accesses: each asks again, and a later position extends the view again.
- *What another worker sees.* The position is recorded, the grant removed and the marks restored
  under one hold of the tables' write lock; an access takes its verdict and the position under one
  hold of the read lock. It sees none of the three or all. A commit does not take that lock, but it
  finds `EXCLUSIVE_ACTIVE` set and every orec `Granted` throughout, first to the inner lease and then
  to the outer one, never `Unlocked`, so it fails for a cell it read or writes. There is no
  checkpoint inside the step, since the lock is held; the test's hook runs at the first moment after
  it.

*Cost.* A storage that nobody has lent is accessed as before, by one load of `STATE`. An attempt's
access to a lent one scans the storage grants once more; a return makes one more lookup.

*Layout.* `Grant` gains two 64-bit words, in the authority tables only. No object, image, bytecode
or runtime layout changes, and no image holds a live grant.

Tests: `BorrowTest` (three levels, every party at every step; two waiting writes; a closed child
under a borrow; closed children nested) and `AuthorityReturnTest` (an exclusive and a read-only
sub-lease returned in the attempt of the holder, of its closed child, and of that one's closed
child; a read from before the lendings); `AwaitAccessTest` for the holders that wait. In
`mt-authority`
`a_storage_lent_on_is_its_innermost_holders_and_waits_for_the_outermost_return`,
`a_grant_within_a_transaction_finds_the_return_to_the_grant_it_stands_under` and
`a_grant_lent_on_returns_the_cells_to_the_outer_one_and_keeps_its_version`; in `mt-interp`
`a_sub_leases_return_restores_the_outer_grants_marks`.

## Amendment (A9.1: another process's block, 2026-12-24)

The Foundation's 0.10.0 lists what is asked of a block that another process reaches through storage,
before its body begins (§6.8.11). `activate_block` compares the process of the closure's outer
context with its own, as before; a block of the process's own passes there and is asked nothing new.
For another's, `Interpreter::admit_foreign` asks in this order:

1. Does it lie in storage that the process gave back with an allocation lease? `OwnershipError`
   (`VmError::ReturnedStorage`). A settled descendant's block lies there once its storage has
   consolidated into the lease (C.4), and the holder may have kept a reference to it. §4.21.9 ends the
   holder's access to all of that storage with the return; the block ran on.
2. Does its environment hold a mutable cell? `OwnershipError`, as before.
3. Does it, or a block nested in it, contain a `^`? `CannotReturn` (`VmError::ForeignReturn`), wherever
   the `^` lies: no return from it could be legal, and its body must not perform effects ahead of one.
   It ran up to the `^`. The answer is `CONTAINS_NLR` of the compiled block, which counts the nested
   ones.

*The first question is not "may the process read the block".* A borrower evaluates a block that it
reads in its footprint (§6.8.11), and that block lies in its lender's working domain, which no borrow
covers. So the question is about a grant the process itself has ended. A fresh subdivision keeps its
lease's index (`SubdivisionKind::Fresh`), no index is given twice (B.1's generation), and
`AuthorityContext::leases` now keeps the index of an allocation lease its holder returned, which
admits nothing: B.2 defines a lease by its grant, and every use of the list asks for that.
`AuthorityTables::in_returned_lease` walks the subdivision's parents for such a lease. A process
without leases asks nothing.

*A plan* that names a mutable cell of another process's block is refused with `InvalidCapture`
(`PlanError::ForeignCell`): a snapshot would read the cell for a process that may not (§6.8.11). It
was taken before.

Tests: `ConformanceForeignBlockTest` (F-34.3-518, 519, 521, 522; the borrower, the returned lease).

## Implementation notes of slice WS-K73 (what an execution holds as its own, 2026-12-08)

Superseded by ADR-019's WS-K75 amendment (D180, 2026-12-09): `deepCopy` copies what the caller may
read, every region's object, and `objectIsOwned` and `holds_as_own` are removed; these notes record
the slice's reasoning.

`Object >> isOwnedByCaller` (primitive `objectIsOwned`, slice WS-L1a), the test by which
`deepCopy` copies a referent (D174 (3)), asked `AuthorityTables::owns`: whether the caller's
principal owns the region of the object's tag. Under A9.1 and C.1–C.2 a structured child's
allocations carry its default (or explicit) lease's fresh subdivision of the **invoker's** region,
so a `TaskScope` fork, a parallel collection's callback and a closed child of a transaction's
family never owned what they allocated, nor what they borrowed exclusively; their deep copies
answered those objects as themselves (`TestRunner isolated` failed 7 of `DeepCopyTest`'s 9 cases,
as the MCP tool `run_tests` reported). The question is now `AuthorityTables::holds_as_own`:
ADR-019 I.1's rule for a write (`authority_present`) outside the shared regions — ownership of a
process or actor region or the active turn of its actor, whether a live grant suspends it or not;
fresh storage the context holds at the subdivision or above it (`holds_fresh_in_chain`, an issuer
whose descendant's lease still lives included); a lease of the context whose mode permits a write
and that covers the subdivision, or, with live range grants, every slot of the object (B.4 step
4's probe of the whole object). The barrier's `mt_authority::holds_as_own` answers a hit in the
context's write cache at once and asks the tables on a miss.

The slice reads D174 (3)'s "each identity object the caller owns" as "each identity object the
caller may write as ordinary storage", owned or not, as the integrator approved: a structured
child's new objects and the objects it borrows exclusively are its to copy, though their regions
are its invoker's. The kind of authority, not the write verdict, decides (the integrator's review
of the slice's proposal), on two counts: an owner whose object is lent keeps it (its deep copy
reaches the object and its read faults with `AccessSuspended`, never a silent alias of an object a
child may be writing), and a predicate never parks. The verdict a family member's access records
(ADR-020 D.3) and the waits of `Coordinate` and `Turn` therefore stay with the read that follows:
the context's own authority (its leases, its default lease, its owned regions) changes during a
run — a lease is accepted or returned, `OwnedRegion create` and a claim add a region — but only
by the context's own steps, never by another execution's grant, which suspends that authority
without changing its kind; neither another attempt's transaction-local grant nor a preceding
position's changes the answer. One aliasing case remains, on purpose: a lease whose footprint
covers an object only in parts — a temporary footprint over its named slots (C.7), or a union of
range grants that together cover every slot — answers false, so `deepCopy` answers such an object
as itself; the barrier's bulk read of the whole object (B.4 step 4's probe) refuses the same
leases. The row stays an immutable read, transactional, and a guard under Level 0 (no
`fun_speculative`): a speculative attempt stops at it and the send runs inline.

## Amendment (E.9: a member is part of the rule that created it, 2026-12-24)

A structured child of the rule of a write-once binding is part of the rule's evaluation (§4.9.4,
§4.9.5): its read of the binding signals `RecursiveInitialization`, and it is refused what the rule
is refused. The Array in which a scope or a collection keeps E.9's snapshot therefore carries both.
Slot 0 is the number of binding pairs, then come the pairs, as before, then the `WriteOnce`
facilities whose rules were being evaluated, innermost first; the member adopts them as
`Process.rules` when it is materialised (`Process::join_rule`). A scope with neither keeps `nil`.
Independent children take E.9's bindings alone: a rule may not create one.

## Amendment: empty input judged as any other, and the place of a transfer collection's result (2026-12-24)

Amends F.2, F.5 and round 3's "An empty operation checks what its plan declares", for the
Foundation text of 0.10.0: §11.2 "Empty input", §11.9.9, §12.3. No layout, image format or
primitive row changes. Over a nonempty input nothing new is judged but a transfer collection's
allocation domain.

**Empty input.** The text decides round 3's question to the administrator the other way: an
argument that every nonempty input rejects, an empty one rejects. What spoke against it, the
recursive builder of §4.22.11 whose leaves held leases without depth, went with the delegation
depth (A9.3): a leaf holds a delegable lease and its descendant request is valid. The judgement of
the arguments — B.3's step 1: the plan's requests, the children's default allocation domain, the
block's captures and the leaves — is one function, `judge_operation` in `mt-interp`'s
`structured.rs`. The admission calls it for its positions, and an operation over empty input for
one position the input does not have (`BorrowAssignment::judged`), held by pid 0, which no process
has. So no pid is drawn, and nothing is reserved, installed or accepted; the captures' template is
garbage. A reduction's `initial` is the leaf of that position. In a closed child's attempt the
plan's verdict enters the witness, and a transaction-local grant in the way parks the operation, as
for any input. Then the cancellation point, then the empty answer. Consequences:

- `BorrowRequest exclusive:` is accepted over empty input as over one element; over two it is
  `InvalidFootprint`, a mismatch with that input and not with every one.
- `exclusiveEach:` must name exactly no footprint. Such a plan cannot say which storage it would
  lend, so a capture or an `initial` of the issuer's own storage (`Violation::ProcessOwned`,
  `ActorOwned`) is accepted under it (`Requests::lends_to_no_position`); any other violation is
  not. Refused, `items parallelDo: [ :i | buffer at: i put: … ] under: (BorrowRequest
  exclusiveEach: ranges)` would fail exactly when `items` and `ranges` are empty.
- The children's default domain is looked at only where something is selected: the invoker's home
  region and its own default lease refuse nobody, and the look would create them.

**The place of a transfer collection's result.** F.5 made the collection in the home region and
rejected the refusal under a lease, since a routine cannot see its caller's selection. The text
decides for the refusal: the collection is allocated where every other result collection is, in the
selected domain, so a domain that cannot hold the units decides the matter before the first
callback, whatever the callbacks return and however many there are. The routine that wants units
whatever its caller selected says so with a region of its own around the operation.
`refuse_transfer_domain` examines the selection once, after the refusal inside a transaction
(§11.9.6) and before the receiver is converted: an explicit lease and a shared region, lent or not,
`BoundaryViolation`; for a region of the invoker's own `Interpreter::selected_target`'s answer to
an allocation, `RegionSealed`, `OwnershipError` or, where a whole-region grant excludes it,
`AccessSuspended` (the amendment on lent regions below). `validate_allocations` asks the same for
the holder of a lease to come, of which it has a pid alone (`growth_excluded`). The home region
and a structured child's own default lease need no look: the first has no control to lend, seal or
hand it over with, and the region of the second is neither sealed nor lent whole while the lease
lives (A9.1, §4.21.6).

A grant of the operation's own plan is not live at the examination. It must have returned when the
collection is allocated, so `deliver_structured` ends the operation's plan before the handoff
instead of after it; an operation-held read-only borrow of the whole selected region is the case. A
domain that refuses the allocation at the handoff (`AllocFault`) is an operation-level failure like
a heap that does, with every unit discarded.

**Rejected:** examining the domain at the handoff alone, when every callback has run; and a check
of the roots instead of the domain, which would let the callbacks' results decide.

**Still open.** Children that allocate directly in a selected shared region (§4.21.2) are a change
of their own; until then a child's default lease under such a selection stands where it did, and
F-34.3-538, which names such a child, is a known deviation: its explicit lease and its default
lease are tested. F-34.3-542 waits for the offer channels of transfer callbacks (§11.9.8). F-34.3-409
waited for answer plans (§19.12.6) and is tested since they are taken (ADR-041 G).

**Tests.** `ConformanceCollectionTest` (F-34.3-405, -406, -408 to -410),
`ConformanceTransferCollectionTest` (F-34.3-536, -537, -539 to -541), `ConformanceDefaultAllocationTest`
(F-34.3-532 to -535, -543), `ConformanceStructuredExhaustionTest` (F-34.3-407),
`StructuredPlanTest` (`testAnEmptyOperationTakesWhatItsPlanWouldCover`,
`testAnEmptyOperationIsRefusedWhereNoChildWouldBeAccepted`), `SelectedRegionTest`
(`testChildrenAreNotAcceptedIntoARegionHandedOver`), and `growth_excluded`'s unit test in
`mt-authority`'s `fresh.rs`.

## Amendment (C.8: a range over a live default allocation lease, 2026-12-26)

C.8 refuses a registration with `BorrowConflict` while a grant **or an allocation lease** covers the
object. A default allocation lease has no grant entry (A9.1), and `AuthorityTables::storage_lent_by`
asks the grants alone. So `registerRangeOf:from:length:` and `registerDisjointRanges:` accepted an
object that a running child had allocated by default and installed in the owner's graph. The range
could then be lent: the borrower was admitted by its grant and the child by its lease, two
executions at one slot, which §4.21.5 excludes.

`registration_conflict` in `mt-interp`'s `ownership.rs` now asks `AuthorityTables::ordinary_lease_over`
first, which walks the object's subdivisions as the barrier's fresh-storage verdict does (B.4 step 2)
and finds explicit and default leases alike. What that leaves, borrows and the leases of another
transaction, `lent_storage_conflict` answers as before. An access, an allocation and a send do nothing
more than they did.

*The rest of C.8 has no such gap.* A borrow of the whole region, a union with it and `TransferUnit
define:` count the region's default leases (`default_lease_count`); a temporary footprint needs the
issuer's own fresh storage (`check_temporaries`); a subregion takes members with the root's tag alone;
`basicResize:`, a copy and the reflective accessors pass the barrier, which answers `AccessSuspended`.

**Test.** `ConformanceDefaultAllocationTest >>
testARangeOfAChildsStorageIsNotLentWhileTheChildRuns`, for both kinds of lease; `mt-authority`'s
`a_live_lease_covers_what_was_allocated_under_it_until_the_outermost_has_ended`.

## Amendment (B.3, C.8: the arguments of a registration are read once, 2026-12-26)

`regionRegisterSubregion` and `regionRegisterDisjointRanges` take an Array, the second one with an
Array for each range. They read both with `rt_slot`, the runtime's own read, which asks for no
authority, and they read them again after the checks: the ranges after an allocation, the subregion
inside the quiescence round of a shared region, once more to retag the members and once more for the
descriptor's `PARTS`. An Array may change in between without any safepoint. The borrower of its slot
runs on another worker, and an Array in a shared region is anybody's to write. `set_tag` then met an
object that no check had seen: an object of another region or a class got the subregion's tag, a
completed value lost its immutability, and a SmallInteger, which has no header, ended the VM.

**Rule.** A primitive that acts on what an argument Array holds reads it once, through the barrier with
the caller's authority (`primitives::read_arguments`), before it checks anything. The copy is what it
checks and what it acts on. It lies in `Interpreter::scratch` across every allocation and every round, as
any oop does there. So a lent argument is `AccessSuspended`, a foreign one `OwnershipError`, and behind
another transaction's local grant the caller waits (ADR-019 F.3), all before any effect. Inside the round
of a shared region `register_members` checks the tags of the copy again, since the members themselves may
have moved to another subregion meanwhile.

Asking for authority alone would not do, since no borrow protects an Array of a shared region, nor would
the copy alone: the owner would act on what §4.15.6 denies it to read. An access, an allocation and a send
do nothing more than they did; the primitives read one Array through the barrier where they read it twice
or more without.

**Tests.** `ConformanceBorrowTest >>
testTheArgumentsOfARegistrationAreReadWithTheOwnersAuthority`, without a race, on both executors;
`mt-conformance`'s `argument_arrays.rs`, where another worker writes one of six kinds of things into the
Array at the first stop inside the primitive; `tx_grants.rs`'s
`a_registration_waits_for_the_array_it_is_given`.

## Amendment (A.2, B.3, G.3: the parts of a descriptor, 2026-12-26)

A descriptor's `PARTS` was an ordinary Array of the home region that `FootprintDescriptor >> parts` handed
out, though the descriptor itself is read-only (A.2). For a union the runtime reads it: `leaves`, when it
forms a further union, and `descriptor_coverage`, when the union is lent. The record in the tables names the
parts too, and nothing compared the two. A union put into its own parts made `leaves` recurse until the
stack ended, and the process with it. A foreign region's footprint, or a shared storage's, was lent
without the question whether the issuer may lend it, which is asked for the union's region alone. The barrier
looks a grant up by the region of the object's tag, so nobody got access to anything by such a loan and
nobody lost any; the foreign owner went on reading, writing, lending and registering.

1. **`parts` answers a copy**, a union's and a subregion's, made in the process's own region whatever
   domain is selected. The Array in the descriptor stays what it was, with the tag of the home region, so
   the boundary engine refuses what it refused: nothing new is admitted. (A read-only Array would be
   judged by what it holds, rule 2, and a child could then capture the union that its plan lends it.) A
   process that may not read the Array gets the Array itself, as it did, and can ask it for its size.
2. **The record says what a union is.** `union_parts` compares each part with the id that the record names at
   its place; a union for which they differ, by a store through reflection, describes nothing
   (`InvalidFootprint`). A part's record is older than the union's, so the walk ends.
3. **Nesting has no bound when a union is formed**, since a program that collects footprints one by one,
   `unionOf: { union. next }`, nests one with each. `leaves` and `AuthorityTables::footprint_is_valid`
   recursed, one stack frame for each level. `leaves` keeps a list now, and the tables ask what the
   union is made of (the amendment on this below). Lending went eight deep and has no bound any more either
   (`covered_parts`, a list too; 2026-12-27): it only allows more, and a program that collects a tenth footprint
   had a valid union that nobody could borrow.
4. **`unionOf:` reads its Array once**, as the registrations do (the amendment before this one), and
   `BorrowRequest exclusiveEach:` keeps a copy of its sequence, of which `footprint` answers a copy, since
   `fill_child_authority` reads it when a child begins, long after the plan was judged.

*What else a descriptive object hands out and the runtime reads later* (by reading): nothing.
`TransferUnit` and `RegionDescriptor` hold ids and each other, `AllocationRequest` a region's or a lease's
protected handle and values, `CapturePlan` read-only Arrays or answers a copy (`exposed:`), `AnswerPlan`
rows that the runtime made read-only. `ActorSpec >> arguments` answers the object itself, which the
creation of an actor judges for sharing.

**Tests**, which fail without the change: `ConformanceOwnershipTest >>
testWhatADescriptorIsMadeOfDoesNotChange` and `testAUnionIsWhatItsRecordSays`;
`ConformanceDisjointPlanTest >> testAPlanKeepsTheFootprintsItWasMadeWith`; `argument_arrays.rs`'s
`a_union_is_formed_of_the_footprints_that_were_checked`. What stays as it was is in
`testFootprintsCollectedOneByOneFormAUnion` and `testABorrowerAsksItsFootprintForItsParts`.

*Changed since:* the amendment on what a descriptor holds, at the end, makes the Array of a union read-only
(1, 2) and answers the members of a subregion to whoever may reach them.

## Amendment (C.4, C.8: what a lease allocated is a member of the region's root subdivision, 2026-12-26)

For the text of §4.13.2 and §4.13.3 in 0.11.0: "An object that was allocated under an allocation
lease belongs, from its allocation onward, to the leaf subdivision of the destination region in which
the owner's own allocations are placed." No layout, image format or primitive row changes.

**The defect.** Consolidation relabels nothing (C.4): an object keeps the tag of its fresh
subdivision for good. `registerSubregionContaining:` compared each member's tag with the root's, so
the bookkeeping of a lease decided what a program could register, and an owner could lend no part of a
graph that its children had built.

**What is asked now.** `AuthorityTables::is_direct_member` walks from the object's subdivision past
`Fresh` and `Default` subdivisions, live and ended, to the root of the region; a `Registered` one on
the way ends the walk. The root's own tag is the first comparison. The registration then does what it
did: the tables' record and each member's tag in one step, over a shared region inside the round of
ADR-019 J.6, where the members are asked again. A member leaves its fresh subdivision by the new tag;
a default subdivision whose storage escaped stays with what is left in it (A9.1).

**A live lease** refuses the registration by `registration_conflict`, the check of the amendment on C.8,
with `BorrowConflict` before any effect, whichever member it covers: the owner may hold the reference
(a child installed it into a borrowed slot and returned the borrow). A descendant's storage is its
issuer's after its return (C.4), so it is covered until the outermost lease has returned. An object of
another subregion, of another region or named twice is `InvalidFootprint` first, as before.

**A lease of another transaction** is not ordinary: the registration waits on its queue
(`Lent::Local`, ADR-019 F.3) and is asked again. The rule is tested with a lease that the test installs,
since no program comes to it. The first lease into a region that a transaction of another execution
finds is ordinary and outlasts it, and covers what is allocated beneath; where the transaction's
process manages the region itself, it registers nothing inside. For the same reason a
transaction-local default lease, which has no queue to wait on, counts as covered.

**Known limit: a block of a returned lease.** A process that has returned an explicit lease may not
evaluate a block that a settled descendant left in the lease's storage (§4.21.9), and
`in_returned_lease` knows the block by its fresh subdivision. When the owner registers that very block
as a member of a subregion while the process still runs, the block leaves that subdivision. Once
registered it follows §6.8.11 like any other process's block: the process evaluates it only without a
mutable cell and without a `^`, with its own authority alone. It gains access to no object. If an exact
answer is ever wanted, a member that is a block can move into a fresh subdivision of the same ended
lease beneath the subregion.

**After `unregister:`** the members can be registered in other subregions (the amendment on the members of an
ended registration).

**Tests.** `ConformanceBuiltPartsTest` (F-34.3-863, F-34.3-864); `mt-authority`'s
`what_a_lease_allocated_is_a_direct_member_of_its_destination`; `mt-conformance`'s
`a_registration_waits_for_an_allocation_lease_of_another_transaction`.

## Amendment (A9.1: what is made of another process's block, 2026-12-26)

`admit_foreign` refuses the evaluation of a settled descendant's block in the storage of a lease that the
process has returned (§4.21.9; the amendment on another process's block). The constructions did not ask:
`block value` was `OwnershipError`, and `block asSafeCallable value`, `block future value` or a fork of the
block answered. They all read the block's code and captures in `capture::resolve_plan`, which asks the
same question now (`Interpreter::in_returned_storage`), before anything else of the block is read. It
answers `PlanError::ReturnedStorage`, the one refusal of a plan that is no `InvalidCapture`:
`PlanError::signals` names `OwnershipError`, as the evaluation signals. A safe callable that was made
before the return is an object of its maker and stays usable. A block without an outer context captures
nothing and is admitted, by its evaluation too.

**Test.** `ConformanceForeignBlockTest >> testNothingIsMadeOfABlockInAReturnedLeasesStorage`.

## Amendment: the ranges of a shared storage (2026-12-26)

§4.14.1: "The management capability registers ranges of the storage's slots, singly or as a disjoint
batch, under the rules of §4.13.3. The storage itself takes the place of the indexed object. It also
unregisters them (§4.13.5)." B.5 knew the footprint of a whole storage alone. This amendment adds the
registration. Lending a range is a change of its own, the next amendment.

**The operations** are the control's: `registerRangeFrom:length:`, `registerDisjointRanges:` with
`{ first. count }` for each range, `unregister:` and `registeredFootprints`
(`sharedStorageRegisterRange`, `sharedStorageRegisterDisjointRanges`, `sharedStorageUnregister`,
`sharedStorageRegisteredFootprints`). One range is a batch of one. The argument and each pair are read
once, by the function that reads those of a region's registrations and of `unionOf:`
(`argument_elements`), and only the integers are kept.

**The order of the reasons**, before any effect: who asks (`OwnershipError`), what is no range of the
storage (`InvalidFootprint`), a live borrow of one of the slots (`BorrowConflict`, or the wait for
another transaction's local grant, §4.16.6), an overlap with a registration or within the batch
(`InvalidFootprint`), no room (`ResourceExhausted`; `FaultOperation::RangeRegister`). The borrow comes
before the overlap because whatever is lent of a storage in part is registered as well, and the second
reason would hide the first. The descriptors, the answer and the room in the control's list are
allocated next. Then one step that allocates no object issues the ids and fills them in. Nobody else can
change the verdict in between: only the manager registers and lends, and it is in the primitive.

**The same rule for an object of a region** (§4.13.3: a range "contains no location that a live ordinary
borrow covers when it is registered"). C.8 refused every registration of a range of an object while
any slot of it was lent. The registration asks for its own slots now
(`AuthorityTables::slots_lent_by`), in the same order of the reasons. Every other structural operation
asks for the whole object as before, the registration of a subregion among them. An allocation lease is
asked for first and covers its object, whatever the range (`registration_conflict`, the amendments on
C.8 and C.4 above): only a lease refuses an empty range, which has no slot.

**The records.** `FootprintKind::StorageRange { storage_hash, first, len, manager }` lies in the sorted
index of the shared region's ranges, so an overlap is found as it is for an object (ADR-021 E.4 e) and
confirmed through the control's own list. A storage never changes its size, so nothing but `unregister:`
ends a registration.

**The manager** is a `Domain`: the creating process or, for a storage made in a turn, the actor
(§4.14.4), as with a region (ADR-017 A.3) and a shared region (ADR-019 J.1). The slot `MANAGER` of the
storage and `PRINCIPAL` of its control hold it as one SmallInteger, a pid or `-1 - p` for the packed
actor id `p` (`Domain::manager_payload`). They held the pid of the turn, so the actor lost its storage
with the turn. An actor travels in an image under its id, and manages its storages there as before.

**The end of the records** (G.3). The records of footprints were freed with their region. Those of a
storage name the shared region, which never retires, so the record of every `control footprint` stayed.
The tables now keep them by manager, and a retirement batch frees those of the processes and actors it
finds ended (`SharedTables::retire_owners`). Each id keeps its answer to `isValid`. A manager that lives
on keeps the records of its registrations. The whole storage has one, as a whole region has, however
often `control footprint` is asked for (since 2026-12-27; until then each question made a record of about 245
bytes, so that a process which lent a storage in a loop grew with each turn, in 0.10.0 as well). The tables
keep it by the manager and the storage's identity hash (`keep_whole_storage`), and the session holds the
storage for which one is kept weakly (`World::whole_storages`), since a hash is not unique: a second storage
of that manager with the same hash gets a new number at each question while the first lives. When the first has
died, and every descriptor of it, since these keep it alive, the next one takes its place, and the old number
is invalid for good. So no two storages ever share one. The weak table has two to eight places for each storage
in it, 16 at the least, and a collection looks at each place once: 2,048 for 1,000 storages. An empty storage gets a new one each time as well, as before, since an empty
footprint that is named twice in a plan is refused. The descriptors are as many as were asked for.

**The descriptor** of a range has the kind `#range`, `region` nil and `target` nil. The storage's object
lies in a third hidden slot, `STORAGE`, also for the whole storage's footprint; the coverage of a borrow
is read from there. No program may get hold of that object. So `basicAt:` refuses the slot, and
`basicSize` does not count it: whoever walks an object from 1 to `basicSize` meets it nowhere. The walk
that judges what crosses a boundary leaves it out too (`BoundaryKinds::set_descriptor`), so a descriptor
crosses as it did. (Since the amendment on what a descriptor holds the slot is called `COVERED`, has the
object of a range and the members of a subregion as well, and is emptied when the registration ends.) The
two hidden slots before it hold integers and stay readable;
`FootprintDescriptor >> isTemporary` reads one. A descriptor is known by the class that the session found
under the global `FootprintDescriptor` when it began (`Interpreter::descriptor_class`), for reflection as for
a borrow, so a program that binds the name to something else changes neither. `footprint target` of a
whole storage still answers its read-only reference.

**The control's list** is a region's (slots 2 and 3), so both share the code that reads it. It begins
with the first registration. When it is full, the ranges that were unregistered are left out of the new
one, so a storage whose ranges come and go does not grow. (A region's does the same since the amendment on
the members of an ended registration.)

**In an image** no registration lives on (ADR-017 H). The session marks carry the number of footprints
issued, and the restore issues none below it. They are saved by a session that had an actor or had
issued a footprint. An image of an earlier layout has another format and is refused (ADR-005's note on
layout 16).

**Tests.** `ConformanceSharedStorageRangesTest` (F-34.3-853), `SharedStorageRangeTest`,
`ConformanceExhaustionTest >> testAdmissionFailureBeforeARangeIsRegisteredEstablishesNothing`; in
mt-authority the tests of `tables.rs`, `shared_tables.rs`, `grants.rs` and `boundary.rs`; in mt-interp's `executor.rs`
`the_footprints_of_a_storage_retire_with_its_manager` and `registrations_end_with_the_image`.

## Amendment: the loans of a part of a shared storage (2026-12-26)

The manager lends the ranges it has registered (§4.14.1, §4.15.2), as it lends the whole storage, and the
holder of an exclusive loan that permits it lends a range within its own on. B.5 marks a loan in the
storage's `STATE` word, which is right for every cell or for none. This amendment gives a cell a mark of
its own. A transaction lends parts in the same way; whom its loans wait for is in ADR-020's amendment on
the loans of a part.

**The coverage** is `Coverage::SharedCells { storage, hash, cells }` for both, `cells` being a
`shared::CellRange { first, len, whole }`. Two of them overlap where they have a cell of one storage in
common, and one contains another by its bounds (§4.13.4, §4.15.2): a range of every cell names the same
locations as the storage. An empty one has none. A union has its parts from one storage. Its record goes with
those of its parts when the manager has ended (`AuthorityTables::create_storage_union`).

**The index.** The cells of every live grant lie in the range index, beside the ranges of ordinary objects
(ADR-022 J row 4), by the storage's identity hash, and each hit is confirmed by the storage. So a question
about a cell costs O(log n) in the loans of its storage. Before, every question walked the storage loans
of the whole session. A plan's pairs are swept with the ranges'.

**The marks.** The orec has a fourth state, `Lent(version)`, and `STATE` a bit, `PARTS_LENT`; the count of
the read-only loans gives up its top bit for it (ADR-005's note on layout 16).

| Loan | Of the whole storage, as before | Of a part |
|---|---|---|
| Read-only | the count in `STATE` | its cells `Lent(v)`, and `PARTS_LENT` |
| Exclusive, ordinary | `EXCLUSIVE_ACTIVE`, every cell `Granted(lease)` | its cells `Granted(lease)`, and `PARTS_LENT` |
| Exclusive, of a transaction | `EXCLUSIVE_ACTIVE` | its cells `Lent(v)`, and `PARTS_LENT` |

`Lent(v)` keeps the cell's version. A read, a validation and the extension of a view take it as
`Unlocked(v)`, since nobody writes the cell meanwhile: a read-only loan discards no transaction that only
read. An ordinary write and a commit's lock are refused there, as `STATE` refuses them for the whole
storage. A commit can't ask the tables, because whoever waits for it may have their lock (ADR-019 D.6), so
the cell has to say it. A cell that an ordinary exclusive loan has made `Granted` stays so under what is lent
on read-only.

**Who asks the tables.** `shared::cell_is_lent` reads `STATE`, and while only parts are lent the cell's
orec. An access to a cell without a mark goes on without a lock. No mark can appear before it has reached the
cell: a loan is accepted in a world stop, and there is no safepoint in between. One can disappear, and
then the cell is free. While nothing is lent, an access costs the one load of `STATE` it always did.

**The verdict is a cell's** (`SharedCell`: the storage, its hash, the slot). The rule is the one of the
amendment on sub-leases (`visit_suspending`, before `suspending_among`), over the grants that cover the
cell. Asked for the storage it would be wrong: the holder of one part would pass for the holder of another.
The at-once rule, the diagnostics' edge, the turn of a waiting access and the position at which cells came
back (`cell_returned_since`, before `storage_returned_since`) ask for the cell as well. A member's
witness names the slot while a part of the storage is lent, and the storage otherwise.

**The return** (B.6). `mark_cells` and `unmark_cells` (`grants/cell_marks.rs`) set the marks at each
acceptance and restore them at the return, for every kind of coverage; the callers don't choose between
them any more. The marks are a function of the grants that live. The cells of an exclusive loan go to the
exclusive loan it was lent on from, or are freed above the clock. Those of any other loan are freed unless
another part covers them. The cells of all its parts come first and `STATE` after them, and nothing is
allocated. A return finds the turns of the slots that the loan covered; those of other slots it can't have
changed. The transactions waiting at their retry point are woken whatever their slot, and look again.

Where two children read the same union of n ranges, the first return asks for every cell whether the other
loan covers it. The index finds the other loan and its range (the amendment on what a large union costs says
how), so the return takes time in proportion to the cells.

**What a loan costs a transaction.** The versions of the grants stay one pair for each storage (ADR-019's
amendment "Refusals and grants in an attempt's view"). An attempt that has written slot 5 is discarded when
slot 1 is lent or comes back, once for each such event. Reads aren't affected. This holds for ordinary loans
only: a loan within another transaction suspends nobody, who meets it waits, so it is no event of the
versions (`install_grants`) and costs an attempt at another slot nothing. That is a discard whose cause
lies in the runtime, which §16.8 permits as long as the transaction completes, and it does: after 16 discards
whoever lends that storage is held back until it has committed (ADR-019's amendment on the bound of the
discards). `ConformanceProgressTest` has a manager that lends slot 2 in every attempt of a transaction
that has written slot 1 (`testALoanOfAnotherSlotIsHeldBack`). One version for each slot would spare that attempt,
and would cost every transactional write an entry more.

**An unregistration** finds the loans over a storage too (`lenders_of`), and a registration asks for the
loans of its own slots alone (`cells_lent_by`). A range that was unregistered is `InvalidFootprint` for the
manager (§4.13.4), so the manager is read from the descriptor's storage and not from the coverage.

**An image** has no loan, so the loader refuses one with a cell that is not `Unlocked`.

**Tests.** `ConformanceSharedStorageLoansTest` (F-34.3-434, F-34.3-854 to F-34.3-858) and
`SharedStorageLoanTest`: which loans go together, unions, a sequential loan, 300 loans in one plan,
transactions and loans beside writers. `SharedStorageLocalLoanTest` has the loans within a transaction,
and the fixture of §20.13.2's counterexample is a `SharedStorage` of two slots. In mt-authority `random_loans_of_parts_admit_and_mark_as_the_model_says`
compares the tables and the marks with a model that knows only who lent which cells to whom, and
`random_runs_wake_whoever_the_order_of_each_slot_gives_the_turn` lends ranges;
`a_lent_cell_is_read_and_validated_as_a_free_one_and_fails_the_commit_that_writes_it` is a transaction's.

## Amendment: what a footprint's descriptor holds, and whom it tells (2026-12-26)

A descriptor identifies storage and grants nothing (§4.11.2). So it may cross every boundary (§7.5), a
failure's summary includes it (§19.12.3), and it holds nothing of what it designates (§4.12.4). As built,
the descriptor of a range had the object in a named slot, that of a subregion an Array of its members, and
that of a whole shared storage a read-only reference to it. The first two crossed no boundary, since the
objects are a process's. The third crossed, and a range of a shared region's object did: whoever got the
descriptor read every slot of the storage or the object by `footprint target`. A union crossed nowhere,
because of the Array of its parts.

**What it covers lies in the hidden slot** (`footprint_descriptor_object::COVERED`, which was `STORAGE`): the
object of a range, an Array of the runtime's own with the members of a subregion, or the storage object.
Reflection does not show the slot, and the boundary walk leaves it out, so every kind crosses and comes
back as the same object. The named slot `TARGET` is nil but for a temporary footprint, which keeps its object
there and so crosses no boundary, being bound to its lease (§4.23.6). `PARTS` is a union's alone, a read-only
Array of descriptors. No named slot has moved, but the accessors in the kernel of an earlier layout read
`TARGET` and `PARTS` and would answer nil: such an image is refused by its format (ADR-005's note on layout 16).

**Whom it tells.** `target` and `parts` are primitives now (`footprintTarget`, `footprintMembers`):

| Asked | The owner of the region, the manager of the shared region or storage; the holder of a live loan that covers the footprint | Anybody else |
|---|---|---|
| `target` of a range | the object | `OwnershipError` |
| `target` of a whole shared storage | a read-only `SharedReference`, made anew | `OwnershipError` |
| `target` of a range of a shared storage | nil: a reference would reach the slots beside it | nil |
| `parts` of a subregion | a fresh Array of the members | `OwnershipError` |
| `parts` of a union | a fresh Array of the descriptors | the same |

The owner is told while the footprint is lent, too. A loan counts whatever its mode and its delegation
(`AuthorityTables::reaches_footprint`). An error and not nil, because nil says that there is no object.

The owner may end the registration on another worker while a process asks. `told` therefore reads the slot
once and asks about the very object that it answers; a coverage that no longer names it answers nil. And what
an ended registration covers, `Coverage::ENDED`, lies in no loan. Nothing lies in everything, by the letter,
so a borrower of something else in the region would have been let in at that moment. Lending on asks
for the authority first and for the registration under the same lock right after it, so the reason there stays
`InvalidFootprint` (`may_lend_on`).

**What it holds.** The slot is an ordinary reference, and the runtime empties it when the registration ends:
at `unregister:`, at a `basicResize:` that cuts the range, and when the owner has ended. As long as the
registration stands, the list in the region's control holds the descriptor and with it the storage, and the
control is a root while the region has not retired. So a program that keeps nothing but a descriptor goes on
working, and somebody else's descriptor keeps nothing alive that the owner's list does not. A live loan
prevents the unregistration, so a borrower's `target` stays. That holds however deep the registration lies in
unions of unions: `AuthorityTables::lenders_of` looked one union deep, and `unregister:` ended a registration
that was lent in a union within a union. The loan itself went on, since its coverage decides about access, but
the descriptor would have been emptied under it. It asks what the union is made of now (the amendment on
that). After the end `target` answers nil at once and to everybody. A weak slot would have answered the object until some collection, and the heap knows weakness
only as the format of a whole object.

*The owner's end.* The regions of ended processes and actors retire in batches (G.3). `AuthorityTables::retire`
answers the controls of the regions it retires, and the batch empties the descriptors in their lists before
the next safepoint (`Interpreter::release_ended_registrations`). A batch was due at 256 ended processes at the
earliest, so a few owners' storages stayed as long as the session. Now whoever asks for a collection of the
whole heap runs a batch first (`retire_before_collection`: `collectGarbage`, `collectGarbageCompacting`, the
idle collection and the test runner's). **This adds work to a requested collection's pause**, a pass over the
live regions and over the registrations of those that end. It has not been measured. Any other collection,
one that an allocation began, `collectCodeGarbage` or the one for a full table of actors, runs no batch and
makes none due. It did at first, and then the live regions that `RuntimeDiagnostics ledgerCounts` answers
could become fewer between two readings, wherever the heap happened to be full. So the storage of a few
ended owners stays until somebody asks for a collection, the image is idle, or a batch is due (G.3), as their
regions do.

*A shared storage* has no list that is sure to be there: only the program holds its control. The session
records the descriptors of storages weakly and by the storage's manager (`World::storage_descriptors`,
`mt_interp::storage_descriptors`), and the batch empties those whose manager has ended.

**What a batch does for them grows with what has ended**, since it runs on one worker and without a safepoint.
The descriptors first lay in an `IdentitySet`, as the non-resumable exceptions do, and a batch in which one
manager had ended went over all of them, and for each through the managers of the batch. With 100,000
descriptors kept by a living manager and 256 managers ending with one each, a batch looked at 100,256
descriptors and compared 25,665,536 managers. Now the table is filled from the first place on, and beside it
stands which places are each manager's. The batch looks at 256 descriptors, and at those only. A place is
given out once, and a full table is replaced by one for what lives, so neither the table nor the lists grow
with the descriptors that have died. `RetirementState::descriptors` counts what the batches look at
(`a_batch_looks_at_the_descriptors_of_the_managers_that_have_ended` in `executor.rs`).

> **Known limit.** The descriptor of a shared storage's footprint, whole or a range, holds the storage until its
> manager has ended. A supervisor that keeps an old offer whose summary has such a descriptor keeps the
> storage as long, though §4.12.4 says that a descriptor holds nothing. The summary has the descriptor itself
> and no copy with a weaker hold, since F-34.3-706 wants it `==` to the original. A weak hold for all of them
> would end `(SharedStorage managedSize: 1 initial: 7) footprint`, kept alone, at some collection.

A shared region never retires, so its registrations stand and hold their storage when its manager has ended.

*An image* ends every registration. A save empties nothing, since that session goes on, so an opened session
empties the descriptors it finds (`Interpreter::release_saved_descriptors`). It walks once over the image for
that, and only over one whose session had issued footprints (`session_marks::FOOTPRINT_COUNT`). What the walk
costs an opening has not been measured.

**An unregistered range of a storage** names no storage any more, so its manager can't be read from it: a
borrow of it is `InvalidFootprint` for whoever asks, and no longer `OwnershipError` for a stranger.

**Tests.** `FootprintDescriptorTest`: who is told what, also while the registration ends on another worker,
every kind across a boundary, a union that its borrower lends on, a transfer beside a kept descriptor, the
end of a registration, none while it is lent in one to four unions, and what is held, by an object that is held
weakly and lies in the described storage. `ConformanceRestartOfferTest` has the
summary's descriptors, and `executor.rs` in mt-interp an image
(`a_descriptor_holds_nothing_in_an_image`).

## Amendment (B.3, G.3: what a union is made of, 2026-12-27)

The parts of a union may not overlap, and an empty registration overlaps nothing, itself included (§4.13.4).
So a union may name an empty range twice, a further union that one twice, and so on. Every walk went from
part to part and came to each once for every path to it: the validity, the disjointness that `unionOf:`
checks, the coverage of a loan, the empty registrations that a plan names, and what the boundary engine and a
waiting access ask. Each level doubles that. Forty lines of a program were enough to occupy the runtime for
hours, under the lock of the tables, and nine levels with a wide Array for a loan. And the walk for the
validity kept a list since the amendment on the parts of a descriptor, though the acceptance of a loan
asks it (`install_grants`), which allocates nothing after the reservation (B.3 step 4, §27.6).

**The record keeps what a union is made of** (`FootprintRecord::registrations`): the ranges, subregions and
storages it comes to through its parts, each once, in the order of their ids. `add_footprint` puts it together
from its parts' lists, when a union is formed, where allocating is allowed. The tables' questions go through
`AuthorityTables::registrations` and have neither a recursion nor a list of their own:
`footprint_is_valid`, `empty_registrations`, `footprint_names_slot` and `footprint_holds`. `parts` stays, for
`union_parts` pairs its ids with the descriptor's Array. The two walks over the descriptors, `leaves` and
`covered_parts`, need the objects; they pass over a footprint they have seen. Nothing is lost by it: what
is not empty can be named only once in a union, or it would overlap itself. A loan's coverage is one list
of these now, where it repeated the unions' nesting.

A registration keeps its id for good, and once it has ended the id answers invalid (G.3), so the list never
has to change. No image has records of footprints (ADR-017 H), so none has these lists.

> **Known cost.** A union's list is as long as the registrations it is made of, and it stays as long as the
> records of its region: for an owned region until its owner has ended, and for a shared region, which never
> retires, until the program ends. The list over a shared storage goes with the storage's manager. A program
> that collects n footprints one by one keeps n unions and about n²/2 ids of four bytes in all: 2 MB for a
> thousand, 200 MB for ten thousand. One union of all of them costs n. It took n² steps before as well.

**Tests:** `mt-authority`'s `a_union_asks_each_registration_once_however_often_it_is_named` and
`a_loan_of_unions_within_unions_is_accepted_without_an_allocation` (a debug build); `executor.rs`'s
`a_loan_covers_what_a_union_names_again_once`; `ConformanceOwnershipTest >>
testAnEmptyFootprintIsNamedInAUnionAgainAndAgain`, with forty levels. The first and the third count.

## Amendment (B.3: what a large union costs, 2026-12-27)

A union may name as many footprints as a program has registered, and one request may name a union. What
goes through its parts under the lock of the tables lets every other process wait that registers, lends or
returns.

**The pairs of a plan** (B.3 step 1, §4.16.3). A plan of at most 16 requests was checked pair by pair, each
part of the one request against each part of the other, and for empty registrations against their list again,
once in the validation and once more at the acceptance, under the write lock. So a plan of two unions of n
footprints took n² steps, in 0.10.0 as well. Now the parts decide (`few_parts`): a plan that names more than
16 is swept as a plan of many requests is. The sweep compared subtrees pair by pair too, each pair from both
sides. Now they are sorted by their subdivision, and each part looks its own subdivision and those around it
up among them (`earliest_subtree`). A plan of up to 16 parts is checked as before. Looks at a part, for one
check of two unions of n footprints each:

| n | Empty, before | after | Ranges, before | after | Subregions, before | after |
|---|---|---|---|---|---|---|
| 100 | 30,301 | 700 | 10,201 | 500 | 10,201 | 1,100 |
| 1,000 | 3,003,001 | 7,000 | 1,002,001 | 5,000 | 1,002,001 | 11,000 |
| 3,000 | 27,009,001 | 21,000 | 9,006,001 | 15,000 | 9,006,001 | 33,000 |

The answer is the same, the first request that clashes with an earlier one. `mt-authority`'s
`a_small_plan_of_large_unions_is_refused_where_the_pairwise_loop_refuses_it` compares the two on random
plans of every kind of footprint, and `two_large_unions_are_checked_without_a_look_at_every_pair` counts.

**Lending on** (B.3 step 1, §4.15.2). Whoever has borrowed a footprint may lend on what lies within it. Each
part of the request was compared with the parts of the loan until one contained it, twice again: 5,150
comparisons for a union of 100 that is lent on whole, 501,500 for one of 1,000 and 4,504,500 for one of 3,000. For
a plan that names more than 16 parts, what the issuer's loans cover is sorted once (`HeldParts`), and each part
is looked up in it: 100, 1,000 and 3,000 lookups. A range lies within a loan if one range of the loan contains
it, as before; two that adjoin do not do together. `reserve_grants_of` makes the room, which is why
`reserve_borrows` is told the issuer. Then the request is compared with the live loans of the region. The loans
that it is delegated from are left out before that comparison now and not after it.
`what_a_holder_of_many_parts_may_lend_on_is_found_as_by_a_comparison_with_each` compares the two ways on random
loans.

**Forming a union** (§4.13.1, G.3). `unionOf:` compares its parts without the lock of the tables, which it takes
for the union's record alone, in proportion to the registrations beneath it. But it is one primitive, and a stop
of the world waits for its end. It compared each leaf of a part with those of all parts before, n²/2 for n
footprints. They are sorted now (`parts_are_disjoint`). And it walked through what is beneath each part anew:
a graph of unions, each of all w unions of the level below, took w³ steps for every level. One list for the
whole call says now under which part a footprint was met first (`Leaves`). What a later part names again overlaps
itself if it is not empty, and is looked at once more, since a union of empty ones may be named again. So the walk
takes at most twice the size of the graph.

| Footprints of one union | Comparisons before | Leaves sorted now |
|---|---|---|
| 100 | 4,950 | 100 |
| 1,000 | 499,500 | 1,000 |
| 3,000 | 4,498,500 | 3,000 |

| Graph over empty ranges, wide × deep | Steps before | after |
|---|---|---|
| 10 × 4 | 4,210 | 1,010 |
| 40 × 4 | 259,240 | 16,040 |
| 120 × 4 | 6,940,920 | 144,120 |
| 120 × 8 | 13,852,920 | 374,520 |

`the_parts_of_a_union_are_disjoint_where_a_comparison_of_each_with_each_says_so` compares the sorting with
the old comparison.

**Beside another loan** (B.3 step 1, §4.11.3). A request was compared with each live loan of its region that has a
part which is no range, each part with each, and one that names a subregion with the loans of ranges too. So a
union of n subregions beside another loan of n took n² steps, twice, in 0.10.0 as well. Where a request
names more than 16 parts they are sorted once (`SortedParts::fill_asked`, the list that lending on is looked up in),
and each part of a live loan is looked up among them: its slots, its subdivision and those around it, and
among the subdivisions around the request's parts. The grants that it meets are the same and in the same
order: `the_live_grants_that_a_large_request_meets_are_those_of_a_comparison_with_each`. Comparisons before and
lookups after, for one check of the second loan, each a union of n:

| n | Before | Subregions beside subregions | Ranges beside subregions, either first |
|---|---|---|---|
| 100 | 10,101 | 500 | 400 |
| 1,000 | 1,001,001 | 5,000 | 4,000 |
| 3,000 | 9,003,001 | 15,000 | 12,000 |

**The return of one loan among many** (B.6). `remove_grant` looked for the loan in the list of its region, or
of all loans over shared storages, so n loans that lived at once took n² steps to return: 249,496 for
1,000 and 2,248,490 for 3,000. A grant knows its place in that list now (`Grant::place`), and the last one takes it:
one step for each.

**The holder's own accesses** (B.4 step 4). Each access to an object of which a range is lent asks whether a loan
of the accessor has a range that contains every slot touched. The loan was gone through from its first part to
its last, and once more for the verdict's decider (`admission_decider`). So a child that had borrowed 3,000 ranges as
one union and wrote each slot once took eighteen million steps, in 0.10.0 too. A loan of more than 16 parts is asked
through the range index now (`lends_every_slot`), and the decider goes through the coverage only where a
loan is held for a whole operation. A loan of fewer parts is gone through as before, so that who borrowed one
range pays nothing for it, and an object of which nothing is lent is never asked for here. The 3,000 writes look
at 3,000 parts and 133,031 nodes of the index now, where an access had looked at 69,513 nodes for the loans
over its slot already.

> **Known cost.** A write into an object of a borrowed *subregion* goes through the loan's parts until one
> contains the object's subdivision (`covers_sub`): a loan does not remember a write by the tag, as it
> remembers a read, since what is stored is judged each time. So n writes into a union of n subregions take
> n²/2 steps. One subregion that contains all the objects has one part, and ranges are found by the index.

**What a child may capture** (B.4, `validate_structured`). A captured object may lie in what the plan lends
the child. A union had an entry for each of its ranges, and for each entry all registrations of the union
were gone through, for each captured object. What the plan lends is made into two sorted lists now
(`LentStorage`), the objects of which it lends ranges and the subdivisions that it lends whole. A captured object is looked up
in the first, and its subdivision with those around it in the second. The coverage of the plan's requests says
both, so no registration is read, and the entries of A.7 (`CoveredFootprint`) are gone. What a collection
lends to all its invocations is sorted once.

Registrations looked at when a child starts, before, and lookups in the two lists after:

| n | Two Arrays, n ranges of each: before | after | n objects, a range of each: before | after | n objects, a subregion around each: before | after |
|---|---|---|---|---|---|---|
| 100 | 20,504 | 406 | 500,252 | 402 | 5,253 | 403 |
| 1,000 | 2,005,004 | 4,006 | 500,002,502 | 4,002 | 502,503 | 4,003 |

**A part and its number** (B.2, B.4 step 4; ADR-022 J row 4). A node of the range index names its part by a
number. That was counted by going through the loan's unions (`nth_slots`), at each hit, and who needed the
part went through the loan once more. So whatever met n parts of a loan of n parts took n² steps: lending on a union
of ranges, borrowing for reading what another reads, and the first return of the two. A live grant's coverage has no
union within a union now (`Coverage::flattened`), a part's number is its place, and the index hands over the part
itself (`visit_parts_over`). Steps for a union of n ranges of one cell each:

| n | One acceptance beside the same loan or beneath it, before | after | The first return, before | after |
|---|---|---|---|---|
| 100 | 5,050 | 100 | 30,401 | 401 |
| 1,000 | 500,500 | 1,000 | 3,004,001 | 4,001 |
| 3,000 | 4,501,500 | 3,000 | 27,012,001 | 12,001 |

**Against a model** (*added 2026-12-28*). `grants::lent_unions` holds random loans of unions, lent, lent on and given
back, against sets of slots that know nothing of an index or a sorted list. It asks each plan twice, and
something may end, return or be lent between the two. The other random tests compare the lookups with the
comparison of each with each, so they would not notice a fault in the overlap rule itself.

## Amendment: what a verdict rests on once the lock is released (2026-12-27)

A verdict is made under the lock of the tables, and what it allows happens after the lock has been released.
Nothing new, but it stood in several places and nowhere as a whole:

1. **A grant over the cells of a shared storage, or over a shared region, appears only in a stop of the
   world.** One over an owned region appears without a stop, but it changes the verdicts of its issuer alone: who
   else reaches the storage does so by a loan, and a grant that would take something from that one is refused.
   The issuer accepts it itself and empties its own caches. In a sequential lending (B.7) the loan appears
   anew for each invocation, by the worker that starts it. The issuer has emptied its caches when the
   operation was admitted, and until the operation ends it waits in the join.
2. **No safepoint lies between a verdict and the access that goes by it.** So no stop of the world, and no new
   grant, can fall between the two. Where a process has to wait there, it asks anew. So does a primitive that
   allocates or stops the world itself between the two (`local_grants::resolve_again`): it asks for the object
   read anew, and where it is refused it gives back what it has charged and signals, as after the first
   question. Until 2026-12-28 several did not, and went by a verdict that a loan had overtaken.
3. **A return can come at any moment, and it makes the accesses of all others freer.** A verdict that admits
   stays right, and one that refuses was right when it was made. Who loses something is the holder, who returns
   the loan itself or has ended, and is in no access then.

What rests on them:

| What outlives the lock | Rests on | Where |
|---|---|---|
| The access to a cell, in ordinary execution or in an attempt | 1, 2, 3 | `access_in`, `ordinary_in_attempt` and `await_in_attempt` in mt-facilities' `shared.rs` |
| The access to an object of which a range is lent, which the barrier decides each time | 1, 2, 3 | `barrier_miss` |
| "This cell is not lent", without the lock at all | 1, 2; a return restores the cells before it clears `STATE` | `shared::cell_is_lent` |
| A process's verdicts by tag, and the inline check of compiled code, which reads the same caches | 1, with the caches emptied at the acceptance: the issuer's, or everybody's in the round of a shared region (ADR-019 J.6) | `AuthorityContext`, `Interpreter::install_in_round` |
| The members and loans of a subregion that is registered in a shared region: judged before the round, the members again in it | 1, and that only the manager could lend them meanwhile, which is the process that registers | `region_register_subregion`, `register_members` |
| What a primitive reads of an object after an allocation, or completes after a stop of its own: a copy, the arguments of a host operation, the fields of a failure's description, a value under construction | nothing: it asks again before it reads or writes | `shallow_copy`, `prim_array_as_read_only_copy`, `host_arguments` and `host_list`, `Encoder::field` and `Encoder::bytes_of`, `complete_unless_changed` |
| What the report of an unhandled exception shows of it, after its offer has been described | nothing: it asks for the exception again, and shows a completed text alone, which no loan concerns | `describe_exception` |
| What the runtime keeps beyond the call that has named it: an actor's environment, the arguments of an answer to an offer | nothing: the program's Array is read once, through the barrier, and what was read is judged and kept, in an Array of the runtime's | `prim_declare_environment`, `prim_answer` |
| The tag and the origin of a `TransactionFailure` that leaves a further transaction, which the new one takes over | nothing: it asks for the failure and reads both before it allocates; where it may not read it, the class says them, as in the description | `first_crossing` in mt-tx's `export.rs` |
| The builder and the buffer of an append, which may allocate a larger one between two looks | nothing: each look asks for both and reads them anew; and of the appends to one builder each is one step for the others, under a lock with no safepoint beneath it (`Heap::no_stop`) | `append_step` in `text.rs` |
| What `target` and `parts` answer | 3, and that the object is read once, before the question | `told` |
| The note of a verdict in a member's witness | nothing: it is made under the lock and decides nothing by itself (ADR-020 D.3) | `verdict_subject` |
| The turn of a waiting access | nothing: whoever is woken asks anew under the lock | `turns`, `further_turns` |

**So whoever adds** a grant over shared storage that appears without a stop, a safepoint between a verdict and
its access (an allocation in the heap, a send, a wait that goes on where it stopped), or a return that takes
something from somebody else has to look at every row. A new place that keeps a verdict belongs in the table.

**A build with debug assertions checks point 2 for shared objects** (2026-12-28; mt-heap's `admitted.rs`,
`barrier::check_admitted`). The worker's handle on the heap lists the objects that a verdict has admitted, each
with whether it may be written, and empties the list at every call that could reach a safepoint, whether it
does or not, and when it goes on with another process. A trusted access to an object of a shared region, or to a cell of a shared storage, that is not on
the list ends the process and names the line of the access. So a test needs no loan, no second worker and no
collection to find such a place: it only has to pass there. Region 0 is exempt, since nobody can lend it. **The
check knows the trusted accessors of shared objects and the cells, and nothing else:** no write of an object's
header, not the interpreter's own access to the slots of a receiver, which asks and accesses in one step, and
not the plain trusted loads, which are for the runtime's own objects. A release build has none of it. The
places that were found after it had passed over them lay beyond those limits. The report of an unhandled
exception, and the tag and the origin of a failure that leaves a further transaction, were read by plain
loads. And of an actor's environment nothing was read too late, but the program's own Array was kept. The list to
read for that second kind is where the runtime can keep an object at all: the object fields of the ledger's
records, of `Process` and of `World`, and the roots of the authority tables. The calls of `Heap::local_escape`
(ADR-037 C.4) are only a part of it.

**A transaction is no exception.** An attempt records the state of the grants with its read, after the verdict
(`admitted_under`). A loan that begins later changes that state, and the commit notices it. One that begins between
the verdict and the read is recorded as if it had stood all along: the attempt commits what the borrower wrote.
Within the barrier nothing can begin there. The verdict, the record and the access take the heap for reading,
and every safepoint needs it for writing (`&mut Heap`), so the compiler keeps them apart, and an attempt's
logs lie outside the heap. That leaves a primitive that asks in one call and accesses in another, which is what
the check watches, in an attempt as elsewhere.

## Amendment: the members of an ended registration (2026-12-27)

A member of a subregion kept the subdivision of the registration after `unregister:`, and no other subregion
took it: `registerSubregionContaining:` was `InvalidFootprint` for it for good, while a range of it could be
registered. A program that divides its data anew for each phase met that in the second one. §4.13.5 says now
that the members belong from the same acceptance to the subdivision that then encloses the ended one, and
that they may be registered anew, together or apart.

**Nothing moves at `unregister:`.** The members keep the tag of the ended subregion, and that subdivision, which
is no longer valid, counts as bookkeeping of the runtime from then on, as a lease's fresh one does (C.4, C.8):
`AuthorityTables::is_direct_member` passes over it. So the acceptance stays the one step in the tables that ends
the registration. There is no list of members to walk, which the descriptor has given up by then, no write to
an object, and no round for a shared region. The next registration writes the tags, as every one does. It
checks each member's live leases and loans as before, so a member whose range is lent is `BorrowConflict`
until the loan has returned. A range is found by its object and not by the tag, and stays registered through
both.

**What an attempt has read.** A transaction records what it read of a shared region's object under the object's
tag, with the state of the grants over that subdivision (ADR-019's amendment on refusals and grants in an
attempt's view). The next registration takes the object out of the ended subdivision, which no later grant
concerns, so a loan in the new subregion would not have reached the record: the transaction could commit
with a read of the slot and a read of something the borrower wrote under the loan. The registration
therefore changes the state of every subdivision that its members leave (`AuthorityTables::members_leave`),
in the round that writes the tags. `register_subregion` had done that for the root, and at every registration,
which threw away the work of attempts that had read any object in no subregion. A registration of former
members leaves those alone now. An owned region needs none: nobody but the owner reads its objects, and it
registers nothing inside a transaction.

**The old descriptor** stays invalid. Its footprint id is never issued again (G.3), whatever is registered since.

**Nested subregions** are an optional capability (§4.13.1) that ManyTalk leaves out: the corpus registers under
the root alone, and no operation names another parent. The tables take one, and the rule holds there: an
inner subregion stays registered when the outer one ends, and its members belong to the region once it has
ended as well.

**The control's list** held the descriptor of every registration there had ever been: each collection
marked them all, and `registeredFootprints` looked at each, so phases became slower the more there had been.
A list that is full leaves out the ended ones now, as a shared storage's already did
(`make_registration_room`, which both use). It has room for twice what is registered then. The others
keep their order, by which `registration_with_id` searches. Every end of a registration takes from the
descriptor what it covered (the amendment on what a descriptor holds), so nothing is left to do for one
that the list no longer has when the region retires.

**An ended subdivision goes with its last member.** Objects carry its tag, so it cannot go at the end of the
registration. But a loan of a whole shared region changes the state of every subdivision in the region, when
it begins and when it is returned (`grants_change_beneath`), so with one left by each registration the work of
a phase grew with the number of phases before it. A subregion's record therefore counts its members
(`Subdivision::members`, in place of the mark that it has none). The count is exact: a subregion never gains
a member, and an object leaves its tag only in the registration of another subregion, which writes the new
tags, then changes the state of the grants under the old ones, and takes the members off the ended
subregion's count last. At zero the record goes and leaves its parent's list. A subregion without a member
goes when it ends. An attempt that has read under the old tag notices all the same, since the state it compares
with lies in the stripes, by the tag, and not in the record. The loan of an empty range hinders no
registration (§4.13.4) and may still name the subdivision, which then stays (`range_grants`).

**The walk over the parent's list.** An ended subdivision whose record goes is only counted in its parent's
list of children (`child_retired`). Once more than half of the list names such ones, `compact_children`
walks it and takes them out. That happens in the registration that takes the last member away, so in a
shared region inside its quiescence round, while the world is stopped. (For a subregion without a member
it happens at the end of its registration, which stops nothing.) The parent is the region's root. Its
children are the registered subregions and the ended ones that still have a member, beside the fresh ones
of allocation leases. Counted on 2026-12-27 in a shared region, with one object that is registered again
and again:

| Registered subregions beside it | Registrations | Walks | Longest walk | Children walked for each registration | Instructions of the dearest registration in its round |
|---|---|---|---|---|---|
| 1 | 200 | 66 | 5 children | 1.7 | 17,000 |
| 1,000 | 3,000 | 2 | 2,003 | 1.3 | 55,000 |
| 10,000 | 30,000 | 2 | 20,003 | 1.3 | 445,000 |

- **On average** the walk costs the same whatever is registered, fewer than two children for each
  registration: a walk over n children has more than n/2 behind it whose records have gone.
- **The worst single stop grows in proportion to the children**: 445 thousand instructions at 10,000
  registered subregions, where a registration without a walk takes about 10 thousand. Whoever keeps a
  million registered has to expect a hundred times as much in one stop, once in about a million
  registrations.

The fresh subdivisions of allocation leases go from the list by the same rule, before this amendment too.

**The tag stays taken.** A census gives a tag away without a look at the caches of a running process, because
these name only tags over which the process has authority, and none of those retires while it lives (ADR-022 J
row 5). An ended subregion's would. Had it been given away, the owner's cached verdict would have admitted an
access to somebody else's object: with a shared region's, a transaction of the owner missed what another
process had written. So the region keeps the tag (`RegionEntry::left`, as runs), and it awaits a census with
the region's own, once the owner has ended: it may be given away with its region only. Until then nobody can
meet it again, and what a cache, a transaction's reads or a parked process say about it is about nothing. To
flush the owner's caches at the registration would do as well, but it would be right only as long as every
place that keeps a verdict is known.

> **Known cost.** Each registration of a subregion takes one of 2³² tags. It comes back once the region's owner
> has ended, from a shared region, which never retires, not before the program ends: a thousand registrations
> a second there use them up in about fifty days. In 0.10.0 it was the same, and the record stayed with the
> tag. It still does where a member dies in an ended subregion, since that one is not counted off.

**Tests.** `ConformanceFormerMemberTest` (F-34.3-867, F-34.3-868, many rounds, and a stranger's transactions
meanwhile); `ConformanceAuthorityViewTest >> testAReadGivesWayToALoanInANewSubregion`; `mt-authority`'s
`the_members_of_an_ended_subregion_belong_to_the_one_around_it`, with nested ones; `executor.rs`'s
`an_image_saved_before_former_members_are_registered_anew` and `a_controls_list_does_not_grow_with_what_has_ended`;
`FootprintDescriptorTest >> testAControlForgetsTheRegistrationsThatHaveEnded`. The last two count. For the
subdivisions `ConformanceFormerMemberTest >> testEndedSubregionsLeaveNothingBehind`, which counts them after
five hundred rounds, and `mt-authority`'s `an_ended_subregion_goes_with_its_last_member` and
`an_ended_subregion_stays_while_the_loan_of_an_empty_range_names_it`. For the tag `mt-conformance`'s
`what_was_allowed_under_an_ended_subregion_says_nothing_of_new_objects` (`tx_grants.rs`) and `executor.rs`'s
`an_owners_end_gives_back_the_tags_of_its_ended_subregions`.

## Amendment (B.3, E.3, F.2: a plan is read once, 2026-12-27)

An operation that takes a plan read it several times, with `rt_slot`, the runtime's own read, which asks
for no authority. A fork read it three times before the acceptance and again after it, when the child's
`ChildAuthority` is made: the Array of the requests, then the footprint or the name and the destination of
each. A parallel operation keeps the plan in its record and read the answers and the requests of it for
every invocation. The façades of the corpus hand in a completed `CapturePlan`, but nothing makes a
program do so: `CapturePlan basicNew setSnapshotting: …` is a plan too, its Arrays may lie in a shared
region, and a slot of it can be lent. What another process wrote there after the judgement reached the
child. An object of another class ended the run (`unexpected object layout: slot read`), from any task that
shared the region.

**Rule.** Every operation that takes a plan begins with `plans::own_plan`: `scopeFork`, the collections
and reductions, over empty input too, `childCreate` and `safeCallableCreate`. A plan that nobody can
change stays as it is, and nothing is allocated for it: a completed value whose Arrays are read-only and
whose requests are completed, down to the Array of footprints of an `exclusiveEach:`. Of any other the
changeable parts are read once, through the barrier with the caller's authority
(`primitives::read_arguments`), into read-only copies that take the argument's place. So a lent part is
`AccessSuspended` and a foreign one `OwnershipError`, before any effect, and a primitive that parks and is
issued again finds what it has read. Everything after it reads the argument as before, the record of a
parallel operation included. The other parts of a plan are not copied: a descriptor, a lease's handle and an
answer plan are made by the runtime alone and are read-only or protected, and it knows each by its tag.

A `BorrowRequest exclusiveEach:` holds an Array of its own that is not read-only, so its plan is copied at
each operation, four objects in all.

**Tests.** In `StructuredPlanTest`, on both executors and without a race: a plan with a lent part, at
eight operations and for two parts; invocations that change the plan, or its Array, for the next one. In
`mt-conformance`'s `argument_arrays.rs` another worker writes one of six kinds of things into the Array of
the requests, or of the footprints, at the first stop inside a fork; and a transaction's operation takes a
plan that has to be copied, which a debug build holds to the attempt's own storage.

## Amendment: the owner waits for the next settled child (E.2, D.2, D.3, E.7; 2026-12-27)

**Context.** An owner that cancels its scope with a first result in hand (§10.5) could not wait for the
first result: `value` waits for one child. The administrator's decision D246 gives the owner one
operation more: `TaskScope >> nextSettled` answers the `ScopedResult` of the next child that has
settled, each child once and in the order in which they settled, whatever the outcome; `nil` when
every accepted child has been answered (§10.3).

**The declaration.** The handle has to be answered even if the program has dropped it, and nobody can tell
that an owner will never ask. A scope that kept every child on that account would keep every result until
its exit, in programs that never ask as well: 72 bytes for each settled child whose result is `nil`, 169
with an Array of ten, counted over 100,000 children of one scope. So the owner says beforehand that it
will ask. `keepSettled` is accepted until the scope has accepted a child, and `nextSettled` is a
`ScopeStateError` without it.

Considered and left out:

- *Keeping always.* The cost above, without a word to the program that pays it.
- *Recording from the first request on, or holding the handles weakly.* Both lose children. The example of
  §10.5 drops its handles and asks after the forks.
- *The owner says that it will not ask*, or *a fork whose child is not answered.* Programs that run today
  would grow until somebody changes them.
- *A second way to open a scope.* It could not come too late. But `run:` and `run:answering:` would each need
  a twin, and every further form too.

**The record (E.2).** `ScopeRecord::settled` is a queue of `ScopedResult`s, `None` without the declaration:
the forks that have settled and have not been answered, in the order of settlement. It is the order and
also the holder (§4.12.4); its entries are ledger roots. The operation takes the first entry, and from then
on the scope holds no handle and no result of that child, only what its recorded outcome contains, the
description of a failure. The fork's pid and state stay in the record until the exit, 9 bytes, as in every
scope. A join releases no entry; the record goes with the exit.

The room is secured before a fork's acceptance (D.2; `Ledger::secure_forks`): for every fork that is
unfinished or unanswered. A denial is row 1's `ResourceExhausted`, with nothing accepted. The settlement
allocates nothing (§27.6.8). A fork that was accepted and could not begin (row 2) settles like the others
and is answered as a failed child.

**One step of settlement (D.3 as amended again).** A fork's settlement sets the scope's condition where the
fork did not succeed, publishes the outcome and records the fork in the scope, each on its own
(`Ledger::settle_fork`). An owner on another worker could so see one fork settled and a second one not, and
be answered the second, whose record overtook the first one's. In a scope with the declaration all of it is
one step under the scope slab's lock, with the place in the queue. The order of the queue is therefore the
order in which the outcomes became visible. The fork's leases have returned before (§4.22.7). The child's
shard is locked inside, as at a fork's acceptance; nothing takes the two the other way round (D.1). Who
waits for the fork, for the scope or for the next fork is woken after the lock. The siblings that a failure
cancels are woken under it, as wherever a scope is cancelled: they cannot be gathered without allocating.

The place in the queue could be the settlement itself, and the lock need not be held for the publication.
But then `state`, `value` and `outcome` of a handle would take the lock at every look, where they take none;
the handle would need the publication all the same, for the time after the exit; and an owner that waits in
`value` is woken by the child's record, before the place is taken, and would have to wait again.

**The wait.** The primitive `scopeNextSettled` looks at the record under its lock (`Ledger::next_settled`):

| The record | The primitive |
|---|---|
| Without the declaration | `ScopeStateError`, also without any child |
| The queue has an entry | Takes it and answers it |
| The queue is empty, and no fork is unfinished | Answers `nil` |
| The queue is empty, and a fork is unfinished | Notes that the owner waits for the next one (`ScopeRecord::awaited`) and parks on `WaitReason::Scope`, with the mask as it is |

The next settlement clears the note and wakes the owner, whose send is executed again. Taking an entry is
the last thing that the primitive does. A wait that ends otherwise, by the owner's cancellation or by a
handler that leaves from an offer, has taken nothing, and there is nothing to give back. The note that such
a wait leaves costs one wake for nothing at the most.

A child that has settled is answered before an offer is looked at, as by `value`. In a scope with an offer
channel the primitive fails into its method where it would park, and the method loops over `offerAwait`,
which takes a `TaskScope` too (ADR-041 J.1).

The owner waits for any of its children. `RuntimeDiagnostics waitChains` names the child that it waits for
only where one alone is unfinished: with several, a cycle through one of them is no deadlock.

**Refusals.** `OwnershipError` first, then `ScopeStateError` after the exit, as for every operation of a scope
(§10.9). Both rows are forbidden in a transaction (ADR-020 H.7), and the effect gate refuses them before
they run, whether or not a child has settled (§10.6).

**What does not change.** The operation closes nothing, marks no outcome as delivered and takes no part in
the arbitration. The failures of a `ScopeFailure` stay in the order of the forks (D.5).

**What a scope pays.**

| | Without the declaration | With it |
|---|---|---|
| Memory of its record | 32 bytes more than before, 1,096 | The same, and 8 bytes for each fork that is unfinished or unanswered, up to twice that while the queue grows |
| A fork's child record | 208 bytes, as before, with a flag in what was padding | The same |
| Locks at a fork and at a settlement | As before | The scope slab's lock is held for the publication as well, and taken once also for a fork that did not succeed, where it was twice |
| Roots at a collection | As before | One for each settled fork that has not been answered |

**Tests.** `ConformanceNextSettledTest` (F-34.3-871 to F-34.3-879, F-34.3-881 to F-34.3-883),
`ConformanceStructuredExhaustionTest` (F-34.3-880), `mt_ledger::scopes`' unit tests, among them two
threads that settle a fork each while the owner looks, and `mt-interp`'s `tests/executor.rs`, an owner that
is cancelled by a child that settles at once.

## Amendment (a failed assertion in a child is a failure of the test, 2026-12-31)

The administrator's decision D245 (2026-12-26; skips 2026-12-27): "the assertion says the same thing whether it runs in the
test itself or in a child". F.7's `runCase` looked at the cause of a `ScopeFailure` alone. A failed assertion in a
fork or a callback was an error without its text, and one in a scope's body was a failure even beside a child's real
error. It is a rule for the runner of tests, in SUnit's sense of failure and error; §§8.9 and 10.5 stay as they are.

- **The rule.** Every entry a failed assertion, or a skip beside one: the test has failed. Every entry a skip: it is
  skipped. Anything else among them, a failed settlement or cleanup included: it is an error. Cancelled siblings are no
  entries. The runner looks through nested failures, those of parallel collections and reductions, and what a future or a
  transaction delivers.
- **One place:** `TestCase >> runCase`, with `TestEnding`, which notes what ends the test, and `CombinedFailureReader`. It
  signals the assertion or the skip afresh, so that every runner sees it, or passes the exception on with a longer text.
- **An assertion is known** by the class of the exception, and in a description by the class that its schema names, the schema
  being the protected type tag (§19.11.2, §19.11.7), or by its class name where it has no schema. `TestResult` went by the
  name of the tag, which any schema can declare.
- **`NoResult` is an observation and no entry** (E.7: "never a new child failure"). When the body asks a failed fork for
  its value, what it gets has the description that the scope's failure has as well. One of a cancelled fork is no entry
  where a child of that scope has failed and one was cancelled; else it is an error. A `NoResult` that a *child* fails
  with crosses as its class name and text. That does not show an assertion, so the test is an error.
- **Scopes in the bodies of scopes.** In a description the causes come one behind the other: that of a scope whose body is a
  scope has the inner scope's failure and behind it the failure of the inner body. A cause has the origin of the whole
  description, and a child's failure that of the child. So a scope's failure without children of its own is a link only
  where a further cause stands behind it. One that a program has signalled itself tells of nothing, and is an error.
- **What is not kept** (`omitted`, `isTruncated`, `operationFailures`, a description that was lost, §27.6.4) cannot be
  shown to be an assertion, and is an error.
- **`tearDown`** is read together with what has ended the test. After an error or a cancellation of the test, whatever it
  fails or skips is an error whose message names both: under `manytalk test` it is the last exception that ends the
  process.
- **What the test has handled** does not count. A handler in the test can take the `ScopeFailure` of a body that has
  failed an assertion, and the test goes on. This happens under `manytalk test` alone: a runner's handler takes the
  assertion first (§10.8) and records it.
- **One record for a test.** Where a child fails after a runner's handler has taken the assertion of a scope's body, its
  failure replaces that transfer and arrives as well. `runCase` reads both together. `TestResult >> runCase:` counted them
  as two outcomes. No assertion and no skip replaces the record of an error.
- **An error that a cleanup block replaces is gone**, in the test itself as in a child: of `[ Error signal ] ensure: [ tests
  new fail: 'x' ]` the runtime keeps the failure of the cleanup block alone (§5.4). In a child, and under `manytalk
  test`, the test fails with `x`, and nothing says that there was an error. `TestRunner` has recorded the test's own error by
  then. The runtime could record the replaced failure as a cause of the other; it doesn't yet.
- **Not changed:** a handler's `return:` that leaves a scope waits for the children and does not cancel them. When an
  assertion fails in the body while a child waits to be cancelled, `TestRunner` therefore waits until the test's limit,
  where `manytalk test`, which has no handler, ends the test at once.

Tests: `FailedChildrenTest` with `FailedChildrenFixture`, `ToolSessionTest >> testATestRunNamesTheChildThatFailed`, and
`a_failed_assertion_in_a_child_is_a_failure_of_the_test` (`crates/manytalk/tests/test_cmd.rs`).

## Amendment (B.2, C: the parts of a grant under a changed class layout, 2027-01-01)

§28.3: a layout modification is no conflicting one in the sense of §4.13.4. The grants stay, and with them who may access what. A part of a
coverage over a *named variable* (§4.23.3) is kept as the object and a slot number, which a change of the class may move.

- While the change visits the roots, `Coverage::trace` gives each such part its variable's new number, in a grant and in a request that waits for
  its acceptance. The range index has the number in its key, so the grant table moves the key too.
- A part whose variable is removed has the length 0. It covers nothing, conflicts with nothing and is returned with its grant.
- Parts over indexed slots are counted from the first indexed one and don't change. A registered range keeps what it names, whatever
  is added before it.
- Every verdict that an execution has cached is dropped in the same stop.
