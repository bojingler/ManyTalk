"The Iterable contract (ADR-010) run against ReadWriteStream, which restores the contract its
put-only superclass WriteStream opts out of: the elements are written, the stream reset, then
read back and consumed."
Class {
	#name : #ReadWriteStreamIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ReadWriteStreamIterableTest >> newIterable [
	^ (ReadWriteStream on: (Array new: 0)) nextPutAll: self elements; reset; yourself
]

{ #category : #fixture }
ReadWriteStreamIterableTest >> fixtureKind [
	^ #stream
]
