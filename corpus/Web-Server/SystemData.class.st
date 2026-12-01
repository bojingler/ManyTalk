"The data directory of the branch TESSERA (ADR-T01 F row H5; slice tessera-hood-data): the one directory a process may read and write files in through the primitives dataAppend, dataRead, dataSize, dataList, dataDelete, dataReplace and dataTruncate (PRIMITIVES.md). manytalk run --data-dir <dir> grants it — the directory made when it is missing, its canonical path fixed when the process starts —, and manytalk test grants every run a scratch directory of its own, made when the run starts and removed with its files when it ends, which the run's tests and seeds share; every other command grants none (isGranted). TESSERA's file store keeps its Raft log, its term-and-vote record and its checkpoints there (TESSERA sections 2.1, 7.3).

A path is relative to the data directory: one to four names joined by /, each of 1 to 128 ASCII letters, digits, '.', '_' and '-', and neither '.' nor '..' (isValidPath:) — so no absolute path, no way up and no empty name; '' names the data directory itself, which list: alone takes. Anything else signals SystemDataError before the host is asked, and so do an offset, a count or a size that is no SmallInteger of at least 0, and bytes that are neither a ByteArray nor a String. The host checks the path again and keeps every operation inside the directory: a symbolic link anywhere on a path is refused, never followed. Names that differ in case alone are one file on macOS's and Windows' file systems.

The operations, on the class side, each one primitive run on the blocking pool, an external effect refused inside a transaction before effect (section 16.6):
- append:bytes:sync: appends, making the file and its directories when missing; with sync true the file is synced to its device before the answer, and a file it made has its directory entries synced too. Answers the file's new size.
- read:from:count: answers a fresh ByteArray of at most count bytes from the 0-based offset, shorter at the end of the file, empty from its end on; at most 16 MiB a call (maxReadSize), so a larger file is read in parts; a missing file signals.
- sizeOf: answers the file's size, or nil when there is none.
- list: answers the entries of a directory as an Array of Associations, name -> whether it is a directory, sorted by name bytewise; a missing directory answers an empty Array; a name the rules refuse, a link or another kind of entry is left out.
- delete: removes a file and answers true, or false when none was there — no error.
- replace:bytes: replaces the whole file atomically, making its directories when missing: the bytes go to a temporary file beside it (.<name>.replacing-<pid>-<n>), which is synced, renamed over it, and the directory is synced, so that after a crash the file is the old one or the new one, whole. Answers the bytes written. A temporary file a crash left is listed under its name, and the store may delete it.
- truncate:to: shortens the file to size bytes and syncs it — for a torn tail found on open (section 7.3) — and answers the size; a size beyond its end, or a missing file, signals.

