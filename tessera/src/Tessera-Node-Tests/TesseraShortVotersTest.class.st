"Old voters 1 and 2 are older copies that were said to be whole: their logs end before the backup does (TesseraGroupRecovery; TM9's slice 9g8)."
Class {
	#name : #TesseraShortVotersTest,
	#superclass : #TesseraOldVotersTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraShortVotersTest class >> testSelectors [
	"My own; TesseraOldVotersTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #fixtures }
TesseraShortVotersTest >> lastOf: aNumber [
	^ aNumber = 3 ifTrue: [ self last ] ifFalse: [ made description position first - 1 ]
]

{ #category : #tests }
TesseraShortVotersTest >> testVotersThatContradictTheBackupAreNamed [
	| why |
	self keep: #(1 2).
	why := self refusalOf: [ self read: #(1 2) ].
	self assert: (why includesSubstring: '(voter 1 is node-1, voter 2 is node-2, voter 3 is node-3). Find out which of them') description: why
]
