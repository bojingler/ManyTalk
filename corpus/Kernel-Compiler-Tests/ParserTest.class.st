"The Parser against the tests of mt_syntax::parser (ADR-021 B.1, slice WS-B6.1): every fixture of
parser.rs — method patterns, pragmas and temporaries in either order, the declaration forms of
ADR-012 §1 with their spans and errors, precedence, negative numbers against binary minus, the
literals, the Smalltalk-80 literal arrays with Pharo's tolerances, blocks, cascades, statements
and doits, assignment targets, brace arrays, comments in odd places, parenthesised spans, the
positions errors carry and the full method shape — with the trees rendered in the compact prefix
form of the Rust tests (ProgramNode printOn:) and every error's message and span the Rust parser's.
Since slice WS-B8.2 also the quoted literals' values decoded from the source's bytes, byte for byte
and of the ASCII kind exactly when their bytes are ASCII, and long literals parsed in time linear in
their length, a ratio of two sizes rather than a time limit; the class side builds the synthetic
sources and times them for MethodCompilerTest too."
Class {
	#name : #ParserTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
ParserTest >> method: aString [
	^ Parser parseMethod: aString
]

{ #category : #helpers }
ParserTest >> methodError: aString [
	"The ParseError of a method source that must not parse."
	| error |
	error := [ Parser parseMethod: aString. nil ] on: ParseError do: [ :e | e return: e ].
	self assert: error notNil description: aString , ' parsed'.
	^ error
]

{ #category : #helpers }
ParserTest >> expression: aString [
	"The single statement of the doit aString."
	| statements |
	statements := Parser parseExpressions: aString.
	self assert: statements size equals: 1.
	^ statements first
]

{ #category : #helpers }
ParserTest >> expressionError: aString [
	| error |
	error := [ Parser parseExpressions: aString. nil ] on: ParseError do: [ :e | e return: e ].
	self assert: error notNil description: aString , ' parsed'.
	^ error
]

{ #category : #helpers }
ParserTest >> render: aString [
	^ (self expression: aString) printString
]

{ #category : #helpers }
ParserTest >> literal: aString [
	| node |
	node := self expression: aString.
	self assert: (node isLiteralNode or: [ node isLiteralArrayNode ]) description: aString.
	^ node
]

{ #category : #helpers }
ParserTest >> quoted: aTemplate [
	"aTemplate with every Q written as a quote, so that a test spells a quoted literal legibly:
	'QéQQxQ' is the source 'é''x'."
	^ aTemplate collect: [ :each | each = $Q ifTrue: [ $' ] ifFalse: [ each ] ]
]

{ #category : #'synthetic sources' }
ParserTest class >> literalText: aSize first: aCharacter [
	"About aSize bytes of literal text for slice WS-B8.2's synthetic sources, aCharacter first and
	a quote every 64 characters after it, else a: { the text with every quote doubled, as a source
	spells it inside quotes. the text, the literal's value }. Built with StringBuilders, as a
	non-ASCII String's , enumerates it by index."
	| source value |
	source := StringBuilder new.
	value := StringBuilder new.
	source nextPut: aCharacter.
	value nextPut: aCharacter.
	2 to: aSize do: [ :index |
		index \\ 64 = 0
			ifTrue: [ source nextPutAll: ''''''. value nextPut: $' ]
			ifFalse: [ source nextPut: $a. value nextPut: $a ] ].
	^ Array with: source contents with: value contents
]

{ #category : #'synthetic sources' }
ParserTest class >> symbolText: aSize [
	"A name of about aSize bytes, é and then a."
	| builder |
	builder := StringBuilder new.
	builder nextPut: (Character value: 233).
	3 to: aSize do: [ :index | builder nextPut: $a ].
	^ builder contents
]

{ #category : #'synthetic sources' }
ParserTest class >> literalsSourceOf: aSize [
	"The method literals, slice WS-B8.2's synthetic sources of about aSize bytes each, each
	beginning with é: a comment, then a brace array of a string literal and a quoted symbol of
	literalText:first:'s text and a symbol of letters (symbolText:)."
	| text |
	text := (self literalText: aSize first: (Character value: 233)) at: 1.
	^ StringBuilder new
		nextPutAll: 'literals "';
		nextPutAll: text;
		nextPutAll: '" ^ { ''';
		nextPutAll: text;
		nextPutAll: '''. #''';
		nextPutAll: text;
		nextPutAll: '''. #';
		nextPutAll: (self symbolText: aSize);
		nextPutAll: ' }';
		contents
]

{ #category : #'synthetic sources' }
ParserTest class >> keysSourceOf: aSize [
	"The method keys, a string literal and a symbol of about aSize bytes each, é first and no quote
	doubled (symbolText:): what a literal frame's sharing keys cost (CodeGenerator keyOfString:,
	keyOfSymbol:) beside a parse that costs little."
	| text |
	text := self symbolText: aSize.
	^ StringBuilder new
		nextPutAll: 'keys ^ { ''';
		nextPutAll: text;
		nextPutAll: '''. #';
		nextPutAll: text;
		nextPutAll: ' }';
		contents
]

{ #category : #'synthetic sources' }
ParserTest class >> millisecondsWithoutPausesToRun: aBlock [
	"The wall-clock milliseconds aBlock takes, less the collections' pauses inside it (ADR-021
	E.1's counters, as BorrowTest subtracts them: a GC-stress run collects inside the block)."
	| started pausesBefore |
	started := SystemClock monotonicMillis.
	pausesBefore := RuntimeDiagnostics collections at: 2.
	aBlock value.
	^ SystemClock monotonicMillis - started - (RuntimeDiagnostics collections at: 2) + pausesBefore
]

{ #category : #'synthetic sources' }
ParserTest class >> bestOf: aCount large: aLargeBlock small: aSmallBlock [
	"{ the fewest milliseconds aLargeBlock took. the fewest aSmallBlock took } over aCount rounds,
	the two alternating, the collections' pauses subtracted: the pair a test of time linear in a
	literal's length compares, the best rounds being the least disturbed by a loaded machine."
	| var large var small |
	large := SmallInteger maxVal.
	small := SmallInteger maxVal.
	aCount timesRepeat: [
		large := large min: (self millisecondsWithoutPausesToRun: aLargeBlock).
		small := small min: (self millisecondsWithoutPausesToRun: aSmallBlock) ].
	^ Array with: large with: small
]

{ #category : #helpers }
ParserTest >> assert: anError mentions: aFragment [
	self assert: (anError problem includesSubstring: aFragment) description: anError problem , ' lacks ' , aFragment
]

{ #category : #helpers }
ParserTest >> temporariesOf: aString [
	^ (self method: aString) temporaries collect: [ :each | each printString ]
]

{ #category : #tests }
ParserTest >> testMethodPatterns [
	| var m |
	m := self method: 'foo ^ self'.
	self assert: m selector equals: #foo.
	self assert: m arguments isEmpty.
	self assert: (Array with: m start with: m end) equals: #(0 10) asArray.
	m := self method: '+ aNumber ^ 1'.
	self assert: m selector equals: #+.
	self assert: m arguments first name equals: #aNumber.
	self assert: (Array with: m arguments first start with: m arguments first end) equals: #(2 9) asArray.
	m := self method: '| aBoolean ^ true'.
	self assert: (Array with: m selector with: m arguments size) equals: #(#| 1) asArray.
	m := self method: 'at: index put: value' , (String withAll: { Character cr. Character tab }) , '^ self'.
	self assert: m selector equals: #at:put:.
	self assert: (m arguments collect: [ :each | each name ]) equals: #(#index #value) asArray.
	self assert: (self methodError: '') mentions: 'method pattern expected'.
	self assert: (self methodError: '3 foo') mentions: 'method pattern expected'.
	self assert: (self methodError: 'foo: bar: baz') mentions: 'argument name expected'.
	self assert: (self methodError: 'foo: 3') mentions: 'argument name expected'.
	self assert: (self methodError: '+ 3') mentions: 'argument name expected'.
	self assert: (self methodError: 'at: self') mentions: 'reserved word ''self'''
]

{ #category : #tests }
ParserTest >> testTemporariesAndPragmasInEitherOrder [
	| var m |
	m := self method: 'foo | a b | <primitive: 60> <foo> ^ a'.
	self assert: (m temporaries collect: [ :each | each name ]) equals: #(#a #b) asArray.
	self assert: m pragmas size equals: 2.
	self assert: m pragmas first selector equals: #primitive:.
	self assert: (m pragmas first arguments collect: [ :each | each printString ]) equals: #('60') asArray.
	self assert: (m pragmas first sourceIn: 'foo | a b | <primitive: 60> <foo> ^ a') equals: '<primitive: 60>'.
	self assert: (m pragmas at: 2) selector equals: #foo.
	self assert: (m pragmas at: 2) arguments isEmpty.
	m := self method: 'foo <primitive: ''name'' module: ''m'' error: ec> | x | ^ x'.
	self assert: m pragmas first selector equals: #primitive:module:error:.
	self assert: (m pragmas first arguments collect: [ :each | each printString ]) equals: #('''name''' '''m''' '#ec') asArray.
	self assert: (m pragmas first arguments collect: [ :each | each kind ]) equals: #(#string #string #symbol) asArray.
	self assert: m temporaries first name equals: #x.
	m := self method: 'foo <foo: #(a b) bar: -1> < + 3> <x: true y: nil z: $a w: #[1]> ^ nil'.
	self assert: (m pragmas first arguments first elements collect: [ :each | each value ]) equals: #(#a #b) asArray.
	self assert: (m pragmas first arguments at: 2) value equals: -1.
	self assert: (m pragmas at: 2) selector equals: #+.
	self assert: (m pragmas at: 2) arguments first value equals: 3.
	self assert: ((m pragmas at: 3) arguments collect: [ :each | each kind ]) equals: #(#true #nil #character #byteArray) asArray.
	self assert: ((m pragmas at: 3) arguments at: 4) value equals: #[1].
	m := self method: 'foo || ^ 1'.
	self assert: m temporaries isEmpty.
	self assert: (self methodError: 'foo | a') mentions: '''|'' expected to close temporaries'.
	self assert: (self methodError: 'foo | 3 |') mentions: '''|'' expected to close temporaries'.
	self assert: (self methodError: 'foo | self |') mentions: 'reserved word'.
	self assert: (self methodError: 'foo <primitive: 60') mentions: '''>'' expected'.
	self assert: (self methodError: 'foo <foo: bar>') mentions: 'literal expected as pragma argument'.
	self assert: (self methodError: 'foo <3>') mentions: 'pragma selector expected'.
	self assert: (self methodError: 'foo < >') mentions: 'pragma selector expected'.
	self assert: (self methodError: 'foo <>') mentions: 'expression expected, found binary selector ''<>'''.
	self assert: (self methodError: 'foo ^ 1. <foo>') mentions: 'expression expected'.
	self assert: (self methodError: 'foo x. <foo>') mentions: 'expression expected'
]

{ #category : #tests }
ParserTest >> testTemporariesDeclarationForms [
	| var block doit |
	self assert: (self temporariesOf: 'foo | a b | ^ a') equals: #('a' 'b') asArray.
	self assert: (self temporariesOf: 'foo | var a | ^ a') equals: #('var a') asArray.
	self assert: (self temporariesOf: 'foo | count := 0  var total  item | ^ item') equals: #('count := 0' 'var total' 'item') asArray.
	self assert: (self temporariesOf: 'foo | a := -1 b := 1.5 c := $x d := ''it''''s'' e := #sym f := #(1 2) g := #[3] h := nil | ^ a')
		equals: #('a := -1' 'b := 1.5' 'c := $x' 'd := ''it''s''' 'e := #sym' 'f := #(2)' 'g := #[1]' 'h := nil') asArray.
	self assert: (self temporariesOf: 'foo | a := x b := self c := thisContext | ^ a') equals: #('a := x' 'b := self' 'c := thisContext') asArray.
	self assert: (self temporariesOf: 'foo | a := [ :e | e ] b := { 1. 2 } c := (x foo: 1) d := (1 + 2) | ^ a')
		equals: #('a := [1 args, 0 temps, 1 stmts]' 'b := {2}' 'c := (x foo: 1)' 'd := (1 + 2)') asArray.
	self assert: (self temporariesOf: 'foo | var | ^ var') equals: #('var') asArray.
	self assert: (self temporariesOf: 'foo | var := 3 | ^ var') equals: #('var := 3') asArray.
	self assert: (self temporariesOf: 'foo | var var | ^ var') equals: #('var var') asArray.
	self assert: (self temporariesOf: 'foo | x var | ^ x') equals: #('x' 'var') asArray.
	self assert: (self temporariesOf: 'foo | x := self foo | ^ x') equals: #('x := self' 'foo') asArray.
	self assert: (self temporariesOf: 'foo | x := 3 var y z := y | ^ x') equals: #('x := 3' 'var y' 'z := y') asArray.
	self assert: (self render: 'var := var foo') equals: '(var := (var foo))'.
	block := self expression: '[ :a | | b := a var c | c := b. c ]'.
	self assert: (block temporaries collect: [ :each | each printString ]) equals: #('b := a' 'var c') asArray.
	self assert: (block temporaries collect: [ :each | each form ]) equals: #(#initialised #cell) asArray.
	block := self expression: '[ :a || b := (a + 1) | b ]'.
	self assert: (block temporaries collect: [ :each | each printString ]) equals: #('b := (a + 1)') asArray.
	doit := Parser parseDoIt: '| x := 3 var y | y := x. y + 1'.
	self assert: (doit temporaries collect: [ :each | each printString ]) equals: #('x := 3' 'var y') asArray.
	self assert: doit statements size equals: 2.
	self assert: (self method: 'foo | a | ^ a') temporaries first form equals: #binding
]

{ #category : #tests }
ParserTest >> testTemporariesDeclarationSpans [
	| source m |
	source := 'foo | a var b c := (1 + 2) | ^ a'.
	m := self method: source.
	self assert: (m temporaries first sourceIn: source) equals: 'a'.
	self assert: (m temporaries first variable sourceIn: source) equals: 'a'.
	self assert: ((m temporaries at: 2) sourceIn: source) equals: 'var b'.
	self assert: ((m temporaries at: 2) variable sourceIn: source) equals: 'b'.
	self assert: (m temporaries at: 2) isCell.
	self assert: ((m temporaries at: 3) sourceIn: source) equals: 'c := (1 + 2)'.
	self assert: ((m temporaries at: 3) initialiser sourceIn: source) equals: '(1 + 2)'.
	self assert: m temporaries first initialiser isNil.
	self assert: m statements size equals: 1
]

{ #category : #tests }
ParserTest >> testTemporariesDeclarationErrors [
	| hint |
	hint := 'an initialiser is a literal, a variable, a block or a parenthesised expression'.
	#('foo | x := 3 + 4 | ^ x' 'foo | x := y foo: 3 | ^ x' 'foo | x := 3. y | ^ x' 'foo | x := 3 || ^ x') do: [ :source |
		self assert: (self methodError: source) mentions: hint ].
	self assert: ((self methodError: 'foo | x := 3 + 4 | ^ x') excerptIn: 'foo | x := 3 + 4 | ^ x') equals: '+'.
	self assert: (self methodError: 'foo | var x := 3 | ^ x') mentions: 'a ''var'' cell takes no initialiser'.
	self assert: (self methodError: 'foo | x := | ^ x') mentions: 'expression expected, found binary selector ''|'''.
	self assert: (self methodError: 'foo | x := ^ 3 | ^ x') mentions: 'unexpected ''^'''.
	self assert: (self methodError: 'foo | var self | ^ 1') mentions: 'reserved word ''self'''.
	self assert: (self methodError: 'foo | self := 3 | ^ 1') mentions: 'reserved word ''self'''.
	self assert: (self methodError: 'foo | x := 3') mentions: '''|'' or a declaration expected after the initialiser, found end of input'.
	self assert: (self expressionError: '[ :a | | b := a + 1 | b ]') mentions: hint
]

{ #category : #tests }
ParserTest >> testPrecedenceUnaryBinaryKeyword [
	self assert: (self render: 'a foo bar') equals: '((a foo) bar)'.
	self assert: (self render: 'a + b * c') equals: '((a + b) * c)'.
	self assert: (self render: 'a foo + b bar') equals: '((a foo) + (b bar))'.
	self assert: (self render: 'a at: b + c put: d foo') equals: '(a at:put: (b + c) (d foo))'.
	self assert: (self render: 'a at: (b at: c)') equals: '(a at: (b at: c))'.
	self assert: (self render: '(a foo: b) bar') equals: '((a foo: b) bar)'.
	self assert: (self render: 'a -> b , c') equals: '((a -> b) , c)'.
	self assert: (self render: 'a <= b | c') equals: '((a <= b) | c)'.
	self assert: (self render: 'x := y := 3') equals: '(x := (y := 3))'.
	self assert: (self render: 'x := a foo: b') equals: '(x := (a foo: b))'.
	self assert: (self render: '(x := 3) + 1') equals: '((x := 3) + 1)'.
	self assert: (self expression: 'a foo: b') kind equals: #keyword.
	self assert: (self expression: 'a + b') kind equals: #binary.
	self assert: (self expression: 'a foo') kind equals: #unary
]

{ #category : #tests }
ParserTest >> testNegativeNumbersVersusBinaryMinus [
	| e |
	self assert: (self render: '3-4') equals: '(3 - 4)'.
	self assert: (self render: '3 -4') equals: '(3 - 4)'.
	self assert: (self render: '3 - 4') equals: '(3 - 4)'.
	self assert: (self render: '3 - -4') equals: '(3 - -4)'.
	self assert: (self render: '3--4') equals: '(3 -- 4)'.
	self assert: (self render: 'x-1') equals: '(x - 1)'.
	self assert: (self render: 'x - -1 abs') equals: '(x - (-1 abs))'.
	self assert: (self render: '-1 abs') equals: '(-1 abs)'.
	self assert: (self render: 'x := -1.5e2') equals: '(x := -1.5e2)'.
	self assert: (self render: 'x at: -1') equals: '(x at: -1)'.
	self assert: (self render: 'x+-1') equals: '(x +- 1)'.
	self assert: (self render: 'x + -1') equals: '(x + -1)'.
	self assert: (self literal: '-16r8000') value equals: -32768.
	self assert: (self literal: '-3s2') kind equals: #scaledDecimal.
	self assert: (self literal: '-3s2') scale equals: 2.
	e := self expression: '-42'.
	self assert: (Array with: e start with: e end) equals: #(0 3) asArray.
	self assert: e value equals: -42.
	self assert: (self expressionError: '- 4') mentions: 'expression expected'.
	self assert: (self expressionError: '3 - - 4') mentions: 'expression expected'.
	self assert: (self expressionError: 'x := -y') mentions: 'expression expected'
]

{ #category : #tests }
ParserTest >> testLiterals [
	self assert: (self literal: '42') value equals: 42.
	self assert: (self literal: '16rFF') value equals: 255.
	self assert: (self literal: '16rFF') text equals: '16rFF'.
	self assert: (self literal: '1e3') value equals: 1000.
	self assert: (self literal: '123456789012345678901234567890') value equals: 123456789012345678901234567890.
	self assert: ((self literal: '1.5') value ieeeEquals: 1.5).
	self assert: ((self literal: '1.0e-5') value ieeeEquals: 1.0e-5).
	self assert: ((self literal: '1e-3') value ieeeEquals: 1e-3).
	self assert: ((self literal: '2r1.1e2') value ieeeEquals: 6.0).
	self assert: (self literal: '1.5s2') kind equals: #scaledDecimal.
	self assert: (self literal: '1.5s2') value class equals: ScaledDecimal.
	self assert: (self literal: '1.5s2') value printString equals: '1.50s2'.
	self assert: (self literal: '-3.25s2') value equals: -13 / 4.
	self assert: (self literal: '1.234s2') value scale equals: 3.
	self assert: (self literal: '16r1Fs2') value isNil.
	self assert: (self literal: '3s') scale equals: 0.
	self assert: (self literal: '3s') value printString equals: '3s0'.
	self assert: (self literal: '''it''''s''') value equals: 'it''s'.
	self assert: (self literal: '''''') value equals: ''.
	self assert: (self literal: '#foo') value equals: #foo.
	self assert: (self literal: '#foo:bar:') value equals: #foo:bar:.
	self assert: (self literal: '#+') value equals: #+.
	self assert: (self literal: '#''hello world''') value equals: #'hello world'.
	self assert: (self literal: '#''it''''s''') value equals: #'it''s'.
	self assert: (self literal: '##foo') value equals: #foo.
	self assert: (self literal: '###''x y''') value equals: #'x y'.
	self assert: (self literal: '$a') value equals: $a.
	self assert: (self literal: '$ ') value equals: Character space.
	self assert: (self literal: '$''') value equals: $'.
	self assert: (self literal: '$é') value equals: (Character value: 233).
	self assert: (self literal: 'nil') kind equals: #nil.
	self assert: (self literal: 'true') value equals: true.
	self assert: (self literal: 'false') value equals: false.
	self assert: (self literal: '#[1 2 255 16rFF]') value equals: #[1 2 255 255].
	self assert: (self literal: '#[]') value equals: #[].
	self assert: (self expressionError: '#[256]') mentions: 'between 0 and 255'.
	self assert: (self expressionError: '#[-1]') mentions: 'between 0 and 255'.
	self assert: (self expressionError: '#[1.5]') mentions: 'between 0 and 255'.
	self assert: (self expressionError: '#[1 2') mentions: ''']'' expected'
]

{ #category : #tests }
ParserTest >> testLiteralArraysFollowSmalltalk80Rules [
	| var array |
	array := self literal: '#(1 $a ''x'' foo #bar (1 2) #(3) true false nil #[1 2] foo: at:put: a:b + -5 1.5)'.
	self assert: (array elements collect: [ :each | each printString ])
		equals: #('1' '$a' '''x''' '#foo' '#bar' '#(2)' '#(1)' 'true' 'false' 'nil' '#[2]' '#foo:' '#at:put:' '#a:b' '#+' '-5' '1.5') asArray.
	self assert: (array elements at: 6) literalValue equals: #(1 2).
	self assert: array literalValue equals: #(1 $a 'x' #foo #bar #(1 2) #(3) true false nil #[1 2] #foo: #at:put: #a:b #+ -5 1.5).
	array := self literal: '#(((1)) ())'.
	self assert: array literalValue equals: #(#(#(1)) #()).
	self assert: (self literal: '#(1 - 2)') literalValue equals: #(1 #- 2).
	self assert: (self literal: '#( double x; double y; )') literalValue equals: #(double x ; double y ;).
	self assert: (self literal: '#(. ^ : := [ ] { })') literalValue equals: #(. ^ : := [ ] { }).
	self assert: ((self literal: '#(. ^ : := [ ] { })') literalValue collect: [ :each | each asString ]) equals: #('.' '^' ':' ':=' '[' ']' '{' '}') asArray.
	self assert: (self expressionError: '#(1 2') mentions: ''')'' expected to close literal array'.
	self assert: (self expressionError: '#(1 ''x') mentions: 'unterminated string'
]

{ #category : #tests }
ParserTest >> testQuotedLiteralsAreDecodedFromTheBytes [
	"Slice WS-B8.2: a string's and a quoted symbol's value is decoded from the source's bytes with
	one quote of each doubled pair dropped, a symbol's after its hashes — character for character
	and byte for byte the text parser::unquote answers, and of the ASCII kind (ADR-021 E.4 b)
	exactly when its bytes are ASCII, as the fixpoint compares the two compilers' literals (B.4):
	doubled quotes alone, first, last and adjacent, characters of two, three and four bytes beside
	them, the empty literal, symbols and literal arrays, long literals beginning with é or a."
	| e euro smile cases long ascii |
	e := Character value: 233.
	euro := Character value: 8364.
	smile := Character value: 128512.
	cases := {
		'QQ' -> ''.
		'QQQQ' -> (self quoted: 'Q').
		'QQQQQQ' -> (self quoted: 'QQ').
		'QQQéQQQ' -> (self quoted: 'QéQ').
		'Q€QQ😀QQQQQ' -> (String withAll: { euro. $'. smile. $'. $' }).
		'Qa€bQ' -> (String withAll: { $a. euro. $b }) }.
	cases do: [ :each |
		| value |
		value := (self literal: (self quoted: each key)) value.
		self assert: value equals: each value.
		self assert: value asByteArray equals: each value asByteArray.
		self assert: (RuntimeDiagnostics isAscii: value) equals: (each value allSatisfy: [ :c | c codePoint < 128 ]) ].
	self assert: (self literal: (self quoted: '#QéQQxQ')) value equals: (String withAll: { e. $'. $x }) asSymbol.
	self assert: (self literal: (self quoted: '##QaQQQ')) value equals: #'a'''.
	self assert: (self literal: '#éa:b:') value equals: (String withAll: { e. $a. $:. $b. $: }) asSymbol.
	self assert: (self literal: (self quoted: '#(QéQQQ #Q€Q é)')) literalValue
		equals: { String withAll: { e. $' }. (String with: euro) asSymbol. (String with: e) asSymbol } asLiteralArray.
	long := self class literalText: 8192 first: e.
	self assert: (self literal: (StringBuilder new nextPut: $'; nextPutAll: (long at: 1); nextPut: $'; contents)) value asByteArray
		equals: (long at: 2) asByteArray.
	self assert: (self literal: (StringBuilder new nextPutAll: '#'''; nextPutAll: (long at: 1); nextPut: $'; contents)) value
		equals: (long at: 2) asSymbol.
	self assert: (self literal: (StringBuilder new nextPut: $#; nextPutAll: (self class symbolText: 8192); contents)) value
		equals: (self class symbolText: 8192) asSymbol.
	ascii := self class literalText: 8192 first: $a.
	self assert: (RuntimeDiagnostics isAscii: (self literal: (StringBuilder new nextPut: $'; nextPutAll: (ascii at: 1); nextPut: $'; contents)) value).
	self deny: (RuntimeDiagnostics isAscii: (self literal: (StringBuilder new nextPut: $'; nextPutAll: (long at: 1); nextPut: $'; contents)) value)
]

{ #category : #tests }
ParserTest >> testLongLiteralsParseInTimeLinearInTheirLength [
	<runsAlone>
	"Slice WS-B8.2 (ADR-022's notes): a literal costs time linear in its length whatever its
	characters. Unquoting the token's decoded String by index — copyFrom:to:, includesSubstring:
	and do: — was quadratic in the length of a literal holding a non-ASCII character, whose String
	indexes its characters in linear time (ADR-021 E.4 b): WebAssets' pieces of 8 KB parsed in
	about 2 s (web/EMBED.md). A method holding a comment, a string literal, a quoted symbol and a
	symbol of 64 KB each, each beginning with é, parses within two and a half times what 64 methods
	of a 64th of their size take together — the same bytes, which take about as long either way —,
	where the quadratic paths took 7.7 times (main cfc388f: 7284 against 949 ms); the best of three
	rounds, the collections' pauses subtracted (bestOf:large:small:)."
	| large small times |
	large := self class literalsSourceOf: 65536.
	small := self class literalsSourceOf: 1024.
	times := self class bestOf: 3 large: [ Parser parseMethod: large ] small: [ 64 timesRepeat: [ Parser parseMethod: small ] ].
	self
		assert: 2 * (times at: 1) <= ((5 * (times at: 2)) max: 100)
		description: 'the 64 KB literals parsed in ' , (times at: 1) rounded printString , ' ms, 64 sources of 1 KB in ' , (times at: 2) rounded printString , ' ms'
]

{ #category : #tests }
ParserTest >> testBlocks [
	| block |
	block := self expression: '[ :a :b | | t | t := a + b. t ]'.
	self assert: (block arguments collect: [ :each | each name ]) equals: #(#a #b) asArray.
	self assert: block temporaries first name equals: #t.
	self assert: block statements size equals: 2.
	self assert: (Array with: block start with: block end) equals: #(0 31) asArray.
	self assert: (self render: '[]') equals: '[0 args, 0 temps, 0 stmts]'.
	self assert: (self render: '[ | t | ]') equals: '[0 args, 1 temps, 0 stmts]'.
	self assert: (self render: '[:x]') equals: '[1 args, 0 temps, 0 stmts]'.
	self assert: (self render: '[:x | ]') equals: '[1 args, 0 temps, 0 stmts]'.
	self assert: (self render: '[:x || t | t]') equals: '[1 args, 1 temps, 1 stmts]'.
	self assert: (self render: '[:x | x | 1]') equals: '[1 args, 0 temps, 1 stmts]'.
	self assert: (self render: '[ ^ 1 ]') equals: '[0 args, 0 temps, 1 stmts]'.
	self assert: (self render: '[ 1. 2. ]') equals: '[0 args, 0 temps, 2 stmts]'.
	self assert: (self expression: '[ :x | ^ x ]') statements first isReturnNode.
	self assert: (self expressionError: '[ :x x ]') mentions: '''|'' expected after block parameters'.
	self assert: (self expressionError: '[ :self | ]') mentions: 'reserved word ''self'''.
	self assert: (self expressionError: '[ : | ]') mentions: 'block parameter name expected'.
	self assert: (self expressionError: '[ 1') mentions: ''']'' expected to close block opened at line 1, column 1'.
	self assert: (self expressionError: '[ 1 )') mentions: 'unmatched '')'''.
	self assert: (self expressionError: 'x foo: :y') mentions: 'unexpected '':'''
]

{ #category : #tests }
ParserTest >> testCascades [
	| e source |
	self assert: (self render: 'Transcript show: ''a''; cr; nextPutAll: ''b''; + 1') equals: '(Transcript; show: ''a''; cr; nextPutAll: ''b''; + 1)'.
	self assert: (self render: 'a foo bar; baz') equals: '((a foo); bar; baz)'.
	self assert: (self render: 'a foo; -1') equals: '(a; foo; - 1)'.
	self assert: (self render: 'super foo; bar') equals: '(super; foo; bar)'.
	source := 'x foo: 1 bar: 2; baz'.
	e := self expression: source.
	self assert: e receiver name equals: #x.
	self assert: (e messages first sourceIn: source) equals: 'foo: 1 bar: 2'.
	self assert: e messages first kind equals: #keyword.
	self assert: e messages first isCascadeMessage.
	self assert: ((e messages at: 2) sourceIn: source) equals: 'baz'.
	self assert: (e messages at: 2) kind equals: #unary.
	self assert: (Array with: e start with: e end) equals: #(0 20) asArray.
	self assert: (self expression: 'super foo; bar') isSuperSend.
	self assert: (self expressionError: '3; foo') mentions: 'cascade receiver must be a message send'.
	self assert: (self expressionError: 'x; foo') mentions: 'cascade receiver must be a message send'.
	self assert: (self expressionError: 'x foo;') mentions: 'message expected after '';'''.
	self assert: (self expressionError: 'x foo; 3') mentions: 'message expected after '';'''.
	self assert: (self expressionError: 'x foo; nil') mentions: 'message expected after '';'''.
	self assert: (self expressionError: 'x foo; ^ 1') mentions: 'message expected after '';'''
]

{ #category : #tests }
ParserTest >> testStatementsReturnsAndDoits [
	| source m doit |
	source := 'foo' , (String withAll: { Character cr. Character tab }) , '| a |' , (String withAll: { Character cr. Character tab }) , 'a := 1.' , (String withAll: { Character cr. Character tab }) , '^ a + 1'.
	m := self method: source.
	self assert: m statements size equals: 2.
	self assert: (m statements at: 2) isReturnNode.
	self assert: ((m statements at: 2) sourceIn: source) equals: '^ a + 1'.
	doit := Parser parseDoIt: '| x | x := 3. x + 4.'.
	self assert: doit temporaries first name equals: #x.
	self assert: doit statements size equals: 2.
	self assert: (Array with: doit start with: doit end) equals: #(0 20) asArray.
	self assert: (Parser parseDoIt: '') statements isEmpty.
	self assert: (Parser parseDoIt: '"only a comment"') statements isEmpty.
	self assert: (Parser parseDoIt: '"only a comment"') comments size equals: 1.
	self assert: (Parser parseExpressions: '^ thisContext') size equals: 1.
	self assert: (Parser parseExpressions: 'a. b.. c. .') size equals: 3.
	self assert: (Parser parseExpressions: '. a') size equals: 1.
	self assert: (self render: 'thisContext sender') equals: '(thisContext sender)'.
	self assert: (self render: 'RBCondition true') equals: '(RBCondition true)'.
	self assert: (self render: 'x nil foo') equals: '((x nil) foo)'.
	self assert: (self method: 'foo ^ 1. 2') statements size equals: 2.
	self assert: (self render: '[ ^ 1. 2 ]') equals: '[0 args, 0 temps, 2 stmts]'.
	self assert: (self methodError: 'foo ^') mentions: 'expression expected, found end of input'.
	self assert: (self methodError: 'foo ^ ^ 1') mentions: 'unexpected ''^'''.
	self assert: (self methodError: 'foo x y: 1 3') mentions: 'expected ''.'' or end of input after statement, found number ''3'''.
	self assert: (self methodError: 'foo x y: 1 ''str''') mentions: 'found string literal'.
	self assert: (self methodError: 'foo x ]') mentions: 'unmatched '']'''.
	self assert: (self methodError: 'foo x }') mentions: 'unmatched ''}'''.
	self assert: (self methodError: 'foo ]') mentions: 'expression expected, found '']'''.
	self assert: (self methodError: 'foo (1 + 2') mentions: ''')'' expected to close parenthesis'.
	self assert: (self methodError: 'foo x :=') mentions: 'expression expected'.
	self assert: (self methodError: 'foo x foo:') mentions: 'expression expected'
]

{ #category : #tests }
ParserTest >> testAssignmentTargets [
	| error |
	self assert: (self render: 'x:=3') equals: '(x := 3)'.
	error := self expressionError: '3 := 4'.
	self assert: error mentions: 'invalid assignment target'.
	self assert: (Array with: error start with: error end) equals: #(0 1) asArray.
	self assert: (self expressionError: 'nil := 4') mentions: 'cannot assign to reserved word ''nil'''.
	self assert: (self expressionError: 'x foo := 4') mentions: 'invalid assignment target'.
	self assert: (self expressionError: 'self := 4') mentions: 'cannot assign to reserved word ''self'''.
	self assert: (self expressionError: 'thisContext := 4') mentions: 'cannot assign to reserved word'.
	self assert: (self expressionError: ':= 4') mentions: 'variable expected before '':='''.
	self assert: (self expressionError: 'x := ') mentions: 'expression expected, found end of input'
]

{ #category : #tests }
ParserTest >> testBraceArrays [
	| e |
	self assert: (self render: '{}') equals: '{0}'.
	self assert: (self render: '{1. 2 + 3. x foo: 4.}') equals: '{3}'.
	self assert: (self render: '{1. {2}}') equals: '{2}'.
	e := self expression: '{ 1 . 2 }'.
	self assert: (Array with: e start with: e end) equals: #(0 9) asArray.
	self assert: (self expressionError: '{1') mentions: '''}'' expected to close brace array'.
	self assert: (self expressionError: '{1 2}') mentions: 'expected ''.'' or ''}'' after statement'.
	self assert: ((self expression: '{ 1. ^ 2 }') elements at: 2) isReturnNode
]

{ #category : #tests }
ParserTest >> testCommentsInOddPlaces [
	| source m e |
	source := 'foo: "c1" x "c2" | "c3" t "c4" | "c5" <primitive: "c6" 1> ^ "c7" x "c8" foo: "c9" t "c10"'.
	m := self method: source.
	self assert: m comments size equals: 10.
	self assert: (Scanner textOf: source from: m comments first key to: m comments first value) equals: '"c1"'.
	self assert: (Scanner textOf: source from: (m comments at: 10) key to: (m comments at: 10) value) equals: '"c10"'.
	self assert: m selector equals: #foo:.
	self assert: m temporaries size equals: 1.
	self assert: m pragmas size equals: 1.
	self assert: (Array with: m start with: m end) equals: (Array with: 0 with: source size - 6).
	e := self expression: '#(1 "two" 3) "c"'.
	self assert: (Array with: e start with: e end) equals: #(0 12) asArray.
	self assert: (self methodError: 'foo "unterminated') mentions: 'unterminated comment'
]

{ #category : #tests }
ParserTest >> testParenthesisedSpansIncludeTheParentheses [
	| var e |
	e := self expression: '(x)'.
	self assert: (Array with: e start with: e end) equals: #(0 3) asArray.
	self assert: e isVariableNode.
	e := self expression: '(a + b) * c'.
	self assert: (Array with: e receiver start with: e receiver end) equals: #(0 7) asArray.
	self assert: (Array with: e start with: e end) equals: #(0 11) asArray
]

{ #category : #tests }
ParserTest >> testErrorsCarryUsefulPositions [
	| source var error |
	source := 'foo' , (String withAll: { Character cr. Character tab }) , '| a |' , (String withAll: { Character cr. Character tab }) , 'a := [ :x | x + ].' , (String withAll: { Character cr. Character tab }) , '^ a'.
	error := self methodError: source.
	self assert: (Array with: error line with: error column) equals: #(3 18) asArray.
	self assert: (error messageText beginsWith: '3:18: expression expected, found '']''') description: error messageText.
	error := self expressionError: 'x foo: ''unterminated'.
	self assert: (Array with: error start with: error end) equals: #(7 20) asArray.
	self assert: error kind equals: #syntax.
	self assert: error isSyntax.
	self assert: (self render: 'x != y') equals: '(x != y)'
]

{ #category : #tests }
ParserTest >> testLexicalErrorInTheLookaheadIsReportedWhenReached [
	"The Rust parser holds a lexical error in its lookahead until the parser advances to it."
	| var error |
	error := self expressionError: 'x foo: ''unterminated'.
	self assert: error mentions: 'unterminated string literal'.
	error := self methodError: 'foo "unterminated'.
	self assert: error mentions: 'unterminated comment'.
	self assert: (Array with: error start with: error end) equals: #(4 17) asArray
]

{ #category : #tests }
ParserTest >> testFullMethodShape [
	| source m send |
	source := 'between: min and: max' , (String withAll: { Character cr. Character tab }) , '"Answer whether the receiver is in range."' , (String withAll: { Character cr. Character tab }) , '<primitive: 1>' , (String withAll: { Character cr. Character tab }) , '| ok |' , (String withAll: { Character cr. Character tab }) , 'ok := min <= self and: [ self <= max ].' , (String withAll: { Character cr. Character tab }) , 'ok ifTrue: [ ^ true ].' , (String withAll: { Character cr. Character tab }) , '^ false'.
	m := self method: source.
	self assert: m selector equals: #between:and:.
	self assert: m arguments size equals: 2.
	self assert: m pragmas size equals: 1.
	self assert: m temporaries size equals: 1.
	self assert: m statements size equals: 3.
	self assert: m comments size equals: 1.
	self assert: (Array with: m start with: m end) equals: (Array with: 0 with: source size).
	self assert: m source equals: source.
	send := m statements at: 2.
	self assert: send isSendNode.
	self assert: (Array with: send kind with: send selector with: send arguments size) equals: #(#keyword #ifTrue: 1) asArray.
	self assert: m primitivePragma selector equals: #primitive:.
	self assert: m body isSequenceNode.
	self assert: (m printString beginsWith: 'method between:and: min max')
]

{ #category : #tests }
ParserTest >> testNodesAreIdentityObjects [
	"ProgramNode's choice (ADR-009 P8): the tree is built once and read, never a value."
	| m |
	m := self method: 'foo ^ self'.
	self deny: m isValue.
	self deny: m statements first isValue.
	self assert: m isMethodNode.
	self assert: (Parser parseDoIt: '3') isDoItNode.
	self assert: (m sourceIn: 'foo ^ self') equals: 'foo ^ self'
]
