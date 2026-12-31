"SharedQueue (ADR-011 H.2): the bounded single-producer single-consumer queue over shared
cells. Order and wrap-around of the counters, the consumer's observations (isEmpty, isFull, size,
peek, nextOrNil), the boundary rule on elements (a process-owned element is rejected before any
cell changes), the facade over a reference on the other side of a boundary, the producer's wait
on a full queue (a producer future ten elements long against a queue of two), and the argument
checks of new: and on:. Since M5 (WS-C6.1; ADR-019 H.3): the operations of a caller's
transaction are one atomic step; new:producers:consumers: and the AtomicSharedQueue it answers —
the mode recorded in the storage and followed by on:, many producers losing nothing and keeping
their own order, many consumers taking every element once, both sides at once —, and a polling
next of many consumers that runs again when the element arrives (scripted). Since slice WS-K89:
a consumer that watches its queue's puts (watchPuts) is signalled by every put — an ordinary one
and a many-producer queue's put, which its transaction's commit publishes —, a producer that
watches its takes by every take, so that each waits for its side without polling
(Processor awaitEventAfter:forMillis:)."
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
	self assert: #(1 2 3 4 5 6 7 8 9 10) asArray equals: taken asArray.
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

{ #category : #fixture }
SharedQueueTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began (arrivals survive
	rollback, ADR-019 P)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #tests }
SharedQueueTest >> testOperationsInsideATransactionAreOneStep [
	"ADR-019 H.3 (flattened nesting, §18.1): inside the caller's transaction the operations are
	part of it — two puts commit together, an aborted put and take leave the queue as it was, and
	a take with a look at what remains is one consistent step."
	| queue step |
	queue := SharedQueue new: 4.
	Transaction atomic: [ queue nextPut: 1; nextPut: 2 ].
	self assert: 2 equals: queue size.
	[ Transaction atomic: [
		queue nextPut: 3.
		queue next.
		Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self assert: 2 equals: queue size.
	self assert: 1 equals: queue next.
	step := Transaction atomic: [ queue next -> queue isEmpty ].
	self assert: 2 equals: step key.
	self assert: step value
]

{ #category : #tests }
SharedQueueTest >> testTheModeTravelsWithTheReference [
	"new:producers:consumers: records many producers or many consumers in the storage, a cell after
	the two counters, so on: builds an AtomicSharedQueue in every process that receives the
	reference; one producer and one consumer stay a SharedQueue with the layout of new:."
	| single many facade |
	single := SharedQueue new: 2.
	self assert: SharedQueue equals: single class.
	self assert: #one equals: single producers.
	self assert: #one equals: single consumers.
	self assert: 4 equals: single reference size.
	self assert: SharedQueue equals: (SharedQueue on: single reference) class.
	self assert: SharedQueue equals: (SharedQueue new: 2 producers: #one consumers: #one) class.
	many := SharedQueue new: 2 producers: #many consumers: #one.
	self assert: AtomicSharedQueue equals: many class.
	self assert: (many isKindOf: SharedQueue).
	self assert: 5 equals: many reference size.
	facade := SharedQueue on: many reference.
	self assert: AtomicSharedQueue equals: facade class.
	self assert: #many equals: facade producers.
	self assert: #one equals: facade consumers.
	self assert: 2 equals: facade capacity.
	self assert: #one equals: (SharedQueue on: (SharedQueue new: 2 producers: #one consumers: #many) reference) producers.
	self assert: #many equals: (AtomicSharedQueue new: 2) producers.
	self assert: #many equals: AtomicSharedQueue new consumers.
	self assert: 16 equals: AtomicSharedQueue new capacity.
	self should: [ SharedQueue new: 2 producers: #few consumers: #one ] raise: InvalidArgument.
	self should: [ SharedQueue new: 0 producers: #many consumers: #one ] raise: InvalidArgument
]

{ #category : #tests }
SharedQueueTest >> testManyProducersLoseNothingAndKeepTheirOrder [
	"ADR-019 H.3: four producer futures put ten elements each into a queue of three for many
	producers and one consumer. Each put is a transaction, so no two producers fill one cell or
	claim one counter; the test, the one consumer, takes forty elements on the plain path: every
	element once, each producer's in the order it put them."
	| queue producers taken |
	queue := SharedQueue new: 3 producers: #many consumers: #one.
	producers := (1 to: 4) collect: [ :p |
		[ :reference |
			[ | mine |
			  mine := SharedQueue on: reference.
			  1 to: 10 do: [ :i | mine nextPut: p * 100 + i ].
			  #done ] future ] value: queue reference ].
	taken := OrderedCollection new.
	40 timesRepeat: [ taken add: queue next ].
	producers do: [ :each | self assert: #done equals: each value ].
	self assert: queue isEmpty.
	self assert: 40 equals: taken asSet size.
	1 to: 4 do: [ :p |
		self
			assert: ((1 to: 10) collect: [ :i | p * 100 + i ])
			equals: (taken select: [ :each | each // 100 = p ]) asArray ]
]

{ #category : #tests }
SharedQueueTest >> testManyConsumersTakeEveryElementOnce [
	"ADR-019 H.3: four consumer futures take ten elements each from a queue of three for one
	producer and many consumers, and mark each element they take in a log; each take is a
	transaction, so no two consumers take one element. The test, the one producer, puts forty on
	the plain path: every element is marked, by forty takes."
	| queue log consumers |
	queue := SharedQueue new: 3 producers: #one consumers: #many.
	log := SharedStorage size: 40 initial: nil.
	consumers := (1 to: 4) collect: [ :c |
		[ :reference :marks |
			[ | mine |
			  mine := SharedQueue on: reference.
			  10 timesRepeat: [ marks at: mine next put: c ].
			  #done ] future ] value: queue reference value: log ].
	1 to: 40 do: [ :i | queue nextPut: i ].
	consumers do: [ :each | self assert: #done equals: each value ].
	self assert: queue isEmpty.
	self assert: ((1 to: 40) allSatisfy: [ :i | (log at: i) notNil ])
]

{ #category : #tests }
SharedQueueTest >> testManyProducersAndManyConsumers [
	"ADR-019 H.3: AtomicSharedQueue new: — the classic multi-producer, multi-consumer queue
	(docs/use/compatibility-plan.md row 24): two producers put twenty elements each while two
	consumers take twenty each and mark them; every element is taken once."
	| queue log producers consumers |
	queue := AtomicSharedQueue new: 2.
	log := SharedStorage size: 40 initial: nil.
	producers := (0 to: 1) collect: [ :p |
		[ :reference |
			[ | mine |
			  mine := SharedQueue on: reference.
			  1 to: 20 do: [ :i | mine nextPut: p * 20 + i ].
			  #done ] future ] value: queue reference ].
	consumers := (1 to: 2) collect: [ :c |
		[ :reference :marks |
			[ | mine |
			  mine := SharedQueue on: reference.
			  20 timesRepeat: [ marks at: mine next put: c ].
			  #done ] future ] value: queue reference value: log ].
	producers do: [ :each | self assert: #done equals: each value ].
	consumers do: [ :each | self assert: #done equals: each value ].
	self assert: queue isEmpty.
	self assert: ((1 to: 40) allSatisfy: [ :i | (log at: i) notNil ])
]

{ #category : #tests }
SharedQueueTest >> testAPollingNextRunsAgainWhenTheElementArrives [
	"ADR-019 H.3, D.3, B.6, scripted: a consumer of many on an empty queue reads both counters
	inside its transaction and is held at #sawEmpty; the test puts an element; released, next
	re-reads the write counter, whose new version invalidates the attempt's read, so the attempt
	runs again from its start — internally, no exception reaches the consumer — and the second
	attempt takes the element."
	| queue script var consumer |
	queue := SharedQueue new: 2 producers: #one consumers: #many.
	script := ScheduleScript named: #pollingNextRunsAgain.
	script checkpoint: #sawEmpty for: 'consumer' occurrence: 1.
	script checkpoint: #elementPut.
	script order: #elementPut before: #sawEmpty.
	self runSchedule: script during: [
		consumer := [ :reference |
			[ | mine |
			  Processor activeProcess name: 'consumer'.
			  mine := SharedQueue on: reference.
			  Transaction atomic: [
				mine isEmpty ifTrue: [ Checkpoint reach: #sawEmpty ].
				mine next ] ] future ] value: queue reference.
		Checkpoint await: #sawEmpty.
		queue nextPut: #arrived.
		Checkpoint reach: #elementPut.
		self assert: #arrived equals: consumer value ].
	self assert: 1 equals: (self arrivalsAt: #sawEmpty).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: queue isEmpty
]

{ #category : #tests }
SharedQueueTest >> testArgumentsAreChecked [
	self should: [ SharedQueue new: 0 ] raise: InvalidArgument.
	self should: [ SharedQueue on: (SharedStorage size: 5 initial: 0) readOnly ] raise: InvalidArgument.
	self should: [ SharedQueue on: (SharedStorage size: 2 initial: 0) ] raise: InvalidArgument.
	self should: [ SharedQueue on: 3 ] raise: InvalidArgument.
	self assert: 16 equals: SharedQueue new capacity
]

{ #category : #tests }
SharedQueueTest >> testAWatchedQueuesPutsSignalItsConsumer [
	"Slice WS-K89: an ordinary put and a many-producer put — committed by its transaction, signalled after the commit — each end the consumer's wait for an event; the consumer's wait of a long while ends at the put, 50 ms into it on the reference executor's virtual clock."
	| plain plainRef atomic atomicRef |
	plain := SharedQueue new: 4.
	plainRef := plain reference.
	atomic := SharedQueue new: 4 producers: #many consumers: #one.
	atomicRef := atomic reference.
	plain watchPuts.
	atomic watchPuts.
	[ | epoch second |
	epoch := Processor eventCount.
	Task execute: [ SystemClock sleepMillis: 50. (SharedQueue on: plainRef) nextPut: 1 ].
	self assert: (Processor awaitEventAfter: epoch forMillis: 3600000).
	self assert: 1 equals: plain next.
	second := Processor eventCount.
	Task execute: [ SystemClock sleepMillis: 50. (SharedQueue on: atomicRef) nextPut: 2 ].
	self assert: (Processor awaitEventAfter: second forMillis: 3600000).
	self assert: 2 equals: atomic next.
	self deny: (Processor awaitEventAfter: Processor eventCount forMillis: 10) description: 'nothing more was put' ]
		ensure: [
			plain unwatchPuts.
			atomic unwatchPuts ]
]

{ #category : #tests }
SharedQueueTest >> testAWatchedQueuesTakesSignalItsProducer [
	"Slice WS-K89: a producer of a full queue that watches its takes learns of the room by a signal."
	| queue ref |
	queue := SharedQueue new: 1.
	ref := queue reference.
	queue nextPut: 1.
	queue watchTakes.
	[ | epoch |
	epoch := Processor eventCount.
	Task execute: [ SystemClock sleepMillis: 50. (SharedQueue on: ref) next ].
	self assert: (Processor awaitEventAfter: epoch forMillis: 3600000).
	self deny: queue isFull ]
		ensure: [ queue unwatchTakes ]
]
