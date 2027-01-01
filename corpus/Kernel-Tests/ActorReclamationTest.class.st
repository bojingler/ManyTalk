"Freeing actor records (ADR-017 amendment 'M4 slice 0', decision D17; spec §15.7–15.8): a
terminated actor's record is reclaimed once nothing in the runtime refers to it any more — no
turn, no queued or unsettled message, no waiting sender — and the actor table reuses its slot for
a later actor under a new generation. These tests check what a program can observe: far more
actors than the table's capacity spawn and close in one session; the reference of a reclaimed
actor keeps its identity and its name, answers #terminated and refuses every message before
acceptance, and its control answers as for any terminated actor; a retained alias into a unit
the reclaimed actor received still faults, and the actor spawned after it gains nothing of it;
RuntimeDiagnostics actors stops listing a reclaimed actor and actorCounts counts it; the image
carries the reference of an actor the build reclaimed (ActorTestRecorder retired), which every
session finds terminated. The ledger, the authority tables and the executor check the same rules
in Rust (mt-ledger, mt-authority, mt-interp's executor tests). A test waits for a reclamation by
polling isTerminated and then the snapshot: the snapshot lists the actors that exist, a few.

Since slice WS-W2.3 (ADR-023 D.4) a collection also reclaims an idle actor nothing reaches: its
record — accepting, past its init turn, idle, held by no message or endpoint — is traced as an
ephemeron root, its reference the key and its behaviour, name, reporter and environment the value
part, so once nothing but the actor's own state reaches the reference the collection passes the
actor to #terminated with nothing to drain and frees its record, as if it had been closed; a weak
structure that held the reference is cleared in the same collection. The legs here: idle actors
nobody keeps go at RuntimeDiagnostics collectGarbage (weakReferences counts them among
actorsCollected, actorCounts among the reclaimed); a held actor, a busy one and one in its init
turn stay, and go once let go of and done; two idle actors that hold only each other's
references go too; a WeakArray holding the only reference is cleared with its actor; spawning
more idle actors than the table holds never meets ResourceExhausted, a spawn that finds the table
full collecting once first; and a table full of busy actors still refuses a spawn, the busy ones
all staying. The helpers that make an actor nobody keeps run with restricted Level 0's candidacy
off, so that no speculative attempt keeps a reference past their frame (ADR-022 D.5). Under the
reference executor's GC stress run them at a small capacity (--ledger-actors 32), as the
capacity's tests always were."
Class {
	#name : #ActorReclamationTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ActorReclamationTest >> newLog [
	"A log for ActorTestRecorder: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #support }
ActorReclamationTest >> entriesOf: aLog [
	"The logged entries, oldest first."
	| count |
	count := aLog at: 1.
	^ (2 to: count + 1) collect: [ :i | aLog at: i ]
]

{ #category : #support }
ActorReclamationTest >> waitUntil: aBlock [
	"Yield until aBlock answers true (another worker or process makes progress meanwhile). A worker's
	thread can be off its processor for longer than many looks take, so after 200 of them this
	sleeps between two, for up to thirty seconds. Neither more nor more often, since a look may go
	through the records of all actors: 20000 looks at 2000 of them take half of a test's steps."
	| deadline |
	1 to: 200 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 30000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 10 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
ActorReclamationTest >> isListed: anActorReference [
	"Whether RuntimeDiagnostics actors lists the actor, that is, whether its record exists: a
	record with its name and the identity hash of its reference."
	| hash |
	hash := anActorReference identityHash.
	^ RuntimeDiagnostics actors anySatisfy: [ :row |
		(row at: 9) = hash and: [ (row at: 1) = anActorReference name ] ]
]

{ #category : #support }
ActorReclamationTest >> reclaimedSoFar [
	"The actor records reclaimed in this session (RuntimeDiagnostics actorCounts, element 2)."
	^ RuntimeDiagnostics actorCounts at: 2
]

{ #category : #support }
ActorReclamationTest >> retire: aControl [
	"Closes the actor and waits until its record is reclaimed: it terminated, and the snapshot no
	longer lists it (its last turn's end and the release of its record may follow a reply on
	another worker)."
	| reference |
	reference := aControl reference.
	aControl close.
	self waitUntil: [ reference isTerminated ].
	self waitUntil: [ (self isListed: reference) not ]
]

{ #category : #support }
ActorReclamationTest >> recorderNamed: aString on: aLog [
	"A recorder actor logging into aLog (nil for none); answers its control."
	^ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: aString; arguments: aLog ])
]

{ #category : #support }
ActorReclamationTest >> spawnAndCloseEphemeral [
	"One actor spawned and closed at once (its init turn is cancelled or ends first); waits until
	it terminated, after which its record goes when its init turn is done with."
	| control reference |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'ephemeral').
	reference := control reference.
	control close.
	self waitUntil: [ reference isTerminated ]
]

{ #category : #support }
ActorReclamationTest >> isListedNamed: aString [
	"Whether RuntimeDiagnostics actors lists an actor named aString: whether its record exists."
	^ RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = aString ]
]

{ #category : #support }
ActorReclamationTest >> hasActiveTurn: aString [
	"Whether the actor named aString has an active turn (RuntimeDiagnostics actors, element 3)."
	^ RuntimeDiagnostics actors anySatisfy: [ :row |
		(row at: 1) = aString and: [ (row at: 3) notNil ] ]
]

{ #category : #support }
ActorReclamationTest >> collectedSoFar [
	"The idle actors the collections reclaimed in this session (RuntimeDiagnostics
	weakReferences, element 4; ADR-023 D.4, D.5)."
	^ RuntimeDiagnostics weakReferences at: 4
]

{ #category : #support }
ActorReclamationTest >> collectUntilGone: aString [
	"Forces collections until no actor named aString is listed: an idle actor nothing reaches goes
	at the first collection after its last message is done with (ADR-023 D.4)."
	self waitUntil: [
		RuntimeDiagnostics collectGarbage.
		(self isListedNamed: aString) not ]
]

{ #category : #support }
ActorReclamationTest >> spawnIdle: count named: aString [
	"Spawns count fixture actors named aString and waits for each one's init turn to end (a request
	answered after it), keeping none: once this method has returned nothing reaches their
	references. With restricted Level 0's candidacy off."
	RuntimeDiagnostics withoutLevelZeroDo: [
		1 to: count do: [ :i | | reference |
			reference := (Actor spawn: ActorReclamationFixture with: (ActorSpec named: aString)) reference.
			(reference request: #yourself) value ] ]
]

{ #category : #support }
ActorReclamationTest >> spawnBusyNamed: aString until: aFlag [
	"Spawns a recorder named aString whose turn runs until aFlag's first cell is set and waits until
	that turn is active, keeping nothing."
	RuntimeDiagnostics withoutLevelZeroDo: [
		(self recorderNamed: aString on: nil) reference send: #holdUntil: with: aFlag ].
	self waitUntil: [ self hasActiveTurn: aString ]
]

{ #category : #support }
ActorReclamationTest >> spawnInitialisingNamed: aString until: aFlag [
	"Spawns a fixture named aString whose init turn runs until aFlag's first cell is set and waits
	until that turn is active, keeping nothing."
	RuntimeDiagnostics withoutLevelZeroDo: [
		Actor
			spawn: ActorReclamationFixture
			with: (ActorSpec build: [ :spec | spec name: aString; arguments: aFlag ]) ].
	self waitUntil: [ self hasActiveTurn: aString ]
]

{ #category : #support }
ActorReclamationTest >> spawnPairNamed: aString [
	"Spawns two fixtures named aString , 'A' and aString , 'B', each remembering the other's
	reference in its own state, and waits for both turns to end, keeping neither."
	RuntimeDiagnostics withoutLevelZeroDo: [ | a b |
		a := (Actor spawn: ActorReclamationFixture with: (ActorSpec named: aString , 'A')) reference.
		b := (Actor spawn: ActorReclamationFixture with: (ActorSpec named: aString , 'B')) reference.
		a send: #remember: with: b.
		b send: #remember: with: a.
		(a request: #yourself) value.
		(b request: #yourself) value ]
]

{ #category : #support }
ActorReclamationTest >> weakArrayHoldingIdleNamed: aString [
	"A WeakArray whose one slot holds the reference of an idle fixture named aString, which nothing
	else keeps."
	^ RuntimeDiagnostics withoutLevelZeroDo: [ | reference |
		reference := (Actor spawn: ActorReclamationFixture with: (ActorSpec named: aString)) reference.
		(reference request: #yourself) value.
		WeakArray with: reference ]
]

{ #category : #support }
ActorReclamationTest >> fillWithBusyNamed: aString waitingOn: aFuture [
	"Spawns recorders named aString whose turn waits on aFuture until a spawn signals
	ResourceExhausted, and answers how many it spawned; keeps none."
	| var spawned |
	spawned := 0.
	RuntimeDiagnostics withoutLevelZeroDo: [
		[ [ true ] whileTrue: [
			(self recorderNamed: aString on: nil) reference send: #waitOn: with: aFuture.
			spawned := spawned + 1 ] ]
			on: ResourceExhausted
			do: [ :e | e return: nil ] ].
	^ spawned
]

{ #category : #tests }
ActorReclamationTest >> testIdleActorsNothingReachesAreCollected [
	"ADR-023 D.4 (slice WS-W2.3): an idle actor whose reference nothing reaches is reclaimed by a
	collection — it passes to #terminated with nothing to drain and its record is freed, as a
	closed actor's —: RuntimeDiagnostics actors stops listing it, weakReferences counts it among
	actorsCollected and actorCounts among the reclaimed."
	| name collected reclaimed |
	name := 'collectedIdle' , (Array new: 1) identityHash printString.
	collected := self collectedSoFar.
	reclaimed := self reclaimedSoFar.
	self spawnIdle: 3 named: name.
	self collectUntilGone: name.
	self assert: self collectedSoFar - collected >= 3.
	self assert: self reclaimedSoFar - reclaimed >= 3
]

{ #category : #tests }
ActorReclamationTest >> testHeldBusyAndInitialisingActorsAreKept [
	"ADR-023 D.4: a collection reclaims only an idle actor nothing reaches. One whose reference the
	test holds, one whose turn runs and one whose init turn runs — the last two kept by nobody —
	survive forced collections; once their turns end the busy and the initialising one go at a
	later collection, and the held one stays accepting while the test holds it."
	| suffix flag held |
	suffix := (Array new: 1) identityHash printString.
	flag := SharedStorage size: 1 initial: 0.
	held := (Actor
		spawn: ActorReclamationFixture
		with: (ActorSpec named: 'keptHeld' , suffix)) reference.
	(held request: #yourself) value.
	self spawnBusyNamed: 'keptBusy' , suffix until: flag.
	self spawnInitialisingNamed: 'keptInitialising' , suffix until: flag.
	3 timesRepeat: [ RuntimeDiagnostics collectGarbage ].
	#('keptHeld' 'keptBusy' 'keptInitialising') do: [ :each |
		self assert: (self isListedNamed: each , suffix) ].
	self assert: #accepting equals: held state.
	flag at: 1 put: 1.
	self collectUntilGone: 'keptBusy' , suffix.
	self collectUntilGone: 'keptInitialising' , suffix.
	RuntimeDiagnostics collectGarbage.
	self assert: (self isListedNamed: 'keptHeld' , suffix).
	self assert: held isAccepting
]

{ #category : #tests }
ActorReclamationTest >> testTwoIdleActorsHoldingOnlyEachOthersReferencesGoToo [
	"ADR-023 D.4: an idle actor's reference is the key of its ephemeron root, its behaviour the value
	part, so a reference that only another collectable actor's state holds keeps nothing: two idle
	actors that remember each other, and that nothing else reaches, are both reclaimed."
	| name collected |
	name := 'pair' , (Array new: 1) identityHash printString.
	collected := self collectedSoFar.
	self spawnPairNamed: name.
	self collectUntilGone: name , 'A'.
	self collectUntilGone: name , 'B'.
	self assert: self collectedSoFar - collected >= 2
]

{ #category : #tests }
ActorReclamationTest >> testAWeakArrayHoldingTheOnlyReferenceIsClearedWithItsActor [
	"ADR-023 D.4: a weak structure holding the only reference of an idle actor does not keep it, and
	the collection that reclaims the actor clears the slot."
	| name weak |
	name := 'weaklyHeld' , (Array new: 1) identityHash printString.
	weak := self weakArrayHoldingIdleNamed: name.
	self collectUntilGone: name.
	self assert: (weak at: 1) isNil
]

{ #category : #tests }
ActorReclamationTest >> testSpawningMoreIdleActorsThanTheTableHoldsCollectsFirst [
	"ADR-023 D.4: --ledger-actors bounds the actors alive at once. Spawning more idle actors than the
	table holds, none closed and none kept, never signals ResourceExhausted: a spawn that finds the
	table full while it holds idle, unheld actors collects once, which reclaims those nothing
	reaches, and tries again."
	| capacity name collected |
	capacity := RuntimeDiagnostics actorCounts at: 3.
	name := 'overCapacity' , (Array new: 1) identityHash printString.
	collected := self collectedSoFar.
	self spawnIdle: capacity + 8 named: name.
	self assert: self collectedSoFar - collected >= 8.
	self collectUntilGone: name
]

{ #category : #tests }
ActorReclamationTest >> testATableFullOfBusyActorsRefusesASpawn [
	"ADR-023 D.4: a busy actor is never reclaimed, so a table full of busy actors refuses the next
	spawn with ResourceExhausted — at once when no idle, unheld actor exists, after one collection
	that reclaims none of them otherwise (the image's idle services count among those) — and every
	busy one stays; done, they go at a later collection."
	| name flag gate spawned |
	name := 'busyFill' , (Array new: 1) identityHash printString.
	flag := SharedStorage size: 1 initial: 0.
	gate := [ [ (flag at: 1) = 0 ] whileTrue: [ SystemClock sleepMillis: 1 ] ] future.
	spawned := self fillWithBusyNamed: name waitingOn: gate.
	self assert: spawned > 0.
	self
		should: [ self recorderNamed: name on: nil ]
		raise: ResourceExhausted.
	self assert: spawned equals: (RuntimeDiagnostics actors count: [ :row | (row at: 1) = name ]).
	flag at: 1 put: 1.
	gate value.
	self collectUntilGone: name
]

{ #category : #tests }
ActorReclamationTest >> testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession [
	"`--ledger-actors` bounds the actors that exist at once, not the actors a session spawns: twice
	as many actors as the table holds are spawned and closed one after another without
	ResourceExhausted, every one reclaimed once it terminated."
	| capacity rounds before |
	capacity := RuntimeDiagnostics actorCounts at: 3.
	rounds := capacity * 2.
	before := self reclaimedSoFar.
	1 to: rounds do: [ :i | self spawnAndCloseEphemeral ].
	self waitUntil: [ (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = 'ephemeral' ]) not ].
	self assert: self reclaimedSoFar - before >= rounds.
	self assert: (RuntimeDiagnostics actorCounts at: 1) < capacity.
	self deny: (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = 'ephemeral' ])
]

{ #category : #tests }
ActorReclamationTest >> testAReclaimedReferenceKeepsItsIdentityAndRefusesEverySend [
	"§15.8: actor identity remains stable and later sends fail before acceptance — after the
	record is reclaimed exactly as before: the same reference object, its name, #terminated, and
	ActorUnavailable for one-way sends, requests and a send carrying a transfer envelope, which
	leaves the unit with its sender. The spawner's control still answers the reference and the
	state, and closing again does nothing."
	| log control reference envelope |
	log := self newLog.
	control := self recorderNamed: 'reclaimedOne' on: log.
	reference := control reference.
	reference send: #note: with: #alive.
	(reference request: #yourself) value.
	self assert: (self isListed: reference).
	self retire: control.
	self assert: reference == control reference.
	self assert: 'reclaimedOne' equals: reference name.
	self assert: #terminated equals: reference state.
	self assert: reference isTerminated.
	self deny: reference isAccepting.
	self assert: #terminated equals: control state.
	self assert: control == control close.
	self should: [ reference send: #note: with: #late ] raise: ActorUnavailable.
	self should: [ reference send: #note: withArguments: #(#late) ] raise: ActorUnavailable.
	self should: [ reference request: #yourself ] raise: ActorUnavailable.
	envelope := ActorTest argumentFor: [ Array with: #keptBySender ].
	self should: [ reference send: #receive: with: envelope ] raise: ActorUnavailable.
	self assert: envelope unit isSealed.
	self assert: #keptBySender equals: (envelope root at: 1).
	envelope unit unseal.
	self assert: #(#alive) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorReclamationTest >> testAReclaimedActorsRegionStaysInaccessible [
	"§15.8, §14.1: termination returns no accepted transfer, and reclaiming the record changes
	nothing about the actor's regions: a unit sent to the actor stays in its domain, which no
	later actor's turn holds — the slot's next actor is a new id. The sender's retained alias
	still faults, cannot be handed to the actor spawned right after (it is actor-owned), and that
	actor runs on its own state."
	| owner envelope root log successor |
	owner := self recorderNamed: 'unitOwner' on: nil.
	envelope := ActorTest argumentFor: [ Array with: #secret with: #private ].
	root := envelope root.
	owner reference send: #receive: with: envelope.
	(owner reference request: #yourself) value.
	self should: [ root at: 1 ] raise: OwnershipError.
	self retire: owner.
	log := self newLog.
	successor := (self recorderNamed: 'slotSuccessor' on: log) reference.
	(successor request: #yourself) value.
	self should: [ root at: 1 ] raise: OwnershipError.
	self should: [ root at: 2 put: #stolen ] raise: OwnershipError.
	self should: [ successor send: #note: with: root ] raise: BoundaryViolation.
	self should: [ successor send: #receive:and: withArguments: root ] raise: OwnershipError.
	successor send: #note: with: #ownState.
	(successor request: #yourself) value.
	self assert: #(#ownState) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorReclamationTest >> testTheSnapshotListsExistingActorsAndCountsReclaimedOnes [
	"Section 31.1, ADR-017 F.1 as amended: RuntimeDiagnostics actors lists the actors whose records
	exist; once a terminated actor's record is reclaimed it is no longer listed, and actorCounts
	counts it — { existing. reclaimed. capacity }, a read-only record of counts."
	| before control reference after |
	before := RuntimeDiagnostics actorCounts.
	self assert: before isReadOnly.
	self assert: 3 equals: before size.
	self assert: ((before at: 1) between: 1 and: (before at: 3)).
	control := self recorderNamed: 'snapshotReclaimed' on: nil.
	reference := control reference.
	(reference request: #yourself) value.
	self assert: (self isListed: reference).
	self assert: #accepting equals: ((RuntimeDiagnostics actors detect: [ :row | (row at: 1) = 'snapshotReclaimed' ]) at: 2).
	self retire: control.
	after := RuntimeDiagnostics actorCounts.
	self assert: (after at: 2) > (before at: 2).
	self assert: (before at: 3) equals: (after at: 3).
	self deny: (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = 'snapshotReclaimed' ]).
	self assert: #terminated equals: reference state
]

{ #category : #tests }
ActorReclamationTest >> testAReferenceSavedInTheImageRestoresTerminated [
	"ADR-017 H as amended: terminated actors do not travel. The boot phase spawned and closed
	'retired', the build reclaimed its record before the save, and the image keeps its reference
	in a sealed class variable: every session finds the reference terminated with its name and
	identity, refusing every send — also after later actors reused the slot it named — while the
	idle actor the image carries is accepting."
	| retired |
	retired := ActorTestRecorder retired.
	self assert: (retired isKindOf: ActorReference).
	self assert: retired == ActorTestRecorder retired.
	self assert: 'retired' equals: retired name.
	self assert: #terminated equals: retired state.
	self deny: (self isListed: retired).
	self should: [ retired send: #note: with: #late ] raise: ActorUnavailable.
	self should: [ retired request: #yourself ] raise: ActorUnavailable.
	self assert: ActorTestRecorder persisted isAccepting
]
