"I am the byte stream TesseraTce encodes into: nextPut: a byte, nextPutAll: a ByteArray copied in one replaceFrom:to:with:startingAt: — a byte string of an object version or an entry is copied once, not a byte at a time through a stream —, and contents, the bytes written as a ByteArray by one primitive (byteArrayFrom:to:). My buffer doubles as it fills. The kernel has no bulk copy primitive for bytes yet, so a copy is still a loop of the image's; a candidate for the hood list (ADR-T01 F) once entries of a mebibyte matter."
Class {
	#name : #TesseraByteWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'buffer', 'size' ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraByteWriter class >> new [
	^ self basicNew setCapacity: 64
]

{ #category : #accessing }
TesseraByteWriter >> contents [
	"The bytes written, as a ByteArray."
	size = 0 ifTrue: [ ^ ByteArray new: 0 ].
	^ buffer byteArrayFrom: 1 to: size
]

{ #category : #writing }
TesseraByteWriter >> grow: aMinimum [
	| larger |
	larger := ByteBuffer new: (aMinimum max: buffer size * 2).
	larger replaceFrom: 1 to: size with: buffer startingAt: 1.
	buffer := larger
]

{ #category : #writing }
TesseraByteWriter >> nextPut: aByte [
	size = buffer size ifTrue: [ self grow: size + 1 ].
	size := size + 1.
	buffer at: size put: aByte.
	^ aByte
]

{ #category : #writing }
TesseraByteWriter >> nextPutAll: someBytes [
	size + someBytes size > buffer size ifTrue: [ self grow: size + someBytes size ].
	buffer replaceFrom: size + 1 to: size + someBytes size with: someBytes startingAt: 1.
	size := size + someBytes size.
	^ someBytes
]

{ #category : #initialization }
TesseraByteWriter >> setCapacity: anInteger [
	buffer := ByteBuffer new: anInteger.
	size := 0
]

{ #category : #accessing }
TesseraByteWriter >> size [
	^ size
]
