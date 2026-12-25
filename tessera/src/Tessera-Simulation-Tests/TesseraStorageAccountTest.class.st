"The account of a voter's store by class and by home (TesseraStorageAccount; TESSERA §2.4; TM6's slice 6i2), by itself over a simulated store of 16,000 bytes: what it counts for each home's log and holdings, across a stored copy, a compaction and a truncated suffix written again; what it admits by the per-home quota and by the group's normal high-water mark; and which homes a request for room has checkpoint. On a simulated group it is TesseraHomeQuotaTest's and TesseraGeneralExhaustionTest's."
Class {
	#name : #TesseraStorageAccountTest,
	#superclass : #TestCase,
	#instVars : [ 'store', 'outbox', 'account' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraStorageAccountTest >> append: aType home: aHome size: aCount term: aTerm [
	"An entry of aCount bytes appended to the store."
	store append: (TesseraLogEntry group: #[1] term: aTerm index: store lastIndex + 1 home: aHome type: aType payload: (ByteArray withAll: ((1 to: aCount) collect: [ :i | 0 ]))) by: 1
]

{ #category : #helpers }
TesseraStorageAccountTest >> grownBy: aCount [
	^ TesseraProfile copyGrowthOf: #mutationCompletion size: aCount
]

{ #category : #running }
TesseraStorageAccountTest >> setUp [
	store := TesseraMemoryStore node: 1 quota: 16000.
	store attach: 1.
	outbox := TesseraOutboxAccount new.
	account := TesseraStorageAccount on: store outbox: outbox
]

{ #category : #tests }
TesseraStorageAccountTest >> testAHomesLogAndHoldingsAreCounted [
	"Two homes: a completion counts in its home's log and in what its copy can take, an observation in the log alone, control entries in the holdings alone. A copy replaces what the entries through its cut added; a compaction takes them from the log; the outbox's charge is a holding."
	self append: #mutationCompletion home: 1 size: 100 term: 1.
	self append: #strictObservation home: 1 size: 40 term: 1.
	self append: #sessionControl home: 2 size: 30 term: 1.
	self assert: (account report collect: [ :each | each asArray ]) asArray equals: { { 1. 140. 0. self grownBy: 100 }. { 2. 0. 0. 30 + TesseraProfile controlCharge } }.
	store putCheckpoint: (ByteArray withAll: (1 to: 70)) home: 1 cut: 2 by: 1.
	self assert: (account report collect: [ :each | each asArray ]) asArray equals: { { 1. 140. 70. 70 }. { 2. 0. 0. 30 + TesseraProfile controlCharge } }.
	self append: #mutationCompletion home: 1 size: 10 term: 1.
	store putCheckpoint: (ByteArray withAll: (1 to: 50)) home: 2 cut: 3 by: 1.
	store compactThrough: 2 by: 1.
	outbox report: 25 home: 2.
	self assert: (account report collect: [ :each | each asArray ]) asArray equals: { { 1. 10. 70. 70 + (self grownBy: 10) }. { 2. 0. 50. 75 } }.
	self assert: account total equals: 10 + 70 + (self grownBy: 10) + 75
]

{ #category : #tests }
TesseraStorageAccountTest >> testATruncatedSuffixIsCountedAgain [
	"A deposed leader's suffix is dropped and another term's entries take its place, to the same last index: the account counts what the store holds."
	self append: #mutationCompletion home: 1 size: 100 term: 1.
	self append: #mutationCompletion home: 1 size: 200 term: 1.
	self assert: (account report first at: 2) equals: 300.
	store truncateFrom: 2 by: 1.
	self append: #mutationCompletion home: 2 size: 50 term: 2.
	self assert: (account report collect: [ :each | { each first. each at: 2 } ]) asArray equals: { #(1 100) asArray. #(2 50) asArray }
]

{ #category : #tests }
TesseraStorageAccountTest >> testWhatIsAdmitted [
	"A home's quota is 2,000 of the 16,000 bytes, the group's normal mark 11,200. A completion of a bytes takes 3a + 512 of both: home 1 takes one of 496 bytes and no byte more, and then an observation as long as its log alone is within 2,000. Its neighbours have their own quotas until the sum reaches the mark; a control entry has its class's share."
	self assert: (account admits: #mutationCompletion home: 1 size: 496).
	self deny: (account admits: #mutationCompletion home: 1 size: 497).
	self append: #mutationCompletion home: 1 size: 496 term: 1.
	self deny: (account admits: #mutationCompletion home: 1 size: 1).
	self assert: (account admits: #strictObservation home: 1 size: 1504).
	self deny: (account admits: #strictObservation home: 1 size: 1505).
	2 to: 5 do: [ :home |
		self assert: (account admits: #mutationCompletion home: home size: 496).
		self append: #mutationCompletion home: home size: 496 term: 1 ].
	self deny: (account admits: #mutationCompletion home: 6 size: 496) description: 'the group''s mark'.
	self assert: (account admits: #strictObservation home: 6 size: 1200).
	self deny: (account admits: #strictObservation home: 6 size: 1201).
	self assert: (account admits: #retirement home: 1 size: 1600).
	self deny: (account admits: #retirement home: 1 size: 1601)
]

{ #category : #tests }
TesseraStorageAccountTest >> testWhichHomesARequestForRoomCheckpoints [
	"Every home whose copy was cut before the last entry that is work, of whichever home; no other round before the first is due; none once every copy is as new, though checkpoints and ticks follow, until there is work again."
	self append: #mutationCompletion home: 1 size: 10 term: 1.
	self append: #mutationCompletion home: 2 size: 10 term: 1.
	self assert: (account homesBehindAt: 0 after: 100) asArray equals: #(1 2) asArray.
	self assert: (account homesBehindAt: 99 after: 100) isEmpty.
	store putCheckpoint: #[1] home: 1 cut: 1 by: 1.
	store putCheckpoint: #[1] home: 2 cut: 2 by: 1.
	self append: #checkpointControl home: 2 size: 4 term: 1.
	self append: #tick home: 1 size: 9 term: 1.
	self assert: (account homesBehindAt: 100 after: 100) asArray equals: #(1) asArray.
	store putCheckpoint: #[1] home: 1 cut: 4 by: 1.
	self assert: (account homesBehindAt: 200 after: 100) isEmpty.
	self append: #strictObservation home: 1 size: 10 term: 1.
	self assert: (account homesBehindAt: 200 after: 100) asArray equals: #(1 2) asArray
]
