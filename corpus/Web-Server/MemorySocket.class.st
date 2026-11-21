"An in-memory stand-in for NetSocket. It answers the bytes it was created on and records everything written to it, so HTTP parsing and WebSocket framing are tested without a network. It implements the subset of the NetSocket protocol the server classes use: next:timeout:, readUntilDoubleCrlf:timeout:, poll: (always true: the remaining bytes or the end of the data are waiting, unless beSilent made the socket one whose peer never sends), write:, shutdown, close and isOpen."
Class {
	#name : #MemorySocket,
	#superclass : #IdentityObject,
	#instVars : [ 'bytes', 'position', 'written', 'open', 'silent' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
MemorySocket class >> on: aByteArray [
	^ self basicNew setBytes: aByteArray
]

{ #category : #initialization }
MemorySocket >> setBytes: aByteArray [
	bytes := aByteArray.
	position := 1.
	written := ByteWriter new.
	open := true.
	silent := false
]

{ #category : #initialization }
MemorySocket >> beSilent [
	"Behave like a peer that never sends: poll: answers false from now on."
	silent := true
]

{ #category : #reading }
MemorySocket >> poll: milliseconds [
	"Input is always waiting (the remaining bytes, or the end of the data), except on a silent socket."
	^ silent ~~ true
]

{ #category : #reading }
MemorySocket >> hasClosedWithin: milliseconds [
	"As NetSocket's: whether the peer closed; a memory socket's peer closes once a test says so (bePeerClosed), never by itself."
	^ silent == #closed
]

{ #category : #initialization }
MemorySocket >> bePeerClosed [
	"Behave like a peer that has closed the connection: hasClosedWithin: answers true from now on."
	silent := #closed
]

{ #category : #reading }
MemorySocket >> next: count timeout: milliseconds [
	"Exactly count bytes, or a NetError when fewer remain (as NetSocket signals at end of file)."
	| start |
	start := position.
	start + count - 1 > bytes size ifTrue: [ ^ NetError signal: 'connection closed before ', count printString, ' bytes arrived' ].
	position := start + count.
	^ bytes copyFrom: start to: position - 1
]

{ #category : #reading }
MemorySocket >> readUntilDoubleCrlf: maxBytes timeout: milliseconds [
	"The bytes before the first CR LF CR LF, consuming the terminator too; nil when the data ends first."
	| var index |
	index := position.
	[ index + 3 <= bytes size ] whileTrue: [
		((bytes at: index) = 13 and: [ (bytes at: index + 1) = 10 and: [ (bytes at: index + 2) = 13 and: [ (bytes at: index + 3) = 10 ] ] ])
			ifTrue: [ | head |
				head := bytes copyFrom: position to: index - 1.
				position := index + 4.
				^ head ].
		index - position >= maxBytes ifTrue: [ ^ NetError signal: 'request head larger than ', maxBytes printString, ' bytes' ].
		index := index + 1 ].
	^ nil
]

{ #category : #testing }
MemorySocket >> atEnd [
	^ position > bytes size
]

{ #category : #writing }
MemorySocket >> write: aByteArray [
	open ifFalse: [ ^ NetError signal: 'socket is closed' ].
	written nextPutAll: aByteArray
]

{ #category : #accessing }
MemorySocket >> written [
	"Everything written so far, as one ByteArray."
	^ written contents
]

{ #category : #lifecycle }
MemorySocket >> shutdown [
	open := false
]

{ #category : #lifecycle }
MemorySocket >> close [
	open := false
]

{ #category : #testing }
MemorySocket >> isOpen [
	^ open
]
