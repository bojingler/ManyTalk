"I am an unordered collection of distinct objects, distinct by = and hash. nil cannot be an
element. Adding an object that is already present leaves me unchanged."
Class {
	#name : #Set,
	#superclass : #HashedCollection,
	#category : 'Kernel-Collections'
}

{ #category : #private }
Set >> keyOfSlot: slotContents [
	^ slotContents
]

{ #category : #adding }
Set >> add: anObject [
	| index |
	anObject isNil ifTrue: [ ^ self error: 'nil cannot be an element of a Set' ].
	index := self scanFor: anObject.
	(array at: index) isNil ifTrue: [
		array at: index put: anObject.
		tally := tally + 1.
		self fullCheck ].
	^ anObject
]

{ #category : #removing }
Set >> remove: anObject ifAbsent: aBlock [
	| index |
	anObject isNil ifTrue: [ ^ aBlock value ].
	index := self scanFor: anObject.
	(array at: index) isNil ifTrue: [ ^ aBlock value ].
	self removeSlotAt: index.
	^ anObject
]

{ #category : #testing }
Set >> includes: anObject [
	anObject isNil ifTrue: [ ^ false ].
	^ (array at: (self scanFor: anObject)) notNil
]

{ #category : #enumerating }
Set >> do: aBlock [
	array do: [ :each | each ifNotNil: [ aBlock value: each ] ]
]

{ #category : #converting }
Set >> asSet [
	^ self
]

{ #category : #copying }
Set >> deepCopyMembersInto: aSet in: copies [
	"Each member by its deep copy, asked of copies (DeepCopies >> copyOfMember:of:, where a class
	extension may defer it)."
	self do: [ :each | aSet add: (copies copyOfMember: each of: aSet) ]
]
