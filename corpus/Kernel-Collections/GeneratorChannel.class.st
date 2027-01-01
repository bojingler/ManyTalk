"I am the consumer side of a Generator (ADR-011 H.7): the producer's SafeCallable, the capacity
of its queue (capacity:, until start), the Task that runs it, the SharedQueue the elements
arrive through, and a one-element buffer for peek. I am
owned by the enumerating process and never cross a boundary; the Task is owner-bound anyway
(§8.11.3). start spawns the producer once: Task execute: [ producer value: (GeneratorYielder on:
reference) ] with the callable and the queue's SharedReference as the block's only imports,
both admissible (immutable bindings of a binding block). fill is the pull step: it takes an
element from the queue when there is one, otherwise waits (awaitElementOrEnd) while the producer's
Future is pending, and when the producer is terminal
drains what it put before ending; a failed producer is re-delivered to the consumer as control
through Future >> value (§9.3), a completed or cancelled one ends the enumeration. close cancels
the task (a cancellation request through the control handle, delivered at the producer's next
park or cancellation point, §8.2) and ends the enumeration. The wait is SharedQueue's, for an element
or for the producer's end, whichever comes first."
Class {
	#name : #GeneratorChannel,
	#superclass : #IdentityObject,
	#instVars : [ 'callable', 'capacity', 'queue', 'task', 'buffer', 'buffered', 'closed' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
GeneratorChannel class >> callable: aSafeCallable capacity: anInteger [
	^ self new setCallable: aSafeCallable; capacity: anInteger; yourself
]

{ #category : #initialization }
GeneratorChannel >> setCallable: aSafeCallable [
	callable := aSafeCallable.
	buffered := false.
	closed := false
]

{ #category : #configuring }
GeneratorChannel >> capacity: anInteger [
	"The capacity of the queue start creates (Generator >> capacity:): a positive Integer
	(InvalidArgument otherwise), set before the producer starts; once the queue exists it keeps
	its capacity, so a later change signals Error and changes nothing."
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the capacity must be a positive Integer' ].
	task isNil ifFalse: [ ^ self error: 'a generator''s capacity is set before the first pull: its producer has started' ].
	capacity := anInteger
]

{ #category : #private }
GeneratorChannel >> start [
	"Spawn the producer task once. The spawned block imports the callable and the queue's
	reference only (immutable bindings of the binding block: both pass the boundary); it does
	not reference self."
	task isNil ifFalse: [ ^ self ].
	queue := SharedQueue new: capacity producers: #one consumers: #one.
	task := [ :producer :reference | Task execute: [ producer value: (GeneratorYielder on: reference) ] ]
		value: callable
		value: queue reference
]

{ #category : #private }
GeneratorChannel >> fill [
	"Make an element available in the buffer and answer true, or answer false at the end:
	take from the queue when it holds one; otherwise, while the producer is pending, wait for one;
	once the producer is terminal, drain the queue and then end (finish)."
	buffered ifTrue: [ ^ true ].
	closed ifTrue: [ ^ false ].
	self start.
	[ queue isEmpty and: [ task observation isPending ] ] whileTrue: [ self awaitElementOrEnd ].
	"What the producer put last it put before it ended: a terminal producer's queue is looked at again."
	queue isEmpty ifTrue: [ ^ self finish ].
	buffer := queue next.
	buffered := true.
	^ true
]

{ #category : #private }
GeneratorChannel >> awaitElementOrEnd [
	"Wait until the queue has an element or the producer has ended, as SharedQueue waits for an
	element (awaitChangeOf:from:for:): a few looks, then a sleep that a put or the settlement ends. A
	yield alone where the running code may not wait so, inside a transaction. Answers early now and
	then; the caller looks again."
	| var epoch |
	Transaction restrictsEffects ifTrue: [ ^ Processor yield ].
	16 timesRepeat: [
		(queue isEmpty and: [ task observation isPending ]) ifFalse: [ ^ self ].
		Processor yield ].
	queue watchPuts.
	[
		epoch := Processor eventCount.
		(queue isEmpty and: [ task observation watchSettlement not ]) ifTrue: [
			Processor awaitEventAfter: epoch for: #'an element of a Generator' of: queue reference ] ]
		ensure: [ queue unwatchPuts ]
]

{ #category : #private }
GeneratorChannel >> finish [
	"The producer is terminal and the queue is drained. A failed producer re-delivers its
	failure as control (Future >> value: IndependentFailure or the typed reconstruction, §9.3);
	a completed or cancelled producer ends the enumeration: answers false."
	| future |
	future := task observation.
	closed := true.
	future isFailed ifTrue: [ ^ future value ].
	^ false
]

{ #category : #testing }
GeneratorChannel >> atEnd [
	^ self fill not
]

{ #category : #reading }
GeneratorChannel >> peek [
	^ self fill ifTrue: [ buffer ] ifFalse: [ nil ]
]

{ #category : #reading }
GeneratorChannel >> next [
	| element |
	self fill ifFalse: [ ^ nil ].
	element := buffer.
	buffer := nil.
	buffered := false.
	^ element
]

{ #category : #closing }
GeneratorChannel >> close [
	"End the enumeration and cancel the producer: a started task receives a cancellation
	request through its control handle (§8.1, ADR-011 B.4); one not yet started never starts."
	closed := true.
	buffered := false.
	buffer := nil.
	task ifNotNil: [ :control | control cancel ]
]

{ #category : #testing }
GeneratorChannel >> isClosed [
	^ closed
]

{ #category : #testing }
GeneratorChannel >> isProducing [
	^ task notNil and: [ task observation isPending ]
]

{ #category : #accessing }
GeneratorChannel >> producerState [
	"#fresh before the producer started, else the producer Future's state (a lifecycle
	observation, §9.2)."
	^ task ifNil: [ #fresh ] ifNotNil: [ :control | control observation state ]
]
