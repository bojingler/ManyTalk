"The backup of a group (TesseraBackup; TESSERA §6.4.3, step 3; §6.5.5; TM9's slice 9b): two real homes over one log, whose entries and checkpoints a voter's store holds; the backup made from it, compared with its description, replayed to its end and put into the store of a new voter, on the word of the real authority, told to restore."
Class {
	#name : #TesseraBackupTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'log', 'homes', 'configurations', 'session', 'copies', 'timeline' ],
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #running }
TesseraBackupTest >> setUp [
	super setUp.
	timeline := 1.
	self prepare
]

{ #category : #running }
TesseraBackupTest >> prepare [
	"Homes 1 and 2 of one group, each with a request, then a checkpoint of each at another cut, then two more requests at each."
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-1' utf8Encoded ])) reference.
	self tell: #restores: with: { true }.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #() }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	configurations := (#(1 2) collect: [ :home | | ranges |
		ranges := self tell: #rangesOf: with: { home }.
		TesseraHomeConfiguration
			home: home
			timeline: timeline
			group: 'group-1' utf8Encoded
			root: #TesseraShopFixture
			classes: #(#TesseraShopFixture #TesseraItemFixture)
			serials: ranges first
			effects: ranges last
			manifest: (TesseraSha384 digestOf: 'deployment-1' utf8Encoded)
			credential: (self tell: #credentialBytes with: #())
			floor: (self tell: #floorBytes with: #()) ]) asArray.
	homes := (configurations collect: [ :each | TesseraHome spawnWith: each log: log ]) asArray.
	homes do: [ :each | (each request: #open) observation value ].
	session := self tell: #issueSessionTo: with: { 'alice' utf8Encoded }.
	self stock: 5 at: 1 token: 'a'.
	copies := { self checkpointOf: 1 }.
	self stock: 6 at: 2 token: 'a'.
	copies := copies , { self checkpointOf: 2 }.
	#(1 2) do: [ :home | #('b' 'c') do: [ :token | self stock: 3 at: home token: token ] ]
]

{ #category : #fixtures }
TesseraBackupTest >> tell: aSelector with: someArguments [
	^ (authority request: aSelector withArguments: (self shared: someArguments)) observation value
]

{ #category : #fixtures }
TesseraBackupTest >> sayWhatIsLost [
	"No old voter of lineage 1 is kept, without which no new machine begins."
	#('node-1' 'node-2' 'node-3') do: [ :each | self tell: #keep:of:in:as:digest:caller:key: with: { each utf8Encoded. 1. 1. 0. nil. 'operator' utf8Encoded. each utf8Encoded } ]
]

{ #category : #fixtures }
TesseraBackupTest >> shared: aStructure [
	"aStructure read-only at every level, as it has to be to cross to an actor."
	^ aStructure isArray ifTrue: [ (aStructure collect: [ :each | self shared: each ]) asArray asReadOnlyCopy ] ifFalse: [ aStructure ]
]

{ #category : #fixtures }
TesseraBackupTest >> stock: aCount at: aHome token: aToken [
	| statement root |
	statement := TesseraStatement fromSigned: session.
	root := ((homes at: aHome) request: #rootReference) observation value.
	self assert: ((homes at: aHome) request: #submit: with: (TesseraAttempt
		key: (TesseraTce encode: (TesseraRecords keyTimeline: timeline home: aHome caller: 'alice' utf8Encoded session: statement body first token: aToken utf8Encoded))
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: root operation: (TesseraRecords sendOperation: #stock:count:) arguments: { 'widget'. aCount } preconditions: #() declared: (TesseraRecords declared: #())))
		statement: session
		attempt: 1)) observation value isCommitted
]

{ #category : #fixtures }
TesseraBackupTest >> checkpointOf: aHome [
	"{ home. cut. content } of a replica that applied all that is committed."
	| bytes |
	bytes := self stateOf: aHome.
	^ { aHome. (TesseraTce decode: bytes) at: 3. bytes }
]

{ #category : #fixtures }
TesseraBackupTest >> stateOf: aHome [
	"What a replica that replays the whole log holds, as its checkpoint's bytes."
	| replica |
	replica := TesseraHome spawnWith: (configurations at: aHome) log: log.
	(replica request: #recover) observation value.
	^ (replica request: #checkpointBytes) observation value
]

{ #category : #fixtures }
TesseraBackupTest >> last [
	^ (log request: #committedIndex) observation value
]

{ #category : #fixtures }
TesseraBackupTest >> term [
	"The last entry's; the one-replica log begins another term with each home that leads on it."
	^ ((log request: #entriesFrom: with: 1) observation value last) term
]

{ #category : #fixtures }
TesseraBackupTest >> voterOn: aStore with: someCopies [
	"aStore as a voter's that holds the whole log and someCopies."
	aStore homes: #(1 2).
	aStore attach: 1.
	(log request: #entriesFrom: with: 1) observation value do: [ :each | aStore append: each by: 1 ].
	someCopies do: [ :each | aStore putCheckpoint: each last home: each first cut: (each at: 2) by: 1 ].
	^ aStore
]

{ #category : #fixtures }
TesseraBackupTest >> newStore [
	^ TesseraFileStore node: 4 disk: TesseraMemoryDisk empty quota: 10000000
]

{ #category : #fixtures }
TesseraBackupTest >> backupOf: aStore [
	^ TesseraBackup of: aStore through: self last deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0
]

{ #category : #fixtures }
TesseraBackupTest >> backup [
	^ self backupOf: (self voterOn: self newStore with: copies)
]

{ #category : #fixtures }
TesseraBackupTest >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraTrustRefused, TesseraStoreRefused do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraBackupTest >> testABackupHoldsTheGroupThroughItsPosition [
	"The copies as they were cut and the entries from the least cut on: replayed, each home is what a replica of the whole log is."
	| backup ends |
	backup := self backup.
	self assert: backup description base first equals: ((copies at: 1) at: 2).
	self assert: backup description position equals: { self last. self term }.
	self assert: (backup description homes collect: [ :each | { each first. each at: 2. each at: 3 } ]) asArray equals: (copies collect: [ :each | { each first. 1. each at: 2 } ]) asArray.
	self assert: backup entries size equals: self last - backup description base first.
	self assert: (TesseraBackup with: (TesseraBackupRecord fromBytes: backup description bytes) copies: backup copies entries: backup entries) description equals: backup description.
	ends := backup copiesAtMyEndFor: configurations.
	#(1 2) do: [ :home | self assert: (ends at: home) last = (self stateOf: home) description: 'home ' , home printString ].
	self assert: (ends collect: [ :each | each at: 2 ]) asArray equals: { self last. self last }
]

{ #category : #tests }
TesseraBackupTest >> testBackupsOfTwoVotersEndAlike [
	"Whatever a voter dropped of its log and whenever its checkpoints were cut: another backup by its bytes, and the same state at its end."
	| one other later |
	later := #(1 2) collect: [ :home | self checkpointOf: home ].
	self stock: 1 at: 2 token: 'd'.
	one := self backup.
	other := self backupOf: ((self voterOn: (TesseraMemoryStore node: 2 quota: 10000000) with: later) compactThrough: (later first at: 2) by: 1; yourself).
	self assert: other description digest ~= one description digest.
	self assert: other entries size equals: 1.
	self assert: ((one copiesAtMyEndFor: configurations) collect: [ :each | each last ]) asArray equals: ((other copiesAtMyEndFor: configurations) collect: [ :each | each last ]) asArray
]

{ #category : #tests }
TesseraBackupTest >> testNoBackupOfWhatTheVoterDoesNotHold [
	| store make |
	store := self newStore.
	self assert: (self refusalOf: [ self backupOf: store ]) equals: 'the store was not told its group''s homes'.
	self voterOn: store with: { copies first }.
	self assert: ((self refusalOf: [ self backupOf: store ]) beginsWith: 'home 2 has no checkpoint yet').
	store putCheckpoint: copies last last home: 2 cut: (copies last at: 2) by: 1.
	make := [ :index | self refusalOf: [ TesseraBackup of: store through: index deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0 ] ].
	self assert: ((make value: self last + 1) beginsWith: 'the log does not reach entry').
	self assert: ((make value: (copies last at: 2) - 1) beginsWith: 'home 2 has no checkpoint yet').
	self assert: (make value: (copies last at: 2)) isNil
]

{ #category : #tests }
TesseraBackupTest >> testAHomeWithoutACheckpointGetsItsCopyFromTheLog [
	"One that was opened and never used gets no checkpoint; its entries all lie in the log. The copy made of them is what a checkpoint would have been at its last entry, and the backup ends in the same state. A home that lost its checkpoint, or whose configuration is not at hand, still keeps its group from having a backup."
	| var store make var backup copy |
	store := self voterOn: self newStore with: { copies first }.
	make := [ :its | TesseraBackup of: store through: self last making: its deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0 ].
	self assert: ((self refusalOf: [ make value: { configurations first } ]) beginsWith: 'home 2 has no checkpoint yet').
	backup := make value: configurations.
	copy := backup copies last.
	self assert: copy last = (self stateOf: 2) description: 'home 2 as a replica holds it'.
	self assert: (backup copiesAtMyEndFor: configurations) last last equals: (self stateOf: 2).
	self assert: backup copies first last equals: copies first last.
	self assert: { backup description base first. backup description position } equals: { 0. { self last. self term } }.
	store := self voterOn: self newStore with: { }.
	backup := TesseraBackup of: store through: self last making: configurations reverse deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0.
	self assert: (backup description homes collect: [ :each | each first ]) asArray equals: { 1. 2 }.
	self assert: ((backup description homes first at: 3) between: 1 and: self last - 1) description: 'cut at the last entry of home 1, before those of home 2'.
	self assert: ((backup copiesAtMyEndFor: configurations) collect: [ :each | each last ]) asArray equals: { self stateOf: 1. self stateOf: 2 }.
	store := self voterOn: self newStore with: copies.
	store compactThrough: ((copies first at: 2) min: (copies last at: 2)) by: 1.
	self assert: (TesseraBackup copyOf: configurations last in: store through: self last) isNil
]

{ #category : #tests }
TesseraBackupTest >> testNoBackupOfALogThatNobodyCouldRestore [
	"What a voter's store holds is looked at as what is handed over is: a backup that no new voter would take is found when it is made and not when it is needed. Here the last entry's term is below the one before."
	| store entry |
	store := self voterOn: self newStore with: copies.
	entry := store entryAt: self last.
	self assert: entry term > 1.
	store append: (TesseraLogEntry group: entry group term: entry term - 1 index: self last + 1 home: 1 type: #noOp payload: #[1]) by: 1.
	self assert: ((self refusalOf: [ TesseraBackup of: store through: self last + 1 deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0 ]) includesSubstring: 'damaged, of another log or out of order').
	self assert: (self refusalOf: [ self backupOf: store ]) isNil
]

{ #category : #tests }
TesseraBackupTest >> testWhatIsHandedOverIsComparedWithTheDescription [
	"Each part in turn is another than the one described. The entries' digest covers all of them, so that a wrong one is found by it; a description made for wrong entries is found by the entries themselves."
	| backup description parts of described last |
	backup := self backup.
	description := backup description.
	parts := [ :someCopies :someEntries | self refusalOf: [ TesseraBackup with: description copies: someCopies entries: someEntries ] ].
	self assert: (parts value: backup copies value: backup entries) isNil.
	self assert: ((parts value: { backup copies first } value: backup entries) endsWith: 'another number of copies').
	self assert: ((parts value: backup copies reverse value: backup entries) endsWith: 'its copy of home 1 is another').
	self assert: ((parts value: { backup copies first. { 2. backup copies last at: 2. backup copies first last } } value: backup entries) endsWith: 'its copy of home 2 is another').
	self assert: ((parts value: backup copies value: (backup entries allButLast: 1)) endsWith: 'its entries are others').
	described := [ :someEntries :aPosition :revisions | self refusalOf: [ TesseraBackup
		with: (TesseraBackupRecord suite: 0 profile: 'MT' deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 base: description base position: aPosition homes: (description homes collect: [ :row | { row first. row at: 2. row at: 3. (row at: 4) + revisions. row at: 5 } ]) asArray entriesDigest: (TesseraSha384 digestOf: (TesseraTce encode: someEntries asArray)))
		copies: backup copies
		entries: someEntries ] ].
	of := [ :index | (backup entries at: index) ].
	self assert: (described value: backup entries value: description position value: 0) isNil.
	self assert: ((described value: backup entries value: description position value: 1) endsWith: 'of another cut or revision').
	self assert: ((described value: (backup entries allButLast: 1) value: description position value: 0) endsWith: 'do not end at its position').
	self assert: ((described value: (backup entries copyWithout: (of value: 2)) value: description position value: 0) includesSubstring: 'damaged, of another log or out of order').
	self assert: ((described value: ((backup entries allButLast: 1) copyWith: #[1 2 3]) value: description position value: 0) includesSubstring: 'damaged, of another log or out of order').
	self assert: ((described value: ((backup entries allButLast: 1) copyWith: (TesseraTce encode: ((TesseraTce decode: backup entries last) asArray copy at: 6 put: #[1 2 3]; yourself))) value: description position value: 0) includesSubstring: 'damaged, of another log or out of order').
	last := [ :group :term | | entry |
		entry := TesseraLogEntry fromFields: (TesseraTce decode: backup entries last).
		(backup entries allButLast: 1) copyWith: (TesseraTce encode: (TesseraLogEntry group: group utf8Encoded term: term index: entry index home: entry home type: entry type payload: entry payload) fields) ].
	self assert: (described value: (last value: 'group-1' value: self term) value: description position value: 0) isNil.
	self assert: ((described value: (last value: 'group-2' value: self term) value: description position value: 0) includesSubstring: 'damaged, of another log or out of order').
	self assert: ((described value: (last value: 'group-1' value: description base last - 1) value: { self last. description base last } value: 0) includesSubstring: 'damaged, of another log or out of order')
]

{ #category : #tests }
TesseraBackupTest >> testInstallingABackupInANewVoter [
	"The new voter's log begins after the backup's position, in that one's term and without a vote; its store opens again. A process that ends at any point of it goes on, and a second call changes nothing. A voter's state is never written over."
	| backup ends var point var done var voter |
	backup := self backup.
	ends := backup copiesAtMyEndFor: configurations.
	point := 0.
	done := false.
	[ done ] whileFalse: [ | disk store again |
		disk := TesseraEndingDisk empty.
		store := TesseraFileStore node: 4 disk: disk quota: 10000000.
		store attach: 1.
		disk endBefore: point.
		done := [ backup install: ends in: store by: 1. true ] on: Error do: [ :e | e return: false ].
		disk endBefore: nil.
		again := TesseraFileStore node: 4 disk: disk quota: 10000000.
		self deny: again isStopped description: 'after ' , point printString , ' changes: ' , (again fault ifNil: [ '' ]).
		again attach: 2.
		2 timesRepeat: [ self assert: (backup install: ends in: again by: 2) equals: self last ].
		self assert: { again base. again lastIndex. again termAt: self last. again termAndVote. again checkpointHomes asArray } equals: { self last. self last. self term. { self term. nil }. { 1. 2 } }.
		self assert: (again checkpointBytesOf: 2) equals: ends last last.
		point := point + 1 ].
	self assert: point > 3.
	voter := self voterOn: self newStore with: copies.
	self assert: ((self refusalOf: [ backup install: ends in: voter by: 1 ]) beginsWith: 'the store holds a voter''s state').
	voter := self newStore.
	voter attach: 1.
	voter setTerm: self term vote: 2 by: 1.
	self assert: ((self refusalOf: [ backup install: ends in: voter by: 1 ]) beginsWith: 'the store holds a voter''s state')
]

{ #category : #tests }
TesseraBackupTest >> testTheAuthoritysWordAloneAdmitsABackup [
	"The replica signs, the authority registers, reserves lineage 2, fences lineage 1 and confirms the backup to a machine of the new group. What it says is compared with the backup held; and once the lineage is in service nothing is installed any more."
	| backup credential suite answer signer floor check service other |
	suite := TesseraOpenSuite open.
	backup := self backup.
	credential := suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: 1 epoch: 1 machine: 'node-1' utf8Encoded roles: { TesseraTrustRecords replicaOfGroup: 1 } publicKey: 'node-1' utf8Encoded)
		key: TesseraTrustSuite issuerKeyName.
	self
		assert: (self tell: #registerBackup:statement:credential: with: { backup description bytes. backup description wordBy: (TesseraCredential fromSigned: credential) key: 'node-1' epoch: 1 suite: suite. credential })
		equals: backup description digest.
	self tell: #reserveLineageFor:groups:caller:key: with: { 1. { { 2. { 'node-4' utf8Encoded }. backup description digest } }. 'operator' utf8Encoded. #[1] }.
	self tell: #fenceLineage:caller:key: with: { 1. 'operator' utf8Encoded. #[2] }.
	self sayWhatIsLost.
	answer := self tell: #confirmBackupTo:in:storage: with: { 'node-4' utf8Encoded. 2. ByteArray new: 16 }.
	signer := TesseraCredential fromSigned: (self tell: #credentialBytes with: #()).
	floor := TesseraFloor fromSigned: (self tell: #floorBytes with: #()).
	check := [ :its :group :lineage :fences | self refusalOf: [ its checkRegistration: answer first fences: fences group: group lineage: lineage signer: signer floor: floor suite: suite ] ].
	self assert: (check value: backup value: 2 value: 2 value: answer last) isNil.
	self assert: ((check value: backup value: 3 value: 2 value: answer last) beginsWith: 'the authority registered another backup').
	self assert: ((check value: backup value: 2 value: 3 value: answer last) beginsWith: 'no statement of type 15 in lineage 3').
	self assert: ((check value: backup value: 2 value: 2 value: answer first) beginsWith: 'no statement of type 4').
	other := suite
		signRecord: (TesseraTrustRecords statementSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: 2 type: 4 signer: signer identity subject: { nil. nil. nil } fence: { 2. 1 } body: { { { 7. 1. 1 } }. 0 })
		key: 'authority-1'.
	self assert: (check value: backup value: 2 value: 2 value: other) equals: 'the lineage of this backup is not fenced'.
	self stock: 1 at: 1 token: 'later'.
	self assert: ((check value: self backup value: 2 value: 2 value: answer last) beginsWith: 'the authority registered another backup').
	self tell: #showStorage:of:in: with: { ByteArray new: 16. 'node-4' utf8Encoded. 2 }.
	service := self tell: #declareBaselineOf:accepting:caller:key: with: { 2. #(). 'operator' utf8Encoded. #[3] }.
	self assert: (check value: backup value: 2 value: 2 value: service) equals: 'lineage 2 is in service: no backup is installed any more'
]

{ #category : #tests }
TesseraBackupTest >> testAnOldVotersStoreIsNoNewOne [
	"§6.4.3, step 3: 'Do not start stale replica files as current Raft state', nor over them. The backup is made at the cut of the voter's own checkpoint, through which it dropped its log; it goes on, votes in a later term and takes one more entry. Then the backup is installed in that same store. (Found by an independent reader, as the next one.)"
	| store backup ends last entry |
	copies := (#(1 2) collect: [ :home | self checkpointOf: home ]) asArray.
	store := self voterOn: self newStore with: copies.
	store compactThrough: self last by: 1.
	backup := self backupOf: store.
	last := self last.
	self stock: 1 at: 1 token: 'after the backup'.
	entry := ((log request: #entriesFrom: with: last + 1) observation value) first.
	store setTerm: entry term + 1 vote: 2 by: 1.
	store append: entry by: 1.
	ends := backup copiesAtMyEndFor: configurations.
	self assert: { store base. store lastIndex > last. store termAndVote last } equals: { last. true. 2 }.
	self assert: ((self refusalOf: [ backup install: ends in: store by: 1 ]) notNil and: [ store base = last ])
]

{ #category : #tests }
TesseraBackupTest >> testAStoreThatAVoterHasUsedIsNoFreshInstallation [
	"What install:in:by: left is taken for installed, and anything that a voter did with it since is not: a vote, a record of what it may report, an entry."
	| backup ends |
	backup := self backup.
	ends := backup copiesAtMyEndFor: configurations.
	{ [ :store | nil ].
	[ :store | store setTerm: self term vote: 2 by: 1 ].
	[ :store | store setTerm: self term + 1 vote: nil by: 1 ].
	[ :store | store recordEligibility: { self last. self term. self term. nil } committed: self last by: 1 ].
	[ :store | store append: (TesseraLogEntry group: 'group-2' utf8Encoded term: self term + 1 index: self last + 1 home: 1 type: #noOp payload: #[1]) by: 1 ] } doWithIndex: [ :use :i | | store |
		store := self newStore.
		store attach: 1.
		backup install: ends in: store by: 1.
		use value: store.
		self assert: (self refusalOf: [ backup install: ends in: store by: 1 ]) isNil = (i = 1) description: 'use ' , i printString ]
]

{ #category : #tests }
TesseraBackupTest >> testAnotherBackupThatEndsAtTheSamePosition [
	"A store in which one backup was installed is none that has another, where both end at one index and term."
	| backup ends others store |
	backup := self backup.
	ends := backup copiesAtMyEndFor: configurations.
	others := (ends collect: [ :each | | fields content |
		fields := (TesseraTce decode: each last) asArray copy.
		fields at: 5 put: (fields at: 5) + 1.
		content := TesseraTce encode: fields.
		{ each first. each at: 2. (TesseraSha384 digestOf: content) copyFrom: 1 to: 16. content } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	store := self newStore.
	store attach: 1.
	backup install: others in: store by: 1.
	self assert: (self refusalOf: [ backup install: others in: store by: 1 ]) isNil.
	self assert: (self refusalOf: [ backup install: ends in: store by: 1 ]) notNil
]

{ #category : #fixtures }
TesseraBackupTest >> ship [
	| statement root |
	statement := TesseraStatement fromSigned: session.
	root := ((homes at: 1) request: #rootReference) observation value.
	self assert: ((homes at: 1) request: #submit: with: (TesseraAttempt
		key: (TesseraTce encode: (TesseraRecords keyTimeline: timeline home: 1 caller: 'alice' utf8Encoded session: statement body first token: 'ship' utf8Encoded))
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: root operation: (TesseraRecords sendOperation: #ship:of:) arguments: { 1. 'widget' } preconditions: #() declared: (TesseraRecords declared: #())))
		statement: session
		attempt: 1)) observation value isCommitted
]

{ #category : #tests }
TesseraBackupTest >> testTheEntriesAreReplayedUnderTheirOwnLogsName [
	"The order that home 1 committed after its copy was cut: its outbox item names the transition of the old group's log, under which the old lineage registered it with the journal. The new group has another name."
	| backup other |
	self ship.
	backup := self backup.
	other := (configurations collect: [ :each | each inGroup: 'group-2' utf8Encoded ]) asArray.
	self assert: (backup copiesAtMyEndFor: other) first last = (self stateOf: 1) description: 'another state under the new group''s name'
]
