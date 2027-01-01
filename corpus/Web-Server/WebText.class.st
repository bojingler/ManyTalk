"String helpers the HTTP classes need, written against the smallest String protocol (size, at:, copyFrom:to:, concatenation) so they do not depend on any particular kernel extension. All methods are class-side."
Class {
	#name : #WebText,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Web-Server'
}

{ #category : #splitting }
WebText class >> split: aString on: aCharacter [
	"The pieces between occurrences of aCharacter, as an Array of Strings; empty pieces are kept."
	| pieces var start |
	pieces := OrderedCollection new.
	start := 1.
	1 to: aString size do: [:index |
		(aString at: index) = aCharacter ifTrue: [
			pieces add: (aString copyFrom: start to: index - 1).
			start := index + 1 ]].
	pieces add: (aString copyFrom: start to: aString size).
	^ pieces asArray
]

{ #category : #splitting }
WebText class >> lines: aString [
	"The lines of aString separated by LF, each without a trailing CR; a trailing line terminator does not produce an empty last line."
	| lines |
	lines := OrderedCollection new.
	(self split: aString on: (Character value: 10)) do: [:line |
		| var trimmed |
		trimmed := line.
		(trimmed size > 0 and: [ (trimmed at: trimmed size) asInteger = 13 ]) ifTrue: [ trimmed := trimmed copyFrom: 1 to: trimmed size - 1 ].
		lines add: trimmed].
	(lines size > 0 and: [ (lines at: lines size) size = 0 ]) ifTrue: [ lines removeLast ].
	^ lines asArray
]

{ #category : #trimming }
WebText class >> trim: aString [
	"aString without leading and trailing spaces, tabs, carriage returns and line feeds."
	| var start var end |
	start := 1.
	end := aString size.
	[ start <= end and: [ self isBlankCode: (aString at: start) asInteger ] ] whileTrue: [ start := start + 1 ].
	[ end >= start and: [ self isBlankCode: (aString at: end) asInteger ] ] whileTrue: [ end := end - 1 ].
	^ aString copyFrom: start to: end
]

{ #category : #private }
WebText class >> isBlankCode: code [
	^ code = 32 or: [ code = 9 or: [ code = 13 or: [ code = 10 ] ] ]
]

{ #category : #searching }
WebText class >> indexOf: aCharacter in: aString startingAt: start [
	"The index of the first aCharacter at or after start, or 0."
	start to: aString size do: [:index | (aString at: index) = aCharacter ifTrue: [ ^ index ]].
	^ 0
]

{ #category : #searching }
WebText class >> indexOf: aSubstring in: aString [
	"The index at which aSubstring first occurs in aString, or 0."
	| last |
	aSubstring size = 0 ifTrue: [ ^ 1 ].
	last := aString size - aSubstring size + 1.
	1 to: last do: [:start |
		(self does: aString at: start match: aSubstring) ifTrue: [ ^ start ]].
	^ 0
]

{ #category : #private }
WebText class >> does: aString at: start match: aSubstring [
	1 to: aSubstring size do: [:offset |
		(aString at: start + offset - 1) = (aSubstring at: offset) ifFalse: [ ^ false ]].
	^ true
]

{ #category : #searching }
WebText class >> does: aString startWith: aPrefix [
	aPrefix size > aString size ifTrue: [ ^ false ].
	^ self does: aString at: 1 match: aPrefix
]

{ #category : #searching }
WebText class >> includesToken: aToken in: aHeaderValue [
	"Whether the comma-separated header value lists aToken, comparing case-insensitively (as Connection: keep-alive, Upgrade needs)."
	aHeaderValue isNil ifTrue: [ ^ false ].
	(self split: aHeaderValue on: (Character value: 44)) do: [:piece |
		(self lowercase: (self trim: piece)) = (self lowercase: aToken) ifTrue: [ ^ true ]].
	^ false
]

{ #category : #converting }
WebText class >> lowercase: aString [
	"aString with A to Z as a to z and every other character as it is: HTTP compares the names of its headers, schemes and hosts so (RFC 9110 section 5.1, RFC 3986 section 6.2.2.1). asLowercase knows other letters, and makes a k of the Kelvin sign."
	^ aString collect: [ :each | (each between: $A and: $Z) ifTrue: [ each asLowercase ] ifFalse: [ each ] ]
]

{ #category : #converting }
WebText class >> parseDecimal: aString [
	"The non-negative integer the decimal digits of aString denote, or nil if aString is empty or holds anything else."
	| var value |
	aString size = 0 ifTrue: [ ^ nil ].
	value := 0.
	1 to: aString size do: [:index | | code |
		code := (aString at: index) asInteger.
		(code >= 48 and: [ code <= 57 ]) ifFalse: [ ^ nil ].
		value := value * 10 + (code - 48)].
	^ value
]

{ #category : #converting }
WebText class >> percentDecode: aString [
	"aString with every %XX replaced by the byte it denotes, decoded as UTF-8; a malformed escape is kept literally."
	| writer var index size |
	writer := ByteWriter new.
	index := 1.
	size := aString size.
	[ index <= size ] whileTrue: [ | code |
		code := (aString at: index) asInteger.
		(code = 37 and: [ index + 2 <= size ])
			ifTrue: [ | high low |
				high := self hexValueOfCode: (aString at: index + 1) asInteger.
				low := self hexValueOfCode: (aString at: index + 2) asInteger.
				(high notNil and: [ low notNil ])
					ifTrue: [
						writer nextPut: (high bitShift: 4) + low.
						index := index + 3 ]
					ifFalse: [
						writer nextPutCodePoint: code.
						index := index + 1 ] ]
			ifFalse: [
				writer nextPutCodePoint: code.
				index := index + 1 ] ].
	^ writer contents utf8Decoded
]

{ #category : #private }
WebText class >> hexValueOfCode: code [
	(code >= 48 and: [ code <= 57 ]) ifTrue: [ ^ code - 48 ].
	(code >= 97 and: [ code <= 102 ]) ifTrue: [ ^ code - 87 ].
	(code >= 65 and: [ code <= 70 ]) ifTrue: [ ^ code - 55 ].
	^ nil
]
