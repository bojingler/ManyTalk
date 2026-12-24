"Fixture: an actor's behaviour that answers the argument of a request (F-34.3-377)."
Class {
	#name : #ConformanceEcho,
	#superclass : #IdentityObject,
	#category : 'Conformance-Values'
}

{ #category : #requests }
ConformanceEcho >> echo: anObject [
	^ anObject
]
