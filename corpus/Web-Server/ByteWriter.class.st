"A growable accumulator of bytes. It relies only on the fixed-size protocol of ByteBuffer (new:, at:, at:put:, size, asByteArray) and freezes what it holds into a ByteArray value on request. Web-Server builds every HTTP response, WebSocket frame, digest and JSON text with it."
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
	| exact |
	exact := ByteBuffer new: count.
	1 to: count do: [:index | exact at: index put: (buffer at: index)].
	^ exact asByteArray
]

{ #category : #writing }
ByteWriter >> nextPut: aByte [
	count = buffer size ifTrue: [ self grow ].
	count := count + 1.
	buffer at: count put: aByte
]

{ #category : #writing }
ByteWriter >> nextPutAll: aByteArray [
	1 to: aByteArray size do: [:index | self nextPut: (aByteArray at: index)]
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
	1 to: count do: [:index | bigger at: index put: (buffer at: index)].
	buffer := bigger
]
