"I read the elements of a sequence in order: next, peek, atEnd, upTo:, upToEnd, next:. I work
over any indexable sequence, identity collections and values alike: (ReadStream on: 'hello')
reads Characters."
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
ReadStream >> peekFor: anObject [
	(self atEnd not and: [ self peek = anObject ]) ifTrue: [ position := position + 1. ^ true ].
	^ false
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

{ #category : #reading }
ReadStream >> skipSeparators [
	[ self atEnd not and: [ self peek isSeparator ] ] whileTrue: [ position := position + 1 ]
]

{ #category : #enumerating }
ReadStream >> do: aBlock [
	[ self atEnd ] whileFalse: [ aBlock value: self next ]
]
