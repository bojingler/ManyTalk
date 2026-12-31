"An old voter whose storage was copied while it could still write (TESSERA §6.4.3; §7.6 L2736; TM9): voter 1's copy and voter 2's log end where the backup ends, and voters 1 and 3 had committed two requests more."
Class {
	#name : #TesseraEarlyCopyTest,
	#superclass : #TesseraOldVotersTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraEarlyCopyTest class >> testSelectors [
	"My own; TesseraOldVotersTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #fixtures }
TesseraEarlyCopyTest >> lastOf: aNumber [
	^ aNumber = 3 ifTrue: [ self last ] ifFalse: [ made description position first ]
]

{ #category : #fixtures }
TesseraEarlyCopyTest >> keep: aNumber as: aKind [
	self tell: #keep:of:in:as:digest:caller:key: with: { self machine: aNumber. 1. 1. aKind. (self directory: aNumber) digest. 'operator' utf8Encoded. self newKey }
]

{ #category : #fixtures }
TesseraEarlyCopyTest >> isSettledReading: someNumbers [
	"Whether what those voters show has home 1 answer an unknown request of alice's session as one that never ran."
	| alice runs |
	alice := (TesseraStatement fromSigned: session) body first.
	runs := (TesseraTce decode: ((self read: someNumbers) ordersFor: 1) last) last at: 2.
	^ (TesseraIdRuns fromRuns: runs) includes: alice
]

{ #category : #tests }
TesseraEarlyCopyTest >> testAnEarlyCopySettlesNothing [
	"Said to be copied after the wait, voter 1's copy and voter 2 are a majority that lacks what ran, and a request that ran would be answered as one that never did. Said to be an early copy, it leaves alice's session open. What it holds counts all the same."
	self keep: #(1 2).
	self assert: (self isSettledReading: #(1 2)) description: 'the control: what a wrong word costs'.
	self keep: 1 as: 3.
	self deny: (self isSettledReading: #(1 2)).
	self assert: ((self lineOf: (self read: #(1 2)) account) includesSubstring: 'node-1: its log from entry 1 to ' , made description position first printString , ', copied early or not whole again: what it lacks shows nothing').
	self keep: #(2 3).
	self keep: 3 as: 3.
	self assert: (self read: #(2 3)) gain equals: 2.
	self deny: (self isSettledReading: #(2 3))
]

{ #category : #tests }
TesseraEarlyCopyTest >> testVotersThatContradictEachOtherAreNamed [
	"All three are said to be whole, and voter 3 knew two requests committed that both others lack. The operator reads which machines these are, and what to do; and one said to be an early copy contradicts nobody."
	| why |
	self keep: #(1 2 3).
	why := self refusalOf: [ self read: #(1 2 3) ].
	self assert: (why includesSubstring: 'voter 3 shows the log committed through ' , self last printString) description: why.
	self assert: (why includesSubstring: '(voter 1 is node-1, voter 2 is node-2, voter 3 is node-3)') description: why.
	self assert: (why endsWith: 'say of that one: lost:of:lineage:') description: why.
	self keep: 1 as: 3.
	self assert: (self read: #(1 2 3)) gain equals: 2
]
