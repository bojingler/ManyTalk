"I combine reading and writing over one growable sequence: what has been written up to the read
limit can be read back after reset. Writing past the end grows the sequence as WriteStream does.
Unlike my put-only superclass I am iterable (ADR-010): do: supplies the elements from the
position to the read limit and consumes them, and collect: and select: answer lazy streams, so
I restate the four methods WriteStream refuses (next, do:, collect:, select:). on: and with: a
String answer a TextReadWriteStream, my subclass over an Array of the characters, which reads back
and answers Strings (Pharo's ReadWriteStream on: String new; slice WS-L1c): unlike WriteStream's,
whose text goes to a StringBuilder (D174 (6)), my text must read back. A StringBuilder, which
cannot, is refused with InvalidArgument."
Class {
	#name : #ReadWriteStream,
	#superclass : #WriteStream,
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
ReadWriteStream class >> on: aSequence [
	"A stream writing on aSequence from its start, which reads back what was written. A String, a
	value that cannot be written, answers an empty TextReadWriteStream (Pharo's ReadWriteStream on:
	String new: contents, upToEnd and upTo: answer Strings); a StringBuilder, which does not read
	back, is refused before any effect, and so is a ByteArray."
	aSequence isString ifTrue: [ ^ TextReadWriteStream basicNew on: (Array new: 8) ].
	aSequence class == StringBuilder ifTrue: [ ^ self refuseBuilder ].
	aSequence class == ByteArray ifTrue: [ ^ self refuseByteArray ].
	^ self basicNew on: aSequence
]

{ #category : #'instance creation' }
ReadWriteStream class >> with: aSequence [
	"A stream writing on aSequence after its elements, which it keeps and reads back after reset
	(ANSI). A String answers a TextReadWriteStream holding its characters; a StringBuilder and a
	ByteArray are refused before any effect."
	aSequence isString ifTrue: [ ^ TextReadWriteStream basicNew with: (Array withAll: aSequence) ].
	aSequence class == StringBuilder ifTrue: [ ^ self refuseBuilder ].
	aSequence class == ByteArray ifTrue: [ ^ self refuseByteArray ].
	^ self basicNew with: aSequence
]

{ #category : #private }
ReadWriteStream class >> refuseBuilder [
	^ InvalidArgument signal: 'a StringBuilder does not read back: write on the builder itself, or read back through ReadWriteStream on: String new'
]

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
