"The Iterable contract (ADR-010) run against Bag (slice WS-L1c), an owned collection that counts
its elements: unordered, so the elements are compared as a multiset; collect: answers a Bag."
Class {
	#name : #BagIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
BagIterableTest >> newIterable [
	^ Bag withAll: self elements
]

{ #category : #fixture }
BagIterableTest >> isOrdered [
	^ false
]
