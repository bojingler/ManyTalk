"Fixture of TranscriptServiceTest, SystemChangeNotifierTest and CodeRegistryTest (ADR-014 §5, ADR-017 J; ADR-035 K.2): an actor behaviour subscribed to a system service, or a dependent of a code aspect. It records what the service publishes — transcriptOutput: aString, systemChanged: aSystemChange, and update: aKind with: aParameter from: aModel as the read-only { aKind. aParameter. aModel } — into a SharedReference given as its spawn arguments, cell 1 the count and the cells after it the entries, so a test reads from outside the actor what reached it."
Class {
	#name : #ServiceSubscriberFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ServiceSubscriberFixture class >> newActorBehaviour: aLog [
	^ self new setLog: aLog
]

{ #category : #initialization }
ServiceSubscriberFixture >> setLog: aLog [
	log := aLog
]

{ #category : #recording }
ServiceSubscriberFixture >> note: anObject [
	"Append anObject to the log while it has room (one writer: the actor's one active turn)."
	| n |
	n := (log at: 1) + 1.
	n + 1 > log size ifTrue: [ ^ self ].
	log at: n + 1 put: anObject.
	log at: 1 put: n
]

{ #category : #subscribing }
ServiceSubscriberFixture >> transcriptOutput: aString [
	"What the Transcript service sends an actor subscriber."
	self note: aString
]

{ #category : #subscribing }
ServiceSubscriberFixture >> systemChanged: aSystemChange [
	"What SystemChangeNotifier sends an actor subscriber."
	self note: aSystemChange
]

{ #category : #dependents }
ServiceSubscriberFixture >> update: aKind with: aParameter from: aModel [
	"What the dependency registry sends an actor dependent (ADR-035 K.2; slice WS-MV1)."
	self note: { aKind. aParameter. aModel } asReadOnlyCopy
]
