"I am the abstract superclass of the streams over an indexable sequence (an identity collection
or a ValueSequence) with a current position and a read limit, under Stream (ADR-010). The
underlying sequence is the stream's own working storage; a ReadStream only reads it, a
WriteStream on an owned collection replaces it with a larger copy when it grows. I add to
Stream what a position makes possible: position:, reset, setToEnd, skip: in both directions,
contents as the whole written or readable sequence (which does not move the position), isEmpty
as the absence of any element at all, and contentsSpecies as the species of the underlying
sequence, so upTo: on a stream over a String answers Strings. Streams are owned identity
objects; they are not boundary-shareable."
Class {
	#name : #PositionableStream,
	#superclass : #Stream,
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
	"Move the position by anInteger, backwards for a negative argument, clamped to the
	readable range."
	self position: ((position + anInteger max: 0) min: readLimit)
]

{ #category : #accessing }
PositionableStream >> close [
	"Nothing to release: the sequence is my own working storage (ANSI's <sequencedStream>)."
	^ self
]

{ #category : #testing }
PositionableStream >> atEnd [
	^ position >= readLimit
]

{ #category : #testing }
PositionableStream >> isEmpty [
	"Whether I hold no element at all (not whether the position is at the end: that is
	atEnd). Not part of the Iterable contract; a courtesy of positionable streams."
	^ readLimit = 0
]

{ #category : #accessing }
PositionableStream >> contents [
	"The whole readable sequence as a new sequence of the collection's species; the position
	does not move (unlike Stream >> contents on a lazy stream)."
	^ collection copyFrom: 1 to: readLimit
]

{ #category : #accessing }
PositionableStream >> contentsSpecies [
	"The species of the underlying sequence: upTo: and next: on a stream over a String answer
	Strings, over an Interval Arrays."
	^ collection species
]
