Extension { #name : #Object }

{ #category : #'*Kernel-Actors' }
Object class >> newActorBehaviour: arguments [
	"The behaviour of an actor spawned with the receiver as its behaviour class (ADR-017 E.1):
	evaluated by the actor's init turn, so the behaviour and everything it builds are
	actor-owned. arguments is the deeply shareable value of ActorSpec arguments:, or nil; the
	default ignores it and answers a new instance. A class that needs its arguments overrides
	this."
	^ self new
]

{ #category : #'*Kernel-Actors' }
Object >> actorFailure: anActorFailureReport [
	"The message a reporter receives (§15.4; ADR-017 C.6): the default records nothing. A
	behaviour that is spawned as some actor's reporter overrides this."
	^ self
]
