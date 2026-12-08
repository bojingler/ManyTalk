"Fixture of SharedCopyTest (slice WS-K72; D178): an actor behaviour whose turn copies the shared
collection a message carries — a shared region's objects cross every boundary — and answers the
copy's elements as a printString, a value a reply may carry, so that a test sees a copy made in an
actor's turn."
Class {
	#name : #SharedCopyActorFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #copying }
SharedCopyActorFixture >> printedCopyOf: aCollection [
	"The elements of aCollection's copy, made in this turn, as a String."
	^ aCollection copy asArray printString
]
