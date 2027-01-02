"I am the backup of one group as a file (TESSERA §6.4.3, step 3; §6.5.5; TM9's slice 9g2): one file for each backup, so that whoever keeps backups elsewhere copies one file, and whoever deletes one deletes it whole. I lie on a disk, the class SystemData of a process's data directory or any object with its class-side protocol, and am a sequence of records as a voter's log is (TesseraFileStore recordOf:), each the canonical encoding of an array:

- [1, 1, BKUP, parts, made]: the form of the file, 1; the description (TesseraBackupRecord); how many records of entries follow; and when I was made, in milliseconds of the wall clock, which nobody signs and nothing but a schedule goes by;
- [2, content]: the copy of each home, its checkpoint's content, in the description's order;
- [3, entries]: the group's log from the description's base to its position, the canonical bytes of each entry, in as many records as the first one says, each of about partBytes at most;
- [4, statement, credential]: what the replica that made me says about me, signed (statement type 11), and the credential it signed under, with which a caller can have me registered where the replica no longer can;
- [5, digest], added once the identity authority has registered me.

Each record is synced before the next one is written, and a large one piece by piece (pieceBytes). The fourth kind is the last: a file that has it is whole (isWhole), also after a loss of power, and any other is what a process left that ended within the writing, or a copy taken too early. I take nothing on trust when I am read: each record has its checksum, and what the records hold has to be what the description names (TesseraBackup with:copies:entries:). That the description is the one that the authority registered is for the reader to ask the authority."
Class {
	#name : #TesseraBackupFile,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'path', 'head', 'places' ],
	#category : 'Tessera-Store'
}

