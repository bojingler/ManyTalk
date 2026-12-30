"I am the disk of a voter of a fenced lineage as reconciliation opens it (TESSERA §6.4.3, 'Readable, and unable to serve'; TM9's slice 9e1): what a disk holds (SystemData, or any object with its class-side protocol), read, and never written. A store that opens a directory puts in order what a stopped process left — it cuts a torn tail, deletes segments that a checkpoint covers, writes a second copy that is missing —, and what is retained has to stay as it stood when the voter stopped. So what the store replaces, shortens or deletes I keep in memory, for its own reading alone, and the files stay as they are. An append is refused (TesseraStoreRefused): no voter runs over me."
Class {
	#name : #TesseraRetainedDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'changed' ],
	#category : 'Tessera-Store'
}

{ #category : #'instance creation' }
TesseraRetainedDisk class >> on: aDisk [
	^ self new setDisk: aDisk
]

{ #category : #files }
TesseraRetainedDisk >> append: aPath bytes: someBytes sync: aBoolean [
	^ TesseraStoreRefused new signal: aPath , ' belongs to a voter of a fenced lineage: its state is read and never written'
]

{ #category : #files }
TesseraRetainedDisk >> delete: aPath [
	"From now on aPath is gone for whoever reads through me; answers whether it was there."
	| there |
	there := (self sizeOf: aPath) notNil.
	changed at: aPath put: nil.
	^ there
]

{ #category : #files }
TesseraRetainedDisk >> list: aDirectory [
	"The entries of aDirectory, name -> whether it is a directory, sorted by name: the disk's, less the files deleted, with those replaced that it does not have. A directory of its own that I alone would have made is not listed; no store looks for one."
	| stem names |
	stem := aDirectory isEmpty ifTrue: [ '' ] ifFalse: [ aDirectory , '/' ].
	names := Dictionary new.
	(disk list: aDirectory) do: [ :each | names at: each key put: each value ].
	changed keysAndValuesDo: [ :path :bytes |
		((path startsWith: stem) and: [ path size > stem size ]) ifTrue: [ | name |
			name := path copyFrom: stem size + 1 to: path size.
			(name indexOf: $/) = 0 ifTrue: [
				bytes isNil ifTrue: [ names removeKey: name ifAbsent: [ nil ] ] ifFalse: [ names at: name put: false ] ] ] ].
	^ ((names keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | each -> (names at: each) ]) asArray
]

{ #category : #files }
TesseraRetainedDisk >> read: aPath from: anOffset count: aCount [
	| bytes |
	(changed includesKey: aPath) ifFalse: [ ^ disk read: aPath from: anOffset count: aCount ].
	bytes := (changed at: aPath) ifNil: [ ^ TesseraStoreRefused new signal: aPath , ' was let go as the retained state was opened' ].
	anOffset >= bytes size ifTrue: [ ^ ByteArray new ].
	^ bytes copyFrom: anOffset + 1 to: (anOffset + aCount min: bytes size)
]

{ #category : #files }
TesseraRetainedDisk >> replace: aPath bytes: someBytes [
	changed at: aPath put: someBytes.
	^ someBytes size
]

{ #category : #initialization }
TesseraRetainedDisk >> setDisk: aDisk [
	disk := aDisk.
	changed := Dictionary new
]

{ #category : #files }
TesseraRetainedDisk >> sizeOf: aPath [
	(changed includesKey: aPath) ifFalse: [ ^ disk sizeOf: aPath ].
	^ (changed at: aPath) ifNotNil: [ :bytes | bytes size ]
]

{ #category : #files }
TesseraRetainedDisk >> truncate: aPath to: aSize [
	"aPath's first aSize bytes, read once from the disk in parts of at most 16 MiB (SystemData maxReadSize)."
	| parts var offset |
	parts := OrderedCollection new.
	offset := 0.
	[ offset < aSize ] whileTrue: [ | part |
		part := self read: aPath from: offset count: (aSize - offset min: 16777216).
		part isEmpty ifTrue: [ ^ TesseraStoreRefused new signal: 'cannot shorten ' , aPath , ' beyond its end' ].
		parts add: part.
		offset := offset + part size ].
	changed at: aPath put: (TesseraByteWriter join: parts asArray).
	^ aSize
]
