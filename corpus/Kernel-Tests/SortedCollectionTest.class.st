"SortedCollection beyond the Iterable contract (SortedCollectionIterableTest): ANSI's
<SortedCollection> and its factory as the library audit's L1c table has them (slice WS-L1c) —
insertion in the sort block's order and stable among equals, sortBlock: re-sorting, the
positional adds and at:put: refused, what answers a SortedCollection with the same block and
what an OrderedCollection — and an owned SortedCollection's updates inside an aborted attempt
rolled back (§17.4)."
Class {
	#name : #SortedCollectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
SortedCollectionTest >> testAddKeepsTheOrder [
	| sorted |
	sorted := SortedCollection new.
	#(5 3 9 1 7 3) do: [ :each | sorted add: each ].
	self assert: #(1 3 3 5 7 9) asArray equals: sorted asArray.
	self assert: 1 equals: sorted first.
	self assert: 9 equals: sorted last.
	self assert: 4 equals: (sorted indexOf: 5).
	self assert: 6 equals: (sorted add: 6).
	self assert: #(1 3 3 5 6 7 9) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testASortBlockOrders [
	| sorted |
	sorted := SortedCollection sortBlock: [ :a :b | a >= b ].
	sorted addAll: #(2 8 4).
	self assert: #(8 4 2) asArray equals: sorted asArray.
	sorted sortBlock: [ :a :b | a <= b ].
	self assert: #(2 4 8) asArray equals: sorted asArray.
	sorted add: 3.
	self assert: #(2 3 4 8) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testEqualElementsKeepTheirAddingOrder [
	"add: puts an element after those the block lets precede it, and addAll: of many sorts
	stably: Associations ordered by key keep the order they came in among equal keys."
	| byKey var sorted |
	byKey := [ :a :b | a key <= b key ].
	sorted := SortedCollection sortBlock: byKey.
	sorted add: 1 -> #a; add: 0 -> #b; add: 1 -> #c; add: 0 -> #d.
	self assert: #(#b #d #a #c) asArray equals: (sorted asArray collect: [ :each | each value ]).
	sorted := SortedCollection sortBlock: byKey.
	sorted addAll: (Array with: 1 -> #a with: 0 -> #b with: 1 -> #c with: 0 -> #d with: 1 -> #e with: 0 -> #f).
	self assert: #(#b #d #f #a #c #e) asArray equals: (sorted asArray collect: [ :each | each value ])
]

{ #category : #tests }
SortedCollectionTest >> testAddAllOfManyMergesWithTheElements [
	| sorted |
	sorted := #(10 30 50) asSortedCollection.
	self assert: #(60 40 20 0 25) equals: (sorted addAll: #(60 40 20 0 25)).
	self assert: #(0 10 20 25 30 40 50 60) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testPositionsAreRefused [
	| sorted |
	sorted := #(1 2 3) asSortedCollection.
	self should: [ sorted at: 1 put: 9 ] raise: Error.
	self should: [ sorted addFirst: 0 ] raise: Error.
	self should: [ sorted addLast: 4 ] raise: Error.
	self should: [ sorted add: 9 beforeIndex: 1 ] raise: Error.
	self should: [ sorted add: 9 after: 1 ] raise: Error.
	self should: [ sorted addAllFirst: #(0) ] raise: Error.
	self should: [ sorted atAllPut: 0 ] raise: Error.
	self assert: #(1 2 3) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testRemovalsAreAnOrderedCollections [
	| sorted |
	sorted := #(4 2 6 8) asSortedCollection.
	self assert: 2 equals: sorted removeFirst.
	self assert: 8 equals: sorted removeLast.
	sorted remove: 4.
	self assert: #(6) asArray equals: sorted asArray.
	sorted addAll: #(1 9 5).
	self assert: #(1 5) asArray equals: (sorted removeFirst: 2).
	self assert: #(6 9) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testWhatKeepsTheElementsStaysSorted [
	| block sorted |
	block := [ :a :b | a >= b ].
	sorted := #(1 5 3 4 2) asSortedCollection: block.
	#(#select #reject #copyFrom #copyWith #comma #copyReplaceAll #copyWithout) do: [ :which |
		| result |
		result := which = #select ifTrue: [ sorted select: [ :each | each > 1 ] ] ifFalse: [
			which = #reject ifTrue: [ sorted reject: [ :each | each = 3 ] ] ifFalse: [
			which = #copyFrom ifTrue: [ sorted copyFrom: 2 to: 4 ] ifFalse: [
			which = #copyWith ifTrue: [ sorted copyWith: 9 ] ifFalse: [
			which = #comma ifTrue: [ sorted , #(0 6) ] ifFalse: [
			which = #copyReplaceAll ifTrue: [ sorted copyReplaceAll: #(4 3) with: #(0 7) ] ifFalse: [
			sorted copyWithout: 5 ] ] ] ] ] ].
		self assert: SortedCollection equals: result class.
		self assert: block equals: result sortBlock.
		self assert: (result asArray sorted: block) equals: result asArray ].
	self assert: #(9 5 4 3 2 1) asArray equals: (sorted copyWith: 9) asArray.
	self assert: #(7 5 2 1 0) asArray equals: (sorted copyReplaceAll: #(4 3) with: #(0 7)) asArray.
	self assert: #(5 4 3 2 1) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testTheCopyReplaceRefinementsSort [
	"ANSI's refinements of the four copyReplace… messages: the result is sorted."
	| sorted |
	sorted := #(1 3 5 7) asSortedCollection.
	self assert: #(1 3 4 7 8) asArray equals: (sorted copyReplaceFrom: 3 to: 3 with: #(8 4)) asArray.
	self assert: #(0 0 1 7) asArray equals: (sorted copyReplaceFrom: 2 to: 3 withObject: 0) asArray.
	self assert: #(1 5 7 9) asArray equals: (sorted copyReplacing: 3 withObject: 9) asArray.
	self assert: SortedCollection equals: (sorted copyReplacing: 3 withObject: 9) class
]

