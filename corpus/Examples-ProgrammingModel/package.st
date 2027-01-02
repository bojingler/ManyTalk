"The executable programming-model examples required by spec §33.6, one class per example: each
is a TestCase whose class comment is the documentation and whose test method is the executable
example, carrying the <conforms: 'E-33.6-nn'> pragma of its matrix row. The examples use the same
capture, ownership, cancellation and reflection rules as application code. Narrative versions
live in docs/understand/programming-model/. Stage 1 delivered examples 7 (Example07ValueVersions) and 10
(Example10InvocationPrivateCells) with the fixtures ExampleMoney and ExampleAccount; stage 2
(ADR-011 H.9) adds 9 (Example09CapturedBlockRejected), 11 (Example11SharedCallableState) and 21
(Example21ObservationHandle), which run on the slice-1 facilities, and 5 (Example05AwaitOutcome)
and 22 (Example22CancellationDelegation), written against awaitOutcome, Outcome and the
cancellation capability of WS-F2; stage 3 (ADR-017 L) adds 6 (Example06ActorWaitCycle: an actor
wait cycle shown by RuntimeDiagnostics waitChains and broken by cancellation, and the
correlation-identifier composition of §15.9.2 that avoids it) with the actor behaviours
ExampleWarehouse, ExamplePricer and ExampleQuoteClient. Stage 4 (ADR-018 M.1; WS-C5) adds the
structured-execution examples over task scopes, parallel collections, borrows, allocation leases,
redelegation and temporary footprints: 1 (Example01PrivateNodeInBorrowedSlot), 2
(Example02AllocationLeaseGrowth), 3 (Example03FailureKeepsInsertedNode), 8
(Example08SafeCallableInCollection), 12 (Example12RecursiveConstruction, with §4.22.11's pattern
R-4.22.11-02), 14 (Example14PartialProgress), 23 (Example23PartitionedInitialization, with
§4.23.9's required example, pattern R-4.23.9-01), 29 (Example29MinimalFailureUnderExhaustion,
which needs the cargo feature fault-injection) and, with M4's follow-up slice A9 (the Foundation
revision of 2026-10-19: default allocation leases, no redelegation depth), 30
(Example30DefaultAllocationGrowth); examples 13, 27 and 28 went with the depth. The pattern class
TreeBuilder (§4.22.11) and the fixtures ExampleGraphNode,
ExampleTreeNode, ExampleTreePlan and ExampleFault. Stage 5 (ADR-019 Q.1; WS-C6.1) adds the
failure-export examples over Transaction atomic:: 16 (Example16DomainExceptionKeepsItsClass, typed
reconstruction of ExampleInsufficientFunds, raised by ExampleAccount's transfer:from:to:), 17
(Example17OmittedWorkingObject, ExampleImporter's ExampleImportFailure omitting its working
rows), 18 (Example18DiscardedIdentityInValue, ExampleStockroom's ExampleReservation value
refused for the identity it embeds) and 19 (Example19DescriptiveDomainTag, ExampleCardGateway's
ExamplePaymentDeclined delivered descriptively under the tag #PaymentDeclined, which
ExampleLegacyDeclined shares by name only). Stage 6 (ADR-020 R.1-R.2, S): slice M6.0 committed
the skeleton of 15 and linked 14's test to R-4.22.11-02 beside 12's two, so that the required
pattern's ordinary partial progress and its transactional rollback are both tested; WS-C7.1 adds
the closed-child examples over transaction-compatible collections inside Transaction atomic: — 4
(Example04TransactionDiscardsInsertedNode: example 3's insertion discarded with its failed child,
whether the failure aborts the transaction or the parent recovers), 15
(Example15TransactionalRollback: TreeBuilder's construction discarded with a descendant's
unhandled failure, under default leases and into another region through explicit leases;
R-4.22.11-02's transactional rollback) and 26 (Example26TransactionOrderIsNotAuthority, with the
fixture ExampleTwoSlotStorage: §20.13.2's counterexample, the scheduling qualification and the
remedy of sequential lending) —; WS-C7.2 adds the M6b examples, whose invocations run ahead of their
predecessors' establishment as candidates, each order forced by a schedule script and skipping under
a speculation window too small for it, over their common protocol ExampleCandidateCase — 24
(Example24FailureAwaitsPredecessor: a later invocation's failure detected at once, provisional in
RuntimeDiagnostics attempts, established and answered only after an earlier long-running
invocation's outcome, and the same invocations outside a transaction answered at once;
§20.12.1–20.12.3) and 25 (Example25ScheduleDependentFailures: one batch reporting different sets of
failures under two schedules, each in position order; §20.12.4). Stage 8 (ADR-028 N.2; WS-D9.1)
adds 20 (Example20Level0SuffixRecovery: a bookkeeper's closing run in standard Smalltalk under
manytalk --level0=broad, its published balance kept and its later statement recomputed after an
interfering deposit recovers the suffix, and the same answer without Level 0), a skeleton whose
tests skip until WS-L2.1's chain has merged and WS-D9.2 fills it. 0.10.0 adds, of the examples 31 to 59
that the specification's revision of 2026-12-24 requires, those whose facilities exist: 33
(Example33SupervisedChild), 39 (Example39WrappedPrivateResult), 40 (Example40CleanupWaits), 41 (Example41ScopeFailureHandler), 42
(Example42TerminatedWhileItStarts), 43 (Example43CollectionsInASharedRegion), 45
(Example45CopyThatFails, with the fixture ExampleDraft), 47 (Example47ObservingInACleanup), 50
(Example50OuterAndPass), 51 (Example51HandlerLeavesItsTransaction), 53
(Example53OwnerCancelsItsScope) and 55 (Example55RuleWithAnEffect).
Children never capture the test
case: they report through SharedStorage cells and class-side helpers (ADR-018 B.4), and lendable
data lives in an explicit OwnedRegion. The remaining examples arrive with the milestones that
bring their facilities (docs/maintain/roadmap.md). Beside the numbered examples, ExampleWorkOverAReceiver
(slice A13, with the fixture ExampleSavings) documents a corpus idiom: why [ self compute ] future
is refused, the compile-time warning and run-time message that say so, and the forms to write
instead — bind the values first, ask an actor, lend the receiver to structured work. And
ExampleForgettingRegistry (slice WS-W2.1, ADR-023 E.1, with the fixtures ExampleOpenDocuments and
ExampleDocument) documents another: a registry of identity objects that forgets them, a
WeakIdentitySet of the documents a process has open, which a collection clears of the ones nothing
else holds, its test forcing the collection. Example31NamedRestart (0.10.0, ADR-040) shows a handler
that chooses a restart, Example36RestartOutOfATransaction one that abandons its transaction so.
Example37HiddenOffer and Example38WithheldLedger (with ExampleUncoveredPosting) show what a failure tells
of the restarts that were on offer (§19.12.3). Example32PlannedCallbacks,
Example34PlanAtAnAbortBoundary, Example35AnsweredReexecution and Example56OuterAndPassUnderAPlan (with
ExampleMissingValue) decide in advance which of them to choose, with an AnswerPlan (§19.12.6).
Example61AnActorNobodyHolds (the revision of 2026-12-26, §4.12.4) lets an actor go after one request and
keeps another in a global binding, with the behaviour ExampleClerk. Example59ChangedClass (the revision of
2026-12-24, §28.3) gives a class another instance variable while its instances are lent and in escrow."
Package { #name : #'Examples-ProgrammingModel', #requires : [ #SUnit, #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transactions', #'Kernel-Transfer' ] }
