"TesseraRaftNodeTest's cases again, each voter over a TesseraFileStore on a TesseraMemoryDisk of its own, with segments of 300 bytes so that the log rolls over: a restarted voter reopens its store from the disk, as a process does, and a damaged entry is a byte flipped on the disk (TESSERA §2.1)."
Class {
	#name : #TesseraRaftNodeOverFilesTest,
	#superclass : #TesseraRaftNodeTest,
	#instVars : [ 'disks' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #stores }
TesseraRaftNodeOverFilesTest >> damageEntry: anIndex of: aStore [
	"A byte of the record of entry anIndex flipped on aStore's disk."
	| path |
	path := aStore segmentPaths first.
	anIndex = 1 ifFalse: [ ^ self error: 'the tests damage the first entry' ].
	^ aStore disk damage: path at: 30
]

{ #category : #stores }
TesseraRaftNodeOverFilesTest >> newStoreFor: aNode [
	"A file store over aNode's own disk, opened (recovered) from what it holds."
	disks isNil ifTrue: [ disks := Dictionary new ].
	(disks includesKey: aNode) ifFalse: [ disks at: aNode put: TesseraMemoryDisk empty ].
	^ TesseraFileStore node: aNode disk: (disks at: aNode) prefix: 'raft' segmentBytes: 300 quota: 1000000
]

{ #category : #stores }
TesseraRaftNodeOverFilesTest >> reopenStoreOf: anId [
	"After a crash, the store opened again from its disk, as a restarted process opens it."
	^ stores at: anId put: (self newStoreFor: anId)
]

{ #category : #stores }
TesseraRaftNodeOverFilesTest >> damageVoteOf: anId [
	"A byte flipped in both copies of the term-and-vote record on anId's disk, so that neither verifies when the store is opened again."
	(disks at: anId) damage: 'raft/vote-1' at: 15.
	^ (disks at: anId) damage: 'raft/vote-2' at: 15
]

{ #category : #'tests - schedules' }
TesseraRaftNodeOverFilesTest >> schedules [
	"One, and a short one: each start reads and verifies the store."
	^ 1
]

{ #category : #'tests - schedules' }
TesseraRaftNodeOverFilesTest >> scheduleSteps [
	^ 100
]