{ #category : #tests }
SortedCollectionTest >> testWhatMakesNewElementsIsAnOrderedCollection [
	"ANSI: collect: and reverse answer collections the sort block may not order."
	| sorted |
	sorted := #(3 1 2) asSortedCollection.
	self assert: OrderedCollection equals: (sorted collect: [ :each | each negated ]) class.
	self assert: #(-1 -2 -3) asArray equals: (sorted collect: [ :each | each negated ]) asArray.
	self assert: OrderedCollection equals: sorted reverse class.
	self assert: #(3 2 1) asArray equals: sorted reverse asArray.
	self assert: OrderedCollection equals: (sorted with: #(1 1 1) collect: [ :a :b | a + b ]) class.
	self assert: OrderedCollection equals: (sorted withIndexCollect: [ :each :i | each ]) class.
	self assert: OrderedCollection equals: sorted asOrderedCollection class
]

{ #category : #tests }
SortedCollectionTest >> testAsSortedCollectionCopiesWithTheBlock [
	| block sorted copy |
	block := [ :a :b | a >= b ].
	sorted := #(1 2) asSortedCollection: block.
	copy := sorted asSortedCollection.
	self deny: sorted == copy.
	self assert: block equals: copy sortBlock.
	copy add: 3.
	self assert: #(2 1) asArray equals: sorted asArray.
	self assert: #(3 2 1) asArray equals: copy asArray
]

{ #category : #tests }
SortedCollectionTest >> testFactory [
	self assert: #(1 2 3 4) asArray equals: (SortedCollection with: 4 with: 2 with: 3 with: 1) asArray.
	self assert: #(1 2) asArray equals: (SortedCollection withAll: #(2 1)) asArray.
	self assert: 0 equals: (SortedCollection new: 50) size.
	self assert: #($a $b $c) asArray equals: 'cab' asSortedCollection asArray
]

{ #category : #tests }
SortedCollectionTest >> testAnAbortedAttemptRollsBackTheUpdates [
	"§17.4: the adds, removes and re-sorting of an aborted attempt are undone."
	| sorted block |
	block := [ :a :b | a <= b ].
	sorted := #(5 1 3) asSortedCollection: block.
	[ Transaction atomic: [
		sorted add: 2; add: 4.
		sorted removeFirst.
		sorted addAll: #(10 20 30 40 50).
		sorted sortBlock: [ :a :b | a >= b ].
		1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: #(1 3 5) asArray equals: sorted asArray.
	self assert: block equals: sorted sortBlock.
	sorted add: 2.
	self assert: #(1 2 3 5) asArray equals: sorted asArray
]

{ #category : #tests }
SortedCollectionTest >> testACommittedAttemptKeepsTheUpdates [
	| sorted |
	sorted := SortedCollection new.
	Transaction atomic: [ sorted add: 2; add: 1 ].
	self assert: #(1 2) asArray equals: sorted asArray
]
