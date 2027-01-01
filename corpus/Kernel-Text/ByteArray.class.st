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
	"size zero bytes, in one allocation: a new ByteArray holds zeros, and is completed here."
	^ (ByteArray basicNew: size) complete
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
	"The elements of aCollection, Integers from 0 to 255, in one allocation: they are stored into the
	ByteArray under construction (§1.9.1). Nobody but this method has it before it is complete, and a
	store afterwards, by an enumeration that is entered again, is an ImmutableError."
	| bytes var index |
	bytes := ByteArray basicNew: aCollection size.
	index := 0.
	aCollection do: [ :each | bytes basicAt: (index := index + 1) put: each ].
	^ bytes complete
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
	of the joint size, each side copied in one primitive (replaceFrom:to:with:startingAt:), and an empty
	side answers the other. Any other sequence of bytes joins as ValueSequence joins it."
	| size buffer |
	aSequence class == ByteArray ifFalse: [ ^ super , aSequence ].
	aSequence isEmpty ifTrue: [ ^ self ].
	self isEmpty ifTrue: [ ^ aSequence ].
	size := self size.
	buffer := ByteBuffer new: size + aSequence size.
	buffer replaceFrom: 1 to: size with: self startingAt: 1.
	buffer replaceFrom: size + 1 to: size + aSequence size with: aSequence startingAt: 1.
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
