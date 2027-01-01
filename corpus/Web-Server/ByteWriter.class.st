"A growable accumulator of bytes. It fills a ByteBuffer, which it replaces by one of twice the size when it is full, and answers a ByteArray of what it holds on request, in one copy. The buffer stays mine, so a later byte changes no answer. Web-Server builds every HTTP response, WebSocket frame, digest and JSON text with it."
Class {
	#name : #ByteWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'buffer', 'count' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ByteWriter class >> new [
	^ self basicNew initialize
]

{ #category : #initialization }
ByteWriter >> initialize [
	buffer := ByteBuffer new: 256.
	count := 0
]

{ #category : #accessing }
ByteWriter >> size [
	^ count
]

{ #category : #testing }
ByteWriter >> isEmpty [
	^ count = 0
]

{ #category : #accessing }
ByteWriter >> contents [
	"A ByteArray value holding exactly the bytes written so far."
	^ buffer byteArrayFrom: 1 to: count
]

{ #category : #writing }
ByteWriter >> nextPut: aByte [
	count = buffer size ifTrue: [ self grow ].
	count := count + 1.
	buffer at: count put: aByte
]

{ #category : #writing }
ByteWriter >> nextPutAll: aByteArray [
	"Append the bytes of aByteArray, or of another sequence, in one copy."
	| size |
	size := aByteArray size.
	[ count + size > buffer size ] whileTrue: [ self grow ].
	buffer replaceFrom: count + 1 to: count + size with: aByteArray startingAt: 1.
	count := count + size
]

{ #category : #writing }
ByteWriter >> nextPutUtf8: aString [
	self nextPutAll: aString utf8Encoded
]

{ #category : #writing }
ByteWriter >> nextPutCodePoint: anInteger [
	"Append the UTF-8 encoding of one Unicode code point."
	anInteger < 16r80 ifTrue: [ ^ self nextPut: anInteger ].
	anInteger < 16r800 ifTrue: [
		self nextPut: (16rC0 bitOr: (anInteger bitShift: -6)).
		^ self nextPut: (16r80 bitOr: (anInteger bitAnd: 16r3F)) ].
	anInteger < 16r10000 ifTrue: [
		self nextPut: (16rE0 bitOr: (anInteger bitShift: -12)).
		self nextPut: (16r80 bitOr: ((anInteger bitShift: -6) bitAnd: 16r3F)).
		^ self nextPut: (16r80 bitOr: (anInteger bitAnd: 16r3F)) ].
	self nextPut: (16rF0 bitOr: (anInteger bitShift: -18)).
	self nextPut: (16r80 bitOr: ((anInteger bitShift: -12) bitAnd: 16r3F)).
	self nextPut: (16r80 bitOr: ((anInteger bitShift: -6) bitAnd: 16r3F)).
	self nextPut: (16r80 bitOr: (anInteger bitAnd: 16r3F))
]

{ #category : #writing }
ByteWriter >> nextPutUint16: anInteger [
	"Big-endian, as every network protocol in this package wants it."
	self nextPut: ((anInteger bitShift: -8) bitAnd: 255).
	self nextPut: (anInteger bitAnd: 255)
]

{ #category : #writing }
ByteWriter >> nextPutUint32: anInteger [
	self nextPutUint16: ((anInteger bitShift: -16) bitAnd: 16rFFFF).
	self nextPutUint16: (anInteger bitAnd: 16rFFFF)
]

{ #category : #writing }
ByteWriter >> nextPutUint64: anInteger [
	self nextPutUint32: ((anInteger bitShift: -32) bitAnd: 16rFFFFFFFF).
	self nextPutUint32: (anInteger bitAnd: 16rFFFFFFFF)
]

{ #category : #private }
ByteWriter >> grow [
	| bigger |
	bigger := ByteBuffer new: (buffer size * 2 max: 16).
	bigger replaceFrom: 1 to: count with: buffer startingAt: 1.
	buffer := bigger
]
