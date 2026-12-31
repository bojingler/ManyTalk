# ADR-013: One capture-and-authority plan per operation, passed with `under:`

Status: Accepted (the administrator's approval 2026-10-17: the keyword `under:` confirmed, "please
record ADR-013 accordingly"; the two remaining choices — the combined value keeps the spec name
`CapturePlan`, and the specification's illustrative combinatorial selectors survive only as
aliases in the compatibility parcel — were recorded as recommended and stay overturnable until
the implementing stream lands); implemented for M2 on 2026-10-17 by the corpus and tooling stream
WS-C4 (see "Implementation notes (WS-C4)": a fourth, derived field carries the plan's equality
key, `Object >> asCapturePlan` signals `InvalidArgument`, and a composed plan is not deeply
shareable in M2)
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
   call-site migration, the lint extension, class comments, `docs/learn/getting-started.md`,
   `docs/understand/programming-model/` narratives, `corpus/PRIMITIVES.md` (façade name). Before M3.
2. **M4**: `BorrowRequest` and `AllocationRequest` as plan elements, `fork:under:` and the parallel
   collection operations with `under:`, compound acceptance and reservation from the plan.

## Implementation notes (WS-C4, 2026-10-17)

Step 1 of the sequence, for M2. Everything the record left open, and what the implementation found.

- **The plan value** (`corpus/Kernel-Closures/CapturePlan.class.st`). The name and the three Array
  fields `snapshotting`, `borrowing`, `allocating` stay; `allocating` is an Array like the others,
  and every empty facet holds one shared empty literal Array (`CapturePlan class >> noEntries`).
  *Since ADR-042* `snapshotting` is a `LiteralArray` however the plan was made, so two plans of the
  same names and no request are `=` and `==`.
  **Deviation: a fourth field, `snapshotKey`.** A value's equality is the runtime's (§1.7.3–1.7.4:
  `=` and `hash` cannot be overridden), and an Array is an identity object, which contributes its
  identity to a value's key (§1.4), so two plans over equal but distinct name Arrays would be
  unequal and "both forms answer equal values" (§2) would not hold. `snapshotKey` — the distinct
  names in ascending order, separated by spaces, a `String` value — is the equality key together
  with the two request Arrays (`#equalityKey : [ #snapshotKey, #borrowing, #allocating ]`); the
  resolver reads fields 0–2 only and accepts the longer object. Consequences: plans naming the same
  cells are equal whatever the order or repetition of the names (a set, as §6.8.6's compatible
  repeated policy says; the stored Array keeps the first occurrence, so equal plans may print their
  names in different orders), and plans holding requests are equal only when they share the request
  Arrays — M4 gives the requests a value key when `BorrowRequest` and `AllocationRequest` exist.
- **Construction.** `CapturePlan snapshotting: names` and `snapshotting:borrowing:allocating:` (each
  facet `nil`, an Array or any collection) validate the names (Symbols only, `InvalidArgument`
  otherwise, with a hint for a bare Symbol), merge repeated names at construction, and copy any
  facet that is not a read-only Array, so a literal stays a shareable constant and no caller can
  change a plan after the fact; the accessors hand out copies of a plan's own (owned) Arrays for the
  same reason. `isEmpty`, `hasRequests` and `asIndependentPlan` are the testing protocol the façades
  use.
- **`asCapturePlan`**: `CapturePlan` answers itself, `Array` the snapshot shorthand
  (`InvalidArgument` for an element that is not a Symbol), and — **left open by the record** — every
  other object signals `InvalidArgument` (`Object >> asCapturePlan`, Kernel-Closures), so a non-plan
  `under:` argument (`3`, `nil`, an `OrderedCollection` of Symbols) is a typed failure before any
  effect. Consequence: `asSafeCallableUnder: 3` is `InvalidArgument` where
  `asSafeCallableSnapshotting: 3` was `InvalidCapture` (the resolver's `NotAPlan`), and an Array
  with a non-Symbol element fails in the conversion with `InvalidArgument` instead of the resolver's
  `UnknownName`; `ConformanceClosuresTest >> testMutableCellNeedsASnapshotPolicy` asserts the new
  class. Nothing else changed behaviour.
- **`,`** answers a new plan (names merged, first occurrence kept; request facets concatenated) and
  takes anything that answers `asCapturePlan`. **Clarification:** `Array >> ,` stays the collection
  concatenation, so §2's "`aPlanOrElement , anotherPlanOrElement`" holds for a plan (and from M4 a
  request) on the left: `#(a) , #(b)` is the shorthand `#(a b)`, and a composition that starts with
  the shorthand writes `#(a) asCapturePlan , other`. Binary messages bind tighter than keywords, so
  `futureUnder: #(a) asCapturePlan , other` needs no parentheses.
