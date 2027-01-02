"I am an OrderedCollection kept in the order of my sort block, a two-argument block that answers
true when its first argument may precede its second — [ :a :b | a <= b ] unless I am given
another (ANSI's <SortedCollection> and its factory, Pharo's and VisualWorks'). add: inserts an
element where the block puts it, found by a binary search, after the elements it may follow, so
that with a block like <= elements the block does not order keep the order they were added in;
addAll: of more than four elements sorts once, by Array's stable merge (sorted:), my elements
first; sortBlock: re-sorts me.

The positions are mine to choose: at:put:, addFirst:, addLast:, add:beforeIndex: and
addAll:beforeIndex: refuse (shouldNotImplement), and with them every positional add and
replacement an OrderedCollection derives from them, while the removals, first, last, indexOf:
and the enumeration are an OrderedCollection's. What keeps my elements — select:, reject:,
copyFrom:to:, copyWith:, , and the four copyReplace… refinements (ANSI) — answers a
SortedCollection with my sort block, its elements sorted by it; what makes new elements or
another order — collect:, with:collect:, withIndexCollect:, flatCollect:, reverse, reversed,
shuffled — answers an OrderedCollection, which the block may not order (ANSI's collect:);
asSortedCollection answers a copy with my sort block (ANSI's refinement).

I am an owned identity collection (D168, compatibility row 19; slice WS-L1c) and my block an
ordinary block, evaluated by add: in the adding process. In ascending order I hold no block, so that I
can lie in a shared region; with an ordinary block I can't, and with a safe callable I can. Every update is a store into my own
storage: inside a transaction it is the attempt's, rolled back when the attempt aborts (§17.4).
Nothing in the kernel sorts in place: sorted: answers a new sequence, and in-place sort: stays
the compatibility parcel's."
Class {
	#name : #SortedCollection,
	#superclass : #OrderedCollection,
	#instVars : [ 'sortBlock' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
SortedCollection class >> new: capacity [
	"An empty SortedCollection in ascending order of <= (ANSI)."
	^ self new: capacity sortBlock: nil
]

{ #category : #'instance creation' }
SortedCollection class >> sortBlock: aBlock [
	"An empty SortedCollection ordered by aBlock, which answers true when its first argument may
	precede its second (ANSI)."
	^ self new: 8 sortBlock: aBlock
]

{ #category : #private }
SortedCollection class >> new: capacity sortBlock: aBlockOrNil [
	^ (self basicNew setCapacity: (capacity max: 4)) setSortBlock: aBlockOrNil; yourself
]

{ #category : #initialization }
SortedCollection >> setSortBlock: aBlockOrNil [
	"nil for the ascending order: a block belongs to its process, and one in me would keep me out of a shared region."
	sortBlock := aBlockOrNil
]

{ #category : #accessing }
SortedCollection >> sortBlock [
	"The block that orders me (ANSI)."
	^ sortBlock ifNil: [ [ :a :b | a <= b ] ]
]

{ #category : #accessing }
SortedCollection >> sortBlock: aBlock [
	"Order my elements by aBlock from now on, re-sorting them now (ANSI)."
	| sorted |
	sorted := self asArray sorted: aBlock.
	sortBlock := aBlock.
	self refillWith: sorted
]

{ #category : #adding }
SortedCollection >> add: newObject [
	"Insert newObject after the elements my sort block lets precede it, found by a binary search;
	answer newObject (ANSI)."
	^ self insert: newObject beforeIndex: (self indexForInserting: newObject)
]

{ #category : #adding }
SortedCollection >> addAll: aCollection [
	"Add aCollection's elements; answer aCollection. Up to four are inserted one by one, more by
	one stable sort of my elements followed by theirs, so that each lands where add: would put
	it."
	| incoming |
	incoming := Array withAll: aCollection.
	incoming size <= 4 ifTrue: [
		incoming do: [ :each | self add: each ].
		^ aCollection ].
	self refillWith: (self asArray , incoming sorted: self sortBlock).
	^ aCollection
]

{ #category : #adding }
SortedCollection >> addFirst: anObject [
	"My sort block chooses the position (ANSI)."
	^ self shouldNotImplement
]

{ #category : #adding }
SortedCollection >> addLast: anObject [
	"My sort block chooses the position (ANSI)."
	^ self shouldNotImplement
]

{ #category : #adding }
SortedCollection >> add: anObject beforeIndex: index [
	"My sort block chooses the position."
	^ self shouldNotImplement
]

{ #category : #adding }
SortedCollection >> addAll: newObjects beforeIndex: index [
	"My sort block chooses the positions."
	^ self shouldNotImplement
]

{ #category : #accessing }
SortedCollection >> at: index put: anObject [
	"My sort block chooses the position (ANSI)."
	^ self shouldNotImplement
]

{ #category : #enumerating }
SortedCollection >> collect: aBlock [
	"An OrderedCollection of aBlock's values for my elements, in my order, which my sort block may
	not order (ANSI)."
	| result |
	result := OrderedCollection new: self size.
	self do: [ :each | result addLast: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
SortedCollection >> select: aBlock [
	"A SortedCollection with my sort block holding my elements for which aBlock answers true."
	| result |
	result := self copyEmpty.
	self do: [ :each | (aBlock value: each) ifTrue: [ result appendInOrder: each ] ].
	^ result
]

{ #category : #enumerating }
SortedCollection >> flatCollect: aBlock [
	"An OrderedCollection, as collect: answers one."
	^ self asOrderedCollection flatCollect: aBlock
]

{ #category : #copying }
SortedCollection >> copyFrom: start to: stop [
	"A SortedCollection with my sort block holding my elements from start to stop."
	| result |
	result := self copyEmpty.
	start to: stop do: [ :index | result appendInOrder: (self at: index) ].
	^ result
]

{ #category : #copying }
SortedCollection >> reversed [
	"An OrderedCollection of my elements in the reverse order, which my sort block may not
	order (ANSI's reverse)."
	| result |
	result := OrderedCollection new: self size.
	self reverseDo: [ :each | result addLast: each ].
	^ result
]

{ #category : #'random numbers' }
SortedCollection >> shuffledBy: aRandom [
	"An OrderedCollection of my elements in an order drawn from aRandom."
	^ self asOrderedCollection shuffledBy: aRandom
]

{ #category : #converting }
SortedCollection >> asOrderedCollection [
	"An OrderedCollection of my elements in my order."
	^ OrderedCollection withAll: self
]

{ #category : #converting }
SortedCollection >> asSortedCollection [
	"A copy with my sort block (ANSI's refinement)."
	^ self copy
]

{ #category : #private }
SortedCollection >> speciesWithAll: aCollection [
	"A SortedCollection with my sort block holding aCollection's elements, sorted by it: what
	copyReplaceAll:with: and the other copyReplace… forms, groupedBy:, intersection: and union:
	answer."
	^ self copyEmpty addAll: aCollection; yourself
]

{ #category : #private }
SortedCollection >> copyEmpty [
	"An empty SortedCollection with my sort block."
	^ self class new: 8 sortBlock: sortBlock
]

{ #category : #private }
SortedCollection >> appendInOrder: anObject [
	"Add anObject after my last element, which my sort block lets precede it: the caller adds
	elements in my order."
	^ super addLast: anObject
]

{ #category : #private }
SortedCollection >> indexForInserting: newObject [
	"The index before which newObject goes: after every element my sort block lets precede it."
	| var low var high precedes |
	precedes := self sortBlock.
	low := 1.
	high := self size.
	[ low <= high ] whileTrue: [
		| middle |
		middle := low + high // 2.
		(precedes value: (array at: firstIndex + middle - 1) value: newObject)
			ifTrue: [ low := middle + 1 ]
			ifFalse: [ high := middle - 1 ] ].
	^ low
]

{ #category : #private }
SortedCollection >> refillWith: anArray [
	"Hold exactly anArray's elements in its order, which is my sort block's."
	self setCapacity: (anArray size * 2 max: 8).
	array replaceFrom: firstIndex to: firstIndex + anArray size - 1 with: anArray startingAt: 1.
	lastIndex := firstIndex + anArray size - 1
]
