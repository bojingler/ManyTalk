"Old voters that knew nothing committed beyond the backup (TesseraGroupRecovery; TM9's slice 9g5): voter 1 stopped where the backup ends, and the logs of the others go two requests further, which one of them alone cannot show committed."
Class {
	#name : #TesseraUnjudgedVotersTest,
	#superclass : #TesseraOldVotersTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #fixtures }
TesseraUnjudgedVotersTest >> knownThrough: anIndex [
	^ made description position first
]

{ #category : #fixtures }
TesseraUnjudgedVotersTest >> lastOf: aNumber [
	^ aNumber = 1 ifTrue: [ made description position first ] ifFalse: [ self last ]
]

{ #category : #accessing }
TesseraUnjudgedVotersTest class >> testSelectors [
	"My own; TesseraOldVotersTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #tests }
TesseraUnjudgedVotersTest >> testEntriesThatNobodyCanJudgeAreSaid [
	"Voter 2 goes two requests beyond the backup and knew nothing of them committed: alone it does not show it. With voter 3 it does."
	| var words |
	self keep: #(2).
	words := self lineOf: (self read: #(2)) account.
	self assert: (words includesSubstring: 'the old voters read show nothing committed beyond the file given') description: words.
	self assert: (words includesSubstring: 'ENTRIES THROUGH ' , self last printString , ' STAND IN A LOG THAT WAS READ, AND NOBODY CAN SAY WHETHER THEY WERE COMMITTED: another of the old voters could, or a later copy of one.') description: words.
	self keep: #(2 3).
	words := self lineOf: (self read: #(2 3)) account.
	self assert: (words includesSubstring: 'the state after entry ' , self last printString) description: words.
	self deny: (words includesSubstring: 'NOBODY CAN SAY') description: words
]

{ #category : #tests }
TesseraUnjudgedVotersTest >> testWhereTheVotersShowNoMoreTheGroupBeginsFromItsBackup [
	"Voter 1 stopped where the backup ends. The authority is told all the same, and keeps the backup's row as it was."
	| recovery restorer |
	self keep: #(1).
	restorer := self toldAnswering: nil.
	restorer recover: 2 lineage: nil from: 'backups/mine' reading: (self directories: #(1)) like: nil on: disk trust: nil.
	self assert: { restorer steps size. restorer steps first first. restorer steps first last at: 3 } equals: { 1. #recover. made description bytes }.
	recovery := self read: #(1).
	self deny: recovery goesFurther.
	self assert: (self order: recovery) equals: made description digest.
	self assert: ((self tell: #standingOfLineages with: #()) at: 5) equals: 1.
	self deny: ((self lineOf: recovery account) includesSubstring: 'NOBODY CAN SAY').
	self assert: (self begin: self storeOnDisk from: 'backups/mine')
]
