"The Iterable contract (ADR-010) run against ReadStream, the third tier: do: supplies the
remaining elements and consumes them, collect: and select: answer lazy streams."
Class {
	#name : #ReadStreamIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ReadStreamIterableTest >> newIterable [
	^ ReadStream on: self elements
]

{ #category : #fixture }
ReadStreamIterableTest >> fixtureKind [
	^ #stream
]