- **`build:` and `CapturePlanBuilder`**: an `IdentityObject` owned by the building process with
  `snapshot: aSymbol` and `snapshotAll: anArray` (repeated names not added again, a non-Symbol
  `InvalidArgument` at once) and `isClosed`; `build:` evaluates the block with a fresh builder and
  answers `builder plan`, which closes it — a builder kept beyond the block signals `Error` ("used
  only inside the block"). The borrow and allocation messages are M4's (open question 1). Names
  given here are resolved at boundary setup, as the Consequences say.
- **`printOn:`**: `CapturePlan(#counter #total)`; a non-empty request facet follows after its
  keyword, `CapturePlan(#a borrowing: #(#x) allocating: #(#z))`; the empty plan prints
  `CapturePlan()`.
- **Shareability (deviation from §3, "a plan holding only Symbols is deeply shareable").** True for
  a plan over a literal Array: every reference it holds is read-only (`literal
  boundaryAssessmentFor: #child mode: #repeatedSharing` answers `#admissible`, and the plan crosses
  into a future and back). A composed or built plan holds an Array its creating process allocated,
  and M2 has no primitive that makes a fresh Array read-only, so such a plan is process-owned data
  at a boundary (`#inadmissible`, `BoundaryViolation` when captured into a child or stored in shared
  storage): it is used by its creator, like a plan holding footprints. A freeze primitive or a value
  sequence class would close this; the constant form is the literal shorthand.
- **The façades** (`BlockClosure` in Kernel-Closures and Kernel-Concurrency, `Task`, `Generator`):
  exactly the table of §1; the keyword-per-facet selectors are deleted. The plain forms pass the
  empty Array straight to the primitive, as before (no plan is allocated); every `under:` form
  converts its argument with `asCapturePlan` and then `asIndependentPlan`, which signals
  `InvalidCapture` for a plan with requests before acceptance with a message that names the
  structured operations (§4.21.2–4.21.3), and passes the `CapturePlan` itself to the primitive.
  `#childAccepted` is still reached by each public façade after the primitive. The primitive of
  `asSafeCallableUnder:` moved to the private `privateSafeCallableUnder:` (the conversion has to run
  first); `safeCallableCreate` and `childCreate` are unchanged, the latter behind
  `privateSpawnUnder:transferTo:on:controlled:`.
- **`capture::resolve_plan`** (the one `mt-interp` change): a request facet that is `nil` or an
  empty Array requests nothing; any other value is `Borrowing` / `Allocating` (a non-Array
  `borrowing` used to be ignored; no corpus code built one). The primitive's own message for those
  (`concurrency.rs`, "borrowing and allocating capture plans arrive with structured execution") is
  unchanged; the façades' message comes first.
- **`Generator >> capacity:`** answers the receiver, so `(Generator on: b under: n) capacity: c` is
  the generator; a derived generator (`collect:`, `select:`) shares the producer and its capacity.
  It is valid until the first pull — the first `atEnd`, `next`, `peek` or `do:` spawns the producer
  and creates its queue. **Afterwards it signals `Error`** ("a generator's capacity is set before
  the first pull: its producer has started") and changes nothing: the mistake is one of protocol
  order, local to the creating process (a generator never crosses a boundary), neither an argument
  outside a vocabulary (`InvalidArgument` stays the error for a capacity that is not a positive
  Integer, checked first) nor a barrier-rejected write (`ImmutableError`), and the kernel has no
  generic state-error category. A generator closed before its first pull never starts and accepts
  `capacity:` without using it.
- **The rewrite tool** is `manytalk lint --fix`, check **`plan-selector`** (no new command:
  `crates/manytalk/src/lint.rs` and `mt_compiler::plans`). It recognises a `snapshotting:` keyword
  after an operation keyword — the `borrowing:` and `allocating:` parts of such a selector are
  facets too — and the merged first keywords `futureSnapshotting:`, `asSafeCallableSnapshotting:`
  and `privateSpawnSnapshotting:`; a selector that starts with a facet keyword builds a plan, and
  `borrowing:` or `allocating:` without a snapshot facet stay ordinary keywords (`TreeBuilder build:
  plan allocating: growth`, §4.22). It rewrites from the span-carrying AST: the operation's own
  keyword parts keep their order, the plan becomes the last argument (`under:`), a merged first
  keyword becomes `<operation>Under:` or merges with the next operation keyword
  (`futureSnapshotting: n transferTo: r` → `futureTransferTo: r under: n`), several facets become
  `(CapturePlan snapshotting: n borrowing: q allocating: a)` (the alias definition of compatibility
  row 31), `capacity:` leaves the plan form (`(Generator on: b under: n) capacity: c`), the private
  façade is renamed in place, a `nil` or literal-empty facet counts as absent, and an empty plan
  becomes the plain message. Moved keyword parts take the line break and indentation of the position
  they move to; comments travel with their part. It offers no fix — only the report — when two
  arguments with possible effects would change their evaluation order, when `capacity:` sits in a
  cascade or follows an argument with possible effects, or for a facet M4 has still to define
  (`borrowingDisjoint:`, `allocatingFrom:`, §11); M4's forms without a snapshot facet
  (`fork:borrowing:`, §4.15.3) are left to M4's record. Fixes that nest are applied over further
  passes on the re-planned corpus.
- **The lint** (ADR-012's amendment): `redundant-snapshot` covers the `under:` forms — a literal
  Symbol array, or `CapturePlan snapshotting:` with one, as the `under:` argument, decided by the
  manifest of the literal block the plan applies to (the receiver, else the first block argument); a
  literal plan that is empty is redundant as a whole. The new **`unknown-snapshot`** reports names
  the manifest does not have (`self`, a cell the block does not use, a typo: `InvalidCapture` at run
  time) and is never fixed. `--fix` removes redundant names, turns an empty plan into the plain
  message (`futureUnder: #()` → `future`, `execute: b under: #()` → `execute: b`, `(Generator on: b
  under: #()) capacity: c` → `(Generator on: b) capacity: c`) and applies the selector rewrite, one
  combined edit per message; it exits 1 when findings remain. Plans on blocks held in variables and
  non-literal plans are not checked; private selectors are not operations.
- **Migration**: `manytalk lint corpus --fix` rewrote **39** call sites in 9 files —
  `asSafeCallableSnapshotting:` 21, `futureSnapshotting:` 11, `execute:snapshotting:` 4,
  `on:snapshotting:capacity:` 3 — of which 7 empty plans became plain messages (`future` once,
  `asSafeCallable` 4 times, `(Generator on: b) capacity: c` twice); the façades and their internal
  sends were rewritten by hand. The one test whose subject is an unknown plan name now holds that
  plan in a binding, which the lint does not check. Afterwards the lint is clean and `manytalk
  convert` changes nothing.
- **Not renamed**: the hand-built kernels of `crates/mt-interp/tests` (`common/kernel.rs`,
  `slice2.rs`) define their own method `asSafeCallableSnapshotting:` over `safeCallableCreate` and
  keep it; the boundary engine's message for an ordinary closure (`mt_authority::boundary`, "convert
  it with asSafeCallableSnapshotting:", asserted in its unit test) and the rustdoc of
  `mt_interp::primitives::{blocks, concurrency}` still name the old selectors — owned by the
  executor stream, left for the integrator.
- **Tests**: `Kernel-Tests/CapturePlanTest` (shorthand, `InvalidArgument` for what is not a plan,
  equality over the set of names, composition, builder, `printOn:`, inert values and shareability,
  and `InvalidCapture` for a borrowing and an allocating plan on `futureUnder:`,
  `futureTransferTo:under:`, `Task execute:under:`, `execute:transferTo:under:`,
  `asSafeCallableUnder:` and `Generator on:under:` with no child, no ledger record and the receiver
  still unbound), `GeneratorTest >> testCapacityIsSetBeforeTheFirstPull`, an allocating leg in
  `ConformanceClosuresTest >> testMutableCellNeedsASnapshotPolicy`, the unit tests of
  `mt_compiler::plans` and `lint_rewrites_plan_selectors_and_reports_unknown_names` in
  `crates/manytalk/tests/convert.rs`. The suite has 516 tests: 509 pass and the 7 exhaustion tests
  skip without `--features fault-injection` (7 of 7 pass with it).

## Amendment (ADR-018 B.1, B.7, F.7, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) fixes the request values this record left to M4:
`BorrowRequest exclusive:`, `readOnly:`, `exclusive:delegation:`, `readOnly:delegation:`,
`exclusiveEach:` (a disjoint plan) and `sequential:` (sequential lending), and `AllocationRequest
into:named:`, `into:named:redelegationDepth:`, `fromLease:named:`,
`fromLease:named:redelegationDepth:` and `withQuota:`; their fields are their equality keys, and a
`CapturePlan`'s key holds its requests in plan order (`requestKey`), which answers open question 3;
`CapturePlanBuilder` gains the request messages; the structured façades validate a plan for their
operation (`asStructuredPlanFor:`, B.7) while `asIndependentPlan` is unchanged; open question 1 is
answered by B.1, and question 4 by `Array >> asReadOnlyCopy` (F.7). *Slice M4.0* added the two
request classes to `Kernel-Ownership` with every constructor above (values read by position,
`mt_core::layout::borrow_request` and `allocation_request`) and registered `asReadOnlyCopy`
failing into its body; `requestKey`, the builder messages and the façades' validation are
WS-A6's and WS-F3's.

*WS-C5 (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-C5)").* **Open question 4 is
answered:** a plan's facets are read-only Arrays — a literal kept, any other collection copied
with `Array >> asReadOnlyCopy` — so `#(a) asCapturePlan , #(b)` and a built plan of names are
shareable constants like the literal shorthand, and the accessors hand the facets out as they
are. `BorrowRequest >> ,` and `AllocationRequest >> ,` compose from a request, so §2's
`(BorrowRequest exclusive: childSlotFootprint) , (AllocationRequest into: ownerRegion named:
#growth)` holds as written. Every plan is made in the creating process's own region whatever
allocation domain is selected — the constructors, `,`, `build:` with its builder, a request's
`asCapturePlan` — because a plan is the runtime's input to its operation, never data of a lease's
destination; a container the program itself allocates under a lease (a brace Array of requests)
stays fresh storage, whose store of a request from a lease is refused with a `BoundaryViolation`
saying to assemble the plan outside the lease selection. `manytalk lint`'s `plan-selector` covers
the specification's M4 forms (`fork:borrowing:`, `fork:snapshotting:borrowing:allocating:`,
`parallelCollect:allocatingFrom:named:`, `parallelDo:snapshotting:borrowingDisjoint:` and their
kin) and rewrites them into one `under:` plan, as compatibility row 31 records.

## Amendment (ADR-018 A9: private allocation and nondelegable leases, 2026-10-19)

ADR-018's amendment A9 (the Foundation revision of 2026-10-19) changes the allocation requests of
the amendment above. **A structured child allocates under its default allocation lease without a
plan element** (§4.3): fresh storage of the allocation domain its invoker had selected at the
acceptance. Two plan elements change that:

- **`AllocationRequest private`** gives every child of the operation private allocation — its own
  process-owned region, as before the revision (§4.21.2). A plan names it at most once
  (`InvalidArgument`, `CapturePlan >> asStructuredPlanFor:`); it may stand beside explicit
  requests, and a request's `,` composes with it as with any request.
- **`(AllocationRequest into: region named: #growth) nondelegable`** (and the same of a
  `fromLease:` request) makes the lease nondelegable (§4.22.2): a descendant request through it
  is `OwnershipError` before acceptance, and children forked while it is selected receive private
  allocation.

`into:named:redelegationDepth:` and `fromLease:named:redelegationDepth:` are removed with the
depth; the request's fields are `destination`, `name`, `mode`, `quota` and `source`, its equality
key unchanged in kind.

## Amendment: boundary-capture warnings (slice A13, 2026-10-19) — Accepted

Status: Accepted as built (the administrator's approval 2026-10-20: "ADR-013-A13 and ADR-017-A14 approved"), its implementation notes part of
the record. Built as the integrator's slice A13 after the administrator's review of lexical `self`
and futures (§6.8.4) on 2026-10-19 ("I follow your recommendations and leave transfer for later":
warnings rather than errors, slice A13 before M5's design round, input transfer deferred; roadmap
D27). No specification change: the Foundation decides admissibility at boundary setup and says
nothing about compile-time diagnostics.

**Context.** `[ self compute ] future` is the first thing a Smalltalk programmer types, and it fails
for nearly every receiver: `self` is an immutable binding with no boundary exemption (§6.8.4), and
an identity object is process- or actor-owned (§6.8.7). The runtime refused it correctly but said
only "a process-owned object cannot cross the boundary", and a `var` cell only "every mutable
capture needs a snapshot". The compiler holds the capture manifest the runtime will resolve, and
the corpus had no example of the intended forms.

**Decision.**

1. *Boundary operations are declared in the corpus*, standard Smalltalk (D6):
   `<boundaryBlock: position kind: #independent>` or `#structured` on the method, position 0 for
   the receiver and *n* for the *n*-th argument (a brace array of blocks, `forkAll:`, has each
   literal block checked). The corpus declares `future`, `futureUnder:`, `futureTransferTo:[under:]`,
   `asSafeCallable[Under:]`, `Generator on:[under:]`, `Task execute:[on:][transferTo:][under:]` and
   `parallelSort:` independent, `fork:[under:]`, `forkAll:[under:]` and the parallel collection
   and reduction operations of `Collection` and `ValueSequence` structured — 39 methods.
2. *The compiler warns and never rejects* (`mt_compiler::boundaries`): for a block literal sent to
   a declared selector, from its compiled manifest (nested blocks included, §6.8.3), a `var` cell
   no literal `under:` plan names (a non-literal plan is not judged), and `self` — written or
   through an instance variable or `super` — when the method's class is below `IdentityObject`
   but not below `Behavior` and the method is instance-side: always for independent operations
   (snapshotting `self` does not help, §6.8.5), for structured ones only without an `under:` plan
   (a borrow may lend it, §6.8.7). Whether `self` crosses depends on the receiver — a value, a class,
   an object of a shared region — so a rejection would refuse programs the specification accepts.
   Each warning names the capture, the run-time failure and the forms to write instead. A method
   declaring `<expectsBoundaryRejection>` (a test of the rejection) is not checked.
3. *Where the warnings appear.* `manytalk build` prints them (`BootPlan::warnings`, kind
   `BoundaryCapture`; never fatal); `manytalk lint` reports them as the check `boundary-capture`,
   and `scripts/check.sh` runs the lint over the corpus, which therefore stays free of them;
   `manytalk run --eval` prints a doit's before it runs; `Compiler warningsFor:` and
   `warningsFor:for:` (primitive `compilerWarnings`, effect diagnostics) answer them as Strings,
   computed against the image's own method pragmas (`mt_boot::boundary_table`), and the web
   workspace lists them (ADR-008 note).
4. *Run-time messages name the capture.* The capture engine's refusal carries the refused capture
   (`capture::TemplateError::Boundary(violation, Captured::Receiver | Binding)`); `BoundaryViolation`
   and `InvalidCapture` texts of `childCreate`, forks, collection callbacks and `safeCallableCreate`
   name the binding or `self`, its class and the fix (`capture::boundary_failure_text`,
   `plan_failure_text`). `safeCallableCreate` signals `InvalidCapture` itself instead of failing
   into the body's generic text.
5. *The corpus shows the idioms* (`ExampleWorkOverAReceiver`, fixture `ExampleSavings`,
   `docs/understand/programming-model/work-over-a-receiver.md`, getting-started): bind the values first; make
   the receiver an actor and ask it — inside a turn, capture `Actor current`, never `self`; lend it to
   structured work under a plan borrowing its explicit region.
6. *Deferred:* an input-transfer facility for independent futures and tasks (§6.8.7 permits one;
   all-or-none with the invocation's acceptance), after M5 or when a program needs it.

**Consequences.** The rejection is visible where the code is written, and every failure says what
to do. Matching is by selector, as the receiver's class is unknown statically: a program's own
selector that happens to equal a declared one is checked too (a warning, never a failure). A
block held in a variable, a non-literal plan and an immutable binding to owned storage are left to
the run-time message. A class whose instances are protocol objects (an `ActorReference`, say)
would be warned about if a method of it captured `self` in a future; no such method exists.

### Implementation notes (slice A13, integrator, 2026-10-19)

- **`mt-compiler`.** `boundaries` (the table, `ReceiverKind::of_chain`, `method_warnings`,
  `doit_warnings`, nine unit tests); `plans::literal_names` and `under_index` shared.
- **`mt-boot`.** The planner collects the table from every method's pragmas before compiling and
  records the warnings; `BootSummary` counts them; `ImageView::methods`, `boundary_table`,
  `doit_warnings_in_image`, `LiveWarning`.
- **`mt-interp`.** `Host::compile_warnings` (default none), the primitive `compilerWarnings`,
  `capture::{Captured, CaptureSite, boundary_failure_text, plan_failure_text}` at the five refusal
  sites.
- **`manytalk`.** `build` prints the warnings, `run --eval` a doit's, `lint` the
  `boundary-capture` check with `file:line:column`; the host implements `compile_warnings`.
- **Corpus.** The 39 pragmas; `<expectsBoundaryRejection>` on the 14 methods that test a rejection
  (`ConformanceClosuresTest`, `SafeCallableTest`, `ConformanceActorProbe`, `ActorTestRecorder`,
  `GeneratorTest`, `ParallelSortTest`, `StructuredPlanTest`, examples 10 and 11);
  `Compiler class >> warningsFor:[for:]`; `ToolSession` replies with `warnings` and reports a
  failed evaluation by class name and message text (`failureText:`), so the workspace shows the
  new run-time messages;
  `ExampleWorkOverAReceiver` and `ExampleSavings`. The web workspace lists the warnings
  (`web/mt-workspace.js`, `app.js`, `style.css`, re-embedded).
- **Tests.** The compiler's unit tests; `manytalk`'s `build_warns_and_lint_reports_boundary_captures`;
  `ToolSessionTest >> testReportsBoundaryCaptureWarnings`; the example's four tests.

## Amendment (ADR-020 H.2: plans inside attempts, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record: a plan admitted inside an attempt grants transaction-locally (ADR-020
H.2); one `under:` per operation is unchanged.

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* `validate_grants` answers its verdict with its decider (`Decided`; `Own` for an admission
or the issuer's `OwnershipError`, `External` for a refusal by another grant, a registration's
validity or a region's state), which `install_grants` and the interpreter's `validate_borrows` pass
on unread. Every structured operation still refuses inside an attempt, so no plan is admitted there
before WS-F4.1 and WS-A10.2.

## Amendment (ADR-021: `Recompiler`'s plain `parallelCollect:`, the warning over the re-parented classes, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: `Recompiler` compiles the methods of a package as the
callbacks of one **plain** `parallelCollect:` (ADR-021 B.5, the row ADR-018 F.7 moved to M7) — each
callback reads values (the source String, the policy Symbol) and the class object (shared,
immutable reads) and answers a `MethodModel` value, captures nothing owned, lends nothing and
allocates under its default allocation lease, so the operation takes no plan: one `under:` plan is
the rule for anything beyond the immutable bindings, and here there is nothing beyond them;
assembly and installation stay serial with the one writer. The boundary-capture warning of slice
A13 reaches the classes F.7 re-parents under `IdentityObject` (WS-C8.0), whose receiver kind
`ReceiverKind::of_chain` answered `Unknown` while their chain never met `IdentityObject`; the slice
reviews each finding (a latent defect fixed with `ExampleWorkOverAReceiver`'s idioms, or a
conservative report recorded).

*Declared in slice M7.0 (2026-10-23):* nothing changed here.

## Amendment (ADR-022: a literal `under:` plan built once, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: a literal `under:` argument compiles to a
`CapturePlan` literal built once (J row 3, slice B8.1): the standard form `under: (CapturePlan
names: #(…))` unchanged in meaning, the literal array its shortcut (D6); `asCapturePlan` on a
`CapturePlan` answers itself.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* nothing changed here;
slice B8.1 builds it in both compilers.

*As built by slice WS-B8.1 (2026-10-29; ADR-022 "Implementation notes of slice B8.1"):* the
standard form is `[ … ] futureUnder: (CapturePlan snapshotting: #(total))` — this record's
constructor, which the amendment's `names:` means; no `names:` was added — and its shortcut `[ … ]
futureUnder: #(total)`. The plan argument of an `under:` form — the last keyword `under:` after
another, or the one keyword `<operation>Under:`, the selector shape `manytalk lint` reads
(`mt_compiler::plans`), a private selector no operation — written as a literal array of Symbols
compiles, in `mt-compiler` and `Kernel-Compiler`'s `CodeGenerator` alike, to a capture-plan literal:
the completed `CapturePlan` value the standard form answers, its names merged in first-occurrence
order, its request facets empty, built once when the method is lowered and pushed by `pushLiteral`
(`mt_bytecode::Literal::CapturePlan`; no opcode, verifier, image-format or layout change). A
literal array anywhere else, one with an element that is not a Symbol, an Array held in a variable
and the standard form itself are unchanged: they are evaluated when they run, since folding the
send would hide a later code modification of `CapturePlan` (§28.3). `asCapturePlan` on a plan
already answered itself; the façades now pay one send for it and one field read for
`asIndependentPlan` (`requestKey` is `nil` exactly when a plan has no request, so `hasRequests`
reads that field), and `asStructuredPlanFor:` answers a plan of snapshot names after the operation's
check, so a literal plan reaches the primitive without any construction. The plan is the same
value as before — equal to the standard form's, hashing and printing alike, a constant —, so the
façades' behaviour is unchanged; a method of the program's own that takes an `under:` argument
receives the plan, not the Array, for a literal there (ADR-013 §1: `under:` is the plan's keyword).
The bootstrap fixpoint compares the two compilers' plans field by field (`Recompiler`).

*Restart offers (ADR-041 G, 2026-12-24).* The plan stays the one argument of an operation: it has two
more facets, `answering`, an `AnswerPlan` or `nil`, and `supervised`, a Boolean. They compose with `,`
as the others do and count for equality, through the chain in `requestKey`; `hasRequests` asks for
borrow and allocation requests alone. Futures, tasks, forks, parallel collections and reductions take
`answering`, whose arguments the boundary setup judges with the captures. A safe callable refuses it,
and with it a generator: `InvalidCapture` (`CapturePlan >> asCallablePlan`, and `PlanError::Answering` in
the runtime). `supervised` is refused so by every operation until its stage is built
(`withoutSupervision`, `PlanError::Supervised`).

## Open questions

- The read-only borrow constructor's name and the allocation limits' names (M4's record).
- Whether diagnostics show the accepted plan per task in the processes tool (§31; WS-E).
- Value equality of the request facets (M4): a value key for `BorrowRequest`s and
  `AllocationRequest`s, as `snapshotKey` is for the names (WS-C4's notes).
- ~~Deeply shareable composed plans: a primitive that freezes a fresh Array, or a value sequence
  class, would let `#(a) asCapturePlan , #(b)` be a constant like the literal shorthand.~~
  Answered by `Array >> asReadOnlyCopy` (ADR-018 F.7; WS-C5, amendment above).
