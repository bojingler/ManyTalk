"What is a letter, and upper and lower case, by Unicode for every code point and without a language
(Foundation §1.11; Pharo's for all letters): Character answers a character for a character, a String may
change its length, and comparing without case takes what is one text in small letters and in capitals."
Class {
	#name : #LetterTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
LetterTest >> testAsciiAnswersAsItsTables [
	"Every code point of ASCII as its definition by A to Z has it."
	0 to: 127 do: [ :code | | each small capital |
		each := Character value: code.
		small := code between: 97 and: 122.
		capital := code between: 65 and: 90.
		self assert: each isLetter = (small or: [ capital ]) description: code.
		self assert: each isLowercase = small description: code.
		self assert: each isUppercase = capital description: code.
		self assert: each asUppercase codePoint = (small ifTrue: [ code - 32 ] ifFalse: [ code ]) description: code.
		self assert: each asLowercase codePoint = (capital ifTrue: [ code + 32 ] ifFalse: [ code ]) description: code.
		self assert: each asString asUppercase = each asUppercase asString description: code.
		self assert: each asString asLowercase = each asLowercase asString description: code ]
]

{ #category : #tests }
LetterTest >> testLettersOfEveryScript [
	'éßñαж' do: [ :each |
		self assert: (each isLetter and: [ each isLowercase and: [ each isUppercase not ] ]) description: each ].
	'ÉÑΑЖ' do: [ :each |
		self assert: (each isLetter and: [ each isUppercase and: [ each isLowercase not ] ]) description: each ].
	'中אअ' do: [ :each |
		self assert: (each isLetter and: [ (each isUppercase or: [ each isLowercase ]) not ]) description: each ].
	'5٣_ €×·😀' do: [ :each | self deny: each isLetter description: each ].
	self assert: $é isAlphaNumeric.
	self deny: $٣ isDigit description: 'the digits are 0 to 9'.
	self deny: $é isVowel
]

{ #category : #tests }
LetterTest >> testACharacterAnswersACharacter [
	self assert: $É equals: $é asUppercase.
	self assert: $é equals: $É asLowercase.
	self assert: $Ÿ equals: $ÿ asUppercase.
	self assert: $I equals: $i asUppercase.
	self assert: $i equals: $I asLowercase.
	"Where the other case has several characters, or there is none, it is the character itself."
	'ßﬁ中5' do: [ :each | self assert: each equals: each asUppercase ].
	self assert: $İ equals: $İ asLowercase
]

{ #category : #tests }
LetterTest >> testASurrogateIsNoLetter [
	#(16rD800 16rDFFF) do: [ :code | | each |
		each := Character value: code.
		self deny: (each isLetter or: [ each isUppercase or: [ each isLowercase ] ]).
		self assert: each equals: each asUppercase.
		self assert: each equals: each asLowercase ]
]

{ #category : #tests }
LetterTest >> testATextMayChangeItsLength [
	self assert: 'ÉTÉ' equals: 'été' asUppercase.
	self assert: 'été' equals: 'ÉTÉ' asLowercase.
	self assert: 'STRASSE' equals: 'Straße' asUppercase.
	self assert: 'straße' equals: 'Straße' asLowercase.
	self assert: 'FIN' equals: 'ﬁn' asUppercase.
	self assert: '' equals: '' asUppercase.
	self assert: 'É 1, 中!' equals: 'é 1, 中!' asUppercase
]

{ #category : #tests }
LetterTest >> testOneRuleWithoutALanguage [
	"Turkish writes i and I with others; Greek ends a word with another sigma."
	self assert: 'TITLE' equals: 'title' asUppercase.
	self assert: 'title' equals: 'TITLE' asLowercase.
	self assert: 2 equals: 'İ' asLowercase size.
	self assert: 'οδος σοφός' equals: 'ΟΔΟΣ ΣΟΦΌΣ' asLowercase.
	self assert: 'ΟΔΟΣ' equals: 'οδος' asUppercase
]

{ #category : #tests }
LetterTest >> testASymbolAnswersAString [
	self assert: String equals: #abc asUppercase class.
	self assert: 'É' equals: #'é' asUppercase.
	"A Symbol's own spelling, and how it is printed, know no case."
	self deny: 'É' asSymbol = 'é' asSymbol.
	self assert: '#''é''' equals: #'é' printString.
	self assert: '#at:put:' equals: #at:put: printString
]

{ #category : #tests }
LetterTest >> testSameButForCase [
	| same |
	same := { 'Straße'. 'STRASSE'. 'strasse'. 'STRAẞE' }.
	same do: [ :one | same do: [ :other | self assert: (one sameAs: other) description: one , ' ' , other ] ].
	self assert: ('été' sameAs: 'ÉTÉ').
	self assert: ('ΟΔΟΣ' sameAs: 'οδος').
	self assert: ('σ' sameAs: 'ς').
	self assert: ('K' sameAs: 'k') description: 'the sign for Kelvin'.
	self deny: ('é' sameAs: 'e').
	self deny: ('é' sameAs: (String with: $e with: (Character value: 16r301))) description: 'nothing normalises'
]

{ #category : #tests }
LetterTest >> testSearchingWithoutCase [
	self assert: ('L''ÉTÉ INDIEN' includesSubstring: 'été' caseSensitive: false).
	self deny: ('L''ÉTÉ INDIEN' includesSubstring: 'été' caseSensitive: true).
	self assert: ('STRASSE' includesSubstring: 'aße' caseSensitive: false).
	self assert: ('ΟΔΟΣΑ' includesSubstring: 'οδος' caseSensitive: false).
	self assert: ('É*' match: 'été').
	self assert: ('*Σ' match: 'οδος').
	self assert: ('#t#' match: 'ÉTÉ').
	self deny: ('ß' match: 'SS') description: 'a character stands for one'.
	self assert: ('ß' match: 'ẞ').
	self assert: 'Été' equals: 'été' capitalized.
	self assert: 'ßa' equals: 'ßa' capitalized
]

{ #category : #tests }
LetterTest >> testInsideATransactionAndASharedRegion [
	| shared |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 'straße' ].
	Transaction atomic: [ shared add: shared first asUppercase; add: $é asUppercase ].
	self assert: 'STRASSE' equals: (shared at: 2).
	self assert: $É equals: (shared at: 3)
]

{ #category : #tests }
LetterTest >> testTheVersionOfUnicode [
	| parts |
	parts := RuntimeDiagnostics unicodeVersion substrings: '.'.
	self assert: 3 equals: parts size.
	self assert: parts first asInteger >= 15
]
