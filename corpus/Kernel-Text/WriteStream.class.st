"I append elements to an owned, growable sequence: WriteStream on: (Array new: 8) or on a
ByteBuffer. When the sequence is full I replace it with a copy twice the size in the same
allocation domain; contents answers the written prefix as a new sequence of the collection's
species. For text use StringBuilder, which completes immutable Strings; I serve identity
collections and byte buffers."
Class {
	#name : #WriteStream,
	#superclass : #PositionableStream,
	#category : 'Kernel-Text'
}

{ #category : #initialization }
WriteStream >> on: aSequence [
	super on: aSequence.
	readLimit := 0
]

{ #category : #writing }
WriteStream >> nextPut: anObject [
	position = collection size ifTrue: [ self grow ].
	position := position + 1.
	collection at: position put: anObject.
	readLimit := readLimit max: position.
	^ anObject
]

{ #category : #writing }
WriteStream >> nextPutAll: aCollection [
	aCollection do: [ :each | self nextPut: each ].
	^ aCollection
]

{ #category : #writing }
WriteStream >> print: anObject [
	anObject printOn: self
]

{ #category : #writing }
WriteStream >> << anObject [
	anObject displayOn: self
]

{ #category : #writing }
WriteStream >> cr [
	self nextPut: Character cr
]

{ #category : #writing }
WriteStream >> tab [
	self nextPut: Character tab
]

{ #category : #writing }
WriteStream >> space [
	self nextPut: Character space
]

{ #category : #accessing }
WriteStream >> contents [
	^ collection copyFrom: 1 to: readLimit
]

{ #category : #private }
WriteStream >> grow [
	| larger |
	larger := collection species new: (collection size * 2 max: 8).
	larger replaceFrom: 1 to: collection size with: collection startingAt: 1.
	collection := larger
]
