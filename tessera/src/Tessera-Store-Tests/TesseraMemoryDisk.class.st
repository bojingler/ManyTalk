"I am a disk in memory for TesseraFileStore's tests: SystemData's class-side protocol (append:bytes:sync:, read:from:count:, sizeOf:, list:, delete:, replace:bytes:, truncate:to:) and its path rules (one to four names joined by /, each of letters, digits, '.', '_' and '-', neither '.' nor '..'), over a Dictionary of files, directories implied by the paths. I keep apart what a process has written (files) and what has reached the device (durable): an append with sync, a replace and a truncate are durable at once, an append without sync only once synced. Faults a test injects: cut:by: (the end of an append never written, as when a process is killed in it), damage:at: (a byte flipped), powerLoss (what was not synced is gone), put:bytes: (a file written behind the store's back)."
Class {
	#name : #TesseraMemoryDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'files', 'durable' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraMemoryDisk class >> empty [
	^ self new setUp
]

{ #category : #files }
TesseraMemoryDisk >> append: aPath bytes: someBytes sync: aBoolean [
	"A file's bytes are replaced by a copy joined by primitive copies (TesseraByteWriter join:): ByteArray's , adds byte by byte, which made a long log's appends quadratic in steps."
	self checkPath: aPath.
	files at: aPath put: (TesseraByteWriter join: { files at: aPath ifAbsent: [ ByteArray new ]. someBytes }).
	aBoolean ifTrue: [ durable at: aPath put: (files at: aPath) ].
	^ (files at: aPath) size
]

{ #category : #accessing }
TesseraMemoryDisk >> bytesOf: aPath [
	^ files at: aPath
]

{ #category : #paths }
TesseraMemoryDisk >> checkPath: aPath [
	"aPath when SystemData's rules take it, else an Error before anything is touched."
	| names |
	(aPath isString and: [ aPath notEmpty ]) ifFalse: [ ^ Error signal: 'cannot use ' , aPath printString , ': no data path' ].
	names := self namesOf: aPath.
	(names size <= 4 and: [ names allSatisfy: [ :each | each notEmpty and: [ each size <= 128 and: [ each ~= '.' and: [ each ~= '..' and: [ each allSatisfy: [ :c | (c codePoint < 128 and: [ c isAlphaNumeric ]) or: [ '._-' includes: c ] ] ] ] ] ] ] ]) ifFalse: [ ^ Error signal: 'cannot use ' , aPath printString , ': no data path' ].
	^ aPath
]

{ #category : #faults }
TesseraMemoryDisk >> cut: aPath by: aCount [
	"The last aCount bytes of aPath never written: a process killed in an append."
	| bytes |
	bytes := files at: aPath.
	files at: aPath put: (bytes copyFrom: 1 to: bytes size - aCount).
	durable at: aPath put: (files at: aPath).
	^ aPath
]

{ #category : #faults }
TesseraMemoryDisk >> damage: aPath at: anOffset [
	"The byte at anOffset (0-based) of aPath flipped, on the device too."
	| bytes |
	bytes := files at: aPath.
	files at: aPath put: (bytes copyFrom: 1 to: anOffset) , (ByteArray withAll: { (bytes at: anOffset + 1) bitXor: 255 }) , (bytes copyFrom: anOffset + 2 to: bytes size).
	durable at: aPath put: (files at: aPath).
	^ aPath
]

{ #category : #files }
TesseraMemoryDisk >> delete: aPath [
	self checkPath: aPath.
	(files includesKey: aPath) ifFalse: [ ^ false ].
	files removeKey: aPath.
	durable removeKey: aPath ifAbsent: [ nil ].
	^ true
]

{ #category : #files }
TesseraMemoryDisk >> list: aDirectory [
	"The entries of aDirectory ('' the root): name -> whether it is a directory, sorted by name."
	| stem names |
	stem := aDirectory isEmpty ifTrue: [ '' ] ifFalse: [ (self checkPath: aDirectory) , '/' ].
	names := Dictionary new.
	files keys do: [ :each |
		((each beginsWith: stem) and: [ each size > stem size ]) ifTrue: [ | rest slash |
			rest := each copyFrom: stem size + 1 to: each size.
			slash := rest indexOf: $/.
			slash = 0
				ifTrue: [ names at: rest put: false ]
				ifFalse: [ names at: (rest copyFrom: 1 to: slash - 1) put: true ] ] ].
	^ ((names keys sorted: [ :a :b | a <= b ]) collect: [ :each | each -> (names at: each) ]) asArray
]

{ #category : #paths }
TesseraMemoryDisk >> namesOf: aString [
	| names var start |
	names := OrderedCollection new.
	start := 1.
	1 to: aString size do: [ :index |
		(aString at: index) = $/ ifTrue: [
			names add: (aString copyFrom: start to: index - 1).
			start := index + 1 ] ].
	names add: (aString copyFrom: start to: aString size).
	^ names
]

{ #category : #faults }
TesseraMemoryDisk >> powerLoss [
	"Only what reached the device is left."
	files := Dictionary new.
	durable keysAndValuesDo: [ :path :bytes | files at: path put: bytes ]
]

{ #category : #faults }
TesseraMemoryDisk >> put: aPath bytes: someBytes [
	"A file written behind the store's back, durable."
	^ self replace: aPath bytes: someBytes
]

{ #category : #files }
TesseraMemoryDisk >> read: aPath from: anOffset count: aCount [
	| bytes |
	self checkPath: aPath.
	bytes := files at: aPath ifAbsent: [ ^ Error signal: 'cannot read ' , aPath printString , ': no such file' ].
	anOffset >= bytes size ifTrue: [ ^ ByteArray new ].
	^ bytes copyFrom: anOffset + 1 to: (anOffset + aCount min: bytes size)
]

{ #category : #files }
TesseraMemoryDisk >> replace: aPath bytes: someBytes [
	self checkPath: aPath.
	files at: aPath put: someBytes.
	durable at: aPath put: someBytes.
	^ someBytes size
]

{ #category : #initialization }
TesseraMemoryDisk >> setUp [
	files := Dictionary new.
	durable := Dictionary new
]

{ #category : #files }
TesseraMemoryDisk >> sizeOf: aPath [
	self checkPath: aPath.
	^ (files includesKey: aPath) ifTrue: [ (files at: aPath) size ] ifFalse: [ nil ]
]

{ #category : #files }
TesseraMemoryDisk >> truncate: aPath to: aSize [
	| bytes |
	self checkPath: aPath.
	bytes := files at: aPath ifAbsent: [ ^ Error signal: 'cannot truncate ' , aPath printString , ': no such file' ].
	aSize > bytes size ifTrue: [ ^ Error signal: 'cannot truncate ' , aPath printString , ' beyond its end' ].
	files at: aPath put: (bytes copyFrom: 1 to: aSize).
	durable at: aPath put: (files at: aPath).
	^ aSize
]
