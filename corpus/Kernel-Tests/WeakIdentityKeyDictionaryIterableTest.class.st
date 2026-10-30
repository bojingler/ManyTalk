"The Iterable contract (ADR-010) run against WeakIdentityKeyDictionary, the weak tier (ADR-023
A.5), whose do: supplies the values: a collection, unordered, repeatable for the entries whose
keys something else holds. The keys are identity objects the test holds — WeakElementFixtures made
in setUp, since a weak key refuses values —, the values the contract's numbers, which a value
position takes; collect: and select: answer IdentityDictionaries, the dictionary's species, from
each key to its collected or selected value."
Class {
	#name : #WeakIdentityKeyDictionaryIterableTest,
	#superclass : #IterableContractTest,
	#instVars : [ 'keys' ],
	#category : 'Kernel-Tests'
}

{ #category : #running }
WeakIdentityKeyDictionaryIterableTest >> setUp [
	keys := #(1 2 3 4 5) collect: [ :each | WeakElementFixture number: each ]
]

{ #category : #fixture }
WeakIdentityKeyDictionaryIterableTest >> newIterable [
	| dictionary |
	dictionary := WeakIdentityKeyDictionary new.
	self elements doWithIndex: [ :each :index | dictionary at: (keys at: index) put: each ].
	^ dictionary
]

{ #category : #fixture }
WeakIdentityKeyDictionaryIterableTest >> isOrdered [
	^ false
]
