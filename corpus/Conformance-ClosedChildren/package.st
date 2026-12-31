"Conformance tests of closed child transactions (spec §20, §16.3–16.7, §17, §18.3, §19.9,
Companion §2.3–2.6; ADR-020 B–G, R.1; docs/maintain/conformance.md 'Stage 6 plan'): the 24 stage-6 rows
of nested transactions, closed children and their witnesses, ordered establishment, recovery,
derived cancellation, structured outcomes and callback identity.

- ConformanceNestedTransactionTest: Transaction atomicNested: — an escaping exception discarding
  the layer's writes, execution-state changes and allocations while the enclosing attempt
  recovers and commits (F-34.3-219), the flattened atomic: in its place keeping them (F-34.3-220),
  a merged layer unpublished until the outer commit and discarded by its abort (F-34.3-221, two
  scripted orders), the layer's reconstruction refusing resume: and belonging to the enclosing
  attempt (F-34.3-222, two legs), atomicNested: outside a transaction behaving as atomic:
  (F-34.3-223).
- ConformanceChildOutcomeTest: parent recovery after mixed child outcomes (F-34.3-004).
- ConformanceNestedChildrenTest: collections and layers inside a member (F-34.3-380 to F-34.3-386,
  F-34.3-388 and F-34.3-389; stage 1, of the
  Foundation's 0.10.0): the recursive construction, the family's logical order over two levels, a
  grandchild's failure handled by its member or escaping it, derived cancellation at depth,
  §16.7.16's example, and a nested failure whose supporting read is invalidated; seven scripted
  orders.
- ConformanceChildRecoveryTest: imported environments discarded by a retry and by a member's
  re-execution (F-34.3-043), recovery writes and later outcomes invalidated with the outcome they
  depend on (F-34.3-062, F-34.3-063), attempt-local derived cancellation removed by a retry while
  an external request persists (F-34.3-065), and a plan's entry applied in a child that ran on stale
  state (F-34.3-730); all scripted.
- ConformanceWitnessTest: the witness-model group — mixed versions rejected (F-34.3-059, beside
  its Rust companion mt-conformance::tx_rows::members_never_see_mixed_versions), reads a failed
  child's own writes explain (F-34.3-060), failure-payload dependencies retained (F-34.3-061),
  joint validation at the outer commit (F-34.3-066, three orders) and, in M6b, a summary
  contradicted by the actual predecessor (F-34.3-058).
- ConformanceOrderedEstablishmentTest: M6b's members run ahead — a stale candidate failure
  discarded and disappearing (F-34.3-003, F-34.3-064), a candidate cancellation determining
  nothing (F-34.3-078), no early sibling cancellation (F-34.3-138), stable aggregation order with
  varying membership (F-34.3-139, two orders) and §20.11's stale-failure example with its contrast
  (R-20.11-01, two orders).
- ConformanceCallbackIdentityTest: a callback's Process identity across a member's re-execution
  and a parent's retry (C-6-005, two orders) and its export across the child's and the parent's
  abort (C-6-006).

ConformanceClosedChildCase is the shared harness (ADR-020 R.5's patterns); the fixtures are
ConformanceLayerFailure, ConformanceChildFailure, ConformanceConditionFailure,
ConformanceZombieObserved and ConformanceMixedVersionProbe, the Smalltalk half of F-34.3-059's
Rust companion.

WS-D6 wrote every test in its round 1 (ADR-020 R, S) as the specification demands; each skips at
its start until the slices of ADR-020 S's slice table that it names have merged — WS-T3.1 for the
layers (WS-X2.1 too for the reconstruction's placement), WS-F4.1 for the families of M6a's serial
members (WS-T4.1 too for the witness rows of WS-T4, WS-X2.1 for the member's export), round 2's
WS-T4.2 and WS-F4.2 for M6b's members run ahead (WS-A10.2 too for F-34.3-078's grant) — and the
stream that merges the last of them removes the one line. WS-T3.1 removed the six lines naming it
alone, and WS-X2.1 those naming it last: ConformanceNestedTransactionTest runs, F-34.3-222's
placement leg included, and so does C-6-006. WS-F4.1 removed the lines of M6a's members and
WS-F4.2 the M6b rows' (ConformanceOrderedEstablishmentTest, F-34.3-058; F-34.3-078's waited for
WS-A10.2's grants too, merged before): every test runs, an M6b row's under a speculation window
wide enough for its order — the default,
16 — and skipping, naming the window it needs, under a smaller one (skipUnlessAhead:). WS-D6's
round 2 ran them all under both executors, under MANYTALK_GC_STRESS and over reference seeds
1..300, and the stage-6 gate (scripts/stage6-gate.sh) soaks them."
Package { #name : #'Conformance-ClosedChildren', #requires : [ #SUnit, #'Kernel-Transactions', #'Kernel-Structured', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Processes' ] }
