"A node's store begins from a backup (TesseraRestoredStore; TESSERA §6.4.3, step 3; TM9's slice 9g3): TesseraBackupTest's group of two homes, its backup in a file on the machine's disk, and the real authority, which registered it, fenced lineage 1 for lineage 2 and tells its facts through the wire. What a node must never do is begin empty where its group did not."
Class {
	#name : #TesseraRestoredStoreTest,
	#superclass : #TesseraBackupTest,
	#instVars : [ 'disk', 'made', 'asked' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraRestoredStoreTest class >> testSelectors [
	"My own; TesseraBackupTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #running }
TesseraRestoredStoreTest >> setUp [
	super setUp.
	made := self backup.
	disk := TesseraMemoryDisk empty.
	asked := 0.
	self write: made at: 'backups/mine'.
	self register: made.
	self goOn.
	self tell: #reserveLineageFor:groups:caller:key: with: { 1. { { 2. { 'node-4' utf8Encoded }. made description digest } }. 'operator' utf8Encoded. #[1] }.
	self tell: #fenceLineage:caller:key: with: { 1. 'operator' utf8Encoded. #[2] }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	self sayWhatBecameOfThem
]

{ #category : #running }
TesseraRestoredStoreTest >> sayWhatBecameOfThem [
	self sayWhatIsLost
]

{ #category : #running }
TesseraRestoredStoreTest >> goOn [
	"What the old group does between its backup and its end: nothing here."
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> write: aBackup at: aPath [
	(TesseraBackupFile on: disk at: aPath) write: aBackup word: #[1] credential: #[2] madeAt: 0
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> register: aBackup [
	self registerDescription: aBackup description
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> registerDescription: aDescription [
	| credential |
	credential := TesseraOpenSuite open
		signRecord: (TesseraTrustRecords machineCredentialSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: 1 epoch: 1 machine: 'node-1' utf8Encoded roles: { TesseraTrustRecords replicaOfGroup: 1 } publicKey: 'node-1' utf8Encoded)
		key: TesseraTrustSuite issuerKeyName.
	self tell: #registerBackup:statement:credential: with: {
		aDescription bytes.
		aDescription wordBy: (TesseraCredential fromSigned: credential) key: 'node-1' epoch: 1 suite: TesseraOpenSuite open.
		credential }
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> facts [
	"What the authority tells, as it comes through the wire."
	^ (TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: (self tell: #lineageFactsOf: with: { 1 }))) at: 2
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> trust [
	^ TesseraTrustOfALineage lineage: 2 credential: (self tell: #credentialBytes with: #()) floor: (self tell: #floorBytes with: #())
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> configurationsFrom: someFacts [
	^ ((1 to: 2) collect: [ :i | TesseraNodeMain configurationFromFacts: someFacts index: i root: #TesseraShopFixture classes: #(#TesseraShopFixture #TesseraItemFixture) ]) asArray
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> storeOnDisk [
	^ TesseraNodeMain storeOf: 1 homes: #(1 2) on: disk lineage: 2
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> begin: aStore from: aPathOrNil [
	"As TesseraNodeMain has it done, the authority asked as machine node-4."
	^ self begin: aStore from: aPathOrNil hearing: [ :answer | answer ]
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> begin: aStore from: aPathOrNil hearing: aBlock [
	"aBlock makes another answer of the authority's."
	^ self begin: aStore from: aPathOrNil asking: [ :step :argument |
		asked := asked + 1.
		self assert: step equals: #confirm.
		aBlock value: (self tell: #confirmBackupTo:in:storage: with: { 'node-4' utf8Encoded. argument first. argument last }) ]
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> begin: aStore from: aPathOrNil told: anAnswer [
	"Whatever the storage, the authority answered so."
	^ self begin: aStore from: aPathOrNil asking: [ :step :argument | anAnswer ]
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> begin: aStore from: aPathOrNil asking: aBlock [
	| facts |
	facts := self facts.
	^ (TesseraRestoredStore store: aStore facts: facts trust: self trust)
		beginFrom: (aPathOrNil ifNotNil: [ :path | TesseraBackupFile on: disk at: path ])
		homes: (self configurationsFrom: facts)
		asking: aBlock
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraTrustRefused, TesseraStoreRefused, TesseraAuthorityRefused, TesseraLogFault do: [ :e | e return: e messageText ]
]

{ #category : #fixtures }
TesseraRestoredStoreTest >> assertStateOf: aHome in: aStore [
	"The store's copy of aHome is what a replica of the whole old log holds, each receipt byte for byte as the old group answered it. The one thing that is new is the first effect ID, of the home's next allocation incarnation."
	| old new |
	old := TesseraTce decode: (self stateOf: aHome).
	new := TesseraTce decode: (aStore checkpointBytesOf: aHome).
	self assert: new size equals: old size.
	1 to: old size do: [ :i | i = 9 ifFalse: [
		self assert: (TesseraTce encode: (new at: i)) = (TesseraTce encode: (old at: i)) description: 'home ' , aHome printString , ', field ' , i printString ] ].
	self assert: (new at: 9) equals: ((self tell: #rangesOf: with: { aHome }) at: 2) first
]

{ #category : #tests }
TesseraRestoredStoreTest >> testTheFactsMakeTheConfigurationsOfTheLineage [
	"The present allocation incarnation of each home with its own reservations, and a log of another name than the old group's."
	| var facts its |
	self tell: #abandonIncarnationOf: with: { 2 }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	facts := self facts.
	self assert: (TesseraNodeMain homesNamedIn: facts) equals: 2.
	self assert: (TesseraNodeMain homesNamedIn: ((facts copyFrom: 1 to: 11) , { #(). facts last }) asArray) equals: 1.
	self assert: { facts at: 8. facts at: 9. (facts at: 10) asArray } equals: { 2. 2. { 'node-4' utf8Encoded } }.
	its := self configurationsFrom: facts.
	self assert: (its collect: [ :each | { each home. each lineage. each incarnation. each group } ]) asArray equals: { { 1. 2. 2. 'group deployment-1.l2' utf8Encoded }. { 2. 2. 3. 'group deployment-1.l2' utf8Encoded } }.
	self assert: (its collect: [ :each | { each lowSerial. each highSerial } ]) asArray equals: (#(1 2) collect: [ :home | ((self tell: #rangesOf: with: { home }) at: 1) asArray ]) asArray.
	self assert: (its allSatisfy: [ :each | each lowSerial > (configurations at: each home) highSerial ]).
	facts := self facts asArray copyFrom: 1 to: 11.
	self assert: (TesseraNodeMain configurationFromFacts: facts root: #TesseraShopFixture classes: #()) lineage equals: 1.
	self assert: (TesseraNodeMain groupNameFrom: facts) equals: 'group deployment-1' utf8Encoded
]

{ #category : #tests }
TesseraRestoredStoreTest >> testFactsOfAnotherLineageAreNone [
	"A machine that served in lineage 1 and enrolled for lineage 2 still has the facts of the first in its directory, and the other way round a machine of lineage 1 believes none of the second."
	| given trust later |
	given := (TesseraTestDeployment authorityOf: 'tessera-node' leaseMillis: 4000 homes: 1) lineageFactsOf: 1.
	trust := TesseraTestDeployment trustOf: 'node-1' deployment: 'tessera-node'.
	self assert: (TesseraTce encode: given last) equals: (TesseraTce encode: { 1. { 2. 3 }. { 1 }. nil }).
	self assert: (TesseraNodeMain facts: given judgedBy: trust) size equals: 13.
	later := (given copyFrom: 1 to: 12) asArray , { { 2. { 3 }. { 2 }. nil } }.
	self assert: ((self refusalOf: [ TesseraNodeMain facts: later judgedBy: trust ]) beginsWith: 'the facts are of lineage 2').
	disk replace: TesseraNodeMain factsPath bytes: (TesseraFileStore recordOf: (TesseraAuthorityWire factsBytes: later)).
	self assert: (TesseraNodeMain cachedFactsIn: disk standingFor: trust) isNil
]

{ #category : #tests }
TesseraRestoredStoreTest >> testALineageOfSeveralGroupsHasNoFacts [
	"A node runs the one group of its deployment."
	| descriptions |
	super setUp.
	descriptions := #(1 2) collect: [ :home |
		TesseraBackupRecord suite: 0 profile: 'MT' deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { home. 1. 5. 5. ByteArray new: 48 } } entriesDigest: (ByteArray new: 48) ].
	descriptions do: [ :each | self registerDescription: each ].
	self tell: #reserveLineageFor:groups:caller:key: with: { 1. { { 2. { 'node-4' utf8Encoded }. descriptions first digest }. { 3. { 'node-5' utf8Encoded }. descriptions last digest } }. 'operator' utf8Encoded. #[1] }.
	self tell: #fenceLineage:caller:key: with: { 1. 'operator' utf8Encoded. #[2] }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	self assert: ((self refusalOf: [ self facts ]) beginsWith: 'lineage 2 has 2 groups')
]

{ #category : #tests }
TesseraRestoredStoreTest >> testAnEmptyStoreTakesTheBackupOnce [
	"Its log begins after the backup's position, and its homes, from the store's copies, hold what the old group's did there. Started again it is left alone, whatever file it is told, and nobody is asked."
	| store again |
	store := self storeOnDisk.
	self assert: (self begin: store from: 'backups/mine').
	self assert: { store base. store lastIndex. store termAt: store base } equals: { self last. self last. self term }.
	#(1 2) do: [ :home | self assertStateOf: home in: store ].
	again := self storeOnDisk.
	{ 'backups/mine'. 'backups/none'. nil } do: [ :path | self deny: (self begin: again from: path) ].
	self assert: asked equals: 1.
	self assert: (disk list: 'raft') isEmpty description: 'the directory of the first lineage is not touched'
]

{ #category : #tests }
TesseraRestoredStoreTest >> testItNeverBeginsEmpty [
	"Without the file, without a file at the place told, with half of it, with that of another backup; with a store that has stopped; and where the authority does not say that this machine may. The store is as empty as before, and takes the right one then."
	| store later bytes |
	store := self storeOnDisk.
	self assert: ((self refusalOf: [ self begin: store from: nil ]) endsWith: 'the node was not told where its file is (beginningFrom:)').
	self assert: ((self refusalOf: [ self begin: store from: 'backups/none' ]) endsWith: 'there is no such file').
	disk put: 'backups/other' bytes: #[1 2 3].
	self assert: ((self refusalOf: [ self begin: store from: 'backups/other' ]) endsWith: 'its first record is not that of a backup').
	bytes := disk bytesOf: 'backups/mine'.
	disk put: 'backups/half' bytes: (bytes copyFrom: 1 to: bytes size - 1).
	self assert: ((self refusalOf: [ self begin: store from: 'backups/half' ]) endsWith: 'it is not whole').
	self stock: 1 at: 1 token: 'later'.
	later := self backup.
	self write: later at: 'backups/later'.
	self assert: ((self refusalOf: [ self begin: store from: 'backups/later' ]) beginsWith: 'the file backups/later is the backup ').
	self assert: asked equals: 0.
	self assert: (self refusalOf: [ self begin: store from: 'backups/mine' hearing: [ :answer | TesseraAuthorityRefused new signal: 'no such place in lineage 2' ] ]) equals: 'no such place in lineage 2'.
	self assert: ((self refusalOf: [ self begin: store from: 'backups/mine' hearing: [ :answer | { answer last. answer last } ] ]) beginsWith: 'no statement of type 15').
	self assert: { store base. store lastIndex. store checkpointHomes size } equals: { 0. 0. 0 }.
	self assert: (self begin: self storeOnDisk from: 'backups/mine')
]

{ #category : #tests }
TesseraRestoredStoreTest >> testAStoreThatStoppedOrIsRebuiltIsLeftAlone [
	"One that has stopped is said by the node's loop, which runs on, as in the first lineage; nothing is put into it. One that the voter's peers rebuild has an empty log, and no backup belongs there: its process starts again before the first entry has come."
	| var store |
	store := self storeOnDisk.
	store stopWith: 'damaged'.
	self deny: (self begin: store from: 'backups/mine').
	self assert: { asked. store lastIndex. store checkpointHomes size } equals: { 0. 0. 0 }.
	self begin: self storeOnDisk from: 'backups/mine'.
	store := self storeOnDisk.
	store stopWith: 'damaged'.
	store rebuild.
	store := self storeOnDisk.
	self assert: { store isStopped. store isRestoring. store lastIndex } equals: { false. true. 0 }.
	{ nil. 'backups/mine' } do: [ :path | self deny: (self begin: self storeOnDisk from: path) ].
	self assert: asked equals: 1
]

{ #category : #tests }
TesseraRestoredStoreTest >> testTheConfirmationIsAskedForLast [
	"It is given to one storage once, and the group begins from nothing else after it. A node that was not told of a home of the backup asks for none."
	| facts restored |
	facts := self facts.
	restored := TesseraRestoredStore store: self storeOnDisk facts: facts trust: self trust.
	self assert: ((self refusalOf: [ restored
		beginFrom: (TesseraBackupFile on: disk at: 'backups/mine')
		homes: { (self configurationsFrom: facts) first }
		asking: [ :step :argument | asked := asked + 1 ] ]) endsWith: 'home 2 of the backup has no configuration here').
	self assert: asked equals: 0
]

{ #category : #tests }
TesseraRestoredStoreTest >> testAStorageIsShownToAnAuthorityThatRestoresNoMore [
	"The lineage is in service, and the authority's process is an ordinary one again: a machine that shows its storage has the statement of the fences, which a home added later needs."
	| store shown |
	store := self storeOnDisk.
	self begin: store from: 'backups/mine'.
	shown := [ self tell: #showStorage:of:in: with: { store storageId. 'node-4' utf8Encoded. 2 } ].
	shown value.
	self tell: #declareBaselineOf:accepting:caller:key: with: { 2. #(). 'operator' utf8Encoded. #[9] }.
	self tell: #restores: with: { TesseraProfile restoreActivation }.
	self assert: (TesseraStatement fromSigned: shown value) body last equals: 1.
	self assert: (self refusalOf: [ self begin: (TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 1000000) from: 'backups/mine' ]) notNil
]

{ #category : #tests }
TesseraRestoredStoreTest >> testAnotherStorageOfTheSamePlaceIsRefused [
	"The machine lost its disk after the authority had confirmed the backup to it: what its voter promised meanwhile is gone, and it does not begin again."
	self begin: self storeOnDisk from: 'backups/mine'.
	disk := TesseraMemoryDisk empty.
	self write: made at: 'backups/mine'.
	self assert: (self refusalOf: [ self begin: self storeOnDisk from: 'backups/mine' ]) equals: 'that place has its backup on another storage'
]

{ #category : #tests }
TesseraRestoredStoreTest >> testAProcessThatEndsAnywhereGoesOn [
	"Before each change of the disk that the beginning makes, in turn: the next start brings it to its end, on the same storage, or finds it there."
	| bytes answer var point var done |
	bytes := disk bytesOf: 'backups/mine'.
	answer := self tell: #confirmBackupTo:in:storage: with: { 'node-4' utf8Encoded. 2. ByteArray new: 16 }.
	point := 0.
	done := false.
	[ done ] whileFalse: [ | storage again |
		disk := TesseraEndingDisk empty.
		disk put: 'backups/mine' bytes: bytes.
		storage := self storeOnDisk storageId.
		disk endBefore: point.
		done := [ self begin: self storeOnDisk from: 'backups/mine' told: answer. true ] on: Error do: [ :e | e return: false ].
		disk endBefore: nil.
		again := self storeOnDisk.
		self deny: again isStopped description: 'after ' , point printString , ' changes: ' , (again fault ifNil: [ '' ]).
		self begin: again from: 'backups/mine' told: answer.
		self assert: { again storageId. again base. again lastIndex. again checkpointHomes asArray } equals: { storage. self last. self last. { 1. 2 } }.
		self assertStateOf: 2 in: again.
		point := point + 1 ].
	self assert: point > 3
]
