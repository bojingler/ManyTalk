"A minimal JSON reader and writer (RFC 8259) for the tool protocol of ADR-008. Reading maps objects to Dictionary with String keys, arrays to Array, strings to String, integers to Integer, other numbers to Float, and true, false and null to true, false and nil. Writing maps those classes back, Symbols as strings, any other Collection and an array literal as an array, and any other object as the JSON string of its printString. Malformed text signals an Error whose text says at which byte of the text, counted from 1, the first thing is that does not belong there (error:at:), and so does a text whose arrays and objects stand more than maxDepth deep in each other, where the first one too many opens. Characters are compared by code so the reader is independent of character literal syntax."
Class {
	#name : #Json,
	#superclass : #IdentityObject,
	#instVars : [ 'text', 'position', 'depth', 'maxDigits', 'unread' ],
	#category : 'Web-Server'
}

{ #category : #reading }
Json class >> parse: aString [
	"The object aString denotes."
	^ (self basicNew setText: aString) parse
]

{ #category : #reading }
Json class >> parse: aString maxDigits: anInteger [
	"The object aString denotes, where a number with more than anInteger digits in a row is an Error. For a
	text from outside in which no number needs so many (RFC 8259, section 6, lets a reader set the limit):
	reading a number takes more than twice as long for twice the digits."
	^ (self basicNew setText: aString) maxDigits: anInteger; parse
]

{ #category : #reading }
Json class >> parse: aString maxDigits: anInteger unread: anObject [
	"The object aString denotes, where anObject stands for each number with more than anInteger digits in a
	row, which is not read, and its sign. For a reader that has to answer the rest of the text whatever such
	a number says. anObject is not nil."
	^ (self basicNew setText: aString) maxDigits: anInteger; unread: anObject; parse
]

{ #category : #reading }
Json class >> maxDepth [
	"How many arrays and objects may stand in each other, the outermost counted: reading takes a place on
	the process's stack for each."
	^ 1024
]

{ #category : #writing }
Json class >> render: anObject [
	"The JSON text for anObject, without any whitespace."
	| writer |
	writer := ByteWriter new.
	self render: anObject on: writer.
	^ writer contents utf8Decoded
]

{ #category : #writing }
Json class >> render: anObject on: writer [
	anObject isNil ifTrue: [ ^ writer nextPutUtf8: 'null' ].
	anObject == true ifTrue: [ ^ writer nextPutUtf8: 'true' ].
	anObject == false ifTrue: [ ^ writer nextPutUtf8: 'false' ].
	(anObject isKindOf: Symbol) ifTrue: [ ^ self renderString: anObject asString on: writer ].
	(anObject isKindOf: String) ifTrue: [ ^ self renderString: anObject on: writer ].
	(anObject isKindOf: Integer) ifTrue: [ ^ writer nextPutUtf8: anObject printString ].
	(anObject isKindOf: Float) ifTrue: [ ^ self renderFloat: anObject on: writer ].
	(anObject isKindOf: Dictionary) ifTrue: [ ^ self renderDictionary: anObject on: writer ].
	((anObject isKindOf: Collection) or: [ anObject isKindOf: LiteralArray ]) ifTrue: [ ^ self renderCollection: anObject on: writer ].
	^ self renderString: anObject printString on: writer
]

{ #category : #writing }
Json class >> renderFloat: aFloat on: writer [
	"Smalltalk prints floats in a JSON-compatible form; NaN and the infinities have no JSON form and become null."
	aFloat isFinite ifFalse: [ ^ writer nextPutUtf8: 'null' ].
	writer nextPutUtf8: aFloat printString
]

{ #category : #writing }
Json class >> renderDictionary: aDictionary on: writer [
	| var first |
	writer nextPut: 123.
	first := true.
	aDictionary keysAndValuesDo: [:key :value |
		first ifFalse: [ writer nextPut: 44 ].
		first := false.
		self renderString: (self keyText: key) on: writer.
		writer nextPut: 58.
		self render: value on: writer].
	writer nextPut: 125
]

{ #category : #writing }
Json class >> keyText: key [
	(key isKindOf: Symbol) ifTrue: [ ^ key asString ].
	(key isKindOf: String) ifTrue: [ ^ key ].
	^ key printString
]

{ #category : #writing }
Json class >> renderCollection: aCollection on: writer [
	| var first |
	writer nextPut: 91.
	first := true.
	aCollection do: [:each |
		first ifFalse: [ writer nextPut: 44 ].
		first := false.
		self render: each on: writer].
	writer nextPut: 93
]

{ #category : #writing }
Json class >> renderString: aString on: writer [
	"aString as a JSON string (RFC 8259 section 7): its UTF-8 bytes in quotes, a quote, a backslash and the control characters escaped, every other byte as it is — UTF-8 never repeats an ASCII byte inside a character beyond ASCII, so those pass unchanged, as the code points they encode would. Byte by byte rather than character by character: a String's at: decodes the characters before its index once the text holds one beyond ASCII (corpus/PRIMITIVES.md, stringAt), which made a character loop quadratic in a long text's length — the Tonel export of a package took minutes (slice WS-E8.4)."
	| bytes |
	bytes := aString utf8Encoded.
	writer nextPut: 34.
	1 to: bytes size do: [:index | | byte |
		byte := bytes at: index.
		byte = 34
			ifTrue: [ writer nextPut: 92; nextPut: 34 ]
			ifFalse: [
				byte = 92
					ifTrue: [ writer nextPut: 92; nextPut: 92 ]
					ifFalse: [
						byte < 32
							ifTrue: [ self renderControl: byte on: writer ]
							ifFalse: [ writer nextPut: byte ] ] ]].
	writer nextPut: 34
]

{ #category : #writing }
Json class >> renderControl: code on: writer [
	"The short escapes of RFC 8259 section 7, \u00XX for the other control characters."
	| digits |
	writer nextPut: 92.
	code = 10 ifTrue: [ ^ writer nextPut: 110 ].
	code = 13 ifTrue: [ ^ writer nextPut: 114 ].
	code = 9 ifTrue: [ ^ writer nextPut: 116 ].
	code = 8 ifTrue: [ ^ writer nextPut: 98 ].
	code = 12 ifTrue: [ ^ writer nextPut: 102 ].
	digits := '0123456789abcdef'.
	writer nextPutUtf8: 'u00'.
	writer nextPut: (digits at: (code bitShift: -4) + 1) asInteger.
	writer nextPut: (digits at: (code bitAnd: 15) + 1) asInteger
]

{ #category : #initialization }
Json >> setText: aString [
	"Read the UTF-8 bytes of aString, not its characters (slice WS-MC1a): a String's at: is not constant-time once it holds a character beyond ASCII (corpus/PRIMITIVES.md, stringAt), which made parsing such a text quadratic in its length — the MCP endpoint parses every reply of its workspaces' sessions. JSON's structure is ASCII, and a string's bytes beyond ASCII are copied as they are and decoded with the string (parseString)."
	text := (aString isKindOf: String) ifTrue: [ aString utf8Encoded ] ifFalse: [ aString ].
	position := 1.
	depth := 0
]

{ #category : #initialization }
Json >> maxDigits: anInteger [
	"The most digits in a row of a number that is read; without it there is no limit."
	maxDigits := anInteger
]

{ #category : #initialization }
Json >> unread: anObject [
	"What stands for a number that maxDigits leaves unread; without it such a number is an Error."
	unread := anObject
]

{ #category : #reading }
Json >> parse [
	| value |
	self skipWhitespace.
	value := self parseValue.
	self skipWhitespace.
	self atEnd ifFalse: [ ^ self error: 'JSON text continues after the value' at: position ].
	^ value
]

{ #category : #private }
Json >> error: aString at: anIndex [
	"Refuse the text for what stands at anIndex of its bytes, or for its end, which is one behind the last."
	^ self error: aString , ', at byte ' , anIndex printString
]

{ #category : #private }
Json >> atEnd [
	^ position > text size
]

{ #category : #private }
Json >> peekCode [
	"The code of the next character, or nil at the end."
	^ self atEnd ifTrue: [ nil ] ifFalse: [ (text at: position) asInteger ]
]

{ #category : #private }
Json >> nextCode [
	| code |
	code := self peekCode.
	code isNil ifTrue: [ ^ self error: 'unexpected end of JSON text' at: position ].
	position := position + 1.
	^ code
]

{ #category : #private }
Json >> expectCode: anInteger [
	self nextCode = anInteger ifFalse: [ ^ self error: 'unexpected character in JSON text' at: position - 1 ]
]

{ #category : #private }
Json >> expectWord: aString [
	1 to: aString size do: [:index |
		self nextCode = (aString at: index) asInteger ifFalse: [ ^ self error: 'invalid literal in JSON text' at: position - 1 ]]
]

{ #category : #private }
Json >> isWhitespaceCode: code [
	^ code = 32 or: [ code = 9 or: [ code = 10 or: [ code = 13 ] ] ]
]

{ #category : #private }
Json >> isDigitCode: code [
	^ code notNil and: [ code >= 48 and: [ code <= 57 ] ]
]

{ #category : #private }
Json >> skipWhitespace [
	[ self atEnd not and: [ self isWhitespaceCode: self peekCode ] ] whileTrue: [ position := position + 1 ]
]

{ #category : #reading }
Json >> parseValue [
	| code |
	code := self peekCode.
	code isNil ifTrue: [ ^ self error: 'unexpected end of JSON text' at: position ].
	(code = 123 or: [ code = 91 ]) ifTrue: [ | value |
		depth = self class maxDepth ifTrue: [
			^ self error: 'JSON text nested more than ', depth printString, ' levels deep' at: position ].
		depth := depth + 1.
		value := code = 123 ifTrue: [ self parseObject ] ifFalse: [ self parseArray ].
		depth := depth - 1.
		^ value ].
	code = 34 ifTrue: [ ^ self parseString ].
	code = 116 ifTrue: [ self expectWord: 'true'. ^ true ].
	code = 102 ifTrue: [ self expectWord: 'false'. ^ false ].
	code = 110 ifTrue: [ self expectWord: 'null'. ^ nil ].
	(code = 45 or: [ self isDigitCode: code ]) ifTrue: [ ^ self parseNumber ].
	^ self error: 'unexpected character in JSON text' at: position
]

{ #category : #reading }
Json >> parseObject [
	| result var separator |
	result := Dictionary new.
	self nextCode.
	self skipWhitespace.
	self peekCode = 125 ifTrue: [ self nextCode. ^ result ].
	separator := 44.
	[ separator = 44 ] whileTrue: [ | key |
		self skipWhitespace.
		self peekCode = 34 ifFalse: [ ^ self error: 'JSON object keys must be strings' at: position ].
		key := self parseString.
		self skipWhitespace.
		self expectCode: 58.
		self skipWhitespace.
		result at: key put: self parseValue.
		self skipWhitespace.
		separator := self nextCode ].
	separator = 125 ifFalse: [ ^ self error: 'expected a comma or closing brace in JSON object' at: position - 1 ].
	^ result
]

{ #category : #reading }
Json >> parseArray [
	| items var separator |
	items := OrderedCollection new.
	self nextCode.
	self skipWhitespace.
	self peekCode = 93 ifTrue: [ self nextCode. ^ items asArray ].
	separator := 44.
	[ separator = 44 ] whileTrue: [
		self skipWhitespace.
		items add: self parseValue.
		self skipWhitespace.
		separator := self nextCode ].
	separator = 93 ifFalse: [ ^ self error: 'expected a comma or closing bracket in JSON array' at: position - 1 ].
	^ items asArray
]

{ #category : #reading }
Json >> parseString [
	| writer var code |
	self nextCode.
	writer := ByteWriter new.
	code := self nextCode.
	[ code = 34 ] whileFalse: [
		code = 92
			ifTrue: [ self parseEscapeOn: writer ]
			ifFalse: [
				code < 32 ifTrue: [ ^ self error: 'control character in JSON string' at: position - 1 ].
				writer nextPut: code ].
		code := self nextCode ].
	^ writer contents utf8Decoded
]

{ #category : #reading }
Json >> parseEscapeOn: writer [
	| code |
	code := self nextCode.
	code = 34 ifTrue: [ ^ writer nextPut: 34 ].
	code = 92 ifTrue: [ ^ writer nextPut: 92 ].
	code = 47 ifTrue: [ ^ writer nextPut: 47 ].
	code = 98 ifTrue: [ ^ writer nextPut: 8 ].
	code = 102 ifTrue: [ ^ writer nextPut: 12 ].
	code = 110 ifTrue: [ ^ writer nextPut: 10 ].
	code = 114 ifTrue: [ ^ writer nextPut: 13 ].
	code = 116 ifTrue: [ ^ writer nextPut: 9 ].
	code = 117 ifTrue: [ ^ writer nextPutCodePoint: self parseUnicodeEscape ].
	^ self error: 'unknown escape in JSON string' at: position - 2
]

{ #category : #reading }
Json >> parseUnicodeEscape [
	"The code point of a \u escape whose u has been consumed; a surrogate pair is combined."
	| start unit |
	start := position - 2.
	unit := self parseHexQuad.
	(unit >= 16rD800 and: [ unit <= 16rDBFF ]) ifTrue: [ | low |
		(self nextCode = 92 and: [ self nextCode = 117 ]) ifFalse: [ ^ self error: 'lone high surrogate in JSON string' at: start ].
		low := self parseHexQuad.
		(low >= 16rDC00 and: [ low <= 16rDFFF ]) ifFalse: [ ^ self error: 'invalid low surrogate in JSON string' at: start + 6 ].
		^ 16r10000 + ((unit - 16rD800) bitShift: 10) + (low - 16rDC00) ].
	(unit >= 16rDC00 and: [ unit <= 16rDFFF ]) ifTrue: [ ^ self error: 'lone low surrogate in JSON string' at: start ].
	^ unit
]

{ #category : #reading }
Json >> parseHexQuad [
	| var value |
	value := 0.
	4 timesRepeat: [ | digit |
		digit := self hexValueOfCode: self nextCode.
		digit isNil ifTrue: [ ^ self error: 'invalid unicode escape in JSON string' at: position - 1 ].
		value := (value bitShift: 4) + digit ].
	^ value
]

{ #category : #private }
Json >> hexValueOfCode: code [
	(code >= 48 and: [ code <= 57 ]) ifTrue: [ ^ code - 48 ].
	(code >= 97 and: [ code <= 102 ]) ifTrue: [ ^ code - 87 ].
	(code >= 65 and: [ code <= 70 ]) ifTrue: [ ^ code - 55 ].
	^ nil
]

{ #category : #reading }
Json >> parseNumber [
	"RFC 8259 section 6. Without a fraction or exponent the result is an Integer, otherwise a Float. The
	digits are read when it is clear which: a Float needs no more than the first of them. Where one of the
	three runs of digits is too long (parse:maxDigits:), an Error, or what stands for the number (unread:)."
	| start var negative integerStart integerDigits var fractionDigits var exponent var isFloat var isUnread value |
	start := position.
	negative := false.
	self peekCode = 45 ifTrue: [ negative := true. self nextCode ].
	(self isDigitCode: self peekCode) ifFalse: [ ^ self error: 'digit expected in JSON number' at: position ].
	integerStart := position.
	self skipDigits.
	integerDigits := position - integerStart.
	isUnread := self isTooLongFrom: integerStart.
	(integerDigits > 1 and: [ (text at: integerStart) asInteger = 48 ]) ifTrue: [ ^ self error: 'leading zero in JSON number' at: integerStart ].
	fractionDigits := 0.
	exponent := 0.
	isFloat := false.
	self peekCode = 46 ifTrue: [ | fractionStart |
		self nextCode.
		isFloat := true.
		fractionStart := position.
		(self isDigitCode: self peekCode) ifFalse: [ ^ self error: 'digit expected after the decimal point' at: position ].
		self skipDigits.
		fractionDigits := position - fractionStart.
		isUnread := isUnread or: [ self isTooLongFrom: fractionStart ] ].
	(self peekCode = 101 or: [ self peekCode = 69 ]) ifTrue: [ | var exponentNegative exponentStart |
		self nextCode.
		isFloat := true.
		exponentNegative := false.
		self peekCode = 43 ifTrue: [ self nextCode ].
		self peekCode = 45 ifTrue: [ self nextCode. exponentNegative := true ].
		(self isDigitCode: self peekCode) ifFalse: [ ^ self error: 'digit expected in JSON exponent' at: position ].
		exponentStart := position.
		exponent := self parseExponent.
		isUnread := isUnread or: [ self isTooLongFrom: exponentStart ].
		exponentNegative ifTrue: [ exponent := exponent negated ] ].
	isUnread ifTrue: [ ^ unread ifNil: [ self error: 'JSON number with more than ' , maxDigits printString , ' digits in a row' at: start ] ].
	value := isFloat
		ifTrue: [
			"The digits before the point and those after it write one number."
			NumberParts
				floatOfDigits: integerDigits + fractionDigits
				at: [ :index | self digitAt: integerStart - 1 + index + (index > integerDigits ifTrue: [ 1 ] ifFalse: [ 0 ]) ]
				scale: exponent - fractionDigits ]
		ifFalse: [ Integer base: 10 digits: integerDigits at: [ :index | self digitAt: integerStart - 1 + index ] ].
	^ negative ifTrue: [ value negated ] ifFalse: [ value ]
]

{ #category : #private }
Json >> skipDigits [
	[ self isDigitCode: self peekCode ] whileTrue: [ position := position + 1 ]
]

{ #category : #private }
Json >> isTooLongFrom: start [
	"Whether the run of digits from start to my position has more of them than are read (maxDigits:)."
	^ maxDigits notNil and: [ position - start > maxDigits ]
]

{ #category : #private }
Json >> parseExponent [
	"The digits of an exponent as an Integer. It stops to grow where it is far greater than the number of digits
	any text has: from there on the Float is 0 or infinite, whatever stands before the exponent."
	| var value |
	value := 0.
	[ self isDigitCode: self peekCode ] whileTrue: [ | digit |
		digit := self nextCode - 48.
		value < 1000000000000000 ifTrue: [ value := value * 10 + digit ] ].
	^ value
]

{ #category : #private }
Json >> digitAt: index [
	"The value of the digit at index of my text."
	^ (text at: index) asInteger - 48
]
