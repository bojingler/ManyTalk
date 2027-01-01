"I am a Unicode code point, an immediate value of the privileged #character domain (spec §1.8):
two characters are equal exactly when their code points are equal, and they are ordered by code
point. A surrogate, 16rD800 to 16rDFFF, is a code point as well (§1.11), but a text, which is kept in UTF-8, has
U+FFFD in its place. Characters are created with Character value: or by the literal syntax $a.

What is a letter, and which one is its capital, Unicode says, for every code point and without a
language: $i asUppercase is $I in a Turkish text too. I answer a character for a character, so one whose
other case has several, as $ß has, answers itself; a String has them (String >> asUppercase). The digits are
0 to 9 and the vowels a, e, i, o and u. RuntimeDiagnostics unicodeVersion tells which Unicode. Where a
protocol means A to Z alone, ask for the code point too: each codePoint < 128 and: [ each isLetter ]."
Class {
	#name : #Character,
	#superclass : #Magnitude,
	#kind : #value,
	#domain : #character,
	#type : #immediate,
	#category : 'Kernel-Values'
}

{ #category : #'instance creation' }
Character class >> value: anInteger [
	"The character with code point anInteger (0 to 16r10FFFF)."
	<primitive: #characterFromCodePoint>
	^ self error: 'not a code point: ', anInteger printString
]

{ #category : #'instance creation' }
Character class >> codePoint: anInteger [
	^ self value: anInteger
]

{ #category : #'instance creation' }
Character class >> new [
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
Character class >> digitValue: anInteger [
	"The character for a digit of value anInteger (0-9, then A-Z) in bases up to 36."
	anInteger < 10 ifTrue: [ ^ self value: 48 + anInteger ].
	^ self value: 55 + anInteger
]

{ #category : #constants }
Character class >> cr [
	^ self value: 13
]

{ #category : #constants }
Character class >> lf [
	^ self value: 10
]

{ #category : #constants }
Character class >> tab [
	^ self value: 9
]

{ #category : #constants }
Character class >> space [
	^ self value: 32
]

{ #category : #accessing }
Character >> codePoint [
	<primitive: #characterCodePoint>
	self primitiveFailed
]

{ #category : #accessing }
Character >> value [
	^ self codePoint
]

{ #category : #accessing }
Character >> asInteger [
	^ self codePoint
]

{ #category : #comparing }
Character >> < aCharacter [
	^ self codePoint < aCharacter codePoint
]

{ #category : #testing }
Character >> isCharacter [
	^ true
]

{ #category : #testing }
Character >> isLetter [
	"Whether I am a letter, by Unicode's property Alphabetic: what may begin a name in a method."
	<primitive: #characterProperty>
	^ self primitiveFailed
]

{ #category : #testing }
Character >> isDigit [
	"Whether I am one of 0 to 9; no digit of another script is."
	^ self between: $0 and: $9
]

{ #category : #testing }
Character >> isAlphaNumeric [
	"Whether I am a letter (isLetter) or one of 0 to 9."
	^ self isLetter or: [ self isDigit ]
]

{ #category : #testing }
Character >> isVowel [
	"Whether I am one of a, e, i, o and u, or their capitals: no accented letter is, as in Pharo."
	^ 'aeiouAEIOU' includes: self
]

{ #category : #testing }
Character >> isSeparator [
	| code |
	code := self codePoint.
	^ code = 32 or: [ code = 9 or: [ code = 10 or: [ code = 13 or: [ code = 12 ] ] ] ]
]

{ #category : #testing }
Character >> isUppercase [
	"Whether I am a capital, by Unicode's property Uppercase."
	<primitive: #characterProperty>
	^ self primitiveFailed
]

{ #category : #testing }
Character >> isLowercase [
	"Whether I am a small letter, by Unicode's property Lowercase. A letter may be neither: $中."
	<primitive: #characterProperty>
	^ self primitiveFailed
]

{ #category : #converting }
Character >> asUppercase [
	"My capital, or I myself where there is none or where it has several characters, as that of $ß."
	<primitive: #characterCase>
	^ self primitiveFailed
]

{ #category : #converting }
Character >> asLowercase [
	"My small letter, or I myself where there is none or where it has several characters."
	<primitive: #characterCase>
	^ self primitiveFailed
]

{ #category : #converting }
Character >> digitValue [
	"The value of the receiver as a digit in bases up to 36, or -1."
	self isDigit ifTrue: [ ^ self codePoint - 48 ].
	(self between: $A and: $Z) ifTrue: [ ^ self codePoint - 55 ].
	(self between: $a and: $z) ifTrue: [ ^ self codePoint - 87 ].
	^ -1
]

{ #category : #converting }
Character >> asCharacter [
	^ self
]

{ #category : #converting }
Character >> asString [
	^ String with: self
]

{ #category : #converting }
Character >> asSymbol [
	^ self asString asSymbol
]

{ #category : #printing }
Character >> printOn: aStream [
	aStream nextPut: $$; nextPut: self
]

{ #category : #printing }
Character >> displayString [
	^ self asString
]
