"I am what ReadWriteStream on: and with: a String answer (slice WS-L1c, Pharo's ReadWriteStream
on: String new): a ReadWriteStream over an owned Array of the characters written — a String is a
value and cannot be written —, whose contents, upToEnd, upTo:, next: and nextLine answer Strings.
with: keeps the String's characters, reset reads from the start, and contents keeps what was
written, as a classic read-write stream over a String does. I accept Characters only. A plain
WriteStream over a String is a StringBuilder (D174 (6)), which does not read back; I do."
Class {
	#name : #TextReadWriteStream,
	#superclass : #ReadWriteStream,
	#category : 'Kernel-Text'
}

{ #category : #writing }
TextReadWriteStream >> nextPut: aCharacter [
	"Write aCharacter; InvalidArgument for anything else, before any effect."
	aCharacter isCharacter ifFalse: [
		^ InvalidArgument signal: 'a text stream accepts Characters only' ].
	^ super nextPut: aCharacter
]

{ #category : #accessing }
TextReadWriteStream >> contents [
	"Everything written, up to the read limit, as a String; the position does not move."
	^ self stringFrom: 1 to: readLimit
]

{ #category : #reading }
TextReadWriteStream >> upToEnd [
	"The characters from the position to the read limit, consumed, as a String."
	| start |
	start := position + 1.
	position := readLimit.
	^ self stringFrom: start to: readLimit
]

{ #category : #accessing }
TextReadWriteStream >> contentsSpecies [
	"String: upTo:, next: and nextLine answer Strings."
	^ String
]

{ #category : #private }
TextReadWriteStream >> stringFrom: start to: stop [
	"The characters at start to stop as a String, written from the collection straight into a
	builder: one copy, no intermediate Array."
	| builder |
	builder := StringBuilder new.
	start to: stop do: [ :index | builder nextPut: (collection at: index) ].
	^ builder contents
]
