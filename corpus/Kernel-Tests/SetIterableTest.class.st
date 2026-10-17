"The Iterable contract (ADR-010) run against Set, an owned hashed collection: unordered, so the
elements are compared as a multiset; repeatable while unmutated."
Class {
	#name : #SetIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SetIterableTest >> newIterable [
	^ Set withAll: self elements
]

{ #category : #fixture }
SetIterableTest >> isOrdered [
	^ false
]
