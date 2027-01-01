"I am an immutable sequence of bytes (Integers 0 to 255), a value of the privileged #bytes
domain (spec §1.8, ADR-004): two byte arrays are equal exactly when their bytes are equal. The
literal #[1 2 3] denotes a ByteArray. Mutable bytes live in a ByteBuffer, whose asByteArray
completes a fresh ByteArray; asString decodes the receiver as UTF-8. copyFrom:to: answers a
fresh ByteArray of a range of my bytes in one primitive (ADR-T01 F row H11), and a ByteBuffer
copies mine with replaceFrom:to:with:startingAt:, in one primitive too."
Class {
	#name : #ByteArray,
	#superclass : #ValueSequence,
	#kind : #value,
	#domain : #bytes,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
ByteArray class >> new [
	^ #[]
]

{ #category : #'instance creation' }
ByteArray class >> new: size [
	"size zero bytes."
	^ (ByteBuffer new: size) asByteArray
]

{ #category : #'instance creation' }
ByteArray class >> with: aByte [
	^ self withAll: (Array with: aByte)
]

{ #category : #'instance creation' }
ByteArray class >> with: firstByte with: secondByte [
	^ self withAll: (Array with: firstByte with: secondByte)
]

{ #category : #'instance creation' }
ByteArray class >> with: firstByte with: secondByte with: thirdByte [
	^ self withAll: (Array with: firstByte with: secondByte with: thirdByte)
]

{ #category : #'instance creation' }
ByteArray class >> with: firstByte with: secondByte with: thirdByte with: fourthByte [
	^ self withAll: (Array with: firstByte with: secondByte with: thirdByte with: fourthByte)
]

{ #category : #'instance creation' }
ByteArray class >> withAll: aCollection [
	| buffer var index |
	buffer := ByteBuffer new: aCollection size.
	index := 0.
	aCollection do: [ :each | buffer at: (index := index + 1) put: each ].
	^ buffer asByteArray
]

{ #category : #accessing }
ByteArray >> at: index [
	"The byte at index; see Array >> at:."
	<primitive: #elementAt>
	^ self basicAt: index
]

{ #category : #accessing }
ByteArray >> size [
	^ self basicSize
]

{ #category : #accessing }
ByteArray >> species [
	^ ByteArray
]

{ #category : #copying }
ByteArray >> , aSequence [
	"A ByteArray of my bytes followed by aSequence's. Two ByteArrays are joined into a ByteBuffer
	of the joint size, byte by byte through the indexed-slot primitives, and an empty side answers
	the other (slice WS-K68 in WS-L1c: 16 interpreter steps a byte, where ValueSequence's , took
	118; ByteBuffer's replaceFrom:to:with:startingAt:, one primitive since TESSERA's slice
	tessera-hood-bytes, would make the cost constant). Any other sequence of bytes joins as
	ValueSequence joins it."
	| size buffer |
	aSequence class == ByteArray ifFalse: [ ^ super , aSequence ].
	aSequence isEmpty ifTrue: [ ^ self ].
	self isEmpty ifTrue: [ ^ aSequence ].
	size := self size.
	buffer := ByteBuffer new: size + aSequence size.
	1 to: size do: [ :index | buffer basicAt: index put: (self basicAt: index) ].
	1 to: aSequence size do: [ :index | buffer basicAt: size + index put: (aSequence basicAt: index) ].
	^ buffer asByteArray
]

{ #category : #testing }
ByteArray >> isByteArray [
	^ true
]

{ #category : #converting }
ByteArray >> asByteArray [
	^ self
]

{ #category : #converting }
ByteArray >> asString [
	"The String whose UTF-8 encoding the receiver is; invalid sequences decode to U+FFFD."
	^ self decodeUtf8From: 1 to: self size
]

{ #category : #converting }
ByteArray >> utf8Decoded [
	^ self asString
]

{ #category : #converting }
ByteArray >> decodeUtf8From: start to: stop [
	<primitive: #bytesDecodeUtf8>
	^ SubscriptOutOfBounds signalFor: stop
]

{ #category : #copying }
ByteArray >> copyFrom: start to: stop [
	"A fresh ByteArray of my bytes start to stop, empty for stop = start - 1, in one primitive.
	Anything else runs the inherited method: a stop further below start answers an empty
	ByteArray, a bound outside my bytes signals SubscriptOutOfBounds."
	<primitive: #byteArrayCopyFrom>
	^ super copyFrom: start to: stop
]

{ #category : #converting }
ByteArray >> asByteBuffer [
	| buffer |
	buffer := ByteBuffer new: self size.
	buffer replaceFrom: 1 to: self size with: self startingAt: 1.
	^ buffer
]

{ #category : #printing }
ByteArray >> printOn: aStream [
	aStream nextPutAll: '#['.
	self do: [ :each | each printOn: aStream ] separatedBy: [ aStream space ].
	aStream nextPut: $]
]
