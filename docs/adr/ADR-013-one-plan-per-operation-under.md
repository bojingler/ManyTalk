# ADR-013: One capture-and-authority plan per operation, passed with `under:`

Status: Accepted (owner approval 2026-10-17: the keyword `under:` confirmed, "please record
ADR-013 accordingly"; the two remaining choices — the combined value keeps the spec name
`CapturePlan`, and the specification's illustrative combinatorial selectors survive only as
aliases in the compatibility parcel — were recorded as recommended and stay overturnable until
the implementing stream lands)
Date: 2026-10-17
Spec: §4.11.3 (one acceptance point per effectful operation), §4.13 (descriptors grant nothing),
§4.15–4.16 (borrows), §4.21.2 (allocation requests: "Creating the request grants no authority";
structured children only), §4.21.3 (compound acceptance: the plan's requests are validated
together), §4.21.11 (a combined capture, borrowing and allocation-plan interface "equivalent to"
`fork:snapshotting:borrowing:allocating:`), §4.22 (redelegation depth), §6.8.5 (cell policies:
snapshot, live shared, borrowed), §6.8.6 (capture plans: descriptive; the same facility for tasks,
structured forks and parallel collection operations; unknown or ambiguous names rejected), §6.9
(safe callables), §8.11.3 (transfer-result creation answers the receiver), §27.6.2–27.6.3
(reservation before acceptance), §31 (diagnostics)
Related: ADR-004 (capture plans as keyword messages), ADR-011 D.1 (`capture::resolve_plan`),
ADR-012 (immutable temporaries)

## Context

The specification's illustrative selectors put every plan facet into the selector:
`futureSnapshotting:`, `fork:snapshotting:borrowing:allocating:`,
`parallelCollect:snapshotting:borrowing:allocating:`. Each optional facet doubles the selectors of
an operation. M2 already shows the effect with two facets (snapshot names, transfer receiver):

| Operation | M2 façade selectors |
|---|---|
| future | `future`, `futureSnapshotting:`, `futureTransferTo:`, `futureSnapshotting:transferTo:` |
| task | `Task execute:`, `execute:snapshotting:`, `execute:transferTo:`, `execute:snapshotting:transferTo:` |
| safe callable | `asSafeCallable`, `asSafeCallableSnapshotting:` |
| generator | `Generator on:`, `on:snapshotting:`, `on:snapshotting:capacity:` |
| primitive façade | `privateSpawnSnapshotting:transferTo:on:controlled:` |

M4 adds borrowing and allocating to `TaskScope >> fork:` and to the parallel collection
operations (`parallelCollect:`, `parallelDo:`, `parallelCollectTransfer:`, the reductions). The
corpus already has the value that makes the selectors unnecessary: `CapturePlan` (fields
`snapshotting`, `borrowing`, `allocating`), which `childCreate` resolves (ADR-011 D.1). Only the
façades do not use it. ADR-012 removes most snapshot clauses; what remains — invocation-private
cells, borrows, leases — is exactly the authority-bearing part, which should stand out at the
call site rather than be spread over keyword parts.

## Decision

### 1. One optional keyword per operation: `under:`

Every operation that crosses a boundary has a plain form and exactly one plan-bearing form whose
last keyword is `under:`:

| Operation | Plain | With a plan |
|---|---|---|
| future | `aBlock future` | `aBlock futureUnder: aPlan` |
| future with a transfer result | `aBlock futureTransferTo: aReceiver` | `aBlock futureTransferTo: aReceiver under: aPlan` |
| task | `Task execute: aBlock` | `Task execute: aBlock under: aPlan` |
| task with a transfer result | `Task execute: aBlock transferTo: aReceiver` | `Task execute: aBlock transferTo: aReceiver under: aPlan` |
| safe callable | `aBlock asSafeCallable` | `aBlock asSafeCallableUnder: aPlan` |
| generator | `Generator on: aBlock` | `Generator on: aBlock under: aPlan` |
| structured fork (M4) | `scope fork: aBlock` | `scope fork: aBlock under: aPlan` |
| parallel collection operations (M4) | `items parallelCollect: aBlock`, `parallelDo:`, `parallelCollectTransfer:`, reductions | the same selectors with `under: aPlan` |

