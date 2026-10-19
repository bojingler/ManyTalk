"The kernel's tests of parallel collections (spec §11, §8.8–8.10, Companion §4.4–4.5; ADR-018
F.1–F.4, F.3, G.1's interim; WS-F3): parallelCollect: by input position and parallelDo:
answering its receiver (any receiver, ADR-018 G.5), any collection snapshot in its do: order — an
Interval of small integers enumerated by the admission itself (G.5) —, an invocation that waits
letting the rest of its driver's claim start (§27.4, G.4), empty input, the common
capture template with a private cell per callback, inputs and results judged at the boundary,
a callback failure delivered as a CollectionFailure by position, a callback's ^ as CannotReturn,
distinct callback processes, the inherited bindings, a cancelled observation cancelling the
operation and the owner's cancellation reaching the callbacks, the runtime-internal checkpoints,
transfer collections — the all-or-none handoff into the invoker's domain, the discard of every
escrowed unit after a failure or a cancellation (§11.9) —, and the injection rows 1, 2 and 4 of
§27.6.10 (skipped without the cargo feature fault-injection).
The conformance rows these shapes serve live in Conformance-Structured and
Conformance-Exhaustion."
Class {
	#name : #ParallelCollectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ParallelCollectionTest >> collectReturning [
	"A callback's ^ cannot return from this activation (§11.5)."
	^ #(1 2) parallelCollect: [ :i | ^ i ]
]

