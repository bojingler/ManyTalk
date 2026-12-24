"Bag beyond the Iterable contract (BagIterableTest): ANSI's <Bag> and <Bag factory> as the
library audit's L1c table has them (slice WS-L1c) — occurrences counted by = and hash, one
removed at a time, add:withOccurrences:, nil refused, collect: answering a Bag — and an owned
Bag's updates inside an aborted attempt rolled back with the attempt's other writes (§17.4)."
Class {
	#name : #BagTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
BagTest >> testOccurrencesAreCounted [
	| bag |
	bag := Bag withAll: #(1 2 2 3 3 3).
	self assert: 6 equals: bag size.
	self assert: 1 equals: (bag occurrencesOf: 1).
	self assert: 3 equals: (bag occurrencesOf: 3).
	self assert: 0 equals: (bag occurrencesOf: 4).
	self assert: (bag includes: 2).
	self deny: (bag includes: 4)
]

{ #category : #tests }
BagTest >> testElementsAreDistinctByEquality [
	"Two equal Strings are one element occurring twice."
	| bag |
	bag := Bag new.
	bag add: 'abc'; add: 'ab' , 'c'.
	self assert: 2 equals: (bag occurrencesOf: 'abc')
]

{ #category : #tests }
BagTest >> testAddWithOccurrences [
	| bag |
	bag := Bag new.
	self assert: #x equals: (bag add: #x withOccurrences: 3).
	bag add: #x.
	self assert: 4 equals: (bag occurrencesOf: #x).
	self assert: 4 equals: bag size.
	self should: [ bag add: #y withOccurrences: 0 ] raise: InvalidArgument.
	self should: [ bag add: #y withOccurrences: -1 ] raise: InvalidArgument.
	self assert: 4 equals: bag size
]

{ #category : #tests }
BagTest >> testEqualElementsAreOccurrencesOfTheFirstAdded [
	"1 = 1.0 with equal hashes (spec §1.8.4): 1.0 is a second occurrence of 1, and do:
	supplies the element as it was first added, whatever form a later add: or remove: used."
	| bag seen |
	bag := Bag new.
	bag add: 1; add: 1.0; add: 1.0.
	self assert: 3 equals: (bag occurrencesOf: 1).
	self assert: 3 equals: (bag occurrencesOf: 1.0).
	bag remove: 1.0.
	seen := OrderedCollection new.
	bag do: [ :each | seen add: each ].
	self assert: 2 equals: seen size.
	self assert: (seen allSatisfy: [ :each | each class == SmallInteger ])
]

{ #category : #tests }
BagTest >> testNilIsRefused [
	self should: [ Bag new add: nil ] raise: Error.
	self assert: 0 equals: (Bag new occurrencesOf: nil)
]

{ #category : #tests }
BagTest >> testRemoveTakesOneOccurrence [
	| bag |
	bag := Bag withAll: #(7 7 8).
	self assert: 7 equals: (bag remove: 7).
	self assert: 1 equals: (bag occurrencesOf: 7).
	bag remove: 7.
	self deny: (bag includes: 7).
	self assert: 1 equals: bag size.
	self assert: #absent equals: (bag remove: 7 ifAbsent: [ #absent ]).
	self should: [ bag remove: 7 ] raise: Error
]

{ #category : #tests }
BagTest >> testDoSuppliesEachOccurrence [
	| bag seen |
	bag := Bag new.
	bag add: 5 withOccurrences: 2; add: 6.
	seen := OrderedCollection new.
	bag do: [ :each | seen add: each ].
	self assert: #(5 5 6) asArray equals: seen asArray sorted
]

{ #category : #tests }
BagTest >> testCollectAnswersABag [
	"ANSI: a Bag's collect: answers a Bag, which keeps equal results as occurrences."
	| collected |
	collected := (Bag withAll: #(1 2 3 4)) collect: [ :each | each \\ 2 ].
	self assert: Bag equals: collected class.
	self assert: 2 equals: (collected occurrencesOf: 0).
	self assert: 2 equals: (collected occurrencesOf: 1)
]

{ #category : #tests }
BagTest >> testFactoryAndConversion [
	| bag |
	bag := Bag with: 1 with: 1 with: 2 with: 3.
	self assert: 4 equals: bag size.
	self assert: 2 equals: (bag occurrencesOf: 1).
	self assert: 0 equals: (Bag new: 100) size.
	self assert: 2 equals: ('hello' asBag occurrencesOf: $l).
	self assert: bag equals: bag asBag
]

{ #category : #tests }
BagTest >> testCopyIsIndependent [
	| bag copy |
	bag := Bag withAll: #(1 1).
	copy := bag copy.
	copy add: 1.
	self assert: 2 equals: (bag occurrencesOf: 1).
	self assert: 3 equals: (copy occurrencesOf: 1)
]

{ #category : #tests }
BagTest >> testAnAbortedAttemptRollsBackTheUpdates [
	"§17.4: the adds and removes of an aborted attempt are undone with its other writes."
	| bag |
	bag := Bag withAll: #(1 2 2).
	[ Transaction atomic: [
		bag add: 3 withOccurrences: 5.
		bag remove: 2.
		bag remove: 1.
		1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: 3 equals: bag size.
	self assert: 1 equals: (bag occurrencesOf: 1).
	self assert: 2 equals: (bag occurrencesOf: 2).
	self assert: 0 equals: (bag occurrencesOf: 3)
]

{ #category : #tests }
BagTest >> testACommittedAttemptKeepsTheUpdates [
	| bag |
	bag := Bag new.
	Transaction atomic: [ bag add: #a withOccurrences: 2 ].
	self assert: 2 equals: (bag occurrencesOf: #a)
]
