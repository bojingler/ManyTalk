"I am a bounded queue over the cells of one SharedStorage (spec §4.14; ADR-011 H.2). SharedQueue new:
n answers one for any number of producers and consumers, an AtomicSharedQueue, and so does new: n
producers: #many consumers: #one and the like. An instance of this class, for one producer and one
consumer, is what new: n producers: #one consumers: #one answers: it is quicker, since it needs no
transaction, and right only for whoever keeps that promise. This is its protocol, which the other one
runs in transactions.

The first capacity cells hold the elements, cell capacity + 1 the
consumer's read counter and cell capacity + 2 the producer's write counter, both monotonically
increasing Integers written by one side only; the element with counter c lives in cell
(c \\ capacity) + 1. Every cell access is one linearizable event (§4.14.2), so the protocol is
correct for one producer and one consumer by construction: the producer stores an element before
it advances the write counter, the consumer reads the write counter before the element and
advances the read counter afterwards, and publication order through the versioned cells (ADR-011
E.2) makes every element the consumer dequeues a complete one. A second producer or a second
consumer would race on a counter: two that read it before either has advanced it store into one cell,
and one element is gone. An AtomicSharedQueue (M5, ADR-019 H.3) has the same cells and protocol, with
the operations of a side declared #many run inside Transaction atomic:, and the choice recorded in a
cell after the counters, so that on: builds the matching facade in every process
(docs/use/compatibility-plan.md row 24, the classic multi-producer, multi-consumer SharedQueue).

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
waits are managed ones (ADR-011's amendment 'A queue's wait'): the process sleeps until the other
side's counter changes, wait kind #change, holds no worker and can be cancelled. Nobody tells a
consumer that its producer has ended. If then every process waits, the run ends with a deadlock
report that names the queue; a consumer that has to know watches the producer's Future too
(Future >> watchSettlement), as Generator does.

A consumer that is cancelled in next has not taken an element: taking is the last thing that next does,
in both classes, and a cancellation is accepted where something is sent or waits (§8.2). What next has
answered is the caller's, who can be cancelled with it at its next send. So a consumer that may lose
nothing is not cancelled but told to stop, by an element; or it takes the element in the transaction
that does the work.

Inside the caller's transaction my operations are part of it, so several of them are one atomic
step (Transaction atomic: [ queue nextPut: a; nextPut: b ] puts both or neither). A wait there looks
again and again, a yield between the looks, for a transaction has no wait for another's change: the
cell it re-reads is recorded once, and the other side's write invalidates
that read, so the attempt runs again and finds the element or the room (ADR-019 H.3). A
transaction that puts more elements than the queue holds never commits, since the consumer sees
none of them before the commit. Effects (§30.1): every read is a managed read and every write a
managed write of shared storage; nothing here is pure.

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement), for AtomicSharedQueue too — a
second facade would be a second producer or consumer racing on a counter, and a snapshot would
hand out again elements that are taken once; the other side builds its facade with on: reference
—, and deepCopy answers me, a protocol object (D174 (3))."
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
	"A fresh queue of anInteger element cells for any number of producers and consumers, an
	AtomicSharedQueue: each operation is a transaction, and nothing is lost whoever uses it. For one
	process on each side new:producers:consumers: answers a quicker one."
	^ self new: anInteger producers: #many consumers: #many
]

