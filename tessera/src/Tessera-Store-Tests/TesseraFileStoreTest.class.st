"TesseraFileStore over a TesseraMemoryDisk (TESSERA §2.1's storage fault model, §7.3): what it acknowledged survives a reopen and a power loss; its log rolls over into segments and a truncation leaves a prefix across them; a record cut short at the end of the log is cut away on open, and nothing else is — damage anywhere, the tail included, an entry out of place, a segment that does not continue the log, an unknown file, stop it, and a stopped store serves nothing; an entry that fails its own checksum is refused before effect; one writer, and the quota; the term and vote in two copies, a second copy behind the first written again, a damaged or missing first copy stopping the store, rebuild keeping the term and vote of an intact copy and refusing without one; files a crashed replace left are deleted. The home's checkpoint is kept verified (TM4's slice 4b); a compacted log keeps its base across a reopen, goes no further than its copy covers, and stops when no verified copy covers the base; a leader's checkpoint installed replaces the entries it covers; segments a crash left below the base are deleted on open (TM4's slice 4b2). Each record keeps the term its entry was accepted in, and a record of slice 3b's seven fields alone stops the store; the record of eligibility is kept, lowered by a truncation and dropped by a rebuild, and a damaged one stops the store (§6.4.3; TM4's slice 4f2). Records here are 58 bytes, so that a segment of 200 bytes holds three."
Class {
	#name : #TesseraFileStoreTest,
	#superclass : #TestCase,
	#instVars : [ 'disk' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #helpers }
TesseraFileStoreTest >> assertEntry: anEntry is: anIndex term: aTerm [
	| expected |
	expected := self entry: anIndex term: aTerm.
	self assert: anEntry index equals: anIndex.
	self assert: anEntry term equals: aTerm.
	self assert: anEntry payload equals: expected payload.
	self assert: anEntry checksum equals: expected checksum
]

{ #category : #helpers }
TesseraFileStoreTest >> entry: anIndex term: aTerm [
	^ TesseraLogEntry group: #[7 7] term: aTerm index: anIndex home: 1 type: #noOp payload: (ByteArray withAll: { anIndex. anIndex. anIndex })
]

{ #category : #helpers }
TesseraFileStoreTest >> fill: aStore count: aCount [
	aStore attach: #w.
	1 to: aCount do: [ :i | aStore append: (self entry: i term: 1) by: #w ].
	^ aStore
]

{ #category : #running }
TesseraFileStoreTest >> setUp [
	disk := TesseraMemoryDisk empty
]

{ #category : #helpers }
TesseraFileStoreTest >> store [
	^ self storeWith: 1000000
]

{ #category : #helpers }
TesseraFileStoreTest >> storeWith: aSegmentSize [
	^ TesseraFileStore node: 1 disk: disk prefix: 'raft' segmentBytes: aSegmentSize quota: 1000000
]

{ #category : #tests }
TesseraFileStoreTest >> testADamagedCopyOfTheVoteStopsAndRebuildKeepsIt [
	| store again rebuilt |
	store := self fill: self store count: 2.
	store setTerm: 4 vote: 3 by: #w.
	disk damage: 'raft/vote-1' at: 15.
	again := self store.
	self assert: again isStopped.
	self assert: again rebuild equals: 1.
	self deny: again isStopped.
	self assert: again lastIndex equals: 0.
	self assert: again termAndVote first equals: 4.
	self assert: again termAndVote last equals: 3.
	self assert: (disk list: 'raft/log') isEmpty.
	rebuilt := self store.
	self deny: rebuilt isStopped.
	self assert: rebuilt epoch equals: 1.
	self assert: rebuilt termAndVote last equals: 3
]

{ #category : #tests }
TesseraFileStoreTest >> testADamagedHeaderStops [
	| store again |
	store := self fill: self store count: 3.
	disk damage: store segmentPaths first at: 58 + 2.
	again := self store.
	self assert: again isStopped.
	self assert: (again fault includesSubstring: 'header')
]

{ #category : #tests }
TesseraFileStoreTest >> testADeletedSegmentThatComesBackEmptyIsDeleted [
	"A delete that a crash undoes leaves the segment truncate emptied before it."
	| store again |
	store := self fill: (self storeWith: 200) count: 4.
	store truncateFrom: 4 by: #w.
	disk put: 'raft/log/000000000004' bytes: ByteArray new.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again lastIndex equals: 3.
	self assert: (disk sizeOf: 'raft/log/000000000004') isNil
]

{ #category : #tests }
TesseraFileStoreTest >> testAFreshStoreWritesItsTermAndVote [
	| store |
	store := self store.
	self deny: store isStopped.
	self assert: store lastIndex equals: 0.
	self assert: store lastTerm equals: 0.
	self assert: store termAndVote first equals: 0.
	self assert: store termAndVote last isNil.
	self assert: (disk sizeOf: 'raft/vote-1') notNil.
	self assert: (disk bytesOf: 'raft/vote-1') equals: (disk bytesOf: 'raft/vote-2')
]

{ #category : #tests }
TesseraFileStoreTest >> testAMissingFirstCopyStops [
	| store |
	store := self store.
	disk delete: 'raft/vote-1'.
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAPowerLossKeepsWhatWasSynced [
	| store again |
	store := self fill: self store count: 3.
	disk append: store segmentPaths last bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOf: (self entry: 4 term: 1))) sync: false.
	disk powerLoss.
	again := self store.
	self deny: again isStopped.
	self assert: again lastIndex equals: 3
]

{ #category : #tests }
TesseraFileStoreTest >> testASecondCopyBehindTheFirstIsWrittenAgain [
	"A crash between the two writes of the record leaves the second copy behind; the answer that depended on the first was never given, so the first holds."
	| store older again |
	store := self store.
	store attach: #w.
	store setTerm: 3 vote: 1 by: #w.
	older := disk bytesOf: 'raft/vote-2'.
	store setTerm: 4 vote: 3 by: #w.
	disk put: 'raft/vote-2' bytes: older.
	again := self store.
	self deny: again isStopped.
	self assert: again termAndVote last equals: 3.
	self assert: (disk bytesOf: 'raft/vote-2') equals: (disk bytesOf: 'raft/vote-1').
	disk delete: 'raft/vote-2'.
	self deny: self store isStopped.
	self assert: (disk bytesOf: 'raft/vote-2') equals: (disk bytesOf: 'raft/vote-1')
]

{ #category : #tests }
TesseraFileStoreTest >> testASegmentThatDoesNotContinueTheLogStops [
	| store |
	store := self fill: (self storeWith: 200) count: 7.
	disk delete: 'raft/log/000000000004'.
	self assert: (self storeWith: 200) isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAShortRecordBeforeTheEndStops [
	| store again |
	store := self fill: (self storeWith: 200) count: 4.
	disk cut: 'raft/log/000000000001' by: 5.
	again := self storeWith: 200.
	self assert: again isStopped.
	self assert: (disk sizeOf: 'raft/log/000000000001') equals: 3 * 58 - 5
]

{ #category : #tests }
TesseraFileStoreTest >> testATornFirstRecordRemovesItsSegment [
	| store again |
	store := self fill: (self storeWith: 200) count: 4.
	disk cut: 'raft/log/000000000004' by: 3.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again lastIndex equals: 3.
	self assert: again segmentPaths equals: #('raft/log/000000000001') asArray.
	self assert: (disk sizeOf: 'raft/log/000000000004') isNil
]

{ #category : #tests }
TesseraFileStoreTest >> testATornHeaderIsCutOnOpen [
	| store again path |
	store := self fill: self store count: 3.
	path := store segmentPaths last.
	disk cut: path by: 58 - 5.
	again := self store.
	self deny: again isStopped.
	self assert: again lastIndex equals: 2.
	self assert: (disk sizeOf: path) equals: 2 * 58
]

{ #category : #tests }
TesseraFileStoreTest >> testATornTailIsCutOnOpen [
	| store again path |
	store := self fill: self store count: 3.
	path := store segmentPaths last.
	disk cut: path by: 5.
	again := self store.
	self deny: again isStopped.
	self assert: again lastIndex equals: 2.
	self assert: (disk sizeOf: path) equals: 2 * 58.
	again attach: #v.
	again append: (self entry: 3 term: 2) by: #v.
	self assertEntry: (self store entryAt: 3) is: 3 term: 2
]

{ #category : #tests }
TesseraFileStoreTest >> testAnAbstentionSurvivesAReopen [
	| store |
	store := self store.
	store attach: #w.
	store setTerm: 5 vote: #abstain by: #w.
	self assert: self store termAndVote last equals: #abstain
]

{ #category : #tests }
TesseraFileStoreTest >> testAnEntryOutOfPlaceStops [
	| store |
	store := self fill: self store count: 3.
	disk append: store segmentPaths last bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOf: (self entry: 5 term: 1))) sync: true.
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAnEntryThatFailsItsChecksumIsRefusedBeforeEffect [
	| store good bad |
	store := self store.
	store attach: #w.
	good := self entry: 1 term: 1.
	bad := TesseraLogEntry group: good group term: 1 index: 1 home: 1 typeCode: (TesseraLogEntry typeCode: #noOp) payload: #[9 9 9] checksum: good checksum.
	self should: [ store append: bad by: #w ] raise: TesseraStoreRefused.
	self assert: store lastIndex equals: 0.
	self assert: (disk list: 'raft/log') isEmpty.
	self deny: store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAnUnknownFileInTheLogStops [
	| store |
	store := self fill: self store count: 1.
	disk put: 'raft/log/notes' bytes: #[1 2 3].
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testDamageAtTheTailStopsAndIsNotCut [
	"A full-length record that fails its checksum at the end of the log may be a torn write or damage to an acknowledged entry; only stopping is safe (§2.1)."
	| store again path |
	store := self fill: self store count: 3.
	path := store segmentPaths first.
	disk damage: path at: 3 * 58 - 1.
	again := self store.
	self assert: again isStopped.
	self assert: (disk sizeOf: path) equals: 3 * 58
]

{ #category : #tests }
TesseraFileStoreTest >> testDamageFoundOnReadStops [
	| store |
	store := self fill: self store count: 3.
	self assertEntry: (store entryAt: 2) is: 2 term: 1.
	disk damage: store segmentPaths first at: 58 + 40.
	self should: [ store entryAt: 2 ] raise: TesseraLogFault.
	self assert: store isStopped.
	self should: [ store entryAt: 1 ] raise: TesseraLogFault
]

{ #category : #tests }
TesseraFileStoreTest >> testDamageInTheLogStopsTheStore [
	| store again |
	store := self fill: self store count: 3.
	disk damage: store segmentPaths first at: 58 + 30.
	again := self store.
	self assert: again isStopped.
	self should: [ again entryAt: 1 ] raise: TesseraLogFault.
	self should: [ again termAndVote ] raise: TesseraLogFault.
	again attach: #v.
	self should: [ again append: (self entry: 4 term: 1) by: #v ] raise: TesseraLogFault
]

{ #category : #tests }
TesseraFileStoreTest >> testEntriesWithoutATermAndVoteStop [
	| store |
	store := self fill: self store count: 2.
	disk delete: 'raft/vote-1'.
	disk delete: 'raft/vote-2'.
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testFilesACrashedReplaceLeftAreDeleted [
	| store again |
	store := self fill: self store count: 1.
	disk put: 'raft/.vote-1.replacing-7-1' bytes: #[1 2 3].
	disk put: 'raft/log/.000000000001.replacing-7-2' bytes: #[1 2 3].
	again := self store.
	self deny: again isStopped.
	self assert: (disk sizeOf: 'raft/.vote-1.replacing-7-1') isNil.
	self assert: (disk sizeOf: 'raft/log/.000000000001.replacing-7-2') isNil.
	self assert: again lastIndex equals: 1
]

{ #category : #tests }
TesseraFileStoreTest >> testOneWriterAndTheQuota [
	| store small |
	store := self store.
	store attach: #w.
	self should: [ store attach: #v ] raise: TesseraStoreRefused.
	self should: [ store append: (self entry: 1 term: 1) by: #v ] raise: TesseraStoreRefused.
	self should: [ store append: (self entry: 2 term: 1) by: #w ] raise: TesseraStoreRefused.
	store detach: #w.
	store attach: #v.
	store append: (self entry: 1 term: 1) by: #v.
	small := TesseraFileStore node: 2 disk: disk prefix: 'small' segmentBytes: 1000 quota: 5.
	small attach: #w.
	small append: (self entry: 1 term: 1) by: #w.
	self should: [ small append: (self entry: 2 term: 1) by: #w ] raise: TesseraStoreRefused.
	self assert: small lastIndex equals: 1
]

{ #category : #tests }
TesseraFileStoreTest >> testTheLogRollsOverIntoSegments [
	| store again |
	store := self fill: (self storeWith: 200) count: 7.
	self assert: store segmentPaths equals: #('raft/log/000000000001' 'raft/log/000000000004' 'raft/log/000000000007') asArray.
	again := self storeWith: 200.
	self assert: again segmentPaths equals: store segmentPaths.
	self assert: again lastIndex equals: 7.
	1 to: 7 do: [ :i | self assertEntry: (again entryAt: i) is: i term: 1 ]
]

{ #category : #tests }
TesseraFileStoreTest >> testTruncationAcrossSegmentsLeavesAPrefix [
	| store again |
	store := self fill: (self storeWith: 200) count: 7.
	self assert: (store truncateFrom: 3 by: #w) equals: 2.
	self assert: store segmentPaths equals: #('raft/log/000000000001') asArray.
	self assert: (disk list: 'raft/log') size equals: 1.
	self assert: (disk sizeOf: 'raft/log/000000000001') equals: 2 * 58.
	self assert: store used equals: 6.
	store append: (self entry: 3 term: 2) by: #w.
	again := self storeWith: 200.
	self assert: again lastIndex equals: 3.
	self assertEntry: (again entryAt: 3) is: 3 term: 2
]

{ #category : #tests }
TesseraFileStoreTest >> testTruncationAtASegmentsFirstEntryDropsTheSegment [
	| store again |
	store := self fill: (self storeWith: 200) count: 7.
	self assert: (store truncateFrom: 4 by: #w) equals: 3.
	self assert: store segmentPaths equals: #('raft/log/000000000001') asArray.
	store append: (self entry: 4 term: 2) by: #w.
	self assert: store segmentPaths equals: #('raft/log/000000000001' 'raft/log/000000000004') asArray.
	again := self storeWith: 200.
	self assert: again lastIndex equals: 4.
	self assertEntry: (again entryAt: 4) is: 4 term: 2
]

{ #category : #tests }
TesseraFileStoreTest >> testWhatWasAcknowledgedSurvivesAReopen [
	| store again |
	store := self fill: self store count: 3.
	store setTerm: 4 vote: 2 by: #w.
	again := self store.
	self deny: again isStopped.
	self assert: again lastIndex equals: 3.
	self assert: again lastTerm equals: 1.
	self assert: again termAndVote first equals: 4.
	self assert: again termAndVote last equals: 2.
	self assert: again used equals: 9.
	1 to: 3 do: [ :i | self assertEntry: (again entryAt: i) is: i term: 1 ].
	self assert: (again entriesFrom: 2) size equals: 2
]

{ #category : #tests }
TesseraFileStoreTest >> testWithNeitherCopyIntactRebuildIsRefused [
	| store again |
	store := self fill: self store count: 2.
	disk damage: 'raft/vote-1' at: 15.
	disk damage: 'raft/vote-2' at: 15.
	again := self store.
	self assert: again isStopped.
	self should: [ again rebuild ] raise: TesseraStoreRefused.
	self assert: again isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testACheckpointIsKeptVerifiedAndADamagedOneIsNot [
	"The home's full checkpoint in its file under raft/checkpoints (TM4's slice 4b; a file per home since TM5's slice 5a1): written atomically and read back before its manifest is reported, kept across a reopen, replaced only by a later cut, refused while withheld (§7.3), not reported once damaged, and dropped by rebuild."
	| store content later manifest reopened rebuilt path |
	store := self fill: self store count: 3.
	content := #[1 2 3 4 5 6 7 8].
	later := #[9 9 9].
	manifest := store putCheckpoint: content home: #[7] cut: 2 by: #w.
	self assert: manifest first equals: #[7].
	self assert: (manifest at: 2) equals: 2.
	self assert: store checkpointBytes equals: content.
	self assert: (store putCheckpoint: later home: #[7] cut: 1 by: #w) equals: manifest.
	path := store checkpointPathOf: #[7].
	self assert: (path beginsWith: 'raft/checkpoints/').
	reopened := self store.
	self assert: reopened checkpointManifest equals: manifest.
	self assert: reopened checkpointBytes equals: content.
	reopened attach: #v.
	reopened withholdCheckpoints: true.
	self should: [ reopened putCheckpoint: later home: #[7] cut: 3 by: #v ] raise: TesseraStoreRefused.
	self assert: reopened checkpointBytes equals: content.
	reopened withholdCheckpoints: false.
	self assert: ((reopened putCheckpoint: later home: #[7] cut: 3 by: #v) at: 2) equals: 3.
	disk damage: path at: 5.
	self assert: self store checkpointManifest isNil.
	rebuilt := self store.
	rebuilt rebuild.
	self assert: (disk sizeOf: path) isNil
]

{ #category : #tests }
TesseraFileStoreTest >> testACompactedLogKeepsItsBaseAcrossAReopen [
	"TM4's slice 4b2: compactThrough:by: drops the entries through a cut its copy covers and no further, writes the base, and deletes the segments wholly at or below it; an entry at or below the base is gone, the base's term is kept, and a reopen finds the same log."
	| store again |
	store := self fill: (self storeWith: 200) count: 7.
	self assert: (store compactThrough: 5 by: #w) equals: 0.
	store putCheckpoint: #[1 2 3] home: 1 cut: 4 by: #w.
	self assert: (store compactThrough: 5 by: #w) equals: 0.
	store putCheckpoint: #[1 2 3 4] home: 1 cut: 5 by: #w.
	self assert: (store compactThrough: 5 by: #w) equals: 5.
	self assert: store base equals: 5.
	self assert: store lastIndex equals: 7.
	self assert: (store termAt: 5) equals: 1.
	self should: [ store entryAt: 5 ] raise: TesseraLogCompacted.
	self should: [ store entriesFrom: 3 ] raise: TesseraLogCompacted.
	self assertEntry: (store entryAt: 6) is: 6 term: 1.
	self assert: store segmentPaths size equals: 2.
	store append: (self entry: 8 term: 2) by: #w.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again base equals: 5.
	self assert: again lastIndex equals: 8.
	self assert: again lastTerm equals: 2.
	self assert: (again termAt: 5) equals: 1.
	self assert: ((again entriesFrom: 6) collect: [ :each | each index ]) asArray equals: #(6 7 8) asArray.
	self assert: again used equals: 9
]

{ #category : #tests }
TesseraFileStoreTest >> testABaseThatNoVerifiedCopyCoversStops [
	"L1015: once the log begins after a base, the copy is all that holds the prefix; a copy damaged on the disk stops the store when it is read and when it is opened."
	| store size path |
	store := self fill: self store count: 4.
	store putCheckpoint: #[1 2 3] home: 1 cut: 3 by: #w.
	store compactThrough: 3 by: #w.
	path := store checkpointPathOf: 1.
	size := disk sizeOf: path.
	disk damage: path at: size - 20.
	self should: [ store checkpointBytes ] raise: TesseraLogFault.
	self assert: store isStopped.
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAnInstalledSnapshotReplacesTheEntriesItCovers [
	"TM4's slice 4b2: a leader's checkpoint is refused when its content fails its C; installed, it becomes the copy and the log begins after its cut — the entries after the cut kept when the log holds the cut's entry in its term, every segment deleted otherwise —, and a reopen finds the same."
	| store sum wrong again kept |
	store := self fill: (self storeWith: 200) count: 4.
	sum := (TesseraSha384 digestOf: #[9 9 9]) copyFrom: 1 to: 16.
	wrong := (TesseraSha384 digestOf: #[9]) copyFrom: 1 to: 16.
	self should: [ store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 2 sum: wrong by: #w ] raise: TesseraStoreRefused.
	self assert: store lastIndex equals: 4.
	self assert: ((store installSnapshot: #[9 9 9] home: 1 cut: 10 term: 2 sum: sum by: #w) at: 2) equals: 10.
	self assert: store base equals: 10.
	self assert: store lastIndex equals: 10.
	self assert: store lastTerm equals: 2.
	self assert: store segmentPaths isEmpty.
	store append: (self entry: 11 term: 2) by: #w.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again base equals: 10.
	self assert: again lastIndex equals: 11.
	self assert: again checkpointBytes equals: #[9 9 9].
	kept := self fill: (TesseraFileStore node: 2 disk: disk prefix: 'kept' segmentBytes: 200 quota: 1000000) count: 7.
	kept installSnapshot: #[9 9 9] home: 1 cut: 5 term: 1 sum: sum by: #w.
	self assert: kept base equals: 5.
	self assert: kept lastIndex equals: 7.
	self assertEntry: (kept entryAt: 6) is: 6 term: 1.
	self assert: (TesseraFileStore node: 2 disk: disk prefix: 'kept' segmentBytes: 200 quota: 1000000) lastIndex equals: 7
]

{ #category : #tests }
TesseraFileStoreTest >> testSegmentsACrashLeftBelowTheBaseAreDeletedOnOpen [
	"A crash after a base is written and before the segments it lets go are deleted leaves them on the disk: open deletes every segment that holds nothing after the base, and serves the log that follows it."
	| store again |
	store := self fill: (self storeWith: 200) count: 4.
	store putCheckpoint: #[1 2 3] home: 1 cut: 10 by: #w.
	store writeBase: 10 term: 2.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again base equals: 10.
	self assert: again lastIndex equals: 10.
	self assert: (disk list: 'raft/log') isEmpty.
	again attach: #v.
	again append: (self entry: 11 term: 2) by: #v.
	self assert: (self storeWith: 200) lastIndex equals: 11
]

{ #category : #tests }
TesseraFileStoreTest >> testEachRecordKeepsTheTermItsEntryWasAcceptedIn [
	"§6.4.3 'Across a restart': the term of the leader from which the voter accepted an entry is recorded with the entry, in its log record (TM4's slice 4f2); never earlier than the entry's own term. A record of slice 3b's seven fields alone stops the store."
	| store again old |
	store := self store.
	store attach: #w.
	store append: (self entry: 1 term: 1) acceptedIn: 3 by: #w.
	store append: (self entry: 2 term: 2) by: #w.
	self should: [ store append: (self entry: 3 term: 4) acceptedIn: 3 by: #w ] raise: TesseraStoreRefused.
	self assert: (store acceptedTermAt: 1) equals: 3.
	self assert: (store acceptedTermAt: 2) equals: 2.
	again := self store.
	self assert: (again acceptedTermAt: 1) equals: 3.
	self assert: (again acceptedTermAt: 2) equals: 2.
	self assertEntry: (again entryAt: 1) is: 1 term: 1.
	old := TesseraFileStore recordOf: (TesseraTce encode: (self entry: 3 term: 2) fields).
	disk append: again segmentPaths last bytes: old sync: true.
	self assert: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testTheRecordOfEligibilityIsKeptLoweredByATruncationAndDroppedByARebuild [
	"§6.4.3 'Across a restart': the voter's record of how far its log is eligible, by index and term, and of the eligible term and vote, in the file eligible (TM4's slice 4f2): none at first; kept across a reopen; refused for an entry the log does not hold or another term; lowered to the entry before a truncation's cut, never naming an index whose entry changed; a damaged record stops the store; a rebuild deletes it."
	| store var again |
	store := self fill: self store count: 3.
	self assert: store eligibility isNil.
	store recordEligibility: { 3. 1. 2. #abstain } by: #w.
	self should: [ store recordEligibility: { 4. 1. 2. nil } by: #w ] raise: TesseraStoreRefused.
	self should: [ store recordEligibility: { 2. 2. 2. nil } by: #w ] raise: TesseraStoreRefused.
	again := self store.
	self assert: again eligibility equals: { 3. 1. 2. #abstain }.
	again attach: #v.
	again truncateFrom: 2 by: #v.
	self assert: again eligibility equals: { 1. 1. 2. #abstain }.
	again append: (self entry: 2 term: 3) by: #v.
	self assert: self store eligibility equals: { 1. 1. 2. #abstain }.
	disk damage: 'raft/eligible' at: 14.
	self assert: self store isStopped.
	again := self store.
	again rebuild.
	self assert: again eligibility isNil.
	self assert: (disk sizeOf: 'raft/eligible') isNil.
	self deny: self store isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testEachHomeOfTheGroupHasACopyOfItsOwn [
	"TM5's slice 5a1: a group of several homes keeps a copy per home, each in a file of its own under raft/checkpoints; the log is compacted only through a cut that the copy of every home covers (homes:, coveredCut), so that it keeps what one home still needs, and a reopen finds every copy. A snapshot carries the copy of every home, through the least of their cuts; installed, it replaces the copies of the homes it carries; a copy of mine of another home that covers its cut stays, and where I hold one that covers less it is refused. A damaged copy stops a reopen once the log begins after a base."
	| store again other manifests |
	store := self fill: (self storeWith: 200) count: 7.
	store homes: #(2 1).
	self assert: store homes asArray equals: #(1 2) asArray.
	store putCheckpoint: #[1 2 3] home: 1 cut: 5 by: #w.
	self assert: store coveredCut isNil.
	self assert: (store compactThrough: 5 by: #w) equals: 0.
	store putCheckpoint: #[4 5] home: 2 cut: 4 by: #w.
	self assert: store coveredCut equals: 4.
	self assert: (store compactThrough: 5 by: #w) equals: 0.
	self assert: (store compactThrough: 4 by: #w) equals: 4.
	self assert: (store checkpointManifests collect: [ :each | each at: 2 ]) asArray equals: #(5 4) asArray.
	self should: [ store checkpointBytes ] raise: Error.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again base equals: 4.
	self assert: (again checkpointBytesOf: 1) equals: #[1 2 3].
	self assert: (again checkpointBytesOf: 2) equals: #[4 5].
	self assert: again snapshotCut equals: 4.
	self assert: (again snapshotCopies collect: [ :each | each first ]) asArray equals: #(1 2) asArray.
	other := self fill: (TesseraFileStore node: 2 disk: disk prefix: 'other' segmentBytes: 200 quota: 1000000) count: 7.
	other putCheckpoint: #[8] home: 2 cut: 2 by: #w.
	other putCheckpoint: #[8 8] home: 3 cut: 2 by: #w.
	other putCheckpoint: #[8 8 8] home: 4 cut: 6 by: #w.
	self should: [ other installSnapshot: again snapshotCopies cut: 4 term: 1 by: #w ] raise: TesseraStoreRefused.
	other putCheckpoint: #[8 8] home: 3 cut: 4 by: #w.
	manifests := other installSnapshot: again snapshotCopies cut: 4 term: 1 by: #w.
	self assert: (manifests collect: [ :each | each at: 2 ]) asArray equals: #(5 4) asArray.
	self assert: other base equals: 4.
	self assert: other lastIndex equals: 7.
	self assert: other checkpointHomes asArray equals: #(1 2 3 4) asArray.
	self assert: (other checkpointBytesOf: 2) equals: #[4 5].
	self assert: (other checkpointBytesOf: 3) equals: #[8 8].
	self deny: (TesseraFileStore node: 2 disk: disk prefix: 'other' segmentBytes: 200 quota: 1000000) isStopped.
	disk damage: (again checkpointPathOf: 2) at: 5.
	self assert: (self storeWith: 200) isStopped
]

{ #category : #tests }
TesseraFileStoreTest >> testAHomesInclusionCompactsAsFarAsEveryCopyCovers [
	"TM5's slice 5a2 (L1015), as for TesseraMemoryStore: a home's inclusion record compacts the log where my copy of that home covers its cut, and only through the least cut of every home's copy; nothing while one home has none. A reopen finds the base."
	| store again |
	store := self fill: (self storeWith: 200) count: 7.
	store homes: #(1 2).
	store putCheckpoint: #[1 2] home: 1 cut: 3 by: #w.
	self assert: (store compactThrough: 3 home: 1 by: #w) equals: 0.
	store putCheckpoint: #[3 4] home: 2 cut: 6 by: #w.
	self assert: (store compactThrough: 7 home: 2 by: #w) equals: 0.
	self assert: (store compactThrough: 6 home: 2 by: #w) equals: 3.
	store putCheckpoint: #[5 6] home: 1 cut: 7 by: #w.
	self assert: (store compactThrough: 7 home: 1 by: #w) equals: 6.
	again := self storeWith: 200.
	self deny: again isStopped.
	self assert: again base equals: 6
]

{ #category : #tests }
TesseraFileStoreTest >> testTheCopiesSizesAreKnownWithoutReading [
	"What each home's copy takes of the quota (copySizes; TM6's slice 6i2): home, cut and size, as written, replaced with a later cut, and read again when the store is opened."
	| store sizes |
	store := self fill: self store count: 3.
	self assert: store copySizes isEmpty.
	store putCheckpoint: #[1 2 3] home: 1 cut: 1 by: #w.
	store putCheckpoint: #[1 2 3 4 5] home: 2 cut: 2 by: #w.
	store putCheckpoint: #[1 2 3 4] home: 1 cut: 3 by: #w.
	sizes := [ :aStore | ((aStore copySizes asArray sorted: [ :a :b | a first <= b first ]) collect: [ :each | each asArray ]) asArray ].
	self assert: (sizes value: store) equals: { #(1 3 4) asArray. #(2 2 5) asArray }.
	self assert: (sizes value: self store) equals: { #(1 3 4) asArray. #(2 2 5) asArray }
]

{ #category : #tests }
TesseraFileStoreTest >> testDamageInTheFirstEntryIsNoEmptyLog [
	"A store that stopped before its first entry says so to whoever asks for its entries: a journal replayed from it (TesseraAuthorityJournal) must not begin anew."
	| store |
	store := self fill: self store count: 3.
	#(2 30) do: [ :offset | | again |
		disk damage: store segmentPaths first at: offset.
		again := self store.
		self assert: again isStopped.
		self should: [ again entriesFrom: 1 ] raise: TesseraLogFault.
		disk damage: store segmentPaths first at: offset ].
	self assert: (self store entriesFrom: 1) size equals: 3
]

{ #category : #tests }
TesseraFileStoreTest >> testHowFarTheLogIsCommittedIsKeptWithTheRecordOfEligibility [
	"TM9's slice 9a1; §6.4.4, 'Shown committed, by state made from it': the commit position in the file eligible: 0 without one; kept across a reopen and by a truncation after it; never lowered; refused past the log; a store that was told of a commit its log does not hold stops; a rebuild forgets it, and a snapshot that drops every entry sets it to its cut. A file written before, with four elements, is read, and names no commit position."
	| var store var again bytes |
	store := self fill: self store count: 4.
	self assert: store commitPosition equals: 0.
	store recordEligibility: { 4. 1. 2. nil } committed: 3 by: #w.
	self should: [ store recordEligibility: { 4. 1. 2. nil } committed: 5 by: #w ] raise: TesseraStoreRefused.
	store recordEligibility: { 4. 1. 2. 2 } committed: 1 by: #w.
	again := self store.
	self assert: again commitPosition equals: 3.
	self assert: again eligibility equals: { 4. 1. 2. 2 }.
	again attach: #v.
	again truncateFrom: 4 by: #v.
	self assert: self store commitPosition equals: 3.
	disk replace: 'raft/eligible' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 3. 1. 2. 2 })).
	again := self store.
	self deny: again isStopped.
	self assert: again eligibility equals: { 3. 1. 2. 2 }.
	self assert: again commitPosition equals: 0.
	disk replace: 'raft/eligible' bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOfEligibility: { 3. 1. 2. 2 } committed: 4)).
	again := self store.
	self assert: again isStopped.
	again rebuild.
	self assert: self store commitPosition equals: 0.
	store := self fill: self store count: 4.
	store recordEligibility: { 4. 1. 2. 2 } committed: 4 by: #w.
	bytes := #[9 9].
	store installSnapshot: bytes home: 2 cut: 2 term: 3 sum: (TesseraFileStore checksumOf: bytes size: 16) by: #w.
	again := self store.
	self deny: again isStopped.
	self assert: again commitPosition equals: 2
]

{ #category : #tests }
TesseraFileStoreTest >> testARecordBehindTheBaseKeepsHowFarTheLogIsCommitted [
	"Found by the review of TM9's slice 9a1: a record of eligibility that names an entry before the base, as a world's hold leaves it, lowered the commit position to the base as the store was opened; and one that said more than the log holds was let pass. A store that has stopped answers no commit position. The record names one only where there is one, so that a journal that is no voter's keeps its file as it was."
	| store var again bytes |
	bytes := #[9 9].
	store := self fill: self store count: 6.
	store recordEligibility: { 2. 1. 1. nil } by: #w.
	self assert: (TesseraTce decode: (TesseraFileStore bodyOfRecord: (disk read: 'raft/eligible' from: 0 count: (disk sizeOf: 'raft/eligible')))) size equals: 4.
	store recordEligibility: { 2. 1. 1. nil } committed: 5 by: #w.
	store homes: #(2); putCheckpoint: bytes home: 2 cut: 3 by: #w; compactThrough: 3 by: #w.
	self assert: store base equals: 3.
	self assert: store commitPosition equals: 5.
	again := self store.
	self assert: again commitPosition equals: 5.
	self assert: (again eligibility at: 1) equals: 3.
	disk replace: 'raft/eligible' bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOfEligibility: { 2. 1. 1. nil } committed: 99)).
	again := self store.
	self assert: again isStopped.
	self should: [ again commitPosition ] raise: TesseraLogFault
]
