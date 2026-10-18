"I am the namespace of actor creation and of the running turn (ADR-017 E.1, G; §13): I have no
instances.

Actor spawn: aBehaviourClass spawns an actor with an unbounded mailbox; Actor spawn:
aBehaviourClass with: anActorSpec names it, bounds its mailbox (capacity: and admission: #reject
or #wait, Companion §3), selects the pool and priority of its turns (§13.3), declares its reporter
and the arguments of its behaviour (ActorSpec). Spawning creates the actor's home region, accepts
the actor and its init message, and answers the owner-bound ActorControl; the init turn — the
actor's first — evaluates aBehaviourClass newActorBehaviour: arguments (Object class >>
newActorBehaviour: answers self new), and its result is the behaviour: the actor-owned object
whose methods every later turn runs. Messages accepted before the init turn ends wait behind it
(§15.3); an init failure closes the actor and is reported. Spawning is independent creation:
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
	turn; answers its ActorControl."
	^ self privateSpawn: aBehaviourClass spec: nil
]

{ #category : #spawning }
Actor class >> spawn: aBehaviourClass with: anActorSpec [
	"Spawn an actor described by anActorSpec (name, mailbox capacity and admission, pool,
	priority, reporter, the arguments of newActorBehaviour:); answers its ActorControl. An
	argument that is not deeply shareable signals BoundaryViolation, an invalid field
	InvalidArgument, before anything exists."
	^ self privateSpawn: aBehaviourClass spec: anActorSpec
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

{ #category : #private }
Actor class >> privateSpawn: aBehaviourClass spec: anActorSpecOrNil [
	"The actorSpawn primitive (ADR-017 E.1). It signals TransactionEffectError,
	BoundaryViolation, InvalidArgument and ResourceExhausted itself, before any effect."
	<primitive: #actorSpawn>
	^ InvalidArgument signal: 'Actor spawn: takes a class and an ActorSpec or nil'
]
