"The Scanner against the tests of mt_syntax::lexer (ADR-021 B.1, slice WS-B6.1): the token
classes and texts of every fixture of lexer.rs — identifiers, keywords and reserved words, the
greedy binary runs with the Unicode operators, every numeric form with its NumberParts values,
strings, symbols and characters, the punctuation, comments skipped and recorded, the sticky end of
input —, the lexical errors with the lexer's messages, the line and column arithmetic of
Span::line_column, and the exactly rounded Float values of decimal literals against the Floats the
Rust compiler put into this very test's literal frame."
Class {
	#name : #ScannerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
ScannerTest >> kindsOf: aString [
	"The tokens as { kind. text } Arrays, the #eof token last."
	^ (Scanner tokensOf: aString) collect: [ :each | Array with: each kind with: each text ]
]

{ #category : #helpers }
ScannerTest >> errorOf: aString [
	"The ParseError the scanner signals for aString."
	^ [ Scanner tokensOf: aString. nil ] on: ParseError do: [ :error | error return: error ]
]

{ #category : #helpers }
ScannerTest >> assertError: aString contains: aFragment [
	| error |
	error := self errorOf: aString.
	self assert: error notNil description: 'no error for ' , aString printString.
	self assert: (error problem includesSubstring: aFragment) description: error problem
]

{ #category : #tests }
ScannerTest >> testIdentifiersKeywordsAndReservedWords [
	self assert: (self kindsOf: 'foo _bar baz2 at:put: x:=y thisContext') equals: {
		{ #identifier. 'foo' }. { #identifier. '_bar' }. { #identifier. 'baz2' }.
		{ #keyword. 'at:' }. { #keyword. 'put:' }.
		{ #identifier. 'x' }. { #assign. ':=' }. { #identifier. 'y' }.
		{ #identifier. 'thisContext' }. { #eof. '' } }.
	self assert: (self kindsOf: 'Ünïcödé') first equals: { #identifier. 'Ünïcödé' }.
	self assert: (Scanner reservedWords allSatisfy: [ :each | Scanner isReservedWord: each ]).
	self assert: (Scanner isReservedWord: 'self').
	self deny: (Scanner isReservedWord: 'selfish').
	self assert: (Scanner isLiteralWord: #nil).
	self deny: (Scanner isLiteralWord: 'self')
]

{ #category : #tests }
ScannerTest >> testBinarySelectorsAreGreedyRuns [
	self assert: (self kindsOf: 'a+b -- c<=d x>-1 e|f g,h ~~ -> != !== a±b ·×÷') equals: {
		{ #identifier. 'a' }. { #binary. '+' }. { #identifier. 'b' }.
		{ #binary. '--' }.
		{ #identifier. 'c' }. { #binary. '<=' }. { #identifier. 'd' }.
		{ #identifier. 'x' }. { #binary. '>-' }. { #integer. '1' }.
		{ #identifier. 'e' }. { #binary. '|' }. { #identifier. 'f' }.
		{ #identifier. 'g' }. { #binary. ',' }. { #identifier. 'h' }.
		{ #binary. '~~' }. { #binary. '->' }. { #binary. '!=' }. { #binary. '!==' }.
		{ #identifier. 'a' }. { #binary. '±' }. { #identifier. 'b' }.
		{ #binary. '·×÷' }. { #eof. '' } }.
	self assert: (Scanner isBinaryCodePoint: $! codePoint).
	self assert: (Scanner isBinaryCodePoint: 177).
	self deny: (Scanner isBinaryCodePoint: $a codePoint)
]

{ #category : #tests }
ScannerTest >> testNumbers [
	self assert: (self kindsOf: '42 16rFF 16rff 2r-101 1e3 1e-3 100e-2 1.5 1.0e-5 2r1.1e2 1.5s2 3s 3s2 1.5s 3sqrt 1. 1.e5 12345678901234567890') equals: {
		{ #integer. '42' }. { #integer. '16rFF' }. { #integer. '16rff' }. { #integer. '2r-101' }.
		{ #integer. '1e3' }. { #float. '1e-3' }. { #integer. '100e-2' }.
		{ #float. '1.5' }. { #float. '1.0e-5' }. { #float. '2r1.1e2' }.
		{ #scaledDecimal. '1.5s2' }. { #scaledDecimal. '3s' }. { #scaledDecimal. '3s2' }. { #scaledDecimal. '1.5s' }.
		{ #integer. '3' }. { #identifier. 'sqrt' }.
		{ #integer. '1' }. { #period. '.' }.
		{ #integer. '1' }. { #period. '.' }. { #identifier. 'e5' }.
		{ #integer. '12345678901234567890' }. { #eof. '' } }.
	self assert: (self kindsOf: '1.0d2 1.0q-2 1d 1e') equals: {
		{ #float. '1.0d2' }. { #float. '1.0q-2' }.
		{ #integer. '1' }. { #identifier. 'd' }. { #integer. '1' }. { #identifier. 'e' }. { #eof. '' } }.
	"No literal has both an exponent and a scale (D175): 1.5e2s2 is the Float 1.5e2 sent s2."
	self assert: (self kindsOf: '1.5e2s2 1e2s') equals: {
		{ #float. '1.5e2' }. { #identifier. 's2' }. { #integer. '1e2' }. { #identifier. 's' }. { #eof. '' } }.
	self assertError: '16r' contains: 'digit in base 16'.
	self assertError: '1r0' contains: 'invalid radix'.
	self assertError: '37r1' contains: 'invalid radix'.
	self assertError: '1e99999999999' contains: 'exponent too large'
]

{ #category : #tests }
ScannerTest >> testAnIntegersExponentHasALimit [
	"§1.11: a literal's text is short, and its value is exact. The limit is the exponent's magnitude,
	whatever the radix and the digits; a Float needs none, and a computed Integer has none."
	| zeros |
	self assert: (NumberParts parse: '1e10000') integerValue equals: (10 raisedTo: 10000).
	self assert: (NumberParts parse: '2r1e4096') integerValue equals: (2 raisedTo: 4096).
	#('1e10001' '0e10001' '2r1e2147483647' '-7d99999') do: [ :text |
		self assertError: text contains: 'at most 10000'.
		self assert: (NumberParts parse: text) isNil.
		self assert: text asNumber isNil.
		self should: [ Number readFrom: text ] raise: InvalidArgument.
		self should: [ Compiler evaluate: text ] raise: CompilationError ].
	zeros := String new: 10001 withAll: $0.
	self assert: (NumberParts parse: '1' , zeros , 'e-10000') integerValue equals: 10.
	self assertError: '1' , zeros , 'e-10001' contains: 'at most 10000'.
	self assert: '1.0e10001' asNumber equals: Float infinity.
	self assert: '1e-10001' asNumber equals: 0.0.
	self assert: (10 raisedTo: 10001) equals: (10 raisedTo: 10000) * 10
]

{ #category : #tests }
ScannerTest >> testNumberPartsValues [
	| parts scaled |
	parts := NumberParts parse: '16rFF'.
	self assert: (Array with: parts radix with: parts integerDigits with: parts integerValue) equals: #(16 'FF' 255) asArray.
	self assert: (NumberParts parse: '-16r8000') integerValue equals: -32768.
	self assert: (NumberParts parse: '16r-10') integerValue equals: -16.
	self assert: (NumberParts parse: '1e3') integerValue equals: 1000.
	self assert: (NumberParts parse: '100e-2') integerValue equals: 1.
	self assert: (NumberParts parse: '2r100e-2') integerValue equals: 1.
	self assert: (NumberParts parse: '1e-3') kind equals: #float.
	self assert: (NumberParts parse: '1e-3') floatValue equals: 0.001.
	self assert: (NumberParts parse: '12345678901234567890') integerValue equals: 12345678901234567890.
	self assert: (NumberParts parse: '9223372036854775807') integerValue equals: 9223372036854775807.
	self assert: (NumberParts parse: '1e100') integerValue equals: (10 raisedTo: 100).
	self assert: (NumberParts parse: '2r1.1e2') floatValue equals: 6.0.
	self assert: (NumberParts parse: '-1.5e1') floatValue equals: -15.0.
	self assert: (NumberParts parse: '3r20.2') floatValue equals: 6.0 + (2.0 / 3.0).
	scaled := NumberParts parse: '1.5s2'.
	self assert: (Array with: scaled kind with: scaled scale with: scaled fractionDigits) equals: #(#scaledDecimal 2 '5') asArray.
	self assert: (NumberParts parse: '1.25s') scale equals: 2.
	self assert: (NumberParts parse: '3s') scale equals: 0.
	self assert: (NumberParts parse: '1.5s2') integerValue isNil.
	self assert: (NumberParts parse: '3 ') isNil.
	self assert: (NumberParts parse: '-') isNil.
	self assert: (NumberParts parse: 'abc') isNil.
	self assert: (NumberParts parse: '') isNil
]

{ #category : #tests }
ScannerTest >> testDecimalFloatsAreCorrectlyRounded [
	"The Floats the Rust compiler put into this method's literal frame are the exactly rounded
	values of their texts; NumberParts computes the same doubles with Integers."
	#('0.1' '0.2' '0.3' '1.5' '1.0e-5' '1e-3' '2.5e-3' '123.456e2' '3.14159265358979' '1.0e100' '1.0e300' '9007199254740993.0' '0.1e-10' '5e-324' '1.7976931348623157e308') with: #(0.1 0.2 0.3 1.5 1.0e-5 1e-3 2.5e-3 123.456e2 3.14159265358979 1.0e100 1.0e300 9007199254740993.0 0.1e-10 5e-324 1.7976931348623157e308) do: [ :text :expected |
		| value |
		value := (NumberParts parse: text) floatValue.
		self assert: (value ieeeEquals: expected) description: text , ' read as ' , value printString ].
	self assert: (NumberParts parse: '-0.0') floatValue isNegativeZero.
	self assert: (NumberParts parse: '0.0') floatValue isZero.
	self deny: (NumberParts parse: '0.0') floatValue isNegativeZero.
	self assert: (NumberParts parse: '1e400') floatValue isInfinite
]

{ #category : #tests }
ScannerTest >> testStringsSymbolsCharacters [
	self assert: (self kindsOf: '''it''''s'' '''' #foo #at:put: #foo:bar #+ #-> #''quoted''''s'' #( #[ $a $  $'' $$ $é ##foo ###''q'' ##+') equals: {
		{ #string. '''it''''s''' }. { #string. '''''' }.
		{ #symbol. '#foo' }. { #symbol. '#at:put:' }. { #symbol. '#foo:bar' }. { #symbol. '#+' }. { #symbol. '#->' }.
		{ #symbol. '#''quoted''''s''' }.
		{ #literalArrayOpen. '#(' }. { #byteArrayOpen. '#[' }.
		{ #character. '$a' }. { #character. '$ ' }. { #character. '$''' }. { #character. '$$' }. { #character. '$é' }.
		{ #symbol. '##foo' }. { #symbol. '###''q''' }. { #symbol. '##+' }. { #eof. '' } }.
	self assertError: '''abc' contains: 'unterminated string'.
	self assertError: '#''abc' contains: 'unterminated string'.
	self assertError: '$' contains: 'character expected'.
	self assertError: '#1' contains: 'literal expected'.
	self assertError: '# foo' contains: 'literal expected'.
	self assertError: '#{' contains: 'literal expected'.
	self assertError: '##(' contains: 'literal expected'.
	self assertError: '##' contains: 'literal expected'
]

{ #category : #tests }
ScannerTest >> testPunctuation [
	self assert: (self kindsOf: '^ . ; : := ( ) [ ] { } :x') equals: {
		{ #caret. '^' }. { #period. '.' }. { #semicolon. ';' }. { #colon. ':' }. { #assign. ':=' }.
		{ #leftParen. '(' }. { #rightParen. ')' }. { #leftBracket. '[' }. { #rightBracket. ']' }.
		{ #leftBrace. '{' }. { #rightBrace. '}' }. { #colon. ':' }. { #identifier. 'x' }. { #eof. '' } }
]

{ #category : #tests }
ScannerTest >> testCommentsAreSkippedAndRecorded [
	| source scanner texts |
	source := 'foo "first" bar"second"' , (String withAll: { Character cr. Character tab }) , '"third" ^ 1'.
	texts := (Scanner tokensOf: source) collect: [ :each | each text ].
	self assert: texts equals: #('foo' 'bar' '^' '1' '') asArray.
	scanner := Scanner on: source.
	[ scanner next == #eof ] whileFalse: [ ].
	self assert: (scanner comments collect: [ :each | Scanner textOf: source from: each key to: each value ]) asArray equals: #('"first"' '"second"' '"third"') asArray.
	self assertError: 'foo "unterminated' contains: 'unterminated comment'.
	self assert: (Scanner tokensOf: 'a"c"at:"c"1') size equals: 4
]

{ #category : #tests }
ScannerTest >> testEofIsStickyAndSpansAreOffsets [
	| scanner |
	scanner := Scanner on: '  x '.
	self assert: scanner next equals: #identifier.
	self assert: (Array with: scanner tokenStart with: scanner tokenEnd) equals: #(2 3) asArray.
	self assert: scanner next equals: #eof.
	self assert: scanner next equals: #eof.
	self assert: (Array with: scanner tokenStart with: scanner tokenEnd) equals: #(4 4) asArray.
	self assert: scanner source equals: '  x '
]

{ #category : #tests }
ScannerTest >> testNonLetterCharactersAreRejected [
	| noBreakSpace var error |
	noBreakSpace := String withAll: { $x. (Character value: 160). $y }.
	error := self errorOf: noBreakSpace.
	self assert: (error problem includesSubstring: 'unexpected character') description: error problem.
	self assert: (Array with: error start with: error end) equals: #(1 3) asArray.
	error := self errorOf: 'x ` y'.
	self assert: error problem equals: 'unexpected character ''`'''.
	self assert: (Array with: error start with: error end) equals: #(2 3) asArray
]

{ #category : #tests }
ScannerTest >> testLineAndColumnCountEveryTerminator [
	| source |
	source := 'a' , (String with: Character cr) , 'b' , (String with: Character lf) , 'c' , (String withAll: { Character cr. Character lf }) , 'd'.
	self assert: (Scanner lineAndColumnOf: 0 in: source) equals: #(1 1) asArray.
	self assert: (Scanner lineAndColumnOf: 2 in: source) equals: #(2 1) asArray.
	self assert: (Scanner lineAndColumnOf: 4 in: source) equals: #(3 1) asArray.
	self assert: (Scanner lineAndColumnOf: 7 in: source) equals: #(4 1) asArray.
	self assert: (Scanner lineAndColumnOf: 8 in: source) equals: #(4 2) asArray.
	"Columns count characters, not bytes."
	self assert: (Scanner lineAndColumnOf: 3 in: 'éa') equals: #(1 3) asArray
]

{ #category : #tests }
ScannerTest >> testLinesAndColumnsInOnePassAreEachOffsetsPosition [
	"linesAndColumnsOf:in: (slice WS-K78) answers lineAndColumnOf:in: of each offset, in the order
	given: increasing, decreasing, shuffled, repeated, inside a character and past the end."
	| source offsets shuffled |
	source := 'é' , (String withAll: { Character cr. Character lf }) , 'ü€x' , (String with: Character lf) , (String with: Character cr) , 'ß' , (String with: Character cr) , 'y'.
	offsets := (0 to: source asByteArray size + 2) asArray.
	shuffled := (1 to: offsets size) asArray collect: [ :index | offsets at: index * 7 \\ offsets size + 1 ].
	{ offsets. offsets reversed. shuffled. #(3 3 0 3). #() } do: [ :each |
		self
			assert: (Scanner linesAndColumnsOf: each in: source)
			equals: (each collect: [ :offset | Scanner lineAndColumnOf: offset in: source ]) ]
]

{ #category : #tests }
ScannerTest >> testTheTokensOfALongSourceAreCountedInOnePass [
	"tokensOf: counts its tokens' positions in one pass (slice WS-K78): 6 001 tokens over 1 500
	lines take a small part of the test's step budget (200 million steps). Counted from the start
	for each token, as currentToken counts one, they would run past it about nine times over, and
	this test would end at the budget."
	| stream tokens |
	stream := WriteStream on: String new.
	1500 timesRepeat: [ stream nextPutAll: 'x := 1.'; nextPut: Character lf ].
	tokens := Scanner tokensOf: stream contents.
	self assert: tokens size equals: 6001.
	self assert: { (tokens at: 3003) kind. (tokens at: 3003) line. (tokens at: 3003) column } equals: #(#integer 751 6) asArray.
	self assert: { tokens last kind. tokens last line. tokens last column } equals: #(#eof 1501 1) asArray
]

{ #category : #tests }
ScannerTest >> testTokensCarryLineAndColumn [
	| tokens |
	tokens := Scanner tokensOf: 'foo' , (String with: Character lf) , '  bar: $é baz'.
	self assert: (tokens collect: [ :each | Array with: each kind with: each line with: each column ]) equals: {
		{ #identifier. 1. 1 }. { #keyword. 2. 3 }. { #character. 2. 8 }. { #identifier. 2. 11 }. { #eof. 2. 14 } }
]

{ #category : #tests }
ScannerTest >> testTextOfSpans [
	self assert: (Scanner textOf: 'hello' from: 0 to: 3) equals: 'hel'.
	self assert: (Scanner textOf: 'hello' from: 3 to: 99) equals: 'lo'.
	self assert: (Scanner textOf: 'hello' from: 5 to: 5) equals: ''
]

{ #category : #tests }
ScannerTest >> testAFloatWithAHugeExponentIsReadAtOnce [
	"No power of ten is computed for it: until 0.9.2 these did not end."
	self assert: (NumberParts parse: '1.5e2147483647') floatValue equals: Float infinity.
	self assert: (NumberParts parse: '-1.5e2147483647') floatValue equals: Float infinity negated.
	self assert: (NumberParts parse: '1.5e-2147483647') floatValue equals: 0.0.
	self assert: (NumberParts parse: '0.0e2147483647') floatValue equals: 0.0.
	self assert: '1.5e2147483647' asNumber equals: Float infinity.
	self assert: (Compiler evaluate: '1.5e2147483647') equals: Float infinity
]

{ #category : #tests }
ScannerTest >> testFloatsAtTheEndsOfTheRangeAreTheNearest [
	"With more digits than a Float holds the quotient is not whole: near the largest Float it came
	out infinite, and below the normal numbers it was rounded twice."
	| zeros |
	zeros := String new: 307 withAll: $0.
	self assert: (NumberParts parse: '15' , zeros , '.5') floatValue equals: 1.5e308.
	self assert: (NumberParts parse: '1.' , (String new: 400 withAll: $3) , 'e308') floatValue equals: 1.3333333333333333e308.
	self assert: (NumberParts parse: '1.7976931348623157e308') floatValue equals: Float fmax.
	self assert: (NumberParts parse: '1.7976931348623159e308') floatValue equals: Float infinity.
	self assert: (NumberParts parse: '3353316649425.7486735647860e-321') floatValue equals: 3353316649425.7486735647860e-321.
	self assert: (NumberParts parse: '2.2250738585072011e-308') floatValue equals: 2.2250738585072011e-308.
	self assert: (NumberParts parse: '5.0e-324') floatValue equals: 5.0e-324.
	self assert: (NumberParts parse: '2.4e-324') floatValue equals: 0.0
]
