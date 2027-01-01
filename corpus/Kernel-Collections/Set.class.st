"I am an unordered collection of distinct objects, distinct by = and hash. nil cannot be an
element. Adding an object that is already present leaves me unchanged.

Two of us are equal when we have one class and equal elements, in whatever order (Pharo's), as two
Dictionaries are. So a Set that changes while it is a key or an element of another collection is not
found there any more, as an OrderedCollection is not, until the collection is sent rehash."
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

{ #category : #comparing }
Set >> = aSet [
	"Same class and the same elements, in whatever order (§1.1's additional equality, as Dictionary's
	and Pharo's). The sizes are compared first: two of unequal size cost no walk. aSet finds my
	elements as it finds its own, an IdentitySet by identity."
	self == aSet ifTrue: [ ^ true ].
	self class == aSet class ifFalse: [ ^ false ].
	self size = aSet size ifFalse: [ ^ false ].
	self do: [ :each | (aSet includes: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
Set >> hash [
	"One that no order changes, of every element; an IdentitySet's reads none of them. A Set that
	holds itself has none that ends, as an OrderedCollection that does."
	| var hash |
	hash := self size.
	self do: [ :each | hash := hash bitXor: (self hashOf: each) ].
	^ hash bitAnd: 16r3FFFFFFF
]

{ #category : #enumerating }
Set >> do: aBlock [
	self slotsDo: aBlock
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
