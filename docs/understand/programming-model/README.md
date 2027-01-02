# Programming-model examples

Spec §33.6 requires the corpus to document 30 programming-model examples with executable code — 27
since the revision of 2026-10-19 withdrew 13, 27 and 28 with the redelegation depth, keeping their
numbers —, and since the revisions of 2026-12-24 to 2026-12-26 examples 31 to 61 as well. Each
example is a class in `corpus/Examples-ProgrammingModel/`: a `TestCase` whose class comment is the
documentation and whose test method is the executable example, carrying the `<conforms: 'E-33.6-nn'>`
pragma of its matrix row. The narrative documents in this directory add the longer explanation.
`manytalk test --filter Example` runs the executable examples that exist. Stage 1 delivered
examples 7 and 10; the M2 corpus stream (ADR-011 H.9) adds 5, 9, 11, 21 and 22 — 9, 11 and 21
run on the slice-1 facilities, 5 and 22 on `awaitOutcome`, `Outcome` and the cancellation
capability of the second facilities round. M3's stage-3 conformance stream (WS-D3, ADR-017 L)
adds example 6 on the actor runtime of ADR-017. M4's corpus stream (WS-C5, ADR-018 M.1, N) adds the
structured-execution examples 1–3, 8, 12–14, 23 and 27–29 with the corpus patterns of §4.22.11
(`TreeBuilder`) and §4.23.9 (R-4.23.9-01, in example 23); example 29 needs a development binary
with the cargo feature `fault-injection` and skips without it. M4's follow-up slice A9 (ADR-018
amendment, the Foundation revision of 2026-10-19) makes a structured child allocate under a
default allocation lease: example 30 grows a graph without an allocation plan, examples 1 and 2 ask
for private allocation where they show what it changes, example 12 builds its tree under default
leases (pattern R-4.22.11-02), and examples 13, 27 and 28 went with the depth. M5's corpus stream
(WS-C6.1, ADR-019 Q.1) adds the failure-export examples 16–19, each a domain failure that crosses
the abort boundary of `Transaction atomic:` (§18–19): typed reconstruction with its class and
payload (16), an explicit omission (17), a value payload refused for the discarded identity it
embeds (18) and a descriptive delivery under a domain tag (19). They run on round 1's
transactions — the failure export of WS-X1.1 and the boundary's rule of WS-T1.3 — and none waits
for WS-X1.2. M6's corpus stream (WS-C7.1, ADR-020 R.1–R.2, S) adds the closed-child examples over
transaction-compatible collections inside `Transaction atomic:`: example 3's insertion rolled back
with its failed child, whether the failure aborts the transaction or the parent recovers (4);
`TreeBuilder`'s construction discarded with a descendant's unhandled failure, under default leases
and into another region through explicit leases (15, R-4.22.11-02's transactional rollback); and
§20.13's counterexample, transaction order being no authority, with its scheduling qualification
and the remedy of sequential lending (26). Examples 24 and 25 (WS-C7.2) need members that run
ahead of their predecessors' establishment (M6b): a later invocation's failure detected at once but
established and answered only after an earlier, long-running invocation's outcome, with the same
invocations outside a transaction answered at once (24, §20.12.1–20.12.3); and one batch reporting
two different sets of failures under two schedules, each in position order (25, §20.12.4). They are
the first examples whose order a schedule script forces — a test's device for what a program meets
by chance — and they skip under a speculation window too small for it (`ExampleCandidateCase`).
M9's conformance stream (WS-D9.1 and WS-D9.2, ADR-028 N.2) adds example 20, broader Level 0's
suffix recovery after a published write: a bookkeeper's standard Smalltalk run under
`--level0=broad`, the same answer without Level 0.

The examples use the same capture, ownership, cancellation and reflection rules as application code.
The narratives show the corpus as it runs today. ADR-012 is applied: once-assigned temporaries
such as `bump`, `tally` and `reader` in example 11 need no plan, and invocation-private cells are
declared `| var total |`. ADR-013 is applied too: the plan that remains travels as the one
`under:` argument of the operation (`asSafeCallableUnder: #(total)` in example 10,
`futureUnder: #(block)` in example 9); where the specification writes `asSafeCallableSnapshotting:`
or `futureSnapshotting:`, the narratives say so and show the corpus form — and so for the
structured operations' illustrative forms (`fork:snapshotting:borrowing:allocating:`,
`parallelCollect:allocatingFrom:named:`, `parallelDo:snapshotting:borrowingDisjoint:`), which
`manytalk lint --fix` rewrites into the one `under:` plan (compatibility row 31).
They arrived with the milestones that brought their facilities, M1 to M9 (the roadmap's
[Done](../../maintain/roadmap.md#done) table).

Beside the numbered examples, [Work over a receiver in another process](work-over-a-receiver.md)
documents a corpus idiom (slice A13, `ExampleWorkOverAReceiver`): why `[ self compute ] future`
is refused, what the compiler and the runtime say about it, and the three forms to write instead.

[Array literals and Arrays](array-literals.md) says what `#(1 2)` is, what a comparison with an Array
answers, and what to write (§1.11; ADR-042; `ArrayLiteralTest` in `corpus/Conformance-Values/`).

| # | Example | Stage | Milestone | Status |
|---|---|---|---|---|
| 1 | [Why storing a child-private allocation into a borrowed parent structure may fail](01-private-node-in-borrowed-slot.md) | 4 | M4 | executable (`Example01PrivateNodeInBorrowedSlot`, under private allocation) |
| 2 | [How an explicit allocation lease permits ordinary graph growth](02-allocation-lease-growth.md) | 4 | M4 | executable (`Example02AllocationLeaseGrowth`) |
| 3 | [Why ordinary child failure does not undo an inserted node](03-failure-keeps-inserted-node.md) | 4 | M4 | executable (`Example03FailureKeepsInsertedNode`) |
| 4 | [How the corresponding transactional operation rolls back](04-transaction-discards-inserted-node.md) | 6 | M6 | executable (`Example04TransactionDiscardsInsertedNode`) |
| 5 | [How `awaitOutcome` handles producer cancellation as data while preserving observer cancellation](05-await-outcome.md) | 2 | M2 | executable (`Example05AwaitOutcome`) |
| 6 | [An actor wait cycle and at least one non-reentrant asynchronous composition avoiding it](06-actor-wait-cycle.md) | 3 | M3 | executable (`Example06ActorWaitCycle`) |
| 7 | [A value-version workflow that constructs replacements without changing existing values](07-value-versions.md) | 1 | M1 | executable (`Example07ValueVersions`) |
| 8 | [Passing a safe callable as captured data to a parallel collection callback](08-safe-callable-in-collection.md) | 4 | M4 | executable (`Example08SafeCallableInCollection`) |
| 9 | [Rejection of an ordinary captured block despite snapshot capture of its binding](09-captured-block-rejected.md) | 2 | M2 | executable (`Example09CapturedBlockRejected`) |
| 10 | [Independent invocation-private cells initialised from one safe-callable template](10-invocation-private-cells.md) | 1 | M1 | executable (`Example10InvocationPrivateCells`) |
| 11 | [Shared callable state expressed through an explicit shared capability](11-shared-callable-state.md) | 2 | M2 | executable (`Example11SharedCallableState`) |
| 12 | [Recursive graph construction through descendant allocation leases](12-recursive-construction.md) | 4 | M4 | executable (`Example12RecursiveConstruction`, the pattern `TreeBuilder`, R-4.22.11-02) |
| 13 | *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound* | — | — | withdrawn |
| 14 | [Ordinary recursive-construction failure preserving partial progress](14-partial-progress.md) | 4 | M4 | executable (`Example14PartialProgress`) |
| 15 | [Transactional recursive-construction failure discarding the corresponding allocation graph](15-transactional-rollback.md) | 6 | M6 | executable (`Example15TransactionalRollback`, R-4.22.11-02's transactional rollback) |
| 16 | [A domain-specific exception retaining its class and supported payload through typed reconstruction](16-domain-exception-typed-reconstruction.md) | 5 | M5 | executable (`Example16DomainExceptionKeepsItsClass`) |
| 17 | [Explicit omission of a working object without retaining a hidden reference](17-omitted-working-object.md) | 5 | M5 | executable (`Example17OmittedWorkingObject`) |
| 18 | [Rejection of a discarded identity embedded inside an otherwise valid value payload](18-discarded-identity-in-value.md) | 5 | M5 | executable (`Example18DiscardedIdentityInValue`) |
| 19 | [Descriptive conversion retaining a domain tag without pretending to preserve the original exception](19-descriptive-domain-tag.md) | 5 | M5 | executable (`Example19DescriptiveDomainTag`) |
| 20 | [Nontransactional Level 0 suffix recovery after an ordinary effect has become irreversible](20-level0-suffix-recovery.md) | 8 | M9 | executable (`Example20Level0SuffixRecovery`; under `--level0=broad`) |
| 21 | [Observation-handle sharing without delegation of cancellation authority](21-observation-handle.md) | 2 | M2 | executable (`Example21ObservationHandle`) |
| 22 | [Explicit cancellation-capability delegation](22-cancellation-delegation.md) | 2 | M2 | executable (`Example22CancellationDelegation`) |
| 23 | [Partitioned initialization of an ancestor-created indexed object through temporary fresh-storage footprints](23-partitioned-initialization.md) | 4 | M4 | executable (`Example23PartitionedInitialization`, with §4.23.9's required example, R-4.23.9-01) |
| 24 | [A later transactional candidate failure delayed by predecessor validation](24-failure-awaits-predecessor.md) | 6 | M6 | executable (`Example24FailureAwaitsPredecessor`; M6b: its transactional test skips under a `--speculation-window` below 2) |
| 25 | [Ordered aggregation with schedule-dependent failure membership](25-schedule-dependent-failures.md) | 6 | M6 | executable (`Example25ScheduleDependentFailures`; M6b: skips under a `--speculation-window` below 2) |
| 26 | [The transaction-order/access-authority counterexample in §20.13](26-transaction-order-is-not-authority.md) | 6 | M6 | executable (`Example26TransactionOrderIsNotAuthority`, fixture `ExampleTwoSlotStorage`) |
| 27 | *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound* | — | — | withdrawn |
| 28 | *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound* | — | — | withdrawn |
| 29 | [Minimal safe failure delivery and authority return under allocator exhaustion](29-minimal-failure-under-exhaustion.md) | 4 | M4 | executable (`Example29MinimalFailureUnderExhaustion`; needs `--features fault-injection`) |
| 30 | [Graph growth under a structured child's default allocation lease, without an allocation plan](30-default-allocation-growth.md) | 4 | M4 | executable (`Example30DefaultAllocationGrowth`) |
| 31 | [A handler choosing a named restart within one process, with an `ensure:` block on the way](31-named-restart.md) | 1 | 0.10.0 | executable (`Example31NamedRestart`) |
| 32 | [An answer plan completing failed callbacks of a parallel collection without cancelling their siblings](32-planned-callbacks.md) | 1 | 0.10.0 | executable (`Example32PlannedCallbacks`) |
| 33 | [A supervised child of a task scope that waits at its signal while the owner answers its offer](33-supervised-child.md) | 1 | 0.10.0 | executable (`Example33SupervisedChild`) |
| 34 | [An answer plan choosing an in-scope restart at an abort boundary, so that the transaction continues and commits](34-plan-at-an-abort-boundary.md) | 1 | 0.10.0 | executable (`Example34PlanAtAnAbortBoundary`) |
| 35 | [Answered re-execution of a transaction from the lapsed offer of its reconstructed failure](35-answered-reexecution.md) | 1 | 0.10.0 | executable (`Example35AnsweredReexecution`) |
| 36 | [A restart beyond an abort boundary chosen from inside the transaction, abandoning its tentative work](36-restart-out-of-a-transaction.md) | 1 | 0.10.0 | executable (`Example36RestartOutOfATransaction`) |
| 37 | [An offerable restart hidden from an offer by an inner local restart with the same name, and offered again once the inner extent has ended](37-hidden-offer.md) | 1 | 0.10.0 | executable (`Example37HiddenOffer`) |
| 38 | [A failure whose reconstructed exception retains a process-owned reference while the failure summary of its lapsed offer withholds it](38-withheld-ledger.md) | 1 | 0.10.0 | executable (`Example38WithheldLedger`, fixture `ExampleUncoveredPosting`) |
| 39 | [The wrapped private result: refused when returned directly, delivered and unusable when returned inside an array](39-wrapped-private-result.md) | 1 | 0.10.0 | executable (`Example39WrappedPrivateResult`) |
| 40 | [A cleanup block that waits while cancellation is requested for its process](40-cleanup-that-waits.md) | 1 | 0.10.0 | executable (`Example40CleanupWaits`) |
| 41 | [A handler for a scope failure, which runs for a failed child and not for a cancelled owner](41-scope-failure-handler.md) | 1 | 0.10.0 | executable (`Example41ScopeFailureHandler`) |
| 42 | [An actor that is terminated while it starts](42-terminated-while-it-starts.md) | 1 | 0.12.0 | executable (`Example42TerminatedWhileItStarts`) |
| 43 | [`parallelCollectTransfer:` while a shared region is selected, beside `parallelCollect:`](43-collections-in-a-shared-region.md) | 1 | 0.12.0 | executable (`Example43CollectionsInASharedRegion`) |
| 45 | [A field-for-field copy that fails, beside a `copy` whose hook fails after it](45-copy-that-fails.md) | 1 | 0.10.0 | executable (`Example45CopyThatFails`) |
| 47 | [A cleanup block that observes a cancelled producer with `value`, beside one with `awaitOutcome`](47-observing-in-a-cleanup.md) | 1 | 0.10.0 | executable (`Example47ObservingInACleanup`) |
| 50 | [An exception forwarded with `outer`, beside one forwarded with `pass`, under a handler that resumes](50-outer-and-pass.md) | 1 | 0.10.0 | executable (`Example50OuterAndPass`) |
| 51 | [A handler that completes its exception inside a transaction it has entered, beside one that does so after it](51-handler-leaves-its-transaction.md) | 1 | 0.10.0 | executable (`Example51HandlerLeavesItsTransaction`) |
| 53 | [An owner that cancels its scope and goes on, beside an owner that is cancelled while it joins](53-owner-cancels-its-scope.md) | 1 | 0.10.0 | executable (`Example53OwnerCancelsItsScope`) |
| 55 | [A process-local binding whose rule has an external effect, first read outside and inside a transaction](55-rule-with-an-effect.md) | 1 | 0.10.0 | executable (`Example55RuleWithAnEffect`) |
| 56 | [A handler that forwards a resumable exception with `outer` out of a transaction with an answer plan, beside one that forwards it with `pass`](56-outer-and-pass-under-a-plan.md) | 1 | 0.10.0 | executable (`Example56OuterAndPassUnderAPlan`, fixture `ExampleMissingValue`) |
| 59 | [A class that gains an instance variable while one of its instances is lent and another is in escrow](59-changed-class.md) | 10 | 0.12 | executable (`Example59ChangedClass`) |
| 60 | [A program that survives an error with `on: Error do:`, beside `ifCurtailed: [ ^ nil ]`, which does not save a process that ends by it](60-surviving-an-error.md) | 1 | 0.10.0 | executable (`Example60SurvivingAnError`) |
| 61 | [An actor that is sent one request and then let go, beside the same actor with its reference in a global binding](61-actor-nobody-holds.md) | 1 | 0.11 | executable (`Example61AnActorNobodyHolds`, fixture `ExampleClerk`) |

The revisions of 2026-12-24 to 2026-12-26 added examples 31 to 61. Those not in the table wait for a facility that
is not built yet, but for 57, which `ConformanceTransferredBlockTest` tests: `docs/maintain/coverage.md` lists their rows, E-33.6-31 to E-33.6-61, with their stage.

Conventions for a new example: class `ExampleNN<Topic>` in `corpus/Examples-ProgrammingModel/`,
fixtures named `Example<Topic>...` (a pattern the specification names keeps its name: `TreeBuilder`), a class comment that explains the behaviour with the spec
sections it rests on, one `test*` method per required behaviour with the `<conforms:>` pragma, and
a narrative `NN-<topic>.md` here. The example is written ManyTalk-native (ADR-009 Decision 3); a
behaviour the kernel deliberately lacks becomes a row in [../compatibility-plan.md](../../use/compatibility-plan.md).
