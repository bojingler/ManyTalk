"I append elements to an owned, growable sequence: WriteStream on: (Array new: 8) or on a
ByteBuffer. When the sequence is full I replace it with a copy twice the size in the same
allocation domain; contents answers the written prefix as a new sequence of the collection's
species. Text is written on a StringBuilder, which completes immutable Strings: on: and with: a
String or a StringBuilder answer a builder (D174 (6), slice WS-L1c); I serve identity
collections and byte buffers. with: writes after the sequence's elements (ANSI). I am a put-only stream and therefore not iterable although I am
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

{ #category : #'instance creation' }
WriteStream class >> on: aSequence [
	"A stream writing on aSequence from its start. Text is written on a StringBuilder (D174 (6),
	slice WS-L1c): on: a String, which is a value and cannot be written, answers a new, empty
	builder, and on: a StringBuilder answers that builder, emptied, as a classic stream over a
	collection forgets what the collection held; contents completes the String. A ByteArray, a value as
	well, is refused before any effect."
	aSequence isString ifTrue: [ ^ StringBuilder new ].
	aSequence class == StringBuilder ifTrue: [ ^ aSequence reset; yourself ].
	aSequence class == ByteArray ifTrue: [ ^ self refuseByteArray ].
	^ super on: aSequence
]

{ #category : #'instance creation' }
WriteStream class >> with: aSequence [
	"A stream writing on aSequence after its elements, which its contents keeps (ANSI). A String
	answers a StringBuilder holding its characters, a StringBuilder itself (D174 (6)); a ByteArray is
	refused."
	aSequence isString ifTrue: [ ^ StringBuilder new nextPutAll: aSequence; yourself ].
	aSequence class == StringBuilder ifTrue: [ ^ aSequence ].
	aSequence class == ByteArray ifTrue: [ ^ self refuseByteArray ].
	^ self basicNew with: aSequence
]

{ #category : #private }
WriteStream class >> refuseByteArray [
	"The stream was made, and its first nextPut: failed in the middle of growing it."
	^ InvalidArgument signal: 'a ByteArray is a value and cannot be written: take ' , self name , ' on: (ByteBuffer new: 0), and asByteArray of its contents'
]

{ #category : #initialization }
WriteStream >> on: aSequence [
	super on: aSequence.
	readLimit := 0
]

{ #category : #initialization }
WriteStream >> with: aSequence [
	super on: aSequence.
	position := readLimit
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

{ #category : #writing }
WriteStream >> lf [
	self nextPut: Character lf
]

{ #category : #writing }
WriteStream >> space: anInteger [
	"Write anInteger spaces (Pharo's)."
	anInteger timesRepeat: [ self space ]
]

{ #category : #writing }
WriteStream >> tab: anInteger [
	"Write anInteger tabs (Pharo's)."
	anInteger timesRepeat: [ self tab ]
]

{ #category : #writing }
WriteStream >> flush [
	"Nothing to write out: what is written is in the sequence (ANSI's <puttableStream>)."
	^ self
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
