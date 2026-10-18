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
