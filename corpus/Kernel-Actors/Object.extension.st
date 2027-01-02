Extension { #name : #Object }

{ #category : #'*Kernel-Actors' }
Object class >> newActorBehaviour: arguments [
	"The method that a class defines to set up its actor: the behaviour of an actor spawned with the receiver as its behaviour class
	(ADR-017 E.1), evaluated by the actor's init turn, so the behaviour and everything it builds are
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

{ #category : #'*Kernel-Actors' }
Object >> acceptsActorMessage: aSelector [
	"Whether, as an actor's behaviour, I take a turn of aSelector (ADR-017's amendment on an
	actor's protocol, slice WS-MV6): a turn performs its selector on me by a flat re-dispatch, so that
	without this every method I have — instVarAt:put:, perform:with:, a private one of my class —
	answers whoever holds my actor's reference. The default takes every selector; a service whose
	reference a program can reach — the change notifier, the package manager, the Transcript, the
	change journal's recorder, the listener, the sources writer — overrides this with its
	protocol, so that a turn of any other selector fails before any of my methods runs
	(ActorMessage >> runOn:)."
	^ true
]
