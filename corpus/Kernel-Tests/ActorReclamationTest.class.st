"Freeing actor records (ADR-017 amendment 'M4 slice 0', roadmap D17; spec §15.7–15.8): a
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
polling isTerminated and then the snapshot: the snapshot lists the actors that exist, a few."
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
	"Yield until aBlock answers true (another worker or process makes progress meanwhile)."
	1 to: 200000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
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
	envelope := TransferResult build: [ Array with: #keptBySender ].
	self should: [ reference send: #receive: with: envelope ] raise: ActorUnavailable.
	self assert: envelope unit isSealed.
	self assert: #keptBySender equals: (envelope root at: 1).
	envelope unit unseal.
	self assert: #(#alive) equals: (self entriesOf: log) asArray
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
	envelope := TransferResult build: [ Array with: #secret with: #private ].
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
	self assert: #(#ownState) equals: (self entriesOf: log) asArray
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
