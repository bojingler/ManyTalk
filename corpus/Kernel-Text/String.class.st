"I am an immutable sequence of Characters, a value of the privileged #text domain (spec §1.8,
ADR-004): two strings are equal exactly when they hold the same characters, and 'abc' ~= #abc
because Symbol has its own domain. The literal 'text' denotes a String. My representation
(encoding, indexing structure) belongs to the runtime; at: and size are primitives, in constant
time when every character is ASCII — the runtime records it when the string is completed (ADR-021
E.4 b). Otherwise at: on a completed string decodes from the position the runtime kept for it
when an index from 32 on was read last, so that a loop over the characters, forward or backward,
costs constant time a character past the first 32 (slice WS-K54); a string not yet completed is
decoded from its start, and size takes time proportional to the length. Mutable text is built
with StringBuilder, and every derived string (collect:, copyFrom:to:, , reversed, asUppercase) is
a fresh value produced by a builder. Ordering (<, <=, >, >=) compares code points
lexicographically and is a separate protocol from equality; between:and:, max: and min: follow
it (ANSI's <magnitude>). , joins two strings through the builder's primitives, in a constant
number of interpreter steps (slice WS-K68). Since slice WS-L1c (the library audit's L1c table)
the everyday text protocol is here: asNumber reads every numeric literal (Number class >>
readFrom:), subStrings:, tokensBasedOn:, lines, trimBoth, trimSeparators, capitalized,
padLeftTo:, includesSubstring:caseSensitive:, startsWith:, match: (* and #, ignoring case),
join:, format: ({1} and {name}), writeStream; on the class side lf, crlf, with:with: to
with:with:with:with:, new:withAll: and streamContents:. Text is written on a StringBuilder: a
String is a value, so writeStream, streamContents: and WriteStream on: a String answer or use a
builder (D174 (6)).

Upper and lower case are Unicode's for every letter, without a language, and so may change my size:
'Straße' asUppercase is 'STRASSE'. sameAs: and includesSubstring:caseSensitive: compare texts written small
and then in capitals, match: character by character. No method normalises: an é of one character and one of
an e with a combining accent are two texts. Separators are ASCII's."
Class {
	#name : #String,
	#superclass : #ValueSequence,
	#kind : #value,
	#domain : #text,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
String class >> new [
	"The empty string."
	^ ''
]

{ #category : #'instance creation' }
String class >> with: aCharacter [
	^ StringBuilder new nextPut: aCharacter; contents
]

{ #category : #'instance creation' }
String class >> withAll: aCollection [
	| builder |
	builder := StringBuilder new.
	aCollection do: [ :each | builder nextPut: each ].
	^ builder contents
]

{ #category : #'instance creation' }
String class >> with: firstCharacter with: secondCharacter [
	^ self withAll: (Array with: firstCharacter with: secondCharacter)
]

{ #category : #'instance creation' }
String class >> with: firstCharacter with: secondCharacter with: thirdCharacter [
	^ self withAll: (Array with: firstCharacter with: secondCharacter with: thirdCharacter)
]

{ #category : #'instance creation' }
String class >> with: firstCharacter with: secondCharacter with: thirdCharacter with: fourthCharacter [
	^ self withAll: (Array with: firstCharacter with: secondCharacter with: thirdCharacter with: fourthCharacter)
]

{ #category : #'instance creation' }
String class >> new: anInteger withAll: aCharacter [
	"A String of anInteger copies of aCharacter (Pharo's and VisualWorks'): a value, made whole."
	^ self withAll: (Array new: anInteger withAll: aCharacter)
]

{ #category : #'instance creation' }
String class >> streamContents: aBlock [
	"The String aBlock writes on the StringBuilder it is given (Pharo's; D174 (6): text is
	written on a StringBuilder, whose contents completes the String)."
	| builder |
	builder := StringBuilder new.
	aBlock value: builder.
	^ builder contents
]

{ #category : #'instance creation' }
String class >> cr [
	^ self with: Character cr
]

{ #category : #'instance creation' }
String class >> lf [
	^ self with: Character lf
]

{ #category : #'instance creation' }
String class >> crlf [
	^ self with: Character cr with: Character lf
]

{ #category : #'instance creation' }
String class >> tab [
	^ self with: Character tab
]

{ #category : #'instance creation' }
String class >> space [
	^ self with: Character space
]

{ #category : #accessing }
String >> at: index [
	"The Character at index (1-based); SubscriptOutOfBounds otherwise."
	<primitive: #stringAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
String >> size [
	"The number of Characters."
	<primitive: #stringSize>
	self primitiveFailed
]

{ #category : #accessing }
String >> species [
	^ String
]

{ #category : #copying }
String >> , aSequence [
	"A String of my characters followed by aSequence's. Two Strings or Symbols are joined through
	the builder's primitives, in a constant number of interpreter steps whatever their length, and
	an empty side answers the other as a String (slice WS-K68 in WS-L1c: 64 steps for two strings
	of 100000 and 3 characters, where ValueSequence's , collected the characters one by one through
	an OrderedCollection and a second builder, 105 steps a character); any other sequence of
	Characters joins as ValueSequence joins it."
	aSequence isString ifFalse: [ ^ super , aSequence ].
	aSequence isEmpty ifTrue: [ ^ self asString ].
	self isEmpty ifTrue: [ ^ aSequence asString ].
	^ StringBuilder new nextPutAll: self; nextPutAll: aSequence; contents
]

{ #category : #private }
String >> refuseToJoin: anObject [
	"The printString of a Character has the $ of its literal."
	^ InvalidArgument signal: '#, takes a String, not ' , (InvalidArgument kindOf: anObject) , ': send it ' ,
		(anObject isCharacter ifTrue: [ 'asString' ] ifFalse: [ 'printString' ]) , ' first'
]

{ #category : #comparing }
String >> compare: aString [
	"-1, 0 or 1 by code-point order, shorter prefix first. aString is a String, a Symbol or another sequence
	of Characters."
	| mine others |
	(aString class == String or: [ aString class == Symbol ]) ifFalse: [
		(InvalidArgument isAnswerOf: aString to: #size) ifFalse: [ ^ InvalidArgument signal: 'a String is compared with a String' not: aString ] ].
	mine := self size.
	others := aString size.
	1 to: (mine < others ifTrue: [ mine ] ifFalse: [ others ]) do: [ :index |
		| a b |
		a := (self at: index) codePoint.
		b := (aString at: index) codePoint.
		a < b ifTrue: [ ^ -1 ].
		a > b ifTrue: [ ^ 1 ] ].
	mine < others ifTrue: [ ^ -1 ].
	mine > others ifTrue: [ ^ 1 ].
	^ 0
]

{ #category : #comparing }
String >> < aString [
	^ (self compare: aString) < 0
]

{ #category : #comparing }
String >> <= aString [
	^ (self compare: aString) <= 0
]

{ #category : #comparing }
String >> > aString [
	^ (self compare: aString) > 0
]

{ #category : #comparing }
String >> >= aString [
	^ (self compare: aString) >= 0
]

{ #category : #comparing }
String >> sameAs: aString [
	"Whether aString is the same text but for upper and lower case: both written small and then in
	capitals, which is one text for all of 'Straße', 'STRASSE' and 'strasse', and for both small sigmas."
	^ self asLowercase asUppercase = aString asLowercase asUppercase
]

{ #category : #comparing }
String >> between: min and: max [
	"Whether I am from min to max in code-point order (ANSI's <magnitude>, which strings conform
	to)."
	^ self >= min and: [ self <= max ]
]

{ #category : #comparing }
String >> max: aString [
	"The later of me and aString in code-point order (ANSI's <magnitude>)."
	^ self > aString ifTrue: [ self ] ifFalse: [ aString ]
]

{ #category : #comparing }
String >> min: aString [
	"The earlier of me and aString in code-point order (ANSI's <magnitude>)."
	^ self < aString ifTrue: [ self ] ifFalse: [ aString ]
]

{ #category : #comparing }
String >> match: aString [
	"Whether aString matches me as a pattern (Pharo's and VisualWorks'): * in me matches any run
	of characters, # any one character, every other character itself, ignoring
	upper and lower case. A character stands for one: $ß matches no SS."
	| var p var s var starP var starS |
	p := 1.
	s := 1.
	starP := 0.
	starS := 0.
	[ s <= aString size ] whileTrue: [
		(p <= self size and: [ (self at: p) = $* ])
			ifTrue: [
				starP := p.
				starS := s.
				p := p + 1 ]
			ifFalse: [
				(p <= self size and: [
					(self at: p) = $# or: [ (self at: p) asLowercase asUppercase = (aString at: s) asLowercase asUppercase ] ])
					ifTrue: [
						p := p + 1.
						s := s + 1 ]
					ifFalse: [
						starP = 0 ifTrue: [ ^ false ].
						p := starP + 1.
						starS := starS + 1.
						s := starS ] ] ].
	[ p <= self size and: [ (self at: p) = $* ] ] whileTrue: [ p := p + 1 ].
	^ p > self size
]

{ #category : #testing }
String >> isString [
	^ true
]

{ #category : #testing }
String >> includesSubstring: aString [
	^ (self indexOfSubstring: aString) > 0
]

{ #category : #testing }
String >> includesSubstring: aString caseSensitive: aBoolean [
	"Whether aString's characters occur in me, ignoring upper and lower case, as sameAs: does, unless
	aBoolean (Pharo's)."
	aBoolean ifTrue: [ ^ self includesSubstring: aString ].
	^ self asLowercase asUppercase includesSubstring: aString asLowercase asUppercase
]

{ #category : #testing }
String >> startsWith: aString [
	"VisualWorks' name for beginsWith:."
	^ self beginsWith: aString
]

{ #category : #accessing }
String >> indexOfSubstring: aString [
	"The index of the first occurrence of aString's characters in the receiver, 0 when there is
	none, 1 for an empty aString. The characters are compared in place, the first one first: a
	search allocates nothing and costs at most one comparison per position and character of
	aString. (Copying the candidate at every position, an OrderedCollection and a StringBuilder
	each time, made a search through the Transcript service's 16384 characters of recent output
	take over a second; WS-K2.)"
	| length limit first |
	length := aString size.
	length = 0 ifTrue: [ ^ 1 ].
	limit := self size - length + 1.
	first := aString at: 1.
	1 to: limit do: [ :start |
		((self at: start) = first and: [ self holds: aString at: start ]) ifTrue: [ ^ start ] ].
	^ 0
]

{ #category : #private }
String >> holds: aString at: start [
	"Whether the characters of aString after its first follow the receiver's character at start;
	the caller keeps start + aString size - 1 within the receiver."
	2 to: aString size do: [ :offset |
		(self at: start + offset - 1) = (aString at: offset) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
String >> collect: aBlock [
	"A String of the Characters answered by aBlock."
	| builder |
	builder := StringBuilder new.
	self do: [ :each | builder nextPut: (aBlock value: each) ].
	^ builder contents
]

{ #category : #converting }
String >> asString [
	^ self
]

{ #category : #converting }
String >> asSymbol [
	"The Symbol with the receiver's characters."
	<primitive: #stringAsSymbol>
	self primitiveFailed
]

{ #category : #converting }
String >> asByteArray [
	"The UTF-8 encoding of the receiver."
	<primitive: #stringEncodeUtf8>
	self primitiveFailed
]

{ #category : #converting }
String >> utf8Encoded [
	^ self asByteArray
]

{ #category : #converting }
String >> asUppercase [
	"My text in capitals, a String: Unicode's mapping of every letter, without a language. It may be
	longer: 'ß' gives 'SS'."
	<primitive: #stringCase>
	^ self primitiveFailed
]

{ #category : #converting }
String >> asLowercase [
	"My text in small letters, a String: Unicode's mapping of every letter, without a language. A capital
	sigma at the end of a word gives the small one that stands there."
	<primitive: #stringCase>
	^ self primitiveFailed
]

{ #category : #converting }
String >> asInteger [
	"The Integer denoted by the leading decimal digits (optional -), or nil."
	| before var count magnitude |
	before := (self notEmpty and: [ self first = $- ]) ifTrue: [ 1 ] ifFalse: [ 0 ].
	count := 0.
	[ before + count < self size and: [ (self at: before + count + 1) isDigit ] ] whileTrue: [ count := count + 1 ].
	count = 0 ifTrue: [ ^ nil ].
	magnitude := Integer base: 10 digits: count at: [ :index | (self at: before + index) digitValue ].
	^ before = 0 ifTrue: [ magnitude ] ifFalse: [ magnitude negated ]
]

{ #category : #converting }
String >> asNumber [
	"The number written at my start in the syntax of a numeric literal — 42, -1.5, 16rFF, 1.0e10 —,
	read by Number class >> readFrom:, separators before it skipped and what follows it ignored;
	nil when no number is there, or one that no literal may denote (1e10001, §1.11). It read only an
	Integer's digits until slice WS-L1c ('3.14' asNumber answered 3)."
	^ [ Number readFrom: self ] on: InvalidArgument do: [ :e | e return: nil ]
]

{ #category : #converting }
String >> trimmed [
	| var start var stop |
	start := 1.
	stop := self size.
	[ start <= stop and: [ (self at: start) isSeparator ] ] whileTrue: [ start := start + 1 ].
	[ stop >= start and: [ (self at: stop) isSeparator ] ] whileTrue: [ stop := stop - 1 ].
	^ self copyFrom: start to: stop
]

{ #category : #converting }
String >> substrings: separators [
	"The maximal runs of characters not in separators, as an Array of Strings."
	| result builder |
	result := OrderedCollection new.
	builder := StringBuilder new.
	self do: [ :each |
		(separators includes: each)
			ifTrue: [ builder size > 0 ifTrue: [ result add: builder contents. builder reset ] ]
			ifFalse: [ builder nextPut: each ] ].
	builder size > 0 ifTrue: [ result add: builder contents ].
	^ result asArray
]

{ #category : #converting }
String >> substrings [
	^ self substrings: (String withAll: (Array with: Character space with: Character tab with: Character cr with: Character lf))
]

{ #category : #converting }
String >> subStrings: separators [
	"ANSI's name for substrings:: the maximal runs of characters not in separators, as an Array of
	Strings."
	^ self substrings: separators
]

{ #category : #converting }
String >> subStrings [
	"The maximal runs of characters that are no space, tab, carriage return or line feed."
	^ self substrings
]

{ #category : #converting }
String >> tokensBasedOn: aCharacter [
	"The pieces of me between occurrences of aCharacter, empty pieces included, as an Array of
	Strings (VisualWorks'; substrings: drops the empty ones): 'a,,b' tokensBasedOn: $, is
	#('a' '' 'b')."
	| result builder |
	result := OrderedCollection new.
	builder := StringBuilder new.
	self do: [ :each |
		each = aCharacter
			ifTrue: [
				result add: builder contents.
				builder reset ]
			ifFalse: [ builder nextPut: each ] ].
	result add: builder contents.
	^ result asArray
]

{ #category : #converting }
String >> lines [
	"My lines without their ends, as an Array of Strings (Pharo's): a line ends at a carriage
	return, a line feed or the two together, and a last line end begins no further line."
	| stream lines |
	stream := ReadStream on: self.
	lines := OrderedCollection new.
	[ stream atEnd ] whileFalse: [ lines add: stream nextLine ].
	^ lines asArray
]

{ #category : #converting }
String >> trimBoth [
	"Pharo's name for trimmed: without the separators at either end."
	^ self trimmed
]

{ #category : #converting }
String >> trimSeparators [
	"VisualWorks' name for trimmed (ASCII separators)."
	^ self trimmed
]

{ #category : #converting }
String >> capitalized [
	"A String of my characters with the first in upper case (Pharo's), where its capital is one character:
	'ßa' stays as it is."
	self isEmpty ifTrue: [ ^ self asString ].
	^ (String with: self first asUppercase) , self allButFirst
]

{ #category : #converting }
String >> padLeftTo: anInteger [
	"A String of my characters preceded by spaces up to anInteger characters; myself when I am as
	long already (Pharo's)."
	self size >= anInteger ifTrue: [ ^ self ].
	^ (String new: anInteger - self size withAll: Character space) , self
]

{ #category : #converting }
String >> join: aCollection [
	"The asString of each element of aCollection with my characters between them (Pharo's):
	', ' join: #('a' 'b' 'c') is 'a, b, c'."
	| builder |
	builder := StringBuilder new.
	aCollection do: [ :each | builder nextPutAll: each asString ] separatedBy: [ builder nextPutAll: self ].
	^ builder contents
]

{ #category : #converting }
String >> format: aCollection [
	"My characters with each {key} replaced by the asString of aCollection's element at key (Pharo's):
	{1} by the first element of a sequence, {name} by the value at 'name' of a dictionary, or at
	#name when no String key is there; a backslash writes the next character as it is, so \{
	writes {."
	| builder stream |
	builder := StringBuilder new.
	stream := ReadStream on: self.
	[ stream atEnd ] whileFalse: [
		| character |
		character := stream next.
		character = $\
			ifTrue: [ stream atEnd ifFalse: [ builder nextPut: stream next ] ]
			ifFalse: [
				character = ${
					ifTrue: [ builder nextPutAll: (self formatValueAt: (stream upTo: $}) in: aCollection) asString ]
					ifFalse: [ builder nextPut: character ] ] ].
	^ builder contents
]

{ #category : #private }
String >> formatValueAt: aKey in: aCollection [
	"format:'s element: at an Integer's index for a key of digits, else at the key, else at the key
	as a Symbol."
	(aKey notEmpty and: [ aKey allSatisfy: [ :each | each isDigit ] ]) ifTrue: [
		^ aCollection at: aKey asNumber ].
	^ aCollection at: aKey ifAbsent: [ aCollection at: aKey asSymbol ]
]

{ #category : #converting }
String >> writeStream [
	"A StringBuilder, empty, which writes as a WriteStream on me would from my start and whose
	contents is the String written (Pharo's; D174 (6): a String is a value, written by a
	builder)."
	^ StringBuilder new
]

{ #category : #accessing }
String >> numArgs [
	"The number of arguments of the selector the receiver spells, or -1 if it is empty: as many as it
	has colons when it begins with a letter or _, 1 otherwise. A character outside ASCII counts as a
	letter but for the operators ± · × ÷ (mt_bytecode::selector_arity, the runtime's rule)."
	| first |
	self isEmpty ifTrue: [ ^ -1 ].
	first := self first.
	(first isLetter or: [ first = $_ or: [ first codePoint > 127 and: [ (#(177 183 215 247) includes: first codePoint) not ] ] ])
		ifFalse: [ ^ 1 ].
	^ self count: [ :each | each = $: ]
]

{ #category : #printing }
String >> printOn: aStream [
	aStream nextPut: $'.
	self do: [ :each |
		each = $' ifTrue: [ aStream nextPut: each ].
		aStream nextPut: each ].
	aStream nextPut: $'
]

{ #category : #printing }
String >> displayString [
	^ self
]

{ #category : #printing }
String >> displayOn: aStream [
	aStream nextPutAll: self
]
