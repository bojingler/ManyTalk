"How a node keeps the backups of its group (TesseraBackupKeeper; TESSERA §6.4.3, §6.5.5; TM9's slice 9g2): over the files of a voter that goes on writing, with a stand-in for its loop and a clock that the tests set. The loop's side and the identity authority's are in TesseraLeasedNodeLoopTest, and nodes as processes in the crate's tessera_nodes."
Class {
	#name : #TesseraBackupKeeperTest,
	#superclass : #TestCase,
	#instVars : [ 'disk', 'store', 'port', 'keeper', 'events' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraBackupKeeperTest >> setUp [
	"Voter 2 of group 4, with a checkpoint of home 1 through entry 3; five entries, of which four are known to be committed; a backup every hour, two kept; the clock at two hours."
	self begin: TesseraMemoryDisk empty
]

{ #category : #running }
TesseraBackupKeeperTest >> begin: aDisk [
	disk := aDisk.
	store := TesseraFileStore node: 2 disk: disk quota: 10000000.
	store homes: #(1); attach: #w.
	self appendThrough: 3.
	self checkpointAt: 3.
	self appendThrough: 5.
	port := TesseraBackupPortStub new.
	port committed: 4.
	events := OrderedCollection new.
	self startAt: 7200000
]

{ #category : #helpers }
TesseraBackupKeeperTest >> startAt: someMillis [
	"The node's process starts, for the first time or again."
	self startAt: someMillis keeping: 2
]

{ #category : #helpers }
TesseraBackupKeeperTest >> startAt: someMillis keeping: aCount [
	keeper := TesseraClockedBackupKeeper disk: disk port: port node: 2 of: { 'shop' utf8Encoded. 1. 4. 1. 0 } homes: #().
	keeper every: 3600000 keeping: aCount telling: [ :event | events add: event ].
	keeper now: someMillis
]

{ #category : #helpers }
TesseraBackupKeeperTest >> appendThrough: anIndex [
	store lastIndex + 1 to: anIndex do: [ :i |
		store append: (TesseraLogEntry group: #[7 7] term: 1 index: i home: 1 type: #noOp payload: (ByteArray with: i)) by: #w ]
]

{ #category : #helpers }
TesseraBackupKeeperTest >> checkpointAt: anIndex [
	store putCheckpoint: (TesseraTce encode: { 71. 1. anIndex. 1. anIndex }) home: 1 cut: anIndex by: #w
]

{ #category : #helpers }
TesseraBackupKeeperTest >> commitThrough: anIndex at: someMillis [
	"The log goes on, and then the keeper looks."
	^ self commitThrough: anIndex at: someMillis ticks: someMillis
]

{ #category : #helpers }
TesseraBackupKeeperTest >> commitThrough: anIndex at: someMillis ticks: moreMillis [
	self appendThrough: anIndex + 1.
	port committed: anIndex.
	keeper now: someMillis; ticks: moreMillis.
	^ keeper step
]

{ #category : #helpers }
TesseraBackupKeeperTest >> names [
	^ ((disk list: 'backups') collect: [ :each | each key ]) asArray
]

{ #category : #helpers }
TesseraBackupKeeperTest >> name: anIndex [
	^ 'g4.n2.l1.' , (TesseraFileStore segmentNameOf: anIndex)
]

{ #category : #helpers }
TesseraBackupKeeperTest >> fileOf: anIndex [
	^ TesseraBackupFile on: disk at: 'backups/' , (self name: anIndex)
]

{ #category : #tests }
TesseraBackupKeeperTest >> testABackupIsMadeAndRegistered [
	"Through what the voter knows to be committed and no further, with the word of the node's machine, noted as registered."
	| file |
	self assert: keeper step.
	self assert: self names equals: { self name: 4 }.
	file := self fileOf: 4.
	self assert: file isRegistered.
	self assert: file madeAt equals: 7200000.
	self assert: file word equals: { #[1]. #[2] }.
	self assert: file backup entries size equals: 1.
	self assert: { file description deployment. file description lineage. file description group. file description suiteNumber. file description position } equals: { 'shop' utf8Encoded. 1. 4. 0. { 4. 1 } }.
	self assert: (port registered collect: [ :each | each digest ]) asArray equals: { file description digest }.
	self assert: events asArray equals: { { #registered. 'backups/g4.n2.l1.000000000004' } }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testTheNextOneIsDueAnIntervalLater [
	"Counted from when the last one was made, over a start of the process too; where the clock was set back before that time, at the next look. Where nothing was committed since, none is made, and the first that is makes one due."
	self assert: keeper step.
	self deny: (self commitThrough: 6 at: 7200000 + 59999).
	self assert: (self commitThrough: 6 at: 7200000 + 3540000).
	self assert: self names equals: { self name: 4 }.
	self startAt: 7200000 + 3599999.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	self assert: (self commitThrough: 6 at: 7200000 + 3660000).
	self assert: self names equals: { self name: 4. self name: 6 }.
	self commitThrough: 6 at: 7200000 + 9000000.
	self assert: self names equals: { self name: 4. self name: 6 }.
	self commitThrough: 7 at: 7200000 + 9060000.
	self assert: self names equals: { self name: 6. self name: 7 }.
	self startAt: 5000.
	self commitThrough: 9 at: 5000.
	self assert: self names equals: { self name: 7. self name: 9 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testTheClockIsSetBackWhileTheNodeRuns [
	"It stood in 2096 when the node started, and was set right a minute later: the looks go by another clock, and the backup of 2096 is taken for one of no known time."
	keeper now: 4000000000000.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	self commitThrough: 5 at: 1798700000000 ticks: 4000000060000.
	self assert: self names equals: { self name: 4. self name: 5 }.
	self commitThrough: 6 at: 1798700060000 ticks: 4000000120000.
	self assert: self names equals: { self name: 4. self name: 5 }.
	self commitThrough: 6 at: 1798703600000 ticks: 4000003660000.
	self assert: self names equals: { self name: 5. self name: 6 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testTheLastOnesAreKept [
	"Two, and the last one that is registered beside them where the authority has been out of reach since; what another node made, and another lineage, stays, and so does whatever an operator put beside mine under a name of their own."
	| others |
	others := { 'g4.n2.l1.000000000004.keep'. 'g4.n2.l1.000000000004.sha384'. 'g4.n2.l1.note'. 'g4.n2.l2.000000000001'. 'g4.n3.l1.000000000001'. 'notes' }.
	others do: [ :each | disk put: 'backups/' , each bytes: #[1] ].
	keeper step.
	port answer: #unreachable.
	2 to: 7 do: [ :hour | self commitThrough: 4 + hour at: hour * 3600000 + 7200000 ].
	self assert: self names equals: ({ self name: 4. self name: 10. self name: 11 } , others asArray sorted: [ :a :b | a <= b ]).
	port answer: #registered.
	self commitThrough: 12 at: 36000000.
	self assert: self names equals: ({ self name: 11. self name: 12 } , others asArray sorted: [ :a :b | a <= b ]).
	self assert: (self fileOf: 11) isRegistered.
	self assert: (self fileOf: 12) isRegistered.
	self assert: (events noneSatisfy: [ :each | each last includesSubstring: 'damaged' ])
]

{ #category : #tests }
TesseraBackupKeeperTest >> testWhatFailsIsSaidOnceAndTriedAgain [
	port answer: #unreachable.
	keeper step.
	self assert: events asArray equals: { { #noBackup. 'the backup backups/g4.n2.l1.000000000004 is not registered: the identity authority does not answer' } }.
	keeper now: 7200000 + 59999.
	self deny: keeper step.
	keeper now: 7200000 + 60000.
	self assert: keeper step.
	self assert: events size equals: 1.
	port answer: 'no group 4 in lineage 1'.
	keeper now: 7200000 + 120000.
	keeper step.
	self assert: events last last equals: 'the backup backups/g4.n2.l1.000000000004 is not registered: no group 4 in lineage 1'.
	port answer: #registered.
	keeper now: 7200000 + 180000.
	keeper step.
	self assert: events last equals: { #registered. 'backups/g4.n2.l1.000000000004' }.
	self assert: events size equals: 3.
	port word: nil.
	self commitThrough: 6 at: 7200000 + 3600000.
	self assert: events last equals: { #noBackup. 'this machine can say nothing of its backup now' }.
	port word: { #[1]. #[2] }.
	keeper now: 7200000 + 3660000.
	keeper step.
	port word: nil.
	self commitThrough: 7 at: 7200000 + 7260000.
	self assert: events size equals: 6.
	self assert: events last = { #noBackup. 'this machine can say nothing of its backup now' } description: 'said again after a backup was registered'
]

{ #category : #tests }
TesseraBackupKeeperTest >> testWhereNoneCanBeMade [
	"A home without a checkpoint; a machine that can sign nothing; a damaged log. Each is said, no file is left, and the backup is made once it can be."
	port word: nil.
	keeper step.
	self assert: events last last equals: 'this machine can say nothing of its backup now'.
	port word: { #[1]. #[2] }.
	store append: (TesseraLogEntry group: #[7 7] term: 1 index: 6 home: 2 type: #noOp payload: #[1]) by: #w.
	port committed: 6.
	keeper now: 7260000.
	keeper step.
	self assert: (events last last beginsWith: 'home 2 has no checkpoint yet').
	store append: (TesseraLogEntry group: #[7 7] term: 1 index: 7 home: 2 type: #noOp payload: #[1]) by: #w.
	port committed: 7.
	keeper now: 7320000.
	self assert: keeper step.
	self assert: events size equals: 2.
	store putCheckpoint: (TesseraTce encode: { 71. 2. 6. 1. 6 }) home: 2 cut: 6 by: #w.
	disk damage: 'raft/log/000000000001' at: 20.
	keeper now: 7380000.
	keeper step.
	self assert: (events last last includesSubstring: 'fails its checksum').
	self assert: self names isEmpty.
	self assert: events size equals: 3.
	disk damage: 'raft/log/000000000001' at: 20.
	keeper now: 7440000.
	keeper step.
	self assert: self names equals: { self name: 7 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testAProcessThatEndsAnywhereLeavesNothingForGood [
	"However far the making of a backup came, the next start makes one, registers it and leaves no other file."
	| var point var done |
	point := 0.
	done := false.
	[ done ] whileFalse: [
		self begin: TesseraEndingDisk empty.
		disk endBefore: point.
		keeper step.
		done := events last first == #registered.
		disk endBefore: nil.
		self startAt: 7260000.
		self commitThrough: 5 at: 7260000.
		keeper now: 7200000 + 3660000.
		keeper step.
		self assert: (self names allSatisfy: [ :each | (TesseraBackupFile on: disk at: 'backups/' , each) isRegistered ]) description: 'after ' , point printString , ' changes'.
		self assert: self names last equals: (self name: 5).
		point := point + 1 ].
	self assert: point > 5
]

{ #category : #tests }
TesseraBackupKeeperTest >> testABackupThatCameToItsEndStays [
	"The process ended after the last record and before the file that names what is being written was gone."
	keeper step.
	disk put: 'backups/g4.n2.l1.writing' bytes: (self name: 4) utf8Encoded.
	self startAt: 7260000.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	disk put: 'backups/g4.n2.l1.writing' bytes: '../raft/base' utf8Encoded.
	self startAt: 7320000.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	self assert: events size equals: 1
]

{ #category : #tests }
TesseraBackupKeeperTest >> testWhatAKilledWriteLeftGoes [
	"A process that ends while it replaces a small file leaves the one that was to take its place. The next look clears it away, and nothing that somebody else put there."
	disk put: 'backups/.g4.n2.l1.writing.replacing-671-61' bytes: #[].
	disk put: 'backups/.a-b.replacing-7-1' bytes: #[1].
	#('.mine' 'a.replacing-7-1' '.notes.replacing-the-disk.txt' '.notes.replacing-7-disk' '.notes-7-1' '.replacing-7-1' '.notes.replacing-7-1.txt' '.notes.replacing-7' 'notes.replacing-7-1' '.notes-of-the-fourth-of-7-1' '.notes.replacing-disk-7') do: [ :each |
		disk put: 'backups/' , each bytes: #[1] ].
	keeper step.
	self assert: (self names reject: [ :each | each beginsWith: 'g4.' ])
		equals: #('.mine' '.notes-7-1' '.notes-of-the-fourth-of-7-1' '.notes.replacing-7' '.notes.replacing-7-1.txt' '.notes.replacing-7-disk' '.notes.replacing-disk-7' '.notes.replacing-the-disk.txt' '.replacing-7-1' 'a.replacing-7-1' 'notes.replacing-7-1') asArray.
	self assert: self names size equals: 12
]

{ #category : #tests }
TesseraBackupKeeperTest >> testAHomeThatWasNeverUsedIsInTheBackup [
	"Home 2 was opened after the last checkpoint and has none; the node knows its configuration."
	| authority configuration |
	authority := TesseraTestDeployment authorityOf: 'shop' leaseMillis: 4000 homes: 2.
	configuration := TesseraNodeMain configurationFromFacts: (authority deploymentFactsOf: 1) index: 2 root: #TesseraStock classes: #(#TesseraStock).
	store append: (TesseraLogEntry group: #[7 7] term: 1 index: 6 home: 2 type: #noOp payload: (TesseraTce encode: TesseraHomeEntries noOp)) by: #w.
	port committed: 6.
	keeper := TesseraClockedBackupKeeper disk: disk port: port node: 2 of: { 'shop' utf8Encoded. 1. 4. 1. 0 } homes: { configuration }.
	keeper every: 3600000 keeping: 2 telling: [ :event | events add: event ].
	keeper now: 7200000.
	keeper step.
	self assert: (events collect: [ :each | each first ]) asArray equals: { #registered }.
	self assert: ((self fileOf: 6) backup description homes collect: [ :each | { each first. each at: 3 } ]) asArray equals: { { 1. 3 }. { 2. 6 } }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testAFullDiskIsLeftNoFuller [
	"The disk takes no more in the midst of a backup: what was written of it is gone, and the backups before it stay. It is tried again an hour later and not at each look, since a voter that writes in that moment stops."
	| full |
	keeper step.
	full := TesseraFullDisk over: disk.
	disk := full.
	self startAt: 7200000 + 3600000.
	full takesAfter: 2.
	self appendThrough: 7.
	port committed: 6.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	self assert: events last last equals: 'no space left'.
	full takesAfter: 100.
	keeper now: 7200000 + 7140000.
	self assert: keeper step.
	self assert: self names equals: { self name: 4 }.
	keeper now: 7200000 + 7200000.
	keeper step.
	self assert: self names equals: { self name: 4. self name: 6 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testADamagedFileIsSaidAndStays [
	"Beside the two that are kept: nobody deletes what may still hold something. The newest too, whose first record says nothing any more."
	keeper step.
	disk damage: 'backups/' , (self name: 4) at: 5.
	self commitThrough: 6 at: 7200000 + 3600000.
	self commitThrough: 7 at: 7200000 + 7200000.
	self commitThrough: 8 at: 7200000 + 10800000.
	self assert: self names equals: { self name: 4. self name: 7. self name: 8 }.
	self assert: (events anySatisfy: [ :each | each = { #noBackup. 'the backup backups/g4.n2.l1.000000000004 is damaged' } ])
]

{ #category : #tests }
TesseraBackupKeeperTest >> testOnlyWhatReadsWholeIsRegistered [
	"One is kept. The second backup lost its entries on the way to the device: it is told and not registered, and as the last good one is an interval old, another takes its place at once. A file under the right name that holds the backup of something else is told and left."
	| store2 var made |
	self startAt: 7200000 keeping: 1.
	keeper step.
	port answer: #unreachable.
	self commitThrough: 6 at: 10800000.
	self blank: 3 of: 'backups/' , (self name: 6).
	port answer: #registered.
	self startAt: 10860000 keeping: 1.
	keeper step.
	self assert: (events copyFrom: events size - 1 to: events size) asArray equals: {
		{ #noBackup. 'the backup backups/g4.n2.l1.000000000006 is damaged: the backup backups/g4.n2.l1.000000000006: its record 3 is damaged' }.
		{ #registered. 'backups/g4.n2.l1.000000000006' } }.
	self assert: self names equals: { self name: 6 }.
	self assert: (self fileOf: 6) backup entries size equals: 3.
	store2 := TesseraFileStore node: 2 disk: TesseraMemoryDisk empty quota: 10000000.
	store2 homes: #(1); attach: #w.
	1 to: 7 do: [ :i | store2 append: (TesseraLogEntry group: #[9 9 9] term: 1 index: i home: 1 type: #noOp payload: #[66]) by: #w ].
	store2 putCheckpoint: (TesseraTce encode: { 71. 1. 3. 1. 3 }) home: 1 cut: 3 by: #w.
	{ { 'another'. 1. 4. 0. 7 }. { 'shop'. 2. 4. 0. 7 }. { 'shop'. 1. 5. 0. 7 }. { 'shop'. 1. 4. 1. 7 }. { 'shop'. 1. 4. 0. 6 } } do: [ :its |
		made := TesseraBackup of: store2 through: its last deployment: its first utf8Encoded lineage: (its at: 2) group: (its at: 3) timeline: 1 suite: (its at: 4).
		(self fileOf: 7) write: made word: #[0] credential: #[0] madeAt: 10860000.
		self startAt: 10920000 keeping: 1.
		keeper step.
		self assert: events last equals: { #noBackup. 'the backup backups/g4.n2.l1.000000000007 is damaged: it is a backup of something else' } ].
	self assert: (port registered allSatisfy: [ :each | #(4 6) includes: each position first ]).
	self commitThrough: 8 at: 14460000.
	self assert: self names equals: { self name: 7. self name: 8 }.
	self assert: (self fileOf: 8) isRegistered
]

{ #category : #helpers }
TesseraBackupKeeperTest >> blank: aNumber of: aPath [
	"The device never got the bytes of the file's record aNumber: zeros stand where its body belongs."
	| bytes var offset size |
	bytes := disk bytesOf: aPath.
	offset := 0.
	aNumber - 1 timesRepeat: [ offset := offset + (TesseraFileStore lengthOf: (bytes copyFrom: offset + 1 to: offset + 12)) + TesseraFileStore overhead ].
	size := (TesseraFileStore lengthOf: (bytes copyFrom: offset + 1 to: offset + 12)) + TesseraFileStore overhead.
	disk put: aPath bytes: (TesseraByteWriter join: { bytes copyFrom: 1 to: offset + 12. ByteArray new: size - 12. bytes copyFrom: offset + size + 1 to: bytes size })
]

{ #category : #tests }
TesseraBackupKeeperTest >> testANoteCutShortIsMadeGood [
	"The note of the registration did not reach the device whole: the next one stands in its place, and the backup is one that is registered."
	keeper step.
	disk cut: 'backups/' , (self name: 4) by: 5.
	self startAt: 7260000.
	keeper step.
	self assert: events last equals: { #registered. 'backups/' , (self name: 4) }.
	self assert: (self fileOf: 4) isRegistered.
	self assert: (self fileOf: 4) backup entries size equals: 1.
	port answer: #unreachable.
	self commitThrough: 6 at: 14400000.
	self commitThrough: 7 at: 18000000.
	self commitThrough: 8 at: 21600000.
	self assert: self names equals: { self name: 4. self name: 7. self name: 8 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testOneFileThatCannotBeReadHoldsUpNothing [
	| unreadable |
	keeper step.
	unreadable := TesseraUnreadableDisk over: disk path: 'backups/' , (self name: 4).
	disk := unreadable.
	self startAt: 7260000.
	keeper step.
	6 to: 8 do: [ :i | self commitThrough: i at: i * 3600000 ].
	self assert: self names equals: { self name: 4. self name: 7. self name: 8 }.
	self assert: (events count: [ :each | each last includesSubstring: 'cannot read backups/' , (self name: 4) ]) > 0.
	self assert: (self fileOf: 8) isRegistered
]

{ #category : #tests }
TesseraBackupKeeperTest >> testAVoterThatHearsNoLeaderMakesNone [
	"It is cut off from its group, or its process has just started: it does not know how far the log is committed, and says so."
	port leader: nil.
	keeper step.
	self assert: self names isEmpty.
	self assert: events asArray equals: { { #noBackup. 'this node hears no leader of its group' } }.
	port leader: 3.
	keeper now: 7260000.
	keeper step.
	self assert: self names equals: { self name: 4 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testALogThatNamesNoHomesIsNotBackedUp [
	"A base record as versions 0.10 and 0.11 wrote it, and one home's checkpoint is gone: the backup would hold the other home alone, and nobody would know."
	store homes: #(1 2).
	store append: (TesseraLogEntry group: #[7 7] term: 1 index: 6 home: 2 type: #noOp payload: #[2]) by: #w.
	self checkpointAt: 6.
	store putCheckpoint: (TesseraTce encode: { 71. 2. 6. 1. 6 }) home: 2 cut: 6 by: #w.
	store compactThrough: 6 by: #w.
	self appendThrough: 8.
	disk put: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOfBase: 6 term: 1 replacing: false homes: nil)).
	disk delete: (store checkpointPathOf: 2).
	port committed: 8.
	keeper step.
	self assert: self names isEmpty.
	self assert: events last last equals: 'an earlier version shortened the log and did not record which homes it held'
]

{ #category : #tests }
TesseraBackupKeeperTest >> testHowFarTheLogIsCommittedIsAskedBeforeItIsRead [
	"The rule against entries that no majority had (the class comment): no read of the log comes before the last such question."
	| calls |
	calls := OrderedCollection new.
	port telling: [ :what | calls add: what ].
	disk := TesseraToldDisk over: disk telling: [ :path | (path beginsWith: 'raft') ifTrue: [ calls add: #read ] ].
	self startAt: 7200000.
	keeper step.
	self assert: (calls indexOf: #read) > 0.
	self deny: ((calls copyFrom: (calls indexOf: #read) to: calls size) includes: #committed).
	self assert: (calls includes: #committed).
	self assert: self names equals: { self name: 4 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testItEndsWithTheLoop [
	port gone: true.
	TesseraBackupKeeper run: port from: (TesseraBackupKeeper begin: 0) rounds: [ :state | self assert: false ] telling: [ :event | nil ].
	self assert: self names isEmpty
]

{ #category : #tests }
TesseraBackupKeeperTest >> testARoundGoesOnWhereTheLastOneLeftOff [
	"Each round of a node runs in a Task of its own, with a keeper of its own: when the next look is due, until when nothing is made, what was said, and which files were read and found good or damaged go from one to the next."
	| first given rounds |
	port word: nil.
	keeper step.
	first := keeper state.
	self assert: first equals: { 7260000. 0. { 'this machine can say nothing of its backup now' }. #() asArray. #() asArray }.
	self startAt: 7259999.
	keeper state: first.
	self deny: keeper step.
	keeper now: 7260000.
	self assert: keeper step.
	self assert: events size equals: 1.
	port word: { #[1]. #[2] }.
	keeper now: 7320000.
	keeper step.
	self assert: (keeper state at: 4) asArray equals: { self name: 4 }.
	given := OrderedCollection new.
	rounds := OrderedCollection with: { 0. 7. #(). #(). #() } asReadOnlyCopy with: first.
	TesseraBackupKeeper
		run: port
		from: (TesseraBackupKeeper begin: 0)
		rounds: [ :last | | next |
			given add: last.
			next := rounds removeFirst.
			rounds isEmpty ifTrue: [ port gone: true ].
			Task execute: [ next ] ]
		telling: [ :event | self assert: false ].
	self assert: (given collect: [ :each | each at: 2 ]) asArray equals: { 0. 7 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testARoundThatRunsOutOfMemoryIsTold [
	"It ends its Task, which can say nothing any more. Whoever started it says so, once, and tries again an hour later."
	| before state again |
	before := SystemClock monotonicMillis.
	state := TesseraBackupKeeper after: (Task execute: [ (ByteArray new: 1099511627776) size ]) from: { 0. 0. #('a reason'). #('good'). #('damaged') } telling: [ :event | events add: event ].
	self assert: events asArray equals: { { #noBackup. 'the making of it ended on ResourceExhausted' } }.
	self assert: state first - before >= TesseraBackupKeeper restMillis.
	self assert: (state at: 3) asArray equals: { 'a reason'. 'the making of it ended on ResourceExhausted' }.
	self assert: { (state at: 4) first. (state at: 5) first } equals: { 'good'. 'damaged' }.
	again := TesseraBackupKeeper after: (Task execute: [ (ByteArray new: 1099511627776) size ]) from: state telling: [ :event | events add: event ].
	self assert: events size equals: 1.
	self assert: (again at: 3) size equals: 2
]

{ #category : #tests }
TesseraBackupKeeperTest >> testANodeIsToldHowOften [
	"Ten minutes at least lie between two backups, except for a test: the authority keeps a line for each."
	| main |
	main := TesseraNodeMain node: 1 peerPorts: #(1 2 3) clientPorts: #(4 5 6) authorityPort: 7.
	#(#(599 1) #(0 1) #(600 0) #(600 1.5)) do: [ :each | self should: [ main backsUpEvery: each first keeping: each last ] raise: Error ].
	main backsUpEvery: 600 keeping: 1.
	main backsUpEvery: 2 keeping: 1 testing: true
]
