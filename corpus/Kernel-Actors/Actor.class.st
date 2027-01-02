"I am the namespace of actor creation and of the running turn (ADR-017 E.1, G; §13): I have no
instances.

Actor spawn: is the short form of Actor createWith:arguments: (Foundation §15.12): it takes a class, or a safe
callable without arguments, and answers the control alone. Actor createWith:arguments: answers a handle for the
initialization as well and gives the initializer arguments, units among them; Actor createFrom: starts an
actor with a unit.

Actor spawn: aBehaviourClass spawns an actor whose mailbox has the published default capacity
(Actor defaultMailboxCapacity) and rejects a send beyond it with MailboxFull (Foundation §15.10); Actor spawn:
aBehaviourClass with: anActorSpec names it, bounds its mailbox (capacity: and admission: #reject
or #wait, Companion §3), selects the pool and priority of its turns (§13.3), declares its reporter
and the arguments of its behaviour (ActorSpec). Spawning creates the actor's home region, accepts
the actor and its init message, and answers the owner-bound ActorControl; the init turn — the
actor's first — evaluates aBehaviourClass newActorBehaviour: arguments (Object class >>
newActorBehaviour: answers self new), and its result is the behaviour: the actor-owned object
whose methods every later turn runs. Messages accepted before the init turn ends wait behind it
(§15.3); an init failure closes the actor and is reported, and a result that can't be the actor's receiver,
an ordinary block for example, is such a failure (§15.12.3). Failures of one-way messages go to the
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
Actor class >> spawn: anInitializer [
	"Create an actor and answer its ActorControl (spec §15.12). anInitializer is a class, or a safe callable without arguments. What either
	answers in the actor's first turn is the receiver of its turns, and the actor's own. Whoever shall send to the actor gets the reference of
	the control: the control itself stays with its creator and crosses to nobody.

	newActorBehaviour: is the method that a class defines to set up its actor. Its argument is nil here, and the default is new. So

		Actor spawn: Counter

	is the same as

		(Actor createWith: [ Counter newActorBehaviour: nil ] asSafeCallable arguments: {}) control

	and with Counter new in its place an actor whose class has such a method isn't set up. Two things are missing in the short form. There is no
	handle for the initialization: you can't wait for it, nor ask why it has failed. That is reported, like the failure of a one-way message, and
	the actor ends. And the initializer gets no arguments, so no unit either. Where one of them matters, take createWith:arguments:, or createFrom:
	for an actor that starts with a unit.

	Before there is an actor: BoundaryViolation for an ordinary block, which belongs to its process, and for a TransferResult; InvalidArgument for
	a TransferArgument, for a safe callable with arguments and for anything else. In a transaction it is TransactionEffectError, whatever
	anInitializer is."
	^ self spawn: anInitializer with: nil
]

{ #category : #spawning }
Actor class >> spawn: anInitializer with: anActorSpec [
	"As spawn:, for an actor described by anActorSpec (name, mailbox capacity and admission, pool,
	priority, reporter, and for a class the arguments of newActorBehaviour:); answers its ActorControl. A spec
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
	"The primitive refuses everything in a transaction, and that comes first."
	(((Behavior isClass: anInitializer) and: [ (Behavior isMeta: anInitializer) not ]) or: [ Transaction isActive ])
		ifFalse: [ ^ self spawnBy: anInitializer with: anActorSpec ].
	spec := self withDefaultReporter: anActorSpec.
	"Since slice WS-MV6 the class and the spec are told without a message to them (Behavior
	isClass:, classOf:, as the primitive tells them): a class side may override isClass, and one
	that answered false took its evaluation's actor past the carrier, writerless."
	((Behavior isClass: anInitializer) and: [ (spec == nil or: [ (Behavior classOf: spec) == ActorSpec ]) and: [ ChangeJournal isEvaluation ] ])
		ifTrue: [ ^ self privateSpawn: ChangeJournalCarrier spec: (ChangeJournalCarrier spec: spec for: anInitializer) ].
	^ self privateSpawn: anInitializer spec: spec
]

