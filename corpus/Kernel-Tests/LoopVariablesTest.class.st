"Each round of a loop has variables of its own, as each evaluation of a block has (§4.12.4): what a block keeps of
a round is what the round left, whichever loop it is and whether the compiler merged the loop's block into the
method or not. Every method here keeps blocks beyond their round and evaluates them after the loop. do: is the
measure: its block is an ordinary one."
Class {
	#name : #LoopVariablesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #helpers }
LoopVariablesTest >> valuesOf: blocks [
	^ (blocks collect: [ :each | each value ]) asArray
]

{ #category : #tests }
LoopVariablesTest >> testTheVariablesOfALoopWithACounter [
	| kept |
	kept := OrderedCollection new.
	#(1 2 3) do: [ :i | | var cell | cell := i. kept add: [ cell ] ].
	1 to: 3 do: [ :i | | var cell | cell := i. kept add: [ cell ] ].
	3 to: 1 by: -1 do: [ :i | | var cell | cell := i. kept add: [ cell ] ].
	1 to: 3 do: [ :i | | binding | binding := i. kept add: [ binding ] ].
	1 to: 3 do: [ :i | | binding := i | kept add: [ binding ] ].
	1 to: 3 do: [ :i | kept add: [ i ] ].
	self assert: { 1. 2. 3. 1. 2. 3. 3. 2. 1. 1. 2. 3. 1. 2. 3. 1. 2. 3 } equals: (self valuesOf: kept)
]

{ #category : #tests }
LoopVariablesTest >> testTheVariablesOfAWhileLoop [
	"The receiver and the argument are blocks of their own, and each evaluation of either has its variables."
	| kept var n |
	kept := OrderedCollection new.
	n := 0.
	[ n < 3 ] whileTrue: [ | var cell | cell := n. kept add: [ cell ]. n := n + 1 ].
	n := 0.
	[ | var cell | cell := n. kept add: [ cell ]. n >= 2 ] whileFalse: [ | var cell | cell := n + 10. kept add: [ cell ]. n := n + 1 ].
	n := 0.
	[ | var cell | cell := n. kept add: [ cell ]. n := n + 1. n < 3 ] whileTrue.
	n := 0.
	[ | cell | cell := n. kept add: [ cell ]. n := n + 1. n >= 3 ] whileFalse.
	self assert: { 0. 1. 2. 0. 10. 1. 11. 2. 0. 1. 2. 0. 1. 2 } equals: (self valuesOf: kept)
]

{ #category : #helpers }
LoopVariablesTest >> keptByAnEndlessLoop [
	| kept var n |
	kept := OrderedCollection new.
	n := 0.
	[ | var cell |
		cell := n.
		kept add: [ cell ].
		n = 2 ifTrue: [ ^ kept ].
		n := n + 1 ] repeat
]

{ #category : #tests }
LoopVariablesTest >> testTheVariablesOfAnEndlessLoop [
	self assert: { 0. 1. 2 } equals: (self valuesOf: self keptByAnEndlessLoop)
]

{ #category : #tests }
LoopVariablesTest >> testTheVariablesOfABlockInsideALoop [
	"A block that the compiler would merge has new variables too whenever the loop comes to it."
	| kept var n |
	kept := OrderedCollection new.
	n := 0.
	[ n < 3 ] whileTrue: [
		n := n + 1.
		n odd ifTrue: [ | var cell | cell := n. kept add: [ cell ] ] ifFalse: [ | var cell | cell := n * 10. kept add: [ cell ] ].
		(n > 1 and: [ | var cell | cell := n * 100. kept add: [ cell ]. true ]) ifTrue: [ kept add: [ nil ] ].
		[ :each | | var cell | cell := each. kept add: [ each + cell ] ] value: n.
		(n = 2 ifTrue: [ nil ] ifFalse: [ n ]) ifNil: [ | var cell | cell := #none. kept add: [ cell ] ] ifNotNil: [ :each | kept add: [ each ] ] ].
	self assert: { 1. 2. 1. 20. 200. nil. 4. #none. 3. 300. nil. 6. 3 } equals: (self valuesOf: kept)
]

{ #category : #tests }
LoopVariablesTest >> testTwoBlocksOfOneRoundShareItsVariables [
	"What one of them assigns the other finds, and no block of another round does."
	| adders readers |
	adders := OrderedCollection new.
	readers := OrderedCollection new.
	1 to: 3 do: [ :i | | var cell |
		readers add: [ cell ].
		cell := i.
		adders add: [ cell := cell + 10 ] ].
	adders first value; value.
	adders last value.
	self assert: { 21. 2. 13 } equals: (self valuesOf: readers)
]

{ #category : #tests }
LoopVariablesTest >> testAVariableIsNilAtTheBeginningOfEachRound [
	| found kept |
	found := OrderedCollection new.
	kept := OrderedCollection new.
	1 to: 3 do: [ :i | | var cell | found add: cell. cell := i. kept add: [ cell ] ].
	3 to: 1 by: -1 do: [ :i | | var cell | found add: cell. cell := i ].
	self assert: { nil. nil. nil. nil. nil. nil } equals: found asArray
]

{ #category : #tests }
LoopVariablesTest >> testAnotherBlockChangesNothing [
	"Whether a block mentions the loop's variable does not matter to what another one keeps, nor does a loop inside."
	| kept var n |
	kept := OrderedCollection new.
	1 to: 3 do: [ :i | | var cell | cell := i. kept add: [ cell ]. #(1) do: [ :each | each + i ] ].
	1 to: 3 do: [ :i | | var cell | cell := 0. 2 to: 1 by: -1 do: [ :j | cell := cell + i ]. kept add: [ cell ] ].
	1 to: 3 do: [ :i | | var cell |
		cell := 0.
		1 to: 2 do: [ :j | cell := cell + i. 2 to: 1 by: -1 do: [ :k | cell := cell + j ] ].
		kept add: [ cell ] ].
	n := 0.
	[ n < 3 ] whileTrue: [ | step var cell |
		step := n.
		cell := 0.
		1 to: 4 by: 3 do: [ :j | cell := cell + step ].
		kept add: [ cell ].
		n := n + 1 ].
	1 to: 2 do: [ :i | 1 to: 2 do: [ :j | | var cell | cell := i * 10 + j. kept add: [ cell ] ] ].
	self assert: { 1. 2. 3. 2. 4. 6. 8. 10. 12. 0. 2. 4. 11. 12. 21. 22 } equals: (self valuesOf: kept)
]

{ #category : #tests }
LoopVariablesTest >> testAVariableBeforeTheLoopIsOneForAllRounds [
	| kept var cell |
	kept := OrderedCollection new.
	1 to: 3 do: [ :i | cell := i. kept add: [ cell ] ].
	self assert: { 3. 3. 3 } equals: (self valuesOf: kept)
]

{ #category : #tests }
LoopVariablesTest >> testALoopWithAKeptBlockAnswersItsReceiverAndReturns [
	| kept |
	kept := OrderedCollection new.
	self assert: 1 equals: (1 to: 3 do: [ :i | kept add: [ i ] ]).
	self assert: 3 equals: (3 to: 1 by: -1 do: [ :i | kept add: [ i ] ]).
	self assert: #two equals: (self leaveAt: 2 keeping: kept).
	self assert: { 1. 2. 3. 3. 2. 1. 1. 2 } equals: (self valuesOf: kept)
]

{ #category : #helpers }
LoopVariablesTest >> leaveAt: anInteger keeping: kept [
	1 to: 3 do: [ :i | kept add: [ i ]. i = anInteger ifTrue: [ ^ #two ] ].
	^ #none
]
