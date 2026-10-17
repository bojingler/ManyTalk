"SharedQueue (ADR-011 H.2): the bounded single-producer single-consumer queue over shared
cells. Order and wrap-around of the counters, the consumer's observations (isEmpty, isFull, size,
peek, nextOrNil), the boundary rule on elements (a process-owned element is rejected before any
cell changes), the facade over a reference on the other side of a boundary, the producer's wait
on a full queue (a producer future ten elements long against a queue of two), and the argument
checks of new: and on:."
Class {
	#name : #SharedQueueTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
SharedQueueTest >> testPutsAndTakesInOrderAcrossWrapAround [
	| queue |
	queue := SharedQueue new: 3.
	self assert: queue isEmpty.
	self assert: 3 equals: queue capacity.
	queue nextPut: #a; nextPut: #b; nextPut: #c.
	self assert: queue isFull.
	self assert: 3 equals: queue size.
	self assert: #a equals: queue next.
	queue nextPut: #d.
	self assert: #b equals: queue next.
	self assert: #c equals: queue next.
	self assert: #d equals: queue next.
	self assert: queue isEmpty.
	self deny: queue isFull
]

{ #category : #tests }
SharedQueueTest >> testConsumerObservationsDoNotWait [
	| queue |
	queue := SharedQueue new: 2.
	self assert: queue nextOrNil isNil.
	self assert: queue peek isNil.
	queue nextPut: 7.
	self assert: 7 equals: queue peek.
	self assert: 1 equals: queue size.
	self assert: 7 equals: queue nextOrNil.
	self assert: queue nextOrNil isNil.
	self assert: queue notEmpty not
]

{ #category : #tests }
SharedQueueTest >> testOwnedElementIsRejectedBeforeAnyCellChanges [
	"Elements cross through shared storage, so a process-owned object is a BoundaryViolation
	at nextPut: (F-34.3-017); a value, a shared reference and a protocol object pass."
	| queue |
	queue := SharedQueue new: 2.
	self should: [ queue nextPut: OrderedCollection new ] raise: BoundaryViolation.
	self assert: queue isEmpty.
	self assert: 0 equals: queue size.
	queue nextPut: 'text'.
	queue nextPut: queue reference readOnly.
	self assert: 'text' equals: queue next.
	self assert: queue next isReadOnly
]

{ #category : #tests }
SharedQueueTest >> testProducerInAnotherProcessWaitsOnAFullQueue [
	"A producer future puts ten elements into a queue of two: it waits (yield polling) whenever
	the queue is full, the consumer takes them in order, nothing is lost or duplicated."
	| queue producer taken |
	queue := SharedQueue new: 2.
	producer := [ :reference |
		[ | mine | mine := SharedQueue on: reference. 1 to: 10 do: [ :i | mine nextPut: i ]. #done ] future ]
			value: queue reference.
	taken := OrderedCollection new.
	10 timesRepeat: [ taken add: queue next ].
	self assert: #(1 2 3 4 5 6 7 8 9 10) equals: taken asArray.
	self assert: #done equals: producer value.
	self assert: queue isEmpty
]

{ #category : #tests }
SharedQueueTest >> testConsumerInAnotherProcessSeesEveryElement [
	| queue consumer |
	queue := SharedQueue new: 4.
	consumer := [ :reference |
		[ | mine var sum | mine := SharedQueue on: reference. sum := 0. 5 timesRepeat: [ sum := sum + mine next ]. sum ] future ]
			value: queue reference.
	#(1 2 3 4 5) do: [ :each | queue nextPut: each ].
	self assert: 15 equals: consumer value
]

{ #category : #tests }
SharedQueueTest >> testArgumentsAreChecked [
	self should: [ SharedQueue new: 0 ] raise: InvalidArgument.
	self should: [ SharedQueue on: (SharedStorage size: 5 initial: 0) readOnly ] raise: InvalidArgument.
	self should: [ SharedQueue on: (SharedStorage size: 2 initial: 0) ] raise: InvalidArgument.
	self should: [ SharedQueue on: 3 ] raise: InvalidArgument.
	self assert: 16 equals: SharedQueue new capacity
]
