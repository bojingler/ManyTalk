"Actor creation (spec §15.12, §13.3; ADR-017 E.1). Actor spawn:with: is ManyTalk's creation by
construction: the behaviour class names the initializer, its method newActorBehaviour:, the
ActorSpec carries its argument, and the result of the method is the receiver of the turns.

- F-34.3-577 ('actor creation by construction'): the initializer runs as the actor's first turn, in
  a process of its own with turn authority; the script holds it while it runs and again at its end,
  and the messages accepted meanwhile start only after it, in acceptance order.
- F-34.3-581 ('actor creation inside a transaction signaling TransactionEffectError before
  effect'): no actor, no record, no initializer, whether the transaction handles the refusal and
  commits or aborts with it.
- F-34.3-583 ('an actor outliving its creator'): the creating process ends, fails or is cancelled
  while the script holds the initialization at its start; the initialization runs all the same and
  the actor serves.

Both executors run every test."
Class {
	#name : #ActorCreationTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #tasks }
ActorCreationTest class >> create: aString log: aLog reportTo: aCell [
	"The creator of F-34.3-583 (role creator583): spawn the actor and leave its reference in aCell."
	Processor activeProcess name: 'creator583'.
	aCell at: 1 put: (ConformanceCreationProbe spawnNamed: aString log: aLog)
]

{ #category : #support }
ActorCreationTest >> creatorOf: aString log: aLog endingWith: anEnding leaves: aCell [
	"A task that creates the actor and ends as anEnding says: #return, #fail or #wait, for a
	future that only aCell's second cell completes, until it is cancelled."
	| tests |
	tests := self class.
	^ Task execute: [
		tests create: aString log: aLog reportTo: aCell.
		anEnding == #fail ifTrue: [ Error signal: 'the creator failed' ].
		anEnding == #wait ifTrue: [ [ [ (aCell at: 2) isNil ] whileTrue: [ Processor yield ]. #released ] future value ].
		#returned ]
]

{ #category : #support }
ActorCreationTest >> assertActorOutlivesACreatorEndingWith: anEnding named: aString endedBy: aBlock [
	"The script holds the actor's first turn at its start until the creator has ended: aBlock ends
	the creator's task and asserts its outcome. The actor accepts, its initialization is still its
	active turn and has run nothing; released, it runs, and the actor serves a request."
	| log cell script |
	log := self newLog.
	cell := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #creatorEndsFirst.
	script checkpoint: #actorTurnStarted for: aString occurrence: 1.
	script checkpoint: #creatorEnded583.
	script order: #creatorEnded583 before: #actorTurnStarted.
	self runSchedule: script during: [ | creator actor |
		creator := self creatorOf: aString log: log endingWith: anEnding leaves: cell.
		self waitUntil: [ self isProcessNamed: aString waitingOn: #checkpoint ].
		aBlock value: creator.
		self waitUntil: [ (self rowOfProcessNamed: 'creator583') isNil ].
		self yieldAWhile.
		actor := cell at: 1.
		self assert: #accepting equals: actor state.
		self assertActor: actor active: (self pidOf: aString) queued: 0.
		self assert: (self entriesOf: log) isEmpty.
		Checkpoint reach: #creatorEnded583.
		self assert: actor == (actor request: #note: with: #served) value ].
	cell at: 2 put: #released.
	self assert: #accepting equals: (cell at: 1) state.
	self assert: 8 equals: (self entriesOf: log) size.
	self assert: #(#initialized #served) asArray equals: ((self entriesOf: log) copyFrom: 7 to: 8)
]

{ #category : #tests }
ActorCreationTest >> testTheInitializerIsTheFirstTurnAndMessagesWaitBehindIt [
	<conforms: 'F-34.3-577'>
	| log script |
	"§15.12.3: the actor's reference is usable from the creation on. While the initializer runs, one
	message is sent by the test, one by another process and one as a request, in this order; they stay
	queued behind the initialization, the active turn, also while it stands at its end. Then they
	start in acceptance order, each in a process that is not the initializer's, and find the storage
	it built: actor-owned, as only turn authority lets it be. The initializer saw its own actor and
	nothing of the spawner's process-local value and binding."
	log := self newLog.
	script := ScheduleScript named: #messagesWaitBehindTheInitializer.
	script checkpoint: #initializerRunning.
	script checkpoint: #messagesAccepted577.
	script checkpoint: #actorTurnEnded for: 'creation577 initializing'.
	script checkpoint: #endInspected577.
	script order: #messagesAccepted577 before: #initializerRunning.
	script order: #endInspected577 before: #actorTurnEnded.
	self runSchedule: script during: [ | actor initializing third entries |
		actor := ConformanceCreationProbe withSpawnersState: [ ConformanceCreationProbe spawnNamed: 'creation577' log: log ].
		self waitUntil: [ self isProcessNamed: 'creation577 initializing' waitingOn: #checkpoint ].
		initializing := self pidOf: 'creation577 initializing'.
		self assert: 0 equals: ((self rowOf: actor) at: 7).
		actor send: #note: with: #first.
		[ actor send: #note: with: #second. #sent ] future value.
		third := actor request: #noteAndAnswerProcess: with: #third.
		self yieldAWhile.
		self assertActor: actor active: initializing queued: 3.
		self assert: 6 equals: (self entriesOf: log) size.
		Checkpoint reach: #messagesAccepted577.
		self waitUntil: [ (self entriesOf: log) includes: #initialized ].
		self waitUntil: [ self isProcessNamed: 'creation577 initializing' waitingOn: #checkpoint ].
		self yieldAWhile.
		self assertActor: actor active: initializing queued: 3.
		self assert: #initialized equals: (self entriesOf: log) last.
		Checkpoint reach: #endInspected577.
		entries := self entriesOf: log.
		self deny: (entries at: 2) == third value.
		self assert: ((entries at: 2) isKindOf: Process).
		self deny: (entries at: 2) == Processor activeProcess.
		self assert: (entries at: 3) == actor.
		self assert: (entries at: 4) == actor.
		self assert: 2 equals: (actor request: #addToKept: with: #laterTurn) value ].
	self assert: #initializing equals: (self entriesOf: log) first.
	self
		assert: #(#default #unbound #initialized #first #second #third) asArray
		equals: ((self entriesOf: log) copyFrom: 5 to: 10)
]

{ #category : #tests }
ActorCreationTest >> testCreationInsideATransactionHasNoEffect [
	<conforms: 'F-34.3-581'>
	| log cell before refusal |
	"§15.12.2, §16.6: the creation is refused before anything of the actor exists. The transaction
	may handle the refusal and commit; where it does not, it aborts with it."
	log := self newLog.
	cell := SharedStorage size: 1 initial: 0.
	before := self quiescentLedgerCounts.
	refusal := Transaction atomic: [
		cell at: 1 put: 1.
		[ ConformanceCreationProbe spawnNamed: 'creation581' log: log. #created ]
			on: TransactionEffectError
			do: [ :e | e return: #refused ] ].
	self assert: #refused equals: refusal.
	self assert: 1 equals: (cell at: 1).
	self
		should: [ Transaction atomic: [
			cell at: 1 put: 2.
			ConformanceCreationProbe spawnNamed: 'creation581' log: log ] ]
		raise: TransactionEffectError.
	self assert: 1 equals: (cell at: 1).
	self assert: before equals: self quiescentLedgerCounts.
	self deny: (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = 'creation581' ]).
	self assert: (self entriesOf: log) isEmpty
]

{ #category : #tests }
ActorCreationTest >> testAnActorOutlivesACreatorThatEnds [
	<conforms: 'F-34.3-583'>
	"§15.12.2, §9.1: the creator returned, or failed, before the initialization ran."
	self
		assertActorOutlivesACreatorEndingWith: #return
		named: 'outlives583returned'
		endedBy: [ :creator | self assert: #returned equals: creator value ].
	self
		assertActorOutlivesACreatorEndingWith: #fail
		named: 'outlives583failed'
		endedBy: [ :creator | self assert: creator awaitOutcome isFailed ]
]

{ #category : #tests }
ActorCreationTest >> testAnActorOutlivesACancelledCreator [
	<conforms: 'F-34.3-583'>
	"§15.12.2: cancellation of the creating process after the acceptance of the creation withdraws
	nothing of it."
	self
		assertActorOutlivesACreatorEndingWith: #wait
		named: 'outlives583cancelled'
		endedBy: [ :creator |
			self waitUntil: [ self isProcessNamed: 'creator583' waitingOn: #future ].
			creator cancel.
			self assert: creator awaitOutcome isCancelled ]
]
