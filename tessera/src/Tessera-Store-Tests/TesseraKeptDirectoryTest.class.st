"The directory of an old voter as the deployment keeps it (TesseraKeptDirectory; TESSERA §6.4.3, 'A record of what was kept', and the gate's cases L2736, L2737 and L2742; TM9's slice 9g4)."
Class {
	#name : #TesseraKeptDirectoryTest,
	#superclass : #TestCase,
	#instVars : [ 'disk', 'store' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #running }
TesseraKeptDirectoryTest >> setUp [
	super setUp.
	disk := TesseraMemoryDisk empty.
	store := TesseraFileStore node: 2 disk: disk quota: 1000000.
	store homes: #(1); attach: 1.
	1 to: 5 do: [ :i | store append: (self entryAt: i) by: 1 ]
]

{ #category : #fixtures }
TesseraKeptDirectoryTest >> entryAt: anIndex [
	^ TesseraLogEntry group: #[7 7] term: 1 index: anIndex home: 1 type: #noOp payload: #[1]
]

{ #category : #fixtures }
TesseraKeptDirectoryTest >> kept [
	^ TesseraKeptDirectory on: disk at: 'raft' node: 2
]

{ #category : #fixtures }
TesseraKeptDirectoryTest >> rowAs: aKind digest: aDigest [
	^ { 1. 'node-2' utf8Encoded. store storageId. aKind. aDigest }
]

{ #category : #tests }
TesseraKeptDirectoryTest >> testWhatStandsAsRecordedIsRead [
	"In place or as a copy, as often as it is asked, and nothing is written."
	| digest before |
	digest := self kept digest.
	before := (disk list: 'raft') asArray collect: [ :each | each key ].
	#(1 2) do: [ :kind | | voter |
		voter := self kept voterRecordedAs: (self rowAs: kind digest: digest).
		self assert: { voter isRead. voter node. voter lastIndex } equals: { true. 2. 5 } ].
	self assert: self kept digest equals: digest.
	self assert: ((disk list: 'raft') asArray collect: [ :each | each key ]) equals: before
]

{ #category : #tests }
TesseraKeptDirectoryTest >> testWhatIsNotRecordedAsKeptIsNotRead [
	"Nothing said of it, and said that it is not kept: neither is read, though the directory is there and whole."
	{ nil. 0 } do: [ :kind |
		self assert: (self kept voterRecordedAs: (self rowAs: kind digest: self kept digest)) reason equals: #notRetained ]
]

{ #category : #tests }
TesseraKeptDirectoryTest >> testAVoterThatWasStartedAgainIsNotRead [
	"L2736: it wrote a term and a vote, and nothing else. The copy that was made before stands in for it."
	| digest copy again |
	digest := self kept digest.
	copy := TesseraMemoryDisk empty.
	self copyFrom: '' to: copy.
	again := TesseraFileStore node: 2 disk: disk quota: 1000000.
	again attach: 2.
	again setTerm: 2 vote: 2 by: 2.
	self assert: (self kept voterRecordedAs: (self rowAs: 1 digest: digest)) reason equals: #changed.
	disk := copy.
	self assert: (self kept voterRecordedAs: (self rowAs: 2 digest: digest)) isRead
]

{ #category : #fixtures }
TesseraKeptDirectoryTest >> copyFrom: aDirectory to: anotherDisk [
	(disk list: aDirectory) do: [ :each | | path |
		path := aDirectory isEmpty ifTrue: [ each key ] ifFalse: [ aDirectory , '/' , each key ].
		each value ifTrue: [ self copyFrom: path to: anotherDisk ] ifFalse: [ anotherDisk put: path bytes: (disk bytesOf: path) ] ]
]

{ #category : #tests }
TesseraKeptDirectoryTest >> testEveryFileCounts [
	"One byte in any file, a file more, a file less, and one under another name: each changes the digest."
	| digest paths |
	digest := self kept digest.
	paths := OrderedCollection new.
	self pathsIn: 'raft' to: paths.
	self assert: paths size > 3.
	paths do: [ :path | | bytes |
		bytes := disk bytesOf: path.
		disk damage: path at: bytes size - 1.
		self assert: self kept digest ~= digest description: path.
		disk put: path bytes: bytes.
		self assert: self kept digest equals: digest.
		disk delete: path.
		self assert: self kept digest ~= digest description: path.
		disk put: path , 'x' bytes: bytes.
		self assert: self kept digest ~= digest description: path.
		disk delete: path , 'x'.
		disk put: path bytes: bytes ].
	disk put: 'raft/log/note' bytes: #[].
	self assert: self kept digest ~= digest
]

{ #category : #fixtures }
TesseraKeptDirectoryTest >> pathsIn: aDirectory to: aCollection [
	(disk list: aDirectory) do: [ :each | | path |
		path := aDirectory , '/' , each key.
		each value ifTrue: [ self pathsIn: path to: aCollection ] ifFalse: [ aCollection add: path ] ]
]

{ #category : #tests }
TesseraKeptDirectoryTest >> testAnotherVotersDirectoryIsNotRead [
	"Recorded under its own storage, a directory of another voter was put in the place."
	| digest |
	digest := self kept digest.
	self assert: (self kept voterRecordedAs: { 1. 'node-2' utf8Encoded. ByteArray new: 16. 1. digest }) reason equals: #anotherStorage.
	self assert: (self kept voterRecordedAs: { 1. 'node-2' utf8Encoded. nil. 1. digest }) reason equals: #anotherStorage.
	self assert: ((TesseraKeptDirectory on: disk at: 'other' node: 2) voterRecordedAs: (self rowAs: 1 digest: digest)) reason equals: #wiped
]
