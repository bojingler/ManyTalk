"I append elements to an owned, growable sequence: WriteStream on: (Array new: 8) or on a
ByteBuffer. When the sequence is full I replace it with a copy twice the size in the same
allocation domain; contents answers the written prefix as a new sequence of the collection's
species. For text use StringBuilder, which completes immutable Strings; I serve identity
collections and byte buffers. I am a put-only stream and therefore not iterable although I am
a Stream by class (ADR-010, decided 2026-10-17): isIterable answers false, and do:, next,
collect: and select: refuse with shouldNotImplement rather than silently supplying nothing (a
fresh write stream is always atEnd, so an inherited do: or a lazy collect: over it would supply
nothing without a word); the derived protocol (detect:, includes:, ...) fails through do:.
ReadWriteStream, which reads back what was written, restores the contract."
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

{ #category : #reading }
WriteStream >> next [
	"A put-only stream supplies no elements (ADR-010, decided 2026-10-17)."
	^ self shouldNotImplement
]

{ #category : #enumerating }
WriteStream >> do: aBlock [
	"A put-only stream has no elements to supply: it refuses rather than silently supplying
	nothing, so everything Iterable derives from do: fails here too (ADR-010, decided
	2026-10-17). ReadWriteStream restores the gettable do:."
	^ self shouldNotImplement
]

{ #category : #enumerating }
WriteStream >> collect: aBlock [
	"A put-only stream has nothing to transform; refuses like do: (ADR-010, decided
	2026-10-17)."
	^ self shouldNotImplement
]

{ #category : #enumerating }
WriteStream >> select: aBlock [
	"A put-only stream has nothing to filter; refuses like do: (ADR-010, decided 2026-10-17)."
	^ self shouldNotImplement
]

{ #category : #testing }
WriteStream >> isIterable [
	"False: a put-only stream does not honour the Iterable contract, although it is a Stream
	by class."
	^ false
]

{ #category : #private }
WriteStream >> grow [
	| larger |
	larger := collection species new: (collection size * 2 max: 8).
	larger replaceFrom: 1 to: collection size with: collection startingAt: 1.
	collection := larger
]
