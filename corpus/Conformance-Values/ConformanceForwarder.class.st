"Fixture: an identity object that answers #forwarded to every message it does not understand
(§1.7.4, F-34.3-357): no protected selector reaches my doesNotUnderstand:."
Class {
	#name : #ConformanceForwarder,
	#superclass : #IdentityObject,
	#category : 'Conformance-Values'
}

{ #category : #'error handling' }
ConformanceForwarder >> doesNotUnderstand: aMessage [
	^ #forwarded
]
