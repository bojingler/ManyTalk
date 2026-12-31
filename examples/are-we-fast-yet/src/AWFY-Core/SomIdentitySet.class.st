"A set that holds each object once, whatever other object is equal to it.
Ported from Core/SomIdentitySet.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomIdentitySet,
	#superclass : #SomSet,
	#category : 'AWFY-Core'
}

{ #category : #testing }
SomIdentitySet >> contains: anObject [
	^ self hasSome: [ :each | each == anObject ]
]
