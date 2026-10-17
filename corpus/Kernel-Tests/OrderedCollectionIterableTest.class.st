"The Iterable contract (ADR-010) run against OrderedCollection, an owned collection: ordered,
repeatable while unmutated."
Class {
	#name : #OrderedCollectionIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
OrderedCollectionIterableTest >> newIterable [
	^ OrderedCollection withAll: self elements
]
