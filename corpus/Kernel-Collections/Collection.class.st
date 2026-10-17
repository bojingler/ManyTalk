"I am the abstract root of the owned, mutable identity collections. Every instance lives in one
owned region (spec §4.3); enumeration is sequential in the enumerating process; the callback
blocks are ordinary local block input (§6.9.11), invoked synchronously, never boundary-invoked.
Subclasses implement do:, add: and remove:ifAbsent:; everything else is derived from do: unless a
subclass has something faster. Element equality in includes:, remove:ifAbsent: and friends is =
(the hashed collections use hash and =; the identity variants identityHash and ==)."
Class {
	#name : #Collection,
	#superclass : #IdentityObject,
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
Collection >> do: aBlock [
	self subclassResponsibility
]

{ #category : #enumerating }
Collection >> do: aBlock separatedBy: separatorBlock [
	| first |
	first := true.
	self do: [ :each |
		first ifTrue: [ first := false ] ifFalse: [ separatorBlock value ].
		aBlock value: each ]
]

{ #category : #enumerating }
Collection >> collect: aBlock [
	| result |
	result := self species new.
	self do: [ :each | result add: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
Collection >> select: aBlock [
	| result |
	result := self species new.
	self do: [ :each | (aBlock value: each) ifTrue: [ result add: each ] ].
	^ result
]

{ #category : #enumerating }
Collection >> reject: aBlock [
	^ self select: [ :each | (aBlock value: each) not ]
]

{ #category : #enumerating }
Collection >> detect: aBlock [
	^ self detect: aBlock ifNone: [ self error: 'Element not found' ]
]

{ #category : #enumerating }
Collection >> detect: aBlock ifNone: exceptionBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
Collection >> inject: initialValue into: aBlock [
	| accumulator |
	accumulator := initialValue.
	self do: [ :each | accumulator := aBlock value: accumulator value: each ].
	^ accumulator
]

{ #category : #enumerating }
Collection >> anySatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
Collection >> allSatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
Collection >> count: aBlock [
	^ self inject: 0 into: [ :sum :each | (aBlock value: each) ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #accessing }
Collection >> size [
	| count |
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
Collection >> includes: anObject [
	^ self anySatisfy: [ :each | each = anObject ]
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
	| result index |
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
