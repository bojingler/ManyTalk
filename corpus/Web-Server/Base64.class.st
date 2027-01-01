"Base64 of RFC 4648 section 4: the standard alphabet with = padding, no line breaks. encode: turns a ByteArray into a String; decode: turns a String back into a ByteArray and signals an Error for text that is not canonical Base64. The WebSocket handshake and nothing else in the image depends on it."
Class {
	#name : #Base64,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Web-Server'
}

{ #category : #accessing }
Base64 class >> alphabet [
	^ 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
]

{ #category : #encoding }
Base64 class >> encode: aByteArray [
	| alphabet writer size var index |
	aByteArray isString ifTrue: [ ^ InvalidArgument signal: 'Base64 encode: takes bytes, not a String: send it utf8Encoded first' ].
	alphabet := self alphabet.
	writer := ByteWriter new.
	size := aByteArray size.
	index := 1.
	[ index + 2 <= size ] whileTrue: [ | triple |
		triple := (((aByteArray at: index) bitShift: 16) bitOr: ((aByteArray at: index + 1) bitShift: 8)) bitOr: (aByteArray at: index + 2).
		writer nextPut: (alphabet at: ((triple bitShift: -18) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: ((triple bitShift: -12) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: ((triple bitShift: -6) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: (triple bitAnd: 63) + 1) asInteger.
		index := index + 3 ].
	size - index + 1 = 1 ifTrue: [ | last |
		last := (aByteArray at: index) bitShift: 16.
		writer nextPut: (alphabet at: ((last bitShift: -18) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: ((last bitShift: -12) bitAnd: 63) + 1) asInteger.
		writer nextPut: 61; nextPut: 61 ].
	size - index + 1 = 2 ifTrue: [ | last |
		last := ((aByteArray at: index) bitShift: 16) bitOr: ((aByteArray at: index + 1) bitShift: 8).
		writer nextPut: (alphabet at: ((last bitShift: -18) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: ((last bitShift: -12) bitAnd: 63) + 1) asInteger.
		writer nextPut: (alphabet at: ((last bitShift: -6) bitAnd: 63) + 1) asInteger.
		writer nextPut: 61 ].
	^ writer contents utf8Decoded
]

{ #category : #decoding }
Base64 class >> decode: aString [
	"The bytes aString encodes. Padding may only end the text; any other character outside the alphabet is an error."
	| writer size |
	writer := ByteWriter new.
	size := aString size.
	size \\ 4 = 0 ifFalse: [ ^ self error: 'Base64 text length is not a multiple of four' ].
	1 to: size by: 4 do: [:index | | first second third fourth var value |
		first := self valueOf: (aString at: index).
		second := self valueOf: (aString at: index + 1).
		third := self paddingOrValueOf: (aString at: index + 2).
		fourth := self paddingOrValueOf: (aString at: index + 3).
		(third isNil and: [ fourth notNil ]) ifTrue: [ ^ self error: 'Base64 padding before the end' ].
		((third isNil or: [ fourth isNil ]) and: [ index + 3 < size ]) ifTrue: [ ^ self error: 'Base64 padding before the end' ].
		value := (first bitShift: 18) bitOr: (second bitShift: 12).
		writer nextPut: ((value bitShift: -16) bitAnd: 255).
		third notNil ifTrue: [
			value := value bitOr: (third bitShift: 6).
			writer nextPut: ((value bitShift: -8) bitAnd: 255).
			fourth notNil ifTrue: [
				value := value bitOr: fourth.
				writer nextPut: (value bitAnd: 255) ] ] ].
	^ writer contents
]

{ #category : #private }
Base64 class >> valueOf: aCharacter [
	"The 6-bit value of an alphabet character; an Error for anything else."
	| code |
	code := aCharacter asInteger.
	(code >= 65 and: [ code <= 90 ]) ifTrue: [ ^ code - 65 ].
	(code >= 97 and: [ code <= 122 ]) ifTrue: [ ^ code - 71 ].
	(code >= 48 and: [ code <= 57 ]) ifTrue: [ ^ code + 4 ].
	code = 43 ifTrue: [ ^ 62 ].
	code = 47 ifTrue: [ ^ 63 ].
	^ self error: 'character outside the Base64 alphabet'
]

{ #category : #private }
Base64 class >> paddingOrValueOf: aCharacter [
	"nil for the padding character, else its value."
	aCharacter = $= ifTrue: [ ^ nil ].
	^ self valueOf: aCharacter
]
