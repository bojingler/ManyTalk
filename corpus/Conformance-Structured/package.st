"Conformance tests for structured execution (spec §8.6–8.10, §10–12, §11.9, §27.6.6; Companion
§2, §4; ADR-018 E, F, M.1; docs/maintain/conformance.md 'Stage 4 plan'): the seventeen stage-4 rows of
the §34.3 structured-outcome and transfer-collection bullets, and two the specification's revision
of 2026-10-19 added. ConformanceScopeTest covers task scopes — mandatory settlement when the owner is cancelled while its children run or while it
joins (F-34.3-012), failure over an enclosing cancellation (F-34.3-071), a failure arising in a
cleanup during cancellation settlement (F-34.3-072), a caught join failure not signalled again
at exit (F-34.3-073), repeated joins over one recorded outcome (F-34.3-074), a new body failure
after a caught join failure (F-34.3-075), scope operations refused to everyone but the owner
(F-34.3-076), a cancelled future and a scoped result observed before the join (F-34.3-193), and
closing an actor whose turn lends actor storage to a child while a transfer is pending, with
the fixture ConformanceStructuredActor (F-34.3-197). ConformanceNextSettledTest covers the owner's wait for
the next settled child: the order, what ends the wait, what the scope keeps, and where it is refused
(F-34.3-871 to F-34.3-879, F-34.3-881 to F-34.3-883). ConformanceCollectionTest covers the parallel collections and reductions — one
distinct, stable logical process per callback (F-34.3-005), a callback observing a cancelled
future failing its operation, not cancelling it (F-34.3-067, §9.3 as revised on 2026-10-19), cancellation-only parallelCollect: and parallelDo: (F-34.3-068,
F-34.3-069), cancelled reduction nodes substituting nothing (F-34.3-070), empty operations
against masked and deliverable requests (F-34.3-079), a reduction's operand its consumer may not
receive (F-34.3-405, F-34.3-406) and empty input judged as any other (F-34.3-408 to
F-34.3-410). ConformanceTransferCollectionTest covers
parallelCollectTransfer: — the all-or-none handoff (F-34.3-044), failure and cancellation
discarding every escrowed unit (F-34.3-045, F-34.3-077), cancellation right before and right
after the handoff (F-34.3-046), the callbacks' default allocation (F-34.3-536) and the allocation
domains the operation is admitted in (F-34.3-537, F-34.3-539 to F-34.3-541). ConformanceAnswerPlanTest
covers answer plans (§19.12.6): their construction and passage (F-34.3-709, F-34.3-712, F-34.3-721), what a
selector selects (F-34.3-713 to F-34.3-720), the bound (F-34.3-711, F-34.3-722) and the child that a plan governs
(F-34.3-338, F-34.3-710, F-34.3-724, F-34.3-725), with the failures ConformancePlanFailure, the two below it and
ConformancePlanWitness, whose class overrides what a handler is asked.

Four classes cover live restart offers (§19.12.8 to §19.12.12; ADR-041 I, J), of scopes and
collections and of futures and tasks alike. ConformanceOfferTest: a supervised child waits at its signal,
what its offer shows and to whom, what an answer may be, what the supervising process's handler does.
ConformanceOfferEndingTest: how an offer ends without an answer. ConformanceOfferWakeTest: that no wake of
the two waits is lost. ConformanceScopeBodyOfferTest: what is asked, of a supervising process or a plan, before
an error ends the body of a task scope (§10.8). ConformanceZeroDivideOfferTest: the one exception of the kernel that
offers its #resume, under a plan and in a supervised child, with ConformanceInheritingZeroDivide, a subclass without a
schema. ConformanceOfferFailure is the error class that the first two signal, and
ConformanceCountedFailure one that tells how often its default action runs.

Two more cover what hands a unit of storage over (§11.9.8, §19.12.12; ADR-041 K).
ConformanceTransferOfferTest: a callback of parallelCollectTransfer: offers under the collection's
channel. ConformanceSupervisedProducerTest: a producer offers on its transfer receiver, to the process
that created it and to nobody else.

ConformanceStructuredCase is the shared harness (no tests): SharedStorage logs appended through
class-side helpers, so that a fork block or a callback never captures the test case, which is
process-owned and crosses no boundary (ADR-018 B.4); polling waits that yield; the ledger counts
of RuntimeDiagnostics. Owners that a test cancels are Tasks the test controls; the interleavings
bind the runtime-internal checkpoints of ADR-018 I (#scopeJoinParked, #collectionHandoff…) and
test checkpoints to roles, one method per order, with occurrence-qualified bindings where
several processes share a name. WS-D4 wrote them as skeletons in its round 1; every test runs
since WS-F3.6 (ADR-018 N)."
Package { #name : #'Conformance-Structured', #requires : [ #SUnit, #'Kernel-Tests', #'Kernel-Structured', #'Kernel-Concurrency', #'Kernel-Shared', #'Kernel-Transfer', #'Kernel-Ownership', #'Kernel-Actors', #'Kernel-Transactions' ] }
