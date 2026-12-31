"Old voters that a power cut stopped between a write and the record of its eligibility: voters 1 and 3 hold a last entry that neither says anything of (TesseraGroupRecovery; TESSERA §6.4.3, §7.6 L2714; TM9's slice 9g8)."
Class {
	#name : #TesseraVotersCutOffTest,
	#superclass : #TesseraOldVotersTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraVotersCutOffTest class >> testSelectors [
	"My own; TesseraOldVotersTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #fixtures }
TesseraVotersCutOffTest >> oldVoter: aNumber through: anIndex [
	| store entries last |
	store := TesseraFileStore node: aNumber disk: disk prefix: 'node-' , aNumber printString , '/raft' segmentBytes: 8388608 quota: 10000000.
	store homes: #(1 2).
	store attach: 1.
	entries := ((log request: #entriesFrom: with: 1) observation value) copyFrom: 1 to: anIndex.
	entries do: [ :each | store append: each acceptedIn: each term by: 1 ].
	last := entries at: self last - 1.
	store setTerm: last term vote: aNumber by: 1.
	store recordEligibility: { last index. last term. last term. aNumber } committed: last index by: 1.
	^ store
]

{ #category : #tests }
TesseraVotersCutOffTest >> testNobodyIsSentForAFourthVoter [
	"All three are read, and still nobody can say whether the last entry was committed. The operator reads why, and is not sent to look for another voter; with one of them lost the way to look is told."
	| var words |
	self keep: #(1 2 3).
	words := self lineOf: (self read: #(1 2 3)) account.
	self assert: (words includesSubstring: 'NOBODY CAN SAY WHETHER THEY WERE COMMITTED, though every old voter was read: they stopped before one of them had recorded it') description: words.
	self keep: #(2 3).
	words := self lineOf: (self read: #(2 3)) account.
	self assert: (words includesSubstring: 'NOBODY CAN SAY WHETHER THEY WERE COMMITTED: another of the old voters could') description: words
]