A refused or failed operation signals SystemDataError, whose text names the operation and the path."
Class {
	#name : #SystemData,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #limits }
SystemData class >> maxComponents [
	"The most names a data path has."
	^ 4
]

{ #category : #limits }
SystemData class >> maxNameSize [
	"The longest name of a data path, in bytes."
	^ 128
]

{ #category : #limits }
SystemData class >> maxReadSize [
	"The most bytes one read:from:count: answers, 16 MiB; a larger file is read in parts."
	^ 16777216
]

{ #category : #paths }
SystemData class >> isValidName: aString [
	"Whether aString may be a name of a data path: 1 to 128 ASCII letters, digits, '.', '_' and '-', and neither '.' nor '..'."
	(aString isEmpty or: [ aString size > self maxNameSize ]) ifTrue: [ ^ false ].
	(aString = '.' or: [ aString = '..' ]) ifTrue: [ ^ false ].
	^ aString allSatisfy: [ :each | each isLetter or: [ each isDigit or: [ '._-' includes: each ] ] ]
]

{ #category : #paths }
SystemData class >> namesOf: aString [
	"The names of aString split at each $/, empty ones kept: 'a//b' has three, '/a' two."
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

{ #category : #paths }
SystemData class >> isValidPath: aPath [
	"Whether aPath names a file or a directory inside the data directory: a String of one to four valid names joined by $/ (isValidName:). The empty String, the data directory itself, is no such path."
	| names |
	(aPath isString and: [ aPath notEmpty ]) ifFalse: [ ^ false ].
	names := self namesOf: aPath.
	^ names size <= self maxComponents and: [ names allSatisfy: [ :each | self isValidName: each ] ]
]

{ #category : #paths }
SystemData class >> checkPath: aPath for: anOperation [
	"aPath, when it names a file or a directory inside the data directory (isValidPath:); else SystemDataError naming anOperation, before the host is asked."
	(self isValidPath: aPath) ifTrue: [ ^ aPath ].
	^ SystemDataError signal: 'cannot ', anOperation, ' ', aPath printString, ': a data path is relative to the data directory, one to four names joined by /, each of 1 to 128 ASCII letters, digits, ., _ and -, and neither . nor ..'
]

{ #category : #paths }
SystemData class >> checkCount: anInteger named: aName for: anOperation [
	"anInteger, when it is a SmallInteger of at least 0; else SystemDataError naming aName and anOperation."
	((anInteger isKindOf: SmallInteger) and: [ anInteger >= 0 ]) ifTrue: [ ^ anInteger ].
	^ SystemDataError signal: 'cannot ', anOperation, ': ', aName, ' must be a SmallInteger of at least 0'
]

{ #category : #paths }
SystemData class >> checkBytes: anObject for: anOperation [
	"anObject, when it is a ByteArray or a String (whose UTF-8 bytes are written); else SystemDataError naming anOperation."
	((anObject isKindOf: ByteArray) or: [ anObject isString ]) ifTrue: [ ^ anObject ].
	^ SystemDataError signal: 'cannot ', anOperation, ': the bytes must be a ByteArray or a String'
]

{ #category : #primitives }
SystemData class >> failed: anOperation path: aPath [
	"The error of a primitive the host refused or could not perform; its reason does not reach the image (PRIMITIVES.md, Failure), so the text names what it may be."
	^ SystemDataError signal: 'cannot ', anOperation, ' ', aPath printString, ' in the data directory: none is granted (manytalk run --data-dir <dir> grants one, manytalk test a scratch one), or the host refused it (a symbolic link on the path, a directory where a file belongs or a file where a directory does, a missing file, a truncate beyond the end) or failed'
]

{ #category : #primitives }
SystemData class >> primAppend: aPath bytes: aByteArray sync: anInteger [
	"dataAppend: the file's size after the bytes; anInteger 1 syncs the file to its device before the answer, 0 does not."
	<primitive: #dataAppend>
	^ self failed: 'append to' path: aPath
]

{ #category : #primitives }
SystemData class >> primRead: aPath from: anOffset count: aCount [
	"dataRead: a ByteArray of at most aCount bytes from anOffset."
	<primitive: #dataRead>
	^ self failed: 'read' path: aPath
]

{ #category : #primitives }
SystemData class >> primSizeOf: aPath [
	"dataSize: the file's size, or nil."
	<primitive: #dataSize>
	^ self failed: 'size' path: aPath
]

{ #category : #primitives }
SystemData class >> primList: aPath [
	"dataList: a ByteArray of one line per entry, sorted bytewise, a directory's name ending in /."
	<primitive: #dataList>
	^ self failed: 'list' path: aPath
]

{ #category : #primitives }
SystemData class >> primDelete: aPath [
	"dataDelete: 1 when a file was removed, 0 when none was there."
	<primitive: #dataDelete>
	^ self failed: 'delete' path: aPath
]

{ #category : #primitives }
SystemData class >> primReplace: aPath bytes: aByteArray [
	"dataReplace: the bytes written, the file replaced whole."
	<primitive: #dataReplace>
	^ self failed: 'replace' path: aPath
]

{ #category : #primitives }
SystemData class >> primTruncate: aPath to: aSize [
	"dataTruncate: the new size, the file shortened and synced."
	<primitive: #dataTruncate>
	^ self failed: 'truncate' path: aPath
]

{ #category : #files }
SystemData class >> append: aPath bytes: aByteArray sync: aBoolean [
	"Append aByteArray (or a String's UTF-8 bytes) to the file at aPath, making it and its directories when missing; with aBoolean true the file is synced to its device — and a file this made has its directory entries synced — before the answer. Answer the file's new size. SystemDataError for a refused path or bytes, before the host is asked, and for the host's refusal or failure."
	self checkPath: aPath for: 'append to'.
	self checkBytes: aByteArray for: 'append to'.
	^ self primAppend: aPath bytes: aByteArray sync: (aBoolean == true ifTrue: [ 1 ] ifFalse: [ 0 ])
]

{ #category : #files }
SystemData class >> read: aPath from: anOffset count: aCount [
	"A fresh ByteArray of at most aCount bytes of the file at aPath from anOffset, 0-based: shorter at the end of the file, empty from its end on. aCount is at most 16 MiB (maxReadSize); a larger file is read in parts. SystemDataError for a missing file, a refused path, offset or count, or a failure."
	self checkPath: aPath for: 'read'.
	self checkCount: anOffset named: 'the offset' for: 'read'.
	self checkCount: aCount named: 'the count' for: 'read'.
	aCount > self maxReadSize ifTrue: [
		^ SystemDataError signal: 'cannot read ', aPath printString, ': a read answers at most ', self maxReadSize printString, ' bytes (16 MiB)' ].
	^ self primRead: aPath from: anOffset count: aCount
]

{ #category : #files }
SystemData class >> sizeOf: aPath [
	"The size of the file at aPath, or nil when there is none. SystemDataError for a refused path, a directory or a link at it, or a failure."
	self checkPath: aPath for: 'size'.
	^ self primSizeOf: aPath
]

{ #category : #files }
SystemData class >> list: aDirectoryPath [
	"The entries of the directory at aDirectoryPath ('' the data directory itself): an Array of Associations, each name -> whether it is a directory, sorted by name bytewise; empty when there is no such directory. A name the path rules refuse, a symbolic link or another kind of entry is left out. SystemDataError for a refused path, a file or a link on it, or a failure."
	| text |
	aDirectoryPath = '' ifFalse: [ self checkPath: aDirectoryPath for: 'list' ].
	text := (self primList: aDirectoryPath) asString.
	^ (text substrings: (String with: Character lf)) collect: [ :line |
		line last = $/
			ifTrue: [ (line copyFrom: 1 to: line size - 1) -> true ]
			ifFalse: [ line -> false ] ]
]

{ #category : #files }
SystemData class >> delete: aPath [
	"Remove the file at aPath: true when one was removed, false when none was there, which is no error. SystemDataError for a refused path, a directory or a link at it, or a failure."
	self checkPath: aPath for: 'delete'.
	^ (self primDelete: aPath) = 1
]

{ #category : #files }
SystemData class >> replace: aPath bytes: aByteArray [
	"Replace the whole file at aPath with aByteArray (or a String's UTF-8 bytes) atomically, making its directories when missing: the bytes go to a temporary file beside it (.<name>.replacing-<pid>-<n>), which is synced and renamed over the file, and the directory is synced, so that after a crash the file is the old one or the new one, whole. Answer the bytes written. SystemDataError for a refused path or bytes, a directory or a link at the path, or a failure."
	self checkPath: aPath for: 'replace'.
	self checkBytes: aByteArray for: 'replace'.
	^ self primReplace: aPath bytes: aByteArray
]

{ #category : #files }
SystemData class >> truncate: aPath to: aSize [
	"Shorten the file at aPath to aSize bytes and sync it — a torn tail found on open (TESSERA section 7.3) — and answer aSize. SystemDataError for a missing file, a size beyond its end, a refused path or size, or a failure."
	self checkPath: aPath for: 'truncate'.
	self checkCount: aSize named: 'the size' for: 'truncate'.
	^ self primTruncate: aPath to: aSize
]

{ #category : #testing }
SystemData class >> isGranted [
	"Whether this process has a data directory: manytalk run --data-dir, or the scratch one of a manytalk test run."
	^ [ self primList: ''. true ] on: SystemDataError do: [ :error | error return: false ]
]
