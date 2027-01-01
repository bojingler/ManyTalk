"I am a Unicode code point, an immediate value of the privileged #character domain (spec §1.8):
two characters are equal exactly when their code points are equal, and they are ordered by code
point. A surrogate, 16rD800 to 16rDFFF, is a code point as well (§1.11), but a text, which is kept in UTF-8, has
U+FFFD in its place. Characters are created with Character value: or by the literal syntax $a; the
classification and case methods cover the ASCII range only."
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
	^ (self between: $a and: $z) or: [ self between: $A and: $Z ]
]

{ #category : #testing }
Character >> isDigit [
	^ self between: $0 and: $9
]

{ #category : #testing }
Character >> isAlphaNumeric [
	"A letter or a digit, by ANSI's ASCII tables until M10's Unicode properties (D168)."
	^ self isLetter or: [ self isDigit ]
]

{ #category : #testing }
Character >> isVowel [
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
	^ self between: $A and: $Z
]

{ #category : #testing }
Character >> isLowercase [
	^ self between: $a and: $z
]

{ #category : #converting }
Character >> asUppercase [
	^ self isLowercase ifTrue: [ Character value: self codePoint - 32 ] ifFalse: [ self ]
]

{ #category : #converting }
Character >> asLowercase [
	^ self isUppercase ifTrue: [ Character value: self codePoint + 32 ] ifFalse: [ self ]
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
