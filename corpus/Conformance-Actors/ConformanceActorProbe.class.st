"Fixture of Conformance-Actors (ADR-017 L; spec §13–15): an actor behaviour that records what
its turns do in a log — the SharedReference given as the spawn arguments, cell 1 the count and
the cells after it the entries (Symbols, Integers, actor references, Process references) — so a
test reads the order of turns from outside the actor without a request: the checkpoint log in a
SharedStorage of ADR-017 L. The log has one writer at a time, the actor's one active turn.

A turn may relabel its process (Process >> name:, permitted to the process itself): a turn's
process carries its actor's name, under which it passes #actorTurnStarted, and the label it
chose afterwards — so a ScheduleScript can bind #actorTurnEnded, #actorSendBeforeAcceptance or
#actorAccepted of that one turn to a role (checkpoint:for:) while the actor's other turns pass
them unconstrained (ADR-011 A.1 roles; ADR-017 A4.0 and A4.1 notes).

The behaviours the rows need: waiting on a future and on a request (F-34.3-007, F-34.3-113), the
request cycle of §15.9.1 (F-34.3-114, F-34.3-117), later-message continuations with a handler, a
process-local value, a dynamic binding and a cancelled earlier turn (F-34.3-115; the
DynamicBinding and the ProcessLocal are class-side constants created at boot, ADR-014), captures
and safe callables refused inside a turn (F-34.3-116, F-34.3-146), the independent coordinator
of §15.9.3 and storage transferred out of the actor and into it (F-34.3-116), transfer envelopes
(C-6-007 to C-6-009), and failure reports received as another actor's reporter (§15.4)."
Class {
	#name : #ConformanceActorProbe,
	#superclass : #IdentityObject,
	#instVars : [ 'log', 'retained' ],
	#classVars : [ 'Binding', 'Local' ],
	#category : 'Conformance-Actors'
}

