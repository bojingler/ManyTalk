"The Iterable contract (ADR-010) run against Dictionary, whose do: supplies the values (keys
1 to 5 here): unordered; collect: answers a Dictionary with the same keys, each at its result
(D174 (5), slice WS-L1c; an OrderedCollection of the results before), and select: a Dictionary
of the matching entries, both collections."
Class {
	#name : #DictionaryIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
DictionaryIterableTest >> newIterable [
	| dictionary |
	dictionary := Dictionary new.
	self elements doWithIndex: [ :each :index | dictionary at: index put: each ].
	^ dictionary
]

{ #category : #fixture }
DictionaryIterableTest >> isOrdered [
	^ false
]
