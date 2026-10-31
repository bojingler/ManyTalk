"Fixture of ActorReclamationTest (ADR-023 D.4; slice WS-W2.3): an actor behaviour that remembers
one other actor's reference in its own state — so that two idle actors can hold nothing but each
other's references — and whose init turn, given a shared flag as its spawn arguments, runs until
the flag's first cell is no longer 0, so that a test can keep an actor in its init turn. Its
turns record nothing; a test observes the actors through RuntimeDiagnostics actors."
Class {
	#name : #ActorReclamationFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'peer' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ActorReclamationFixture class >> newActorBehaviour: aFlagOrNil [
	"The init turn: with a flag (a SharedStorage), it yields until the flag's first cell is set."
	aFlagOrNil isNil ifFalse: [ [ (aFlagOrNil at: 1) = 0 ] whileTrue: [ Processor yield ] ].
	^ self new
]

{ #category : #remembering }
ActorReclamationFixture >> remember: anActorReference [
	"Keeps anActorReference in the actor's own state."
	peer := anActorReference
]

{ #category : #accessing }
ActorReclamationFixture >> peer [
	"The reference remembered last, or nil."
	^ peer
]
