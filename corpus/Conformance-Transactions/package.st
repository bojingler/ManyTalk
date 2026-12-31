"Conformance tests of transactions (spec §16–18, §17.2, §2.5, §3.4.1; ADR-019 B, C, D, H, L, Q.1;
docs/maintain/conformance.md 'Stage 5 plan'): the 13 stage-5 rows of attempts, rollback coverage,
cancellation, effects and the shared-memory protocol. ConformanceRollbackTest covers
transactional lexical and owned mutation followed by abort (F-34.3-002), hashes observed before
publication (F-34.3-008), reflection across rollback (F-34.3-010), the allocation domain
restored after an exception, a cancellation and a retry (F-34.3-014) and §17.2's example
(R-17.2-01); ConformanceRetryTest the cancellation of a retrying attempt (F-34.3-009, F-34.3-195),
silent conflict recovery (F-34.3-090) and another writer's value standing after an abort
(R-17.2-02); ConformanceAbortBoundaryTest an ensure: block failing during the final abort
(F-34.3-196) and the Warning and Notification rule of §18.1 as revised on 2026-10-20 (F-34.3-229,
F-34.3-230); ConformanceAbortiveExitTest the cleanup blocks of a transaction's and a closed child's
abortive exit, §18.4 as revised on 2026-12-24 (F-34.3-662 to F-34.3-666, F-34.3-671, F-34.3-672);
ConformanceCrossedDefaultActionTest the default action of what has crossed, §18.2 as revised on 2026-12-26,
with the signal ConformanceLeavingSignal, whose own handler can leave that action;
ConformanceHandlerTransferTest a handler that has entered a transaction or a closed child, §18.5 (F-34.3-390
to F-34.3-392, F-34.3-395, F-34.3-398, F-34.3-399, F-34.3-404, F-34.3-668 to F-34.3-670);
ConformanceTransferredBlockTest the blocks that such a handler's operation or a restart's arguments carry
out (F-34.3-393, F-34.3-394, F-34.3-396, F-34.3-397), with one method of BlockClosure as its fixture;
ConformanceAnsweredTransactionTest the plan of a transaction and of a flattened atomic: (F-34.3-723, F-34.3-726
to F-34.3-729) and what outer meets on its way out, §18.5 (F-34.3-400 to F-34.3-403), with the signal
ConformanceResumableSignal, which offers #resume, and ConformancePassingWarning, whose default action
passes it; ConformanceResignalTest a Warning or Notification that
a handler signals again with signal, which stays in the transaction (§18.1, F-34.3-829), with the fixtures
ConformanceAnsweringWarning, ConformanceSelectingBlock, and ConformanceGuardedSignal and
ConformanceInsistingSignal, whose signal has a handler of its own; ConformanceFailureExitTest what a cleanup block cannot do while a failure ends its
process or the body of its task scope (§5.4, §10.8); ConformanceTransactionEffectTest the
rejection of observations of terminal
producers (F-34.3-111). ConformanceTransactionCase is the shared harness, ConformanceTransactionalPair
and ConformanceCleanupFailure its fixtures.

Logs are written outside attempts — a write inside one is tentative and leaves with it —, and
what a discarded attempt saw is read from checkpoint arrivals, which no rollback removes. Retries
are forced either by a script holding an attempt at #atomicBeforeCommit while the test writes a
cell it read (the commit fails validation — an attempt that writes a shared cell: a read-only
attempt commits at its read version without validation, ADR-019 D.5) or by an attempt reading a
cell again after the test wrote it (the read-version extension fails inside the body); retried
attempts arrive again at
every checkpoint, so scripts bind arrivals by occurrence (ADR-018 I). The interleaving rows
(F-34.3-009, -014, -090, -195, -198, R-17.2-01) are one method per scripted order, each with a
ScheduleScript named after its order, binding the runtime-internal checkpoints of ADR-019 P.

WS-D5 wrote them in its round 1 (ADR-019 R) as the specification demands; each skipped until the
slices it names merged. Those of WS-T1.1 (attempts over owner-only state), of WS-T1.2 with
WS-T2.1 (TL2 over SharedStorage cells inside attempts and the retry) and of WS-X1.1 (failure
export and reconstruction) run, and since WS-T1.3 (the effect gate, the boundary's rule for
Warning and Notification with the Transcript's deferral, and the forwarding) all of them do.

Stage 6 adds one leg (ADR-020 R.3; docs/maintain/conformance.md 'Stage 6 plan'): F-34.3-090's silent
recovery of a second transaction that meets a closed child's transaction-local grant
(ConformanceRetryTest, order conflictRecoveryAcrossALocalGrant), which WS-D6 wrote in M6's round
1 and which runs since WS-A10.2 (the plans' grants inside attempts) joined WS-F4.1.

0.10.0 adds the rows of class-side bindings, whose guarantees are a transaction's (§4.9.3-4.9.5):
ConformanceWriteOnceTest the first store, its races and its reads (F-34.3-462 to -474, -486 to -490),
ConformanceInitializationRuleTest what a rule may read and do (F-34.3-475 to -483),
ConformanceProcessLocalTest the rule of a process-local binding (§6.4; F-34.3-491 to -501), over the
harness ConformanceBindingCase and the actor ConformanceRuleActor. ConformanceContextTest covers reified
contexts (§28.1): the sender chain of a process and of its children (F-34.3-598), and reads through
a live context, outside a transaction and inside an attempt (F-34.3-599). ConformanceRestartExitTest
covers restarts where control leaves the code that established them (§5.5, §8.3, §18.4, ADR-040;
F-34.3-643 to -645, -647, -667, -674, -677, -683), and ConformanceRestartTransferTest where the
restart lies beyond an abort boundary (§18.5; F-34.3-648, -649, -651 to -661)."
Package { #name : #'Conformance-Transactions', #requires : [ #SUnit, #'Kernel-Transactions', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Transfer', #'Kernel-Structured', #'Kernel-Actors' ] }
