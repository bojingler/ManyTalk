"Fixture of ActorTest (ADR-017 L): an actor behaviour that records what its turns do in a log —
a SharedReference given as the spawn arguments, cell 1 the count and the cells after it the
entries — so a test observes the order of turns from outside the actor without a request (the
'checkpoint log in a SharedStorage' of F-34.3-007). It also answers its turn's Process, the
running actor and the dynamic state a later turn sees (F-34.3-115), waits on futures and
requests (F-34.3-007, F-34.3-113), fails on demand, and records the actorFailure: reports it
receives as some other actor's reporter (§15.4). The DynamicBinding and the ProcessLocal it
probes are created at boot (class-side constants, ADR-014), so every turn reaches them."
Class {
	#name : #ActorTestRecorder,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#classVars : [ 'Binding', 'Local' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ActorTestRecorder class >> initialize [
	"Boot phase: the probes of F-34.3-115, shared and sealed."
	Binding := DynamicBinding default: #unbound.
	Local := ProcessLocal default: #default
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