{ #category : #'class initialization' }
ConformanceActorProbe class >> initialize [
	"Boot phase: the probes of F-34.3-115, shared by every turn and sealed (ADR-014)."
	Binding := DynamicBinding default: #unbound.
	Local := ProcessLocal default: #default
]

{ #category : #'instance creation' }
ConformanceActorProbe class >> newActorBehaviour: aLog [
	"The init turn (ADR-017 E.1): the behaviour records into aLog, a SharedReference, or nil."
	^ self new setLog: aLog
]

{ #category : #initialization }
ConformanceActorProbe >> setLog: aLog [
	log := aLog
]

{ #category : #recording }
ConformanceActorProbe >> note: anObject [
	"Append anObject to the log."
	| n |
	log isNil ifTrue: [ ^ self ].
	n := (log at: 1) + 1.
	log at: n + 1 put: anObject.
	log at: 1 put: n
]

{ #category : #recording }
ConformanceActorProbe >> noteAndAnswerProcess: anObject [
	"Append anObject and answer this turn's Process (a protocol object: the reply crosses)."
	self note: anObject.
	^ Processor activeProcess
]

{ #category : #observing }
ConformanceActorProbe >> turnProcess [
	"This turn's own Process."
	^ Processor activeProcess
]

{ #category : #observing }
ConformanceActorProbe >> turnPid [
	"The pid of this turn's process: its RuntimeDiagnostics processes record (§31), the one
	running under this turn's name — the actor's, one turn at a time."
	| name |
	name := Processor activeProcess name.
	^ (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = name and: [ (row at: 4) == #running ] ]) at: 1
]

{ #category : #private }
ConformanceActorProbe >> relabel: aString [
	"Give this turn's process the role aString (only the process itself may rename it)."
	Processor activeProcess name: aString
]

{ #category : #waiting }
ConformanceActorProbe >> waitOn: aFuture as: aRole [
	"A turn that waits on a future under the role aRole: it keeps the actor's exclusion while it
	waits — the worker is released, the turn stays active (§13.1; F-34.3-007)."
	self relabel: aRole.
	self note: #waitStarted.
	aFuture value.
	self note: #waitEnded
]

{ #category : #waiting }
ConformanceActorProbe >> ask: anActorReference as: aRole [
	"A turn parked on a request to another actor under the role aRole (F-34.3-113)."
	self relabel: aRole.
	self note: #askStarted.
	(anActorReference request: #yourself) value.
	self note: #askEnded
]

{ #category : #waiting }
ConformanceActorProbe >> holdUntil: aFlag [
	"A turn that runs until the first cell of the SharedReference aFlag is not 0; each yield is
	a cancellation point, so closing or a cancelled request ends it cooperatively."
	self note: #holdStarted.
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
	self note: #holdEnded
]

{ #category : #lifecycle }
ConformanceActorProbe >> closeWhen: aFlag [
	"A turn that holds until aFlag is set, then closes its own actor through Actor
	currentControl (§15.7; ADR-017 E.2): the transition requests this turn's own cancellation,
	which its next cancellation point delivers, and the actor terminates when the turn ends."
	self holdUntil: aFlag.
	Actor currentControl close
]

{ #category : #cycles }
ConformanceActorProbe >> relayTo: anActorReference [
	"The first half of the cycle of §15.9.1: this turn logs its Process and requests
	anActorReference to ask this actor back, then waits; the other actor's request to this actor
	queues behind this very turn (F-34.3-114, F-34.3-117)."
	self note: #relayStarted.
	self note: Processor activeProcess.
	(anActorReference request: #askBack: with: Actor current) value.
	self note: #relayEnded
]

{ #category : #cycles }
ConformanceActorProbe >> askBack: anActorReference [
	"The second half of the cycle: a request to the actor whose turn waits for this one. When it
	is finally served, the serving turn's Process is logged: never the waiting turn's."
	self note: #askStarted.
	self note: (anActorReference request: #turnProcess) value.
	self note: #askEnded
]

{ #category : #failing }
ConformanceActorProbe >> fail [
	"A turn that ends in an unhandled failure."
	self note: #failing.
	^ self error: 'the turn failed'
]

{ #category : #reporting }
ConformanceActorProbe >> actorFailure: aReport [
	"As another actor's reporter (§15.4): record the report's kind and selector."
	self note: aReport kind.
	self note: aReport selector
]

{ #category : #continuations }
ConformanceActorProbe >> startContinuation [
	"The earlier turn of F-34.3-115 (§15.9.4): it logs its Process and pid, sets its
	process-local value and, inside a handler for ZeroDivide and a dynamic binding, sends its
	actor the later message continueAndSignal; its ensure: block runs before the turn ends."
	self note: #earlierStarted.
	self note: Processor activeProcess.
	self note: self turnPid.
	[ Local value: #setByEarlierTurn.
	  Binding value: #boundByEarlierTurn during: [
		[ Actor current send: #continueAndSignal ]
			on: ZeroDivide
			do: [ :e | self note: #caughtByEarlierTurn ] ] ]
		ensure: [ self note: #earlierCleanup ]
]

{ #category : #continuations }
ConformanceActorProbe >> continueAndSignal [
	"The later message of F-34.3-115: a fresh turn logs its Process, pid, process-local value and
	dynamic binding, then signals ZeroDivide, which no handler of the earlier turn catches: the
	turn fails and its failure goes to the actor's reporter (§15.4)."
	self note: #laterStarted.
	self note: Processor activeProcess.
	self note: self turnPid.
	self note: Local value.
	self note: Binding value.
	1 / 0.
	self note: #laterResumed
]

{ #category : #continuations }
ConformanceActorProbe >> continueThenHoldUntil: aFlag [
	"An earlier turn that sends its actor a later message, then holds until aFlag is set or the
	turn's own cancellation is delivered (F-34.3-115's cancellation leg)."
	Actor current send: #noteCancellation.
	[ self holdUntil: aFlag ] ensure: [ self note: #earlierCleanup ]
]

{ #category : #continuations }
ConformanceActorProbe >> noteCancellation [
	"A later turn: a cancellation pending against it would be delivered here; the earlier turn's
	is not (§13.3: the cancellation state comes from the actor protocol, not from the sender)."
	Processor checkCancellation.
	self note: #notCancelled
]

{ #category : #isolation }
ConformanceActorProbe >> verdictOf: aBlock [
	"#accepted when aBlock completes, otherwise the kind of error it signalled."
	^ [ aBlock value. #accepted ]
		on: Error
		do: [ :e | e return: (self verdictFor: e) ]
]

{ #category : #isolation }
ConformanceActorProbe >> verdictFor: anError [
	(anError isKindOf: InvalidCapture) ifTrue: [ ^ #invalidCapture ].
	(anError isKindOf: BoundaryViolation) ifTrue: [ ^ #boundaryViolation ].
	(anError isKindOf: OwnershipError) ifTrue: [ ^ #ownershipError ].
	^ #otherError
]

{ #category : #isolation }
ConformanceActorProbe >> noteCaptureVerdicts [
	"F-34.3-116 (§14.3, §34.1): logs what independent work created in this turn may capture, one
	verdict per attempt. An actor-owned object a binding names, the behaviour (an instance
	variable read captures self), the same object in a task or through a snapshot plan, and a
	transfer descriptor are refused with BoundaryViolation; a mutable cell without a plan with
	InvalidCapture; a future given a deeply shareable value derived from actor state is accepted,
	and the turn may join it — joining grants the future nothing."
	<expectsBoundaryRejection>
	| notes envelope count var cell var box |
	notes := OrderedCollection with: #actorOwned.
	envelope := TransferResult build: [ Array with: #actorOwnedUnit ].
	count := notes size.
	cell := 0.
	cell := cell + 1.
	box := OrderedCollection new.
	self note: (self verdictOf: [ [ notes size ] future ]).
	self note: (self verdictOf: [ [ log size ] future ]).
	self note: (self verdictOf: [ Task execute: [ notes size ] ]).
	self note: (self verdictOf: [ [ box size ] futureUnder: #(box) ]).
	self note: (self verdictOf: [ [ envelope root ] future ]).
	self note: (self verdictOf: [ [ cell ] future ]).
	self note: [ count + 1 ] future value
]

{ #category : #isolation }
ConformanceActorProbe >> noteSafeCallableVerdicts [
	"F-34.3-146's actor-exclusive leg (§6.9.3): logs whether a safe callable made in this turn may
	capture actor-owned storage — a binding naming an actor-owned object, the behaviour, a
	snapshotted cell holding one: InvalidCapture each — and invokes one over deeply shareable
	values."
	<expectsBoundaryRejection>
	| notes var box |
	notes := OrderedCollection with: #actorOwned.
	box := OrderedCollection new.
	self note: (self verdictOf: [ [ notes size ] asSafeCallable ]).
	self note: (self verdictOf: [ [ log size ] asSafeCallable ]).
	self note: (self verdictOf: [ [ box size ] asSafeCallableUnder: #(box) ]).
	self note: ([ :x | x + 1 ] asSafeCallable value: 6)
]

{ #category : #transfer }
ConformanceActorProbe >> receive: anEnvelope [
	"A turn that takes a transfer envelope (ADR-017 B.4): the unit's region is the actor's, so
	the turn reads and changes the root and may unseal the unit (§4.17.3)."
	| root |
	root := anEnvelope root.
	self note: (root at: 1).
	anEnvelope unit unseal.
	root at: 1 put: #changedByTheActor.
	self note: (root at: 1)
]

{ #category : #transfer }
ConformanceActorProbe >> handOutRetaining [
	"A request in transfer mode (ADR-017 D.1): build a unit in a region of this actor, keep an
	alias to its root in the behaviour, and answer the TransferResult; escrow carries the unit to
	the requester's receiver, and the alias stays behind (§14.3: transfer out of the actor revokes
	its incompatible authority)."
	| result |
	result := TransferResult build: [ Array with: #builtByTheActor ].
	retained := result root.
	^ result
]

{ #category : #transfer }
ConformanceActorProbe >> handOutWithCleanupUntil: aFlag [
	"A request in transfer mode whose turn is parked until it is cancelled. Its cleanup block then
	runs until the first cell of the SharedReference aFlag is not 0. The start is noted inside the
	protected block: whoever has seen the note cancels a turn whose cleanup block will run."
	[ self note: #handOutStarted.
	  Checkpoint await: #neverArrivesInConformanceActorProbe ]
		ensure: [
			[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
			self note: #handOutCleanedUp ].
	^ self handOutRetaining
]

{ #category : #transfer }
ConformanceActorProbe >> startProducerInto: aStorage [
	"A turn that creates a receiver, binds a parked producer to it and ends without a claim. The
	receiver goes into the first cell of aStorage, the producer's observation into the second."
	| receiver |
	receiver := TransferReceiver new.
	aStorage at: 1 put: receiver.
	aStorage at: 2 put: (Task
		execute: [ Checkpoint await: #neverArrivesInConformanceActorProbe ]
		transferTo: receiver) observation.
	self note: #turnEnds
]

{ #category : #transfer }
ConformanceActorProbe >> touchRetained [
	"A later turn reads through the retained alias: #ownershipError once the unit left the actor."
	^ [ retained at: 1. #readable ] on: OwnershipError do: [ :e | e return: #ownershipError ]
]

{ #category : #transfer }
ConformanceActorProbe >> handOutNotingItsUnit [
	"handOutRetaining, with the descriptor of the unit in the log: it names the unit and grants
	nothing (§4.11.2), so the claimant can send the same unit on (F-34.3-570)."
	| result |
	result := self handOutRetaining.
	self note: result unit.
	^ result
]

{ #category : #transfer }
ConformanceActorProbe >> dissolveRetained: aUnit [
	"A later turn, the owner of aUnit again: it dissolves the unit and changes its root through the
	alias that handOutRetaining kept."
	aUnit unseal.
	retained at: 1 put: #changedByTheActor.
	^ retained at: 1
]

{ #category : #coordination }
ConformanceActorProbe >> coordinateWith: anActorReference until: aFlag [
	"The independent coordinator of §15.9.3 (F-34.3-116): this turn hands an independent Task
	this actor's reference, anActorReference and the shareable flag, and ends without waiting.
	The task holds until the flag is set — after this turn ended, so the turn's completion does
	not cancel it — then requests anActorReference twice and observes the outcomes as data
	(awaitOutcome: a reply and a failure), and sends them back as a later message. It captures
	references and values only, never the behaviour, so it gains no actor-exclusive authority."
	| me |
	me := Actor current.
	self note: #coordinationStarted.
	Task execute: [ | served failed |
		[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
		served := (anActorReference request: #noteAndAnswerProcess: with: #servedTheCoordinator) awaitOutcome.
		failed := (anActorReference request: #fail) awaitOutcome.
		me
			send: #coordinated:and:
			with: (served isSucceeded ifTrue: [ #succeeded ] ifFalse: [ #notSucceeded ])
			with: (failed isFailed ifTrue: [ failed failureDescription tag ] ifFalse: [ #notFailed ]) ].
	self note: #coordinationTurnEnded
]

{ #category : #coordination }
ConformanceActorProbe >> coordinateHandOut [
	"F-34.3-116 (§14.3: independent work may receive transferred storage): this turn creates a
	coordinator that requests this very actor in transfer mode and ends. The hand-out turn
	builds a unit, keeps an alias and answers it; the coordinator claims the unit, owns and
	changes it, and reports what it read as a later message."
	| me |
	me := Actor current.
	self note: #handOutCoordinated.
	Task execute: [ | receiver task root |
		receiver := TransferReceiver new.
		task := me request: #handOutRetaining withArguments: #() transferTo: receiver.
		root := receiver claim.
		root at: 1 put: #changedByTheCoordinator.
		task value.
		me send: #coordinated: with: (root at: 1) ]
]

{ #category : #coordination }
ConformanceActorProbe >> coordinateTransferTo: anActorReference [
	"F-34.3-116 (a coordinator's own retained alias): a coordinator created in this turn builds a
	unit of its own and sends it to anActorReference in an envelope; afterwards the coordinator's
	alias into the unit faults — the unit is the receiving actor's, and the coordinator gained no
	authority over it — and it reports that as a later message."
	| me |
	me := Actor current.
	Task execute: [ | envelope outcome |
		envelope := ConformanceActorCase argumentFor: [ Array with: #fromTheCoordinator ].
		anActorReference send: #receive: with: envelope.
		outcome := [ envelope root at: 1. #readable ] on: OwnershipError do: [ :e | e return: #ownershipError ].
		me send: #coordinated: with: outcome ]
]

{ #category : #coordination }
ConformanceActorProbe >> coordinated: anObject [
	"The later message carrying a coordinator's result (§15.9.3 step 4)."
	self note: #coordinated.
	self note: anObject
]

{ #category : #coordination }
ConformanceActorProbe >> coordinated: firstObject and: secondObject [
	"The later message carrying a coordinator's two observations."
	self note: #coordinated.
	self note: firstObject.
	self note: secondObject
]
