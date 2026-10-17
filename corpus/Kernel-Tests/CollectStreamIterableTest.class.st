"The Iterable contract (ADR-010) run against CollectStream, the lazy result of collect: on a
stream: the fixture adds one to each element of a ReadStream, so the elements are supplied by
the block as they are read; consuming like every stream."
Class {
	#name : #CollectStreamIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
CollectStreamIterableTest >> newIterable [
	^ (ReadStream on: #(2 0 3 4 8)) collect: [ :each | each + 1 ]
]

{ #category : #fixture }
CollectStreamIterableTest >> fixtureKind [
	^ #stream
]
