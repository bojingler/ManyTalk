"I am the contract test of ADR-010: the assertions every Iterable of both roots (Iterable in the
identity branch, ValueSequence in the value branch) must pass, written once against fixture
hooks. The hooks are newIterable (a fresh receiver holding exactly elements), elements (the
expected elements as a literal Array), isOrdered (whether do: must supply them in that order),
fixtureKind (#collection for the two repeatable tiers, #stream for the consuming one, #generator
for the consuming Generator that is not a Stream), absentElement, collectBlock and selectBlock
(domain-appropriate blocks: numbers by default, Characters for the text fixtures). I am concrete:
my own fixture is the read-only literal Array, the reference collection, so the runner never
meets an abstract test without a fixture; OrderedCollectionIterableTest, SetIterableTest,
DictionaryIterableTest, IntervalIterableTest, StringIterableTest, SymbolIterableTest,
ByteArrayIterableTest, ReadStreamIterableTest, ReadWriteStreamIterableTest,
CollectStreamIterableTest, SelectStreamIterableTest and GeneratorIterableTest override the hooks
for the other concrete classes, and since slice WS-W1.1 WeakArrayIterableTest,
WeakIdentitySetIterableTest and WeakIdentityKeyDictionaryIterableTest those of the weak tier
(ADR-023 A.5), whose elements — or keys — are identity objects the fixture holds, run as fixtures
of the second tier (fixtureKind #collection), and since slice WS-L1c BagIterableTest,
SortedCollectionIterableTest and StackIterableTest those of the three new collections. Every test fetches a fresh receiver with newIterable
whenever it needs one, because a stream fixture is consumed by its first enumeration, and
computes the expected result from the elements Array, never from the receiver."
Class {
	#name : #IterableContractTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
IterableContractTest >> newIterable [
	"A fresh receiver under test holding exactly my elements, in that order when isOrdered.
	Here the read-only literal Array itself, which is repeatable by construction."
	^ self elements
]

{ #category : #fixture }
IterableContractTest >> elements [
	"The expected elements as a read-only literal Array; distinct, so the hashed fixtures hold
	them all."
	^ #(3 1 4 5 9)
]

{ #category : #fixture }
IterableContractTest >> isOrdered [
	"Whether do: must supply the elements in the order of elements; false for hashed fixtures."
	^ true
]

{ #category : #fixture }
IterableContractTest >> fixtureKind [
	"#collection for the first two tiers of ADR-010 (isCollection, enumeration repeatable),
	#stream for the third (isStream, consumed by one enumeration), #generator for a Generator
	(consumed like a stream, neither a collection nor a stream; ADR-011 H.7)."
	^ #collection
]

{ #category : #fixture }
IterableContractTest >> isConsuming [
	"Whether one enumeration consumes the fixture (the third tier: streams and generators)."
	^ (self fixtureKind = #collection) not
]

{ #category : #fixture }
IterableContractTest >> presentElement [
	^ self elements first
]

{ #category : #fixture }
IterableContractTest >> absentElement [
	"An object of the elements' domain that is not among them."
	^ 42
]

{ #category : #fixture }
IterableContractTest >> collectBlock [
	"A block mapping an element to another of the same domain, so that kind-preserving
	collect: can rebuild the receiver's species."
	^ [ :each | each + 1 ]
]

{ #category : #fixture }
IterableContractTest >> selectBlock [
	"A predicate true for some but not all of the elements."
	^ [ :each | each > 3 ]
]

{ #category : #private }
IterableContractTest >> elementsOf: anIterable [
	"The elements anIterable supplies to do:, in that order, as an Array."
	| collected |
	collected := OrderedCollection new.
	anIterable do: [ :each | collected add: each ].
	^ collected asArray
]

{ #category : #private }
IterableContractTest >> assertElementsOf: anIterable are: anArray [
	"do: on anIterable supplies exactly anArray: in order for an ordered fixture, as a
	multiset otherwise."
	self isOrdered
		ifTrue: [ self assert: anArray equals: (self elementsOf: anIterable) ]
		ifFalse: [ self assert: anArray sorted equals: (self elementsOf: anIterable) sorted ]
]

{ #category : #private }
IterableContractTest >> assertKindOf: anIterable [
	"anIterable is iterable and of the fixture's kind: a collection or a stream, never both."
	self assert: anIterable isIterable.
	self assert: self fixtureKind = #collection equals: anIterable isCollection.
	self assert: self fixtureKind = #stream equals: anIterable isStream
]

{ #category : #private }
IterableContractTest >> firstElementOf: anIterable [
	"Return out of the do: block at the first element: a non-local return from the enumerating
	block."
	anIterable do: [ :each | ^ each ].
	^ nil
]

{ #category : #tests }
IterableContractTest >> testIsIterable [
	self assertKindOf: self newIterable.
	self deny: 42 isIterable.
	self deny: 42 isStream.
	self deny: nil isCollection
]

{ #category : #tests }
IterableContractTest >> testDoSuppliesEveryElementOnce [
	self assertElementsOf: self newIterable are: self elements
]

{ #category : #tests }
IterableContractTest >> testDoSeparatedBy [
	| supplied var separators |
	supplied := OrderedCollection new.
	separators := 0.
	self newIterable
		do: [ :each | supplied add: each ]
		separatedBy: [ separators := separators + 1 ].
	self assert: self elements size - 1 equals: separators.
	self assertElementsOf: supplied are: self elements
]

{ #category : #tests }
IterableContractTest >> testDetect [
	self
		assert: self presentElement
		equals: (self newIterable detect: [ :each | each = self presentElement ]).
	self should: [ self newIterable detect: [ :each | each = self absentElement ] ] raise: Error
]

{ #category : #tests }
IterableContractTest >> testDetectIfNone [
	self
		assert: self presentElement
		equals: (self newIterable detect: [ :each | each = self presentElement ] ifNone: [ #none ]).
	self
		assert: #none
		equals: (self newIterable detect: [ :each | each = self absentElement ] ifNone: [ #none ])
]

{ #category : #tests }
IterableContractTest >> testInjectInto [
	self
		assert: self elements size
		equals: (self newIterable inject: 0 into: [ :count :each | count + 1 ]).
	self
		assertElementsOf: (self newIterable inject: OrderedCollection new into: [ :all :each | all add: each; yourself ])
		are: self elements
]

{ #category : #tests }
IterableContractTest >> testAnySatisfy [
	self assert: (self newIterable anySatisfy: [ :each | each = self presentElement ]).
	self deny: (self newIterable anySatisfy: [ :each | each = self absentElement ])
]

{ #category : #tests }
IterableContractTest >> testAllSatisfy [
	self assert: (self newIterable allSatisfy: [ :each | self elements includes: each ]).
	self deny: (self newIterable allSatisfy: [ :each | each = self presentElement ])
]

{ #category : #tests }
IterableContractTest >> testNoneSatisfy [
	self assert: (self newIterable noneSatisfy: [ :each | each = self absentElement ]).
	self deny: (self newIterable noneSatisfy: [ :each | each = self presentElement ])
]

{ #category : #tests }
IterableContractTest >> testCount [
	self
		assert: (self elements select: self selectBlock) size
		equals: (self newIterable count: self selectBlock).
	self assert: 0 equals: (self newIterable count: [ :each | each = self absentElement ])
]

{ #category : #tests }
IterableContractTest >> testIncludes [
	self assert: (self newIterable includes: self presentElement).
	self deny: (self newIterable includes: self absentElement)
]

{ #category : #tests }
IterableContractTest >> testCollectPreservesKind [
	| collected |
	collected := self newIterable collect: self collectBlock.
	self assertKindOf: collected.
	self assertElementsOf: collected are: (self elements collect: self collectBlock)
]

{ #category : #tests }
IterableContractTest >> testSelectPreservesKind [
	| selected |
	selected := self newIterable select: self selectBlock.
	self assertKindOf: selected.
	self assertElementsOf: selected are: (self elements select: self selectBlock)
]

{ #category : #tests }
IterableContractTest >> testRejectPreservesKind [
	| rejected |
	rejected := self newIterable reject: self selectBlock.
	self assertKindOf: rejected.
	self assertElementsOf: rejected are: (self elements reject: self selectBlock)
]

{ #category : #tests }
IterableContractTest >> testRepeatability [
	"The tiers of ADR-010: a value sequence or an unmutated owned collection supplies the same
	elements twice; a stream supplies nothing the second time and is at its end."
	| iterable first second |
	iterable := self newIterable.
	first := self elementsOf: iterable.
	second := self elementsOf: iterable.
	self isConsuming
		ifTrue: [
			self assert: #() equals: second.
			self assert: iterable atEnd ]
		ifFalse: [ self assert: first equals: second ]
]

{ #category : #tests }
IterableContractTest >> testNonLocalReturnOutOfDo [
	"Returning out of the block leaves a collection intact and a stream positioned after the
	element it supplied."
	| iterable |
	iterable := self newIterable.
	self assert: (self elements includes: (self firstElementOf: iterable)).
	self isConsuming
		ifTrue: [ self assertElementsOf: iterable are: self elements allButFirst ]
		ifFalse: [ self assertElementsOf: iterable are: self elements ]
]
