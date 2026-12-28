"I am the namespace of actor creation and of the running turn (ADR-017 E.1, G; §13): I have no
instances.

Actor spawn: aBehaviourClass spawns an actor whose mailbox has the published default capacity
(Actor defaultMailboxCapacity) and rejects a send beyond it with MailboxFull (Foundation §15.10); Actor spawn:
aBehaviourClass with: anActorSpec names it, bounds its mailbox (capacity: and admission: #reject
or #wait, Companion §3), selects the pool and priority of its turns (§13.3), declares its reporter
and the arguments of its behaviour (ActorSpec). Spawning creates the actor's home region, accepts
the actor and its init message, and answers the owner-bound ActorControl; the init turn — the
actor's first — evaluates aBehaviourClass newActorBehaviour: arguments (Object class >>
newActorBehaviour: answers self new), and its result is the behaviour: the actor-owned object
whose methods every later turn runs. Messages accepted before the init turn ends wait behind it
(§15.3); an init failure closes the actor and is reported. Failures of one-way messages go to the
spec's reporter, or to the default reporter, the Transcript service (defaultReporter; ADR-017
open question 9), when the spec names none. Spawning is independent creation:
inside a transaction it signals TransactionEffectError, and an exhausted ledger signals
ResourceExhausted before anything exists.