The transfer receiver stays part of the operation, not of the plan: it changes what the
operation answers (§8.11.3: transfer-result creation answers the designated receiver), as
`parallelCollectTransfer:` is a distinct operation in M4. The plan describes what enters the
child and under which authority; the operation describes what it answers.

Parameters that are neither plan nor result contract do not multiply with `under:`: a
generator's queue capacity is set by `Generator >> capacity:` before the first pull (the producer
is spawned lazily), and scheduling placement (pool, priority) stays outside the plan.

### 2. The plan value

`CapturePlan` (the spec's term, §6.8.6; it covers the combined interface of §4.21.11) stays a
`ValueObject` with three Array fields, empty when a facet is absent:

- `snapshotting` — names of mutable cells (`| var x |`, ADR-012) whose current contents become
  invocation-private bindings at boundary setup (§6.8.5 snapshot policy, §6.9.4). Live-shared
  cells (§6.8.5) are not supported in M2 and are rejected before acceptance, as §6.8.5 allows;
  shared storage is the shared-cell protocol.
- `borrowing` — `BorrowRequest`s (M4): `BorrowRequest exclusive: aFootprint` (§4.21.11) and its
  read-only counterpart, plus borrowed-binding entries for cells (§6.8.5), as M4's record names
  them.
- `allocating` — `AllocationRequest`s (M4): `AllocationRequest into: aRegion named: #growth`
  (§4.21.2) with the redelegation-depth limit and any supported resource limit (§4.22). The field
  was "a lease or nil"; it becomes an Array, and the resolver treats an empty Array like `nil`.

Construction and composition:

- Elements answer one-element plans through `asCapturePlan`: `CapturePlan`, `BorrowRequest`,
  `AllocationRequest`, and an Array of Symbols, which is the snapshot shorthand
  (`[ ... ] futureUnder: #(counter)`). A literal Symbol array keeps ADR-004's compile-time
  resolution against the capture manifest.
- `,` composes: `aPlanOrElement , anotherPlanOrElement` answers a new plan with the snapshot
  names merged (duplicates are the compatible repeated policy of §6.8.6) and the requests
  concatenated. Binary messages bind tighter than keywords, so a composed plan needs no outer
  parentheses as the argument of `under:`.
- `CapturePlan build: [ :plan | plan snapshot: #counter; exclusive: aFootprint; readOnly: rates;
  allocate: #growth into: aRegion ]` is the cascade form: the block's argument is a
  `CapturePlanBuilder`, process-owned and used only inside the block, and `build:` answers the
  frozen value. Both forms answer equal values.
- A plan is printable (`printOn:` lists its elements), so diagnostics can show the plan a child
  was accepted under (§31).

The §4.21.11 example becomes (with ADR-012, `borrowedNode` is an immutable binding, so its
snapshot clause disappears):

```smalltalk
TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            (authority allocationNamed: #growth) allocateDuring: [ borrowedNode child: Node new ] ]
        under: (BorrowRequest exclusive: childSlotFootprint)
            , (AllocationRequest into: ownerRegion named: #growth).
    scope join ]
```

### 3. Semantics that the value must not change

- **Inert data.** Creating, composing or holding a plan reads no protected contents, grants no
  borrow, transfers nothing, creates no child and makes no closure shareable (§6.8.6, §4.21.2).
  Authority is checked at acceptance against the process applying the plan; a plan that reaches
  another process authorizes nothing there.
- **Validated whole, before any effect.** At boundary setup and before acceptance: snapshot names
  resolve to exactly one binding of the manifest (unknown and ambiguous names rejected,
  ADR-011 D.1), conflicting policies for one cell are rejected (§6.8.6), and in M4 the borrow and
  allocation requests are validated together with the child (§4.21.3: overlapping footprints,
  exclusive against read-only, duplicate allocation names, destination eligibility). A rejection
  leaves no handle, no reservation and no grant.
- **Reservation from the plan.** The plan's requests determine the ledger reservation of the
  compound acceptance (`ledger.reserve`, §27.6.2–27.6.3): validate, reserve, accept, settle, one
  step each.
- **Which operations take which elements.** Snapshot entries are accepted by every operation.
  Borrow and allocation requests are accepted only by structured operations (forks, parallel
  collection operations): independent futures, tasks and generators cannot borrow (§6.8,
  "a planned future `join` does not authorize borrowing") or receive leases (§4.21.2), and a safe
  callable is not a structured child (§6.9); each rejects such a plan with `InvalidCapture`
  before acceptance.
- **Shareability follows the elements.** A plan holding only Symbols is deeply shareable and can
  be a class-side constant or live in shared storage; a plan holding footprints or regions holds
  identity references and cannot cross a boundary (§7.2), so it is used by its creator.
- **No ambient plans.** An operation never reads a plan from its scope, its process or a dynamic
  binding; a `TaskScope` holds no current plan. Authority belongs to one acceptance (§4.11.3,
  §4.21.3), and an exclusive borrow can go to one child at a time, so a stateful configurator
  would make the second fork fail far from the configuration or silently change meaning. Reuse
  comes from a named plan value (`| plan := ... |`, ADR-012) or a constant.

### 4. Standard Smalltalk first and the specification's selectors

The plan is pure library: ordinary classes, unary, binary and keyword messages, no syntax (D6).
The specification's illustrative selectors are satisfied by equivalence (§4.21.11 "equivalent
to"); the kernel defines only the `under:` forms. The combinatorial forms
(`futureSnapshotting:`, `fork:snapshotting:borrowing:allocating:`,
`parallelCollect:snapshotting:borrowing:allocating:`, …) are recorded as compatibility row 31:
the parcel may define them as aliases that build the plan and forward.

## Consequences

- One selector pair per operation instead of one per facet combination; M4 adds plan elements,
  not selectors.
- Snapshot names written inside `CapturePlan snapshotting:` or `build:` are resolved at boundary
  setup instead of compile time; the literal-array shorthand keeps compile-time resolution, and
  the ADR-012 lint is extended to report unknown or redundant names in literal plan expressions.
- The M2 façades are renamed and their call sites migrated (`futureSnapshotting: names` →
  `futureUnder: names`, `futureSnapshotting: names transferTo: r` → `futureTransferTo: r under:
  names`, `asSafeCallableSnapshotting:` → `asSafeCallableUnder:`, `Task execute:snapshotting:` →
  `execute:under:`, `execute:snapshotting:transferTo:` → `execute:transferTo:under:`,
  `Generator on:snapshotting:` → `on:under:`, `on:snapshotting:capacity:` → `on:under:` plus
  `capacity:`); `childCreate` already resolves a `CapturePlan` and is unchanged; its façade
  becomes `privateSpawnUnder:transferTo:on:controlled:`. No layout or bytecode change.
- Spec examples quoted in comments and narratives keep the specification's wording and show the
  corpus form beside it.

## Implementation sequence

1. **After the ADR-012 corpus migration merges** (both touch the same call sites): one corpus and
   tooling stream — `CapturePlan` (`,`, `asCapturePlan`, `build:`, `CapturePlanBuilder`,
   `printOn:`), `Array >> asCapturePlan`, the renamed façades and `Generator >> capacity:`, the
   call-site migration, the lint extension, class comments, `docs/getting-started.md`,
   `docs/programming-model/` narratives, `corpus/PRIMITIVES.md` (façade name). Before M3.
2. **M4**: `BorrowRequest` and `AllocationRequest` as plan elements, `fork:under:` and the parallel
   collection operations with `under:`, compound acceptance and reservation from the plan.

## Open questions

- The read-only borrow constructor's name and the allocation limits' names (M4's record).
- Whether diagnostics show the accepted plan per task in the processes tool (§31; WS-E).