{ #category : #fixture }
ParallelCollectionTest >> requireFaultInjection [
	"Skip the test in an image without the fault hook."
	(RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission operation: #collectionAdmit nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #fixture }
ParallelCollectionTest >> waitForALiveCollection [
	"Yield until a parallel collection is admitted (RuntimeDiagnostics scopes, ADR-018 K)."
	[ RuntimeDiagnostics scopes anySatisfy: [ :row | (row at: 1) == #collect ] ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
ParallelCollectionTest >> testCollectAnswersTheResultsInInputOrder [
	"§11.4: results by input position, whatever the callbacks' order."
	self assert: #(1 4 9 16 25) equals: ((1 to: 5) parallelCollect: [ :i | i * i ]).
	self assert: #(2 4 6) equals: (#(1 2 3) parallelCollect: [ :i | i * 2 ]).
	self assert: #(11 12) equals: ((OrderedCollection with: 1 with: 2) parallelCollect: [ :i | i + 10 ])
]

{ #category : #tests }
ParallelCollectionTest >> testAnyCollectionIsSnapshotInItsDoOrder [
	"§11.2, F.1: a receiver that is not an Array is snapshot in its do: order first."
	| set |
	set := Set new.
	set add: 3; add: 1; add: 2.
	self assert: 6 equals: ((set parallelCollect: [ :i | i ]) inject: 0 into: [ :a :b | a + b ])
]

{ #category : #tests }
ParallelCollectionTest >> testDoAnswersTheReceiverAfterEveryInvocation [
	"§11.6: every invocation is required; parallelDo: answers the receiver."
	| log receiver |
	log := SharedStorage size: 3 initial: nil.
	receiver := #(1 2 3).
	self assert: receiver == (receiver parallelDo: [ :i | log at: i put: i * 10 ]).
	self assert: #(10 20 30) equals: ((1 to: 3) collect: [ :i | log at: i ])
]

{ #category : #tests }
ParallelCollectionTest >> testAnIntervalIsEnumeratedInItsDoOrder [
	"§11.2 (ADR-018 G.5, WS-A7): an Interval of small integers is enumerated by the admission
	itself, as its do: would; any other Interval is snapshot by asArray first. The positions,
	the results and a reduction's order are the same either way."
	self assert: ((1 to: 7) collect: [ :i | i * i ]) equals: ((1 to: 7) parallelCollect: [ :i | i * i ]).
	self assert: #(10 7 4 1) equals: ((10 to: 1 by: -3) parallelCollect: [ :i | i ]).
	self assert: #(1 4) equals: ((1 to: 6 by: 3) parallelCollect: [ :i | i ]).
	self assert: #() equals: ((5 to: 1) parallelCollect: [ :i | i ]).
	self assert: { 1. 3 / 2. 2 } equals: ((1 to: 2 by: 1 / 2) parallelCollect: [ :i | i ]).
	self assert: 5050 equals: ((1 to: 100) parallelFold: [ :a :b | a + b ] initial: 0).
	self assert: 210 equals: ((1 to: 20) parallelReduceFixed: [ :a :b | a + b ] initial: 0)
]

{ #category : #tests }
ParallelCollectionTest >> testDoAnswersAnyReceiverItself [
	"§11.6's corpus-defined completion value: parallelDo: answers its receiver whatever it is (an
	Interval the admission enumerates, ADR-018 G.5, or a collection snapshot first), never the
	snapshot."
	| interval fractions ordered |
	interval := 1 to: 3.
	self assert: interval == (interval parallelDo: [ :i | i ]).
	fractions := 1 to: 2 by: 1 / 2.
	self assert: fractions == (fractions parallelDo: [ :i | i ]).
	ordered := OrderedCollection with: 1 with: 2.
	self assert: ordered == (ordered parallelDo: [ :i | i ])
]

{ #category : #tests }
ParallelCollectionTest >> testAnInvocationThatWaitsLetsTheRestOfItsClaimStart [
	"§27.4 (ADR-018 G.1, G.4): in parallel mode a driver runs the invocations it claimed one after
	another on its own worker; one that waits (here it sleeps, then looks, until a later one sets
	a flag) leaves its driver, and every position the driver still held starts at once."
	| flag results |
	flag := SharedStorage size: 1 initial: false.
	results := (1 to: 40) parallelCollect: [ :i |
		i = 1 ifTrue: [ [ flag at: 1 ] whileFalse: [ SystemClock sleepMillis: 1 ] ].
		i = 2 ifTrue: [ flag at: 1 put: true ].
		i ].
	self assert: (1 to: 40) asArray equals: results
]

{ #category : #tests }
ParallelCollectionTest >> testEmptyInputInvokesNothing [
	"§11.6 'Empty input': the empty result collection, the receiver."
	self assert: #() equals: (#() parallelCollect: [ :i | 1 / 0 ]).
	self assert: #() equals: (#() parallelDo: [ :i | 1 / 0 ])
]

{ #category : #tests }
ParallelCollectionTest >> testEmptyInputSucceedsInACleanup [
	"F-34.3-079's masked leg (F.2): inside an ensure: cleanup the empty operation answers."
	| log task outcome |
	log := SharedStorage size: 2 initial: nil.
	task := Task execute: [
		[ log at: 2 put: #waiting. Checkpoint await: #neverArrivesForTheEmptyOperation ]
			ensure: [ log at: 1 put: (#() parallelCollect: [ :i | i ]) size ] ].
	[ (log at: 2) isNil ] whileTrue: [ Processor yield ].
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: 0 equals: (log at: 1)
]

{ #category : #tests }
ParallelCollectionTest >> testACallbackFailureIsACollectionFailureByPosition [
	"§11.6, D.5: the failure names its input position, 1-based as at: — input 4 is position 4."
	| failure |
	failure := [ (1 to: 6) parallelCollect: [ :i | i = 4 ifTrue: [ 1 / 0 ]. i ] ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #collect equals: failure kind.
	self assert: #(4) equals: failure positions.
	self assert: #ZeroDivide equals: failure failures first className.
	self assert: failure operationFailures isEmpty
]

{ #category : #tests }
ParallelCollectionTest >> testACallbacksNonLocalReturnIsCannotReturn [
	"§11.5: a callback's ^ is CannotReturn, a child failure."
	| failure |
	failure := [ self collectReturning ] on: CollectionFailure do: [ :f | f return: f ].
	self assert: #CannotReturn equals: failure failures first className
]

{ #category : #tests }
ParallelCollectionTest >> testAChildPrivateResultFailsItsInvocation [
	"§11.4, F.4: under private allocation (§4.21.2) a newly child-owned mutable result fails the
	invocation (BoundaryViolation)."
	| failure |
	failure := [ #(1) parallelCollect: [ :i | OrderedCollection new ] under: AllocationRequest private ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #BoundaryViolation equals: failure failures first className
]

{ #category : #tests }
ParallelCollectionTest >> testMutableResultsReturnUnderTheDefaultLease [
	"§4.3, §11.4 (ADR-018 A9.1): every callback allocates under its default allocation lease in
	the invoker's selected domain, so the mutable collections it answers reach the invoker after
	settlement, without a transfer, and the invoker mutates them."
	| results |
	results := #(1 2 3) parallelCollect: [ :i | OrderedCollection new add: i; add: i * 10; yourself ].
	self assert: #(#(1 10) #(2 20) #(3 30)) equals: (results collect: [ :each | each asArray ]) asArray.
	(results at: 1) add: 100.
	self assert: #(1 10 100) equals: (results at: 1) asArray
]

{ #category : #tests }
ParallelCollectionTest >> testAProcessOwnedInputIsRefusedBeforeAnyCallback [
	"F.2, §7.1: each input is crossing data for its invocation; a refusal establishes nothing."
	| log |
	log := SharedStorage size: 1 initial: nil.
	self should: [ { OrderedCollection new } parallelDo: [ :x | log at: 1 put: #ran ] ] raise: BoundaryViolation.
	self assert: (log at: 1) isNil
]

{ #category : #tests }
ParallelCollectionTest >> testEachCallbackGetsItsOwnCellsFromOneSnapshot [
	"F-34.3-039's shape (§6.8.6): one snapshot at admission, a private cell per callback, the
	source unchanged."
	| var total results |
	total := 100.
	results := (1 to: 3) parallelCollect: [ :i | total := total + i. total ] under: #(total).
	self assert: #(101 102 103) equals: results.
	self assert: 100 equals: total
]

{ #category : #tests }
ParallelCollectionTest >> testEveryInvocationIsADistinctStableProcess [
	"F-34.3-005's shape (§11.1, Companion §2.2): distinct callback processes, none the invoker,
	stable across a park."
	| processes stable |
	processes := (1 to: 6) parallelCollect: [ :i | Processor activeProcess ].
	self assert: 6 equals: (processes collect: [ :p | p identityHash ]) asSet size.
	self deny: (processes includes: Processor activeProcess).
	stable := (1 to: 4) parallelCollect: [ :i |
		| before |
		before := Processor activeProcess.
		Processor yield.
		before == Processor activeProcess ].
	self assert: #(true true true true) equals: stable
]

{ #category : #tests }
ParallelCollectionTest >> testInvocationsStartFromTheInheritableBindings [
	"§11.3, E.9: dynamic bindings derived from the operation's one snapshot."
	self assert: #(6 7 8) equals: (StructuredTestFixture binding value: 5 during: [
		(1 to: 3) parallelCollect: [ :i | StructuredTestFixture binding value + i ] ])
]

{ #category : #tests }
ParallelCollectionTest >> testACallbackMayTakeItsChildAuthority [
	"F.1: a callback takes its ChildAuthority as one more argument; without a plan it is empty."
	self assert: #(0 0) equals: (#(1 2) parallelCollect: [ :i :authority | authority leases size ])
]

{ #category : #tests }
ParallelCollectionTest >> testACancelledObservationFailsTheOperation [
	"F-34.3-067's shape (§9.3, §8.8 as revised on 2026-10-19): a callback observing a cancelled
	future fails with ProducerCancelled, so the operation fails; its invoker, which nobody
	cancelled, is not cancelled — it fails with the CollectionFailure."
	| producer cancelled task outcome |
	producer := Task execute: [ Checkpoint await: #neverArrivesForTheProducer ].
	cancelled := producer observation.
	3 timesRepeat: [ Processor yield ].
	producer cancel.
	[ cancelled isPending ] whileTrue: [ Processor yield ].
	task := Task execute: [ (1 to: 3) parallelCollect: [ :i | i = 2 ifTrue: [ cancelled value ]. i ] ].
	outcome := task observation awaitOutcome.
	self assert: outcome isFailed.
	self deny: outcome isCancelled.
	self assert: #CollectionFailure equals: outcome failureDescription className
]

{ #category : #tests }
ParallelCollectionTest >> testTheOwnersCancellationDeliversNoPartialResult [
	"F-34.3-068's shape (§11.6, E.5): the join accepts the owner's cancellation, the callbacks are
	cancelled and settle, and the owner receives cancellation without a result."
	| log task outcome |
	log := SharedStorage size: 1 initial: #untouched.
	task := Task execute: [
		log at: 1 put: ((1 to: 3) parallelCollect: [ :i | Checkpoint await: #neverArrivesForTheCallbacks ]) ].
	self waitForALiveCollection.
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: #untouched equals: (log at: 1)
]

{ #category : #tests }
ParallelCollectionTest >> testInvocationsArriveAtTheRuntimeCheckpoints [
	"ADR-018 I: the admission's checkpoints and each invocation's #callbackStarted."
	| trace |
	(1 to: 2) parallelDo: [ :i | i ].
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: (trace includes: #collectionBeforeAdmission).
	self assert: (trace includes: #collectionAdmitted).
	self assert: (trace includes: #callbackStarted)
]

{ #category : #tests }
ParallelCollectionTest >> testARefusedAdmissionEstablishesNothing [
	"Row 1 of §27.6.10 (Companion §4.3): nothing is established, no callback runs."
	| var signalled log |
	self requireFaultInjection.
	log := SharedStorage size: 1 initial: nil.
	signalled := false.
	self
		assert: (RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission operation: #collectionAdmit nth: 1 during: [
			[ (1 to: 4) parallelDo: [ :i | log at: 1 put: i ] ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ]).
	self assert: signalled.
	self assert: (log at: 1) isNil.
	self deny: (RuntimeDiagnostics scopes anySatisfy: [ :row | (row at: 1) == #do ])
]

{ #category : #tests }
ParallelCollectionTest >> testAnInvocationThatCannotStartIsAnOperationLevelFailure [
	"Row 2 of §27.6.10, C-6-013's shape (Companion §4.5): an operation-level failure, apart from
	the child failures, delivered as a #minimal FailureDescription naming its reason (§27.6.4);
	the invocations that never started settle cancelled."
	| var failure |
	self requireFaultInjection.
	self
		assert: (RuntimeFaultInjection failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 1 during: [
			failure := [ (1 to: 4) parallelCollect: [ :i | i ] ] on: CollectionFailure do: [ :f | f return: f ] ]).
	self assert: failure failures isEmpty.
	self assert: 1 equals: failure operationFailures size.
	self assert: failure operationFailures first isMinimal.
	self assert: #applicationExhaustion equals: failure operationFailures first reason.
	self assert: failure cancellation notNil
]

{ #category : #fixture }
ParallelCollectionTest >> discardedUnits [
	"The managed discards so far (RuntimeDiagnostics ledgerCounts, element 8)."
	^ RuntimeDiagnostics ledgerCounts at: 8
]

{ #category : #support }
ParallelCollectionTest >> assertNoEndpointRecordIsLeft [
	"No endpoint record lives once a transfer collection has answered: the operation's records
	are freed, and none is left from an earlier test, since the run shares one ledger. Should one
	be, the description gives the states of the live records (RuntimeDiagnostics ledgerCounts
	elements 3 and 5-7)."
	| counts |
	counts := RuntimeDiagnostics ledgerCounts.
	self
		assert: (counts at: 3) = 0
		description: 'endpoint records live: ' , (counts at: 3) printString , ' (pending ',
			(counts at: 5) printString , ', ready ' , (counts at: 6) printString , ', abandoned ',
			(counts at: 7) printString , ')'
]

{ #category : #tests }
ParallelCollectionTest >> testCollectTransferHandsEveryUnitToTheInvoker [
	"F-34.3-044's shape (§11.9.1–11.9.3, F.5): the roots in input order, every unit the
	invoker's and writable, the endpoints claimed and freed."
	| roots |
	roots := (1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i with: i * 10 ] ].
	self assert: 3 equals: roots size.
	self assert: #(1 2 3) equals: (roots collect: [ :root | root first ]).
	(roots at: 2) at: 1 put: 99.
	self assert: 99 equals: (roots at: 2) first.
	self assertNoEndpointRecordIsLeft.
	self assert: #() equals: (#() parallelCollectTransfer: [ :i | 1 / 0 ])
]

{ #category : #tests }
ParallelCollectionTest >> testAFailedTransferCollectionDiscardsEverySuccessfulUnit [
	"F-34.3-045's shape (§11.9.4): one callback fails; every unit already in escrow goes to
	managed discard before the CollectionFailure naming its position is delivered."
	| before failure |
	before := self discardedUnits.
	failure := [ (1 to: 4) parallelCollectTransfer: [ :i |
			i = 3 ifTrue: [
				"The failure waits until the three other units are in escrow (ready endpoints)."
				[ (RuntimeDiagnostics ledgerCounts at: 6) < 3 ] whileTrue: [ Processor yield ].
				1 / 0 ].
			TransferResult build: [ Array with: i ] ] ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #collectTransfer equals: failure kind.
	self assert: #(3) equals: failure positions.
	self assert: before + 3 equals: self discardedUnits.
	self assertNoEndpointRecordIsLeft
]

{ #category : #tests }
ParallelCollectionTest >> testACancelledTransferCallbackDiscardsEveryUnit [
	"F-34.3-077's shape (§11.9.7): a callback cancelled with its invoker, the others successful:
	cancellation is delivered and every escrowed unit discarded."
	| holding before task outcome |
	holding := SharedStorage size: 1 initial: 0.
	before := self discardedUnits.
	task := Task execute: [
		(1 to: 3) parallelCollectTransfer: [ :i |
			i = 2 ifTrue: [
				[ (RuntimeDiagnostics ledgerCounts at: 6) < 2 ] whileTrue: [ Processor yield ].
				holding at: 1 put: 1.
				[ true ] whileTrue: [ Processor yield ] ].
			TransferResult build: [ Array with: i ] ] ].
	[ (holding at: 1) = 0 ] whileTrue: [ Processor yield ].
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: before + 2 equals: self discardedUnits
]

{ #category : #tests }
ParallelCollectionTest >> testATransferResultIsRequired [
	"§11.9.2: a callback of a transfer collection answers a TransferResult; anything else fails it."
	| failure |
	failure := [ #(1) parallelCollectTransfer: [ :i | i ] ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #(1) equals: failure positions.
	self assert: #BoundaryViolation equals: failure failures first className
]

{ #category : #tests }
ParallelCollectionTest >> testAHandoffThatCannotBeAssembledDiscardsEveryUnit [
	"Row 4 of §27.6.10, X-27.6.10-04's shape: no unit claimed, every escrowed unit discarded, the
	operation-level failure #resultAssemblyExhaustion (§27.6.4, a #minimal FailureDescription)
	apart from the child failures."
	| before var failure |
	self requireFaultInjection.
	before := self discardedUnits.
	self
		assert: (RuntimeFaultInjection failAt: #duringTransferCollectionAssembly class: #application operation: #collectionHandoff nth: 1 during: [
			failure := [ (1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ] ]
				on: CollectionFailure
				do: [ :f | f return: f ] ]).
	self assert: failure failures isEmpty.
	self assert: 1 equals: failure operationFailures size.
	self assert: failure operationFailures first isMinimal.
	self assert: #resultAssemblyExhaustion equals: failure operationFailures first reason.
	self assert: before + 3 equals: self discardedUnits.
	self assertNoEndpointRecordIsLeft
]
