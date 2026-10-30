"The Iterable contract (ADR-010) run against WeakArray, the weak tier (ADR-023 A.5): a
collection, ordered, repeatable for the referents something else holds. Its elements are identity
objects the test holds — WeakElementFixtures made in setUp, since a weak position refuses values —,
so that the contract holds whatever a collection would clear; the blocks read their numbers, and
collect: and select: answer Arrays, WeakArray's species."
Class {
	#name : #WeakArrayIterableTest,
	#superclass : #IterableContractTest,
	#instVars : [ 'held' ],
	#category : 'Kernel-Tests'
}

{ #category : #running }
WeakArrayIterableTest >> setUp [
	held := #(3 1 4 5 9) collect: [ :each | WeakElementFixture number: each ]
]

{ #category : #fixture }
WeakArrayIterableTest >> newIterable [
	^ WeakArray withAll: self elements
]

{ #category : #fixture }
WeakArrayIterableTest >> elements [
	^ held
]

{ #category : #fixture }
WeakArrayIterableTest >> absentElement [
	^ WeakElementFixture number: 42
]

{ #category : #fixture }
WeakArrayIterableTest >> collectBlock [
	^ [ :each | each number + 1 ]
]

{ #category : #fixture }
WeakArrayIterableTest >> selectBlock [
	^ [ :each | each number > 3 ]
]
