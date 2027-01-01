"I am a fixed-size owned sequence of mutable bytes (Integers 0 to 255), the mutable counterpart
of ByteArray (spec §33.1). I am an identity object living in my creator's allocation domain;
asByteArray completes a fresh immutable ByteArray from my contents and asString decodes them as
UTF-8. A WriteStream on me grows me by replacement.
replaceFrom:to:with:startingAt: copies bytes from a ByteArray or a ByteBuffer, myself included,
in one primitive (ADR-T01 F row H11), with the result of the inherited loop for every input:
the loop copies forward, index by index, so an overlapping range of mine is copied as it copies
it. The copies I inherit, copyFrom:to: and , among them, fill a fresh ByteBuffer through it."
Class {
	#name : #ByteBuffer,
	#superclass : #ArrayedCollection,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #accessing }
ByteBuffer >> at: index [
	"The byte at index; see Array >> at:."
	<primitive: #elementAt>
	^ self basicAt: index
]

{ #category : #accessing }
ByteBuffer >> at: index put: aByte [
	"See Array >> at:put:."
	<primitive: #elementAtPut>
	^ self basicAt: index put: aByte
]

{ #category : #accessing }
ByteBuffer >> species [
	^ ByteBuffer
]

{ #category : #copying }
ByteBuffer >> replaceFrom: start to: stop with: replacement startingAt: replacementStart [
	"Replace my bytes start to stop with replacement's from replacementStart, in one primitive
	when replacement is a ByteArray, another ByteBuffer or myself and every index lies in bounds.
	The result is the inherited loop's for every input, overlapping ranges of mine included: the
	loop copies forward, index by index, each read seeing the stores before it. An empty range,
	stop < start, changes nothing. Anything else runs the loop, which signals what it signals."
	<primitive: #byteBufferReplaceFrom>
	^ super replaceFrom: start to: stop with: replacement startingAt: replacementStart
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
