"The derived collection protocol of the library audit's L1c table on the identity branch (slice
WS-L1c): the tests, folds, sums and extremes, the set operations, flatCollect:, flattened,
groupedBy: and the conversions on Collection, and the ANSI sequence protocol on
SequenceableCollection, run against Arrays, OrderedCollections and Sets; each answer's class is
pinned with its contents, and the errors with their class. ValueSequenceProtocolTest runs the
same protocol on the value branch."
Class {
	#name : #CollectionProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #private }
CollectionProtocolTest >> oc [
	^ OrderedCollection withAll: #(3 1 4 1 5)
]

{ #category : #tests }
CollectionProtocolTest >> testEmptinessTests [
	self assert: #(1) isNotEmpty.
	self deny: #() isNotEmpty.
	self assert: #empty equals: (#() ifEmpty: [ #empty ]).
	self assert: #(1) equals: (#(1) ifEmpty: [ #empty ]).
	self assert: 1 equals: (#(1) ifNotEmpty: [ :c | c size ]).
	self assert: 7 equals: (#(1) ifNotEmpty: [ 7 ]).
	self assert: #() equals: (#() ifNotEmpty: [ :c | c size ]).
	self assert: #e equals: (Set new ifEmpty: [ #e ] ifNotEmpty: [ :c | #n ]).
	self assert: 2 equals: ((Set withAll: #(1 2)) ifEmpty: [ #e ] ifNotEmpty: [ :c | c size ])
]

{ #category : #tests }
CollectionProtocolTest >> testIncludesAllAndAny [
	self assert: (self oc includesAll: #(1 5)).
	self deny: (self oc includesAll: #(1 6)).
	self assert: (self oc includesAll: #()).
	self assert: (self oc includesAny: #(6 5)).
	self deny: (self oc includesAny: #(6 7)).
	self deny: (self oc includesAny: #())
]

{ #category : #tests }
CollectionProtocolTest >> testDetectIfFound [
	self assert: 40 equals: (self oc detect: [ :each | each > 3 ] ifFound: [ :each | each * 10 ]).
	self assert: nil equals: (self oc detect: [ :each | each > 9 ] ifFound: [ :each | each * 10 ]).
	self assert: #none equals: (self oc detect: [ :each | each > 9 ] ifFound: [ :each | each ] ifNone: [ #none ]).
	self assert: #found equals: (self oc detect: [ :each | each = 1 ] ifFound: [ #found ] ifNone: [ #none ])
]

{ #category : #tests }
CollectionProtocolTest >> testSumsAndAverages [
	self assert: 14 equals: self oc sum.
	self assert: 0 equals: #() sum.
	self assert: 28 equals: (self oc sum: [ :each | each * 2 ]).
	self assert: 0 equals: (#() sum: [ :each | each ]).
	self assert: 28 equals: (self oc detectSum: [ :each | each * 2 ]).
	self assert: 0 equals: (#() detectSum: [ :each | each ]).
	self assert: (14 / 5) equals: self oc average.
	self assert: 2 equals: #(1 2 3) average.
	self assert: 2.5 equals: #(2.0 3.0) average.
	self should: [ #() average ] raise: Error
]

{ #category : #tests }
CollectionProtocolTest >> testExtremes [
	self assert: 5 equals: self oc max.
	self assert: 1 equals: self oc min.
	self assert: 'b' equals: #('a' 'b') max.
	self should: [ #() max ] raise: Error.
	self should: [ OrderedCollection new min ] raise: Error.
	self assert: 'ccc' equals: (#('a' 'ccc' 'bb' 'ddd') detectMax: [ :each | each size ]).
	self assert: 'a' equals: (#('bb' 'a' 'ccc' 'e') detectMin: [ :each | each size ]).
	self assert: nil equals: (#() detectMax: [ :each | each ]).
	self assert: nil equals: (Set new detectMin: [ :each | each ])
]

{ #category : #tests }
CollectionProtocolTest >> testFoldAndReduce [
	self assert: 60 equals: (self oc fold: [ :a :b | a * b ]).
	self assert: 7 equals: (#(7) fold: [ :a :b | a + b ]).
	self assert: '3-1-4-1-5' equals: ((self oc collect: [ :each | each printString ]) reduce: [ :a :b | a , '-' , b ]).
	self should: [ #() fold: [ :a :b | a ] ] raise: Error
]

{ #category : #tests }
CollectionProtocolTest >> testCombinedEnumerations [
	| var result |
	result := self oc collect: [ :each | each * 2 ] thenSelect: [ :each | each > 5 ].
	self assert: OrderedCollection equals: result class.
	self assert: #(6 8 10) asArray equals: result asArray.
	result := self oc select: [ :each | each > 2 ] thenCollect: [ :each | each * 2 ].
	self assert: #(6 8 10) asArray equals: result asArray
]

{ #category : #tests }
CollectionProtocolTest >> testFlatCollectAndFlattened [
	| var result |
	result := #(1 2) flatCollect: [ :each | Array with: each with: each * 10 ].
	self assert: Array equals: result class.
	self assert: #(1 10 2 20) asArray equals: result.
	result := (OrderedCollection withAll: #(1 2)) flatCollect: [ :each | Array with: each ].
	self assert: OrderedCollection equals: result class.
	self assert: #(1 2 3 4 'five' #six) asArray equals: #(1 #(2 #(3 4)) 'five' #six) flattened.
	self assert: #(1 2 3) asArray equals: (OrderedCollection with: 1 with: (Set with: 2) with: #(3)) flattened
]

{ #category : #tests }
CollectionProtocolTest >> testGroupedBy [
	| groups |
	groups := self oc groupedBy: [ :each | each odd ].
	self assert: Dictionary equals: groups class.
	self assert: OrderedCollection equals: (groups at: true) class.
	self assert: #(3 1 1 5) asArray equals: (groups at: true) asArray.
	self assert: #(4) asArray equals: (groups at: false) asArray.
	self assert: #(4) asArray equals: ((#(4 5) groupedBy: [ :each | each even ]) at: true)
]

{ #category : #tests }
CollectionProtocolTest >> testSetOperations [
	| var result |
	self assert: #(3 4 5) asArray equals: (self oc difference: #(1 9)) asArray.
	result := self oc intersection: #(5 1 7).
	self assert: OrderedCollection equals: result class.
	self assert: #(1 5) asArray equals: result asArray.
	result := self oc union: #(9 3 2).
	self assert: #(3 1 4 5 9 2) asArray equals: result asArray.
	result := (Set withAll: #(1 2 3)) union: #(3 4).
	self assert: Set equals: result class.
	self assert: 4 equals: result size.
	self assert: #(2) asArray equals: ((Set withAll: #(1 2)) intersection: #(2 3)) asArray
]

{ #category : #tests }
CollectionProtocolTest >> testConversions [
	| sorted |
	self assert: Bag equals: self oc asBag class.
	self assert: 2 equals: (self oc asBag occurrencesOf: 1).
	self assert: #[3 1 4 1 5] equals: self oc asByteArray.
	sorted := self oc asSortedCollection.
	self assert: SortedCollection equals: sorted class.
	self assert: #(1 1 3 4 5) asArray equals: sorted asArray.
	self assert: #(5 4 3 1 1) asArray equals: (self oc asSortedCollection: [ :a :b | a > b ]) asArray.
	self assert: 1 equals: ((OrderedCollection with: #a -> 1) asDictionary at: #a).
	self assert: self oc equals: self oc rehash
]

{ #category : #tests }
CollectionProtocolTest >> testRehashPlacesTheMembersAgain [
	| set |
	set := Set withAll: #(1 2 3).
	self assert: set == set rehash.
	self assert: (set includes: 2).
	self assert: 3 equals: set size
]

{ #category : #tests }
CollectionProtocolTest >> testWithWithWithWith [
	self assert: #(1 2 3 4) asArray equals: (OrderedCollection with: 1 with: 2 with: 3 with: 4) asArray.
	self assert: 3 equals: (Set with: 1 with: 2 with: 3 with: 3) size.
	self assert: #(0 0 0) asArray equals: (Array new: 3 withAll: 0)
]

{ #category : #tests }
CollectionProtocolTest >> testSequenceAccess [
	self assert: 4 equals: (self oc at: 3 ifAbsent: [ 0 ]).
	self assert: 0 equals: (self oc at: 9 ifAbsent: [ 0 ]).
	self assert: 0 equals: (self oc at: 0 ifAbsent: [ 0 ]).
	self assert: 4 equals: (self oc after: 1).
	self assert: 1 equals: (self oc before: 4).
	self should: [ self oc after: 5 ] raise: Error.
	self should: [ self oc before: 3 ] raise: Error.
	self should: [ self oc after: 9 ] raise: Error.
	self assert: 3 equals: (self oc findFirst: [ :each | each > 3 ]).
	self assert: 5 equals: (self oc findLast: [ :each | each > 3 ]).
	self assert: 0 equals: (self oc findFirst: [ :each | each > 9 ]).
	self assert: 0 equals: (#() findLast: [ :each | true ])
]

{ #category : #tests }
CollectionProtocolTest >> testIndexOfSubCollection [
	self assert: 2 equals: (#(3 1 4 1 4) indexOfSubCollection: #(1 4) startingAt: 1).
	self assert: 4 equals: (#(3 1 4 1 4) indexOfSubCollection: #(1 4) startingAt: 3).
	self assert: 0 equals: (#(3 1 4 1 4) indexOfSubCollection: #(4 4) startingAt: 1).
	self assert: #no equals: (#(3 1) indexOfSubCollection: #(1 3) startingAt: 1 ifAbsent: [ #no ]).
	self assert: 2 equals: (#(3 1) indexOfSubCollection: #() startingAt: 2)
]

{ #category : #tests }
CollectionProtocolTest >> testRangeEnumerations [
	| var seen |
	seen := OrderedCollection new.
	self oc from: 2 to: 4 do: [ :each | seen add: each ].
	self assert: #(1 4 1) asArray equals: seen asArray.
	seen := OrderedCollection new.
	#(7 8 9) from: 2 to: 3 keysAndValuesDo: [ :i :each | seen add: i -> each ].
	self assert: (Array with: 2 -> 8 with: 3 -> 9) equals: seen asArray.
	seen := OrderedCollection new.
	#(1 2 3 4 5) pairsDo: [ :a :b | seen add: a + b ].
	self assert: #(3 7) asArray equals: seen asArray.
	self assert: #(11 22) asArray equals: (#(10 20) withIndexCollect: [ :each :i | each + i ]).
	self assert: #(11 22) asArray equals: (#(10 20) collectWithIndex: [ :each :i | each + i ]).
	self assert: OrderedCollection equals: ((OrderedCollection withAll: #(1)) withIndexCollect: [ :e :i | i ]) class
]

{ #category : #tests }
CollectionProtocolTest >> testPartialCopies [
	self assert: #(3 1) asArray equals: (#(3 1 4 1 5) first: 2).
	self assert: #(1 5) asArray equals: (#(3 1 4 1 5) last: 2).
	self assert: #(4 1 5) asArray equals: (#(3 1 4 1 5) allButFirst: 2).
	self assert: #(3 1 4) asArray equals: (#(3 1 4 1 5) allButLast: 2).
	self assert: #() asArray equals: (#(3 1) allButFirst: 5).
	self assert: #() asArray equals: (#(3 1) allButLast: 5).
	self should: [ #(3 1) first: 3 ] raise: Error.
	self assert: OrderedCollection equals: (self oc first: 2) class.
	self assert: #(3) asArray equals: (#(3 1 4 1 5) copyUpTo: 1).
	self assert: #(3 1 4 1 5) asArray equals: (#(3 1 4 1 5) copyUpTo: 9).
	self assert: #(4 1 5) asArray equals: (#(3 1 4 1 5) copyAfter: 1).
	self assert: #() asArray equals: (#(3 1 4 1 5) copyAfter: 9).
	self assert: #(3 1 4) asArray equals: (#(3 1 4 1 5) copyUpToLast: 1).
	self assert: #(3 1 4 1 5) asArray equals: (#(3 1 4 1 5) copyUpToLast: 9).
	self assert: #(5) asArray equals: (#(3 1 4 1 5) copyAfterLast: 1).
	self assert: #() asArray equals: (#(3 1 4 1 5) copyAfterLast: 9)
]

{ #category : #tests }
CollectionProtocolTest >> testCopyReplacing [
	self assert: #(3 4 5) asArray equals: (#(3 1 4 1 5) copyWithout: 1).
	self assert: #(3 9 9 4 9 9 5) asArray equals: (#(3 1 4 1 5) copyReplaceAll: #(1) with: #(9 9)).
	self assert: #(1 1 1) asArray equals: (#(1 1 1 1 1 1) copyReplaceAll: #(1 1) with: #(1)).
	self assert: #(3 1) asArray equals: (#(3 1) copyReplaceAll: #() with: #(9)).
	self assert: #(3 7 8 1 5) asArray equals: (#(3 1 4 1 5) copyReplaceFrom: 2 to: 3 with: #(7 8)).
	self assert: #(0 3 1) asArray equals: (#(3 1) copyReplaceFrom: 1 to: 0 with: #(0)).
	self assert: #(3 1 0) asArray equals: (#(3 1) copyReplaceFrom: 3 to: 2 with: #(0)).
	self should: [ #(3 1) copyReplaceFrom: 4 to: 3 with: #(0) ] raise: SubscriptOutOfBounds.
	self should: [ #(3 1) copyReplaceFrom: 1 to: 3 with: #(0) ] raise: SubscriptOutOfBounds.
	self assert: #(3 0 0 1 5) asArray equals: (#(3 1 4 1 5) copyReplaceFrom: 2 to: 3 withObject: 0).
	self assert: #(3 0 4 0 5) asArray equals: (#(3 1 4 1 5) copyReplacing: 1 withObject: 0).
	self assert: #(3 0 4 0 5) asArray equals: (#(3 1 4 1 5) copyReplacing: 1 with: 0).
	self assert: OrderedCollection equals: (self oc copyReplaceAll: #(1) with: #(2)) class.
	self assert: #(5 1 4 1 3) asArray equals: #(3 1 4 1 5) reverse
]

{ #category : #tests }
CollectionProtocolTest >> testReplacingInPlace [
	| array |
	array := Array new: 5.
	array atAllPut: 0.
	self assert: #(0 0 0 0 0) asArray equals: array.
	array atAll: #(1 3) put: 7.
	self assert: #(7 0 7 0 0) asArray equals: array.
	array replaceFrom: 4 to: 5 with: #(8 9).
	self assert: #(7 0 7 8 9) asArray equals: array.
	self should: [ array replaceFrom: 1 to: 2 with: #(1) ] raise: InvalidArgument.
	array replaceFrom: 1 to: 2 withObject: 6.
	self assert: #(6 6 7 8 9) asArray equals: array.
	self should: [ #(1 2) atAllPut: 0 ] raise: Error
]
