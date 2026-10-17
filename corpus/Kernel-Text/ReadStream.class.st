"I read the elements of a sequence in order: next, peek, atEnd, and the read protocol of Stream
(upTo:, upToEnd, next:, skip:, peekFor:, skipSeparators), of which I override upTo:, upToEnd and
next: to copy from the underlying sequence instead of collecting element by element. I work
over any indexable sequence, identity collections and values alike: (ReadStream on: 'hello')
reads Characters. Enumeration (do: and everything Iterable derives from it) reads from the
position to the end and consumes; collect: and select: answer lazy streams over me (ADR-010)."
Class {
	#name : #ReadStream,
	#superclass : #PositionableStream,
	#category : 'Kernel-Text'
}

{ #category : #reading }
ReadStream >> next [
	"The next element, or nil at the end."
	self atEnd ifTrue: [ ^ nil ].
	position := position + 1.
	^ collection at: position
]

{ #category : #reading }
ReadStream >> next: anInteger [
	"The next anInteger elements as a sequence of the collection's species."
	| stop |
	stop := (position + anInteger) min: readLimit.
	^ collection copyFrom: position + 1 to: (position := stop)
]

{ #category : #reading }
ReadStream >> peek [
	self atEnd ifTrue: [ ^ nil ].
	^ collection at: position + 1
]

{ #category : #reading }
ReadStream >> upTo: anObject [
	"The elements up to but excluding the next occurrence of anObject, which is skipped; the
	rest of the stream if it does not occur."
	| start |
	start := position + 1.
	[ self atEnd ] whileFalse: [
		self next = anObject ifTrue: [ ^ collection copyFrom: start to: position - 1 ] ].
	^ collection copyFrom: start to: position
]

{ #category : #reading }
ReadStream >> upToEnd [
	| start |
	start := position + 1.
	position := readLimit.
	^ collection copyFrom: start to: readLimit
]