{ #category : #'instance creation' }
SharedQueue class >> new: anInteger producers: producers consumers: consumers [
	"A fresh queue of anInteger element cells for #one or #many producers and #one or #many
	consumers (ADR-019 H.3). Any #many answers an AtomicSharedQueue, whose operations on a side declared
	#many run inside Transaction atomic:; the choice is recorded in the storage, in a cell after the two
	counters, so that every facade on: builds over the reference follows it. #one and #one answer an
	instance of this class, which needs no transaction. #one is a promise that nothing checks: of two
	processes that put at the same time, one's element may be lost."
	| storage |
	((producers == #one or: [ producers == #many ]) and: [ consumers == #one or: [ consumers == #many ] ])
		ifFalse: [ ^ InvalidArgument signal: 'producers and consumers are each #one or #many' ].
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the capacity must be a positive Integer' ].
	(producers == #one and: [ consumers == #one ]) ifTrue: [ ^ SharedQueue on: (SharedStorage size: anInteger + 2 initial: 0) ].
	storage := SharedStorage size: anInteger + 3 initial: 0.
	storage at: anInteger + 3 put: (AtomicSharedQueue modeForProducers: producers consumers: consumers).
	^ SharedQueue on: storage
]

{ #category : #'instance creation' }
SharedQueue class >> on: aSharedReference [
	"The facade of one side over the storage of an existing queue, built from the read-write
	reference the creating side handed over (both sides write a counter): a SharedQueue, or an
	AtomicSharedQueue when the storage records many producers or many consumers (one read of its
	last cell, which for one producer and one consumer is the write counter, an Integer)."
	(aSharedReference isKindOf: SharedReference) ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue is built over a SharedReference' ].
	aSharedReference isReadWrite ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue needs a read-write reference: both sides write a counter' ].
	aSharedReference size >= 3 ifFalse: [ ^ InvalidArgument signal: 'a SharedQueue needs at least one element cell and two counter cells' ].
	^ (AtomicSharedQueue modeOf: aSharedReference)
		ifNil: [ SharedQueue basicNew setReference: aSharedReference ]
		ifNotNil: [ :mode | AtomicSharedQueue basicNew setReference: aSharedReference mode: mode ]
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

{ #category : #accessing }
SharedQueue >> producers [
	"#one: one process puts (an AtomicSharedQueue may answer #many)."
	^ #one
]

{ #category : #accessing }
SharedQueue >> consumers [
	"#one: one process takes (an AtomicSharedQueue may answer #many)."
	^ #one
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
SharedQueue >> looksEmpty [
	"Consumer side (slice WS-K89): isEmpty's two counters read one after the other, each one linearizable read, never inside a transaction of mine — an AtomicSharedQueue's isEmpty reads them in one —, so that a consumer's look allocates nothing (a waiter's backstop, McpEndpoint >> probe:). A put it misses is the next look's."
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
	"Producer side: append anObject and answer it. Waits (awaitRoomAfter:) while the queue is full.
	anObject must be admissible for
	repeated sharing: a process-owned object fails with BoundaryViolation before the element
	cell or the counter is touched (§4.14.2, F-34.3-017). The element cell is written before the
	write counter, so the consumer never dequeues an unwritten cell."
	| write var read |
	write := self writeCount.
	[ write - (read := self readCount) >= capacity ] whileTrue: [ self awaitRoomAfter: read ].
	reference at: (write \\ capacity) + 1 put: anObject.
	reference at: capacity + 2 put: write + 1.
	^ anObject
]

{ #category : #removing }
SharedQueue >> next [
	"Consumer side: remove and answer the oldest element. Waits (awaitElementAfter:) while the queue
	is empty."
	| read |
	read := self readCount.
	[ self writeCount = read ] whileTrue: [ self awaitElementAfter: read ].
	^ self takeAt: read
]

{ #category : #waiting }
SharedQueue >> awaitElementAfter: aWriteCount [
	"Wait until the write counter is no longer aWriteCount, with which I was empty (awaitChangeOf:from:for:)."
	self awaitChangeOf: capacity + 2 from: aWriteCount for: #'an element of a SharedQueue'
]

{ #category : #waiting }
SharedQueue >> awaitRoomAfter: aReadCount [
	"Wait until the read counter is no longer aReadCount, with which I was full (awaitChangeOf:from:for:)."
	self awaitChangeOf: capacity + 1 from: aReadCount for: #'room in a SharedQueue'
]

{ #category : #waiting }
SharedQueue >> awaitChangeOf: aCell from: aCount for: aSymbol [
	"Sleep until aCell, one of my counters, is no longer aCount; aSymbol says what for (ADR-011's
	amendment 'A queue's wait'). Sixteen looks with a yield between them come first: where the other side
	is at work they cost less than a sleep, five times less for a queue of one. Then the process registers as a watcher of the counter, looks, and parks
	until the next change: no worker is held, the wait is a cancellation point, kind #change, and
	part of a deadlock. What it registered it withdraws; a watch that the program has (watchPuts,
	watchTakes) stays. A transaction has no wait for another's change, and neither has an
	initialization rule (§4.9.5): there the caller looks again after a yield, and the other side's
	change lets the transaction run again."
	| isNew var epoch |
	Transaction restrictsEffects ifTrue: [ ^ Processor yield ].
	16 timesRepeat: [
		(reference at: aCell) = aCount ifFalse: [ ^ self ].
		Processor yield ].
	isNew := reference privateWatchAt: aCell.
	[
		epoch := Processor eventCount.
		[ (reference at: aCell) = aCount ] whileTrue: [
			Processor awaitEventAfter: epoch for: aSymbol of: reference.
			epoch := Processor eventCount ] ]
		ensure: [ isNew ifTrue: [ reference unwatchAt: aCell ] ]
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

{ #category : #watching }
SharedQueue >> watchPuts [
	"Consumer side (slice WS-K89): every later put signals the active process — the write counter's publication, once the element is in (SharedReference >> watchAt:) —, so that a consumer with several inputs waits for all of them without polling (Processor awaitEventAfter:forMillis:). Register before handing the reference to a producer, or look at the queue after this."
	reference watchAt: capacity + 2
]

{ #category : #watching }
SharedQueue >> unwatchPuts [
	"Withdraw watchPuts."
	reference unwatchAt: capacity + 2
]

{ #category : #watching }
SharedQueue >> watchTakes [
	"Producer side (slice WS-K89): every later take signals the active process — the read counter's publication —, so that a producer of a full queue learns of its room without polling."
	reference watchAt: capacity + 1
]

{ #category : #watching }
SharedQueue >> unwatchTakes [
	"Withdraw watchTakes."
	reference unwatchAt: capacity + 1
]

{ #category : #printing }
SharedQueue >> printOn: aStream [
	aStream nextPutAll: 'a SharedQueue('; print: self size; nextPut: $/; print: capacity; nextPut: $)
]

{ #category : #copying }
SharedQueue >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — a second facade over my reference
	would be a second producer or consumer racing on a counter, and a snapshot of my elements would
	hand out again elements that are taken once; the other side builds its facade with SharedQueue
	on: reference."
	^ self shouldNotImplement
]

{ #category : #copying }
SharedQueue >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
SharedQueue >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
