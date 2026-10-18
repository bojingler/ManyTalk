"I am one accepted message between its acceptance and the start of its turn (ADR-017 A.1, C.1,
C.5): the selector, the arguments the runtime copied at acceptance, the kind (#init, #send or
#request) and the sender's pid as a trace link (§13.3). I am runtime-protected
(mt_core::layout::actor_message) and never answered to the sender, who can neither read nor change
an accepted message (§15.2).

I am the receiver of every turn's entry send: the runtime starts the turn's fresh process with
runOn: aTarget — the behaviour, or for the init message the behaviour class — which arrives at
the runtime-internal checkpoint #actorTurnStarted, performs the message on aTarget, and arrives at
#actorTurnEnded after the method and its cleanups. A method that answers the behaviour itself
answers the actor's reference instead (Actor current; ADR-017 open question 12): Smalltalk
methods without an explicit return answer self, and the behaviour is actor-owned, so a request's
reply could never carry it."
Class {
	#name : #ActorMessage,
	#superclass : #IdentityObject,
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorMessage class >> new [
	"Messages are created by the actorSend and actorSpawn primitives at acceptance, never directly."
	^ self shouldNotImplement
]

{ #category : #running }
ActorMessage >> runOn: aTarget [
	"The entry of a turn (ADR-017 C.1, C.5): perform me on aTarget between the checkpoints
	#actorTurnStarted and #actorTurnEnded; the behaviour answered as a result becomes the actor's
	reference."
	| result |
	Checkpoint reach: #actorTurnStarted.
	result := [ self privateRunOn: aTarget ] ensure: [ Checkpoint reach: #actorTurnEnded ].
	result == aTarget ifTrue: [ ^ Actor current ].
	^ result
]

{ #category : #private }
ActorMessage >> privateRunOn: aTarget [
	"The actorMessageRun primitive: a flat re-dispatch of my selector with my arguments to
	aTarget (like perform:withArguments:, over my runtime-protected argument Array)."
	<primitive: #actorMessageRun>
	self primitiveFailed
]

{ #category : #printing }
ActorMessage >> printOn: aStream [
	aStream nextPutAll: 'an ActorMessage'
]
