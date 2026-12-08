"I am the abstract value root of the immutable indexable sequences: Interval here, String,
Symbol and ByteArray in Kernel-Text (spec §33.1 distinguishes immutable sequences from the
owned mutable collections, which descend from Collection). I am the value-branch root of the
Iterable contract (ADR-010): the specification puts every object in exactly one branch (§1), so
I cannot share a superclass with Iterable and repeat its protocol method by method instead, the
same dozen methods defined in terms of do: (do:separatedBy:, detect:, detect:ifNone:,
inject:into:, anySatisfy:, allSatisfy:, noneSatisfy:, count:, includes:, reject:); the shared
contract test IterableContractTest keeps the two roots aligned. Being a value, my do: is pure
and enumeration is always repeatable: the first tier of the contract. Subclasses implement at:
and size (and species, the class that withAll: builds results with); collect: and select:
answer new sequences (isCollection is true). Being values, my instances have no at:put:;
derived sequences are new values built through the species' builder."
Class {
	#name : #ValueSequence,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
ValueSequence >> at: index [
	self subclassResponsibility
]

{ #category : #accessing }
ValueSequence >> size [
	self subclassResponsibility
]

{ #category : #accessing }
ValueSequence >> species [
	"The class whose withAll: builds derived sequences; Array unless a subclass can rebuild
	itself."
	^ Array
]

{ #category : #accessing }
ValueSequence >> first [
	^ self at: 1
]

{ #category : #accessing }
ValueSequence >> last [
	^ self at: self size
]

{ #category : #accessing }
ValueSequence >> indexOf: anObject [
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #enumerating }
ValueSequence >> do: aBlock [
	"Evaluate aBlock with each element in index order. Pure: the required method of the
	Iterable contract, always repeatable."
	1 to: self size do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> do: aBlock separatedBy: separatorBlock [
	"Evaluate aBlock with each element and separatorBlock between consecutive elements (as
	Iterable >> do:separatedBy:)."
	| var first |
	first := true.
	self do: [ :each |
		first ifTrue: [ first := false ] ifFalse: [ separatorBlock value ].
		aBlock value: each ]
]

{ #category : #enumerating }
ValueSequence >> doWithIndex: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) value: index ]
]

{ #category : #enumerating }
ValueSequence >> keysAndValuesDo: aBlock [
	1 to: self size do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> reverseDo: aBlock [
	self size to: 1 by: -1 do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> collect: aBlock [
	"An Array of the results; String overrides to answer a String."
	| result |
	result := Array new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> select: aBlock [
	| selected |
	selected := OrderedCollection new.
	self do: [ :each | (aBlock value: each) ifTrue: [ selected add: each ] ].
	^ self species withAll: selected
]

{ #category : #enumerating }
ValueSequence >> reject: aBlock [
	^ self select: [ :each | (aBlock value: each) not ]
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock ifNone: exceptionBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock [
	^ self detect: aBlock ifNone: [ self error: 'Element not found' ]
]

{ #category : #enumerating }
ValueSequence >> inject: initialValue into: aBlock [
	| var accumulator |
	accumulator := initialValue.
	self do: [ :each | accumulator := aBlock value: accumulator value: each ].
	^ accumulator
]

{ #category : #enumerating }
ValueSequence >> with: aCollection collect: aBlock [
	| result |
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	result := Array new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index) value: (aCollection at: index)) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> anySatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
ValueSequence >> allSatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
ValueSequence >> noneSatisfy: aBlock [
	"Whether aBlock answers false for every element (vacuously when there is none); stops at
	the first true (as Iterable >> noneSatisfy:)."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
ValueSequence >> count: aBlock [
	^ self inject: 0 into: [ :sum :each | (aBlock value: each) ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #testing }
ValueSequence >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
ValueSequence >> notEmpty [
	^ self size > 0
]

{ #category : #testing }
ValueSequence >> isEmptyOrNil [
	^ self isEmpty
]

{ #category : #testing }
ValueSequence >> includes: anObject [
	^ (self indexOf: anObject) > 0
]

{ #category : #testing }
ValueSequence >> isCollection [
	"True: a value sequence is a repeatable collection in the sense of ADR-010, though not a
	Collection by class."
	^ true
]

{ #category : #testing }
ValueSequence >> isIterable [
	^ true
]

{ #category : #testing }
ValueSequence >> isStream [
	^ false
]

{ #category : #testing }
ValueSequence >> isSequenceable [
	^ true
]

{ #category : #testing }
ValueSequence >> beginsWith: aSequence [
	aSequence size > self size ifTrue: [ ^ false ].
	1 to: aSequence size do: [ :index | (self at: index) = (aSequence at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
ValueSequence >> endsWith: aSequence [
	| offset |
	offset := self size - aSequence size.
	offset < 0 ifTrue: [ ^ false ].
	1 to: aSequence size do: [ :index | (self at: offset + index) = (aSequence at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #copying }
ValueSequence >> copyFrom: start to: stop [
	| selected |
	selected := OrderedCollection new.
	start to: stop do: [ :index | selected add: (self at: index) ].
	^ self species withAll: selected
]

{ #category : #copying }
ValueSequence >> , aSequence [
	| joined |
	joined := OrderedCollection new.
	self do: [ :each | joined add: each ].
	aSequence do: [ :each | joined add: each ].
	^ self species withAll: joined
]

{ #category : #copying }
ValueSequence >> copyWith: anObject [
	^ self , (Array with: anObject)
]

{ #category : #copying }
ValueSequence >> allButFirst [
	^ self copyFrom: 2 to: self size
]

{ #category : #copying }
ValueSequence >> allButLast [
	^ self copyFrom: 1 to: self size - 1
]

{ #category : #copying }
ValueSequence >> reversed [
	| reversed |
	reversed := OrderedCollection new.
	self reverseDo: [ :each | reversed add: each ].
	^ self species withAll: reversed
]

{ #category : #converting }
ValueSequence >> asArray [
	^ Array withAll: self
]

{ #category : #converting }
ValueSequence >> asOrderedCollection [
	^ OrderedCollection withAll: self
]

{ #category : #converting }
ValueSequence >> asSet [
	^ Set withAll: self
]

{ #category : #converting }
ValueSequence >> readStream [
	^ ReadStream on: self
]

{ #category : #printing }
ValueSequence >> printElementsOn: aStream [
	aStream nextPut: $(.
	self do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]

{ #category : #'random numbers' }
ValueSequence >> atRandom [
	"An element drawn from the current process's default generator (Random class >> default;
	Pharo's); an error for an empty sequence."
	^ self atRandom: Random default
]

{ #category : #'random numbers' }
ValueSequence >> atRandom: aRandom [
	"An element drawn from aRandom."
	self isEmpty ifTrue: [ ^ self error: 'atRandom of an empty sequence' ].
	^ self at: (aRandom nextInt: self size)
]

{ #category : #'random numbers' }
ValueSequence >> shuffled [
	"A sequence of the species with the elements in an order drawn from the current process's
	default generator (Pharo's)."
	^ self shuffledBy: Random default
]

{ #category : #'random numbers' }
ValueSequence >> shuffledBy: aRandom [
	"A sequence of the species with the elements in an order drawn from aRandom, as
	SequenceableCollection >> shuffledBy: draws it."
	^ self species withAll: (self asArray shuffledBy: aRandom)
]
