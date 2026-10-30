"The Iterable contract (ADR-010) run against WeakIdentitySet, the weak tier (ADR-023 A.5): a
collection, unordered — the elements compared as a multiset, sorted by their numbers —, repeatable
for the elements something else holds. Its elements are identity objects the test holds —
WeakElementFixtures made in setUp, since a weak position refuses values —; the blocks read their
numbers, and collect: and select: answer IdentitySets, the set's species."
Class {
	#name : #WeakIdentitySetIterableTest,
	#superclass : #IterableContractTest,
	#instVars : [ 'held' ],
	#category : 'Kernel-Tests'
}

{ #category : #running }
WeakIdentitySetIterableTest >> setUp [
	held := #(3 1 4 5 9) collect: [ :each | WeakElementFixture number: each ]
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> newIterable [
	^ WeakIdentitySet withAll: self elements
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> elements [
	^ held
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> isOrdered [
	^ false
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> absentElement [
	^ WeakElementFixture number: 42
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> collectBlock [
	^ [ :each | each number + 1 ]
]

{ #category : #fixture }
WeakIdentitySetIterableTest >> selectBlock [
	^ [ :each | each number > 3 ]
]
