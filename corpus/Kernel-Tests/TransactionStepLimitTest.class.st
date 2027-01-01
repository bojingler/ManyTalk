"Transaction stepLimit: aCount during: aBlock (ADR-019 B.12 as amended for ADR-T01 H3; TESSERA's
slice tessera-hood-steplimit): inside a transaction, aBlock runs with at most
aCount further steps of the process. A limit not reached answers the block's value and ends with
it; a limit reached ends the whole transaction — no retry, every write rolled back, no handler,
ensure: or ifCurtailed: block inside run, the afterCommit: registrations dropped — and the
handlers outside atomic: receive the reserved TransactionFailure: reason #stepLimit (isStepLimit),
tag #StepLimitExceeded, origin #error, the packed minimal record, no description. An inner limit
only lowers an outer one; inside atomicNested: the whole transaction ends; a non-local return out
of the block ends its limit; a cancellation already unwinding wins over the limit, and one that
waits for a cleanup the limit ends, or whose place a layer's failure took, is delivered after it
(D211, D212). Misuse: a count
that is not a positive SmallInteger or a block with arguments signals InvalidArgument; outside a
transaction, and inside a member of a transaction-compatible operation, TransactionEffectError;
and while a limit is live, parallelCollect:, parallelDo:, parallelReduce:initial: and
parallelReduceFixed:initial: are refused with TransactionEffectError before effect. The tests run
under both executors. The exactness of the abort at the limit whatever the quantum, the quantum
boundaries an unreached limit keeps and the reservation the abort spends are checked in Rust
(crates/mt-interp/tests/transactions.rs). A limit's key, its pause and its charge (T47) are
TransactionStepChargeTest's."
Class {
	#name : #TransactionStepLimitTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionStepLimitTest >> markTraceStart [
	"Pass a checkpoint named fresh for this run and answer its name, from which arrivalsAt:since:
	counts (as TransactionTest's)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #fixture }
TransactionStepLimitTest >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, by any process: an arrival
	is never rolled back, so it counts what an aborted transaction did too."
	| trace start |
	trace := RuntimeDiagnostics checkpointTrace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
TransactionStepLimitTest >> freshName: aString [
	"A checkpoint name never used before in this image (an object ID in it, §2.1)."
	^ (aString , (Array new: 1) objectId printString) asSymbol
]

{ #category : #fixture }
TransactionStepLimitTest >> failureOf: aBlock [
	"The TransactionFailure that evaluating aBlock delivers, or #none."
	^ [ aBlock value. #none ] on: TransactionFailure do: [ :e | e return: e ]
]

{ #category : #fixture }
TransactionStepLimitTest >> leaveEarlyWith: aValue [
	"Leave a limited region by a non-local return (ADR-019 B.12: a limit applies while its block's
	frame is live)."
	Transaction stepLimit: 50 during: [ ^ aValue ].
	^ #notLeft
]

{ #category : #tests }
TransactionStepLimitTest >> testALimitNotReachedAnswersTheBlocksValue [
	"A limit not reached answers the block's value, and the transaction commits."
	| owned answer |
	owned := Array new: 1.
	answer := Transaction atomic: [
		owned at: 1 put: #written.
		Transaction stepLimit: 1000 during: [ 3 + 4 ] ].
	self assert: 7 equals: answer.
	self assert: #written equals: (owned at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testAReachedLimitEndsTheTransactionWithAStepLimitFailure [
	"The limit reached: the transaction ends without a retry, its writes — an owned slot and an
	outer temporary — rolled back, and the handlers outside receive the reserved
	TransactionFailure with the reason #stepLimit."
	| owned var n start failure |
	owned := Array with: #entry.
	n := 0.
	start := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			Transaction stepLimit: 500 during: [ [ true ] whileTrue: [ n := n + 1 ] ] ] ].
	self assert: (failure isKindOf: TransactionFailure).
	self assert: failure isStepLimit.
	self assert: #stepLimit equals: failure reason.
	self assert: #StepLimitExceeded equals: failure tag.
	self assert: #StepLimitExceeded equals: failure messageText.
	self assert: #error equals: failure origin.
	self assert: failure description isNil.
	self assert: (failure minimal isKindOf: SmallInteger).
	self deny: failure isExhaustion.
	self assert: #entry equals: (owned at: 1).
	self assert: 0 equals: n.
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionStepLimitTest >> testHandlersCleanupsAndDeferredBlocksInsideNeverRun [
	"No handler inside sees the abort — on: Error, on: TransactionFailure —, no ensure: or
	ifCurtailed: block inside runs (a cleanup could pass the limit), and the afterCommit:
	registrations are dropped: none of their checkpoints is ever passed."
	| handler cleanup deferred start failure |
	handler := self freshName: 'h3Handler'.
	cleanup := self freshName: 'h3Cleanup'.
	deferred := self freshName: 'h3Deferred'.
	start := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			Transaction afterCommit: [ Checkpoint reach: deferred ].
			[ [ Transaction stepLimit: 600 during: [
					[ [ [ true ] whileTrue: [ ] ] ifCurtailed: [ Checkpoint reach: cleanup ] ]
						ensure: [ Checkpoint reach: cleanup ] ] ]
				on: TransactionFailure do: [ :e | Checkpoint reach: handler ] ]
				on: Error do: [ :e | Checkpoint reach: handler ] ] ].
	self assert: failure isStepLimit.
	self assert: 0 equals: (self arrivalsAt: handler since: start).
	self assert: 0 equals: (self arrivalsAt: cleanup since: start).
	self assert: 0 equals: (self arrivalsAt: deferred since: start)
]

{ #category : #tests }
TransactionStepLimitTest >> testAFinishedLimitNoLongerApplies [
	"A limit applies while its block runs: after the block has answered — or been left by a
	non-local return — the transaction runs on far past the limit and commits."
	| answer |
	answer := Transaction atomic: [ | var sum first second |
		first := Transaction stepLimit: 100 during: [ 1 ].
		second := self leaveEarlyWith: 2.
		sum := 0.
		1 to: 5000 do: [ :i | sum := sum + 1 ].
		{ first. second. sum } ].
	self assert: #(1 2 5000) asArray equals: answer
]

{ #category : #tests }
TransactionStepLimitTest >> testAnInnerLimitCannotExtendAnOuterOne [
	"An inner limit only lowers: inside an outer limit of 2000 steps an inner limit of a million
	still ends at the outer one."
	| failure |
	failure := self failureOf: [
		Transaction atomic: [
			Transaction stepLimit: 2000 during: [
				Transaction stepLimit: 1000000 during: [ [ true ] whileTrue: [ ] ] ] ] ].
	self assert: failure isStepLimit
]

{ #category : #tests }
TransactionStepLimitTest >> testALimitReachedInsideAtomicNestedEndsTheWholeTransaction [
	"Exceeded inside an atomicNested: layer, the limit ends the whole transaction: no handler of
	the enclosing attempt sees it, and the enclosing attempt's writes are rolled back too."
	| owned failure |
	owned := Array with: #entry.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			[ Transaction stepLimit: 800 during: [
				Transaction atomicNested: [ [ true ] whileTrue: [ ] ] ] ]
				on: TransactionFailure do: [ :e | e return: #caughtInside ].
			#committed ] ].
	self assert: failure isStepLimit.
	self assert: #entry equals: (owned at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testTheRuleOfAWriteOnceBindingIsInsideTheLimit [
	"The rule is evaluated in the process that reads the binding first, in its transaction: one that never ends is
	ended by the limit, which leaves the binding as it was."
	| tries binding failure |
	tries := SharedStorage size: 1 initial: 0.
	binding := WriteOnce rule: [ (tries at: 1) = 0 ifTrue: [ [ true ] whileTrue: [ ] ]. #bound ].
	failure := self failureOf: [
		Transaction atomic: [ Transaction stepLimit: 2000 during: [ binding value ] ] ].
	self assert: failure isStepLimit.
	self deny: binding isBound.
	tries at: 1 put: 1.
	self assert: #bound equals: binding value
]

{ #category : #tests }
TransactionStepLimitTest >> testFlattenedAtomicSharesTheLimit [
	"A nested atomic: is flattened and runs under the enclosing limit."
	| failure |
	failure := self failureOf: [
		Transaction atomic: [
			Transaction stepLimit: 700 during: [
				Transaction atomic: [ [ true ] whileTrue: [ ] ] ] ] ].
	self assert: failure isStepLimit
]

{ #category : #tests }
TransactionStepLimitTest >> testACancellationAlreadyUnwindingWins [
	"A task parked inside a limited region is cancelled; the cancellation's unwinding runs an
	ensure: block inside the region that loops until the limit is reached. The cancellation wins
	(ADR-019 B.12, as B.6's retry): the transaction is rolled back, no TransactionFailure is
	delivered, and the task ends cancelled, its outer ensure: meeting the entry state."
	| parked never report task |
	parked := self freshName: 'h3Parked'.
	never := self freshName: 'h3Never'.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ [ Transaction atomic: [
				owned at: 1 put: #tentative.
				Transaction stepLimit: 5000 during: [
					[ Checkpoint reach: parked. Checkpoint await: never ]
						ensure: [ [ true ] whileTrue: [ owned at: 1 put: #cleaning ] ] ] ] ]
			on: TransactionFailure do: [ :e | report at: 1 put: e reason ] ]
			ensure: [ (report at: 1) isNil ifTrue: [ report at: 1 put: (owned at: 1) ] ] ].
	Checkpoint await: parked.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #entry equals: (report at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testALimitEndsACleanupThatNeverEnds [
	"The cleanup of an ensure: whose receiver ended normally masks a cancellation while it runs
	(ADR-003's notes of slice WS-EN), so nothing but the limit ends one that loops. The mask goes
	with the cleanup's frames: a request made afterwards is delivered."
	| after requested report task |
	after := self freshName: 'h3After'.
	requested := self freshName: 'h3Requested'.
	report := SharedStorage size: 2 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			Transaction stepLimit: 5000 during: [
				[ owned at: 1 put: #tentative ]
					ensure: [ [ true ] whileTrue: [ owned at: 1 put: #cleaning ] ] ] ] ]
			on: TransactionFailure do: [ :e | report at: 1 put: e reason. e return: nil ].
		report at: 2 put: (owned at: 1).
		Checkpoint reach: after.
		Checkpoint await: requested.
		Processor checkCancellation.
		report at: 2 put: #late ].
	Checkpoint await: after.
	task cancel.
	Checkpoint reach: requested.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #stepLimit equals: (report at: 1).
	self assert: #entry equals: (report at: 2)
]

{ #category : #tests }
TransactionStepLimitTest >> testACancellationThatWaitsForAnEndlessCleanupComesAfterTheLimit [
	"The request arrives while such a cleanup runs, which it cannot end. The limit ends the
	transaction, its failure is delivered, and the request, never accepted before, after it."
	| running requested report task |
	running := self freshName: 'h3Running'.
	requested := self freshName: 'h3Requested'.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			Transaction stepLimit: 5000 during: [
				[ owned at: 1 put: #tentative ] ensure: [
					Checkpoint reach: running.
					Checkpoint await: requested.
					[ true ] whileTrue: [ owned at: 1 put: #cleaning ] ] ] ] ]
			on: TransactionFailure do: [ :e | e return: nil ].
		Processor checkCancellation.
		report at: 1 put: #late ].
	Checkpoint await: running.
	task cancel.
	Checkpoint reach: requested.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (report at: 1) isNil
]

{ #category : #tests }
TransactionStepLimitTest >> testACancellationWhoseCleanupFailedWinsToo [
	"The cancellation's first cleanup fails, and the error runs the next one, which loops until the
	limit. That cleanup is still the cancellation's (ADR-003's notes of slice WS-CX): the
	transaction is rolled back, no TransactionFailure is delivered, and the task ends cancelled."
	| parked never report task |
	parked := self freshName: 'h3Parked'.
	never := self freshName: 'h3Never'.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			Transaction stepLimit: 20000 during: [
				[ [ Checkpoint reach: parked. Checkpoint await: never ]
					ensure: [ Error signal: 'inside' ] ]
					ensure: [ [ true ] whileTrue: [ owned at: 1 put: #cleaning ] ] ] ] ]
			on: Error, TransactionFailure do: [ :e | report at: 1 put: e class name. e return: nil ] ].
	Checkpoint await: parked.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: nil equals: (report at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testAFailureInACancellationsCleanupPassesTheLimit [
	"The handlers of a process end when its cancellation is accepted (§8.3; D219), those around a
	layer among them: the error that escapes the cleanup in the layer asks none of them. It leaves
	the transaction and its limit, whose steps nothing takes any more, and the task fails, its
	failure retaining the cancellation (§8.5, §8.9)."
	| parked never report task outcome |
	parked := self freshName: 'h3Parked'.
	never := self freshName: 'h3Never'.
	report := SharedStorage size: 2 initial: nil.
	task := Task execute: [
		[ Transaction atomic: [
			Transaction stepLimit: 50000 during: [
				[ Transaction atomicNested: [
					[ Checkpoint reach: parked. Checkpoint await: never ]
						ensure: [ Error signal: 'inside' ] ] ]
					on: Error do: [ :e | e return: nil ].
				[ true ] whileTrue: [ ] ] ] ]
			on: TransactionFailure do: [ :e | report at: 1 put: e reason. e return: nil ].
		Processor checkCancellation.
		report at: 2 put: #late ].
	Checkpoint await: parked.
	task cancel.
	outcome := task observation awaitOutcome.
	self deny: outcome isCancelled.
	self assert: outcome failureDescription retainsCancellation.
	self assert: nil equals: (report at: 1).
	self assert: nil equals: (report at: 2)
]

{ #category : #tests }
TransactionStepLimitTest >> testOutsideATransactionItSignalsTransactionEffectError [
	"Outside a transaction a step limit has no attempt to end: TransactionEffectError, and the
	block never runs; in an afterCommit: block, which runs after the commit, the same."
	| ran later |
	ran := SharedStorage size: 1 initial: 0.
	self
		should: [ Transaction stepLimit: 10 during: [ ran at: 1 put: 1 ] ]
		raise: TransactionEffectError.
	self assert: 0 equals: (ran at: 1).
	later := SharedStorage size: 1 initial: nil.
	Transaction atomic: [
		Transaction afterCommit: [
			later at: 1 put: ([ Transaction stepLimit: 10 during: [ 1 ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ]) ] ].
	self assert: #refused equals: (later at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testTheArgumentsAreChecked [
	"A count that is not a positive SmallInteger, or a block with arguments, signals
	InvalidArgument, inside a transaction and outside one."
	#(0 -1 1.5 nil #ten) do: [ :count |
		self should: [ Transaction stepLimit: count during: [ 1 ] ] raise: InvalidArgument.
		self
			should: [ Transaction atomic: [ Transaction stepLimit: count during: [ 1 ] ] ]
			raise: InvalidArgument ].
	self should: [ Transaction stepLimit: 10 during: [ :x | x ] ] raise: InvalidArgument.
	self
		should: [ Transaction atomic: [ Transaction stepLimit: 10 during: 3 ] ]
		raise: InvalidArgument
]

{ #category : #tests }
TransactionStepLimitTest >> testFamiliesAreRefusedInsideALimit [
	"While a limit is live, the operations that start family members — whose steps it would not
	count — are refused with TransactionEffectError before effect: parallelCollect:, parallelDo:
	(collectionRun), parallelReduce:initial: and parallelReduceFixed:initial: (reductionRun).
	Outside the region, in the same transaction, they run."
	| cell answer |
	cell := SharedStorage size: 1 initial: 0.
	answer := Transaction atomic: [ | refusals outside |
		refusals := Transaction stepLimit: 100000 during: [
			{ [ #(1 2) parallelCollect: [ :x | cell at: 1 put: x. x ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
			  [ #(1 2) parallelDo: [ :x | cell at: 1 put: x ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
			  [ #(1 2 3) parallelReduce: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ]
				on: TransactionEffectError do: [ :e | e return: #refused ].
			  [ #(1 2 3) parallelReduceFixed: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ]
				on: TransactionEffectError do: [ :e | e return: #refused ] } ].
		outside := #(1 2 3) parallelReduce: [ :a :b | a + b ] initial: 0.
		{ refusals. outside } ].
	self assert: #(#refused #refused #refused #refused) asArray equals: (answer at: 1).
	self assert: 6 equals: (answer at: 2).
	self assert: 0 equals: (cell at: 1)
]

{ #category : #tests }
TransactionStepLimitTest >> testInsideAMemberItIsRefused [
	"Inside a member of a transaction-compatible collection the message is refused with
	TransactionEffectError: a member's steps are not counted (ADR-T01 G item 3)."
	| answer |
	answer := Transaction atomic: [
		#(1 2) parallelCollect: [ :x |
			[ Transaction stepLimit: 10 during: [ x ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ] ] ].
	self assert: #(#refused #refused) asArray equals: answer
]

{ #category : #tests }
TransactionStepLimitTest >> testTheReasonAndTheTagAreNamed [
	"TransactionFailure lists #stepLimit among its reasons, and names the tag, a Symbol that names
	no class: no typed reconstruction is expected for it."
	self assert: (TransactionFailure reasons includes: #stepLimit).
	self assert: #StepLimitExceeded equals: TransactionFailure stepLimitTag.
	self deny: (Smalltalk includesKey: #StepLimitExceeded)
]
