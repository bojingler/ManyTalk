"TM6's slice 6a: TesseraIdRuns against a reference of single IDs. Seeded random sets of IDs, given as runs that overlap, touch and come in any order, must come out in the normal form (sorted, each low <= high, disjoint, never touching), and size, includes:, union:, intersection: and difference: must agree with the same operations on Sets of the single IDs. A merge or difference error in the runs would retire or reopen sessions silently (TM6's design note, risks), so every rule over ranges rests on this."
Class {
	#name : #TesseraIdRunsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraIdRunsTest >> assertRuns: aRuns are: aSet [
	"aRuns holds exactly aSet's IDs, in its normal form: sorted, each low <= high, disjoint and never touching."
	| var previous |
	previous := nil.
	aRuns do: [ :run |
		self assert: run first <= run last.
		previous ifNotNil: [ :p | self assert: p last + 1 < run first ].
		previous := run ].
	self assert: aRuns size equals: aSet size.
	aSet do: [ :id | self assert: (aRuns includes: id) ]
]

{ #category : #helpers }
TesseraIdRunsTest >> randomRuns: next [
	"Up to five runs below 200, each up to 20 long, in no order, overlapping and touching at random; some empty."
	^ TesseraIdRuns fromRuns: ((1 to: (next value: 6)) collect: [ :i | | low | low := next value: 200. { low. low + (next value: 21) - 1 } ]) asArray
]

{ #category : #tests }
TesseraIdRunsTest >> testTheEdges [
	"Empty sets, a run of one, touching runs merged, an empty run dropped, = and the canonical form."
	| one |
	one := TesseraIdRuns from: 5 to: 5.
	self assert: TesseraIdRuns empty isEmpty.
	self assert: (TesseraIdRuns from: 3 to: 2) isEmpty.
	self assert: one size equals: 1.
	self assert: (one includes: 5).
	self deny: (one includes: 4).
	self assert: (TesseraIdRuns fromRuns: #(#(1 3) #(4 6) #(9 8))) tce equals: { #(1 6) asArray }.
	self assert: (TesseraIdRuns fromRuns: #(#(7 9) #(1 2))) equals: (TesseraIdRuns fromRuns: #(#(1 2) #(7 9))).
	self assert: ((TesseraIdRuns from: 1 to: 10) difference: one) tce equals: { #(1 4) asArray. #(6 10) asArray }.
	self assert: (one difference: one) isEmpty.
	self assert: (TesseraIdRuns empty union: one) equals: one.
	self assert: ((TesseraIdRuns from: 1 to: 10) includesAll: one).
	self deny: (one includesAll: (TesseraIdRuns from: 1 to: 10))
]

{ #category : #tests }
TesseraIdRunsTest >> testTheOperationsAgreeWithAReferenceOfSingleIds [
	"300 seeded rounds of two random sets below 220: the normal form, size, includes:, union:, intersection: and difference: agree with Sets of single IDs."
	| var seed next ids |
	seed := 7.
	next := [ :bound | seed := (seed * 1103515245 + 12345) \\ 2147483648. seed // 65536 \\ bound ].
	ids := [ :someRuns | | set | set := Set new. someRuns do: [ :run | run first to: run last do: [ :id | set add: id ] ]. set ].
	1 to: 300 do: [ :round | | a b ia ib |
		a := self randomRuns: next.
		b := self randomRuns: next.
		ia := ids value: a.
		ib := ids value: b.
		self assertRuns: a are: ia.
		self assertRuns: (a union: b) are: (ia copy addAll: ib; yourself).
		self assertRuns: (a intersection: b) are: (ia select: [ :id | ib includes: id ]).
		self assertRuns: (a difference: b) are: (ia reject: [ :id | ib includes: id ]).
		0 to: 220 do: [ :id | self assert: (a includes: id) equals: (ia includes: id) ] ]
]
