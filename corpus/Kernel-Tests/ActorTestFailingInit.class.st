"Fixture of ActorTest (ADR-017 E.1): a behaviour class whose init turn fails, so the actor closes
and terminates right after it was spawned."
Class {
	#name : #ActorTestFailingInit,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ActorTestFailingInit class >> newActorBehaviour: arguments [
	^ self error: 'the init turn failed'
]
