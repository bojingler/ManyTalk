"I am the directory of a voter of a fenced lineage as the deployment keeps it, in place or as a copy (TESSERA §6.4.3, 'A record of what was kept'; TM9's slice 9g4): read, and never written. The digest covers the name, the size and the content of every file in me, the records of term and vote among them, which a voter that is started again writes before it does anything else. So what the identity authority recorded of me tells later whether I still stand as I did (voterRecordedAs:), and a voter whose directory does not is one that could not be read, never one that holds nothing."
Class {
	#name : #TesseraKeptDirectory,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'path', 'node' ],
	#category : 'Tessera-Store'
}

{ #category : #'instance creation' }
TesseraKeptDirectory class >> on: aDisk at: aPath node: aNode [
	"The store of voter aNode under aPath on aDisk."
	^ self new setDisk: aDisk path: aPath node: aNode
]

{ #category : #bounds }
TesseraKeptDirectory class >> partBytes [
	"What I read of a file at a time."
	^ 8388608
]

{ #category : #reading }
TesseraKeptDirectory >> digest [
	"SHA-384 of the canonical encoding of { its path under mine. its size. the digest of each 8 MiB of it } of every file in me, in the order of their paths."
	| names |
	names := OrderedCollection new.
	self addFilesIn: '' to: names.
	^ TesseraSha384 digestOf: (TesseraTce encode: ((names asArray sorted: [ :a :b | a <= b ]) collect: [ :each | self rowOf: each ]) asArray)
]

{ #category : #reading }
TesseraKeptDirectory >> voterOn: aStorage [
	"What I hold, where that is the storage on which the identity authority gave the voter its leases (TesseraFileStore retainedVoter:storage:disk:prefix:)."
	^ TesseraFileStore retainedVoter: node storage: aStorage disk: disk prefix: path
]

{ #category : #reading }
TesseraKeptDirectory >> voterRecordedAs: aRow [
	"What I hold, where aRow, { group. machine. storage. kind. digest } of TesseraLineages keptOf:, says that it is kept, and I still stand as recorded; a voter that could not be read otherwise. I am compared after I was read, so that a change before that is seen. One of kind 3 was copied early (TesseraRetainedVoter copiedEarly)."
	| voter |
	((aRow at: 4) isNil or: [ (aRow at: 4) = 0 ]) ifTrue: [ ^ TesseraRetainedVoter node: node unread: #notRetained ].
	voter := self voterOn: (aRow at: 3).
	(voter isRead and: [ self digest ~= (aRow at: 5) ]) ifTrue: [ ^ TesseraRetainedVoter node: node unread: #changed ].
	^ (aRow at: 4) = 3 ifTrue: [ voter copiedEarly ] ifFalse: [ voter ]
]

{ #category : #private }
TesseraKeptDirectory >> addFilesIn: aDirectory to: someNames [
	(disk list: path , aDirectory) do: [ :each | | name |
		name := aDirectory , '/' , each key.
		each value ifTrue: [ self addFilesIn: name to: someNames ] ifFalse: [ someNames add: name ] ]
]

{ #category : #private }
TesseraKeptDirectory >> rowOf: aName [
	| size parts var offset |
	size := disk sizeOf: path , aName.
	parts := OrderedCollection new.
	offset := 0.
	[ offset < size ] whileTrue: [ | part |
		part := disk read: path , aName from: offset count: (size - offset min: self class partBytes).
		part isEmpty ifTrue: [ ^ TesseraStoreRefused new signal: path , aName , ' grows shorter while it is read' ].
		parts add: (TesseraSha384 digestOf: part).
		offset := offset + part size ].
	^ { aName utf8Encoded. size. parts asArray }
]

{ #category : #initialization }
TesseraKeptDirectory >> setDisk: aDisk path: aPath node: aNode [
	disk := aDisk.
	path := aPath.
	node := aNode
]
