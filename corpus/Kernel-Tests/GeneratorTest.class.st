"Generator (ADR-011 H.7, closing ADR-010's open question): a producer running in its own Task
feeding the enumerating process through a SharedQueue. Elements in order, the pull protocol
(next, atEnd, peek), a producer that runs ahead by at most the capacity (a counter the producer
increments through a snapshotted cell stays private, the elements arrive in order), lazy and
kind-preserving collect: and select:, an infinite producer stopped by detect: and close, the
producer's failure re-delivered to the consumer (a process-owned element is a BoundaryViolation
in the producer), construction rejected before any process exists (an unnamed mutable cell, a
block of the wrong arity, a capacity that is not a positive Integer), the snapshot plan of
on:under: (ADR-013), and capacity: — set before the first pull, Error afterwards, the enumeration
unaffected. Every generator that may still be producing is closed, so no producer is left
polling when the test ends."
Class {
	#name : #GeneratorTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
GeneratorTest >> testSuppliesTheYieldedElementsInOrder [
	| generator var collected |
	generator := Generator on: [ :yielder | 1 to: 5 do: [ :i | yielder yield: i * i ] ].
	self assert: generator isIterable.
	self deny: generator isCollection.
	self deny: generator isStream.
	self deny: generator isProducing.
	collected := OrderedCollection new.
	generator do: [ :each | collected add: each ].
	self assert: #(1 4 9 16 25) asArray equals: collected asArray.
	self assert: generator atEnd.
	self deny: generator isProducing.
	"The third tier: a second enumeration supplies nothing."
	collected := OrderedCollection new.
	generator do: [ :each | collected add: each ].
	self assert: collected isEmpty
]

{ #category : #tests }
GeneratorTest >> testPullProtocol [
	| generator |
	generator := Generator on: [ :yielder | yielder yieldAll: #(#a #b #c) ].
	self deny: generator atEnd.
	self assert: #a equals: generator peek.
	self assert: #a equals: generator peek.
	self assert: #a equals: generator next.
	self assert: #b equals: generator next.
	self deny: generator atEnd.
	self assert: #c equals: generator next.
	self assert: generator atEnd.
	self assert: generator next isNil.
	self assert: generator peek isNil
]

{ #category : #tests }
GeneratorTest >> testProducerRunsAheadByTheCapacityOnly [
	"With a queue of two the producer of twenty elements waits for the consumer; the
	snapshotted counter is the producer's private cell (§6.9.4) and the creator's stays 0."
	| var count generator collected |
	count := 0.
	generator := (Generator on: [ :yielder | 20 timesRepeat: [ count := count + 1. yielder yield: count ] ] under: #(count)) capacity: 2.
	collected := OrderedCollection new.
	generator do: [ :each | collected add: each ].
	self assert: 20 equals: collected size.
	self assert: 1 equals: collected first.
	self assert: 20 equals: collected last.
	self assert: 0 equals: count
]

{ #category : #tests }
GeneratorTest >> testCollectAndSelectAreLazyGenerators [
	| generator derived collected |
	generator := Generator on: [ :yielder | 1 to: 6 do: [ :i | yielder yield: i ] ].
	derived := (generator collect: [ :each | each * 10 ]) select: [ :each | each > 25 ].
	self assert: (derived isKindOf: Generator).
	self deny: generator isProducing.
	collected := OrderedCollection new.
	derived do: [ :each | collected add: each ].
	self assert: #(30 40 50 60) asArray equals: collected asArray.
	self assert: derived atEnd.
	self assert: generator atEnd
]

{ #category : #tests }
GeneratorTest >> testInfiniteProducerIsStoppedByDetectAndClose [
	| generator |
	generator := (Generator on: [ :yielder | | var n | n := 0. [ true ] whileTrue: [ n := n + 1. yielder yield: n ] ]) capacity: 4.
	self assert: 8 equals: (generator detect: [ :each | each > 7 ]).
	self assert: generator isProducing.
	self deny: generator isClosed.
	generator close.
	self assert: generator isClosed.
	self assert: generator atEnd.
	self assert: generator next isNil.
	"The producer receives the cancellation at its next park or cancellation point and settles
	as cancelled; the enumeration is over either way."
	[ generator isProducing ] whileTrue: [ Processor yield ].
	self assert: 'a Generator(cancelled)' equals: generator printString
]

{ #category : #tests }
GeneratorTest >> testProducerFailureReachesTheConsumer [
	"A process-owned element fails yield: in the producer with BoundaryViolation; the consumer
	meets the producer's safe failure where it enumerates (§9.3), after the elements that did
	cross — delivered typed, as a fresh BoundaryViolation (§19.11.8; ADR-011 F.3)."
	| generator collected |
	generator := Generator on: [ :yielder | yielder yield: 1. yielder yield: OrderedCollection new. yielder yield: 3 ].
	collected := OrderedCollection new.
	self should: [ generator do: [ :each | collected add: each ] ] raise: BoundaryViolation.
	self assert: #(1) asArray equals: collected asArray.
	self assert: generator atEnd.
	self assert: generator isClosed
]

{ #category : #tests }
GeneratorTest >> testConstructionIsRejectedBeforeAnyProcessExists [
	<expectsBoundaryRejection>
	| var counter |
	counter := 0.
	self should: [ Generator on: [ :yielder | yielder yield: (counter := counter + 1) ] ] raise: InvalidCapture.
	self should: [ Generator on: [ 1 ] ] raise: InvalidArgument.
	self should: [ (Generator on: [ :yielder | yielder yield: 1 ]) capacity: 0 ] raise: InvalidArgument.
	self should: [ Generator new ] raise: Error.
	self assert: 0 equals: counter
]

{ #category : #tests }
GeneratorTest >> testCapacityIsSetBeforeTheFirstPull [
	"capacity: answers the generator and may be repeated until the first pull creates the
	producer and its queue; afterwards it signals Error and changes nothing, and the enumeration
	goes on (ADR-013 §1: the queue capacity is not part of the under: form)."
	| var generator derived collected |
	generator := (Generator on: [ :yielder | 1 to: 6 do: [ :i | yielder yield: i ] ]) capacity: 1.
	self assert: (generator isKindOf: Generator).
	generator capacity: 2.
	derived := generator collect: [ :each | each * 10 ].
	derived capacity: 3.
	self deny: generator isProducing.
	self should: [ generator capacity: 0 ] raise: InvalidArgument.
	self should: [ generator capacity: nil ] raise: InvalidArgument.
	self assert: 10 equals: derived next.
	self should: [ generator capacity: 4 ] raise: Error.
	self assert: (([ derived capacity: 4. 'accepted' ] on: Error do: [ :e | e return: e messageText ])
		includesSubstring: 'before the first pull').
	collected := OrderedCollection new.
	derived do: [ :each | collected add: each ].
	self assert: #(20 30 40 50 60) asArray equals: collected asArray.
	self assert: generator atEnd.
	self should: [ generator capacity: 4 ] raise: Error.
	"A generator closed before its first pull never starts; its capacity is never used."
	generator := Generator on: [ :yielder | yielder yield: 1 ].
	generator close.
	self assert: (generator capacity: 5) == generator.
	self assert: generator atEnd
]

{ #category : #tests }
GeneratorTest >> testTheConsumerSleepsUntilAnElementOrTheEndComes [
	"The wait of SharedQueue, for two things at once: an element, and the producer's end without one."
	| name generator reader |
	name := 'generatorReader' , (Array new: 1) objectId printString.
	reader := [ :mine | [ | read |
		Processor activeProcess name: mine.
		read := Generator on: [ :out | SystemClock sleepMillis: 50. out yield: 1. SystemClock sleepMillis: 50 ].
		{ read next. read next. read atEnd } asLiteralArray ] future ] value: name.
	[ (RuntimeDiagnostics processes detect: [ :each | (each at: 2) = name and: [ (each at: 5) == #change ] ] ifNone: [ nil ]) isNil ] whileTrue: [ Processor yield ].
	self assert: #(1 nil true) equals: reader value.
	generator := Generator on: [ :out | SystemClock sleepMillis: 50. Error signal: 'no more' ].
	self assert: 'no more' equals: ([ generator next ] on: Error do: [ :e | e return: e messageText ])
]
