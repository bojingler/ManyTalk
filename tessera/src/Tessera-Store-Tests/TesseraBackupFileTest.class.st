"The backup of a group as a file (TesseraBackupFile; TESSERA §6.4.3, §6.5.5; TM9's slice 9g2): what was written is read again; a file whose writing ended early, or that was copied too early, is none; damage anywhere in it, and parts that belong to another backup, are found. The copies are made here: what a home's state is, a file does not ask."
Class {
	#name : #TesseraBackupFileTest,
	#superclass : #TestCase,
	#instVars : [ 'disk' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #running }
TesseraBackupFileTest >> setUp [
	disk := TesseraMemoryDisk empty
]

{ #category : #helpers }
TesseraBackupFileTest >> copyOf: aHome cut: anIndex filling: aByte [
	^ TesseraTce encode: { 71. aHome. anIndex. 1. anIndex. (ByteArray withAll: { aByte. aByte }) }
]

{ #category : #helpers }
TesseraBackupFileTest >> backupOfEntries: aCount size: aSize filling: aByte [
	"Homes 1 and 2, cut at entries 2 and 3, and aCount entries, each with a payload of aSize."
	| store payload |
	store := TesseraFileStore node: 3 disk: TesseraMemoryDisk empty quota: 100000000.
	store homes: #(1 2); attach: #w.
	payload := TesseraByteWriter join: { ByteArray with: aByte. ByteArray new: aSize - 1 }.
	1 to: aCount do: [ :i | store append: (TesseraLogEntry group: #[7 7] term: 1 index: i home: i \\ 2 + 1 type: #noOp payload: payload) by: #w ].
	store putCheckpoint: (self copyOf: 1 cut: 2 filling: aByte) home: 1 cut: 2 by: #w.
	store putCheckpoint: (self copyOf: 2 cut: 3 filling: aByte) home: 2 cut: 3 by: #w.
	^ TesseraBackup of: store through: aCount deployment: 'shop' utf8Encoded lineage: 1 group: 4 timeline: 1 suite: 0
]

{ #category : #helpers }
TesseraBackupFileTest >> backup [
	^ self backupOfEntries: 6 size: 3 filling: 5
]

{ #category : #helpers }
TesseraBackupFileTest >> file [
	^ TesseraBackupFile on: disk at: 'backups/one'
]

{ #category : #helpers }
TesseraBackupFileTest >> write: aBackup [
	self file write: aBackup word: #[1 2 3] credential: #[4 5] madeAt: 1700000000000
]

{ #category : #helpers }
TesseraBackupFileTest >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraStoreRefused, TesseraTrustRefused do: [ :e | e return: e messageText ]
]

{ #category : #helpers }
TesseraBackupFileTest >> placesOf: someBytes [
	"{ offset. size } of each record."
	| found var offset |
	found := OrderedCollection new.
	offset := 0.
	[ offset < someBytes size ] whileTrue: [ | size |
		size := (TesseraFileStore lengthOf: (someBytes copyFrom: offset + 1 to: offset + 12)) + TesseraFileStore overhead.
		found add: { offset. size }.
		offset := offset + size ].
	^ found asArray
]

{ #category : #tests }
TesseraBackupFileTest >> testWhatIsWrittenIsReadAgain [
	| backup |
	backup := self backup.
	self write: backup.
	self assert: self file isWhole.
	self assert: self file description equals: backup description.
	self assert: self file madeAt equals: 1700000000000.
	self assert: self file word equals: { #[1 2 3]. #[4 5] }.
	self assert: self file backup description equals: backup description.
	self assert: (self refusalOf: [ self file check ]) isNil.
	self assert: self file backup entries equals: backup entries.
	self assert: (self file backup copies collect: [ :each | each asArray ]) asArray equals: (backup copies collect: [ :each | each asArray ]) asArray.
	self assert: backup entries size equals: 4
]

{ #category : #tests }
TesseraBackupFileTest >> testABackupWithoutEntriesIsOne [
	| var backup |
	backup := self backupOfEntries: 3 size: 1 filling: 9.
	backup := TesseraBackup
		with: (TesseraBackupRecord suite: 0 profile: 'MT' deployment: #[1] lineage: 1 group: 4 base: { 3. 1 } position: { 3. 1 } homes: { backup description homes last } entriesDigest: (TesseraSha384 digestOf: (TesseraTce encode: #())))
		copies: { backup copies last }
		entries: #().
	self write: backup.
	self assert: self file backup entries isEmpty.
	self assert: self file description position equals: { 3. 1 }
]

{ #category : #tests }
TesseraBackupFileTest >> testTheRegistrationIsNoted [
	"Noted once however often it is said, and gone where its record is damaged or cut short: the authority is asked again then, which answers a repeat."
	| size noted |
	self write: self backup.
	size := disk sizeOf: 'backups/one'.
	self deny: self file isRegistered.
	2 timesRepeat: [ self file noteRegistered ].
	noted := disk sizeOf: 'backups/one'.
	self assert: self file isRegistered.
	self assert: noted equals: size + TesseraFileStore overhead + (TesseraTce encode: { 5. self file description digest }) size.
	self assert: self file backup entries size equals: 4.
	disk damage: 'backups/one' at: size + 20.
	self assert: { self file isWhole. self file isRegistered } equals: { true. false }.
	disk cut: 'backups/one' by: 1.
	self assert: { self file isWhole. self file isRegistered } equals: { true. false }
]

{ #category : #tests }
TesseraBackupFileTest >> testAFileCutShortAnywhereIsNone [
	"As a process leaves it that ended within the writing, and as a copy is that was taken too early."
	| bytes places |
	self write: self backup.
	bytes := disk bytesOf: 'backups/one'.
	places := self placesOf: bytes.
	self assert: places size equals: 5.
	places do: [ :each | { each first. each first + 5. each first + 14. each first + each last - 1 } do: [ :size |
		disk put: 'backups/one' bytes: (bytes copyFrom: 1 to: size).
		self deny: self file isWhole description: size printString.
		self assert: ((self refusalOf: [ self file backup ]) endsWith: 'it is not whole').
		self deny: self file isRegistered ] ].
	disk put: 'backups/one' bytes: bytes.
	self assert: self file isWhole
]

{ #category : #tests }
TesseraBackupFileTest >> testAProcessThatEndsInTheWritingLeavesNone [
	"However far it came, the file is none, and is written anew over what is left."
	| backup var point var done |
	backup := self backup.
	point := 0.
	done := false.
	[ done ] whileFalse: [
		disk := TesseraEndingDisk empty.
		disk endBefore: point.
		done := [ self write: backup. true ] on: Error do: [ :e | e return: false ].
		disk endBefore: nil.
		self assert: self file isWhole = done description: 'after ' , point printString , ' changes'.
		self write: backup.
		self assert: self file backup description equals: backup description.
		point := point + 1 ].
	self assert: point > 5
]

{ #category : #tests }
TesseraBackupFileTest >> testAFileWithFewerEntriesThanDescribedIsFound [
	"One record of entries is another backup's that has one less, intact."
	| mine others |
	self write: self backup.
	mine := disk bytesOf: 'backups/one'.
	self write: (self backupOfEntries: 5 size: 3 filling: 5).
	others := disk bytesOf: 'backups/one'.
	disk put: 'backups/one' bytes: (TesseraByteWriter join: ((1 to: 5) collect: [ :i | | bytes place |
		bytes := i = 4 ifTrue: [ others ] ifFalse: [ mine ].
		place := (self placesOf: bytes) at: i.
		bytes copyFrom: place first + 1 to: place first + place last ]) asArray).
	self assert: self file isWhole.
	self assert: ((self refusalOf: [ self file check ]) endsWith: 'its entries are not as many as described')
]

{ #category : #tests }
TesseraBackupFileTest >> testWhatWasAnsweredOutlastsALossOfPower [
	self write: self backup.
	disk powerLoss.
	self assert: self file isWhole.
	self file noteRegistered.
	disk powerLoss.
	self assert: self file isRegistered
]

{ #category : #tests }
TesseraBackupFileTest >> testNoFileIsNoBackup [
	self deny: self file isWhole.
	self deny: self file isRegistered.
	self assert: (self refusalOf: [ self file description ]) equals: 'the backup backups/one: there is no such file'.
	self assert: (self refusalOf: [ self file backup ]) equals: 'the backup backups/one: it is not whole'.
	disk put: 'backups/one' bytes: (ByteArray withAll: (1 to: 100) asArray).
	self deny: self file isWhole.
	disk put: 'backups/one' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 1. 2. self backup description bytes. 1. 0 })).
	self assert: (self refusalOf: [ self file description ]) notNil description: 'another form of the file'.
	self deny: self file delete = false.
	self deny: self file delete
]

{ #category : #tests }
TesseraBackupFileTest >> testDamageInAnyRecordIsFound [
	| bytes places |
	self write: self backup.
	bytes := disk bytesOf: 'backups/one'.
	places := self placesOf: bytes.
	places do: [ :each | { each first + 2. each first + 13. each first + each last - 2 } do: [ :offset |
		disk put: 'backups/one' bytes: bytes.
		disk damage: 'backups/one' at: offset.
		self assert: (self refusalOf: [ self file backup ]) notNil description: offset printString.
		self assert: (self refusalOf: [ self file check ]) notNil description: offset printString ] ]
]

{ #category : #tests }
TesseraBackupFileTest >> testAPartOfAnotherBackupIsFound [
	"Each record of the file in turn is the one that stands there in another backup, intact and of the same size."
	| mine others places joined |
	self write: self backup.
	mine := disk bytesOf: 'backups/one'.
	self write: (self backupOfEntries: 6 size: 3 filling: 6).
	others := disk bytesOf: 'backups/one'.
	places := self placesOf: mine.
	self assert: places equals: (self placesOf: others).
	joined := [ :number | TesseraByteWriter join: ((1 to: places size) collect: [ :i | | place |
		place := places at: i.
		(i = number ifTrue: [ others ] ifFalse: [ mine ]) copyFrom: place first + 1 to: place first + place last ]) asArray ].
	1 to: places size - 1 do: [ :number |
		disk put: 'backups/one' bytes: (joined value: number).
		self assert: self file isWhole.
		self assert: ((self refusalOf: [ self file backup ]) beginsWith: 'the backup is not the one described') description: number printString.
		self assert: (self refusalOf: [ self file check ]) isNil = (number = 4) description: 'the entries alone are not compared by the check' ].
	disk put: 'backups/one' bytes: (joined value: 0).
	self assert: (self refusalOf: [ self file backup ]) isNil
]

{ #category : #tests }
TesseraBackupFileTest >> testALargeLogIsWrittenInParts [
	"22 entries of 1 MiB: three records of entries, and never more than pieceBytes written and not synced: the voter's own sync may wait for that much."
	| backup counting |
	backup := self backupOfEntries: 22 size: 1048576 filling: 3.
	counting := TesseraWidestDisk over: disk.
	(TesseraBackupFile on: counting at: 'backups/one') write: backup word: #[1] credential: #[2] madeAt: 0.
	self assert: counting widest equals: TesseraBackupFile pieceBytes.
	self assert: counting unsynced equals: 0.
	self assert: (self placesOf: (disk bytesOf: 'backups/one')) size equals: 7.
	self assert: self file backup description equals: backup description
]

{ #category : #tests }
TesseraBackupFileTest >> testNamesFollowThePositions [
	| stem |
	stem := TesseraBackupFile stemOfGroup: 4 node: 2 lineage: 1.
	self assert: (TesseraBackupFile nameOf: stem through: 87) equals: 'g4.n2.l1.000000000087'.
	self assert: (TesseraBackupFile nameOf: stem through: 87) < (TesseraBackupFile nameOf: stem through: 1000).
	self deny: ((TesseraBackupFile stemOfGroup: 4 node: 2 lineage: 11) beginsWith: stem)
]
