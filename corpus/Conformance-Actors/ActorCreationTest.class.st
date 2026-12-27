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

Without an identifier of its own (§15.12.1, §15.1, §4.15.6; ADR-017's amendment to E.1): the creation
reads its ActorSpec once, with the creator's authority, and what it has judged is what the actor gets.
A spec need not be completed for that, and one that is not may change meanwhile.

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

{ #category : #tasks }
ActorCreationTest class >> specNamed: aString reporter: aReporter arguments: anObject [
	"A specification that is not completed: ordinary storage of the running process."
	^ ActorSpec basicNew
		setName: aString capacity: nil admission: nil pool: nil priority: nil reporter: aReporter arguments: anObject;
		yourself
]

{ #category : #tasks }
ActorCreationTest class >> outcomeOfCreatingFrom: aSpec [
	"The reference of a new actor, or the name of the error."
	^ [ (Actor spawn: ConformanceActorProbe with: aSpec) reference ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tasks }
ActorCreationTest class >> creationsWhileLending: anIndex of: aSpec holding: anObject asked: anInteger [
	"Lend the slot anIndex of aSpec, fresh storage of the running child, to a child of its own, which puts
	41, an Array of its own and anObject there in turn. Create from aSpec anInteger times meanwhile.
	Answers what came of it, and first what came of the borrower's own attempt: it may read that one slot
	alone."
	| lent flag |
	lent := (AllocationDomain defaultLease temporarySlotsOf: aSpec indices: (Array with: anIndex)) first.
	flag := SharedStorage size: 2 initial: 0.
	^ TaskScope run: [ :scope | | borrower outcomes |
		borrower := scope
			fork: [ | mine |
				mine := Array with: 41.
				flag at: 1 put: 1.
				[ (flag at: 2) = 0 ] whileTrue: [
					aSpec instVarAt: anIndex put: 41.
					aSpec instVarAt: anIndex put: mine.
					aSpec instVarAt: anIndex put: anObject ].
				ActorCreationTest outcomeOfCreatingFrom: aSpec ]
			under: (BorrowRequest exclusive: lent).
		[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ].
		outcomes := ((1 to: anInteger) collect: [ :i | self outcomeOfCreatingFrom: aSpec ]) asArray.
		flag at: 2 put: 1.
		scope join.
		(Array with: borrower value) , outcomes ]
]

{ #category : #tests }
ActorCreationTest >> testALentFieldOfASpecificationIsNotRead [
	"Its name and its arguments, one after the other. The spec names its reporter, so that Actor
	spawn:with: hands it to the runtime as it is, and that slot is not lent. After the return the same spec
	creates an actor."
	| log name answers actor |
	log := self newLog.
	name := 'lentField'.
	answers := TaskScope run: [ :scope | | creator |
		creator := scope fork: [ | tests spec ofName ofArguments |
			tests := ActorCreationTest.
			spec := tests specNamed: name reporter: Actor defaultReporter arguments: log.
			ofName := tests creationsWhileLending: 1 of: spec holding: name asked: 50.
			ofArguments := tests creationsWhileLending: 7 of: spec holding: log asked: 50.
			{ ofName asReadOnlyCopy. ofArguments asReadOnlyCopy. tests outcomeOfCreatingFrom: spec } asReadOnlyCopy ].
		scope join.
		creator value ].
	1 to: 2 do: [ :field | | outcomes |
		outcomes := answers at: field.
		self assert: 51 equals: outcomes size.
		self assert: #OwnershipError equals: (outcomes at: 1).
		2 to: 51 do: [ :i | self assert: #AccessSuspended equals: (outcomes at: i) ] ].
	actor := answers at: 3.
	self assert: name equals: actor name.
	actor send: #note: with: #created.
	self settle: actor.
	self assert: #(#created) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorCreationTest >> testASpecificationThatIsNotCompletedCreatesAnActor [
	"With a reporter, and without one."
	{ Actor defaultReporter. nil } do: [ :reporter | | log actor |
		log := self newLog.
		actor := self class outcomeOfCreatingFrom: (self class specNamed: 'raw' reporter: reporter arguments: log).
		self assert: 'raw' equals: actor name.
		actor send: #note: with: #created.
		self settle: actor.
		self assert: #(#created) asArray equals: (self entriesOf: log) ]
]
