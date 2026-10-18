# Programming-model examples

Spec §33.6 requires the corpus to document 29 programming-model examples with executable code. Each
example is a class in `corpus/Examples-ProgrammingModel/`: a `TestCase` whose class comment is the
documentation and whose test method is the executable example, carrying the `<conforms: 'E-33.6-nn'>`
pragma of its matrix row. The narrative documents in this directory add the longer explanation.
`manytalk test --filter Example` runs the executable examples that exist. Stage 1 delivered
examples 7 and 10; the M2 corpus stream (ADR-011 H.9) adds 5, 9, 11, 21 and 22 — 9, 11 and 21
run on the slice-1 facilities, 5 and 22 on `awaitOutcome`, `Outcome` and the cancellation
capability of the second facilities round. M3's stage-3 conformance stream (WS-D3, ADR-017 L)
adds example 6 on the actor runtime of ADR-017.

The examples use the same capture, ownership, cancellation and reflection rules as application code.
The narratives show the corpus as it runs today. ADR-012 is applied: once-assigned temporaries
such as `bump`, `tally` and `reader` in example 11 need no plan, and invocation-private cells are
declared `| var total |`. ADR-013 is applied too: the plan that remains travels as the one
`under:` argument of the operation (`asSafeCallableUnder: #(total)` in example 10,
`futureUnder: #(block)` in example 9); where the specification writes `asSafeCallableSnapshotting:`
or `futureSnapshotting:`, the narratives say so and show the corpus form.
They arrive with the milestone that brings their facilities (see [../roadmap.md](../roadmap.md)).

| # | Example | Stage | Milestone | Status |
|---|---|---|---|---|
| 1 | Why storing a child-private allocation into a borrowed parent structure may fail | 4 | M4 | planned |
| 2 | How an explicit allocation lease permits ordinary graph growth | 4 | M4 | planned |
| 3 | Why ordinary child failure does not undo an inserted node | 4 | M4 | planned |
| 4 | How the corresponding transactional operation rolls back | 6 | M6 | planned |
| 5 | [How `awaitOutcome` handles producer cancellation as data while preserving observer cancellation](05-await-outcome.md) | 2 | M2 | executable (`Example05AwaitOutcome`) |
| 6 | [An actor wait cycle and at least one non-reentrant asynchronous composition avoiding it](06-actor-wait-cycle.md) | 3 | M3 | executable (`Example06ActorWaitCycle`) |
| 7 | [A value-version workflow that constructs replacements without changing existing values](07-value-versions.md) | 1 | M1 | executable (`Example07ValueVersions`) |
| 8 | Passing a safe callable as captured data to a parallel collection callback | 4 | M4 | planned |
| 9 | [Rejection of an ordinary captured block despite snapshot capture of its binding](09-captured-block-rejected.md) | 2 | M2 | executable (`Example09CapturedBlockRejected`) |
| 10 | [Independent invocation-private cells initialised from one safe-callable template](10-invocation-private-cells.md) | 1 | M1 | executable (`Example10InvocationPrivateCells`) |
| 11 | [Shared callable state expressed through an explicit shared capability](11-shared-callable-state.md) | 2 | M2 | executable (`Example11SharedCallableState`) |
| 12 | Recursive graph construction through bounded descendant allocation leases | 4 | M4 | planned |
| 13 | Depth exhaustion without partial child or lease acceptance | 4 | M4 | planned |
| 14 | Ordinary recursive-construction failure preserving partial progress | 4 | M4 | planned |
| 15 | Transactional recursive-construction failure discarding the corresponding allocation graph | 6 | M6 | planned |
| 16 | A domain-specific exception retaining its class and supported payload through typed reconstruction | 5 | M5 | planned |
| 17 | Explicit omission of a working object without retaining a hidden reference | 5 | M5 | planned |
| 18 | Rejection of a discarded identity embedded inside an otherwise valid value payload | 5 | M5 | planned |
| 19 | Descriptive conversion retaining a domain tag without pretending to preserve the original exception | 5 | M5 | planned |
| 20 | Nontransactional Level 0 suffix recovery after an ordinary effect has become irreversible | 8 | M9 | after the first outcome |
| 21 | [Observation-handle sharing without delegation of cancellation authority](21-observation-handle.md) | 2 | M2 | executable (`Example21ObservationHandle`) |
| 22 | [Explicit cancellation-capability delegation](22-cancellation-delegation.md) | 2 | M2 | executable (`Example22CancellationDelegation`) |
| 23 | Partitioned initialization of an ancestor-created indexed object through temporary fresh-storage footprints | 4 | M4 | planned |
| 24 | A later transactional candidate failure delayed by predecessor validation | 6 | M6 | planned |
| 25 | Ordered aggregation with schedule-dependent failure membership | 6 | M6 | planned |
| 26 | The transaction-order/access-authority counterexample in §20.13 | 6 | M6 | planned |
| 27 | Known-depth and parallelism-budget allocation policies | 4 | M4 | planned |
| 28 | Explicit local construction after allocation redelegation depth is exhausted | 4 | M4 | planned |
| 29 | Minimal safe failure delivery and authority return under allocator exhaustion | 4 | M4 | planned |

Conventions for a new example: class `ExampleNN<Topic>` in `corpus/Examples-ProgrammingModel/`,
fixtures named `Example<Topic>...`, a class comment that explains the behaviour with the spec
sections it rests on, one `test*` method per required behaviour with the `<conforms:>` pragma, and
a narrative `NN-<topic>.md` here. The example is written ManyTalk-native (ADR-009 Decision 3); a
behaviour the kernel deliberately lacks becomes a row in [../compatibility-plan.md](../compatibility-plan.md).