{ #category : #private }
Actor class >> spawnBy: anObject with: anActorSpecOrNil [
	"anObject is no class. A safe callable without arguments makes the receiver; anything else is refused, and the error says what to take. The
	callable is evaluated as createWith:arguments: has it, by ActorCreation, but nobody gets a handle for that: so whatever fails is told to the
	reporter, the default one too."
	| class |
	class := Behavior classOf: anObject.
	class == SafeCallable ifTrue: [
		anObject numArgs = 0 ifFalse: [
			^ InvalidArgument signal: 'the initializer of Actor spawn: gets no arguments: Actor createWith: aSafeCallable arguments: anArray gives it some' ].
		^ self
			spawn: ActorCreation
			with: (((self specWithoutArguments: anActorSpecOrNil) ifNil: [ ActorSpec named: nil ]) withArguments: { anObject. #() } asReadOnlyCopy) ].
	class == TransferResult ifTrue: [
		^ BoundaryViolation signal: 'a TransferResult goes to no actor: Actor createFrom: (TransferArgument root: aRoot unit: aUnit) starts one with the unit' ].
	class == TransferArgument ifTrue: [
		^ InvalidArgument signal: 'Actor spawn: takes no TransferArgument: Actor createFrom: aTransferArgument starts an actor with its unit' ].
	class == BlockClosure ifTrue: [
		^ BoundaryViolation signal: 'an ordinary block belongs to its process and makes no actor: convert it with asSafeCallable, or take a class' ].
	^ InvalidArgument signal: 'Actor spawn: takes a class or a safe callable without arguments'
]

{ #category : #creating }
Actor class >> createFrom: aTransferArgument [
	"An actor whose turns have the root of aTransferArgument for their receiver (spec §15.12.1). See createFrom:spec:."
	^ self createFrom: aTransferArgument spec: nil
]

{ #category : #creating }
Actor class >> createFrom: aTransferArgument spec: anActorSpec [
	"Create an actor from a unit of mine (spec §15.12): the root of aTransferArgument is the receiver of its turns from the start, and no
	initialization turn runs. Answers an ActorCreation, whose initialization is complete. The unit is the actor's in the same step, and
	aTransferArgument is accepted. Whatever refuses the creation leaves both as they were, and no actor exists: see
	ActorReference >> send:with: for the reasons of a unit. InvalidArgument for anything but a TransferArgument; BoundaryViolation for a
	TransferResult, which is what a producer answers. anActorSpec describes the actor as for spawn:with:, without arguments; nil for an
	ordinary one. In a transaction it signals TransactionEffectError."
	| creation spec |
	creation := ActorCreation forTheCreator.
	spec := self withDefaultReporter: (self specWithoutArguments: anActorSpec).
	^ creation setParts: (self
		privateCreateFrom: aTransferArgument
		spec: spec
		environment: (ChangeJournal isEvaluation ifTrue: [ self environmentOfTheEvaluation ]))
]

{ #category : #creating }
Actor class >> createWith: aSafeCallable arguments: anArray [
	"An actor whose first turn evaluates aSafeCallable, which answers the receiver of all later turns (spec §15.12.1). See
	createWith:arguments:spec:."
	^ self createWith: aSafeCallable arguments: anArray spec: nil
]

{ #category : #creating }
Actor class >> createWith: aSafeCallable arguments: anArray spec: anActorSpec [
	"Create an actor by construction (spec §15.12): its first turn evaluates aSafeCallable with the elements of anArray, and what that answers is
	the receiver of its turns. Answers an ActorCreation. Its initialization completes with the actor's reference, or fails as the initializer
	does, or is cancelled if the actor is terminated first; in the last two cases the actor ends without a turn. A failure is
	reported too, whether or not anybody asks the initialization: to the reporter of anActorSpec, or in the Transcript.
	aSafeCallable and every argument must be able to cross to the actor (BoundaryViolation): an ordinary block can't. A TransferArgument among
	the arguments gives the actor its unit. What the initializer answers must be the actor's own storage or data for repeated sharing, and
	no block, context or exception. anActorSpec describes the actor as for spawn:with:, without arguments; nil for an ordinary one. In a
	transaction it signals TransactionEffectError."
	| creation spec isDefault |
	anArray isArray ifFalse: [ ^ InvalidArgument signal: 'the arguments of an initializer are an Array' ].
	(Behavior classOf: aSafeCallable) == SafeCallable
		ifTrue: [
			aSafeCallable numArgs = anArray size
				ifFalse: [ ^ InvalidArgument signal: 'the initializer takes ', aSafeCallable numArgs printString, ' arguments and is given ', anArray size printString ] ]
		ifFalse: [ (Behavior classOf: aSafeCallable) == BlockClosure ifFalse: [ ^ InvalidArgument signal: 'an initializer is a safe callable' ] ].
	creation := ActorCreation forTheCreator.
	isDefault := (self specWithoutArguments: anActorSpec) isNil or: [ anActorSpec reporter isNil ].
	spec := ((self withDefaultReporter: anActorSpec) ifNil: [ ActorSpec named: nil ])
		withArguments: { aSafeCallable. anArray asReadOnlyCopy } asReadOnlyCopy.
	^ creation setParts: (ChangeJournal isEvaluation
		ifTrue: [ self privateCreate: ChangeJournalCarrier spec: (ChangeJournalCarrier spec: spec for: ActorCreation) reporterIsDefault: isDefault ]
		ifFalse: [ self privateCreate: ActorCreation spec: spec reporterIsDefault: isDefault ])
]

{ #category : #private }
Actor class >> specWithoutArguments: anActorSpecOrNil [
	"anActorSpecOrNil, which must be one without arguments: these come beside the initializer, and a unit takes none."
	anActorSpecOrNil isNil ifTrue: [ ^ nil ].
	(Behavior classOf: anActorSpecOrNil) == ActorSpec ifFalse: [ ^ InvalidArgument signal: 'an actor is described by an ActorSpec' ].
	anActorSpecOrNil arguments isNil ifFalse: [ ^ InvalidArgument signal: 'the ActorSpec has arguments, which are for a class in Actor spawn:with:' ].
	^ anActorSpecOrNil
]

{ #category : #private }
Actor class >> environmentOfTheEvaluation [
	"The writer and the workspace of the running evaluation, for every turn of an actor without an initialization turn (§13.3): binding, value,
	binding, value."
	| flat |
	flat := OrderedCollection new.
	(ChangeJournal environmentOf: ChangeJournal writer origin: ChangeJournal origin) do: [ :each | flat addAll: each ].
	^ flat asArray
]

{ #category : #private }
Actor class >> privateCreate: aBehaviourClass spec: anActorSpec reporterIsDefault: aBoolean [
	"The actorCreateWith primitive: as privateSpawn:spec:, and it answers the reference, the control and the handle for the
	initialization, which aBehaviourClass newActorBehaviour: decides. aBoolean says that the creator has named no reporter: the
	default one isn't told of an exception in the initialization that has been reported already."
	<primitive: #actorCreateWith>
	^ InvalidArgument signal: 'an actor is created by Actor createWith:arguments:'
]

{ #category : #private }
Actor class >> privateCreateFrom: aTransferArgument spec: anActorSpecOrNil environment: anArrayOrNil [
	"The actorCreateFrom primitive. It answers the reference, the control and the handle for the initialization."
	<primitive: #actorCreateFrom>
	^ InvalidArgument signal: 'an actor is created by Actor createFrom:'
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
