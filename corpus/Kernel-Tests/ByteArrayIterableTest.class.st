"The Iterable contract (ADR-010) run against ByteArray, a value sequence of small Integers:
pure, always repeatable; collect: answers an Array, select: a ByteArray."
Class {
	#name : #ByteArrayIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ByteArrayIterableTest >> newIterable [
	^ #[3 1 4 5 9]
]