{ #category : #'instance creation' }
TesseraBackupFile class >> on: aDisk at: aPath [
	"The file at aPath of aDisk, whether it is there or not."
	^ self new setDisk: aDisk path: aPath
]

{ #category : #bounds }
TesseraBackupFile class >> partBytes [
	"8 MiB: how many bytes of entries a record takes, one more entry aside."
	^ 8388608
]

{ #category : #bounds }
TesseraBackupFile class >> pieceBytes [
	"1 MiB: how much of me is written in one call of the disk, and synced by it. The voter's log lies on the same disk, and a file system may let its sync wait until what others wrote has gone out: for no more than one piece of mine each time."
	^ 1048576
]

{ #category : #paths }
TesseraBackupFile class >> stemOfGroup: aGroup node: aNode lineage: aLineage [
	"How the names of the backups begin that node aNode makes of group aGroup in recovery lineage aLineage: no two nodes and no two lineages share a name, so that the files of all of them can be kept in one place."
	^ 'g' , aGroup printString , '.n' , aNode printString , '.l' , aLineage printString , '.'
]

{ #category : #paths }
TesseraBackupFile class >> nameOf: aStem through: anIndex [
	"The name of a backup that ends at entry anIndex; names of one stem sort as the backups follow each other."
	^ aStem , (TesseraFileStore segmentNameOf: anIndex)
]

{ #category : #writing }
TesseraBackupFile >> write: aBackup word: signedStatement credential: signedCredential madeAt: someMillis [
	"Write aBackup in my place, whatever a writing that did not end left there. I am whole once this answers."
	| parts records |
	parts := self partsOf: aBackup entries.
	records := OrderedCollection new.
	records add: { 1. 1. aBackup description bytes. parts size. someMillis }.
	aBackup copies do: [ :each | records add: { 2. each last } ].
	parts do: [ :each | records add: { 3. each } ].
	records add: { 4. signedStatement. signedCredential }.
	self delete.
	records do: [ :each | self append: each ]
]

{ #category : #writing }
TesseraBackupFile >> noteRegistered [
	"The identity authority registered me. A note that was cut short before gives way: what stands behind it would never be found."
	| word |
	self isRegistered ifTrue: [ ^ self ].
	word := self places at: self wholeSize.
	disk truncate: path to: word first + word last.
	self append: { 5. self description digest }.
	places := nil
]

{ #category : #writing }
TesseraBackupFile >> delete [
	"Answers whether there was a file."
	head := nil.
	places := nil.
	^ disk delete: path
]

{ #category : #private }
TesseraBackupFile >> append: aStructure [
	"The record of aStructure in calls of at most pieceBytes, each of them synced."
	| record size var offset |
	record := TesseraFileStore recordOf: (TesseraTce encode: aStructure).
	size := self class pieceBytes.
	offset := 0.
	[ offset < record size ] whileTrue: [ | end |
		end := offset + size min: record size.
		disk
			append: path
			bytes: (end - offset = record size ifTrue: [ record ] ifFalse: [ record copyFrom: offset + 1 to: end ])
			sync: true.
		offset := end ]
]

{ #category : #private }
TesseraBackupFile >> partsOf: someEntries [
	"someEntries in arrays, each filled until it has partBytes."
	| parts var part var size |
	parts := OrderedCollection new.
	part := OrderedCollection new.
	size := 0.
	someEntries do: [ :each |
		part add: each.
		size := size + each size.
		size >= self class partBytes ifTrue: [
			parts add: part asArray.
			part := OrderedCollection new.
			size := 0 ] ].
	part isEmpty ifFalse: [ parts add: part asArray ].
	^ parts
]

{ #category : #accessing }
TesseraBackupFile >> path [
	^ path
]

{ #category : #reading }
TesseraBackupFile >> isWhole [
	"Whether everything of me was written: the word about me stands in its place, after all that comes before it."
	^ self head notNil and: [ self places size >= self wholeSize and: [ (self structureAt: self wholeSize kind: 4 size: 3) notNil ] ]
]

{ #category : #reading }
TesseraBackupFile >> isRegistered [
	"Whether the replica that made me noted that the identity authority registered me."
	| noted |
	(self isWhole and: [ self places size > self wholeSize ]) ifFalse: [ ^ false ].
	noted := self structureAt: self wholeSize + 1 kind: 5 size: 2.
	^ noted notNil and: [ noted last = self description digest ]
]

{ #category : #reading }
TesseraBackupFile >> description [
	"What I am a backup of (TesseraBackupRecord). TesseraStoreRefused where my first record does not say."
	^ self head isNil ifTrue: [ self refuse: ((disk sizeOf: path) isNil ifTrue: [ 'there is no such file' ] ifFalse: [ 'its first record is not that of a backup' ]) ] ifFalse: [ head first ]
]

{ #category : #reading }
TesseraBackupFile >> madeAt [
	"Milliseconds of the wall clock of the machine that made me."
	^ self head isNil ifTrue: [ self refuse: ((disk sizeOf: path) isNil ifTrue: [ 'there is no such file' ] ifFalse: [ 'its first record is not that of a backup' ]) ] ifFalse: [ head last ]
]

{ #category : #reading }
TesseraBackupFile >> word [
	"{ the statement of the replica that made me. the credential it signed under }."
	self isWhole ifFalse: [ ^ self refuse: 'it is not whole' ].
	^ ((self structureAt: self wholeSize kind: 4 size: 3) copyFrom: 2 to: 3) asReadOnlyCopy
]

{ #category : #reading }
TesseraBackupFile >> backup [
	"The backup, each of its parts compared with its description. TesseraStoreRefused where I am not whole or damaged, TesseraTrustRefused where a part is not the one described."
	| rows copies entries |
	self isWhole ifFalse: [ ^ self refuse: 'it is not whole' ].
	rows := self description homes.
	copies := ((1 to: rows size) collect: [ :i | { (rows at: i) first. (rows at: i) at: 3. self copyAt: i } ]) asArray.
	entries := OrderedCollection new.
	1 to: (head at: 2) do: [ :i | entries addAll: (self entriesAt: i) ].
	^ TesseraBackup with: self description copies: copies entries: entries asArray
]

{ #category : #reading }
TesseraBackupFile >> check [
	"That every record of mine reads as it was written, each copy is the one described, and as many entries are here as lie between the description's base and its position, with one record in memory at a time, where backup holds them all. That the entries are the very ones described backup alone tells; whoever wrote me took both from one place. TesseraStoreRefused otherwise."
	| rows var count |
	self isWhole ifFalse: [ ^ self refuse: 'it is not whole' ].
	rows := self description homes.
	1 to: rows size do: [ :i |
		(TesseraSha384 digestOf: (self copyAt: i)) = ((rows at: i) at: 5) ifFalse: [ ^ self refuse: 'its copy of home ' , (rows at: i) first printString , ' is another' ] ].
	count := 0.
	1 to: (head at: 2) do: [ :i | count := count + (self entriesAt: i) size ].
	count = (self description position first - self description base first) ifFalse: [ ^ self refuse: 'its entries are not as many as described' ]
]

{ #category : #private }
TesseraBackupFile >> copyAt: aNumber [
	| content |
	content := (self partAt: 1 + aNumber kind: 2) last.
	^ content class == ByteArray ifTrue: [ content ] ifFalse: [ self refuse: 'a copy in it is none' ]
]

{ #category : #private }
TesseraBackupFile >> entriesAt: aNumber [
	"The canonical bytes of each entry in my record aNumber of entries."
	| part |
	part := (self partAt: 1 + head first homes size + aNumber kind: 3) last.
	(part isArray and: [ part allSatisfy: [ :each | each class == ByteArray ] ]) ifFalse: [ ^ self refuse: 'entries in it are none' ].
	^ part
]

{ #category : #private }
TesseraBackupFile >> partAt: aNumber kind: aKind [
	^ (self structureAt: aNumber kind: aKind size: 2) ifNil: [ self refuse: 'its record ' , aNumber printString , ' is damaged' ]
]

{ #category : #private }
TesseraBackupFile >> head [
	"{ my description. the number of my records of entries. when I was made } from my first record, or nil."
	| place structure description |
	head isNil ifFalse: [ ^ head ].
	place := self placeAfter: 0.
	place isNil ifTrue: [ ^ nil ].
	structure := self structureIn: place kind: 1 size: 5.
	(structure notNil
		and: [ (structure at: 2) = 1
		and: [ (structure at: 3) class == ByteArray
		and: [ (TesseraTrustRecords isUnsigned: (structure at: 4)) and: [ TesseraTrustRecords isUnsigned: (structure at: 5) ] ] ] ]) ifFalse: [ ^ nil ].
	description := [ TesseraBackupRecord fromBytes: (structure at: 3) ] on: TesseraTrustRefused do: [ :e | ^ nil ].
	^ head := { description. structure at: 4. structure at: 5 }
]

{ #category : #private }
TesseraBackupFile >> wholeSize [
	"How many records I have when I am whole: my first, the homes', those of the entries, and the word about me."
	^ head first homes size + (head at: 2) + 2
]

{ #category : #private }
TesseraBackupFile >> places [
	"{ offset. size } of my records in turn, by their headers alone, as far as one lies after the other and within me, and no more than the word that I am registered."
	| found most var place |
	places isNil ifFalse: [ ^ places ].
	found := OrderedCollection new.
	most := self wholeSize + 1.
	place := self placeAfter: 0.
	[ place notNil and: [ found size < most ] ] whileTrue: [
		found add: place.
		place := self placeAfter: place first + place last ].
	^ places := found asArray
]

{ #category : #private }
TesseraBackupFile >> placeAfter: anOffset [
	"{ offset. size } of the record that begins at anOffset, or nil where none does that ends within me."
	| size length |
	size := disk sizeOf: path.
	(size notNil and: [ anOffset + TesseraFileStore overhead <= size ]) ifFalse: [ ^ nil ].
	length := TesseraFileStore lengthOf: (disk read: path from: anOffset count: 12).
	(length notNil and: [ anOffset + length + TesseraFileStore overhead <= size ]) ifFalse: [ ^ nil ].
	^ { anOffset. length + TesseraFileStore overhead }
]

{ #category : #private }
TesseraBackupFile >> structureAt: aNumber kind: aKind size: aSize [
	^ self structureIn: (self places at: aNumber) kind: aKind size: aSize
]

{ #category : #private }
TesseraBackupFile >> structureIn: aPlace kind: aKind size: aSize [
	"What my record in aPlace holds, verified, where it is an array of aSize that begins with aKind; nil otherwise."
	| body structure |
	body := TesseraFileStore bodyOfRecord: (self read: aPlace last from: aPlace first).
	body isNil ifTrue: [ ^ nil ].
	structure := [ TesseraTce decode: body ] on: TesseraEncodingError do: [ :e | ^ nil ].
	^ (structure isArray and: [ structure size = aSize and: [ structure first = aKind ] ]) ifTrue: [ structure ] ifFalse: [ nil ]
]

{ #category : #private }
TesseraBackupFile >> read: aCount from: anOffset [
	"aCount bytes from anOffset on, read in calls of at most 16 MiB (SystemData maxReadSize); fewer where I end before."
	| parts var offset end |
	parts := OrderedCollection new.
	offset := anOffset.
	end := anOffset + aCount.
	[ offset < end ] whileTrue: [ | part |
		part := disk read: path from: offset count: (end - offset min: 16777216).
		part isEmpty ifTrue: [ ^ TesseraByteWriter join: parts asArray ].
		parts add: part.
		offset := offset + part size ].
	^ TesseraByteWriter join: parts asArray
]

{ #category : #private }
TesseraBackupFile >> refuse: aText [
	^ TesseraStoreRefused new signal: 'the backup ' , path , ': ' , aText
]

{ #category : #initialization }
TesseraBackupFile >> setDisk: aDisk path: aPath [
	disk := aDisk.
	path := aPath
]