Actor current answers the ActorReference of the actor whose turn is running, or nil outside a
turn; Actor currentControl answers a fresh ActorControl whose principal is the running turn, so a
turn may close its own actor (§15.7)."
Class {
	#name : #Actor,
	#superclass : #IdentityObject,
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
Actor class >> new [
	^ self shouldNotImplement
]

{ #category : #spawning }
Actor class >> spawn: aBehaviourClass [
	"Spawn an actor whose behaviour aBehaviourClass newActorBehaviour: nil creates in the init
	turn, reporting to the default reporter; answers its ActorControl."
	^ self spawn: aBehaviourClass with: nil
]

{ #category : #spawning }
Actor class >> spawn: aBehaviourClass with: anActorSpec [
	"Spawn an actor described by anActorSpec (name, mailbox capacity and admission, pool,
	priority, reporter, the arguments of newActorBehaviour:); answers its ActorControl. A spec
	without a reporter (or no spec) gets the default reporter (defaultReporter). An argument that
	is not deeply shareable signals BoundaryViolation, an invalid field InvalidArgument, and a
	field of the spec that is lent exclusively AccessSuspended, before anything exists. The spec is
	read once: what was checked is what the actor gets.
	Since slice WS-MV3b (ADR-035 K.4 item 6) an actor an evaluation spawns —
	a browser tab's or an MCP workspace's (ChangeJournal isEvaluation) — carries the
	evaluation's writer and workspace into every turn, so that the code it changes is the
	evaluation's and checked as the evaluation's is: its init turn runs through System's
	ChangeJournalCarrier, which makes the behaviour from aBehaviourClass as before and declares
	the evaluation's writer and workspace as the actor's initialization environment
	(declareEnvironment:, spec §13.3)."
	| spec |
	spec := self withDefaultReporter: anActorSpec.
	"Since slice WS-MV6 the class and the spec are told without a message to them (Behavior
	isClass:, classOf:, as the primitive tells them): a class side may override isClass, and one
	that answered false took its evaluation's actor past the carrier, writerless."
	((Behavior isClass: aBehaviourClass) and: [ (spec == nil or: [ (Behavior classOf: spec) == ActorSpec ]) and: [ ChangeJournal isEvaluation ] ])
		ifTrue: [ ^ self privateSpawn: ChangeJournalCarrier spec: (ChangeJournalCarrier spec: spec for: aBehaviourClass) ].
	^ self privateSpawn: aBehaviourClass spec: spec
]

{ #category : #reporting }
Actor class >> defaultReporter [
	"The reporter of an actor spawned without one (§15.4; ADR-017 open question 9): the Transcript
	service, which writes one line per failed or discarded one-way message — or nil before the
	boot phase spawned it, in which case the runtime writes that line to the host's transcript
	device itself."
	^ TranscriptStream service
]

{ #category : #private }
Actor class >> withDefaultReporter: anActorSpecOrNil [
	"anActorSpecOrNil with the default reporter filled in when it names none; anything that is
	not an ActorSpec is left to the primitive to refuse."
	| reporter |
	reporter := self defaultReporter.
	reporter isNil ifTrue: [ ^ anActorSpecOrNil ].
	anActorSpecOrNil isNil ifTrue: [ ^ ActorSpec reporter: reporter ].
	((anActorSpecOrNil isKindOf: ActorSpec) and: [ anActorSpecOrNil reporter isNil ])
		ifFalse: [ ^ anActorSpecOrNil ].
	^ anActorSpecOrNil withReporter: reporter
]

{ #category : #accessing }
Actor class >> defaultMailboxCapacity [
	"The published capacity of a mailbox spawned without a capacity declaration, which admits by
	rejecting (Foundation §15.10, Companion §3.1): 1024 unless manytalk --mailbox-capacity sets
	it."
	<primitive: #actorDefaultMailboxCapacity>
	self primitiveFailed
]

{ #category : #accessing }
Actor class >> current [
	"The ActorReference of the actor whose turn is running, or nil outside a turn."
	<primitive: #actorCurrent>
	self primitiveFailed
]

{ #category : #accessing }
Actor class >> currentControl [
	"A fresh ActorControl of the running turn's actor, owned by the turn (ADR-017 E.2); inside a
	turn only (OwnershipError otherwise)."
	<primitive: #actorCurrentControl>
	^ OwnershipError signal: 'Actor currentControl is available inside a turn of the actor only'
]

{ #category : #environment }
Actor class >> declareEnvironment: somePairs [
	"Declare the running actor's initialization environment (spec §13.3; slice WS-MV3b): somePairs, an Array of { aDynamicBinding. aValue } pairs, become the dynamic bindings every later turn of the actor starts with — and every child such a turn creates inherits them. Only the actor's init turn declares, once, and only bindings its spawner had when it spawned the actor, each with the spawner's value, compared by identity (privateDeclareEnvironment:; the second review of slice WS-MV3b: so that an actor an evaluation starts names no other writer, through privateSpawn:spec: too); InvalidArgument otherwise. Answers somePairs."
	| flat |
	somePairs isArray ifFalse: [ ^ InvalidArgument signal: 'an initialization environment is an Array of { binding. value } pairs' ].
	flat := OrderedCollection new.
	somePairs do: [ :each |
		(each isArray and: [ each size = 2 and: [ (each at: 1) isKindOf: DynamicBinding ] ])
			ifFalse: [ ^ InvalidArgument signal: 'an initialization environment is an Array of { binding. value } pairs' ].
		flat add: (each at: 1); add: (each at: 2) ].
	self privateDeclareEnvironment: flat asArray.
	^ somePairs
]

{ #category : #private }
Actor class >> privateDeclareEnvironment: anArray [
	"The actorDeclareEnvironment primitive (slice WS-MV3b): the init turn's one declaration of its actor's environment, a flat Array of binding, value pairs. The runtime keeps a copy of it."
	<primitive: #actorDeclareEnvironment>
	^ InvalidArgument signal: 'only an actor''s init turn declares its initialization environment, once, of bindings its spawner had, with their values'
]

{ #category : #private }
Actor class >> privateSpawn: aBehaviourClass spec: anActorSpecOrNil [
	"The actorSpawn primitive (ADR-017 E.1). It signals TransactionEffectError,
	BoundaryViolation, InvalidArgument and ResourceExhausted itself, before any effect. Since
	slice WS-MV6 (ADR-017's amendment; ADR-035 K.4 item 6) the primitive spawns only for my own
	methods — spawn:with:, which starts an evaluation's actor through System's
	ChangeJournalCarrier so that it changes code for the evaluation — and inside the build's load
	step; sent from anywhere else it fails before any effect, and I spawn through spawn:with:, so
	that an actor an evaluation starts this way carries its writer too (WS-MV3b's residue)."
	<primitive: #actorSpawn>
	(self isOwnCaller: thisContext sender) ifFalse: [ ^ self spawn: aBehaviourClass with: anActorSpecOrNil ].
	^ InvalidArgument signal: 'Actor spawn: takes a class and an ActorSpec or nil'
]

{ #category : #private }
Actor class >> isOwnCaller: aContextOrNil [
	"Whether aContextOrNil runs one of my methods, either side — a block's home method's —, the class
	compared by identity, as the actorSpawn primitive compares it (slice WS-MV6)."
	| var code class |
	aContextOrNil isNil ifTrue: [ ^ false ].
	code := aContextOrNil method.
	(code isKindOf: CompiledMethod) ifFalse: [ code := [ code method ] on: Error do: [ :error | error return: nil ] ].
	(code isKindOf: CompiledMethod) ifFalse: [ ^ false ].
	class := code methodClass.
	class isNil ifTrue: [ ^ false ].
	^ (Behavior instanceSideOf: class) == Actor
]
