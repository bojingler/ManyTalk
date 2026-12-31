"A set in a list: an element is looked for from the first on.
Ported from Core/SomSet.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomSet,
	#superclass : #IdentityObject,
	#instVars : [ #items ],
	#category : 'AWFY-Core'
}

{ #category : #initialization }
SomSet >> initialize [
	items := SomVector new: 10
]

{ #category : #adding }
SomSet >> add: anObject [
	(self contains: anObject) ifFalse: [ items append: anObject ]
]

{ #category : #testing }
SomSet >> contains: anObject [
	^ self hasSome: [ :each | each = anObject ]
]

{ #category : #enumerating }
SomSet >> forEach: aBlock [
	items forEach: aBlock
]

{ #category : #enumerating }
SomSet >> hasSome: aBlock [
	^ items hasSome: aBlock
]

{ #category : #accessing }
SomSet >> size [
	^ items size
]
