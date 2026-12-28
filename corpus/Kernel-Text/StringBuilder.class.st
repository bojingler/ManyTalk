"I accumulate text and hand out completed Strings: the mutable builder that pairs with the
immutable String (spec §1.3, §33.1). I am an owned identity object; contents completes a fresh
String value and leaves me usable. I accept the character-sink protocol that printOn: methods
write to (nextPut:, nextPutAll:, print:, display:, <<, cr, tab, space), so printString is a
builder round trip. Characters are stored UTF-8 encoded in a ByteBuffer that grows by
replacement; the primitives keep the encoding in the runtime.

I am the text write stream (decision 6 of the library audit, D174 (6); slice WS-L1c): a String is
a value, so String >> writeStream, String class >> streamContents: and WriteStream on: and with:
a String answer a builder — empty, or holding the String's characters where the form appends to
it —, and WriteStream on: a builder answers the builder itself, emptied. I have a write stream's
protocol for it (space:, tab:, lf, flush, close besides the sink's); reset empties me, as a
classic WriteStream's reset and contents forget what was written. I am no read stream: a
ReadWriteStream over a String is a TextReadWriteStream, which reads back, and ReadWriteStream
refuses a builder."
Class {
	#name : #StringBuilder,
	#superclass : #IdentityObject,
	#instVars : [ 'buffer', 'byteCount', 'characterCount' ],
	#category : 'Kernel-Text'
}

{ #category : #initialization }
StringBuilder >> initialize [
	buffer := ByteBuffer new: 32.
	byteCount := 0.
	characterCount := 0
]

{ #category : #accessing }
StringBuilder >> size [
	"The number of Characters written since the last reset."
	^ characterCount
]

{ #category : #accessing }
StringBuilder >> contents [
	"A completed String of everything written so far. The count is read first: a larger buffer that another
	process puts there meanwhile holds at least so much text."
	| count |
	count := byteCount.
	^ buffer decodeUtf8From: 1 to: count
]

{ #category : #accessing }
StringBuilder >> reset [
	byteCount := 0.
	characterCount := 0
]

{ #category : #writing }
StringBuilder >> nextPut: aCharacter [
	"Append aCharacter (UTF-8 encoded into buffer, growing it when needed)."
	<primitive: #stringBuilderNextPut>
	aCharacter isCharacter ifFalse: [ ^ self error: 'a StringBuilder accepts Characters only' ].
	^ self error: 'the buffer of the StringBuilder, or one of its counts, was changed to something that does not fit'
]

{ #category : #writing }
StringBuilder >> nextPutAll: aString [
	"Append the characters of aString (a String or Symbol; other sequences of Characters
	through nextPut:)."
	<primitive: #stringBuilderNextPutAll>
	aString do: [ :each | self nextPut: each ]
]

{ #category : #writing }
StringBuilder >> print: anObject [
	anObject printOn: self
]

{ #category : #writing }
StringBuilder >> display: anObject [
	anObject displayOn: self
]

{ #category : #writing }
StringBuilder >> << anObject [
	anObject displayOn: self
]

{ #category : #writing }
StringBuilder >> cr [
	self nextPut: Character cr
]

{ #category : #writing }
StringBuilder >> lf [
	self nextPut: Character lf
]

{ #category : #writing }
StringBuilder >> tab [
	self nextPut: Character tab
]

{ #category : #writing }
StringBuilder >> space [
	self nextPut: Character space
]

{ #category : #writing }
StringBuilder >> space: anInteger [
	"Append anInteger spaces (a WriteStream's protocol, Pharo's)."
	anInteger timesRepeat: [ self space ]
]

{ #category : #writing }
StringBuilder >> tab: anInteger [
	"Append anInteger tabs (a WriteStream's protocol, Pharo's)."
	anInteger timesRepeat: [ self tab ]
]

{ #category : #writing }
StringBuilder >> flush [
	"Nothing to write out: everything written is in me (ANSI's <puttableStream>)."
	^ self
]

{ #category : #writing }
StringBuilder >> close [
	"Nothing to release (ANSI's <sequencedStream>): I stay usable."
	^ self
]

{ #category : #writing }
StringBuilder >> nextPutAll: aString times: anInteger [
	anInteger timesRepeat: [ self nextPutAll: aString ]
]

{ #category : #printing }
StringBuilder >> printOn: aStream [
	aStream nextPutAll: 'a StringBuilder('; print: characterCount; nextPutAll: ' characters)'
]
