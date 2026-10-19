"Fixture of ActorTest (ADR-017 L): an actor behaviour that records what its turns do in a log —
a SharedReference given as the spawn arguments, cell 1 the count and the cells after it the
entries — so a test observes the order of turns from outside the actor without a request (the
'checkpoint log in a SharedStorage' of F-34.3-007). It also answers its turn's Process, the
running actor and the dynamic state a later turn sees (F-34.3-115), waits on futures and
requests (F-34.3-007, F-34.3-113), fails on demand, and records the actorFailure: reports it
receives as some other actor's reporter (§15.4). The DynamicBinding and the ProcessLocal it
probes are created at boot (class-side constants, ADR-014), so every turn reaches them. So is
one recorder actor, 'persisted': the boot phase spawns it and sends it a first message, the
build runs both turns before it saves the image, and every session opened from the image finds
the actor idle with its behaviour (ADR-017 H; ActorTest >> testBootSpawnedActorTravelsInTheImage).
A second one, 'retired', is spawned and closed at boot: the build reclaims its record before the
save, and only its reference travels, in a sealed class variable, so every session finds the
reference of a reclaimed actor in the image (ADR-017 H as amended in M4 slice 0;
ActorReclamationTest >> testAReferenceSavedInTheImageRestoresTerminated)."
Class {
	#name : #ActorTestRecorder,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#classVars : [ 'Binding', 'Local', 'Persisted', 'PersistedLog', 'Retired' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ActorTestRecorder class >> initialize [
	"Boot phase: the probes of F-34.3-115, shared and sealed, the actor the image carries
	(ADR-017 H): its init turn and its first message run when the build drains the boot, and the
	reference of an actor closed at once, whose record the build reclaims before the save."
	| retiring |
	Binding := DynamicBinding default: #unbound.
	Local := ProcessLocal default: #default.
	PersistedLog := SharedStorage size: 8 initial: 0.
	Persisted := (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec name: 'persisted'; arguments: PersistedLog ])) reference.
	Persisted send: #note: with: #atBoot.
	retiring := Actor spawn: self with: (ActorSpec named: 'retired').
	Retired := retiring reference.
	retiring close
]

