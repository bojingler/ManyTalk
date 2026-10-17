"The Iterable contract (ADR-010) run against SelectStream, the lazy result of select: on a
stream: the fixture filters the zeros out of a ReadStream, so finding each element reads ahead
in the source; consuming like every stream."
Class {
	#name : #SelectStreamIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SelectStreamIterableTest >> newIterable [
	^ (ReadStream on: #(3 0 1 4 0 5 9 0)) select: [ :each | each > 0 ]
]

{ #category : #fixture }
SelectStreamIterableTest >> fixtureKind [
	^ #stream
]
