"I am a fixed-size owned sequence of mutable bytes (Integers 0 to 255), the mutable counterpart
of ByteArray (spec §33.1). I am an identity object living in my creator's allocation domain;
asByteArray completes a fresh immutable ByteArray from my contents and asString decodes them as
UTF-8. A WriteStream on me grows me by replacement."
Class {
	#name : #ByteBuffer,
	#superclass : #ArrayedCollection,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #accessing }
ByteBuffer >> at: index [
	^ self basicAt: index
]

{ #category : #accessing }
ByteBuffer >> at: index put: aByte [
	^ self basicAt: index put: aByte
]

{ #category : #accessing }
ByteBuffer >> species [
	^ ByteBuffer
]

{ #category : #converting }
ByteBuffer >> asByteArray [
	^ self byteArrayFrom: 1 to: self size
]

{ #category : #converting }
ByteBuffer >> byteArrayFrom: start to: stop [
	"A completed ByteArray holding the bytes start to stop."
	<primitive: #byteBufferAsByteArray>
	^ SubscriptOutOfBounds signalFor: stop
]

{ #category : #converting }
ByteBuffer >> asString [
	^ self decodeUtf8From: 1 to: self size
]

{ #category : #converting }
ByteBuffer >> decodeUtf8From: start to: stop [
	<primitive: #bytesDecodeUtf8>
	^ SubscriptOutOfBounds signalFor: stop
]

{ #category : #printing }
ByteBuffer >> printOn: aStream [
	aStream nextPutAll: 'a ByteBuffer('.
	self do: [ :each | each printOn: aStream ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]
