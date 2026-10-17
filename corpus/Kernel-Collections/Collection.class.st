"I am the abstract root of the owned, mutable identity collections, under Iterable (ADR-010).
Every instance lives in one owned region (spec §4.3); enumeration is sequential in the
enumerating process; the callback blocks are ordinary local block input (§6.9.11), invoked
synchronously, never boundary-invoked. My do: is an immutable read of the receiver, so the
derived protocol inherited from Iterable (detect:, inject:into:, includes:, ...) is an immutable
read too and enumeration is repeatable while I am not mutated: the second tier of the contract.
Subclasses implement do:, add: and remove:ifAbsent:; everything else is derived from do: unless
a subclass has something faster. collect: and select: answer collections of my species. What
the contract leaves out lives here: size, isEmpty, notEmpty, anyOne, add:/remove:, the
conversions, readStream and sorted:. Element equality in includes:, remove:ifAbsent: and
friends is = (the hashed collections use hash and =; the identity variants identityHash and
==)."
Class {
	#name : #Collection,
	#superclass : #Iterable,
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Collection class >> with: anObject [
	^ self new add: anObject; yourself
]

{ #category : #'instance creation' }
Collection class >> with: firstObject with: secondObject [
	^ self new add: firstObject; add: secondObject; yourself
]

{ #category : #'instance creation' }
Collection class >> with: firstObject with: secondObject with: thirdObject [
	^ self new add: firstObject; add: secondObject; add: thirdObject; yourself
]

{ #category : #'instance creation' }
Collection class >> withAll: aCollection [
	^ self new addAll: aCollection; yourself
]

{ #category : #adding }
Collection >> add: anObject [
	self subclassResponsibility
]

{ #category : #adding }
Collection >> addAll: aCollection [
	aCollection do: [ :each | self add: each ].
	^ aCollection
]

{ #category : #removing }
Collection >> remove: anObject [
	^ self remove: anObject ifAbsent: [ self error: 'Object is not in the collection' ]
]

{ #category : #removing }
Collection >> remove: anObject ifAbsent: aBlock [
	self subclassResponsibility
]

{ #category : #removing }
Collection >> removeAll: aCollection [
	aCollection do: [ :each | self remove: each ].
	^ aCollection
]

{ #category : #enumerating }
Collection >> collect: aBlock [
	"A new collection of my species holding aBlock's result for each element (ADR-010:
	collections preserve their kind). An immutable read of the receiver."
	| result |
	result := self species new.
	self do: [ :each | result add: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
Collection >> select: aBlock [
	"A new collection of my species holding the elements for which aBlock answers true. An
	immutable read of the receiver."
	| result |
	result := self species new.
	self do: [ :each | (aBlock value: each) ifTrue: [ result add: each ] ].
	^ result
]

{ #category : #accessing }
Collection >> size [
	"The number of elements; counted through do: unless a subclass knows. Not part of the
	Iterable contract (ADR-010): streams have no size."
	| var count |
	count := 0.
	self do: [ :each | count := count + 1 ].
	^ count
]

{ #category : #accessing }
Collection >> anyOne [
	self do: [ :each | ^ each ].
	^ self error: 'Collection is empty'
]

{ #category : #testing }
Collection >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
Collection >> notEmpty [
	^ self isEmpty not
]

{ #category : #testing }
Collection >> isEmptyOrNil [
	^ self isEmpty
]

{ #category : #testing }
Collection >> occurrencesOf: anObject [
	^ self count: [ :each | each = anObject ]
]

{ #category : #testing }
Collection >> isCollection [
	^ true
]

{ #category : #testing }
Collection >> isSequenceable [
	^ false
]

{ #category : #accessing }
Collection >> species [
	^ self class
]

{ #category : #copying }
Collection >> copyWith: anObject [
	^ self copy add: anObject; yourself
]

{ #category : #sorting }
Collection >> sorted: sortBlock [
	"A new Array of my elements ordered by the two-argument sortBlock, which answers true when
	its first argument may precede its second; a stable merge sort. Pure with respect to the
	receiver: nothing is sorted in place (SortedCollection and sort: are compatibility-parcel
	candidates, docs/compatibility-plan.md)."
	^ self asArray sorted: sortBlock
]

{ #category : #sorting }
Collection >> sorted [
	"A new Array of my elements in ascending order of <=."
	^ self sorted: [ :a :b | a <= b ]
]

{ #category : #converting }
Collection >> asArray [
	| result var index |
	result := Array new: self size.
	index := 0.
	self do: [ :each | result at: (index := index + 1) put: each ].
	^ result
]

{ #category : #converting }
Collection >> asOrderedCollection [
	^ OrderedCollection withAll: self
]

{ #category : #converting }
Collection >> asSet [
	^ Set withAll: self
]

{ #category : #converting }
Collection >> asIdentitySet [
	^ IdentitySet withAll: self
]

{ #category : #printing }
Collection >> printOn: aStream [
	super printOn: aStream.
	self printElementsOn: aStream
]

{ #category : #printing }
Collection >> printElementsOn: aStream [
	aStream nextPut: $(.
	self do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]
