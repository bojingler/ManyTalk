"I am a bounded queue for one producer and one consumer over the cells of one SharedStorage
(spec §4.14; ADR-011 H.2). The first capacity cells hold the elements, cell capacity + 1 the
consumer's read counter and cell capacity + 2 the producer's write counter, both monotonically
increasing Integers written by one side only; the element with counter c lives in cell
(c \\ capacity) + 1. Every cell access is one linearizable event (§4.14.2), so the protocol is
correct for one producer and one consumer by construction: the producer stores an element before
it advances the write counter, the consumer reads the write counter before the element and
advances the read counter afterwards, and publication order through the versioned cells (ADR-011
E.2) makes every element the consumer dequeues a complete one. A second producer or a second
consumer would race on a counter; the multi-producer, multi-consumer SharedQueue of classic
images is a compatibility row (docs/compatibility-plan.md), and a multi-writer structure waits for
atomic: (M5) or an actor (M3).

Only the SharedReference crosses a boundary: I am a process-owned facade, an owned identity
object, that each side builds over the same reference — the creating side with new: (fresh
storage), the other side with on: aSharedReference, which it receives through reference. Elements
cross through the storage, so they must be admissible for repeated sharing: values, shared
references and protocol objects pass; a process-owned object fails nextPut: with
BoundaryViolation before any cell is touched (F-34.3-017) and the queue is unchanged.

nextPut: (producer) waits while I am full, next (consumer) while I am empty; nextOrNil, peek,
isEmpty, isFull and size are the consumer's non-waiting observations (size is a snapshot of two
counters, exact for the side that owns one of them; nil is a legal element, so nextOrNil and
peek answer nil both for an empty queue and for a nil element — isEmpty tells them apart). The
waits are managed waits in intent but, until the facilities provide a wait primitive for shared
cells (WS-F2, or M3's actors), they are Processor yield polling loops: each round is a
scheduling safe point and a cancellation point (§8.2), and in reference mode the yield lets the
other side run. A consumer waiting on a producer that will never put again does not deadlock but
spins until its step budget is spent, so a consumer that cannot know whether its producer lives
checks the producer's Future between polls, as Generator does. Effects (§30.1): every read is a
managed read and every write a managed write of shared storage; nothing here is pure."
Class {
	#name : #SharedQueue,
	#superclass : #IdentityObject,
	#instVars : [ 'reference', 'capacity' ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedQueue class >> new [
	"A fresh queue of sixteen element cells."
	^ self new: 16
]

{ #category : #'instance creation' }
SharedQueue class >> new: anInteger [
	"A fresh queue over fresh shared storage of anInteger element cells plus the two counters
	(§4.14.1); the receiver side holds the read-write reference and hands it to the other side
	through reference."
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the capacity must be a positive Integer' ].
	^ self on: (SharedStorage size: anInteger + 2 initial: 0)
]

{ #category : #'instance creation' }
SharedQueue class >> on: aSharedReference [
	"The facade of one side over the storage of an existing queue, built from the read-write
	reference the creating side handed over (both sides write a counter)."
	(aSharedReference isKindOf: SharedReference) ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue is built over a SharedReference' ].
	aSharedReference isReadWrite ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue needs a read-write reference: both sides write a counter' ].
	aSharedReference size >= 3 ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue needs at least one element cell and two counter cells' ].
	^ self basicNew setReference: aSharedReference
]

{ #category : #initialization }
SharedQueue >> setReference: aSharedReference [
	reference := aSharedReference.
	capacity := aSharedReference size - 2
]

{ #category : #accessing }
SharedQueue >> reference [
	"The read-write SharedReference over my storage: what the other side receives to build its
	facade with on: (a bearer capability, §4.14.3)."
	^ reference
]

{ #category : #accessing }
SharedQueue >> capacity [
	"The number of element cells."
	^ capacity
]

{ #category : #private }
SharedQueue >> readCount [
	"The consumer's counter: one linearizable read."
	^ reference at: capacity + 1
]

{ #category : #private }
SharedQueue >> writeCount [
	"The producer's counter: one linearizable read."
	^ reference at: capacity + 2
]

{ #category : #private }
SharedQueue >> takeAt: readCounter [
	"Consumer side: the element of readCounter, which is then released by advancing the read
	counter (the element is read before the counter is written)."
	| element |
	element := reference at: (readCounter \\ capacity) + 1.
	reference at: capacity + 1 put: readCounter + 1.
	^ element
]

{ #category : #accessing }
SharedQueue >> size [
	"The number of elements put and not yet taken: a snapshot of the two counters, never
	negative, exact for the side that owns one of them at the moment it reads the other."
	^ self writeCount - self readCount
]

{ #category : #testing }
SharedQueue >> isEmpty [
	^ self writeCount = self readCount
]

{ #category : #testing }
SharedQueue >> notEmpty [
	^ self isEmpty not
]

{ #category : #testing }
SharedQueue >> isFull [
	^ self size = capacity
]

{ #category : #adding }
SharedQueue >> nextPut: anObject [
	"Producer side: append anObject and answer it. Waits (Processor yield polling, a
	cancellation point each round) while the queue is full. anObject must be admissible for
	repeated sharing: a process-owned object fails with BoundaryViolation before the element
	cell or the counter is touched (§4.14.2, F-34.3-017). The element cell is written before the
	write counter, so the consumer never dequeues an unwritten cell."
	| write |
	write := self writeCount.
	[ write - self readCount >= capacity ] whileTrue: [ Processor yield ].
	reference at: (write \\ capacity) + 1 put: anObject.
	reference at: capacity + 2 put: write + 1.
	^ anObject
]

{ #category : #removing }
SharedQueue >> next [
	"Consumer side: remove and answer the oldest element. Waits (Processor yield polling, a
	cancellation point each round) while the queue is empty."
	| read |
	read := self readCount.
	[ self writeCount = read ] whileTrue: [ Processor yield ].
	^ self takeAt: read
]

{ #category : #removing }
SharedQueue >> nextOrNil [
	"Consumer side: remove and answer the oldest element, or nil at once when the queue is
	empty (a nil element answers nil too; see isEmpty)."
	| read |
	read := self readCount.
	self writeCount = read ifTrue: [ ^ nil ].
	^ self takeAt: read
]

{ #category : #accessing }
SharedQueue >> peek [
	"Consumer side: the oldest element without removing it, or nil when the queue is empty."
	| read |
	read := self readCount.
	self writeCount = read ifTrue: [ ^ nil ].
	^ reference at: (read \\ capacity) + 1
]

{ #category : #printing }
SharedQueue >> printOn: aStream [
	aStream nextPutAll: 'a SharedQueue('; print: self size; nextPut: $/; print: capacity; nextPut: $)
]
