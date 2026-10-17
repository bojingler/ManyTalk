"The Iterable contract (ADR-010) run against Generator, the consuming iterable fed by a producer
task (ADR-011 H.7): fixture kind #generator — consumed by one enumeration like a stream, but not
a Stream, and collect: and select: answer generators. The producer yields the five elements of a
read-only literal Array, which crosses into the producer as a shared object; the queue is wider
than the elements, so an enumeration that stops early leaves no producer waiting."
Class {
	#name : #GeneratorIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
GeneratorIterableTest >> newIterable [
	^ Generator on: [ :yielder | yielder yieldAll: #(3 1 4 5 9) ]
]

{ #category : #fixture }
GeneratorIterableTest >> fixtureKind [
	^ #generator
]
