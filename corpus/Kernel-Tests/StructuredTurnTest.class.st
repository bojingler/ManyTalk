"The kernel's tests of structured work inside actor turns (spec §14, §15.4–15.7; ADR-018 H;
WS-F3.6): a turn opens scopes and runs collections like any process — its process the owner, its
principal the issuer of grants over the regions the actor owns and of allocation leases into
them —, its structured children run with plain contexts plus their leases, a transfer collection
it runs delivers to the actor's domain, and closing an actor whose turn waits in a join settles
the turn's children before the actor terminates. The behaviours are StructuredTurnFixture actors;
the tests run under both executors (manytalk test and manytalk test --parallel)."
Class {
	#name : #StructuredTurnTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
StructuredTurnTest >> newLog [
	"A log for StructuredTurnFixture: cell 1 counts the entries that follow it."
	^ SharedStorage size: 16 initial: 0
]

{ #category : #support }
StructuredTurnTest >> entriesOf: aLog [
	"The logged entries, oldest first."
	^ (2 to: (aLog at: 1) + 1) collect: [ :i | aLog at: i ]
]

{ #category : #support }
StructuredTurnTest >> spawnOn: aLog named: aString [
	"A fixture actor logging into aLog; answers its ActorControl."
	^ Actor spawn: StructuredTurnFixture with: (ActorSpec build: [ :spec | spec name: aString; arguments: aLog ])
]

{ #category : #support }
StructuredTurnTest >> waitUntil: aBlock [
	"Yield until aBlock answers true (another worker or process makes progress meanwhile). A worker's
	thread can be off its processor for longer than many looks take, so after 20000 of them this
	sleeps between two, for up to five seconds."
	| deadline |
	1 to: 20000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 5000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
StructuredTurnTest >> isProcessNamed: aString waitingOn: aKind [
	"Whether a process named aString — a turn carries its actor's name — is parked on a wait of
	aKind (RuntimeDiagnostics processes)."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #tests }
StructuredTurnTest >> testATurnRunsAScopeAndACollection [
	"ADR-018 H: a turn opens a scope, forks and joins, and runs a parallel collection; the replies
	follow the structured work's settlement."
	| actor |
	actor := (self spawnOn: nil named: 'structuredTurn') reference.
	self assert: 42 equals: (actor request: #scopeSum) value.
	self assert: 385 equals: (actor request: #collectionSum) value
]

{ #category : #tests }
StructuredTurnTest >> testATurnLendsARegionOfItsActor [
	"ADR-018 H, B.4 (§14.2, §4.15): the turn's principal lends a range of an actor-owned Array to
	a child; the child's stores are validated against the actor's domain — a Symbol is stored, an
	Array of the child's own is BoundaryViolation —, a fork without a plan cannot capture the
	Array, and the turn reads the child's write after the join."
	| log actor reply |
	log := self newLog.
	actor := (self spawnOn: log named: 'lendingTurn') reference.
	reply := (actor request: #lendActorRegion) value.
	self assert: #fromTheChild equals: reply key.
	self assert: #BoundaryViolation equals: reply value.
	self assert: #(#BoundaryViolation) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
StructuredTurnTest >> testATurnGrantsAnAllocationLeaseIntoItsActorsRegion [
	"ADR-018 H, C (§4.21.2): the turn issues an allocation lease into a region its actor owns; the
	child's allocation under it is fresh storage of that region, which the turn reads once the
	child has settled."
	| actor |
	actor := (self spawnOn: nil named: 'growingTurn') reference.
	self assert: 7 equals: (actor request: #growActorRegion) value
]

{ #category : #tests }
StructuredTurnTest >> testATransferCollectionInATurnDeliversToTheActor [
	"ADR-018 H, F.5 (§11.9.1): the units of a transfer collection run by a turn are claimed into
	the actor's domain, whose turn writes into a root."
	| actor |
	actor := (self spawnOn: nil named: 'transferTurn') reference.
	self assert: 15 equals: (actor request: #transferSum) value
]

{ #category : #tests }
StructuredTurnTest >> testClosingAnActorWhoseTurnJoinsSettlesTheChildFirst [
	"ADR-018 H (§15.4, §15.7 step 6, §10.7): closing an actor whose turn is parked in a join
	requests the turn's cancellation; the join accepts it, propagates it and keeps waiting until
	the child has settled — its cleanup logged —, then the turn ends without running past the join
	and the actor terminates."
	| log flag control actor |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	control := self spawnOn: log named: 'joiningTurn'.
	actor := control reference.
	actor send: #joinUntilClosed: with: flag.
	self waitUntil: [ (flag at: 1) = 1 and: [ self isProcessNamed: 'joiningTurn' waitingOn: #scope ] ].
	control close.
	self waitUntil: [ actor isTerminated ].
	self assert: #(#joining #childCleanup) asArray equals: (self entriesOf: log) asArray
]
