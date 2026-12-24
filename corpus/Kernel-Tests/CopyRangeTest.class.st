"copyFrom:to: and what is made with it, first:, last:, allButFirst: and allButLast:, at the edges of a
sequence and far beyond them, over three elements in each kind of sequence of both branches. A range
without an index (stop < start) is copied as an empty collection, wherever it lies. An index that the
sequence does not have is SubscriptOutOfBounds for the first such index of the range (ANSI
copyFrom:to:), whatever its size, and before the copy is allocated: a range may have more indices
than an object can have slots."
Class {
	#name : #CopyRangeTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
CopyRangeTest class >> identitySequences [
	"Three elements in each kind of sequence of the identity branch."
	| bytes |
	bytes := ByteBuffer new: 3.
	1 to: 3 do: [ :i | bytes at: i put: i ].
	^ { { 1. 2. 3 }.
		OrderedCollection withAll: { 1. 2. 3 }.
		SortedCollection withAll: { 1. 2. 3 }.
		WeakArray withAll: { Array. Set. Bag }.
		bytes }
]

{ #category : #fixture }
CopyRangeTest class >> valueSequences [
	"Three elements in each kind of sequence that is a value, and in an Array literal."
	^ { #(1 2 3). 'abc'. #abc. #[1 2 3]. 1 to: 3 }
]

{ #category : #fixture }
CopyRangeTest >> sequences [
	^ self class identitySequences , self class valueSequences
]

{ #category : #fixture }
CopyRangeTest class >> outcomeOf: aBlock [
	"The size of the copy that aBlock answers, or the index for which it is refused."
	^ [ aBlock value size ] on: SubscriptOutOfBounds do: [ :e | e return: #refused -> e index ]
]

{ #category : #fixture }
CopyRangeTest >> assertCopiesOf: aSequence from: start to: stop give: anOutcome [
	self
		assert: { aSequence class name. start. stop. anOutcome }
		equals: { aSequence class name. start. stop. self class outcomeOf: [ aSequence copyFrom: start to: stop ] }
]

{ #category : #fixture }
CopyRangeTest >> assertCopiesOf: aSequence by: aSelector with: anInteger give: anOutcome [
	self
		assert: { aSequence class name. aSelector. anInteger. anOutcome }
		equals: { aSequence class name. aSelector. anInteger.
			self class outcomeOf: [ aSequence perform: aSelector with: anInteger ] }
]

{ #category : #fixture }
CopyRangeTest >> assertRangesFarBeyondAreRefusedBy: aSequence [
	"Bounds that no object of three elements has: the largest and the smallest SmallInteger, and
	integers beyond those."
	{ SmallInteger maxVal. 2 raisedTo: 70 } do: [ :far |
		{ { 1. far. 4 }. { 2. far - 1. 4 }. { far. far. far }. { far. far + 9. far }.
			{ far negated. 2. far negated }. { far negated. far. far negated }.
			{ far negated. far negated. far negated }. { 0. far. 0 } } do: [ :each |
				self assertCopiesOf: aSequence from: (each at: 1) to: (each at: 2) give: #refused -> (each at: 3) ].
		{ { #first:. far. 4 }. { #last:. far. 4 - far }.
			{ #allButFirst:. far negated. 1 - far }. { #allButLast:. far negated. 4 } } do: [ :each |
				self assertCopiesOf: aSequence by: (each at: 1) with: (each at: 2) give: #refused -> (each at: 3) ] ]
]

{ #category : #tests }
CopyRangeTest >> testARangeOfTheSequenceIsCopied [
	self sequences do: [ :sequence |
		1 to: 3 do: [ :start |
			start to: 3 do: [ :stop |
				| copy |
				copy := sequence copyFrom: start to: stop.
				self assert: stop - start + 1 equals: copy size.
				1 to: copy size do: [ :i | self assert: (sequence at: start + i - 1) equals: (copy at: i) ] ] ] ]
]

{ #category : #tests }
CopyRangeTest >> testARangeWithoutAnIndexGivesAnEmptyCopy [
	"stop < start: no index, so none that is wrong, however far the bounds lie. The species is that
	of every other copy."
	| far |
	far := SmallInteger maxVal.
	self sequences do: [ :sequence |
		{ 4 -> 3. 1 -> 0. 3 -> 2. 5 -> 4. 9 -> 5. 6 -> 2. 1 -> -1. 0 -> -1. -2 -> -5. far -> 1. 1 -> far negated.
			far -> far negated. (2 raisedTo: 70) -> 1. 1 -> (2 raisedTo: 70) negated } do: [ :range |
				self assertCopiesOf: sequence from: range key to: range value give: 0 ].
		{ #first: -> 0. #first: -> -1. #first: -> far negated. #last: -> 0. #last: -> -1. #last: -> far negated.
			#allButFirst: -> 3. #allButFirst: -> 4. #allButFirst: -> far.
			#allButLast: -> 3. #allButLast: -> 4. #allButLast: -> far } do: [ :each |
				self assertCopiesOf: sequence by: each key with: each value give: 0 ].
		self assert: (sequence copyFrom: 1 to: 1) class equals: (sequence copyFrom: 4 to: 3) class ]
]

{ #category : #tests }
CopyRangeTest >> testARangeJustBeyondTheSequenceIsRefused [
	"The first index of the range that is not one of the sequence's."
	self sequences do: [ :sequence |
		#(#(0 0 0) #(0 2 0) #(-1 1 -1) #(0 9 0) #(1 4 4) #(3 4 4) #(4 4 4) #(5 9 5)) do: [ :each |
			self assertCopiesOf: sequence from: (each at: 1) to: (each at: 2) give: #refused -> (each at: 3) ].
		#(#(#first: 4 4) #(#last: 4 0) #(#allButFirst: -1 0) #(#allButLast: -1 4)) do: [ :each |
			self assertCopiesOf: sequence by: (each at: 1) with: (each at: 2) give: #refused -> (each at: 3) ] ]
]

{ #category : #tests }
CopyRangeTest >> testAnArrayRefusesARangeFarBeyondIt [
	self assertRangesFarBeyondAreRefusedBy: { 1. 2. 3 }
]

{ #category : #tests }
CopyRangeTest >> testAnOrderedCollectionRefusesARangeFarBeyondIt [
	self assertRangesFarBeyondAreRefusedBy: (OrderedCollection withAll: { 1. 2. 3 })
]

{ #category : #tests }
CopyRangeTest >> testASortedCollectionRefusesARangeFarBeyondIt [
	self assertRangesFarBeyondAreRefusedBy: (SortedCollection withAll: { 1. 2. 3 })
]

{ #category : #tests }
CopyRangeTest >> testAWeakArrayRefusesARangeFarBeyondIt [
	self assertRangesFarBeyondAreRefusedBy: (WeakArray withAll: { Array. Set. Bag })
]

{ #category : #tests }
CopyRangeTest >> testAByteBufferRefusesARangeFarBeyondIt [
	self assertRangesFarBeyondAreRefusedBy: (ByteBuffer new: 3)
]

{ #category : #tests }
CopyRangeTest >> testAValueRefusesARangeFarBeyondIt [
	self class valueSequences do: [ :sequence | self assertRangesFarBeyondAreRefusedBy: sequence ]
]

{ #category : #tests }
CopyRangeTest >> testAnEmptySequenceHasNoIndex [
	{ Array new: 0. OrderedCollection new. SortedCollection new: 4. WeakArray new: 0. ByteBuffer new: 0.
		''. #[]. 1 to: 0 } do: [ :sequence |
			self assertCopiesOf: sequence from: 1 to: 0 give: 0.
			self assertCopiesOf: sequence from: 1 to: 1 give: #refused -> 1.
			self assertCopiesOf: sequence from: 1 to: SmallInteger maxVal give: #refused -> 1.
			self assertCopiesOf: sequence by: #first: with: SmallInteger maxVal give: #refused -> 1 ]
]

{ #category : #tests }
CopyRangeTest >> testARefusedCopyAllocatesNothing [
	"Under a lease whose quota is 100 words: ten refused copies of 90 elements each charge it
	nothing, and an Array of 98 slots, which takes the whole quota, is still granted. (A
	SortedCollection inserts the elements that it has into its copy, one by one, before it meets the
	first index that is wrong.)"
	| region |
	region := OwnedRegion create.
	#(1 2 4 5) do: [ :i |
		| left |
		left := TaskScope run: [ :scope |
			(scope
				fork: [ :authority | | lease sequence |
					lease := authority allocationNamed: #growth.
					sequence := CopyRangeTest identitySequences at: i.
					10 timesRepeat: [
						[ lease allocateDuring: [ sequence copyFrom: 1 to: 90 ] ]
							on: SubscriptOutOfBounds , ResourceExhausted
							do: [ :e | e return: nil ] ].
					[ lease allocateDuring: [ (Array new: 98) size ] ]
						on: ResourceExhausted
						do: [ :e | e return: #exhausted ] ]
				under: ((AllocationRequest into: region named: #growth) withQuota: 100)) value ].
		self assert: i -> 98 equals: i -> left ]
]

{ #category : #tests }
CopyRangeTest >> testABoundThatIsNoIntegerIsRefusedWhereItIsUsed [
	"By the arithmetic, by new: or by at:; an OrderedCollection, whose new: only makes room, takes a
	Float as its last bound."
	| ordered |
	ordered := OrderedCollection withAll: { 1. 2. 3 }.
	{ { 1. 2. 3 }. ordered } do: [ :sequence |
		{ nil -> 2. 1 -> nil. 'x' -> 2. 1 -> 'x'. nil -> nil } do: [ :range |
			self should: [ sequence copyFrom: range key to: range value ] raise: MessageNotUnderstood ].
		self should: [ sequence copyFrom: 3 / 2 to: 5 / 2 ] raise: SubscriptOutOfBounds ].
	{ 1 -> 1.5. 1.5 -> 2. 1 -> 2.0. 1 -> 4.5 } do: [ :range |
		| refusal |
		refusal := [ { 1. 2. 3 } copyFrom: range key to: range value ] on: Error do: [ :e | e return: e class ].
		self assert: Error equals: refusal ].
	self assertCopiesOf: ordered from: 1 to: 1.5 give: 1.
	self assertCopiesOf: ordered from: 1 to: 2.0 give: 2
]
