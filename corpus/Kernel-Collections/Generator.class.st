"I supply the elements a producer block yields, one at a time, to the block of do: — an Iterable
of the third tier of ADR-010 (consuming: a second enumeration supplies nothing), closing the
contract's open question as ADR-011 H.7 decided. Generator on: [ :yielder | ... yielder yield: x
... ] runs the producer in its own logical process: the block is made a SafeCallable at
construction (asSafeCallableUnder:, with the plan of on:under:, ADR-013; InvalidCapture for an
unnamed mutable cell, an inadmissible capture, a plan with borrow or allocation requests or a
lexical ^, before any process exists) and,
when the first element is asked for, a Task invokes it with a GeneratorYielder over a bounded
SharedQueue; the elements cross from the producer task to the enumerating process through the
queue (spec §4.14; ADR-011 H.2), so a generator supplies VALUES and shared or protocol objects — a
process-owned element fails yield: in the producer with BoundaryViolation, which ends the
producer and reaches the consumer as the producer's safe failure (IndependentFailure or its typed
reconstruction, §9.3) at the point of enumeration. The producer runs ahead of the consumer by at
most the queue's capacity (16 by default; capacity: before the first pull, Error afterwards) and
waits otherwise; it may be infinite. A producer that ends by itself ends the enumeration; a
cancelled one (close) ends it quietly.

Consumer protocol: do: (and the whole Iterable protocol derived from it), the pull protocol next,
atEnd and peek for one element at a time, collect: and select: answering lazy generators over me
(kind-preserving, constant space: nothing is pulled until the result is enumerated), and close,
which cancels the producer through its owner-bound control handle (§8.11.3) and ends the
enumeration. Close an abandoned generator whose producer may still be waiting on a full queue:
it otherwise polls until the producer ends by itself. The channel (GeneratorChannel) and I are
owned by the creating process and do not cross boundaries; only the queue's SharedReference does.
Effects (§30.1): atEnd, next and do: are managed reads of shared storage plus a lifecycle
observation of the producer's Future (a Level 0 barrier); construction is a managed write;
starting the producer is an independent creation. Callback blocks of the enumeration protocol are
ordinary local block input (§6.9.11), invoked in the enumerating process."
Class {
	#name : #Generator,
	#superclass : #Iterable,
	#instVars : [ 'source', 'channel' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Generator class >> on: aBlock [
	"A generator over aBlock, a one-argument block receiving the yielder; the block must capture
	no mutable cell (name them in the plan of on:under:)."
	<boundaryBlock: 1 kind: #independent>
	^ self on: aBlock under: #()
]

{ #category : #'instance creation' }
Generator class >> on: aBlock under: aPlan [
	"A generator over aBlock whose mutable cells named by aPlan (ADR-013: anything that answers
	asCapturePlan, typically the shorthand #(count)) are snapshotted into the producer's
	template, with a queue of sixteen elements (capacity: sets another before the first pull).
	The block is converted to a SafeCallable here (asSafeCallableUnder:), so a capture the
	boundary rejects, an unnamed mutable cell or a plan with borrow or allocation requests fails
	now with InvalidCapture, before any process exists (§6.9.9, §4.21.2)."
	<boundaryBlock: 1 kind: #independent>
	aBlock numArgs = 1 ifFalse: [ ^ InvalidArgument signal: 'a generator block takes the yielder as its one argument' ].
	^ [ :producer | self basicNew setSource: producer channel: producer ]
		value: (GeneratorChannel callable: (aBlock asSafeCallableUnder: aPlan) capacity: 16)
]

{ #category : #'instance creation' }
Generator class >> over: aPullSource channel: aGeneratorChannel [
	"Private: a derived generator pulling from aPullSource (a lazy stream over another
	generator) and closing aGeneratorChannel."
	^ self basicNew setSource: aPullSource channel: aGeneratorChannel
]

{ #category : #'instance creation' }
Generator class >> new [
	^ self shouldNotImplement
]

{ #category : #initialization }
Generator >> setSource: aPullSource channel: aGeneratorChannel [
	source := aPullSource.
	channel := aGeneratorChannel
]

{ #category : #configuring }
Generator >> capacity: anInteger [
	"Let the producer run at most anInteger elements ahead of the consumer (the capacity of its
	queue, 16 by default) and answer the receiver: (Generator on: aBlock under: aPlan)
	capacity: 4 is the generator. A queue parameter is neither plan nor result contract, so it
	is not part of the under: form (ADR-013 §1). Valid until the first pull: the producer and
	its queue are created lazily by the first atEnd, next, peek or do:, and a queue keeps its
	capacity, so afterwards capacity: signals Error and changes nothing (a closed generator that
	never started accepts it and never uses it). A capacity that is not a positive Integer is
	InvalidArgument. A derived generator (collect:, select:) shares the producer and sets the
	same capacity."
	channel capacity: anInteger
]

{ #category : #enumerating }
Generator >> do: aBlock [
	"Evaluate aBlock with each element the producer yields, starting the producer if it has
	not started; consuming (ADR-010 tier 3). Ends when the producer ends or is closed; a failed
	producer re-delivers its failure here (§9.3)."
	[ self atEnd ] whileFalse: [ aBlock value: self next ]
]

{ #category : #reading }
Generator >> next [
	"The next element, consumed, or nil at the end (and nil for a nil element: atEnd tells)."
	^ source next
]

{ #category : #reading }
Generator >> peek [
	"The next element without consuming it, or nil at the end."
	^ source peek
]

{ #category : #testing }
Generator >> atEnd [
	"Whether no element remains: waits for the producer to yield or end when the queue is
	empty."
	^ source atEnd
]

{ #category : #enumerating }
Generator >> collect: aBlock [
	"A lazy generator supplying aBlock's result for each of my elements, pulled only as it is
	enumerated; closing it closes me."
	^ self class over: (CollectStream on: self collect: aBlock) channel: channel
]

{ #category : #enumerating }
Generator >> select: aBlock [
	"A lazy generator supplying the elements for which aBlock answers true, pulled only as it
	is enumerated; closing it closes me."
	^ self class over: (SelectStream on: self select: aBlock) channel: channel
]

{ #category : #closing }
Generator >> close [
	"Cancel the producer through its control handle (a producer not yet started never starts)
	and end the enumeration: atEnd answers true from now on."
	channel close
]

{ #category : #testing }
Generator >> isClosed [
	^ channel isClosed
]

{ #category : #testing }
Generator >> isProducing [
	"Whether the producer task has started and is not yet terminal."
	^ channel isProducing
]

{ #category : #printing }
Generator >> printOn: aStream [
	aStream nextPutAll: 'a Generator('; nextPutAll: channel producerState; nextPut: $)
]