{ #category : #accessing }
ActorTestRecorder class >> persisted [
	"The reference of the recorder actor spawned at boot."
	^ Persisted
]

{ #category : #accessing }
ActorTestRecorder class >> retired [
	"The reference of the recorder actor closed at boot: its record was reclaimed before the image
	was saved (ADR-017 H as amended in M4 slice 0)."
	^ Retired
]

{ #category : #accessing }
ActorTestRecorder class >> persistedLog [
	"Its log: cell 1 the count, #atBoot the first entry."
	^ PersistedLog
]

{ #category : #'instance creation' }
ActorTestRecorder class >> newActorBehaviour: aLog [
	"The init turn: the behaviour records into aLog (a SharedReference, or nil for no log)."
	^ self new setLog: aLog
]

{ #category : #initialization }
ActorTestRecorder >> setLog: aLog [
	log := aLog
]

{ #category : #recording }
ActorTestRecorder >> note: aSymbol [
	"Append aSymbol to the log (one writer: the actor's one active turn)."
	| n |
	log isNil ifTrue: [ ^ self ].
	n := (log at: 1) + 1.
	log at: n + 1 put: aSymbol.
	log at: 1 put: n
]

{ #category : #waiting }
ActorTestRecorder >> waitOn: aFuture [
	"A turn that waits on a future: it keeps the actor's exclusion meanwhile (F-34.3-007)."
	self note: #waitStarted.
	aFuture value.
	self note: #waitEnded
]

{ #category : #waiting }
ActorTestRecorder >> ask: anActorReference [
	"A turn parked on a request to another actor (F-34.3-113)."
	self note: #askStarted.
	(anActorReference request: #yourself) value.
	self note: #askEnded
]

{ #category : #waiting }
ActorTestRecorder >> holdUntil: aFlag [
	"A turn that runs until the shared flag's first cell is set."
	self note: #holdStarted.
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
	self note: #holdEnded
]

{ #category : #observing }
ActorTestRecorder >> process [
	"The turn's own Process (a protocol object, so the reply crosses)."
	^ Processor activeProcess
]

{ #category : #observing }
ActorTestRecorder >> regionDescriptor [
	"A fresh region the turn creates — the actor's (ADR-017 A.3) — answered by its descriptor,
	which crosses every boundary. Once the actor is reclaimed its regions retire and the
	descriptor answers as before (ADR-018 G.3)."
	^ OwnedRegion create descriptor
]

{ #category : #observing }
ActorTestRecorder >> currentActor [
	^ Actor current
]

{ #category : #observing }
ActorTestRecorder >> controlMatches [
	"Whether Actor currentControl names this turn's actor."
	^ Actor currentControl reference == Actor current
]

{ #category : #failing }
ActorTestRecorder >> fail [
	"A turn that ends in an unhandled failure."
	self note: #failing.
	^ self error: 'the turn failed'
]

{ #category : #continuations }
ActorTestRecorder >> catchAroundLater [
	"An earlier turn with a handler around a later-message continuation (F-34.3-115): the
	handler must never see the later turn's signal."
	[ Actor current send: #divideAndNote.
	  Processor yield ] on: ZeroDivide do: [ :e | self note: #caughtByEarlierTurn ].
	self note: #handlerTurnEnded
]

{ #category : #continuations }
ActorTestRecorder >> divideAndNote [
	self note: #laterStarted.
	1 / 0.
	self note: #laterResumed
]

{ #category : #continuations }
ActorTestRecorder >> setLocalThenLater [
	"The earlier turn changes its process-local value, then continues in a later message."
	Local value: #setByEarlierTurn.
	Actor current send: #noteLocal
]

{ #category : #continuations }
ActorTestRecorder >> noteLocal [
	self note: Local value
]

{ #category : #continuations }
ActorTestRecorder >> bindThenLater [
	"The earlier turn binds dynamically around the send of a later message."
	Binding value: #boundByEarlierTurn during: [ Actor current send: #noteBinding ]
]

{ #category : #continuations }
ActorTestRecorder >> noteBinding [
	self note: Binding value
]

{ #category : #reporting }
ActorTestRecorder >> actorFailure: aReport [
	"As another actor's reporter (§15.4): record the report's kind and selector."
	self note: aReport kind.
	self note: aReport selector
]

{ #category : #waiting }
ActorTestRecorder >> relayTo: anActorReference [
	"A turn that requests anActorReference to ask this actor back: the cycle of §15.9.1 when
	the other actor's turn requests this actor while this turn waits (F-34.3-114)."
	self note: #relayStarted.
	(anActorReference request: #ask: with: Actor current) value.
	self note: #relayEnded
]

{ #category : #observing }
ActorTestRecorder >> newCollection [
	"Answers an actor-owned object: no request may carry it as a reply (§15.5, §9.4)."
	^ OrderedCollection new
]

{ #category : #isolation }
ActorTestRecorder >> captureSelfInFuture [
	"F-34.3-116: a future created in a turn cannot capture the behaviour (actor-owned)."
	<expectsBoundaryRejection>
	^ [ [ log size ] future.
	    #accepted ] on: BoundaryViolation do: [ :e | e return: #rejected ]
]

{ #category : #isolation }
ActorTestRecorder >> captureOwnedInFuture [
	"F-34.3-116: nor an actor-owned object a binding names."
	| notes |
	notes := OrderedCollection new.
	^ [ [ notes size ] future.
	    #accepted ] on: BoundaryViolation do: [ :e | e return: #rejected ]
]

{ #category : #isolation }
ActorTestRecorder >> captureCellInFuture [
	"F-34.3-116: nor a mutable cell without a plan (InvalidCapture, F-34.3-036)."
	<expectsBoundaryRejection>
	| var count |
	count := 0.
	count := count + 1.
	^ [ [ count ] future.
	    #accepted ] on: InvalidCapture do: [ :e | e return: #invalid ]
]

{ #category : #coordination }
ActorTestRecorder >> coordinateWith: anActorReference [
	"The independent coordinator of §15.9.3 (F-34.3-116): the turn hands an independent task
	the actor references and shareable data, and ends without waiting; the task makes the
	request, observes its outcome as data and sends the result back as a later message. The
	task receives no actor-exclusive authority: it captures references, never the behaviour."
	| me |
	me := Actor current.
	self note: #coordinationStarted.
	Task execute: [ | outcome |
		outcome := (anActorReference request: #yourself) awaitOutcome.
		me send: #coordinated: with: (outcome isSucceeded ifTrue: [ #succeeded ] ifFalse: [ #failed ]) ].
	self note: #coordinationTurnEnded
]

{ #category : #transfer }
ActorTestRecorder >> receive: anEnvelope [
	"A turn that takes a transfer envelope (ADR-017 B.4): the unit's region is the actor's now,
	so the turn reads and changes the root and may unseal the unit (§4.17.3)."
	| root |
	root := anEnvelope root.
	self note: (root at: 1).
	anEnvelope unit unseal.
	root at: 1 put: #changedByTheActor.
	self note: (root at: 1)
]

{ #category : #transfer }
ActorTestRecorder >> receive: firstEnvelope and: secondEnvelope [
	"A message with two envelopes: both move into the actor at acceptance, or neither (§15.2)."
	self receive: firstEnvelope.
	self receive: secondEnvelope
]

{ #category : #transfer }
ActorTestRecorder >> answerFrom: anEnvelope [
	"A request carrying an envelope (ADR-017 B.4): the turn reads the moved unit's root and
	answers its first element, a value."
	^ anEnvelope root at: 1
]

{ #category : #transfer }
ActorTestRecorder >> buildReply [
	"A request in transfer mode (ADR-017 D.1): the turn builds a unit in a region of its actor
	and answers its TransferResult, which escrow carries to the requester's receiver."
	^ TransferResult build: [ Array with: #builtByTheActor ]
]

{ #category : #transfer }
ActorTestRecorder >> coordinateTransferTo: anActorReference [
	"F-34.3-116's retained alias: an independent coordinator created in this turn builds a unit
	of its own and sends it to anActorReference in an envelope; afterwards the coordinator's
	alias into the transferred unit faults — the coordinator gains no actor authority — and it
	reports the outcome as a later message."
	| me |
	me := Actor current.
	Task execute: [ | envelope outcome |
		envelope := TransferResult build: [ Array with: #fromCoordinator ].
		anActorReference send: #receive: with: envelope.
		outcome := [ envelope root at: 1. #readable ] on: OwnershipError do: [ :e | e return: #ownershipError ].
		me send: #coordinated: with: outcome ]
]

{ #category : #lifecycle }
ActorTestRecorder >> closeSelf [
	"A turn that closes its own actor (§15.7; ADR-017 E.2): its own cancellation is requested
	with the transition, so the turn ends at its next cancellation point."
	self note: #closing.
	Actor currentControl close.
	self note: #afterClose
]

{ #category : #coordination }
ActorTestRecorder >> coordinated: aSymbol [
	"The later message carrying the coordinator's result (§15.9.3 step 4)."
	self note: #coordinated.
	self note: aSymbol
]
