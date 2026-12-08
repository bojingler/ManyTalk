"The Iterable contract (ADR-010) run against SortedCollection (slice WS-L1c): do: supplies the
elements in the sort block's order, not the order of elements, so they are compared as a
multiset; select: and reject: answer SortedCollections, collect: an OrderedCollection (ANSI)."
Class {
	#name : #SortedCollectionIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SortedCollectionIterableTest >> newIterable [
	^ SortedCollection withAll: self elements
]

{ #category : #fixture }
SortedCollectionIterableTest >> isOrdered [
	^ false
]
