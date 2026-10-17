"I am the abstract superclass of the streams over an indexable sequence (an identity collection
or a ValueSequence) with a current position and a read limit. The underlying sequence is the
stream's own working storage; a ReadStream only reads it, a WriteStream on an owned collection
replaces it with a larger copy when it grows. Streams are owned identity objects; they are not
boundary-shareable."
Class {
	#name : #PositionableStream,
	#superclass : #IdentityObject,
	#instVars : [ 'collection', 'position', 'readLimit' ],
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
PositionableStream class >> on: aSequence [
	^ self basicNew on: aSequence
]

{ #category : #initialization }
PositionableStream >> on: aSequence [
	collection := aSequence.
	position := 0.
	readLimit := aSequence size
]

{ #category : #accessing }
PositionableStream >> position [
	^ position
]

{ #category : #accessing }
PositionableStream >> position: anInteger [
	(anInteger between: 0 and: readLimit) ifFalse: [ ^ SubscriptOutOfBounds signalFor: anInteger ].
	position := anInteger
]

{ #category : #accessing }
PositionableStream >> reset [
	position := 0
]

{ #category : #accessing }
PositionableStream >> setToEnd [
	position := readLimit
]

{ #category : #accessing }
PositionableStream >> skip: anInteger [
	self position: ((position + anInteger max: 0) min: readLimit)
]

{ #category : #testing }
PositionableStream >> atEnd [
	^ position >= readLimit
]

{ #category : #testing }
PositionableStream >> isEmpty [
	^ readLimit = 0
]

{ #category : #accessing }
PositionableStream >> contents [
	^ collection copyFrom: 1 to: readLimit
]
