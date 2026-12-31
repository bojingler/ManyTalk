"Old voters of which the second alone has a last entry that nobody knew committed (TesseraGroupRecovery unjudged; TM9)."
Class {
	#name : #TesseraVotersTailTest,
	#superclass : #TesseraOldVotersTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraVotersTailTest class >> testSelectors [
	"My own; TesseraOldVotersTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #fixtures }
TesseraVotersTailTest >> knownThrough: anIndex [
	^ self last - 1
]

{ #category : #fixtures }
TesseraVotersTailTest >> lastOf: aNumber [
	^ aNumber = 2 ifTrue: [ self last ] ifFalse: [ self last - 1 ]
]

{ #category : #tests }
TesseraVotersTailTest >> testAnotherVoterIsAskedForOnlyWhereItCouldTell [
	"With all three read the entry is shown not committed, since two of them lack it, and nobody is sent to look for a fourth. With two it is open, and its session with it."
	| var recovery var words |
	self keep: #(1 2 3).
	recovery := self read: #(1 2 3).
	words := self lineOf: recovery account.
	self deny: (words includesSubstring: 'NOBODY CAN SAY') description: words.
	self keep: #(1 2).
	recovery := self read: #(1 2).
	words := self lineOf: recovery account.
	self assert: (words includesSubstring: 'ENTRIES THROUGH ' , self last printString , ' STAND IN A LOG THAT WAS READ, AND NOBODY CAN SAY') description: words
]
