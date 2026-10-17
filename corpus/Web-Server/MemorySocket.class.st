"An in-memory stand-in for NetSocket. It answers the bytes it was created on and records everything written to it, so HTTP parsing and WebSocket framing are tested without a network. It implements the subset of the NetSocket protocol the server classes use: next:timeout:, readUntilDoubleCrlf:timeout:, write:, shutdown, close and isOpen."
Class {
	#name : #MemorySocket,
	#superclass : #Object,
	#instVars : [ 'bytes', 'position', 'written', 'open' ],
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
	open := true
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
	| index |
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
