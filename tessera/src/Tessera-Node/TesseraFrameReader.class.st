"I read TesseraFrames from one connection without waiting for them (the TESSERA session's TM3 design, slice 3c): nextPayload answers the next frame's payload once the frame has arrived whole, verified, and nil while it has not, reading what has arrived (NetSocket tesseraPull:, at most a millisecond each time); the header is taken as soon as its four bytes are there, and its length decides how many more bytes the frame needs. So a loop that serves many connections never blocks on one, and never splits a frame as a read under a time limit could (NetSocket next:timeout: signals in the middle of a frame). A frame beyond TesseraFrames' bound or one whose checksum fails is a TesseraFrameError (§7.3), a connection that ended a NetError: either ends the connection. peer is the node id a hello named on the connection (TesseraPeerWire), nil until then."
Class {
	#name : #TesseraFrameReader,
	#superclass : #IdentityObject,
	#instVars : [ 'socket', 'length', 'peer' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraFrameReader class >> on: aSocket [
	^ self new setSocket: aSocket
]

{ #category : #lifecycle }
TesseraFrameReader >> close [
	socket close
]

{ #category : #reading }
TesseraFrameReader >> nextPayload [
	"The next frame's payload once the frame has arrived whole, its checksum verified; nil while it has not. TesseraFrameError for a frame beyond the bound or one that fails its checksum (§7.3), NetError when the connection ended."
	| payload checksum |
	[ socket available >= self wanted ] whileFalse: [ self pull ifFalse: [ ^ nil ] ].
	length isNil ifTrue: [
		length := TesseraFrames lengthOf: (socket take: 4).
		length > TesseraFrames maximumPayload ifTrue: [ ^ TesseraFrameError new signal: 'a frame of ' , length printString , ' bytes is beyond the frame bound' ].
		^ self nextPayload ].
	payload := socket take: length.
	checksum := socket take: 16.
	length := nil.
	^ TesseraFrames verified: payload checksum: checksum
]

{ #category : #accessing }
TesseraFrameReader >> peer [
	^ peer
]

{ #category : #accessing }
TesseraFrameReader >> peer: anId [
	peer := anId
]

{ #category : #private }
TesseraFrameReader >> pull [
	"One more chunk: true when bytes arrived, false when none did within a millisecond; NetError when the connection ended."
	| pulled |
	pulled := socket tesseraPull: 1.
	pulled = #closed ifTrue: [ ^ NetError signal: 'the connection ended' ].
	^ pulled = #data
]

{ #category : #initialization }
TesseraFrameReader >> setSocket: aSocket [
	socket := aSocket.
	length := nil.
	peer := nil
]

{ #category : #accessing }
TesseraFrameReader >> socket [
	^ socket
]

{ #category : #private }
TesseraFrameReader >> wanted [
	"How many buffered bytes the next step needs: a header's four, or the payload and its checksum."
	^ length isNil ifTrue: [ 4 ] ifFalse: [ length + 16 ]
]
