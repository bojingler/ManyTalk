"What a running voter's files hold, read beside it (TesseraFileStore node:besideVoterOf:prefix:; TM9's slice 9g2), for the backup that a Task of its own makes while the voter's loop goes on. The reader writes nothing. Whatever the voter does between any two of its reads, it either stops, and reads again, or holds what the group committed."
Class {
	#name : #TesseraBesideVoterTest,
	#superclass : #TestCase,
	#instVars : [ 'disk', 'store' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #running }
TesseraBesideVoterTest >> setUp [
	"A voter of home 1 with twelve entries in four segments, its checkpoint cut at entry 4, through which its log is compacted."
	disk := TesseraMemoryDisk empty.
	store := TesseraFileStore node: 3 disk: disk prefix: 'raft' segmentBytes: 500 quota: 10000000.
	store homes: #(1); attach: #w.
	store setTerm: 1 vote: 3 by: #w.
	1 to: 8 do: [ :i | self append: i term: 1 ].
	self checkpointAt: 4.
	store compactThrough: 4 by: #w.
	9 to: 12 do: [ :i | self append: i term: 1 ].
	store recordEligibility: { 12. 1. 1. 3 } committed: 12 by: #w
]

{ #category : #helpers }
TesseraBesideVoterTest >> append: anIndex term: aTerm [
	store append: (TesseraLogEntry group: #[7 7] term: aTerm index: anIndex home: 1 type: #noOp payload: (ByteArray withAll: { anIndex. aTerm. 7 })) by: #w
]

{ #category : #helpers }
TesseraBesideVoterTest >> checkpointAt: anIndex [
	store putCheckpoint: (TesseraTce encode: { 71. 1. anIndex. 1. anIndex }) home: 1 cut: anIndex by: #w
]

{ #category : #helpers }
TesseraBesideVoterTest >> beside: aDisk [
	^ TesseraFileStore node: 3 besideVoterOf: aDisk prefix: 'raft'
]

{ #category : #helpers }
TesseraBesideVoterTest >> backupOf: aStore through: anIndex [
	^ TesseraBackup of: aStore through: anIndex deployment: 'shop' utf8Encoded lineage: 1 group: 1 timeline: 1 suite: 0
]

{ #category : #helpers }
TesseraBesideVoterTest >> entriesOf: aBackup [
	"{ index. term } of each."
	^ (aBackup entries collect: [ :each | | entry |
		entry := TesseraBackup entryFrom: each.
		{ entry index. entry term } ]) asArray
]

{ #category : #helpers }
TesseraBesideVoterTest >> filesOf: aDisk [
	^ ((aDisk list: 'raft') collect: [ :each |
		each value
			ifTrue: [ ((aDisk list: 'raft/' , each key) collect: [ :one | { one key. aDisk bytesOf: 'raft/' , each key , '/' , one key } ]) asArray ]
			ifFalse: [ { each key. aDisk bytesOf: 'raft/' , each key } ] ]) asArray
]

{ #category : #helpers }
TesseraBesideVoterTest >> callsOfAReading [
	"How often a reading and a backup call the disk."
	| var calls |
	calls := 0.
	[ | interrupted |
		calls := calls + 1.
		interrupted := TesseraInterruptedDisk over: disk before: calls do: [ nil ].
		self backupOf: (self beside: interrupted) through: 12.
		interrupted isDone ] whileTrue.
	^ calls - 1
]

{ #category : #tests }
TesseraBesideVoterTest >> testItHoldsWhatTheVoterHoldsAndWritesNothing [
	"The end of the log is torn, as an append is that has not come to its end; the second copy of the vote is behind; and the voter goes on."
	| before beside |
	disk append: store segmentPaths last bytes: #[0 0 0 9 1 2] sync: true.
	disk put: 'raft/vote-2' bytes: #[1].
	disk put: 'raft/eligible' bytes: #[1].
	before := self filesOf: disk.
	beside := self beside: disk.
	self deny: beside isStopped.
	self assert: { beside base. beside lastIndex. beside homes asArray } equals: { store base. 12. #(1) asArray }.
	self assert: (self entriesOf: (self backupOf: beside through: 11)) last equals: { 11. 1 }.
	self assert: (self filesOf: disk) equals: before.
	self should: [ beside append: (store entryAt: 12) by: nil ] raise: Error
]

{ #category : #tests }
TesseraBesideVoterTest >> testDamageStopsIt [
	disk damage: store segmentPaths first at: 40.
	self assert: (self beside: disk) isStopped.
	self deny: (self beside: TesseraMemoryDisk empty) isStopped description: 'a directory with nothing in it holds nothing'
]

{ #category : #tests }
TesseraBesideVoterTest >> testTheVoterCompactsWithinTheReading [
	"Before each of its reads in turn the voter cuts another checkpoint and drops its log through it, which deletes segments. What comes of the reading is a backup of the same log, or none; read again, there is one. The opening itself fails with no error of the disk's, whichever file went: it is stopped, and says why."
	| calls stopped whole |
	calls := self callsOfAReading.
	self assert: calls > 12.
	stopped := OrderedCollection new.
	whole := OrderedCollection new.
	1 to: calls do: [ :n | | interrupted beside made |
		self setUp.
		interrupted := TesseraInterruptedDisk over: disk before: n do: [
			self append: 13 term: 1.
			self checkpointAt: 11.
			store compactThrough: 11 by: #w ].
		beside := self beside: interrupted.
		made := [ self backupOf: beside through: 12 ] on: Error do: [ :e | e return: nil ].
		self assert: interrupted isDone.
		made isNil
			ifTrue: [ stopped add: n ]
			ifFalse: [
				whole add: n.
				self assert: made description position equals: { 12. 1 }.
				self assert: (self entriesOf: made) equals: ((made description base first + 1 to: 12) collect: [ :i | { i. 1 } ]) asArray ].
		self assert: (self entriesOf: (self backupOf: (self beside: disk) through: 12)) equals: { { 12. 1 } } ].
	self assert: whole notEmpty.
	self assert: stopped notEmpty
]

{ #category : #tests }
TesseraBesideVoterTest >> testTheVoterReplacesAnEndThatWasNotCommitted [
	"Entries 11 and 12 were a deposed leader's: the voter cuts them off and takes others of term 2, before each read in turn. A backup through entry 10, which was known to be committed before the reading began, is the same whenever this happens, or there is none."
	| calls var whole |
	calls := self callsOfAReading.
	whole := 0.
	1 to: calls do: [ :n | | interrupted made |
		self setUp.
		interrupted := TesseraInterruptedDisk over: disk before: n do: [
			store setTerm: 2 vote: nil by: #w.
			store truncateFrom: 11 by: #w.
			self append: 11 term: 2.
			self append: 12 term: 2 ].
		made := [ self backupOf: (self beside: interrupted) through: 10 ] on: Error do: [ :e | e return: nil ].
		made isNil ifFalse: [
			whole := whole + 1.
			self assert: (self entriesOf: made) equals: ((5 to: 10) collect: [ :i | { i. 1 } ]) asArray ] ].
	self assert: whole > (calls // 2)
]
