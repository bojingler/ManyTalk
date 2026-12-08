"I am the abstract superclass of the identity collections whose elements are ordered and
addressed by an Integer index from 1 to size: at:, at:put: and size are the subclass's
responsibility, everything else is derived. Two sequenceable collections of the same class are
= when their elements are pairwise =; this is additional identity-branch equality (spec §1.1)
and does not change allocation identity."
Class {
	#name : #SequenceableCollection,
	#superclass : #Collection,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
SequenceableCollection >> at: index [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> at: index put: anObject [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> first [
	^ self at: 1
]

{ #category : #accessing }
SequenceableCollection >> last [
	^ self at: self size
]

{ #category : #accessing }
SequenceableCollection >> allButFirst [
	^ self copyFrom: 2 to: self size
]

{ #category : #accessing }
SequenceableCollection >> allButLast [
	^ self copyFrom: 1 to: self size - 1
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject [
	^ self indexOf: anObject ifAbsent: [ 0 ]
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject ifAbsent: aBlock [
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ aBlock value
]

{ #category : #comparing }
SequenceableCollection >> = aCollection [
	self class == aCollection class ifFalse: [ ^ false ].
	self size = aCollection size ifFalse: [ ^ false ].
	1 to: self size do: [ :index | (self at: index) = (aCollection at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
SequenceableCollection >> hash [
	| var hash |
	hash := self class name hash.
	1 to: (self size min: 8) do: [ :index | hash := (hash bitXor: (self at: index) hash) * 31 bitAnd: 16r3FFFFFFF ].
	^ hash
]

{ #category : #enumerating }
SequenceableCollection >> do: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> doWithIndex: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) value: index ]
]

{ #category : #enumerating }
SequenceableCollection >> withIndexDo: aBlock [
	^ self doWithIndex: aBlock
]

{ #category : #enumerating }
SequenceableCollection >> keysAndValuesDo: aBlock [
	1 to: self size do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> reverseDo: aBlock [
	self size to: 1 by: -1 do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> collect: aBlock [
	| result |
	result := self species new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #enumerating }
SequenceableCollection >> select: aBlock [
	| selected |
	selected := OrderedCollection new.
	self do: [ :each | (aBlock value: each) ifTrue: [ selected add: each ] ].
	^ self species withAll: selected
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection collect: aBlock [
	| result |
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	result := self species new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index) value: (aCollection at: index)) ].
	^ result
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection do: aBlock [
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	1 to: self size do: [ :index | aBlock value: (self at: index) value: (aCollection at: index) ]
]

{ #category : #testing }
SequenceableCollection >> includes: anObject [
	^ (self indexOf: anObject) > 0
]

{ #category : #testing }
SequenceableCollection >> isSequenceable [
	^ true
]

{ #category : #copying }
SequenceableCollection >> copyFrom: start to: stop [
	| result |
	result := self species new: (stop - start + 1 max: 0).
	result replaceFrom: 1 to: result size with: self startingAt: start.
	^ result
]

{ #category : #copying }
SequenceableCollection >> , aCollection [
	| result |
	result := self species new: self size + aCollection size.
	result replaceFrom: 1 to: self size with: self startingAt: 1.
	result replaceFrom: self size + 1 to: result size with: aCollection startingAt: 1.
	^ result
]

{ #category : #copying }
SequenceableCollection >> copyWith: anObject [
	^ self , (Array with: anObject)
]

{ #category : #copying }
SequenceableCollection >> reversed [
	| result size |
	size := self size.
	result := self species new: size.
	1 to: size do: [ :index | result at: index put: (self at: size + 1 - index) ].
	^ result
]

{ #category : #copying }
SequenceableCollection >> replaceFrom: start to: stop with: replacement startingAt: replacementStart [
	| offset |
	offset := replacementStart - start.
	start to: stop do: [ :index | self at: index put: (replacement at: index + offset) ]
]

{ #category : #accessing }
SequenceableCollection >> swap: firstIndex with: secondIndex [
	| temp |
	temp := self at: firstIndex.
	self at: firstIndex put: (self at: secondIndex).
	self at: secondIndex put: temp
]

{ #category : #sorting }
SequenceableCollection >> sorted: sortBlock [
	"A new Array of my elements ordered by the two-argument sortBlock (true when its first
	argument may precede its second): a stable top-down merge sort over copies, so the
	receiver is never modified and a read-only literal sorts like any other sequence."
	| size half |
	size := self size.
	size <= 1 ifTrue: [ ^ Array withAll: self ].
	half := size // 2.
	^ self
		mergeSorted: ((self copyFrom: 1 to: half) sorted: sortBlock)
		with: ((self copyFrom: half + 1 to: size) sorted: sortBlock)
		using: sortBlock
]

{ #category : #private }
SequenceableCollection >> mergeSorted: left with: right using: sortBlock [
	"The stable merge of the two sorted Arrays left and right into a new Array: an element of
	left precedes an element of right unless sortBlock says the right one may not follow it."
	| result var i var j |
	result := Array new: left size + right size.
	i := 1.
	j := 1.
	1 to: result size do: [ :k |
		(j > right size or: [ i <= left size and: [ sortBlock value: (left at: i) value: (right at: j) ] ])
			ifTrue: [
				result at: k put: (left at: i).
				i := i + 1 ]
			ifFalse: [
				result at: k put: (right at: j).
				j := j + 1 ] ].
	^ result
]

{ #category : #converting }
SequenceableCollection >> readStream [
	^ ReadStream on: self
]

{ #category : #'random numbers' }
SequenceableCollection >> atRandom [
	"An element drawn from the current process's default generator (Random class >> default;
	Pharo's); an error for an empty collection."
	^ self atRandom: Random default
]

{ #category : #'random numbers' }
SequenceableCollection >> atRandom: aRandom [
	"An element drawn from aRandom."
	self isEmpty ifTrue: [ ^ self error: 'atRandom of an empty collection' ].
	^ self at: (aRandom nextInt: self size)
]

{ #category : #'random numbers' }
SequenceableCollection >> shuffled [
	"A copy with the elements in an order drawn from the current process's default generator
	(Pharo's)."
	^ self shuffledBy: Random default
]

{ #category : #'random numbers' }
SequenceableCollection >> shuffledBy: aRandom [
	"A copy with the elements in an order drawn from aRandom: Durstenfeld's Fisher-Yates shuffle,
	from the last index down to 2, each swapped with one drawn from 1 to it. A read-only receiver,
	a literal array, is its own copy: its elements are shuffled in a writable copyFrom:to:."
	| copy |
	copy := self isReadOnly ifTrue: [ self copyFrom: 1 to: self size ] ifFalse: [ self copy ].
	copy size to: 2 by: -1 do: [ :index | copy swap: index with: (aRandom nextInt: index) ].
	^ copy
]
