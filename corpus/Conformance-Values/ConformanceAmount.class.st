"An application's subclass of a core value class: a value class with an equality domain of its own
(§1.7.2), whose instances answer true to isNumber and are no members of the numeric domain, hence no
elements of an array literal. ArrayLiteralTest uses it."
Class {
	#name : #ConformanceAmount,
	#superclass : #Number,
	#kind : #value,
	#fields : [ #amount ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceAmount class >> amount: anInteger [
	^ self fromFields: { anInteger }
]
