"I combine reading and writing over one growable sequence: what has been written up to the read
limit can be read back after reset. Writing past the end grows the sequence as WriteStream does.
Unlike my put-only superclass I am iterable (ADR-010): do: supplies the elements from the
position to the read limit and consumes them, and collect: and select: answer lazy streams, so
I restate the four methods WriteStream refuses (next, do:, collect:, select:)."
Class {
	#name : #ReadWriteStream,
	#superclass : #WriteStream,
	#category : 'Kernel-Text'
}

{ #category : #reading }
ReadWriteStream >> next [
	self atEnd ifTrue: [ ^ nil ].
	position := position + 1.
	^ collection at: position
]

{ #category : #reading }
ReadWriteStream >> peek [
	self atEnd ifTrue: [ ^ nil ].
	^ collection at: position + 1
]

{ #category : #reading }
ReadWriteStream >> upToEnd [
	| start |
	start := position + 1.
	position := readLimit.
	^ collection copyFrom: start to: readLimit
]

{ #category : #enumerating }
ReadWriteStream >> do: aBlock [
	"The gettable do: of Stream, which WriteStream refuses: supply the elements from the
	position to the read limit, consuming them."
	[ self atEnd ] whileFalse: [ aBlock value: self next ]
]

{ #category : #enumerating }
ReadWriteStream >> collect: aBlock [
	"The lazy collect: of Stream, which WriteStream refuses."
	^ CollectStream on: self collect: aBlock
]

{ #category : #enumerating }
ReadWriteStream >> select: aBlock [
	"The lazy select: of Stream, which WriteStream refuses."
	^ SelectStream on: self select: aBlock
]

{ #category : #testing }
ReadWriteStream >> isIterable [
	"True again: what was written can be read back, so I honour the contract my put-only
	superclass opts out of."
	^ true
]
