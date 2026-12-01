"I am a part of the data directory for one test of TesseraFileStore over real files (TesseraFileStoreOnFilesTest): SystemData's class-side protocol, every path put under a directory of my own (base, store-1, store-2, …), so that the tests of a run, which share manytalk test's scratch data directory (hood item H5), do not meet; and the faults of TesseraMemoryDisk that real files allow: cut:by: by a truncate (the end of an append never written), damage:at: by a replace (a byte flipped), put:bytes: (a file written behind the store's back). A power loss is not among them."
Class {
	#name : #TesseraScratchDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'base' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraScratchDisk class >> fresh [
	"A directory of the data directory that holds nothing yet: the first of store-1, store-2, … whose listing is empty."
	| var count |
	count := 1.
	[ (SystemData list: 'store-' , count printString) isEmpty ] whileFalse: [ count := count + 1 ].
	^ self new setBase: 'store-' , count printString
]

{ #category : #initialization }
TesseraScratchDisk >> setBase: aName [
	base := aName
]

{ #category : #paths }
TesseraScratchDisk >> on: aPath [
	"aPath under my directory; '' my directory itself."
	^ aPath isEmpty ifTrue: [ base ] ifFalse: [ base , '/' , aPath ]
]

{ #category : #files }
TesseraScratchDisk >> append: aPath bytes: someBytes sync: aBoolean [
	^ SystemData append: (self on: aPath) bytes: someBytes sync: aBoolean
]

{ #category : #files }
TesseraScratchDisk >> read: aPath from: anOffset count: aCount [
	^ SystemData read: (self on: aPath) from: anOffset count: aCount
]

{ #category : #files }
TesseraScratchDisk >> sizeOf: aPath [
	^ SystemData sizeOf: (self on: aPath)
]

{ #category : #files }
TesseraScratchDisk >> list: aDirectoryPath [
	^ SystemData list: (self on: aDirectoryPath)
]

{ #category : #files }
TesseraScratchDisk >> delete: aPath [
	^ SystemData delete: (self on: aPath)
]

{ #category : #files }
TesseraScratchDisk >> replace: aPath bytes: someBytes [
	^ SystemData replace: (self on: aPath) bytes: someBytes
]

{ #category : #files }
TesseraScratchDisk >> truncate: aPath to: aSize [
	^ SystemData truncate: (self on: aPath) to: aSize
]

{ #category : #accessing }
TesseraScratchDisk >> bytesOf: aPath [
	"The whole file at aPath."
	^ SystemData read: (self on: aPath) from: 0 count: (self sizeOf: aPath)
]

{ #category : #faults }
TesseraScratchDisk >> cut: aPath by: aCount [
	"The last aCount bytes of aPath never written: a process killed in an append."
	self truncate: aPath to: (self sizeOf: aPath) - aCount.
	^ aPath
]

{ #category : #faults }
TesseraScratchDisk >> damage: aPath at: anOffset [
	"The byte at anOffset (0-based) of aPath flipped."
	| bytes |
	bytes := self bytesOf: aPath.
	self replace: aPath bytes: (bytes copyFrom: 1 to: anOffset) , (ByteArray withAll: { (bytes at: anOffset + 1) bitXor: 255 }) , (bytes copyFrom: anOffset + 2 to: bytes size).
	^ aPath
]

{ #category : #faults }
TesseraScratchDisk >> put: aPath bytes: someBytes [
	"A file written behind the store's back."
	^ self replace: aPath bytes: someBytes
]
