"Source text that nests deeply, as a program that generates code makes it: thousands of strings joined
with a comma in one expression, parentheses in parentheses, blocks in blocks, literal arrays in literal
arrays (ADR-004's amendment on nesting; §28.3). The Rust compiler behind Compiler evaluate:,
warningsFor: and primCompile:in:classified: compiles it whatever stack the worker has that asks: every
test compiles in its own process and in several children at once, which run on the workers of the
parallel executor. Beyond the bound of 32768 levels, or 4096 blocks one in another, the answer is a
CompilationError like any other, and the process goes on. The in-image compiler, which compiles what is
saved, needs no such bound for itself, since its own activations are objects; it refuses what the Rust
compiler refuses, with the same words at the same place, or the next build would refuse what was saved.
It hands what it made to compiledMethodAssemble, and the disassembler reads it back: both read what nests
level by level."
Class {
	#name : #DeepSourceTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #fixture }
DeepSourceTest class >> open: anOpening around: aString close: aClosing times: anInteger [
	"aString with anInteger openings before it and as many closings after it."
	| stream |
	stream := WriteStream on: String new.
	anInteger timesRepeat: [ stream nextPutAll: anOpening ].
	stream nextPutAll: aString.
	anInteger timesRepeat: [ stream nextPutAll: aClosing ].
	^ stream contents
]

{ #category : #fixture }
DeepSourceTest class >> levelsOf: anArray [
	"How many arrays lie one in another in anArray, each the only element of the one around it."
	| var inner var levels |
	inner := anArray.
	levels := 0.
	[ inner isArray ] whileTrue: [
		levels := levels + 1.
		inner := inner at: 1 ].
	^ levels
]

{ #category : #fixture }
DeepSourceTest class >> errorTextOf: aBlock [
	^ aBlock on: CompilationError do: [ :error | error return: error messageText ]
]

{ #category : #fixture }
DeepSourceTest class >> answersAt: anInteger [
	"What anInteger levels of every kind of nesting evaluate to, by name; a value. A fourth of them for
	the strings, whose concatenation copies them again and again."
	| evaluate |
	evaluate := [ :opening :core :closing |
		Compiler evaluate: (self open: opening around: core close: closing times: anInteger) ].
	^ {
		#parentheses. evaluate value: '(' value: '7' value: ')'.
		#operands. evaluate value: '1 + (' value: '0' value: ')'.
		#sends. evaluate value: '' value: '0' value: ' + 1'.
		#strings. (Compiler evaluate: (self open: '' around: '''''' close: ' , ''a''' times: anInteger // 4)) size.
		#arguments. evaluate value: '1 max: (' value: '7' value: ')'.
		#cascades. evaluate value: '(' value: '7' value: ' abs; yourself)'.
		#braces. self levelsOf: (evaluate value: '{ ' value: '7' value: ' }').
		#literals. self levelsOf: (evaluate value: '#(' value: '7' value: ')') } asLiteralArray
]

{ #category : #fixture }
DeepSourceTest class >> expectedAt: anInteger [
	^ {
		#parentheses. 7.
		#operands. anInteger.
		#sends. anInteger.
		#strings. anInteger // 4.
		#arguments. 7.
		#cascades. 7.
		#braces. anInteger.
		#literals. anInteger } asLiteralArray
]

{ #category : #tests }
DeepSourceTest >> testEvaluatesWhatNestsDeeply [
	"A worker's stack was full at 640 to 4100 levels, the main thread's at 2700 to 16500, and a stack
	that is full ended the whole system."
	| children |
	self assert: (self class expectedAt: 16000) equals: (self class answersAt: 16000).
	children := (1 to: 6) collect: [ :i | [ DeepSourceTest answersAt: 5000 + i ] future ].
	1 to: 6 do: [ :i |
		self assert: (self class expectedAt: 5000 + i) equals: (children at: i) value ]
]

{ #category : #tests }
DeepSourceTest >> testEvaluatesBlocksInBlocks [
	"Each block is evaluated by the one around it; the innermost reads a variable of the outermost scope."
	| closures inlined children |
	closures := '| var a | a := 6. ' , (self class open: '[ ' around: 'a := a + 1' close: ' ] yourself value' times: 3000).
	inlined := '| var a | a := 6. ' , (self class open: '(1 < 2 ifTrue: [ ' around: 'a := a + 1' close: ' ])' times: 3000).
	children := (1 to: 6) collect: [ :i |
		[ Compiler evaluate: (i even ifTrue: [ closures ] ifFalse: [ inlined ]) ] future ].
	self assert: 7 equals: (Compiler evaluate: closures).
	self assert: 7 equals: (Compiler evaluate: inlined).
	children do: [ :each | self assert: 7 equals: each value ]
]

{ #category : #fixture }
DeepSourceTest class >> refusalOf: aCase [
	"aCase is an opening, the core, a closing and how many of each."
	^ self errorTextOf: [
		Compiler evaluate: (self open: (aCase at: 1) around: (aCase at: 2) close: (aCase at: 3) times: (aCase at: 4)) ]
]

{ #category : #tests }
DeepSourceTest >> testRefusesWhatNestsBeyondTheBound [
	"A CompilationError with the place and the bound, in this process and in children, which go on."
	#(('(' '1' ')' 32769 '32768 levels')
		('' '1' ' + 1' 32769 '32768 levels')
		('#(' '1' ')' 32769 '32768 levels')
		('((' '1' ')' 100000 '32768 levels')
		('[ ' '1' ' ]' 4097 '4096 blocks')) do: [ :case | | text |
		text := self class refusalOf: case.
		self assert: (text includesSubstring: 'nested too deep: more than ' , (case at: 5)).
		self assert: (text beginsWith: '1:').
		self assert: text equals: [ DeepSourceTest refusalOf: case ] future value ].
	self assert: 3 equals: (Compiler evaluate: '1 + 2')
]

{ #category : #tests }
DeepSourceTest >> testAMethodBeyondTheBoundIsNotSaved [
	"What is saved is compiled in the image first, and that compiler counts the levels as the build does:
	the same error at the same place, and no method to install. Parentheses make no nodes. A chain of 32768
	messages makes that many before it is refused, and each local collection goes through them all: with one
	at every seventh allocation that took a minute and a half. What else nests is counted at 64 levels
	(testTheImageCountsTheLevelsAsTheRustParserDoes)."
	#(('(' '1' ')' 32769)
		('[ ' '1' ' ]' 4097)) do: [ :case | | source refusal |
		source := 'tooDeep ^ ' , (self class open: (case at: 1) around: (case at: 2) close: (case at: 3) times: (case at: 4)).
		refusal := self class errorTextOf: [ Compiler primCompile: source in: DeepSourceTest classified: nil ].
		self assert: (refusal includesSubstring: 'nested too deep: more than ').
		self assert: refusal equals: (self class errorTextOf: [ Compiler compile: source in: DeepSourceTest classified: nil ]) ]
]

{ #category : #tests }
DeepSourceTest >> testTheImageCountsTheLevelsAsTheRustParserDoes [
	"What nests, how often it does so within 64 levels, and the column where one more is refused:
	mt-syntax's tests hold the Rust parser to the same numbers (WITHIN_64_LEVELS). A pragma's literal
	array counts too."
	#(('(' '1' ')' 63 65)
		('' '1' ' abs' 63 258)
		('' '1' ' + 1' 63 258)
		('1 + (' '1' ')' 63 321)
		('1 max: (' '1' ')' 63 513)
		('(' '1' ' max: 1)' 63 65)
		('(' '1' ' abs; abs)' 31 353)
		('(1 abs; max: (' '1' '); abs)' 31 449)
		('a := ' '1' '' 63 321)
		('{ ' '1' ' }' 63 129)
		('#(' '1' ')' 63 129)
		('[ ' '1' ' ]' 63 129)
		('[ :x | ' '1' ' ] value: 1' 31 578)
		('[ | x := ' '1' ' | x ]' 63 577)) do: [ :case | | source |
		source := [ :times | self class open: (case at: 1) around: (case at: 2) close: (case at: 3) times: times ].
		ShallowParser parseDoIt: (source value: (case at: 4)).
		self
			assert: ([ ShallowParser parseDoIt: (source value: (case at: 4) + 1) ] on: ParseError do: [ :error | error return: error messageText ])
			equals: '1:' , (case at: 5) printString , ': nested too deep: more than 64 levels' ].
	self
		assert: '1:77: nested too deep: more than 64 levels'
		equals: ([ ShallowParser parseMethod: 'foo <bar: #(' , (self class open: '(' around: '' close: ')' times: 64) , ')>' ] on: ParseError do: [ :error | error return: error messageText ]).
	self assert: Parser mostLevels equals: 32768.
	self assert: Parser mostBlocks equals: 4096
]

{ #category : #fixture }
DeepSourceTest class >> seventyBlocks [
	"The class is read seventy blocks deep."
	^ [[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[CodeGeneratorCounter]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]
]

{ #category : #tests }
DeepSourceTest >> testReferencesAreFoundInBlocksInBlocks [
	"The search went 64 blocks deep."
	| found |
	found := Behavior methodsHoldingBindingsNamed: #CodeGeneratorCounter.
	self assert: ((1 to: found size by: 3) anySatisfy: [ :i |
		(found at: i) == DeepSourceTest class and: [ (found at: i + 1) == #seventyBlocks ] ])
]

{ #category : #fixture }
DeepSourceTest class >> assemble: anArray [
	"The method foo, which answers the literal array, assembled from a model."
	| model |
	model := Compiler modelFor: 'foo ^ #(1 2)' in: DeepSourceTest.
	^ (MethodModel
		selector: #foo
		className: model className
		numArgs: model numArgs
		numTemps: model numTemps
		maxStack: model maxStack
		temps: model temps
		literals: (Array with: anArray)
		bytecodes: model bytecodes
		primitive: nil
		pragmas: model pragmas
		sourceStart: model sourceStart
		sourceEnd: model sourceEnd) privateAssembleIn: DeepSourceTest source: nil category: nil
]

{ #category : #tests }
DeepSourceTest >> testAModelWhosePartsAreSharedIsNoLargerThanItsCode [
	"An Array that holds a literal array twice is two literals in the code, so that thirty such Arrays,
	each with the next one twice, would be a method of gigabytes, and sixty more than any memory. The
	same holds for a long String. What is shared a little is written out."
	| doubled text var literals |
	doubled := [ :levels | | var literal |
		literal := #(1 2).
		levels timesRepeat: [ literal := { literal. literal } asLiteralArray ].
		literal ].
	literals := (self class assemble: (doubled value: 8)) literals.
	self assert: literals first equals: (doubled value: 8).
	#(22 60 3000) do: [ :levels |
		self
			assert: (self class errorTextOf: [ self class assemble: (doubled value: levels) ])
			equals: 'the parts of the model are shared too often: written out, they take more than 32 MiB beyond the model itself' ].
	text := String new: 1000000 withAll: $a.
	literals := (self class assemble: ((1 to: 20) collect: [ :i | text ]) asLiteralArray) literals.
	self assert: (literals first allSatisfy: [ :each | each = text ]).
	self
		assert: ((self class errorTextOf: [ self class assemble: ((1 to: 40) collect: [ :i | text ]) asLiteralArray ]) beginsWith: 'the parts of the model are shared too often').
	self assert: (self class assemble: ((1 to: 100000) collect: [ :i | i even ]) asLiteralArray) literals first size equals: 100000
]

{ #category : #tests }
DeepSourceTest >> testALongNumberIsTheSameFromEveryReader [
	"The Rust compiler reads the digits of a literal by the limb, the image's one by one; the assembly hands
	a number over in radix 16, and the disassembly writes it out."
	| digits number |
	digits := (String new: 1501 withAll: $9) , '0123456789'.
	number := digits asNumber.
	#(('' '' 1) ('-' '' -1) ('' 'e7' 10000000) ('-' '000e-3' -1)) do: [ :case | | text expected method |
		text := (case at: 1) , digits , (case at: 2).
		expected := number * (case at: 3).
		self assert: (Compiler evaluate: text) equals: expected.
		method := Compiler compile: 'foo ^ ' , text in: DeepSourceTest classified: nil.
		self assert: method literals first equals: expected.
		self assert: (method disassembly includesSubstring: expected printString) ].
	self assert: (Compiler evaluate: '16r' , digits) equals: ('16r' , digits) asNumber.
	self assert: (Compiler evaluate: '7r' , (String new: 900 withAll: $6)) equals: (7 raisedTo: 900) - 1.
	self assert: (Compiler evaluate: digits , '.125s4') equals: number * 8 + 1 / 8
]

{ #category : #tests }
DeepSourceTest >> testBoundsTheNamesThatAMethodKeeps [
	"Every block keeps the selector, and the name of a variable that it captures: 210 times 160000 bytes
	are more than 32 MiB. Both compilers refuse it with the same words at the same place, and neither
	refuses 209."
	| long repeat |
	long := String new: 80000 withAll: $ä.
	repeat := [ :aString :times | self class open: '' around: '' close: aString times: times ].
	{
		[ :times | long , ' ' , (repeat value: '[ 1 ]. ' value: times) , '^ self' ].
		[ :times | 'foo: ' , long , ' ^ ' , (self class open: '[ ' around: long close: ' ]' times: times) ] } do: [ :source | | refusal |
			#(#compile:in:classified: #primCompile:in:classified:) do: [ :selector |
				self assert: ((Compiler perform: selector with: (source value: 209) with: DeepSourceTest with: nil) isKindOf: CompiledMethod) ].
			refusal := self class errorTextOf: [ Compiler primCompile: (source value: 210) in: DeepSourceTest classified: nil ].
			self assert: (refusal includesSubstring: ': names too long (at most 33554432 bytes together, ').
			self assert: refusal equals: (self class errorTextOf: [ Compiler compile: (source value: 210) in: DeepSourceTest classified: nil ]) ]
]

{ #category : #tests }
DeepSourceTest >> testBoundsTheCapturesOfAMethod [
	"Blocks one in another, each with 32 arguments, whose innermost uses all of them: the manifests of
	257 would name 1052672 variables together, a megabyte of source would take gigabytes."
	| arguments stream |
	arguments := [ :block | (1 to: 32) collect: [ :i | 'a' , block printString , 'x' , i printString ] ].
	stream := WriteStream on: String new.
	1 to: 257 do: [ :block |
		stream nextPutAll: '[ '.
		(arguments value: block) do: [ :each | stream nextPutAll: ':'; nextPutAll: each; nextPutAll: ' ' ].
		stream nextPutAll: '| ' ].
	1 to: 257 do: [ :block | (arguments value: block) do: [ :each | stream nextPutAll: each; nextPutAll: '. ' ] ].
	257 timesRepeat: [ stream nextPutAll: ']' ].
	self
		assert: ((self class errorTextOf: [ Compiler evaluate: stream contents ]) copyAfter: $ )
		equals: 'too many captured variables (at most 1048576, each counted in every block that captures it)'
]

{ #category : #tests }
DeepSourceTest >> testNamesAndErrorsInADeepSourceAreThoseOfAnyOther [
	"Globals, a class's variables and an undeclared name are found from any depth."
	| deep |
	deep := [ :core | self class open: '(' around: core close: ' yourself)' times: 5000 ].
	self assert: (Compiler evaluate: (deep value: 'Transcript')) == Transcript.
	self assert: (Compiler evaluate: (deep value: 'self') for: self) == self.
	self
		assert: '1:5001: undeclared variable Nowhere'
		equals: (self class errorTextOf: [ Compiler evaluate: (deep value: 'Nowhere') ])
]

{ #category : #tests }
DeepSourceTest >> testWarnsOfADeepSource [
	| warnings source |
	source := '| var a | a := 1. ' , (self class open: '[ ' around: '[ a ] future' close: ' ]' times: 3000).
	warnings := Compiler warningsFor: source.
	self assert: 1 equals: warnings size.
	self assert: (warnings first beginsWith: 'line 1:6019:')
]

{ #category : #tests }
DeepSourceTest >> testBothCompilersMakeTheSameDeepMethod [
	"compiledMethodAssemble reads the model, the lowering and the disassembler read the method."
	| literal blocks chain |
	literal := 'deep ^ #' , (self class open: '(' around: '7' close: ')' times: 2000).
	blocks := 'deep ^ ' , (self class open: '[ ' around: 'self' close: ' ]' times: 200).
	chain := 'deep ^ ' , (self class open: '' around: '''''' close: ' , ''a''' times: 500).
	{ literal. blocks. chain } do: [ :source | | inImage inRust |
		inImage := Compiler compile: source in: DeepSourceTest classified: nil.
		inRust := Compiler primCompile: source in: DeepSourceTest classified: nil.
		self assert: inRust disassembly equals: inImage disassembly ]
]

{ #category : #tests }
DeepSourceTest >> testTheDisassemblyOfDeepBlocksIsNoLargerThanTheirNumber [
	"A line is indented by two spaces for each level up to 40, and a deeper one names its own level behind
	the spaces of level 40: from the runtime's disassembler and from the model's printer. The text of 4000
	blocks one in another had some 130 million characters."
	| var source var text at |
	source := 'deep ^ ' , (self class open: '[ ' around: 'self' close: ' ]' times: 60).
	text := (Compiler compile: source in: DeepSourceTest classified: nil) disassembly.
	self assert: text equals: (MethodCompiler modelFor: source in: DeepSourceTest) printString.
	at := [ :level :line | (String with: Character lf) , (String new: 80 withAll: $ ) , level , line , (String with: Character lf) ].
	#(('' 'block 0 depth 40') ('' '  0 <block>') ('[41] ' 'manifest self') ('[41] ' '  0 <block>') ('[41] ' 'block 0 depth 41')
		('[60] ' 'block 0 depth 60') ('[61] ' 'literals') ('[61] ' '      0 pushSelf')) do: [ :each |
			self assert: (text includesSubstring: (at value: (each at: 1) value: (each at: 2))) ].
	source := 'deep ^ ' , (self class open: '[ ' around: 'self' close: ' ]' times: 4000).
	text := (Compiler primCompile: source in: DeepSourceTest classified: nil) disassembly.
	self assert: (text size between: 1000000 and: 5000000)
]
