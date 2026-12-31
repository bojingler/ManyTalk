"Reads a JSON text. current is the character at index, as a string of one character, or nil after the end: the rules
of ""Are We Fast Yet"" leave out characters as such, since not every language has them.
Ported from Json/JsonParser.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonParser,
	#superclass : #IdentityObject,
	#instVars : [ #input, #index, #line, #column, #current, #captureBuffer, #captureStart, #exceptionBlock ],
	#classVars : [ 'Tab', 'NewLine', 'Return' ],
	#category : 'AWFY-Json'
}

{ #category : #'class initialization' }
AwfyJsonParser class >> initialize [
	Tab := Character tab asString.
	NewLine := Character lf asString.
	Return := Character cr asString
]

{ #category : #initialization }
AwfyJsonParser >> initialize: aString [
	input := aString.
	index := 0.
	line := 1.
	column := 0.
	current := nil.
	captureBuffer := ''.
	captureStart := -1
]

{ #category : #parsing }
AwfyJsonParser >> parse [
	"Answer what the text says, or an AwfyJsonParseException."
	| result |
	exceptionBlock := [ :exception | ^ exception ].
	self read.
	self skipWhiteSpace.
	result := self readValue.
	self skipWhiteSpace.
	self isEndOfText ifFalse: [ self error: 'Unexpected character' ].
	^ result
]

{ #category : #parsing }
AwfyJsonParser >> readValue [
	current = 'n' ifTrue: [ ^ self readNull ].
	current = 't' ifTrue: [ ^ self readTrue ].
	current = 'f' ifTrue: [ ^ self readFalse ].
	current = '"' ifTrue: [ ^ self readString ].
	current = '[' ifTrue: [ ^ self readArray ].
	current = '{' ifTrue: [ ^ self readObject ].
	current = '-' ifTrue: [ ^ self readNumber ].
	current = '0' ifTrue: [ ^ self readNumber ].
	current = '1' ifTrue: [ ^ self readNumber ].
	current = '2' ifTrue: [ ^ self readNumber ].
	current = '3' ifTrue: [ ^ self readNumber ].
	current = '4' ifTrue: [ ^ self readNumber ].
	current = '5' ifTrue: [ ^ self readNumber ].
	current = '6' ifTrue: [ ^ self readNumber ].
	current = '7' ifTrue: [ ^ self readNumber ].
	current = '8' ifTrue: [ ^ self readNumber ].
	current = '9' ifTrue: [ ^ self readNumber ].
	^ self expected: 'value'
]

{ #category : #parsing }
AwfyJsonParser >> readArrayElement: array [
	self skipWhiteSpace.
	array add: self readValue.
	self skipWhiteSpace
]

{ #category : #parsing }
AwfyJsonParser >> readArray [
	| array |
	self read.
	array := AwfyJsonArray new.
	self skipWhiteSpace.
	(self readChar: ']') ifTrue: [ ^ array ].
	self readArrayElement: array.
	[ self readChar: ',' ] whileTrue: [ self readArrayElement: array ].
	(self readChar: ']') ifFalse: [ self expected: '"," or "]"' ].
	^ array
]

{ #category : #parsing }
AwfyJsonParser >> readObjectKeyValuePair: object [
	| name |
	self skipWhiteSpace.
	name := self readName.
	self skipWhiteSpace.
	(self readChar: ':') ifFalse: [ self expected: ':' ].
	self skipWhiteSpace.
	object add: name with: self readValue.
	self skipWhiteSpace
]

{ #category : #parsing }
AwfyJsonParser >> readObject [
	| object |
	self read.
	object := AwfyJsonObject new.
	self skipWhiteSpace.
	(self readChar: '}') ifTrue: [ ^ object ].
	self readObjectKeyValuePair: object.
	[ self readChar: ',' ] whileTrue: [ self readObjectKeyValuePair: object ].
	(self readChar: '}') ifFalse: [ self expected: '"," or "}"' ].
	^ object
]

{ #category : #parsing }
AwfyJsonParser >> readName [
	current = '"' ifFalse: [ self expected: 'name' ].
	^ self readStringInternal
]

{ #category : #parsing }
AwfyJsonParser >> readNull [
	self read.
	self readRequiredChar: 'u'.
	self readRequiredChar: 'l'.
	self readRequiredChar: 'l'.
	^ AwfyJsonLiteral nullLiteral
]

{ #category : #parsing }
AwfyJsonParser >> readTrue [
	self read.
	self readRequiredChar: 'r'.
	self readRequiredChar: 'u'.
	self readRequiredChar: 'e'.
	^ AwfyJsonLiteral trueLiteral
]

{ #category : #parsing }
AwfyJsonParser >> readFalse [
	self read.
	self readRequiredChar: 'a'.
	self readRequiredChar: 'l'.
	self readRequiredChar: 's'.
	self readRequiredChar: 'e'.
	^ AwfyJsonLiteral falseLiteral
]

{ #category : #parsing }
AwfyJsonParser >> readRequiredChar: character [
	(self readChar: character) ifFalse: [ self expected: 'character: ' , character ]
]

{ #category : #parsing }
AwfyJsonParser >> readString [
	^ AwfyJsonString new initialize: self readStringInternal
]

{ #category : #parsing }
AwfyJsonParser >> readStringInternal [
	| string |
	self read.
	self startCapture.
	[ current = '"' ] whileFalse: [
		current = '\'
			ifTrue: [
				self pauseCapture.
				self readEscape.
				self startCapture ]
			ifFalse: [ self read ] ].
	string := self endCapture.
	self read.
	^ string
]

{ #category : #parsing }
AwfyJsonParser >> readEscapeChar [
	current = '"' ifTrue: [ ^ '"' ].
	current = '/' ifTrue: [ ^ '/' ].
	current = '\' ifTrue: [ ^ '\' ].
	current = 'b' ifTrue: [ ^ Character backspace asString ].
	current = 'f' ifTrue: [ ^ Character newPage asString ].
	current = 'n' ifTrue: [ ^ NewLine ].
	current = 'r' ifTrue: [ ^ Return ].
	current = 't' ifTrue: [ ^ Tab ].
	^ self expected: 'valid escape sequence. note, some are not supported'
]

{ #category : #parsing }
AwfyJsonParser >> readEscape [
	self read.
	captureBuffer := captureBuffer , self readEscapeChar.
	self read
]

{ #category : #parsing }
AwfyJsonParser >> readNumber [
	| firstDigit |
	self startCapture.
	self readChar: '-'.
	firstDigit := current.
	self readDigit ifFalse: [ self expected: 'digit' ].
	firstDigit ~= '0' ifTrue: [ [ self readDigit ] whileTrue ].
	self readFraction.
	self readExponent.
	^ AwfyJsonNumber new initialize: self endCapture
]

{ #category : #parsing }
AwfyJsonParser >> readFraction [
	(self readChar: '.') ifFalse: [ ^ false ].
	self readDigit ifFalse: [ self expected: 'digit' ].
	[ self readDigit ] whileTrue.
	^ true
]

{ #category : #parsing }
AwfyJsonParser >> readExponent [
	((self readChar: 'e') not and: [ (self readChar: 'E') not ]) ifTrue: [ ^ false ].
	(self readChar: '+') ifFalse: [ self readChar: '-' ].
	self readDigit ifFalse: [ self expected: 'digit' ].
	[ self readDigit ] whileTrue.
	^ true
]

{ #category : #reading }
AwfyJsonParser >> readChar: character [
	"Go on if the text has character here. Answer whether it has."
	current = character ifFalse: [ ^ false ].
	self read.
	^ true
]

{ #category : #reading }
AwfyJsonParser >> readDigit [
	self isDigit ifFalse: [ ^ false ].
	self read.
	^ true
]

{ #category : #reading }
AwfyJsonParser >> skipWhiteSpace [
	[ self isWhiteSpace ] whileTrue: [ self read ]
]

{ #category : #reading }
AwfyJsonParser >> read [
	current = NewLine ifTrue: [
		line := line + 1.
		column := 0 ].
	index := index + 1.
	column := column + 1.
	input isNil ifTrue: [ self error: 'input nil' ].
	index <= input size
		ifTrue: [ current := (input at: index) asString ]
		ifFalse: [ current := nil ]
]

{ #category : #capturing }
AwfyJsonParser >> startCapture [
	captureStart := index
]

{ #category : #capturing }
AwfyJsonParser >> pauseCapture [
	captureBuffer := captureBuffer , (input copyFrom: captureStart to: index - 1).
	captureStart := -1
]

{ #category : #capturing }
AwfyJsonParser >> endCapture [
	| var captured |
	'' = captureBuffer
		ifTrue: [ captured := input copyFrom: captureStart to: index - 1 ]
		ifFalse: [
			self pauseCapture.
			captured := captureBuffer.
			captureBuffer := '' ].
	captureStart := -1.
	^ captured
]

{ #category : #failing }
AwfyJsonParser >> expected: aString [
	self isEndOfText ifTrue: [ self error: 'Unexpected end of input, expected ' , aString ].
	self error: 'Expected ' , aString
]

{ #category : #failing }
AwfyJsonParser >> error: aString [
	"End parse with an AwfyJsonParseException."
	exceptionBlock value: (AwfyJsonParseException new
		initialize: aString
		at: index
		line: line
		column: column)
]

{ #category : #testing }
AwfyJsonParser >> isWhiteSpace [
	current = ' ' ifTrue: [ ^ true ].
	current = Tab ifTrue: [ ^ true ].
	current = NewLine ifTrue: [ ^ true ].
	current = Return ifTrue: [ ^ true ].
	^ false
]

{ #category : #testing }
AwfyJsonParser >> isDigit [
	current = '0' ifTrue: [ ^ true ].
	current = '1' ifTrue: [ ^ true ].
	current = '2' ifTrue: [ ^ true ].
	current = '3' ifTrue: [ ^ true ].
	current = '4' ifTrue: [ ^ true ].
	current = '5' ifTrue: [ ^ true ].
	current = '6' ifTrue: [ ^ true ].
	current = '7' ifTrue: [ ^ true ].
	current = '8' ifTrue: [ ^ true ].
	current = '9' ifTrue: [ ^ true ].
	^ false
]

{ #category : #testing }
AwfyJsonParser >> isEndOfText [
	^ current isNil
]
