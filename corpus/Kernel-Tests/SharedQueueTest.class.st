"SharedQueue (ADR-011 H.2): the bounded queue over shared cells. Order and wrap-around of the counters, the consumer's observations (isEmpty, isFull, size,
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
(Processor awaitEventAfter:forMillis:). What new: answers serves any number on each side: with the gap
between the counter and the element held open (GapReferenceFixture) neither of two producers loses its
element, and two consumers get one each. A wait sleeps (ADR-011's amendment 'A queue's wait'): kind
#change, in a wait chain, no worker held, ended by the other side or by a cancellation, and a watch that
the program has stays. The deadlock that it may be part of is crates/manytalk/tests/run.rs's."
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
	"A producer future puts ten elements into a queue of two: it waits whenever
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
	reference; one producer and one consumer are a SharedQueue without that cell. new: is for many on both
	sides."
	| single many facade |
	self assert: #many equals: (SharedQueue new: 2) producers.
	self assert: #many equals: (SharedQueue new: 2) consumers.
	single := SharedQueue new: 2 producers: #one consumers: #one.
	self assert: SharedQueue equals: single class.
	self assert: #one equals: single producers.
	self assert: #one equals: single consumers.
	self assert: 4 equals: single reference size.
	self assert: SharedQueue equals: (SharedQueue on: single reference) class.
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
	self should: [ SharedQueue new: 0 producers: #many consumers: #one ] raise: InvalidArgument.
	self should: [ SharedQueue new: 0 producers: #one consumers: #one ] raise: InvalidArgument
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

{ #category : #fixture }
SharedQueueTest >> with: aReference first: aBlock held: aSymbol until: anotherSymbol then: thenBlock [
	"A process evaluates aBlock with a facade over aReference that is held before its first store; meanwhile thenBlock runs here, whole. Answer the process's Future."
	| script var first |
	script := ScheduleScript named: #gap.
	script checkpoint: aSymbol for: 'first' occurrence: 1.
	script checkpoint: anotherSymbol.
	script order: anotherSymbol before: aSymbol.
	self runSchedule: script during: [
		first := [ :reference :gap :work |
			[ | mine |
			  Processor activeProcess name: 'first'.
			  mine := SharedQueue on: reference.
			  mine instVarNamed: 'reference' put: (GapReferenceFixture on: reference gap: gap).
			  work value: mine ] future ] value: aReference value: aSymbol value: aBlock asSafeCallable.
		Checkpoint await: aSymbol.
		thenBlock value.
		Checkpoint reach: anotherSymbol.
		first value ].
	^ first
]

{ #category : #tests }
SharedQueueTest >> testASecondProducerInTheGapLosesNothing [
	"One producer has read the write counter and not stored yet; the other one puts meanwhile. In a queue for one on each side the first then stores over the second's element, which is gone: what #one promises not to do."
	| queue single |
	queue := SharedQueue new: 4.
	self with: queue reference first: [ :mine | mine nextPut: #first ] held: #firstPuts until: #secondHasPut then: [ queue nextPut: #second ].
	self assert: 2 equals: queue size.
	self assert: #second equals: queue next.
	self assert: #first equals: queue next.
	single := SharedQueue new: 4 producers: #one consumers: #one.
	self with: single reference first: [ :mine | mine nextPut: #first ] held: #firstPutsAlone until: #secondHasPutToo then: [ single nextPut: #second ].
	self assert: 1 equals: single size.
	self assert: #first equals: single next
]

{ #category : #tests }
SharedQueueTest >> testASecondConsumerInTheGapTakesAnotherElement [
	| queue first var second |
	queue := SharedQueue new: 4.
	queue nextPut: 1; nextPut: 2.
	first := self with: queue reference first: [ :mine | mine next ] held: #firstTakes until: #secondHasTaken then: [ second := queue next ].
	self assert: 1 equals: second.
	self assert: 2 equals: first value.
	self assert: queue isEmpty
]

{ #category : #fixture }
SharedQueueTest >> untilAsleep: aName [
	"The record of the process named aName (RuntimeDiagnostics processes), once it waits for a change."
	| var row |
	[ row := RuntimeDiagnostics processes detect: [ :each | (each at: 2) = aName ] ifNone: [ nil ].
	row notNil and: [ (row at: 5) == #change ] ] whileFalse: [ Processor yield ].
	^ row
]

{ #category : #tests }
SharedQueueTest >> testAWaitSleepsUntilTheOtherSideHasDoneItsPart [
	"On both sides, in both kinds of queue: the process is #waiting, for a #change, at the head of a wait chain, and the put or the take of the other side ends it."
	#(#one #many) do: [ :mode | | queue name taker putter row |
		queue := SharedQueue new: 1 producers: mode consumers: mode.
		name := 'queueWaiter' , (Array new: 1) objectId printString.
		taker := [ :reference :mine | [ Processor activeProcess name: mine. (SharedQueue on: reference) next ] future ] value: queue reference value: name.
		row := self untilAsleep: name.
		self assert: #waiting equals: (row at: 4).
		self assert: (RuntimeDiagnostics waitChains anySatisfy: [ :chain | (chain at: 1) first first = row first and: [ (chain at: 2) not ] ]).
		queue nextPut: 1.
		self assert: 1 equals: taker value.
		queue nextPut: 2.
		putter := [ :reference :mine | [ Processor activeProcess name: mine. (SharedQueue on: reference) nextPut: 3 ] future ] value: queue reference value: name , 'b'.
		self untilAsleep: name , 'b'.
		self assert: 2 equals: queue next.
		self assert: 3 equals: putter value.
		self assert: 3 equals: queue next ]
]

{ #category : #tests }
SharedQueueTest >> testManyWaitersGetOneElementEach [
	| queue takers taken |
	queue := SharedQueue new: 2.
	takers := (1 to: 5) collect: [ :i | [ :reference | [ (SharedQueue on: reference) next ] future ] value: queue reference ].
	1 to: 5 do: [ :i | queue nextPut: i ].
	taken := takers collect: [ :each | each value ].
	self assert: 5 equals: taken asSet size.
	self assert: queue isEmpty
]

{ #category : #tests }
SharedQueueTest >> testACancelledWaitLeavesTheQueueAsItWas [
	| queue name task |
	queue := SharedQueue new: 2.
	name := 'queueWaiter' , (Array new: 1) objectId printString.
	task := [ :reference :mine | Task execute: [ Processor activeProcess name: mine. (SharedQueue on: reference) next ] ] value: queue reference value: name.
	self untilAsleep: name.
	task cancel.
	self assert: task awaitOutcome isCancelled.
	queue nextPut: 7.
	self assert: 7 equals: queue next
]

{ #category : #tests }
SharedQueueTest >> testAWaitWithdrawsItsOwnWatchAlone [
	| queue later |
	later := [ :reference | [ SystemClock sleepMillis: 20. (SharedQueue on: reference) nextPut: 1 ] future ].
	queue := SharedQueue new: 2.
	later value: queue reference.
	self assert: 1 equals: queue next.
	self assert: 0 equals: Processor unwatchAll.
	queue watchPuts.
	later value: queue reference.
	self assert: 1 equals: queue next.
	"The program's own stays."
	self assert: 1 equals: Processor unwatchAll
]

{ #category : #tests }
SharedQueueTest >> testAWaitInsideATransactionEndsToo [
	"There it looks again and again, for a transaction has no wait for another's change."
	| queue |
	queue := SharedQueue new: 2.
	[ :reference | [ 40 timesRepeat: [ Processor yield ]. (SharedQueue on: reference) nextPut: 1; nextPut: 2 ] future ] value: queue reference.
	self assert: 3 equals: (Transaction atomic: [ queue next + queue next ])
]

{ #category : #tests }
SharedQueueTest >> testACancelledConsumerHasTheElementOrLeavesIt [
	"Two of five consumers are cancelled, at another moment each time, and each says on its way out what next has answered it. What nobody has is still in the queue. An element taken and not answered would be missing."
	| queue got |
	queue := SharedQueue new: 2.
	got := SharedStorage size: 5 initial: nil.
	1 to: 300 do: [ :round | | tasks putting var left |
		1 to: 5 do: [ :i | got at: i put: nil ].
		tasks := (1 to: 5) collect: [ :i |
			[ :reference | Task execute: [ | var mine |
				[ mine := (SharedQueue on: reference) next ] ensure: [ got at: i put: mine ] ] ] value: queue reference ].
		putting := [ :reference | [ 1 to: 5 do: [ :i | (SharedQueue on: reference) nextPut: i ] ] future ] value: queue reference.
		round \\ 50 timesRepeat: [ Processor yield ].
		(tasks at: 1) cancel.
		(tasks at: 3) cancel.
		tasks do: [ :each | each awaitOutcome ].
		left := ((1 to: 5) select: [ :i | (got at: i) isNil ]) size.
		left timesRepeat: [ queue next ].
		putting value.
		self assert: queue isEmpty ]
]
