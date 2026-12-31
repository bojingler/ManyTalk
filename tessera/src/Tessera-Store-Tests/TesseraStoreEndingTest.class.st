"A process that ends at each point of a change of its store finds a store that opens (§2.1, §7.3): every operation of TesseraFileStore that changes more than one file is run over a TesseraEndingDisk again and again, the process ending before its first change, its second and so on, and the store opened over what is left. From the review before the merge with main, which found three points of an installation after which a voter never started again."
Class {
	#name : #TesseraStoreEndingTest,
	#superclass : #TestCase,
	#category : 'Tessera-Store-Tests'
}

{ #category : #helpers }
TesseraStoreEndingTest >> after: aPreparation during: aChange check: aCheck [
	"Run aChange on a store that aPreparation made ready, ending before each of its changes in turn, and value aCheck with the store opened again and whether the change came to its end."
	| var point var done |
	point := 0.
	done := false.
	[ done ] whileFalse: [ | disk store var again ended |
		disk := TesseraEndingDisk empty.
		store := self storeOn: disk.
		store attach: #w.
		aPreparation value: store.
		disk endBefore: point.
		ended := [ aChange value: store. true ] on: Error do: [ :e | e return: false ].
		disk endBefore: nil.
		again := self storeOn: disk.
		self deny: again isStopped description: 'after ' , point printString , ' changes the store does not open: ' , (again fault ifNil: [ '' ]).
		again attach: #x.
		aCheck value: again value: ended.
		again := self storeOn: disk.
		self deny: again isStopped description: 'after ' , point printString , ' changes the store opens once, and not again'.
		done := ended.
		point := point + 1 ].
	self assert: point > 1 description: 'the operation changed files'
]

{ #category : #helpers }
TesseraStoreEndingTest >> entry: anIndex home: aHome [
	^ TesseraLogEntry group: #[7 7] term: 1 index: anIndex home: aHome type: #noOp payload: (ByteArray withAll: { anIndex. anIndex. anIndex })
]

{ #category : #helpers }
TesseraStoreEndingTest >> entry: anIndex term: aTerm [
	^ TesseraLogEntry group: #[7 7] term: aTerm index: anIndex home: 1 type: #noOp payload: (ByteArray withAll: { anIndex. anIndex. anIndex })
]

{ #category : #helpers }
TesseraStoreEndingTest >> storeOn: aDisk [
	^ TesseraFileStore node: 1 disk: aDisk prefix: 'raft' segmentBytes: 300 quota: 1000000
]

{ #category : #helpers }
TesseraStoreEndingTest >> sumOf: someBytes [
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16
]

{ #category : #tests }
TesseraStoreEndingTest >> testAFirstStart [
	| var point var done |
	point := 0.
	done := false.
	[ done ] whileFalse: [ | disk again |
		disk := TesseraEndingDisk empty.
		disk endBefore: point.
		done := [ self storeOn: disk. true ] on: Error do: [ :e | e return: false ].
		disk endBefore: nil.
		again := self storeOn: disk.
		self deny: again isStopped description: 'after ' , point printString , ' changes the store does not open: ' , (again fault ifNil: [ '' ]).
		self assert: again termAndVote equals: { 0. nil }.
		self deny: again isRestoring.
		point := point + 1 ].
	self assert: point > 1
]

{ #category : #tests }
TesseraStoreEndingTest >> testCompacting [
	self
		after: [ :store |
			1 to: 8 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store recordEligibility: { 8. 1. 1. nil } by: #w.
			store putCheckpoint: #[1 2 3] home: 1 cut: 6 by: #w ]
		during: [ :store | store compactThrough: 6 by: #w ]
		check: [ :store :ended |
			self assert: store lastIndex equals: 8.
			self assert: store eligibility first equals: 8 ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testInstallingASnapshotInPlaceOfAShorterLog [
	"A voter that was away: its log ends at 4, eligible through 4, and the leader's checkpoint covers 10. What the checkpoint covers was committed, so an opened store whose log begins after 10 is eligible through 10."
	self
		after: [ :store |
			1 to: 4 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store setTerm: 2 vote: 3 by: #w.
			store recordEligibility: { 4. 1. 2. 3 } by: #w ]
		during: [ :store |
			store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 2 sum: (self sumOf: #[9 9 9]) by: #w.
			store recordEligibility: { 10. 2. 2. 3 } by: #w ]
		check: [ :store :ended |
			self assert: (store base = 0 and: [ store lastIndex = 4 ]) | (store base = 10 and: [ store lastIndex = 10 ]).
			self assert: store eligibility first equals: store lastIndex.
			self assert: (store eligibility copyFrom: 3 to: 4) equals: { 2. 3 }.
			self assert: store lastTerm equals: (store base = 10 ifTrue: [ 2 ] ifFalse: [ 1 ]) ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testInstallingASnapshotInPlaceOfAnotherLog [
	"The voter's log goes on past the cut with entries of another leader, of a term before the cut's. The checkpoint takes the place of all of them: never does the store open with the checkpoint and those entries behind it, whose last term would have the voter vote for a candidate that lacks what the checkpoint holds."
	self
		after: [ :store |
			1 to: 14 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store recordEligibility: { 14. 1. 1. nil } by: #w ]
		during: [ :store | store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 2 sum: (self sumOf: #[9 9 9]) by: #w ]
		check: [ :store :ended |
			store base = 0
				ifTrue: [
					self deny: ended.
					self assert: store lastIndex equals: 14 ]
				ifFalse: [
					self assert: { store base. store lastIndex. store lastTerm } equals: { 10. 10. 2 }.
					self assert: store eligibility first equals: 10.
					store append: (self entry: 11 term: 2) by: #x ] ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testInstallingASnapshotOverAnEarlierOne [
	self
		after: [ :store |
			store installSnapshot: #[1 1 1] home: 1 cut: 4 term: 1 sum: (self sumOf: #[1 1 1]) by: #w.
			store append: (self entry: 5 term: 1) by: #w.
			store recordEligibility: { 5. 1. 0. nil } by: #w ]
		during: [ :store | store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 2 sum: (self sumOf: #[9 9 9]) by: #w ]
		check: [ :store :ended | self assert: ({ 4. 10 } includes: store base) ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testInstallingASnapshotThatTheLogGoesOnFrom [
	"The log holds the cut's entry: what follows it stays, with its eligibility."
	self
		after: [ :store |
			1 to: 14 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store recordEligibility: { 14. 1. 1. nil } by: #w ]
		during: [ :store | store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 1 sum: (self sumOf: #[9 9 9]) by: #w ]
		check: [ :store :ended |
			self assert: store lastIndex equals: 14.
			self assert: store eligibility first equals: 14 ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testRebuilding [
	"From the first file on that a rebuild lets go, the store says that its voter has to restore its log: at no point does it open with less than it held as if nothing were missing."
	self
		after: [ :store |
			1 to: 12 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store setTerm: 3 vote: 2 by: #w.
			store recordEligibility: { 12. 1. 3. 2 } by: #w ]
		during: [ :store | store rebuild ]
		check: [ :store :ended |
			self assert: store termAndVote equals: { 3. 2 }.
			self assert: (store isRestoring or: [ store lastIndex = 12 and: [ ended not ] ]).
			ended ifTrue: [
				self assert: store lastIndex equals: 0.
				store endRestoring: #x.
				self deny: store isRestoring ] ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testTermAndVote [
	self
		after: [ :store | store append: (self entry: 1 term: 1) by: #w ]
		during: [ :store | store setTerm: 3 vote: 2 by: #w ]
		check: [ :store :ended | self assert: ({ { 0. nil }. { 3. 2 } } includes: store termAndVote) ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testTruncating [
	self
		after: [ :store |
			1 to: 12 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store recordEligibility: { 12. 1. 1. nil } by: #w ]
		during: [ :store |
			store truncateFrom: 3 by: #w.
			store append: (self entry: 3 term: 2) by: #w ]
		check: [ :store :ended | self assert: store eligibility first <= store lastIndex ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testAnEmptiedDirectoryIsNoFirstStart [
	"An operator who empties a voter's directory, to have it start again, takes away what it acknowledged and voted for. It does not start then as if it had never voted (§2.1, L904), and a rebuild is refused: nobody knows its term and its vote."
	| disk store again |
	disk := TesseraEndingDisk empty.
	store := self storeOn: disk.
	store attach: #w.
	store append: (self entry: 1 term: 1) by: #w.
	store setTerm: 3 vote: 2 by: #w.
	(disk list: 'raft') do: [ :each |
		each value
			ifTrue: [ (disk list: 'raft/' , each key) do: [ :inner | disk delete: 'raft/' , each key , '/' , inner key ] ]
			ifFalse: [ disk delete: 'raft/' , each key ] ].
	again := self storeOn: disk.
	self assert: again isStopped.
	self assert: (again fault includesSubstring: 'must not begin anew') description: again fault.
	self should: [ again rebuild ] raise: TesseraStoreRefused
]

{ #category : #tests }
TesseraStoreEndingTest >> testALogThatHoldsLessThanItAcknowledgedStops [
	"The one file of the log is gone, empty, or cut in its first record, whether the log begins after a checkpoint or not: the record of eligibility says how far the voter acknowledged, and it stops (§2.1), rather than open with less. The second round of the review found that a compacted store opened."
	| losses |
	losses := {
		#gone -> [ :disk :path | disk delete: path ].
		#empty -> [ :disk :path | disk truncate: path to: 0 ].
		#cut -> [ :disk :path | disk truncate: path to: 40 ] }.
	{ true. false } do: [ :compacted |
		losses do: [ :loss | | disk store |
			disk := TesseraMemoryDisk empty.
			store := TesseraFileStore node: 1 disk: disk quota: 1000000.
			store attach: #w.
			1 to: 6 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			compacted ifTrue: [
				store putCheckpoint: #[1 2 3] home: 1 cut: 6 by: #w.
				store compactThrough: 6 by: #w ].
			7 to: 9 do: [ :i | store append: (self entry: i term: 1) by: #w ].
			store recordEligibility: { 9. 1. 0. nil } by: #w.
			self assert: store segmentPaths size equals: 1.
			loss value value: disk value: store segmentPaths first.
			self assert: (TesseraFileStore node: 1 disk: disk quota: 1000000) isStopped description: loss key asString , (compacted ifTrue: [ ', compacted' ] ifFalse: [ '' ]) ] ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testAStorageKeepsItsIdentity [
	"Drawn once, kept over every start and a rebuild, another one on another disk."
	| disk store id |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	id := store storageId.
	self assert: id size equals: 16.
	self assert: (self storeOn: disk) storageId equals: id.
	store attach: #w.
	store rebuild.
	self assert: (self storeOn: disk) storageId equals: id.
	self deny: (self storeOn: TesseraMemoryDisk empty) storageId = id
]

{ #category : #tests }
TesseraStoreEndingTest >> testOneCopyOfTheIdentityIsEnough [
	"An intact voter is not made a stranger to the identity authority by the loss of a small file: either copy, gone or damaged, is written again from the other. Both damaged stop it, and so does the directory of another storage."
	| disk store id other |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	id := store storageId.
	{ store begunPath. store innerBegunPath } do: [ :path |
		disk delete: path.
		self assert: (self storeOn: disk) storageId equals: id.
		disk damage: path at: 20.
		self assert: (self storeOn: disk) storageId equals: id.
		self assert: (disk read: path from: 0 count: 1000) = (disk read: store begunPath from: 0 count: 1000) ].
	other := TesseraMemoryDisk empty.
	self storeOn: other.
	disk replace: store innerBegunPath bytes: (other read: store innerBegunPath from: 0 count: 1000).
	self assert: ((self storeOn: disk) fault includesSubstring: 'another storage').
	{ store begunPath. store innerBegunPath } do: [ :path | disk damage: path at: 20 ].
	self assert: (self storeOn: disk) isStopped
]

{ #category : #tests }
TesseraStoreEndingTest >> testACheckpointThatEndsAtTheEligibleEntryInAnotherTerm [
	"Entry 2 of term 1 was eligible and never committed; a leader's checkpoint through entry 2, of term 2, takes the log's place. The record of eligibility names what stands there now, in memory and in files, and the voter starts again; until 0.11 it went on naming term 1, and a voter that ended before its next validation refused to start. A directory left so is put in order as it is opened."
	| disk stores old store |
	disk := TesseraMemoryDisk empty.
	stores := { TesseraMemoryStore node: 1 quota: 1000000. self storeOn: disk }.
	stores do: [ :each |
		each attach: #w.
		1 to: 2 do: [ :i | each append: (self entry: i term: 1) by: #w ].
		each recordEligibility: { 2. 1. 1. nil } by: #w ].
	old := disk read: stores last eligibilityPath from: 0 count: 1000.
	stores do: [ :each |
		each installSnapshot: #[1 1 1] home: 1 cut: 2 term: 2 sum: (self sumOf: #[1 1 1]) by: #w.
		self assert: each eligibility asArray equals: { 2. 2. 1. nil } ].
	self assert: (self storeOn: disk) fault isNil.
	disk replace: stores last eligibilityPath bytes: old.
	store := self storeOn: disk.
	self assert: store fault isNil.
	self assert: store eligibility asArray equals: { 2. 2. 1. nil }
]

{ #category : #tests }
TesseraStoreEndingTest >> testAVoterWithoutItsIdentityDoesNotStart [
	"A node was moved to another disk, and both copies of the identity were taken away from the old one: what is left there does not start, with a vote alone or with a log, and draws no identity of its own. With both back it is the storage that it was. What a first start leaves that ended before the identity was written begins as one."
	| disk var store id paths kept |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	paths := { store begunPath. store innerBegunPath }.
	paths do: [ :path | disk delete: path ].
	store := self storeOn: disk.
	self deny: store isStopped.
	id := store storageId.
	kept := paths collect: [ :path | disk read: path from: 0 count: 1000 ].
	{ [ store setTerm: 1 vote: 1 by: #w ]. [ store append: (self entry: 1 term: 1) by: #w ] } do: [ :step |
		store := self storeOn: disk.
		store attach: #w.
		step value.
		paths do: [ :path | disk delete: path ].
		store := self storeOn: disk.
		self assert: store isStopped.
		self assert: (store fault includesSubstring: 'no identity').
		self assert: (paths allSatisfy: [ :path | (disk sizeOf: path) isNil ]).
		paths with: kept do: [ :path :bytes | disk replace: path bytes: bytes ].
		self assert: (self storeOn: disk) storageId equals: id ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testAJournalWhoseLogIsGoneIsNoNewOne [
	"The identity authority's journal says after each entry how many it holds. With its log file gone, empty, or short of its last entry or half of it, it stops, and does not give out again what it had given out."
	{ [ :disk :path | disk delete: path ]. [ :disk :path | disk truncate: path to: 0 ]. [ :disk :path | disk truncate: path to: (disk sizeOf: path) - 1 ]. [ :disk :path | disk truncate: path to: (disk sizeOf: path) // 2 ] } do: [ :loss |
		{ 1. 3 } do: [ :count | | disk store journal |
			disk := TesseraMemoryDisk empty.
			store := TesseraFileStore node: 0 disk: disk prefix: 'authority' segmentBytes: 8388608 quota: 1000000.
			journal := TesseraAuthorityJournal on: store incarnation: 1.
			1 to: count do: [ :i | journal append: { 87. i } ].
			journal detach.
			loss value: disk value: store segmentPaths first.
			self assert: (TesseraFileStore node: 0 disk: disk prefix: 'authority' segmentBytes: 8388608 quota: 1000000) isStopped ] ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testATornAppendBesideSegmentsThatWereLetGo [
	"A truncation empties the later segments, synced, and deletes them, which nothing syncs. The power fails within the next append: the deletions are undone, and the record cut short is still the end of the log, though empty segments of a later index stand beside it."
	| disk var store left |
	disk := TesseraFailingDisk empty.
	store := self storeOn: disk.
	store attach: #w.
	1 to: 6 do: [ :i | store append: (self entry: i term: 1) by: #w ].
	store recordEligibility: { 1. 1. 1. nil } by: #w.
	left := (disk list: 'raft/log') size.
	self assert: left > 1.
	store truncateFrom: 2 by: #w.
	store append: (self entry: 2 term: 2) by: #w.
	disk cut: 'raft/log/' , (disk list: 'raft/log') first key by: 5.
	disk powerLoss: [ :path | true ].
	self assert: (disk list: 'raft/log') size equals: left.
	store := self storeOn: disk.
	self deny: store isStopped description: (store fault ifNil: [ '' ]).
	self assert: store lastIndex equals: 1.
	self assert: (disk list: 'raft/log') size equals: 1
]

{ #category : #tests }
TesseraStoreEndingTest >> testAnEmptiedSegmentWithinTheLogStops [
	"An empty segment is let go wherever it stands. One that damage emptied is missed all the same: by the segment after it, or at the end of the log by the record of eligibility."
	#(#first #last) do: [ :which | | disk var store names |
		disk := TesseraMemoryDisk empty.
		store := self storeOn: disk.
		store attach: #w.
		1 to: 12 do: [ :i | store append: (self entry: i term: 1) by: #w ].
		store recordEligibility: { 12. 1. 1. nil } by: #w.
		names := disk list: 'raft/log'.
		self assert: names size > 2.
		disk truncate: 'raft/log/' , (which = #first ifTrue: [ names at: 2 ] ifFalse: [ names last ]) key to: 0.
		store := self storeOn: disk.
		self assert: store isStopped ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testACheckpointOfOneHomeIsGone [
	"The log begins after a base that rests on the checkpoints of two homes, and one of the files is gone: the store stops, as it does with one home. A home created since then has no checkpoint yet, and nothing is missing."
	| var disk var store |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2 3).
	store attach: #w.
	1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	#(2 3) do: [ :home | store putCheckpoint: #[1 2 3] home: home cut: 3 by: #w ].
	store compactThrough: 3 by: #w.
	store := self storeOn: disk.
	store homes: #(2 3 4).
	self deny: store isStopped.
	self assert: store baseHomes equals: #(2 3) asArray.
	disk delete: 'raft/checkpoints/' , (store checkpointNameOf: 3).
	store := self storeOn: disk.
	self assert: store isStopped.
	self assert: (store fault includesSubstring: 'the checkpoint of home 3').
	"So for a base that a leader's checkpoints gave."
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2 3).
	store attach: #w.
	store installSnapshot: (#(2 3) collect: [ :home | { home. 9. self sumOf: #[7]. #[7] } ]) asArray cut: 9 term: 1 by: #w.
	store := self storeOn: disk.
	self assert: store baseHomes equals: #(2 3) asArray.
	disk delete: 'raft/checkpoints/' , (store checkpointNameOf: 2).
	self assert: ((self storeOn: disk) fault includesSubstring: 'the checkpoint of home 2')
]

{ #category : #tests }
TesseraStoreEndingTest >> testABaseOfAnEarlierVersion [
	"A base record of two fields names no homes: the store opens as it did, and the next compaction names them."
	| disk var store |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2).
	store attach: #w.
	1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	store putCheckpoint: #[1 2 3] home: 2 cut: 2 by: #w.
	store compactThrough: 2 by: #w.
	disk replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 2. 1 })).
	store := self storeOn: disk.
	self deny: store isStopped.
	self assert: { store base. store baseHomes } equals: { 2. nil }.
	store homes: #(2).
	store attach: #w.
	store putCheckpoint: #[1 2 4] home: 2 cut: 3 by: #w.
	store compactThrough: 3 by: #w.
	store := self storeOn: disk.
	self assert: { store base. store baseHomes } equals: { 3. { 2 } }
]

{ #category : #tests }
TesseraStoreEndingTest >> testACheckpointThatLacksAHomeIsRefused [
	"A leader that lost its checkpoint of home 3 sends home 2's alone. Taken, it would cost this voter its own checkpoint of home 3 and the entries after it, and the loss would go round the group: it is refused before anything changes, by the file store and by the simulated one. One of a home that covers the cut stays, and the leader's is taken."
	{ self storeOn: TesseraMemoryDisk empty. TesseraMemoryStore node: 1 quota: 1000000 } do: [ :store |
		store homes: #(2 3).
		store attach: #w.
		1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
		#(2 3) do: [ :home | store putCheckpoint: #[1 2 3] home: home cut: 2 by: #w ].
		self should: [ store installSnapshot: { { 2. 9. self sumOf: #[7]. #[7] } } cut: 9 term: 1 by: #w ] raise: TesseraStoreRefused.
		self assert: { store base. store lastIndex. store checkpointHomes } equals: { 0. 4. { 2. 3 } }.
		self assert: (store checkpointBytesOf: 2) equals: #[1 2 3].
		store putCheckpoint: #[1 2 4] home: 3 cut: 4 by: #w.
		store installSnapshot: { { 2. 4. self sumOf: #[7]. #[7] } } cut: 4 term: 1 by: #w.
		self assert: { store base. store checkpointHomes } equals: { 4. { 2. 3 } } ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testNoRebuildWithoutTheIdentity [
	"The old copy of a moved node, both files of its identity taken away: it stops, and is not rebuilt either."
	| disk var store |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store attach: #w.
	store setTerm: 3 vote: 2 by: #w.
	disk delete: store begunPath.
	disk delete: store innerBegunPath.
	store := self storeOn: disk.
	self should: [ store rebuild ] raise: TesseraStoreRefused.
	self assert: store isStopped
]

{ #category : #tests }
TesseraStoreEndingTest >> testWhereAHomeWithoutACheckpointBegins [
	"A home that was created after the log was compacted begins at the base. One whose checkpoint is gone does not, and neither does one where the store cannot tell the two apart: a base record of an earlier version names no homes, until the store is told homes of which it holds every checkpoint. A leader sends no checkpoints while it cannot tell."
	| var disk var store old sends |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2 3).
	store attach: #w.
	1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	self assert: (store startOf: 2) equals: 0.
	#(2 3) do: [ :home | store putCheckpoint: #[1 2 3] home: home cut: 3 by: #w ].
	store compactThrough: 3 by: #w.
	self assert: { store startOf: 2. store startOf: 4 } equals: { nil. 3 }.
	old := TesseraFileStore recordOf: (TesseraTce encode: { 3. 1 }).
	sends := [ :homes | | node actions |
		store homes: homes.
		node := TesseraRaftNode id: 1 peers: #(2 3) group: 'g' utf8Encoded store: store incarnation: #w timing: #(150 300 50 64).
		actions := OrderedCollection new.
		node sendSnapshotTo: 2 into: actions.
		store detach: #w.
		actions size ].
	disk replace: 'raft/base' bytes: old.
	store := self storeOn: disk.
	self assert: { store startOf: 4. sends value: #(2 3 4). store baseHomes } equals: { nil. 0. nil }.
	self assert: { sends value: #(2 3). store baseHomes. store startOf: 4. sends value: #(2 3 4) } equals: { 1. { 2. 3 }. 3. 1 }.
	store := self storeOn: disk.
	self assert: { store isStopped. store baseHomes } equals: { false. { 2. 3 } }.
	disk replace: 'raft/base' bytes: old.
	disk delete: 'raft/checkpoints/' , (store checkpointNameOf: 3).
	store := self storeOn: disk.
	self deny: store isStopped.
	self assert: { sends value: #(2 3). store startOf: 3. store baseHomes } equals: { 0. nil. nil }
]

{ #category : #fixtures }
TesseraStoreEndingTest >> eachStore: aBlock [
	"aBlock with a file store and with a store in memory."
	{ self storeOn: TesseraMemoryDisk empty. TesseraMemoryStore node: 1 quota: 1000000 } do: [ :store |
		store attach: #w.
		aBlock value: store ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testAHomeThatTheStoreWasNotToldOf [
	"A home is added and the nodes start again one after the other. This one still runs with home 2 alone, and home 3's entries come with the leader's log: they hold my base, as if I had been told, or home 3 would be taken for a new one later, and begin empty. With a copy from the leader the base may go on, and not past it."
	self eachStore: [ :store |
		store homes: #(2).
		#(2 2 3 2 3 2) withIndexDo: [ :home :i | store append: (self entry: i home: home) by: #w ].
		store putCheckpoint: #[1 2 3] home: 2 cut: 5 by: #w.
		store compactThrough: 5 by: #w.
		self assert: { store base. store homes. store snapshotCut } equals: { 0. { 2. 3 }. 0 }.
		store truncateFrom: 5 by: #w.
		self assert: store homes equals: { 2. 3 }.
		store truncateFrom: 3 by: #w.
		self assert: store homes equals: { 2 }.
		store append: (self entry: 3 home: 2) by: #w.
		store putCheckpoint: #[1 2 4] home: 2 cut: 3 by: #w ].
	self eachStore: [ :store |
		store homes: #(2).
		1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
		store installSnapshot: (#(2 3) collect: [ :home | { home. 9. self sumOf: #[7]. #[7] } ]) asArray cut: 9 term: 1 by: #w.
		10 to: 11 do: [ :i | store append: (self entry: i home: 2) by: #w ].
		store putCheckpoint: #[1 2 3] home: 2 cut: 11 by: #w.
		store compactThrough: 11 by: #w.
		self assert: store base equals: 9.
		store homes: #(2 3).
		self assert: { store startOf: 3. store checkpointBytesOf: 3 } equals: { nil. #[7] } ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testACheckpointWithoutAHomeOfTheCommittedLogIsRefused [
	"A leader that runs an earlier version, and was not told of home 3 yet, sends home 2's copy alone. What this store knows to be committed of home 3 would go with it. An entry that is not known to be committed may go: another leader's log need not have it."
	self eachStore: [ :store |
		store homes: #(2 3).
		#(2 3 2 2) withIndexDo: [ :home :i | store append: (self entry: i home: home) by: #w ].
		self should: [ store installSnapshot: { { 2. 3. self sumOf: #[7]. #[7] } } cut: 3 term: 1 by: #w ] raise: TesseraStoreRefused.
		store recordEligibility: { 4. 1. 1. nil } committed: 2 by: #w.
		self should: [ store installSnapshot: { { 2. 9. self sumOf: #[7]. #[7] } } cut: 9 term: 2 by: #w ] raise: TesseraStoreRefused.
		self assert: { store base. store lastIndex } equals: { 0. 4 } ].
	self eachStore: [ :store |
		store homes: #(2 3).
		#(2 3 2 2) withIndexDo: [ :home :i | store append: (self entry: i home: home) by: #w ].
		store recordEligibility: { 4. 1. 1. nil } committed: 1 by: #w.
		store installSnapshot: { { 2. 9. self sumOf: #[7]. #[7] } } cut: 9 term: 2 by: #w.
		self assert: { store base. store startOf: 3 } equals: { 9. 9 } ]
]

{ #category : #tests }
TesseraStoreEndingTest >> testABaseOfAnEarlierVersionBesideAnUntoldHome [
	"An earlier version may have let go of a home's entries that it was not told of. Where the log still has a later one, the base record is not taken to name every home, and the home does not begin empty."
	| disk var store |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2).
	store attach: #w.
	1 to: 3 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	store putCheckpoint: #[1 2 3] home: 2 cut: 3 by: #w.
	store compactThrough: 3 by: #w.
	store append: (self entry: 4 home: 3) by: #w.
	disk replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 3. 1 })).
	store := self storeOn: disk.
	store homes: #(2).
	self assert: { store baseHomes. store startOf: 3 } equals: { nil. nil }
]

{ #category : #'review-tm9d' }
TesseraStoreEndingTest >> basesWith: aBlock [
	"Two homes checkpoint in turn, each inclusion record applied before the next checkpoint is cut; aBlock drops the prefix as a node's loop or as the simulated world does. The bases after each."
	| store |
	store := self storeOn: TesseraMemoryDisk empty.
	store homes: #(2 3).
	store attach: #w.
	^ ((1 to: 12) collect: [ :i | | home |
		home := i \\ 2 + 2.
		1 to: 5 do: [ :k | store append: (self entry: i - 1 * 5 + k home: home) by: #w ].
		store putCheckpoint: #[1 2 3] home: home cut: i * 5 by: #w.
		aBlock value: store value: i * 5 value: home.
		store base ]) asArray
]

{ #category : #'review-tm9d' }
TesseraStoreEndingTest >> testALeaderThatMaySendNothingReadsNoCheckpoint [
	"The base record of an earlier version and a home added with the update: no checkpoint goes to a follower that lacks the prefix, since it would take the new home's absence for its beginning. The leader sees that before it reads and verifies one, at every heartbeat."
	| disk var store node reads |
	disk := TesseraCountingDisk empty.
	store := self storeOn: disk.
	store homes: #(2).
	store attach: #w.
	1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	store putCheckpoint: #[1 2 3] home: 2 cut: 3 by: #w.
	store compactThrough: 3 by: #w.
	disk replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 3. 1 })).
	store := self storeOn: disk.
	store homes: #(2 3).
	node := TesseraRaftNode id: 1 peers: #(2 3) group: 'g' utf8Encoded store: store incarnation: #w timing: #(150 300 50 64).
	reads := disk checkpointReads.
	1 to: 10 do: [ :i | | actions |
		actions := OrderedCollection new.
		node sendSnapshotTo: 2 into: actions.
		self assert: actions isEmpty ].
	self assert: disk checkpointReads - reads <= 1 description: (disk checkpointReads - reads) printString , ' reads of a checkpoint in ten heartbeats, and none sent'
]

{ #category : #tests }
TesseraStoreEndingTest >> testNoCheckpointsGoWhereOneFailsItsChecksum [
	"The file of home 3's checkpoint is damaged while the leader runs. Home 2's alone would cost the follower what it holds of home 3."
	| disk store node actions |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	store homes: #(2 3).
	store attach: #w.
	1 to: 4 do: [ :i | store append: (self entry: i home: 2) by: #w ].
	#(2 3) do: [ :home | store putCheckpoint: #[1 2 3] home: home cut: 3 by: #w ].
	store compactThrough: 3 by: #w.
	node := TesseraRaftNode id: 1 peers: #(2 3) group: 'g' utf8Encoded store: store incarnation: #w timing: #(150 300 50 64).
	disk damage: 'raft/checkpoints/' , (store checkpointNameOf: 3) at: 20.
	actions := OrderedCollection new.
	[ node sendSnapshotTo: 2 into: actions ] on: TesseraLogFault do: [ :e | e return: nil ].
	self assert: actions isEmpty
]

{ #category : #tests }
TesseraStoreEndingTest >> testACompactionReadsEachCheckpointOnce [
	"Four homes, each with a copy of the same cut: every one is read whole and verified before the log's prefix goes, once."
	| disk store reads |
	disk := TesseraCountingDisk empty.
	store := TesseraFileStore node: 1 disk: disk quota: 10000000.
	store homes: #(2 3 4 5).
	store attach: 1.
	1 to: 8 do: [ :i | store append: (TesseraLogEntry group: 'g' utf8Encoded term: 1 index: i home: i - 1 \\ 4 + 2 type: #noOp payload: #[1 2 3]) by: 1 ].
	#(2 3 4 5) do: [ :home | store putCheckpoint: #[1 2 3] home: home cut: 8 by: 1 ].
	reads := disk checkpointReads.
	store compactThrough: 7 home: 2 by: 1.
	self assert: store base equals: 7.
	self assert: disk checkpointReads - reads <= 4 description: (disk checkpointReads - reads) printString , ' reads for four homes'
]
