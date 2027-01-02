"The creation of an actor that answers a handle for its initialization (spec §15.12): by transfer, where the root of a unit is the receiver of the
actor's turns, and by construction, where an initializer makes one in the first turn.

- F-34.3-578, F-34.3-589, F-34.3-844: by transfer.
- F-34.3-268, F-34.3-565, F-34.3-579: what refuses a creation, and that nothing has changed then. F-34.3-590 and X-27.6.10-09, a lack of resources, are in
  ConformanceExhaustionTest.
- F-34.3-580: an initializer that fails.
- F-34.3-584 to F-34.3-588: an actor that is terminated while it starts. The orders that a run produces differ, so each test has all of them."
Class {
	#name : #ConformanceActorCreationTest,
	#superclass : #TestCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ConformanceActorCreationTest >> nameOf: aBlock [
	"The name of the exception that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceActorCreationTest >> waitUntil: aBlock [
	| deadline |
	deadline := SystemClock monotonicMillis + 30000.
	[ aBlock value ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ self fail: 'the awaited condition never held' ].
		Processor yield ]
]

{ #category : #support }
ConformanceActorCreationTest >> isListed: aString [
	"Whether there is an actor of that name."
	^ RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = aString ]
]

{ #category : #support }
ConformanceActorCreationTest >> newName [
	^ 'created', (Array new: 1) identityHash printString
]

{ #category : #support }
ConformanceActorCreationTest >> partsWith: aBlock [
	"A region, the root that aBlock makes there, its unit, and an argument for it."
	| region root unit |
	region := OwnedRegion create.
	root := region allocateDuring: aBlock.
	unit := TransferUnit define: region.
	^ { region. root. unit. TransferArgument root: root unit: unit }
]

{ #category : #support }
ConformanceActorCreationTest >> assertStill: parts [
	"The unit is sealed and mine, and its argument can be used."
	self assert: #prepared equals: (parts at: 4) state.
	self assert: (parts at: 1) unit == (parts at: 3).
	self assert: (parts at: 4) root == (parts at: 2)
]

{ #category : #support }
ConformanceActorCreationTest >> assertTerminated: anActorReference [
	"It has ended, and refuses what comes now."
	self waitUntil: [ anActorReference state == #terminated ].
	self assert: #ActorUnavailable equals: (self nameOf: [ anActorReference send: #note: with: 0 ])
]

{ #category : #'tests - by transfer' }
ConformanceActorCreationTest >> testAnActorFromAUnit [
	<conforms: 'F-34.3-578'>
	| cell parts creation reference |
	cell := ConformanceCreatedActor newCell.
	parts := self partsWith: [ ConformanceCreatedActor on: cell ].
	creation := Actor createFrom: (parts at: 4).
	reference := creation reference.
	self assert: creation initialization isCompleted.
	self assert: creation initialization value == reference.
	self assert: creation control reference == reference.
	self assert: #accepting equals: reference state.
	self assert: #accepted equals: (parts at: 4) state.
	{ [ (parts at: 2) note: 1 ]. [ (parts at: 3) unseal ]. [ (parts at: 1) unit ]. [ (parts at: 4) root ] }
		doWithIndex: [ :use :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: use) ].
	self assert: 1 equals: (reference request: #note: with: #first) value.
	self assert: #(true false #member) equals: (reference request: #dissolveMyUnit) value.
	self assert: 2 equals: (reference request: #note: with: #second) value.
	self assert: 0 equals: (cell at: 2)
]

{ #category : #'tests - by transfer' }
ConformanceActorCreationTest >> testAnActorFromAUnitThatIsTerminatedAtOnce [
	<conforms: 'F-34.3-589'>
	| cell creation |
	cell := ConformanceCreatedActor newCell.
	creation := Actor createFrom: ((self partsWith: [ ConformanceCreatedActor on: cell ]) at: 4).
	creation control terminate.
	self assertTerminated: creation reference.
	self assert: creation initialization isCompleted.
	self assert: creation initialization value == creation reference.
	self assert: 0 equals: (cell at: 1)
]

{ #category : #'tests - by transfer' }
ConformanceActorCreationTest >> testAUnitWithAValueForItsRoot [
	"The root need not lie in the unit (§15.11.2)."
	| region creation |
	region := OwnedRegion create.
	creation := Actor createFrom: (TransferArgument root: #receiver unit: (TransferUnit define: region)) spec: (ActorSpec named: 'aValue').
	self assert: 8 equals: (creation reference request: #size) value.
	self assert: #OwnershipError equals: (self nameOf: [ region unit ])
]

{ #category : #support }
ConformanceActorCreationTest class >> weakToWhatTheIdleActorHolds: aString reportingTo: anActorReference [
	"An actor of that name, which has never run a turn, holds an object of a shared region. Nobody holds anything of the actor."
	| shared object region root |
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array with: 3 ].
	region := OwnedRegion create.
	root := region allocateDuring: [ OrderedCollection with: object ].
	Actor
		createFrom: (TransferArgument root: root unit: (TransferUnit define: region))
		spec: (ActorSpec name: aString capacity: nil admission: nil pool: nil priority: nil reporter: anActorReference arguments: nil).
	^ WeakArray with: object
]

{ #category : #'tests - by transfer' }
ConformanceActorCreationTest >> testAnIdleActorThatNobodyReaches [
	<conforms: 'F-34.3-844'>
	| cell reporter name weak |
	cell := ConformanceCreatedActor newCell.
	reporter := (Actor createWith: ConformanceCreatedActor plain arguments: { cell }) reference.
	name := self newName.
	weak := RuntimeDiagnostics withoutLevelZeroDo: [ self class weakToWhatTheIdleActorHolds: name reportingTo: reporter ].
	self waitUntil: [ RuntimeDiagnostics collectGarbage. (self isListed: name) not ].
	RuntimeDiagnostics collectGarbage.
	self assert: (weak at: 1) isNil.
	"Nothing has been reported: mine is the first message."
	self assert: 1 equals: (reporter request: #note: with: #mine) value
]

{ #category : #'tests - refused' }
ConformanceActorCreationTest >> testAnArgumentThatHasBeenAccepted [
	<conforms: 'F-34.3-565'>
	"As what the actor starts from, and among the arguments of an initializer."
	| parts name taker |
	name := self newName.
	taker := (Actor spawn: OrderedCollection) reference.
	parts := self partsWith: [ Array with: 1 ].
	taker send: #add: with: (parts at: 4).
	self assert: #TransferStateError equals: (self nameOf: [ Actor createFrom: (parts at: 4) spec: (ActorSpec named: name) ]).
	self
		assert: #TransferStateError
		equals: (self nameOf: [ Actor createWith: ConformanceCreatedActor waiting arguments: { 1. parts at: 4 } spec: (ActorSpec named: name) ]).
	self assert: #accepted equals: (parts at: 4) state.
	self deny: (self isListed: name)
]

{ #category : #'tests - refused' }
ConformanceActorCreationTest >> testARootThatBelongsToAnExecution [
	<conforms: 'F-34.3-268'>
	"No transfer argument has such a root, so the refusal comes before there is a creation. The unit stays as it is, and so does an argument for it."
	| parts name |
	name := self newName.
	parts := self partsWith: [ Array with: 1 ].
	{ [ 3 ]. thisContext. Error new } do: [ :root |
		self
			assert: #BoundaryViolation
			equals: (self nameOf: [ Actor createFrom: (TransferArgument root: root unit: (parts at: 3)) spec: (ActorSpec named: name) ]) ].
	self deny: (self isListed: name).
	self assertStill: parts.
	Actor createFrom: (parts at: 4)
]

{ #category : #'tests - refused' }
ConformanceActorCreationTest >> testWhatMayNotCross [
	<conforms: 'F-34.3-579'>
	"An inadmissible argument, an ordinary block for an initializer, and a unit that refers to what is mine; each beside a unit that could go."
	| cell sound spoilt name |
	cell := ConformanceCreatedActor newCell.
	name := self newName.
	sound := self partsWith: [ Array with: 1 ].
	spoilt := self partsWith: [ Array new: 1 ].
	(spoilt at: 2) at: 1 put: OrderedCollection new.
	{ [ Actor createWith: ConformanceCreatedActor waiting arguments: { OrderedCollection new. sound at: 4 } spec: (ActorSpec named: name) ].
		[ Actor createWith: [ :one :two | one ] arguments: { cell. sound at: 4 } spec: (ActorSpec named: name) ].
		[ Actor createWith: ConformanceCreatedActor waiting arguments: { sound at: 4. spoilt at: 4 } spec: (ActorSpec named: name) ].
		[ Actor createFrom: (spoilt at: 4) spec: (ActorSpec named: name) ] }
			doWithIndex: [ :create :i | self assert: i -> #BoundaryViolation equals: i -> (self nameOf: create) ].
	self deny: (self isListed: name).
	self assertStill: sound.
	self assertStill: spoilt.
	self assert: 0 equals: (cell at: 2)
]

{ #category : #'tests - refused' }
ConformanceActorCreationTest >> testATransferResultInItsPlace [
	<conforms: 'F-34.3-912'>
	"Also within a value among the arguments. The text names what to write."
	| parts result told |
	parts := self partsWith: [ Array with: 1 ].
	result := TransferResult root: (parts at: 2) unit: (parts at: 3).
	self assert: #BoundaryViolation equals: (self nameOf: [ Actor createWith: ConformanceCreatedActor plain arguments: { { result } asReadOnlyCopy } ]).
	told := [ Actor createFrom: result. '' ] on: BoundaryViolation do: [ :e | e return: e messageText ].
	self assert: (told includesSubstring: 'TransferArgument root:').
	self assertStill: parts.
	Actor createFrom: (parts at: 4)
]

{ #category : #'tests - refused' }
ConformanceActorCreationTest >> testWhatIsNoRequest [
	| spec |
	spec := ActorSpec name: nil capacity: nil admission: nil pool: nil priority: nil reporter: nil arguments: 3.
	{ [ Actor createFrom: 3 ]. [ Actor createFrom: nil ]. [ Actor createWith: 3 arguments: { } ]. [ Actor createWith: [ 3 ] asSafeCallable arguments: 3 ].
		[ Actor createWith: [ 3 ] asSafeCallable arguments: { 1 } ]. [ Actor createWith: [ 3 ] asSafeCallable arguments: { } spec: spec ].
		[ Actor createWith: [ 3 ] asSafeCallable arguments: { } spec: 3 ] }
			doWithIndex: [ :create :i | self assert: i -> #InvalidArgument equals: i -> (self nameOf: create) ].
	self assert: #TransactionEffectError equals: (self nameOf: [ Transaction atomic: [ Actor createWith: [ 3 ] asSafeCallable arguments: { } ] ])
]

{ #category : #'tests - by construction' }
ConformanceActorCreationTest >> testAnActorFromAnInitializer [
	"Messages that come before the first turn has ended wait behind it. A unit among the arguments is the actor's from the creation."
	| cell parts creation early |
	cell := ConformanceCreatedActor newCell.
	parts := self partsWith: [ Array with: 1 ].
	creation := Actor
		createWith: [ :a :argument | [ (a at: 3) = 1 ] whileFalse: [ Processor yield ]. argument root at: 1 put: (ConformanceCreatedActor on: a). argument root at: 1 ] asSafeCallable
		arguments: { cell. parts at: 4 }.
	early := creation reference request: #note: with: #early.
	self assert: #OwnershipError equals: (self nameOf: [ (parts at: 2) at: 1 ]).
	self deny: creation initialization isCompleted.
	self assert: 0 equals: (cell at: 1).
	cell at: 3 put: 1.
	self assert: creation initialization value == creation reference.
	self assert: 1 equals: early value
]

{ #category : #'tests - by construction' }
ConformanceActorCreationTest >> testAnActorOfAnEvaluation [
	"§13.3: every turn has the writer of the evaluation that has created the actor, in all three ways alike; and nobody's otherwise."
	| cell make |
	cell := ConformanceCreatedActor newCell.
	make := [
		{ (Actor createFrom: ((self partsWith: [ ConformanceCreatedActor on: cell ]) at: 4)) reference.
			(Actor createWith: ConformanceCreatedActor plain arguments: { cell }) reference } ].
	(ChangeJournal writer: 'evaluation in workspace 7' during: make) doWithIndex: [ :actor :i |
		self assert: i -> 'evaluation in workspace 7' equals: i -> ((actor request: #writerOfMyTurn) value at: 1).
		self assert: i -> 'evaluation in workspace 7' equals: i -> ((actor request: #writerOfMyTurn) value at: 2) ].
	(ChangeJournal writer: 'browser session 7' during: make) doWithIndex: [ :actor :i |
		self assert: i -> nil equals: i -> ((actor request: #writerOfMyTurn) value at: 1) ]
]

{ #category : #'tests - by construction' }
ConformanceActorCreationTest >> testAnInitializerThatFails [
	<conforms: 'F-34.3-580'>
	| cell parts creation request |
	cell := ConformanceCreatedActor newCell.
	parts := self partsWith: [ Array with: 1 ].
	creation := Actor createWith: ConformanceCreatedActor failingOnceTold arguments: { cell. parts at: 4 }.
	request := creation reference request: #note: with: #early.
	cell at: 3 put: 1.
	self assert: creation initialization awaitOutcome isFailed.
	self assert: #Error equals: creation initialization awaitOutcome failureDescription tag.
	self assert: #ActorTerminated equals: request awaitOutcome failureDescription tag.
	self assertTerminated: creation reference.
	self assert: 0 equals: (cell at: 1).
	self assert: #OwnershipError equals: (self nameOf: [ (parts at: 2) at: 1 ]).
	self assert: #accepted equals: (parts at: 4) state
]

{ #category : #'tests - by construction' }
ConformanceActorCreationTest >> testAReceiverThatIsNone [
	"§15.12.3: what belongs to an execution is no receiver, also within a value. Data for repeated sharing is one."
	{ [ [ 3 ] ] asSafeCallable. [ Error new ] asSafeCallable. [ thisContext ] asSafeCallable. [ { [ 3 ] } asReadOnlyCopy ] asSafeCallable.
		[ { Error new } asReadOnlyCopy ] asSafeCallable }
			doWithIndex: [ :initializer :i |
				| creation |
				creation := Actor createWith: initializer arguments: { }.
				self assert: i -> #BoundaryViolation equals: i -> creation initialization awaitOutcome failureDescription tag.
				self assertTerminated: creation reference ].
	self assert: 3 equals: ((Actor createWith: [ 'abc' ] asSafeCallable arguments: { }) reference request: #size) value
]

{ #category : #support }
ConformanceActorCreationTest >> terminate: aCreation after: anInteger with: aRequest [
	"After so many looks at the processor. Answers the outcome of the initialization."
	anInteger timesRepeat: [ Processor yield ].
	aCreation control terminate.
	self assertTerminated: aCreation reference.
	self assert: #ActorTerminated equals: aRequest awaitOutcome failureDescription tag.
	^ aCreation initialization awaitOutcome
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testTerminatedBeforeOrInAWait [
	<conforms: 'F-34.3-584'>
	0 to: 24 do: [ :i |
		| cell parts creation outcome begun |
		cell := ConformanceCreatedActor newCell.
		parts := self partsWith: [ Array with: 1 ].
		creation := Actor createWith: ConformanceCreatedActor waiting arguments: { cell. parts at: 4 }.
		outcome := self terminate: creation after: i \\ 5 with: (creation reference request: #note: with: 1).
		begun := cell at: 2.
		self assert: i -> true equals: i -> outcome isCancelled.
		self assert: 0 equals: (cell at: 1).
		self assert: #OwnershipError equals: (self nameOf: [ (parts at: 2) at: 1 ]).
		5 timesRepeat: [ Processor yield ].
		self assert: begun equals: (cell at: 2) ]
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testTerminatedWithoutACancellationPoint [
	<conforms: 'F-34.3-585'>
	"In whichever order it comes: the turn of the request may have begun before the termination is accepted, once the initializer has returned. The
	request settles then as that turn ends, with its value or cancelled like any active one (§15.7)."
	0 to: 24 do: [ :i |
		| cell creation outcome request |
		cell := ConformanceCreatedActor newCell.
		creation := Actor createWith: ConformanceCreatedActor plain arguments: { cell }.
		request := creation reference request: #note: with: 1.
		creation control terminate.
		i \\ 5 timesRepeat: [ Processor yield ].
		outcome := creation initialization awaitOutcome.
		self assertTerminated: creation reference.
		self assert: i -> true equals: i -> (outcome isCancelled or: [ outcome isCompleted and: [ creation initialization value == creation reference ] ]).
		request awaitOutcome isFailed
			ifTrue: [
				self assert: 0 equals: (cell at: 1).
				self assert: #ActorTerminated equals: request awaitOutcome failureDescription tag ]
			ifFalse: [
				self assert: i -> true equals: i -> outcome isCompleted.
				request awaitOutcome isCompleted
					ifTrue: [ self assert: { 1. 1 } equals: { request value. cell at: 1 } ]
					ifFalse: [ self assert: request awaitOutcome isCancelled ] ] ]
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testTerminatedWhileItsFirstMessageRuns [
	<conforms: 'F-34.3-585'>
	"The order that the test above meets by chance, made certain: the turn of the first request runs as the termination is accepted, and goes on. Its
	request is open until it ends, and doesn't fail. The one behind it never starts, and a later send is refused at once."
	| cell creation reference running waiting |
	cell := ConformanceCreatedActor newCell.
	creation := Actor createWith: ConformanceCreatedActor plain arguments: { cell }.
	reference := creation reference.
	running := reference request: #noteInACleanup: with: 1.
	waiting := reference request: #note: with: 2.
	self waitUntil: [ (cell at: 1) = 1 ].
	creation control terminate.
	self assert: #ActorUnavailable equals: (self nameOf: [ reference send: #note: with: 3 ]).
	self assert: creation initialization value == reference.
	self assert: #ActorTerminated equals: waiting awaitOutcome failureDescription tag.
	10 timesRepeat: [ Processor yield ].
	self assert: running observation isPending.
	self deny: reference state == #terminated.
	cell at: 3 put: 1.
	self deny: running awaitOutcome isFailed.
	self assertTerminated: reference.
	self assert: 1 equals: (cell at: 1)
]

{ #category : #support }
ConformanceActorCreationTest >> outcomeOf: aSafeCallable [
	"Terminate the actor once its initializer has begun, and let the initializer go on then. Answers the creation."
	| cell creation request |
	cell := ConformanceCreatedActor newCell.
	creation := Actor createWith: aSafeCallable arguments: { cell }.
	request := creation reference request: #note: with: 1.
	self waitUntil: [ (cell at: 2) = 1 ].
	creation control terminate.
	10 timesRepeat: [ Processor yield ].
	cell at: 3 put: 1.
	creation initialization awaitOutcome.
	self assertTerminated: creation reference.
	self assert: #ActorTerminated equals: request awaitOutcome failureDescription tag.
	self assert: 0 equals: (cell at: 1).
	^ creation
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testTerminatedInACleanup [
	<conforms: 'F-34.3-586'>
	"The cleanup isn't ended by the request. What the handle answers depends on whether a cancellation point comes after it."
	5 timesRepeat: [
		| creation outcome |
		creation := self outcomeOf: ConformanceCreatedActor inACleanup.
		outcome := creation initialization awaitOutcome.
		self assert: (outcome isCancelled or: [ outcome isCompleted and: [ creation initialization value == creation reference ] ]) ]
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testACleanupThatFails [
	<conforms: 'F-34.3-587'>
	self assert: #Error equals: (self outcomeOf: ConformanceCreatedActor inACleanupThatFails) initialization awaitOutcome failureDescription tag
]

{ #category : #'tests - terminated' }
ConformanceActorCreationTest >> testACleanupOfTheCancellationThatFails [
	<conforms: 'F-34.3-588'>
	self
		assert: #Error
		equals: (self outcomeOf: ConformanceCreatedActor waitingWithACleanupThatFails) initialization awaitOutcome failureDescription tag
]

{ #category : #'tests - by construction' }
ConformanceActorCreationTest >> testAReporterHearsOfEveryFailedStart [
	"§15.12.1, §15.4: the reporter is part of the request. It is told of an exception and of a receiver that is none, whether or not anybody asks the
	handle. A start that is cancelled is no failure. What the Transcript shows is in the binary's tests (run.rs)."
	| tests log reporter |
	tests := ActorTest new.
	log := tests newLog.
	reporter := tests recorderOn: log named: 'reporter'.
	{ [ 1 / 0 ] asSafeCallable. [ [ 3 ] ] asSafeCallable } do: [ :initializer |
		| creation |
		creation := Actor createWith: initializer arguments: { } spec: (ActorSpec reporter: reporter).
		self waitUntil: [ creation reference state == #terminated ] ].
	(Actor createWith: [ SystemClock sleepMillis: 3600000 ] asSafeCallable arguments: { } spec: (ActorSpec reporter: reporter)) control terminate.
	(reporter request: #yourself) value.
	self
		assert: #(#failed #initialization #failed #initialization) asArray
		equals: (tests entriesOf: log) asArray
]
