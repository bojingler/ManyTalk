"I am the facade of a SharedQueue whose storage records many producers, many consumers or both
(ADR-019 H.3; corpus/README.md's row M5–M6): SharedQueue new: n answers me, and new: n producers: #many
consumers: #one, and so does SharedQueue on: for every process that builds its own facade over the
same reference, because the mode lives in the storage — a cell after the two counters holding
#manyProducers, #manyConsumers or #manyProducersAndConsumers — not in a facade. AtomicSharedQueue
new: n is the classic multi-producer, multi-consumer queue: many on both sides.

The protocol and the cells are SharedQueue's, and so is every operation of a side declared #one,
which keeps its cost: one producer still stores the element before it advances the write counter,
one consumer still reads the write counter before the element. An operation of a side declared
#many is the same code inside Transaction atomic: — nextPut: of many producers, next, nextOrNil
and peek of many consumers — so the read of a counter, the element and the counter's advance
commit as one event (§16.1) and two processes on that side never claim the same counter: the
loser's commit fails its validation and the operation runs again, internally (§16.5). A single
process on the other side needs no transaction: the commits of the side of many publish an
element and its counter together, which no ordinary read observes in part (§3.4), and the plain
accesses of the one keep their program order (§3.3) — the element before the counter that
announces it, the read counter after the element it releases. A wait is no part of the transaction:
one that finds me empty, or full, ends without an effect, the process sleeps until the counter
changes as in a queue of one and one, and then a new transaction looks again. Each change wakes all
that wait for it, and one of them gets the element; who, is not promised. In the caller's transaction
the look is repeated inside the attempt (SharedQueue's comment). size,
isEmpty, notEmpty and isFull read both counters in one transaction, a consistent snapshot.

A compound operation of several steps is atomic in the caller's transaction (flattened nesting,
§18.1): Transaction atomic: [ queue isFull ifFalse: [ queue nextPut: anObject ] ] puts only when
there is room, whatever the other producers do, and Transaction atomic: [ queue next -> queue next
] takes two consecutive elements. Elements must be admissible for repeated sharing, as for
SharedQueue: a process-owned one fails nextPut: with BoundaryViolation — which reaches a producer
of many after the rollback, as its typed reconstruction (§18.2, §19.11.8) — and the queue is
unchanged. Effects (§30.1): managed reads and writes of shared storage, never pure.

Copying (slice WS-K72, D178): copy is refused as SharedQueue refuses it, and deepCopy answers
me."
Class {
	#name : #AtomicSharedQueue,
	#superclass : #SharedQueue,
	#instVars : [ 'manyProducers', 'manyConsumers' ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
AtomicSharedQueue class >> new: anInteger [
	"A fresh queue of anInteger element cells for any number of producers and consumers."
	^ SharedQueue new: anInteger producers: #many consumers: #many
]

{ #category : #private }
AtomicSharedQueue class >> modes [
	"The modes a queue's storage records in its last cell."
	^ #(#manyProducers #manyConsumers #manyProducersAndConsumers)
]

{ #category : #private }
AtomicSharedQueue class >> modeForProducers: producers consumers: consumers [
	"The mode Symbol of a queue with producers and consumers (#one or #many, not both #one)."
	producers == #one ifTrue: [ ^ #manyConsumers ].
	consumers == #one ifTrue: [ ^ #manyProducers ].
	^ #manyProducersAndConsumers
]

{ #category : #private }
AtomicSharedQueue class >> modeOf: aSharedReference [
	"The mode aSharedReference's storage records, or nil for a queue of one producer and one
	consumer, whose last cell is its write counter: one linearizable read."
	| last |
	aSharedReference size >= 4 ifFalse: [ ^ nil ].
	last := aSharedReference at: aSharedReference size.
	^ (self modes includes: last) ifTrue: [ last ] ifFalse: [ nil ]
]

{ #category : #initialization }
AtomicSharedQueue >> setReference: aSharedReference mode: aSymbol [
	reference := aSharedReference.
	capacity := aSharedReference size - 3.
	manyProducers := aSymbol ~~ #manyConsumers.
	manyConsumers := aSymbol ~~ #manyProducers
]

{ #category : #accessing }
AtomicSharedQueue >> producers [
	"#many when any number of processes may put, #one otherwise."
	^ manyProducers ifTrue: [ #many ] ifFalse: [ #one ]
]

{ #category : #accessing }
AtomicSharedQueue >> consumers [
	"#many when any number of processes may take, #one otherwise."
	^ manyConsumers ifTrue: [ #many ] ifFalse: [ #one ]
]

{ #category : #accessing }
AtomicSharedQueue >> size [
	"The number of elements put and not yet taken: both counters read in one transaction."
	^ Transaction atomic: [ super size ]
]

{ #category : #testing }
AtomicSharedQueue >> isEmpty [
	^ Transaction atomic: [ super isEmpty ]
]

{ #category : #adding }
AtomicSharedQueue >> nextPut: anObject [
	"Producer side: append anObject and answer it, waiting while the queue is full; for many
	producers in one transaction, so that two of them never fill the same cell."
	(manyProducers not or: [ Transaction isActive ]) ifTrue: [ ^ super nextPut: anObject ].
	[ Transaction atomic: [
		| write |
		write := self writeCount.
		write - self readCount >= capacity or: [
			self put: anObject at: write.
			false ] ] ] whileTrue: [
		| read |
		read := self readCount.
		self writeCount - read >= capacity ifTrue: [ self awaitRoomAfter: read ] ].
	^ anObject
]

{ #category : #removing }
AtomicSharedQueue >> next [
	"Consumer side: remove and answer the oldest element, waiting while the queue is empty; for
	many consumers in one transaction, so that two of them never take the same element."
	(manyConsumers not or: [ Transaction isActive ]) ifTrue: [ ^ super next ].
	[ true ] whileTrue: [
		| write |
		"The return leaves the transaction, which commits, and this method at once. Nothing is sent once
		the element is taken, so a cancellation comes before that, or when the caller has the element."
		Transaction atomic: [
			| read |
			read := self readCount.
			self writeCount = read ifFalse: [ ^ self takeAt: read ] ].
		write := self writeCount.
		write = self readCount ifTrue: [ self awaitElementAfter: write ] ]
]

{ #category : #removing }
AtomicSharedQueue >> nextOrNil [
	"Consumer side: remove and answer the oldest element, or nil at once when the queue is empty."
	manyConsumers ifFalse: [ ^ super nextOrNil ].
	^ Transaction atomic: [ super nextOrNil ]
]

{ #category : #accessing }
AtomicSharedQueue >> peek [
	"Consumer side: the oldest element without removing it, or nil when the queue is empty."
	manyConsumers ifFalse: [ ^ super peek ].
	^ Transaction atomic: [ super peek ]
]

{ #category : #printing }
AtomicSharedQueue >> printOn: aStream [
	aStream
		nextPutAll: 'an AtomicSharedQueue(';
		print: self size; nextPut: $/; print: capacity;
		nextPutAll: ', producers '; nextPutAll: self producers;
		nextPutAll: ', consumers '; nextPutAll: self consumers;
		nextPut: $)
]

{ #category : #private }
AtomicSharedQueue >> put: anObject at: writeCounter [
	"Producer side: anObject as the element of writeCounter, which is then announced by advancing the
	write counter (the element is stored before the counter)."
	reference at: (writeCounter \\ capacity) + 1 put: anObject.
	reference at: capacity + 2 put: writeCounter + 1.
	^ anObject
]
