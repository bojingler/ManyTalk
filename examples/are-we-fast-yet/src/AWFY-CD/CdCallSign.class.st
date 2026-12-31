"The name of an aircraft, a number.
Ported from CD/CallSign.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdCallSign,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #value ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdCallSign class >> value: aNumber [
	^ self basicNew initialize: aNumber; complete
]

{ #category : #initialization }
CdCallSign >> initialize: aNumber [
	value := aNumber
]

{ #category : #accessing }
CdCallSign >> value [
	^ value
]

{ #category : #comparing }
CdCallSign >> compareTo: other [
	^ value = other value
		ifTrue: [ 0 ]
		ifFalse: [ value < other value ifTrue: [ -1 ] ifFalse: [ 1 ] ]
]
