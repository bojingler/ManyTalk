"I am a checkpoint on its way from a leader's node to a voter that lacks entries (TesseraNodeLoop send:to:, receive:on:into:), in pieces of pieceBytes: the checkpoints of all homes of a group together may be larger than a frame, and a message that fills the channel for long would keep the heartbeats from the voter, which would then stand for election.

On the sending side (of:number:from:over:) I hold the message's bytes and give one piece after the other as a message of its own, { #piece. my number. the sender. index. count. bytes } (next, atEnd), as long as the channel I was begun on stands (isOver:). On the receiving side (from:) I take the pieces in their order (take:) until I have them all (isWhole), and give the message's bytes (bytes). A piece that does not follow the last one ends me: the leader sends the checkpoint again."
Class {
	#name : #TesseraPieces,
	#superclass : #IdentityObject,
	#instVars : [ 'number', 'sender', 'count', 'position', 'content', 'link' ],
	#category : 'Tessera-Node'
}

{ #category : #bounds }
TesseraPieces class >> pieceBytes [
	"256 KiB: little enough that a heartbeat behind a piece is not late, on a path of 1 MB/s too."
	^ 262144
]

{ #category : #bounds }
TesseraPieces class >> maximumCount [
	"The most pieces of one message: 96 MiB, half as much again as a node's store holds (TesseraNodeMain quota)."
	^ 384
]

{ #category : #'instance creation' }
TesseraPieces class >> of: someBytes number: anInteger from: aNode over: aLink [
	^ self new setBytes: someBytes number: anInteger from: aNode over: aLink
]

{ #category : #'instance creation' }
TesseraPieces class >> from: aPiece [
	"The message that the first piece aPiece begins, or nil where it is none or belongs to too large a one."
	((aPiece at: 4) = 1 and: [ (aPiece at: 5) between: 1 and: self maximumCount ]) ifFalse: [ ^ nil ].
	^ self new setNumber: (aPiece at: 2) from: (aPiece at: 3) count: (aPiece at: 5)
]

{ #category : #initialization }
TesseraPieces >> setBytes: someBytes number: anInteger from: aNode over: aLink [
	content := someBytes.
	number := anInteger.
	sender := aNode.
	link := aLink.
	count := someBytes size + self class pieceBytes - 1 // self class pieceBytes.
	position := 0
]

{ #category : #initialization }
TesseraPieces >> setNumber: anInteger from: aNode count: aCount [
	content := OrderedCollection new.
	number := anInteger.
	sender := aNode.
	count := aCount.
	position := 0
]

{ #category : #sending }
TesseraPieces >> isOver: aLink [
	^ link == aLink
]

{ #category : #sending }
TesseraPieces >> atEnd [
	"Whether every piece was given."
	^ position = count
]

{ #category : #sending }
TesseraPieces >> next [
	"The next piece, as a message of the voters' wire."
	| start |
	start := position * self class pieceBytes + 1.
	position := position + 1.
	^ { #piece. number. sender. position. count. content copyFrom: start to: (start + self class pieceBytes - 1 min: content size) }
]

{ #category : #receiving }
TesseraPieces >> take: aPiece [
	"Whether aPiece is the one that follows; it is mine then."
	((aPiece at: 2) = number and: [ (aPiece at: 3) = sender and: [ (aPiece at: 4) = (position + 1) and: [ (aPiece at: 5) = count ] ] ]) ifFalse: [ ^ false ].
	(aPiece at: 6) size > self class pieceBytes ifTrue: [ ^ false ].
	content add: (aPiece at: 6).
	position := position + 1.
	^ true
]

{ #category : #receiving }
TesseraPieces >> isWhole [
	^ position = count
]

{ #category : #receiving }
TesseraPieces >> bytes [
	"The message's bytes, once I am whole."
	^ TesseraByteWriter join: content
]
