"I am the byte stream TesseraTce encodes into: nextPut: a byte, nextPutAll: a ByteArray copied in one replaceFrom:to:with:startingAt: — the kernel's primitive byteBufferReplaceFrom (ADR-T01 F row H11), so a byte string of an object version or an entry is copied in one step, a mebibyte in about half a millisecond —, and contents, the bytes written as a ByteArray by one primitive (byteArrayFrom:to:). My buffer doubles as it fills, the old bytes moved by the same primitive."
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

{ #category : #joining }
TesseraByteWriter class >> join: someParts [
	"The ByteArrays (or ByteBuffers) someParts joined into one ByteArray, each part copied by one primitive (byteBufferReplaceFrom, ADR-T01 F row H11). ByteArray's , is ValueSequence's, which adds byte by byte to an OrderedCollection: about 118 steps a byte (measured 2026-12-08), so a log that appends by , grows quadratically in steps."
	| total buffer var at |
	total := someParts inject: 0 into: [ :sum :each | sum + each size ].
	total = 0 ifTrue: [ ^ ByteArray new: 0 ].
	buffer := ByteBuffer new: total.
	at := 0.
	someParts do: [ :each |
		buffer replaceFrom: at + 1 to: at + each size with: each startingAt: 1.
		at := at + each size ].
	^ buffer byteArrayFrom: 1 to: total
]
