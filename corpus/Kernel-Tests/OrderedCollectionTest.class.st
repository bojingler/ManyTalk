"OrderedCollection beyond the Iterable contract (OrderedCollectionIterableTest): adding and removing at both ends keeps the order, and making room keeps the internal Array proportional to the size (capacity), so a collection used as a queue — addLast: and removeFirst, as the Transcript service's buffer of recent output (ADR-017 J) — does not grow with the elements that have passed through it. It used to double its Array whenever it reached an end, so that buffer grew with every piece a long-running session ever wrote (WS-K2)."
Class {
	#name : #OrderedCollectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
OrderedCollectionTest >> testAQueueKeepsItsCapacityBounded [
	| queue |
	queue := OrderedCollection new.
	1 to: 10000 do: [ :i |
		queue addLast: i.
		queue size > 10 ifTrue: [ queue removeFirst ] ].
	self assert: (9991 to: 10000) asArray equals: queue asArray.
	self assert: queue capacity <= 40
]

{ #category : #tests }
OrderedCollectionTest >> testAReversedQueueKeepsItsCapacityBounded [
	| queue |
	queue := OrderedCollection new.
	1 to: 10000 do: [ :i |
		queue addFirst: i.
		queue size > 10 ifTrue: [ queue removeLast ] ].
	self assert: (10000 to: 9991 by: -1) asArray equals: queue asArray.
	self assert: queue capacity <= 40
]

{ #category : #tests }
OrderedCollectionTest >> testGrowingAtBothEndsKeepsTheOrder [
	"Room is made at either end, by copying into an Array of the same size or twice the size; the elements keep their order, and filling and draining again does not ratchet the capacity up."
	| collection |
	collection := OrderedCollection new.
	1 to: 100 do: [ :i |
		collection addLast: i.
		collection addFirst: i negated ].
	self assert: (-100 to: -1) asArray , (1 to: 100) asArray equals: collection asArray.
	self assert: collection capacity <= 800.
	1 to: 50 do: [ :round |
		[ collection isEmpty ] whileFalse: [ collection removeFirst ].
		1 to: 200 do: [ :i | collection addLast: i ] ].
	self assert: (1 to: 200) asArray equals: collection asArray.
	self assert: collection capacity <= 800
]

{ #category : #tests }
OrderedCollectionTest >> testPositionalAdds [
	"ANSI's <OrderedCollection> (slice WS-L1c): each insertion answers its argument and moves the
	elements after it once."
	| collection |
	collection := OrderedCollection withAll: #(1 2 3).
	self assert: 9 equals: (collection add: 9 afterIndex: 1).
	self assert: #(1 9 2 3) asArray equals: collection asArray.
	self assert: 8 equals: (collection add: 8 before: 2).
	self assert: #(1 9 8 2 3) asArray equals: collection asArray.
	self assert: 7 equals: (collection add: 7 after: 3).
	self assert: #(1 9 8 2 3 7) asArray equals: collection asArray.
	self assert: 0 equals: (collection add: 0 beforeIndex: 1).
	self assert: #(0 1 9 8 2 3 7) asArray equals: collection asArray.
	self should: [ collection add: 5 after: 42 ] raise: Error.
	self should: [ collection add: 5 beforeIndex: 9 ] raise: SubscriptOutOfBounds.
	self should: [ collection add: 5 afterIndex: -1 ] raise: SubscriptOutOfBounds
]

{ #category : #tests }
OrderedCollectionTest >> testPositionalAddAlls [
	| collection |
	collection := OrderedCollection withAll: #(1 2 3).
	self assert: #(7 8) equals: (collection addAll: #(7 8) beforeIndex: 2).
	self assert: #(1 7 8 2 3) asArray equals: collection asArray.
	collection addAll: #(5) afterIndex: 5.
	self assert: #(1 7 8 2 3 5) asArray equals: collection asArray.
	collection addAll: #(4 4) after: 2.
	self assert: #(1 7 8 2 4 4 3 5) asArray equals: collection asArray.
	collection addAll: #(6) before: 1.
	self assert: #(6 1 7 8 2 4 4 3 5) asArray equals: collection asArray.
	collection addAllFirst: #(-1 0).
	collection addAllLast: (1 to: 3).
	self assert: #(-1 0 6 1 7 8 2 4 4 3 5 1 2 3) asArray equals: collection asArray.
	collection addAll: #() beforeIndex: 1.
	self assert: 14 equals: collection size
]

{ #category : #tests }
OrderedCollectionTest >> testInsertingManyAtOnceMakesRoom [
	| collection |
	collection := OrderedCollection new.
	collection addAll: (1 to: 1000) beforeIndex: 1.
	collection addAll: (1 to: 1000) beforeIndex: 501.
	self assert: 2000 equals: collection size.
	self assert: 500 equals: (collection at: 500).
	self assert: 1 equals: (collection at: 501).
	self assert: 501 equals: (collection at: 1501).
	self assert: 1000 equals: collection last
]

{ #category : #tests }
OrderedCollectionTest >> testRemovingByIndexAndCount [
	| collection |
	collection := OrderedCollection withAll: #(1 2 3 4 5 6).
	self assert: 3 equals: (collection removeAtIndex: 3).
	self assert: #(1 2 4 5 6) asArray equals: collection asArray.
	self assert: #(1 2) asArray equals: (collection removeFirst: 2).
	self assert: #(5 6) asArray equals: (collection removeLast: 2).
	self assert: #(4) asArray equals: collection asArray.
	self should: [ collection removeFirst: 2 ] raise: SubscriptOutOfBounds.
	self should: [ collection removeLast: 2 ] raise: SubscriptOutOfBounds.
	self assert: #(4) asArray equals: collection asArray.
	self assert: #() asArray equals: (collection removeFirst: 0)
]

{ #category : #tests }
OrderedCollectionTest >> testRemoveIndexAtTheEnds [
	| collection |
	collection := OrderedCollection withAll: #(1 2 3).
	self assert: 1 equals: (collection removeIndex: 1).
	self assert: #(2 3) asArray equals: collection asArray.
	self assert: 3 equals: (collection removeIndex: 2).
	self assert: #(2) asArray equals: collection asArray.
	self assert: 2 equals: (collection removeIndex: 1).
	self assert: collection isEmpty.
	self should: [ collection removeIndex: 1 ] raise: SubscriptOutOfBounds.
	self should: [ OrderedCollection new removeIndex: 0 ] raise: SubscriptOutOfBounds.
	collection addLast: 7; addFirst: 6.
	self assert: #(6 7) asArray equals: collection asArray
]

{ #category : #tests }
OrderedCollectionTest >> testAnAbortedAttemptRollsBackPositionalInserts [
	"§17.4: inserts that move the elements, and the larger array they may need, are undone with
	the attempt's other writes."
	| collection |
	collection := OrderedCollection withAll: #(1 2 3).
	[ Transaction atomic: [
		collection add: 9 beforeIndex: 2.
		collection addAll: (1 to: 100) beforeIndex: 1.
		collection removeIndex: 3.
		1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: #(1 2 3) asArray equals: collection asArray.
	collection add: 0 beforeIndex: 1.
	self assert: #(0 1 2 3) asArray equals: collection asArray
]
