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
	keeper := TesseraClockedBackupKeeper disk: disk port: port node: 2 of: { 'shop' utf8Encoded. 1. 4. 1. 0 }.
	keeper every: 3600000 keeping: 2 telling: [ :event | events add: event ].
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
	self appendThrough: anIndex + 1.
	port committed: anIndex.
	keeper now: someMillis.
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
	"Counted from when the last one was made, over a start of the process too; where the clock was set back before that time, at once. Where nothing was committed since, none is made, and the first that is makes one due."
	keeper step.
	self deny: (self commitThrough: 6 at: 7200000 + 3599999).
	self startAt: 7200000 + 3599999.
	keeper step.
	self assert: self names equals: { self name: 4 }.
	self assert: (self commitThrough: 6 at: 7200000 + 3600000 + 60000).
	self assert: self names equals: { self name: 4. self name: 6 }.
	self assert: (self commitThrough: 6 at: 7200000 + 9000000).
	self assert: self names equals: { self name: 4. self name: 6 }.
	self deny: (self commitThrough: 7 at: 7200000 + 9059999).
	self assert: (self commitThrough: 7 at: 7200000 + 9060000).
	self assert: self names equals: { self name: 6. self name: 7 }.
	self startAt: 5000.
	self commitThrough: 9 at: 5000.
	self assert: self names equals: { self name: 7. self name: 9 }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testTheLastOnesAreKept [
	"Two, and the last one that is registered beside them where the authority has been out of reach since; what another node made, and another lineage, stays."
	disk put: 'backups/g4.n3.l1.000000000001' bytes: #[1].
	disk put: 'backups/g4.n2.l2.000000000001' bytes: #[1].
	disk put: 'backups/notes' bytes: #[1].
	keeper step.
	port answer: #unreachable.
	2 to: 7 do: [ :hour | self commitThrough: 4 + hour at: hour * 3600000 + 7200000 ].
	self assert: self names equals: { self name: 4. self name: 10. self name: 11. 'g4.n2.l2.000000000001'. 'g4.n3.l1.000000000001'. 'notes' }.
	port answer: #registered.
	self commitThrough: 12 at: 36000000.
	self assert: self names equals: { self name: 11. self name: 12. 'g4.n2.l2.000000000001'. 'g4.n3.l1.000000000001'. 'notes' }.
	self assert: (self fileOf: 11) isRegistered.
	self assert: (self fileOf: 12) isRegistered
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
TesseraBackupKeeperTest >> testAFullDiskIsLeftNoFuller [
	"The disk takes no more in the midst of a backup: what was written of it is gone, and the backups before it stay."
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
	self assert: events last last equals: 'no space left'
]

{ #category : #tests }
TesseraBackupKeeperTest >> testADamagedFileIsSaidAndStays [
	"Beside the two that are kept: nobody deletes what may still hold something."
	keeper step.
	self commitThrough: 6 at: 7200000 + 3600000.
	disk damage: 'backups/' , (self name: 4) at: 5.
	self commitThrough: 7 at: 7200000 + 7200000.
	self commitThrough: 8 at: 7200000 + 10800000.
	self assert: self names equals: { self name: 4. self name: 7. self name: 8 }.
	self assert: (events anySatisfy: [ :each | each = { #noBackup. 'the backup g4.n2.l1.000000000004 is damaged' } ])
]

{ #category : #tests }
TesseraBackupKeeperTest >> testItEndsWithTheLoop [
	port gone: true.
	TesseraBackupKeeper run: port rounds: [ :state | self assert: false ] telling: [ :event | nil ].
	self assert: self names isEmpty
]

{ #category : #tests }
TesseraBackupKeeperTest >> testARoundGoesOnWhereTheLastOneLeftOff [
	"Each round of a node runs in a Task of its own, with a keeper of its own: when the next is due and what was said go from one to the next."
	| first state rounds |
	port word: nil.
	keeper step.
	first := keeper state.
	self assert: first equals: { 7260000. { 'this machine can say nothing of its backup now' } }.
	self startAt: 7259999.
	keeper state: first.
	self deny: keeper step.
	keeper now: 7260000.
	self assert: keeper step.
	self assert: events size equals: 1.
	state := OrderedCollection new.
	rounds := OrderedCollection with: { 0. #() } asReadOnlyCopy with: first.
	TesseraBackupKeeper
		run: port
		rounds: [ :last | | next |
			state add: last.
			next := rounds removeFirst.
			rounds isEmpty ifTrue: [ port gone: true ].
			Task execute: [ next ] ]
		telling: [ :event | self assert: false ].
	self assert: state asArray equals: { { 0. #() }. { 0. #() } }
]

{ #category : #tests }
TesseraBackupKeeperTest >> testARoundThatRunsOutOfMemoryIsTold [
	"It ends its Task, which can say nothing any more. Whoever started it says so, once, and tries again an hour later."
	| before state again |
	before := SystemClock wallMillis.
	state := TesseraBackupKeeper after: (Task execute: [ (ByteArray new: 1099511627776) size ]) from: { 0. #('a reason') } telling: [ :event | events add: event ].
	self assert: events asArray equals: { { #noBackup. 'the making of it ended on ResourceExhausted' } }.
	self assert: state first - before >= TesseraBackupKeeper exhaustedMillis.
	self assert: state last asArray equals: { 'a reason'. 'the making of it ended on ResourceExhausted' }.
	again := TesseraBackupKeeper after: (Task execute: [ (ByteArray new: 1099511627776) size ]) from: state telling: [ :event | events add: event ].
	self assert: events size equals: 1.
	self assert: again last size equals: 2
]
