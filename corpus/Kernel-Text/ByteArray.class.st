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
ByteArray class >> withAll: aCollection [
	| buffer var index |
	buffer := ByteBuffer new: aCollection size.
	index := 0.
	aCollection do: [ :each | buffer at: (index := index + 1) put: each ].
	^ buffer asByteArray
]

{ #category : #accessing }
ByteArray >> at: index [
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
