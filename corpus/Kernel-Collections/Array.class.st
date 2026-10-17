"I am the fixed-size identity collection of arbitrary objects, an owned mutable object in the
allocation domain of my creator. A literal array #(1 2 3) is a read-only instance (ADR-004,
spec §19.11.4 immutable-content identity object): at:put: rejects the store with
ImmutableError, isReadOnly answers true, and copy answers an ordinary writable Array. Brace
arrays { a. b } compile to Array with:... sends and are writable."
Class {
	#name : #Array,
	#superclass : #ArrayedCollection,
	#type : #variable,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
Array >> at: index [
	^ self basicAt: index
]

{ #category : #accessing }
Array >> at: index put: anObject [
	^ self basicAt: index put: anObject
]

{ #category : #testing }
Array >> isArray [
	^ true
]

{ #category : #converting }
Array >> asArray [
	^ self
]

{ #category : #printing }
Array >> printOn: aStream [
	aStream nextPut: $#.
	self printElementsOn: aStream
]
