"A voter that was away gets its leader's checkpoints in pieces (TesseraPieces, TesseraNodeLoop sendCheckpoint:to:; §2.1, §6.5.4): the copies of all homes together may be larger than a frame of 16 MiB, and one that was could never arrive, so the voter stayed behind for good. Three loops over real channels in one process, two of whose stores hold the checkpoint; and the pieces by themselves. From the review before the merge with main."
Class {
	#name : #TesseraLargeCheckpointTest,
	#superclass : #TestCase,
	#instVars : [ 'loops' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraLargeCheckpointTest >> tearDown [
	loops isNil ifFalse: [ loops do: [ :each | each isStopped ifFalse: [ each stop ] ] ]
]

{ #category : #helpers }
TesseraLargeCheckpointTest >> loopsWith: someBytes [
	"Three loops, not started, the stores of the first two holding someBytes as the checkpoint of home 1 through entry 40, and that of the third empty."
	| addresses ports |
	addresses := (1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ].
	loops := ((1 to: 3) collect: [ :i | | store |
		store := TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024.
		i < 3 ifTrue: [
			store attach: 0.
			store installSnapshot: someBytes home: 1 cut: 40 term: 1 sum: ((TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16) by: 0.
			store detach: 0 ].
		TesseraNodeLoop address: (addresses at: i) peers: ((1 to: 3) reject: [ :each | each = i ]) group: 'group-large' utf8Encoded store: store home: nil timing: #(300 600 50 8) ]) asArray.
	loops do: [ :each | TesseraTestDeployment equip: each deployment: 'tessera-large' ].
	ports := (loops collect: [ :each | each listenOn: 0 ]) asArray.
	loops do: [ :each | each peerPorts: ports ].
	^ loops
]

{ #category : #tests }
TesseraLargeCheckpointTest >> testACheckpointBeyondAFrameArrives [
	"20 MB, more than a frame, in pieces. The leader goes on being heard meanwhile: it is the first one elected."
	| part bytes third deadline var passes |
	part := (ByteBuffer new: 100000 withAll: 7) asByteArray.
	bytes := TesseraByteWriter join: ((1 to: 200) collect: [ :each | part ]) asOrderedCollection.
	third := (self loopsWith: bytes) last.
	loops do: [ :each | each start ].
	deadline := SystemClock monotonicMillis + 30000.
	passes := 0.
	[ third raft store base = 40 or: [ SystemClock monotonicMillis > deadline ] ] whileFalse: [
		loops do: [ :each | each pass ].
		passes := passes + 1.
		TesseraConnections wait: (loops collect: [ :each | each connections ]) millis: 5 ].
	self assert: third raft store base equals: 40.
	self assert: (third raft store checkpointManifestOf: 1) last = ((TesseraSha384 digestOf: bytes) copyFrom: 1 to: 16)
]

{ #category : #tests }
TesseraLargeCheckpointTest >> testPiecesMakeTheMessage [
	| bytes sent taken |
	bytes := (ByteBuffer new: TesseraPieces pieceBytes * 2 + 5 withAll: 3) asByteArray.
	sent := TesseraPieces of: bytes number: 4 from: 1 over: nil.
	taken := OrderedCollection new.
	[ sent atEnd ] whileFalse: [ taken add: (TesseraPeerWire messageOf: (TesseraPeerWire bytesOf: sent next)) ].
	self assert: taken size equals: 3.
	self assert: (self wholeOf: taken) = bytes.
	self assert: (self wholeOf: { taken first. taken last }) isNil description: 'a piece is missing'.
	self assert: (self wholeOf: { taken at: 2. taken last }) isNil description: 'the beginning is missing'.
	self assert: (self wholeOf: { taken first. taken at: 2. taken at: 2 }) isNil description: 'a piece twice'.
	self assert: (TesseraPieces from: { #piece. 1. 1. 1. TesseraPieces maximumCount + 1. #[1] }) isNil description: 'more than a store holds'
]

{ #category : #helpers }
TesseraLargeCheckpointTest >> wholeOf: somePieces [
	"The bytes that somePieces make, or nil."
	| pieces |
	pieces := TesseraPieces from: somePieces first.
	pieces isNil ifTrue: [ ^ nil ].
	somePieces do: [ :each | (pieces take: each) ifFalse: [ ^ nil ] ].
	^ pieces isWhole ifTrue: [ pieces bytes ] ifFalse: [ nil ]
]
