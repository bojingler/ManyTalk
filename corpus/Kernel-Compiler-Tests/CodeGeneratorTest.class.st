"CodeGenerator against the Rust compiler (ADR-021 B.1, B.4; slice WS-B6.2), in two legs. The golden
leg reproduces mt-compiler's tests/golden.rs: every one of its 47 cases — instance-side methods under
#classic, the class side, doits, and the ADR-012 cases under #immutable — compiled in the image for the
same class context (ScopeAnalyser named:instanceVariables:classVariables:meta: as Point with x and y,
instanceCount on the class side, its class variable Registry and ValueObject's Default, the globals of
the harness and basicAt a #managedReadWrite primitive), the model's printString compared line for line
with tests/golden/methods.txt. The expected texts are the golden file's but where a model differs from
the Rust compiler's by construction: a numeric literal prints its value, as a heap method holds it
(16rFF is 255, 1e3 is 1000, 1.5e-3 is 0.0015, 2r1.1e2 is 6.0 — literal sharing still follows the source
text), and the literals case drops its two scaled decimals, which have no heap representation (the
generator refuses them with the lowering's words, testScaledDecimalsAreRefused); its expected text is
the Rust compiler's output for the source without them. The installed leg compiles every method of
CodeGeneratorFixture — the golden methods as the corpus can hold them: under the package's #immutable
policy, with var where the classic cases reassign, the fixture's own class in place of Point, the
scaled decimals left out — and compares each model with the method manytalk build installed through
the reflection primitives: the header, the bytecodes, the temps, the literals entry by entry and the
blocks with their manifests (Recompiler compare:with:), and the two disassemblies character for
character. The cases are generated from the Rust suite; regenerate them when the golden file
changes."
Class {
	#name : #CodeGeneratorTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
CodeGeneratorTest >> goldenContext: aSide [
	"The class context of golden.rs: Point with x and y (instanceCount on the class side), the class
	variable Registry and ValueObject's Default, the harness's globals, basicAt in the primitive table."
	| context |
	context := aSide == #class
		ifTrue: [ ScopeAnalyser named: #Point instanceVariables: #(#instanceCount) classVariables: #(#Registry) meta: true ]
		ifFalse: [ ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false ].
	context addClassVariable: #Default declaredBy: #ValueObject.
	context globals: #(#Array #Point #Transcript #Smalltalk #Object #OrderedCollection).
	context declarePrimitive: #basicAt effect: #managedReadWrite.
	^ context
]

{ #category : #helpers }
CodeGeneratorTest >> compileGolden: aCase [
	"aCase is { name. policy. side. source. expected disassembly }."
	| generator |
	generator := CodeGenerator context: (self goldenContext: (aCase at: 3)) policy: (aCase at: 2).
	^ (aCase at: 3) == #doit
		ifTrue: [ generator compileDoIt: (Parser parseDoIt: (aCase at: 4)) ]
		ifFalse: [ generator compileMethod: (Parser parseMethod: (aCase at: 4)) ]
]

{ #category : #helpers }
CodeGeneratorTest >> linesOf: aString [
	"The lines of aString, split at LF, empty ones kept."
	| lines var start |
	lines := OrderedCollection new.
	start := 1.
	1 to: aString size do: [ :index |
		(aString at: index) = Character lf ifTrue: [
			lines add: (aString copyFrom: start to: index - 1).
			start := index + 1 ] ].
	start <= aString size ifTrue: [ lines add: (aString copyFrom: start to: aString size) ].
	^ lines asArray
]

{ #category : #helpers }
CodeGeneratorTest >> assertText: actual equals: expected named: aName [
	"Fail with the first line that differs."
	| actualLines expectedLines |
	actual = expected ifTrue: [ ^ self ].
	actualLines := self linesOf: actual.
	expectedLines := self linesOf: expected.
	1 to: (actualLines size max: expectedLines size) do: [ :index |
		| a e |
		a := index <= actualLines size ifTrue: [ actualLines at: index ] ifFalse: [ '<end>' ].
		e := index <= expectedLines size ifTrue: [ expectedLines at: index ] ifFalse: [ '<end>' ].
		a = e ifFalse: [
			^ self fail: aName , ': line ' , index printString , ' expected <' , e , '> but was <' , a , '>' ] ].
	self fail: aName , ': the texts differ in their line ends'
]

{ #category : #helpers }
CodeGeneratorTest >> assertGolden: aCase [
	self assertText: (self compileGolden: aCase) printString equals: (aCase at: 5) named: (aCase at: 1)
]

{ #category : #helpers }
CodeGeneratorTest >> goldenCases [
	"Every case of golden.rs in its order."
	^ (1 to: 47) collect: [ :index | self perform: ('golden' , index printString) asSymbol ]
]

{ #category : #helpers }
CodeGeneratorTest >> goldenCasesUnder: aPolicy side: aSide [
	^ self goldenCases select: [ :each | (each at: 2) == aPolicy and: [ (each at: 3) == aSide ] ]
]

{ #category : #helpers }
CodeGeneratorTest >> fixtureSelectorsOf: aBehavior [
	^ aBehavior methodDictionary keys asArray sorted: [ :a :b | a asString <= b asString ]
]

{ #category : #helpers }
CodeGeneratorTest >> assertInstalledMethodsOf: aBehavior [
	"Every method of aBehavior recompiled in the image equals the method the build installed."
	| selectors |
	selectors := self fixtureSelectorsOf: aBehavior.
	self deny: selectors isEmpty.
	selectors do: [ :selector |
		| method model difference |
		method := aBehavior >> selector.
		model := MethodCompiler modelFor: method sourceCode in: aBehavior.
		difference := Recompiler compare: method with: model.
		self assert: difference isNil description: aBehavior name , '>>' , selector , ': ' , difference printString.
		self assert: method bytecodes equals: model bytecodes.
		self assert: method numTemps equals: model numTemps.
		self assert: method maxStack equals: model maxStack.
		self assert: method temps equals: (model temps collect: [ :each | Array with: each name with: each kind ]).
		self assert: method literals size equals: model literals size.
		self assertText: method disassembly equals: model printString named: aBehavior name , '>>' , selector ]
]

{ #category : #tests }
CodeGeneratorTest >> testTheGoldenSuiteIsComplete [
	"47 cases, each with a name, a policy, a side, a source and an expected text."
	| cases names |
	cases := self goldenCases.
	self assert: cases size equals: 47.
	names := Set new.
	cases do: [ :each |
		self assert: each size equals: 5.
		self assert: (#(#classic #immutable) includes: (each at: 2)).
		self assert: (#(#instance #class #doit) includes: (each at: 3)).
		names add: (each at: 1) ].
	self assert: names size equals: cases size
]

{ #category : #tests }
CodeGeneratorTest >> testGoldenMethodsUnderClassic [
	"The 31 instance-side cases of golden.rs under #classic, character for character."
	| cases |
	cases := self goldenCasesUnder: #classic side: #instance.
	self assert: cases size equals: 31.
	cases do: [ :each | self assertGolden: each ]
]

{ #category : #tests }
CodeGeneratorTest >> testGoldenClassSideMethods [
	"The 2 class-side cases of golden.rs under #classic, character for character."
	| cases |
	cases := self goldenCasesUnder: #classic side: #class.
	self assert: cases size equals: 2.
	cases do: [ :each | self assertGolden: each ]
]

{ #category : #tests }
CodeGeneratorTest >> testGoldenMethodsUnderImmutable [
	"The 10 instance-side cases of golden.rs under #immutable, character for character."
	| cases |
	cases := self goldenCasesUnder: #immutable side: #instance.
	self assert: cases size equals: 10.
	cases do: [ :each | self assertGolden: each ]
]

{ #category : #tests }
CodeGeneratorTest >> testGoldenDoIts [
	"The 4 doits of golden.rs: answering the last statement, an explicit return, an empty doit,
	and a binding beside a cell under #immutable (ADR-012 §6)."
	| cases |
	cases := (self goldenCasesUnder: #classic side: #doit) , (self goldenCasesUnder: #immutable side: #doit).
	self assert: cases size equals: 4.
	cases do: [ :each | self assertGolden: each ]
]

{ #category : #tests }
CodeGeneratorTest >> testScaledDecimalsAreRefused [
	"A scaled decimal has no heap representation: the generator refuses it with the words of the
	lowering that refuses it after the Rust compiler (LowerError::UnsupportedLiteral)."
	| error |
	error := [ (CodeGenerator context: (self goldenContext: #instance) policy: #classic)
			compileMethod: (Parser parseMethod: 'literals ^ { 1. 1.5s2. 3s }') ]
		on: CompileError do: [ :e | e return: e ].
	self assert: (error isKindOf: CompileError).
	self assert: error kind equals: #unsupportedLiteral.
	self assert: error messageText equals: '1:17: the literal 1.5s2 has no heap representation yet'.
	self assert: (error excerptIn: 'literals ^ { 1. 1.5s2. 3s }') equals: '1.5s2'
]

{ #category : #tests }
CodeGeneratorTest >> testInstalledGoldenMethodsAgree [
	"The instance side of CodeGeneratorFixture: each method recompiled in the image equals the
	method manytalk build installed, slot by slot and in its disassembly."
	self assertInstalledMethodsOf: CodeGeneratorFixture
]

{ #category : #tests }
CodeGeneratorTest >> testInstalledGoldenClassSideMethodsAgree [
	"The class side: the sixteen runtime slots of a class object come before instanceCount."
	self assertInstalledMethodsOf: CodeGeneratorFixture class.
	self assert: ((CodeGeneratorFixture class >> #count) bytecodes at: 2) equals: 16
]

{ #category : #tests }
CodeGeneratorTest >> testReflectionOfAnInstalledMethod [
	"The reflection primitives on one method with a block: header, bytecodes, temps, literals and
	the block's own header and manifest, as the model has them."
	| method model block blockModel |
	method := CodeGeneratorFixture >> #adder.
	model := MethodCompiler modelFor: method sourceCode in: CodeGeneratorFixture.
	self assert: method header equals: { 0. 0. 1. nil. method category }.
	self assert: method bytecodes equals: model bytecodes.
	self assert: method temps equals: #().
	self assert: method literals size equals: 1.
	block := method literals first.
	blockModel := model literals first.
	self assert: (block isKindOf: CompiledBlock).
	self assert: block header equals: { 2. 3. blockModel maxStack. 1. false }.
	self assert: block homeDepth equals: 1.
	self assert: block temps equals: #(#(#a #argument) #(#b #argument) #(#sum #binding)).
	self assert: block bytecodes equals: blockModel bytecodes.
	self assert: block captureManifest referencesSelf.
	self assert: blockModel manifest referencesSelf.
	self assert: block captureManifest immutableBindings isEmpty.
	self assert: (Recompiler compare: method with: model) isNil
]

{ #category : #helpers }
CodeGeneratorTest >> pointContext [
	"The class context of mt-compiler's tests/semantics.rs: Point with x and y and the class
	variable Registry, every capitalised name a global (PermissiveGlobals)."
	^ (ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false)
		bePermissive;
		yourself
]

{ #category : #helpers }
CodeGeneratorTest >> compile: aString [
	"A method compiled under #immutable for the Point context, verified (the generator verifies
	what it answers)."
	^ (CodeGenerator context: self pointContext policy: #immutable) compileMethod: (Parser parseMethod: aString)
]

{ #category : #helpers }
CodeGeneratorTest >> compileClassic: aString [
	^ (CodeGenerator context: self pointContext policy: #classic) compileMethod: (Parser parseMethod: aString)
]

{ #category : #helpers }
CodeGeneratorTest >> instructionsOf: aByteArray [
	"The instructions as { mnemonic. a. b }, absent operands 0."
	| instructions |
	instructions := OrderedCollection new.
	Bytecodes instructionsOf: aByteArray do: [ :pc :decoded |
		instructions add: (Array with: (decoded at: 1) with: (decoded at: 2) with: (decoded at: 3)) ].
	^ instructions asArray
]

{ #category : #helpers }
CodeGeneratorTest >> does: aModel send: aSelector [
	"Whether the selector is among the literals (semantics.rs's has_send)."
	^ aModel literals anySatisfy: [ :each | each isSymbol and: [ each == aSelector ] ]
]

{ #category : #helpers }
CodeGeneratorTest >> blocksOf: aModel [
	^ (aModel literals select: [ :each | each isKindOf: BlockModel ]) asArray
]

{ #category : #tests }
CodeGeneratorTest >> testSpecialSelectorsAndOrdinarySends [
	"semantics.rs special_selectors_and_ordinary_sends: six arithmetic and comparison sends are
	sendSpecial with no selector literal; + to super and a keyword message are ordinary sends."
	| var model var code |
	model := self compile: 'foo ^ (x + y) * (x - y) // 2 \\ 3 < 4'.
	code := self instructionsOf: model bytecodes.
	self assert: (code count: [ :each | each first == #sendSpecial ]) equals: 6.
	self deny: (model literals anySatisfy: [ :each | each isSymbol ]).
	model := self compile: 'foo ^ super + 1'.
	self assert: ((self instructionsOf: model bytecodes) at: 3) first equals: #superSend.
	model := self compile: 'foo ^ self max: 1'.
	code := (self instructionsOf: model bytecodes) at: 3.
	self assert: code first equals: #send.
	self assert: (code at: 3) equals: 1
]

{ #category : #tests }
CodeGeneratorTest >> testInliningDecisions [
	"semantics.rs inlining_decisions: the control messages inlined (no selector literal, no block
	literal) and those sent as ordinary messages; a binding block in a real block inside a loop
	is inlined, its frame being fresh per activation."
	| var model inner |
	#(
		#('foo ^ x ifTrue: [ 1 ]' #ifTrue:)
		#('foo ^ x ifFalse: [ 1 ]' #ifFalse:)
		#('foo ^ x ifTrue: [ 1 ] ifFalse: [ 2 ]' #ifTrue:ifFalse:)
		#('foo ^ x ifFalse: [ 1 ] ifTrue: [ 2 ]' #ifFalse:ifTrue:)
		#('foo ^ x and: [ y ]' #and:)
		#('foo ^ x or: [ y ]' #or:)
		#('foo ^ [ x ] whileTrue: [ y ]' #whileTrue:)
		#('foo ^ [ x ] whileFalse: [ y ]' #whileFalse:)
		#('foo ^ [ x ] whileTrue' #whileTrue)
		#('foo ^ [ x ] whileFalse' #whileFalse)
		#('foo [ x ] repeat' #repeat)
		#('foo ^ 1 to: x do: [ :i | y := i ]' #to:do:)
		#('foo ^ [ 1 ] value' #value)
		#('foo ^ [ :a | a ] value: 1' #value:)
		#('foo ^ [ :a :b | a ] value: 1 value: 2' #value:value:)
		#('foo ^ [ :a :b :c | a ] value: 1 value: 2 value: 3' #value:value:value:)
		#('foo ^ [ :a :b :c :d | a ] value: 1 value: 2 value: 3 value: 4' #value:value:value:value:)
		#('foo ^ [ :a | a ] valueWithArguments: #(1)' #valueWithArguments:) ) do: [ :pair |
			model := self compile: pair first.
			self deny: (self does: model send: pair last) description: pair first , ' should inline ' , pair last.
			self assert: (self blocksOf: model) isEmpty description: pair first , ' creates a block' ].
	#(
		#('foo: b ^ x ifTrue: b' #ifTrue:)
		#('foo ^ x ifTrue: [ :a | a ]' #ifTrue:)
		#('foo ^ x ifTrue: [ 1 ] ifFalse: 2' #ifTrue:ifFalse:)
		#('foo: b ^ b whileTrue: [ 1 ]' #whileTrue:)
		#('foo ^ [ :a | a ] whileTrue' #whileTrue)
		#('foo: b ^ b repeat' #repeat)
		#('foo: b ^ 1 to: 3 do: b' #to:do:)
		#('foo ^ 1 to: 3 do: [ :i :j | i ]' #to:do:)
		#('foo ^ 1 to: 3 do: [ :i | [ i ] ]' #to:do:)
		#('foo: b ^ b value' #value)
		#('foo ^ [ :a | a ] value' #value)
		#('foo ^ [ 1 ] value: 2' #value:)
		#('foo ^ [ :a | a ] valueWithArguments: #(1 2)' #valueWithArguments:)
		#('foo ^ [ :a | a ] valueWithArguments: { 1 }' #valueWithArguments:)
		#('foo ^ [ :a :b :c :d :e | a ] value: 1 value: 2 value: 3 value: 4 value: 5' #value:value:value:value:value:)
		#('foo [ [ :a | [ a ] ] value: 1 ] repeat' #value:)
		#('foo 1 to: 3 do: [ :i | [ :a | [ a ] ] value: i ]' #value:) ) do: [ :pair |
			model := self compile: pair first.
			self assert: (self does: model send: pair last) description: pair first , ' should send ' , pair last ].
	model := self compile: 'foo [ x do: [ :e | [ :a | [ a ] ] value: e ] ] repeat'.
	inner := (self blocksOf: model) first.
	self deny: (self does: inner send: #value:)
]

{ #category : #tests }
CodeGeneratorTest >> testReexecutedInlinedBlocksWithCapturedBindingsAreRealSends [
	"semantics.rs reexecuted_inlined_blocks_with_captured_bindings_are_real_sends (ADR-012, §6.8.4):
	an inlined block that runs more than once per activation and declares a binding a closure
	captures becomes a real block; not captured, a cell, or not re-executed stays inlined; under
	#classic the loops stay inlined."
	| var model |
	#(
		#('foo 1 to: 3 do: [ :i | | t | t := i. x add: [ t ] ]' #to:do:)
		#('foo [ x ] whileTrue: [ | t | t := y. x add: [ t ] ]' #whileTrue:)
		#('foo [ | t | t := y. x add: [ t ]. t ] whileTrue' #whileTrue)
		#('foo [ | t | t := y. x add: [ t ] ] repeat' #repeat)
		#('foo [ x ] whileTrue: [ y ifTrue: [ | t | t := y. x add: [ t ] ] ]' #ifTrue:)
		#('foo 1 to: 3 do: [ :i | y ifTrue: [ | t := i | x add: [ t ] ] ]' #ifTrue:)
		#('foo [ x ] whileTrue: [ [ :a | | t | t := a. x add: [ t ] ] value: y ]' #value:) ) do: [ :pair |
			model := self compile: pair first.
			self assert: (self does: model send: pair last) description: pair first , ' should send ' , pair last ].
	#(
		#('foo 1 to: 3 do: [ :i | | t | t := i. x add: t ]' #to:do:)
		#('foo 1 to: 3 do: [ :i | | var t | t := i. x add: [ t ] ]' #to:do:)
		#('foo ^ y ifTrue: [ | t | t := y. [ t ] ]' #ifTrue:)
		#('foo [ x ] whileTrue: [ y ifTrue: [ | t | t := y. x add: t ] ]' #ifTrue:)
		#('foo [ x ] whileTrue: [ x do: [ :e | | t | t := e. y add: [ t ] ] ]' #whileTrue:) ) do: [ :pair |
			model := self compile: pair first.
			self deny: (self does: model send: pair last) description: pair first , ' should inline ' , pair last ].
	model := self compileClassic: 'foo 1 to: 3 do: [ :i | | t | t := i. x add: [ t ] ]'.
	self deny: (self does: model send: #to:do:)
]

{ #category : #tests }
CodeGeneratorTest >> testInlinedCellsAreResetBeforeInitialisersRun [
	"semantics.rs inlined_cells_are_reset_before_initialisers_run (ADR-012 §3): in an inlined block
	every temporary without an initialiser is reset before any initialiser runs."
	| model a b code reset initialised |
	model := self compile: 'foo: q [ q isEmpty ] whileFalse: [ | a := b var b | b := q next. self note: a ]'.
	a := ((model temps collect: [ :each | each name ]) indexOf: #a) - 1.
	b := ((model temps collect: [ :each | each name ]) indexOf: #b) - 1.
	code := self instructionsOf: model bytecodes.
	reset := (1 to: code size - 1) detect: [ :i |
		(code at: i) = #(#pushNil 0 0) and: [ (code at: i + 1) = (Array with: #popStoreTemporary with: b with: 0) ] ] ifNone: [ nil ].
	initialised := (1 to: code size - 1) detect: [ :i |
		(code at: i) = (Array with: #pushTemporary with: b with: 0) and: [ (code at: i + 1) = (Array with: #popBindTemporary with: a with: 0) ] ] ifNone: [ nil ].
	self assert: reset notNil description: 'the cell is reset'.
	self assert: initialised notNil description: 'the initialiser binds a'.
	self assert: reset < initialised
]

{ #category : #tests }
CodeGeneratorTest >> testTemporariesAreBindingsByDefault [
	"semantics.rs temporaries_are_bindings_by_default (ADR-012 §5): assign-once and initialised
	temporaries are #binding slots written only by popBindTemporary and imported as immutable
	bindings, a var temporary is a #temporary slot and a mutable cell, the initialiser runs before
	the first statement; under #classic every plain temporary is a cell."
	| model code block classic |
	model := self compile: 'foo: a | b var c d := (a + 1) | b := a * 2. c := b. c := c + d. ^ [ b + c + d ]'.
	self assert: (model temps collect: [ :each | Array with: each name with: each kind ])
		equals: #(#(#a #argument) #(#b #binding) #(#c #temporary) #(#d #binding)).
	code := self instructionsOf: model bytecodes.
	self assert: (code includes: #(#popBindTemporary 1 0)).
	self assert: (code includes: #(#popBindTemporary 3 0)).
	self assert: (code includes: #(#popStoreTemporary 2 0)).
	self deny: (code anySatisfy: [ :each |
		(#(#storeTemporary #popStoreTemporary) includes: each first) and: [ #(1 3) includes: (each at: 2) ] ]).
	self assert: (code copyFrom: 1 to: 4) equals: #(#(#pushTemporary 0 0) #(#pushLiteral 0 0) #(#sendSpecial 0 0) #(#popBindTemporary 3 0)).
	block := (self blocksOf: model) first.
	self assert: block manifest entries equals: {
		ManifestModel entryNamed: #b kind: #immutableBinding level: 1 index: 1.
		ManifestModel entryNamed: #c kind: #mutableCell level: 1 index: 2.
		ManifestModel entryNamed: #d kind: #immutableBinding level: 1 index: 3 }.
	classic := self compileClassic: 'foo: a | b c d | d := a + 1. b := a * 2. c := b. c := c + d. ^ [ b + c + d ]'.
	self assert: ((classic temps copyFrom: 2 to: classic temps size) allSatisfy: [ :each | each kind == #temporary ]).
	self assert: ((self blocksOf: classic) first manifest entries allSatisfy: [ :each | (each at: 2) == #mutableCell ])
]

{ #category : #tests }
CodeGeneratorTest >> testDoItsAndClassSideContexts [
	"semantics.rs doits_and_class_side_contexts: a doit is #DoIt without arguments in the class's
	name; a class side reads its instance variables from 0 in a synthetic context and is named
	'Point class'; an empty doit answers nil with a stack of one."
	| var model var meta |
	model := (CodeGenerator context: self pointContext policy: #immutable) compileDoIt: (Parser parseDoIt: '| a | a := x. ^ a').
	self assert: model selector equals: #DoIt.
	self assert: model numArgs equals: 0.
	self assert: model className equals: #Point.
	meta := ScopeAnalyser named: #Point instanceVariables: #(#instanceCount) classVariables: #(#Registry) meta: true.
	meta bePermissive.
	model := (CodeGenerator context: meta policy: #immutable) compileMethod: (Parser parseMethod: 'count ^ instanceCount').
	self assert: model className equals: #'Point class'.
	self assert: (self instructionsOf: model bytecodes) first equals: #(#pushReceiverVariable 0 0).
	meta := ScopeAnalyser named: #Point instanceVariables: #(#instanceCount) classVariables: #(#Registry) meta: true.
	meta globals: #().
	model := (CodeGenerator context: meta policy: #immutable) compileDoIt: (Parser parseDoIt: '').
	self assert: model className equals: #'Point class'.
	self assert: model maxStack equals: 1
]

{ #category : #tests }
CodeGeneratorTest >> testPrimitivesAndPragmasAreRecorded [
	"semantics.rs primitives_and_pragmas_are_recorded: the primitive's name, module and the
	table's effect, the other pragmas in order with their arguments; the error variable declared
	unless the method declares it, an unknown primitive unclassified."
	| context var model primitive |
	context := ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false.
	context globals: #(#Array).
	context declarePrimitive: #basicAt effect: #managedReadWrite.
	model := (CodeGenerator context: context policy: #immutable)
		compileMethod: (Parser parseMethod: 'basicAt: i <conforms: ''F-1''> <primitive: #basicAt module: #Kernel> <flag> ^ nil').
	primitive := model primitive.
	self assert: primitive name equals: #basicAt.
	self assert: primitive module equals: #Kernel.
	self assert: primitive effect equals: #managedReadWrite.
	self assert: primitive errorVariable isNil.
	self assert: model pragmas size equals: 2.
	self assert: model pragmas first selector equals: #conforms:.
	self assert: model pragmas first arguments equals: #('F-1').
	self assert: (model pragmas at: 2) selector equals: #flag.
	model := self compile: 'foo <primitive: #p error: ec> ^ ec'.
	self assert: model temps size equals: 1.
	self assert: model temps first name equals: #ec.
	self assert: model primitive effect equals: #unclassified.
	model := self compile: 'foo | ec | <primitive: #p error: ec> ^ ec'.
	self assert: model temps size equals: 1
]

{ #category : #tests }
CodeGeneratorTest >> testLiteralsAreSharedAndArraysAreLiterals [
	"semantics.rs literals_are_deduplicated_and_arrays_are_literals: equal literals share one slot
	(a Symbol and a String with the same text are two), #(1 2) is pushed as one literal."
	| model |
	model := self compile: 'foo ^ { #a. #a. ''a''. ''a''. #(1 2). #(1 2). 1. 1.0 }'.
	self assert: (model literals count: [ :each | each isSymbol and: [ each == #a ] ]) equals: 1.
	self assert: (model literals count: [ :each | each isString and: [ each isSymbol not and: [ each = 'a' ] ] ]) equals: 1.
	self assert: (model literals count: [ :each | each isArray and: [ each = #(1 2) ] ]) equals: 1.
	self assert: (model printString includesSubstring: '; #(1 2)')
]

{ #category : #tests }
CodeGeneratorTest >> testMaxStackIsTight [
	"semantics.rs max_stack_is_tight."
	self assert: (self compile: 'foo ^ x foo: (y foo: (x foo: (y foo: 1 bar: 2) bar: 3) bar: 4) bar: 5') maxStack equals: 6.
	self assert: (self compile: 'foo ^ 1') maxStack equals: 1.
	self assert: (self compile: 'foo') maxStack equals: 1
]

{ #category : #tests }
CodeGeneratorTest >> testOddButLegalInputsCompileAndVerify [
	"semantics.rs odd_but_legal_inputs_compile_and_verify, but for its scaled decimal 1.5s2, which
	the in-image generator refuses as the lowering does (testScaledDecimalsAreRefused)."
	#('foo ^ [ ] value' 'foo ^ [ :a | ] value: 1' 'foo [ ] repeat' 'foo [ ^ 1 ] repeat' 'foo [ ^ 1 ] whileTrue'
		'foo [ ^ 1 ] whileTrue: [ 2 ]' 'foo [ true ] whileTrue: [ ^ 2 ]' 'foo ^ true ifTrue: [ ^ 1 ] ifFalse: [ 2 ]'
		'foo ^ true ifTrue: [ 1 ] ifFalse: [ ^ 2 ]' 'foo true ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]. self bar'
		'foo ^ (true ifTrue: [ ^ 1 ]) foo: 2' 'foo ^ self foo: (true ifTrue: [ ^ 1 ]) bar: 2'
		'foo ^ x := true ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]' 'foo ^ { 1. true ifTrue: [ ^ 2 ]. 3 }'
		'foo ^ [ :a | ^ a ] value: 1' 'foo ^ 1 to: 0 do: [ :i | ^ i ]' 'foo ^ 1 to: (true ifTrue: [ ^ 3 ]) do: [ :i | i ]'
		'foo ^ (true ifTrue: [ ^ 3 ]) to: 4 do: [ :i | i ]' 'foo ^ true and: [ ^ 1 ]' 'foo ^ true or: [ ^ 1 ]'
		'foo ^ [ [ [ ^ 1 ] ] ]' 'foo ^ [ :a | [ :b | [ :c | a + b + c ] ] ]' 'foo | var a | ^ [ a := [ a ] ]'
		'foo ^ #(1 2 3) , #[1 2] , ''x'' , #x' 'foo ^ thisContext yourself; printString' 'foo ^ super yourself; printString'
		'foo ^ self foo; bar; baz: [ :e | e ]' 'foo ^ 1e100 + 2r1010 + 16rFF + -3' 'foo ^ 100000000000000000000000'
		'foo | var a var b var c var d var e var f var g var h | ^ { a. b. c. d. e. f. g. h }'
		'foo | a := 1 b := (a + 1) c := [ :x | x + b ] d := { a. b } | ^ c value: d size') do: [ :source |
			self deny: (self compile: source) bytecodes isEmpty description: source ]
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden1 [
	^ { 'unary accessor'. #classic. #instance.
		'x ^ x'.
		'method Point>>x
  arguments 0 temporaries 0 max-stack 1
  literals
  code
        0 pushReceiverVariable 0
        2 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden2 [
	^ { 'empty method answers self'. #classic. #instance.
		'empty'.
		'method Point>>empty
  arguments 0 temporaries 0 max-stack 1
  literals
  code
        0 pushSelf
        1 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden3 [
	^ { 'binary with globals and special sends'. #classic. #instance.
		'+ aPoint ^ Point x: x + aPoint x y: y + aPoint y'.
		'method Point>>+
  arguments 1 temporaries 1 max-stack 4
  temps aPoint(argument)
  literals
    0 Point (global)
    1 #x
    2 #y
    3 #x:y:
  code
        0 pushGlobal 0                        ; Point (global)
        2 pushReceiverVariable 0
        4 pushTemporary 0                     ; aPoint
        6 send 1 0                            ; #x
        9 sendSpecial 0                       ; #+
       11 pushReceiverVariable 1
       13 pushTemporary 0                     ; aPoint
       15 send 2 0                            ; #y
       18 sendSpecial 0                       ; #+
       20 send 3 2                            ; #x:y:
       23 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden4 [
	^ { 'keyword with temporaries and instance variable stores'. #classic. #instance.
		'setX: ax y: ay | old | old := x. x := ax. y := ay. ^ old'.
		'method Point>>setX:y:
  arguments 2 temporaries 3 max-stack 1
  temps ax(argument) ay(argument) old(temporary)
  literals
  code
        0 pushReceiverVariable 0
        2 popStoreTemporary 2                 ; old
        4 pushTemporary 0                     ; ax
        6 popStoreReceiverVariable 0
        8 pushTemporary 1                     ; ay
       10 popStoreReceiverVariable 1
       12 pushTemporary 2                     ; old
       14 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden5 [
	^ { 'assignment chain and store in value position'. #classic. #instance.
		'chain | a b | a := b := 3. ^ x := a'.
		'method Point>>chain
  arguments 0 temporaries 2 max-stack 1
  temps a(temporary) b(temporary)
  literals
    0 3
  code
        0 pushLiteral 0                       ; 3
        2 storeTemporary 1                    ; b
        4 popStoreTemporary 0                 ; a
        6 pushTemporary 0                     ; a
        8 storeReceiverVariable 0
       10 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden6 [
	^ { 'literals of every kind in a large brace array, without the scaled decimals'. #classic. #instance.
		'literals ^ { 42. -7. 16rFF. 1e3. 3.14. 1.5e-3. 2r1.1e2. ''str''''ing''. #sym. #at:put:. #+. #''with space''. $a. $ . #(1 $b ''c'' #d #(e f) #[1 2] nil true false foo:bar: +). #[1 2 255]. nil. true. false }'.
		'method Point>>literals
  arguments 0 temporaries 0 max-stack 4
  literals
    0 Array (global)
    1 19
    2 #new:
    3 1
    4 42
    5 #at:put:
    6 2
    7 -7
    8 3
    9 255
    10 4
    11 1000
    12 5
    13 3.14
    14 6
    15 0.0015
    16 7
    17 6.0
    18 8
    19 ''str''''ing''
    20 9
    21 #sym
    22 10
    23 11
    24 #+
    25 12
    26 #''with space''
    27 13
    28 $a
    29 14
    30 Character space
    31 15
    32 #(1 $b ''c'' #d #(#e #f) #[1 2] nil true false #foo:bar: #+)
    33 16
    34 #[1 2 255]
    35 17
    36 18
  code
        0 pushGlobal 0                        ; Array (global)
        2 pushLiteral 1                       ; 19
        4 send 2 1                            ; #new:
        7 dup
        8 pushLiteral 3                       ; 1
       10 pushLiteral 4                       ; 42
       12 send 5 2                            ; #at:put:
       15 pop
       16 dup
       17 pushLiteral 6                       ; 2
       19 pushLiteral 7                       ; -7
       21 send 5 2                            ; #at:put:
       24 pop
       25 dup
       26 pushLiteral 8                       ; 3
       28 pushLiteral 9                       ; 255
       30 send 5 2                            ; #at:put:
       33 pop
       34 dup
       35 pushLiteral 10                      ; 4
       37 pushLiteral 11                      ; 1000
       39 send 5 2                            ; #at:put:
       42 pop
       43 dup
       44 pushLiteral 12                      ; 5
       46 pushLiteral 13                      ; 3.14
       48 send 5 2                            ; #at:put:
       51 pop
       52 dup
       53 pushLiteral 14                      ; 6
       55 pushLiteral 15                      ; 0.0015
       57 send 5 2                            ; #at:put:
       60 pop
       61 dup
       62 pushLiteral 16                      ; 7
       64 pushLiteral 17                      ; 6.0
       66 send 5 2                            ; #at:put:
       69 pop
       70 dup
       71 pushLiteral 18                      ; 8
       73 pushLiteral 19                      ; ''str''''ing''
       75 send 5 2                            ; #at:put:
       78 pop
       79 dup
       80 pushLiteral 20                      ; 9
       82 pushLiteral 21                      ; #sym
       84 send 5 2                            ; #at:put:
       87 pop
       88 dup
       89 pushLiteral 22                      ; 10
       91 pushLiteral 5                       ; #at:put:
       93 send 5 2                            ; #at:put:
       96 pop
       97 dup
       98 pushLiteral 23                      ; 11
      100 pushLiteral 24                      ; #+
      102 send 5 2                            ; #at:put:
      105 pop
      106 dup
      107 pushLiteral 25                      ; 12
      109 pushLiteral 26                      ; #''with space''
      111 send 5 2                            ; #at:put:
      114 pop
      115 dup
      116 pushLiteral 27                      ; 13
      118 pushLiteral 28                      ; $a
      120 send 5 2                            ; #at:put:
      123 pop
      124 dup
      125 pushLiteral 29                      ; 14
      127 pushLiteral 30                      ; Character space
      129 send 5 2                            ; #at:put:
      132 pop
      133 dup
      134 pushLiteral 31                      ; 15
      136 pushLiteral 32                      ; #(1 $b ''c'' #d #(#e #f) #[1 2] nil true false #foo:bar: #+)
      138 send 5 2                            ; #at:put:
      141 pop
      142 dup
      143 pushLiteral 33                      ; 16
      145 pushLiteral 34                      ; #[1 2 255]
      147 send 5 2                            ; #at:put:
      150 pop
      151 dup
      152 pushLiteral 35                      ; 17
      154 pushNil
      155 send 5 2                            ; #at:put:
      158 pop
      159 dup
      160 pushLiteral 36                      ; 18
      162 pushTrue
      163 send 5 2                            ; #at:put:
      166 pop
      167 dup
      168 pushLiteral 1                       ; 19
      170 pushFalse
      171 send 5 2                            ; #at:put:
      174 pop
      175 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden7 [
	^ { 'brace arrays up to six elements'. #classic. #instance.
		'braces ^ { {}. { 1 }. { 1. 2. 3. 4. 5. 6 } }'.
		'method Point>>braces
  arguments 0 temporaries 0 max-stack 10
  literals
    0 Array (global)
    1 #new
    2 1
    3 #with:
    4 2
    5 3
    6 4
    7 5
    8 6
    9 #with:with:with:with:with:with:
    10 #with:with:with:
  code
        0 pushGlobal 0                        ; Array (global)
        2 pushGlobal 0                        ; Array (global)
        4 send 1 0                            ; #new
        7 pushGlobal 0                        ; Array (global)
        9 pushLiteral 2                       ; 1
       11 send 3 1                            ; #with:
       14 pushGlobal 0                        ; Array (global)
       16 pushLiteral 2                       ; 1
       18 pushLiteral 4                       ; 2
       20 pushLiteral 5                       ; 3
       22 pushLiteral 6                       ; 4
       24 pushLiteral 7                       ; 5
       26 pushLiteral 8                       ; 6
       28 send 9 6                            ; #with:with:with:with:with:with:
       31 send 10 3                           ; #with:with:with:
       34 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden8 [
	^ { 'cascade'. #classic. #instance.
		'cascade Transcript show: ''a''; cr; show: ''b''. ^ self'.
		'method Point>>cascade
  arguments 0 temporaries 0 max-stack 3
  literals
    0 Transcript (global)
    1 ''a''
    2 #show:
    3 #cr
    4 ''b''
  code
        0 pushGlobal 0                        ; Transcript (global)
        2 dup
        3 pushLiteral 1                       ; ''a''
        5 send 2 1                            ; #show:
        8 pop
        9 dup
       10 send 3 0                            ; #cr
       13 pop
       14 pushLiteral 4                       ; ''b''
       16 send 2 1                            ; #show:
       19 pop
       20 pushSelf
       21 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden9 [
	^ { 'cascade to super'. #classic. #instance.
		'superCascade super foo; bar: 1. ^ self'.
		'method Point>>superCascade
  arguments 0 temporaries 0 max-stack 2
  literals
    0 #foo
    1 1
    2 #bar:
  code
        0 pushSelf
        1 dup
        2 superSend 0 0                       ; #foo
        5 pop
        6 pushLiteral 1                       ; 1
        8 superSend 2 1                       ; #bar:
       11 pop
       12 pushSelf
       13 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden10 [
	^ { 'super send'. #classic. #instance.
		'printOn: aStream super printOn: aStream. aStream nextPutAll: '' point'''.
		'method Point>>printOn:
  arguments 1 temporaries 1 max-stack 2
  temps aStream(argument)
  literals
    0 #printOn:
    1 '' point''
    2 #nextPutAll:
  code
        0 pushSelf
        1 pushTemporary 0                     ; aStream
        3 superSend 0 1                       ; #printOn:
        6 pop
        7 pushTemporary 0                     ; aStream
        9 pushLiteral 1                       ; '' point''
       11 send 2 1                            ; #nextPutAll:
       14 pop
       15 pushSelf
       16 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden11 [
	^ { 'ifTrue: statements with returns'. #classic. #instance.
		'sign x > 0 ifTrue: [ ^ 1 ]. x < 0 ifTrue: [ ^ -1 ]. ^ 0'.
		'method Point>>sign
  arguments 0 temporaries 0 max-stack 2
  literals
    0 0
    1 1
    2 -1
  code
        0 pushReceiverVariable 0
        2 pushLiteral 0                       ; 0
        4 sendSpecial 7                       ; #>
        6 jumpIfFalse 3                       ; -> 12
        9 pushLiteral 1                       ; 1
       11 returnMethod
       12 pushNil
       13 pop
       14 pushReceiverVariable 0
       16 pushLiteral 0                       ; 0
       18 sendSpecial 6                       ; #<
       20 jumpIfFalse 3                       ; -> 26
       23 pushLiteral 2                       ; -1
       25 returnMethod
       26 pushNil
       27 pop
       28 pushLiteral 0                       ; 0
       30 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden12 [
	^ { 'conditional forms as values'. #classic. #instance.
		'logic: a with: b | r | r := a ifTrue: [ 1 ] ifFalse: [ 2 ]. r := a ifFalse: [ 3 ] ifTrue: [ 4 ]. r := a ifFalse: [ 5 ]. r := a and: [ b ]. r := a or: [ b ]. ^ r'.
		'method Point>>logic:with:
  arguments 2 temporaries 3 max-stack 1
  temps a(argument) b(argument) r(temporary)
  literals
    0 1
    1 2
    2 4
    3 3
    4 5
  code
        0 pushTemporary 0                     ; a
        2 jumpIfFalse 5                       ; -> 10
        5 pushLiteral 0                       ; 1
        7 jump 2                              ; -> 12
       10 pushLiteral 1                       ; 2
       12 popStoreTemporary 2                 ; r
       14 pushTemporary 0                     ; a
       16 jumpIfFalse 5                       ; -> 24
       19 pushLiteral 2                       ; 4
       21 jump 2                              ; -> 26
       24 pushLiteral 3                       ; 3
       26 popStoreTemporary 2                 ; r
       28 pushTemporary 0                     ; a
       30 jumpIfTrue 5                        ; -> 38
       33 pushLiteral 4                       ; 5
       35 jump 1                              ; -> 39
       38 pushNil
       39 popStoreTemporary 2                 ; r
       41 pushTemporary 0                     ; a
       43 jumpIfFalse 5                       ; -> 51
       46 pushTemporary 1                     ; b
       48 jump 1                              ; -> 52
       51 pushFalse
       52 popStoreTemporary 2                 ; r
       54 pushTemporary 0                     ; a
       56 jumpIfTrue 5                        ; -> 64
       59 pushTemporary 1                     ; b
       61 jump 1                              ; -> 65
       64 pushTrue
       65 popStoreTemporary 2                 ; r
       67 pushTemporary 2                     ; r
       69 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden13 [
	^ { 'both arms return'. #classic. #instance.
		'diverge: a a ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]'.
		'method Point>>diverge:
  arguments 1 temporaries 1 max-stack 1
  temps a(argument)
  literals
    0 1
    1 2
  code
        0 pushTemporary 0                     ; a
        2 jumpIfFalse 3                       ; -> 8
        5 pushLiteral 0                       ; 1
        7 returnMethod
        8 pushLiteral 1                       ; 2
       10 returnMethod
       11 pushSelf
       12 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden14 [
	^ { 'inlined block temporaries and a closure inside inlined code'. #classic. #instance.
		'nested: a ^ a ifTrue: [ | t | t := 1. t ifNil: [ 2 ] ] ifFalse: [ 3 ]'.
		'method Point>>nested:
  arguments 1 temporaries 2 max-stack 2
  temps a(argument) t(temporary)
  literals
    0 1
    1 <block>
    2 #ifNil:
    3 3
  code
        0 pushTemporary 0                     ; a
        2 jumpIfFalse 18                      ; -> 23
        5 pushNil
        6 popStoreTemporary 1                 ; t
        8 pushLiteral 0                       ; 1
       10 popStoreTemporary 1                 ; t
       12 pushTemporary 1                     ; t
       14 createBlock 1 0                     ; block 1
       17 send 2 1                            ; #ifNil:
       20 jump 2                              ; -> 25
       23 pushLiteral 3                       ; 3
       25 returnMethod
  block 1 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest (none)
    literals
      0 2
    code
          0 pushLiteral 0                       ; 2
          2 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden15 [
	^ { 'while loops and repeat'. #classic. #instance.
		'loops | i | i := 0. [ i < 10 ] whileTrue: [ i := i + 1 ]. [ i = 0 ] whileFalse: [ i := i - 1 ]. [ i := i + 1. i < 5 ] whileTrue. [ i := i - 1. i = 0 ] whileFalse. [ i := i + 1. i > 100 ifTrue: [ ^ i ] ] repeat'.
		'method Point>>loops
  arguments 0 temporaries 1 max-stack 2
  temps i(temporary)
  literals
    0 0
    1 10
    2 1
    3 5
    4 100
  code
        0 pushLiteral 0                       ; 0
        2 popStoreTemporary 0                 ; i
        4 pushTemporary 0                     ; i
        6 pushLiteral 1                       ; 10
        8 sendSpecial 6                       ; #<
       10 jumpIfFalse 11                      ; -> 24
       13 pushTemporary 0                     ; i
       15 pushLiteral 2                       ; 1
       17 sendSpecial 0                       ; #+
       19 popStoreTemporary 0                 ; i
       21 jumpBackward 20                     ; -> 4
       24 pushNil
       25 pop
       26 pushTemporary 0                     ; i
       28 pushLiteral 0                       ; 0
       30 sendSpecial 10                      ; #=
       32 jumpIfTrue 11                       ; -> 46
       35 pushTemporary 0                     ; i
       37 pushLiteral 2                       ; 1
       39 sendSpecial 1                       ; #-
       41 popStoreTemporary 0                 ; i
       43 jumpBackward 20                     ; -> 26
       46 pushNil
       47 pop
       48 pushTemporary 0                     ; i
       50 pushLiteral 2                       ; 1
       52 sendSpecial 0                       ; #+
       54 popStoreTemporary 0                 ; i
       56 pushTemporary 0                     ; i
       58 pushLiteral 3                       ; 5
       60 sendSpecial 6                       ; #<
       62 jumpIfFalse 3                       ; -> 68
       65 jumpBackward 20                     ; -> 48
       68 pushNil
       69 pop
       70 pushTemporary 0                     ; i
       72 pushLiteral 2                       ; 1
       74 sendSpecial 1                       ; #-
       76 popStoreTemporary 0                 ; i
       78 pushTemporary 0                     ; i
       80 pushLiteral 0                       ; 0
       82 sendSpecial 10                      ; #=
       84 jumpIfTrue 3                        ; -> 90
       87 jumpBackward 20                     ; -> 70
       90 pushNil
       91 pop
       92 pushTemporary 0                     ; i
       94 pushLiteral 2                       ; 1
       96 sendSpecial 0                       ; #+
       98 popStoreTemporary 0                 ; i
      100 pushTemporary 0                     ; i
      102 pushLiteral 4                       ; 100
      104 sendSpecial 7                       ; #>
      106 jumpIfFalse 3                       ; -> 112
      109 pushTemporary 0                     ; i
      111 returnMethod
      112 pushNil
      113 pop
      114 jumpBackward 25                     ; -> 92
      117 pushSelf
      118 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden16 [
	^ { 'to:do: with expression and literal limits'. #classic. #instance.
		'sumTo: n | sum | sum := 0. 1 to: n do: [ :i | sum := sum + i ]. 1 to: 10 do: [ :i | | t | t := i. sum := sum - t ]. ^ sum'.
		'method Point>>sumTo:
  arguments 1 temporaries 6 max-stack 3
  temps n(argument) sum(temporary) limit#1(temporary) i(binding) i(binding) t(temporary)
  literals
    0 0
    1 1
    2 10
  code
        0 pushLiteral 0                       ; 0
        2 popStoreTemporary 1                 ; sum
        4 pushLiteral 1                       ; 1
        6 pushTemporary 0                     ; n
        8 popStoreTemporary 2                 ; limit#1
       10 dup
       11 popBindTemporary 3                  ; i
       13 pushTemporary 3                     ; i
       15 pushTemporary 2                     ; limit#1
       17 sendSpecial 8                       ; #<=
       19 jumpIfFalse 19                      ; -> 41
       22 pushTemporary 1                     ; sum
       24 pushTemporary 3                     ; i
       26 sendSpecial 0                       ; #+
       28 popStoreTemporary 1                 ; sum
       30 pushTemporary 3                     ; i
       32 pushLiteral 1                       ; 1
       34 sendSpecial 0                       ; #+
       36 popBindTemporary 3                  ; i
       38 jumpBackward 28                     ; -> 13
       41 pop
       42 pushLiteral 1                       ; 1
       44 dup
       45 popBindTemporary 4                  ; i
       47 pushTemporary 4                     ; i
       49 pushLiteral 2                       ; 10
       51 sendSpecial 8                       ; #<=
       53 jumpIfFalse 26                      ; -> 82
       56 pushNil
       57 popStoreTemporary 5                 ; t
       59 pushTemporary 4                     ; i
       61 popStoreTemporary 5                 ; t
       63 pushTemporary 1                     ; sum
       65 pushTemporary 5                     ; t
       67 sendSpecial 1                       ; #-
       69 popStoreTemporary 1                 ; sum
       71 pushTemporary 4                     ; i
       73 pushLiteral 1                       ; 1
       75 sendSpecial 0                       ; #+
       77 popBindTemporary 4                  ; i
       79 jumpBackward 35                     ; -> 47
       82 pop
       83 pushTemporary 1                     ; sum
       85 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden17 [
	^ { 'to:do: whose loop variable is captured is a real send'. #classic. #instance.
		'collectBlocks | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | blocks add: [ i ] ]. ^ blocks'.
		'method Point>>collectBlocks
  arguments 0 temporaries 1 max-stack 3
  temps blocks(temporary)
  literals
    0 OrderedCollection (global)
    1 #new
    2 1
    3 3
    4 <block>
    5 #to:do:
  code
        0 pushGlobal 0                        ; OrderedCollection (global)
        2 send 1 0                            ; #new
        5 popStoreTemporary 0                 ; blocks
        7 pushLiteral 2                       ; 1
        9 pushLiteral 3                       ; 3
       11 createBlock 4 0                     ; block 4
       14 send 5 2                            ; #to:do:
       17 pop
       18 pushTemporary 0                     ; blocks
       20 returnMethod
  block 4 depth 1
    arguments 1 temporaries 1 max-stack 2 nlr false
    temps i(argument)
    manifest blocks (mutable cell, level 1, index 0)
    literals
      0 <block>
      1 #add:
    code
          0 pushOuterTemporary 1 0              ; blocks
          3 createBlock 0 0                     ; block 0
          6 send 1 1                            ; #add:
          9 returnBlock
    block 0 depth 2
      arguments 0 temporaries 0 max-stack 1 nlr false
      manifest i (immutable binding, level 1, index 0)
      literals
      code
            0 pushOuterTemporary 1 0              ; i
            3 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden18 [
	^ { 'binding blocks of every arity'. #classic. #instance.
		'bindings | r | r := [ :a | a + 1 ] value: 2. r := [ :a :b | a + b ] value: r value: 3. r := [ :a :b :c | a + b + c ] value: 1 value: 2 value: 3. r := [ :a :b :c :d | a + b + c + d ] value: 1 value: 2 value: 3 value: 4. r := [ 42 ] value. r := [ :a :b | a - b ] valueWithArguments: #(10 3). ^ r'.
		'method Point>>bindings
  arguments 0 temporaries 13 max-stack 4
  temps r(temporary) a(binding) a(binding) b(binding) a(binding) b(binding) c(binding) a(binding) b(binding) c(binding) d(binding) a(binding) b(binding)
  literals
    0 2
    1 1
    2 3
    3 4
    4 42
    5 10
  code
        0 pushLiteral 0                       ; 2
        2 popBindTemporary 1                  ; a
        4 pushTemporary 1                     ; a
        6 pushLiteral 1                       ; 1
        8 sendSpecial 0                       ; #+
       10 popStoreTemporary 0                 ; r
       12 pushTemporary 0                     ; r
       14 pushLiteral 2                       ; 3
       16 popBindTemporary 3                  ; b
       18 popBindTemporary 2                  ; a
       20 pushTemporary 2                     ; a
       22 pushTemporary 3                     ; b
       24 sendSpecial 0                       ; #+
       26 popStoreTemporary 0                 ; r
       28 pushLiteral 1                       ; 1
       30 pushLiteral 0                       ; 2
       32 pushLiteral 2                       ; 3
       34 popBindTemporary 6                  ; c
       36 popBindTemporary 5                  ; b
       38 popBindTemporary 4                  ; a
       40 pushTemporary 4                     ; a
       42 pushTemporary 5                     ; b
       44 sendSpecial 0                       ; #+
       46 pushTemporary 6                     ; c
       48 sendSpecial 0                       ; #+
       50 popStoreTemporary 0                 ; r
       52 pushLiteral 1                       ; 1
       54 pushLiteral 0                       ; 2
       56 pushLiteral 2                       ; 3
       58 pushLiteral 3                       ; 4
       60 popBindTemporary 10                 ; d
       62 popBindTemporary 9                  ; c
       64 popBindTemporary 8                  ; b
       66 popBindTemporary 7                  ; a
       68 pushTemporary 7                     ; a
       70 pushTemporary 8                     ; b
       72 sendSpecial 0                       ; #+
       74 pushTemporary 9                     ; c
       76 sendSpecial 0                       ; #+
       78 pushTemporary 10                    ; d
       80 sendSpecial 0                       ; #+
       82 popStoreTemporary 0                 ; r
       84 pushLiteral 4                       ; 42
       86 popStoreTemporary 0                 ; r
       88 pushLiteral 5                       ; 10
       90 pushLiteral 2                       ; 3
       92 popBindTemporary 12                 ; b
       94 popBindTemporary 11                 ; a
       96 pushTemporary 11                    ; a
       98 pushTemporary 12                    ; b
      100 sendSpecial 1                       ; #-
      102 popStoreTemporary 0                 ; r
      104 pushTemporary 0                     ; r
      106 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden19 [
	^ { 'binding blocks inside a loop: captured parameter is a real send'. #classic. #instance.
		'bindingInLoop | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | [ :j | blocks add: [ j ] ] value: i. [ :k | blocks add: k ] value: i ]. ^ blocks'.
		'method Point>>bindingInLoop
  arguments 0 temporaries 3 max-stack 3
  temps blocks(temporary) i(binding) k(binding)
  literals
    0 OrderedCollection (global)
    1 #new
    2 1
    3 3
    4 <block>
    5 #value:
    6 #add:
  code
        0 pushGlobal 0                        ; OrderedCollection (global)
        2 send 1 0                            ; #new
        5 popStoreTemporary 0                 ; blocks
        7 pushLiteral 2                       ; 1
        9 dup
       10 popBindTemporary 1                  ; i
       12 pushTemporary 1                     ; i
       14 pushLiteral 3                       ; 3
       16 sendSpecial 8                       ; #<=
       18 jumpIfFalse 32                      ; -> 53
       21 createBlock 4 0                     ; block 4
       24 pushTemporary 1                     ; i
       26 send 5 1                            ; #value:
       29 pop
       30 pushTemporary 1                     ; i
       32 popBindTemporary 2                  ; k
       34 pushTemporary 0                     ; blocks
       36 pushTemporary 2                     ; k
       38 send 6 1                            ; #add:
       41 pop
       42 pushTemporary 1                     ; i
       44 pushLiteral 2                       ; 1
       46 sendSpecial 0                       ; #+
       48 popBindTemporary 1                  ; i
       50 jumpBackward 41                     ; -> 12
       53 pop
       54 pushTemporary 0                     ; blocks
       56 returnMethod
  block 4 depth 1
    arguments 1 temporaries 1 max-stack 2 nlr false
    temps j(argument)
    manifest blocks (mutable cell, level 1, index 0)
    literals
      0 <block>
      1 #add:
    code
          0 pushOuterTemporary 1 0              ; blocks
          3 createBlock 0 0                     ; block 0
          6 send 1 1                            ; #add:
          9 returnBlock
    block 0 depth 2
      arguments 0 temporaries 0 max-stack 1 nlr false
      manifest j (immutable binding, level 1, index 0)
      literals
      code
            0 pushOuterTemporary 1 0              ; j
            3 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden20 [
	^ { 'binding block parameter captured by a closure outside a loop'. #classic. #instance.
		'bindingCaptured ^ [ :input | [ Point evaluate: input ] ] value: self computeInput'.
		'method Point>>bindingCaptured
  arguments 0 temporaries 1 max-stack 1
  temps input(binding)
  literals
    0 #computeInput
    1 <block>
  code
        0 pushSelf
        1 send 0 0                            ; #computeInput
        4 popBindTemporary 0                  ; input
        6 createBlock 1 0                     ; block 1
        9 returnMethod
  block 1 depth 1
    arguments 0 temporaries 0 max-stack 2 nlr false
    manifest input (immutable binding, level 1, index 0)
    literals
      0 Point (global)
      1 #evaluate:
    code
          0 pushGlobal 0                        ; Point (global)
          2 pushOuterTemporary 1 0              ; input
          5 send 1 1                            ; #evaluate:
          8 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden21 [
	^ { 'control messages that are not inlined'. #classic. #instance.
		'notInlined: aBlock | r | r := aBlock value. r := x ifTrue: aBlock. r := aBlock whileTrue: [ 1 ]. r := [ :a | a ] value. r := [ 1 ] value: 2. r := x ifTrue: [ :a | a ]. r := [ :a | a ] valueWithArguments: { 1 }. ^ r'.
		'method Point>>notInlined:
  arguments 1 temporaries 2 max-stack 3
  temps aBlock(argument) r(temporary)
  literals
    0 #value
    1 #ifTrue:
    2 <block>
    3 #whileTrue:
    4 <block>
    5 <block>
    6 2
    7 #value:
    8 <block>
    9 <block>
    10 Array (global)
    11 1
    12 #with:
    13 #valueWithArguments:
  code
        0 pushTemporary 0                     ; aBlock
        2 send 0 0                            ; #value
        5 popStoreTemporary 1                 ; r
        7 pushReceiverVariable 0
        9 pushTemporary 0                     ; aBlock
       11 send 1 1                            ; #ifTrue:
       14 popStoreTemporary 1                 ; r
       16 pushTemporary 0                     ; aBlock
       18 createBlock 2 0                     ; block 2
       21 send 3 1                            ; #whileTrue:
       24 popStoreTemporary 1                 ; r
       26 createBlock 4 0                     ; block 4
       29 send 0 0                            ; #value
       32 popStoreTemporary 1                 ; r
       34 createBlock 5 0                     ; block 5
       37 pushLiteral 6                       ; 2
       39 send 7 1                            ; #value:
       42 popStoreTemporary 1                 ; r
       44 pushReceiverVariable 0
       46 createBlock 8 0                     ; block 8
       49 send 1 1                            ; #ifTrue:
       52 popStoreTemporary 1                 ; r
       54 createBlock 9 0                     ; block 9
       57 pushGlobal 10                       ; Array (global)
       59 pushLiteral 11                      ; 1
       61 send 12 1                           ; #with:
       64 send 13 1                           ; #valueWithArguments:
       67 popStoreTemporary 1                 ; r
       69 pushTemporary 1                     ; r
       71 returnMethod
  block 2 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest (none)
    literals
      0 1
    code
          0 pushLiteral 0                       ; 1
          2 returnBlock
  block 4 depth 1
    arguments 1 temporaries 1 max-stack 1 nlr false
    temps a(argument)
    manifest (none)
    literals
    code
          0 pushTemporary 0                     ; a
          2 returnBlock
  block 5 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest (none)
    literals
      0 1
    code
          0 pushLiteral 0                       ; 1
          2 returnBlock
  block 8 depth 1
    arguments 1 temporaries 1 max-stack 1 nlr false
    temps a(argument)
    manifest (none)
    literals
    code
          0 pushTemporary 0                     ; a
          2 returnBlock
  block 9 depth 1
    arguments 1 temporaries 1 max-stack 1 nlr false
    temps a(argument)
    manifest (none)
    literals
    code
          0 pushTemporary 0                     ; a
          2 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden22 [
	^ { 'nested closures with outer access two levels out and a non-local return'. #classic. #instance.
		'search: aCollection | found | found := nil. aCollection do: [ :each | each isNil ifFalse: [ aCollection do: [ :inner | inner = each ifTrue: [ found := inner. ^ found ] ] ] ]. ^ found'.
		'method Point>>search:
  arguments 1 temporaries 2 max-stack 2
  temps aCollection(argument) found(temporary)
  literals
    0 <block>
    1 #do:
  code
        0 pushNil
        1 popStoreTemporary 1                 ; found
        3 pushTemporary 0                     ; aCollection
        5 createBlock 0 0                     ; block 0
        8 send 1 1                            ; #do:
       11 pop
       12 pushTemporary 1                     ; found
       14 returnMethod
  block 0 depth 1
    arguments 1 temporaries 1 max-stack 2 nlr true
    temps each(argument)
    manifest aCollection (immutable binding, level 1, index 0); found (mutable cell, level 1, index 1)
    literals
      0 #isNil
      1 <block>
      2 #do:
    code
          0 pushTemporary 0                     ; each
          2 send 0 0                            ; #isNil
          5 jumpIfTrue 12                       ; -> 20
          8 pushOuterTemporary 1 0              ; aCollection
         11 createBlock 1 0                     ; block 1
         14 send 2 1                            ; #do:
         17 jump 1                              ; -> 21
         20 pushNil
         21 returnBlock
    block 1 depth 2
      arguments 1 temporaries 1 max-stack 2 nlr true
      temps inner(argument)
      manifest each (immutable binding, level 1, index 0); found (mutable cell, level 2, index 1)
      literals
      code
            0 pushTemporary 0                     ; inner
            2 pushOuterTemporary 1 0              ; each
            5 sendSpecial 10                      ; #=
            7 jumpIfFalse 9                       ; -> 19
           10 pushTemporary 0                     ; inner
           12 popStoreOuterTemporary 2 1          ; found
           15 pushOuterTemporary 2 1              ; found
           18 returnNonLocal
           19 pushNil
           20 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden23 [
	^ { 'thisContext'. #classic. #instance.
		'context ^ thisContext'.
		'method Point>>context
  arguments 0 temporaries 0 max-stack 1
  literals
  code
        0 pushThisContext
        1 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden24 [
	^ { 'thisContext inside an inlined block is the method frame'. #classic. #instance.
		'contextInlined ^ true ifTrue: [ thisContext ] ifFalse: [ nil ]'.
		'method Point>>contextInlined
  arguments 0 temporaries 0 max-stack 1
  literals
  code
        0 pushTrue
        1 jumpIfFalse 4                       ; -> 8
        4 pushThisContext
        5 jump 1                              ; -> 9
        8 pushNil
        9 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden25 [
	^ { 'class variables and globals'. #classic. #instance.
		'registry Registry isNil ifTrue: [ Registry := Smalltalk new ]. Default := Registry. ^ Registry'.
		'method Point>>registry
  arguments 0 temporaries 0 max-stack 1
  literals
    0 Point.Registry (class variable)
    1 #isNil
    2 Smalltalk (global)
    3 #new
    4 ValueObject.Default (class variable)
  code
        0 pushGlobal 0                        ; Point.Registry (class variable)
        2 send 1 0                            ; #isNil
        5 jumpIfFalse 10                      ; -> 18
        8 pushGlobal 2                        ; Smalltalk (global)
       10 send 3 0                            ; #new
       13 storeGlobal 0                       ; Point.Registry (class variable)
       15 jump 1                              ; -> 19
       18 pushNil
       19 pop
       20 pushGlobal 0                        ; Point.Registry (class variable)
       22 popStoreGlobal 4                    ; ValueObject.Default (class variable)
       24 pushGlobal 0                        ; Point.Registry (class variable)
       26 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden26 [
	^ { 'empty block'. #classic. #instance.
		'emptyBlock ^ [ ]'.
		'method Point>>emptyBlock
  arguments 0 temporaries 0 max-stack 1
  literals
    0 <block>
  code
        0 createBlock 0 0                     ; block 0
        3 returnMethod
  block 0 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest (none)
    literals
    code
          0 pushNil
          1 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden27 [
	^ { 'block with arguments and temporaries using self'. #classic. #instance.
		'adder ^ [ :a :b | | sum | sum := a + b. self note: sum. sum ]'.
		'method Point>>adder
  arguments 0 temporaries 0 max-stack 1
  literals
    0 <block>
  code
        0 createBlock 0 0                     ; block 0
        3 returnMethod
  block 0 depth 1
    arguments 2 temporaries 3 max-stack 2 nlr false
    temps a(argument) b(argument) sum(temporary)
    manifest self
    literals
      0 #note:
    code
          0 pushTemporary 0                     ; a
          2 pushTemporary 1                     ; b
          4 sendSpecial 0                       ; #+
          6 popStoreTemporary 2                 ; sum
          8 pushSelf
          9 pushTemporary 2                     ; sum
         11 send 0 1                            ; #note:
         14 pop
         15 pushTemporary 2                     ; sum
         17 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden28 [
	^ { 'repeat as the last statement'. #classic. #instance.
		'forever [ self step ] repeat'.
		'method Point>>forever
  arguments 0 temporaries 0 max-stack 1
  literals
    0 #step
  code
        0 pushSelf
        1 send 0 0                            ; #step
        4 pop
        5 jumpBackward 8                      ; -> 0
        8 pushSelf
        9 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden29 [
	^ { 'class-side constructor'. #classic. #class.
		'x: ax y: ay ^ self basicNew setX: ax y: ay'.
		'method Point class>>x:y:
  arguments 2 temporaries 2 max-stack 3
  temps ax(argument) ay(argument)
  literals
    0 #basicNew
    1 #setX:y:
  code
        0 pushSelf
        1 send 0 0                            ; #basicNew
        4 pushTemporary 0                     ; ax
        6 pushTemporary 1                     ; ay
        8 send 1 2                            ; #setX:y:
       11 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden30 [
	^ { 'class-side instance variable'. #classic. #class.
		'count instanceCount := (instanceCount ifNil: [ 0 ]) + 1. ^ instanceCount'.
		'method Point class>>count
  arguments 0 temporaries 0 max-stack 2
  literals
    0 <block>
    1 #ifNil:
    2 1
  code
        0 pushReceiverVariable 0
        2 createBlock 0 0                     ; block 0
        5 send 1 1                            ; #ifNil:
        8 pushLiteral 2                       ; 1
       10 sendSpecial 0                       ; #+
       12 popStoreReceiverVariable 0
       14 pushReceiverVariable 0
       16 returnMethod
  block 0 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest (none)
    literals
      0 0
    code
          0 pushLiteral 0                       ; 0
          2 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden31 [
	^ { 'primitive with effect from the table'. #classic. #instance.
		'basicAt: index <primitive: #basicAt module: #Kernel> ^ self primitiveFailed'.
		'method Point>>basicAt:
  arguments 1 temporaries 1 max-stack 1
  temps index(argument)
  primitive #basicAt module #Kernel effect managedReadWrite
  literals
    0 #primitiveFailed
  code
        0 pushSelf
        1 send 0 0                            ; #primitiveFailed
        4 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden32 [
	^ { 'primitive with declared effect, error variable and another pragma'. #classic. #instance.
		'foo <primitive: #foo effect: #external error: ec> <conforms: ''F-1.2-003''> ec ifNotNil: [ ^ self error: ec ]. ^ nil'.
		'method Point>>foo
  arguments 0 temporaries 1 max-stack 2
  temps ec(temporary)
  primitive #foo effect external error ec
  pragma <conforms: ''F-1.2-003''>
  literals
    0 <block>
    1 #ifNotNil:
  code
        0 pushTemporary 0                     ; ec
        2 createBlock 0 0                     ; block 0
        5 send 1 1                            ; #ifNotNil:
        8 pop
        9 pushNil
       10 returnMethod
  block 0 depth 1
    arguments 0 temporaries 0 max-stack 2 nlr true
    manifest ec (mutable cell, level 1, index 0); self
    literals
      0 #error:
    code
          0 pushSelf
          1 pushOuterTemporary 1 0              ; ec
          4 send 0 1                            ; #error:
          7 returnNonLocal
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden33 [
	^ { 'unclassified primitive'. #classic. #instance.
		'bar <primitive: ''bar'' module: ''Mod''> ^ nil'.
		'method Point>>bar
  arguments 0 temporaries 0 max-stack 1
  primitive #bar module #Mod effect unclassified
  literals
  code
        0 pushNil
        1 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden34 [
	^ { 'doit answering its last expression'. #classic. #doit.
		'| a | a := 3 + 4. a * 2'.
		'method Point>>DoIt
  arguments 0 temporaries 1 max-stack 2
  temps a(temporary)
  literals
    0 3
    1 4
    2 2
  code
        0 pushLiteral 0                       ; 3
        2 pushLiteral 1                       ; 4
        4 sendSpecial 0                       ; #+
        6 popStoreTemporary 0                 ; a
        8 pushTemporary 0                     ; a
       10 pushLiteral 2                       ; 2
       12 sendSpecial 2                       ; #*
       14 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden35 [
	^ { 'doit with explicit return'. #classic. #doit.
		'^ Transcript'.
		'method Point>>DoIt
  arguments 0 temporaries 0 max-stack 1
  literals
    0 Transcript (global)
  code
        0 pushGlobal 0                        ; Transcript (global)
        2 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden36 [
	^ { 'empty doit'. #classic. #doit.
		''.
		'method Point>>DoIt
  arguments 0 temporaries 0 max-stack 1
  literals
  code
        0 pushNil
        1 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden37 [
	^ { 'ADR-012 assign-once temporary bound by its statement'. #immutable. #instance.
		'setX: ax y: ay | old | old := x. x := ax. y := ay. ^ old'.
		'method Point>>setX:y:
  arguments 2 temporaries 3 max-stack 1
  temps ax(argument) ay(argument) old(binding)
  literals
  code
        0 pushReceiverVariable 0
        2 popBindTemporary 2                  ; old
        4 pushTemporary 0                     ; ax
        6 popStoreReceiverVariable 0
        8 pushTemporary 1                     ; ay
       10 popStoreReceiverVariable 1
       12 pushTemporary 2                     ; old
       14 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden38 [
	^ { 'ADR-012 initialised binding and a var cell'. #immutable. #instance.
		'count: n | total := 0 var sum | sum := total. 1 to: n do: [ :i | sum := sum + i ]. ^ sum'.
		'method Point>>count:
  arguments 1 temporaries 5 max-stack 3
  temps n(argument) total(binding) sum(temporary) limit#1(temporary) i(binding)
  literals
    0 0
    1 1
  code
        0 pushLiteral 0                       ; 0
        2 popBindTemporary 1                  ; total
        4 pushTemporary 1                     ; total
        6 popStoreTemporary 2                 ; sum
        8 pushLiteral 1                       ; 1
       10 pushTemporary 0                     ; n
       12 popStoreTemporary 3                 ; limit#1
       14 dup
       15 popBindTemporary 4                  ; i
       17 pushTemporary 4                     ; i
       19 pushTemporary 3                     ; limit#1
       21 sendSpecial 8                       ; #<=
       23 jumpIfFalse 19                      ; -> 45
       26 pushTemporary 2                     ; sum
       28 pushTemporary 4                     ; i
       30 sendSpecial 0                       ; #+
       32 popStoreTemporary 2                 ; sum
       34 pushTemporary 4                     ; i
       36 pushLiteral 1                       ; 1
       38 sendSpecial 0                       ; #+
       40 popBindTemporary 4                  ; i
       42 jumpBackward 28                     ; -> 17
       45 pop
       46 pushTemporary 2                     ; sum
       48 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden39 [
	^ { 'ADR-012 captured temporary is an immutable binding'. #immutable. #instance.
		'adder: n | k | k := n * 2. ^ [ :a | a + k ]'.
		'method Point>>adder:
  arguments 1 temporaries 2 max-stack 2
  temps n(argument) k(binding)
  literals
    0 2
    1 <block>
  code
        0 pushTemporary 0                     ; n
        2 pushLiteral 0                       ; 2
        4 sendSpecial 2                       ; #*
        6 popBindTemporary 1                  ; k
        8 createBlock 1 0                     ; block 1
       11 returnMethod
  block 1 depth 1
    arguments 1 temporaries 1 max-stack 2 nlr false
    temps a(argument)
    manifest k (immutable binding, level 1, index 1)
    literals
    code
          0 pushTemporary 0                     ; a
          2 pushOuterTemporary 1 1              ; k
          5 sendSpecial 0                       ; #+
          7 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden40 [
	^ { 'ADR-012 captured var cell is a mutable cell'. #immutable. #instance.
		'counter | var n | n := 0. ^ [ n := n + 1 ]'.
		'method Point>>counter
  arguments 0 temporaries 1 max-stack 1
  temps n(temporary)
  literals
    0 0
    1 <block>
  code
        0 pushLiteral 0                       ; 0
        2 popStoreTemporary 0                 ; n
        4 createBlock 1 0                     ; block 1
        7 returnMethod
  block 1 depth 1
    arguments 0 temporaries 0 max-stack 2 nlr false
    manifest n (mutable cell, level 1, index 0)
    literals
      0 1
    code
          0 pushOuterTemporary 1 0              ; n
          3 pushLiteral 0                       ; 1
          5 sendSpecial 0                       ; #+
          7 storeOuterTemporary 1 0             ; n
         10 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden41 [
	^ { 'ADR-012 binding statement as the value of a block'. #immutable. #instance.
		'last ^ [ :a | | t | t := a + 1 ]'.
		'method Point>>last
  arguments 0 temporaries 0 max-stack 1
  literals
    0 <block>
  code
        0 createBlock 0 0                     ; block 0
        3 returnMethod
  block 0 depth 1
    arguments 1 temporaries 2 max-stack 2 nlr false
    temps a(argument) t(binding)
    manifest (none)
    literals
      0 1
    code
          0 pushTemporary 0                     ; a
          2 pushLiteral 0                       ; 1
          4 sendSpecial 0                       ; #+
          6 popBindTemporary 1                  ; t
          8 pushTemporary 1                     ; t
         10 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden42 [
	^ { 'ADR-012 inlined block bindings are reset and bound by popBindTemporary'. #immutable. #instance.
		'nested: a ^ a ifTrue: [ | t | t := 1. t + 1 ] ifFalse: [ | u := 2 | u ]'.
		'method Point>>nested:
  arguments 1 temporaries 3 max-stack 2
  temps a(argument) t(binding) u(binding)
  literals
    0 1
    1 2
  code
        0 pushTemporary 0                     ; a
        2 jumpIfFalse 16                      ; -> 21
        5 pushNil
        6 popBindTemporary 1                  ; t
        8 pushLiteral 0                       ; 1
       10 popBindTemporary 1                  ; t
       12 pushTemporary 1                     ; t
       14 pushLiteral 0                       ; 1
       16 sendSpecial 0                       ; #+
       18 jump 6                              ; -> 27
       21 pushLiteral 1                       ; 2
       23 popBindTemporary 2                  ; u
       25 pushTemporary 2                     ; u
       27 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden43 [
	^ { 'ADR-012 to:do: body binding captured by a closure is a real send'. #immutable. #instance.
		'collectBlocks | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | | t | t := i * 2. blocks add: [ t ] ]. ^ blocks'.
		'method Point>>collectBlocks
  arguments 0 temporaries 1 max-stack 3
  temps blocks(binding)
  literals
    0 OrderedCollection (global)
    1 #new
    2 1
    3 3
    4 <block>
    5 #to:do:
  code
        0 pushGlobal 0                        ; OrderedCollection (global)
        2 send 1 0                            ; #new
        5 popBindTemporary 0                  ; blocks
        7 pushLiteral 2                       ; 1
        9 pushLiteral 3                       ; 3
       11 createBlock 4 0                     ; block 4
       14 send 5 2                            ; #to:do:
       17 pop
       18 pushTemporary 0                     ; blocks
       20 returnMethod
  block 4 depth 1
    arguments 1 temporaries 2 max-stack 2 nlr false
    temps i(argument) t(binding)
    manifest blocks (immutable binding, level 1, index 0)
    literals
      0 2
      1 <block>
      2 #add:
    code
          0 pushTemporary 0                     ; i
          2 pushLiteral 0                       ; 2
          4 sendSpecial 2                       ; #*
          6 popBindTemporary 1                  ; t
          8 pushOuterTemporary 1 0              ; blocks
         11 createBlock 1 0                     ; block 1
         14 send 2 1                            ; #add:
         17 returnBlock
    block 1 depth 2
      arguments 0 temporaries 0 max-stack 1 nlr false
      manifest t (immutable binding, level 1, index 1)
      literals
      code
            0 pushOuterTemporary 1 1              ; t
            3 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden44 [
	^ { 'ADR-012 while body binding captured by a closure is a real send'. #immutable. #instance.
		'drain: q | out | out := OrderedCollection new. [ q isEmpty ] whileFalse: [ | e | e := q next. out add: [ e ] ]. ^ out'.
		'method Point>>drain:
  arguments 1 temporaries 2 max-stack 2
  temps q(argument) out(binding)
  literals
    0 OrderedCollection (global)
    1 #new
    2 <block>
    3 <block>
    4 #whileFalse:
  code
        0 pushGlobal 0                        ; OrderedCollection (global)
        2 send 1 0                            ; #new
        5 popBindTemporary 1                  ; out
        7 createBlock 2 0                     ; block 2
       10 createBlock 3 0                     ; block 3
       13 send 4 1                            ; #whileFalse:
       16 pop
       17 pushTemporary 1                     ; out
       19 returnMethod
  block 2 depth 1
    arguments 0 temporaries 0 max-stack 1 nlr false
    manifest q (immutable binding, level 1, index 0)
    literals
      0 #isEmpty
    code
          0 pushOuterTemporary 1 0              ; q
          3 send 0 0                            ; #isEmpty
          6 returnBlock
  block 3 depth 1
    arguments 0 temporaries 1 max-stack 2 nlr false
    temps e(binding)
    manifest q (immutable binding, level 1, index 0); out (immutable binding, level 1, index 1)
    literals
      0 #next
      1 <block>
      2 #add:
    code
          0 pushOuterTemporary 1 0              ; q
          3 send 0 0                            ; #next
          6 popBindTemporary 0                  ; e
          8 pushOuterTemporary 1 1              ; out
         11 createBlock 1 0                     ; block 1
         14 send 2 1                            ; #add:
         17 returnBlock
    block 1 depth 2
      arguments 0 temporaries 0 max-stack 1 nlr false
      manifest e (immutable binding, level 1, index 0)
      literals
      code
            0 pushOuterTemporary 1 0              ; e
            3 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden45 [
	^ { 'ADR-012 conditional inside a loop with a captured binding is a real send'. #immutable. #instance.
		'keep: q | out | out := OrderedCollection new. [ q isEmpty ] whileFalse: [ q next > 0 ifTrue: [ | e | e := q next. out add: [ e ] ] ]. ^ out'.
		'method Point>>keep:
  arguments 1 temporaries 2 max-stack 2
  temps q(argument) out(binding)
  literals
    0 OrderedCollection (global)
    1 #new
    2 #isEmpty
    3 #next
    4 0
    5 <block>
    6 #ifTrue:
  code
        0 pushGlobal 0                        ; OrderedCollection (global)
        2 send 1 0                            ; #new
        5 popBindTemporary 1                  ; out
        7 pushTemporary 0                     ; q
        9 send 2 0                            ; #isEmpty
       12 jumpIfTrue 19                       ; -> 34
       15 pushTemporary 0                     ; q
       17 send 3 0                            ; #next
       20 pushLiteral 4                       ; 0
       22 sendSpecial 7                       ; #>
       24 createBlock 5 0                     ; block 5
       27 send 6 1                            ; #ifTrue:
       30 pop
       31 jumpBackward 27                     ; -> 7
       34 pushNil
       35 pop
       36 pushTemporary 1                     ; out
       38 returnMethod
  block 5 depth 1
    arguments 0 temporaries 1 max-stack 2 nlr false
    temps e(binding)
    manifest q (immutable binding, level 1, index 0); out (immutable binding, level 1, index 1)
    literals
      0 #next
      1 <block>
      2 #add:
    code
          0 pushOuterTemporary 1 0              ; q
          3 send 0 0                            ; #next
          6 popBindTemporary 0                  ; e
          8 pushOuterTemporary 1 1              ; out
         11 createBlock 1 0                     ; block 1
         14 send 2 1                            ; #add:
         17 returnBlock
    block 1 depth 2
      arguments 0 temporaries 0 max-stack 1 nlr false
      manifest e (immutable binding, level 1, index 0)
      literals
      code
            0 pushOuterTemporary 1 0              ; e
            3 returnBlock
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden46 [
	^ { 'ADR-012 loop body binding not captured stays inlined'. #immutable. #instance.
		'sumTo: n | var sum | sum := 0. 1 to: n do: [ :i | | t | t := i * i. sum := sum + t ]. ^ sum'.
		'method Point>>sumTo:
  arguments 1 temporaries 5 max-stack 3
  temps n(argument) sum(temporary) limit#1(temporary) i(binding) t(binding)
  literals
    0 0
    1 1
  code
        0 pushLiteral 0                       ; 0
        2 popStoreTemporary 1                 ; sum
        4 pushLiteral 1                       ; 1
        6 pushTemporary 0                     ; n
        8 popStoreTemporary 2                 ; limit#1
       10 dup
       11 popBindTemporary 3                  ; i
       13 pushTemporary 3                     ; i
       15 pushTemporary 2                     ; limit#1
       17 sendSpecial 8                       ; #<=
       19 jumpIfFalse 30                      ; -> 52
       22 pushNil
       23 popBindTemporary 4                  ; t
       25 pushTemporary 3                     ; i
       27 pushTemporary 3                     ; i
       29 sendSpecial 2                       ; #*
       31 popBindTemporary 4                  ; t
       33 pushTemporary 1                     ; sum
       35 pushTemporary 4                     ; t
       37 sendSpecial 0                       ; #+
       39 popStoreTemporary 1                 ; sum
       41 pushTemporary 3                     ; i
       43 pushLiteral 1                       ; 1
       45 sendSpecial 0                       ; #+
       47 popBindTemporary 3                  ; i
       49 jumpBackward 39                     ; -> 13
       52 pop
       53 pushTemporary 1                     ; sum
       55 returnMethod
' }
]

{ #category : #'golden cases' }
CodeGeneratorTest >> golden47 [
	^ { 'ADR-012 doit with a binding and a cell'. #immutable. #doit.
		'| a var b | a := 3. b := a. b := b + 1. b'.
		'method Point>>DoIt
  arguments 0 temporaries 2 max-stack 2
  temps a(binding) b(temporary)
  literals
    0 3
    1 1
  code
        0 pushLiteral 0                       ; 3
        2 popBindTemporary 0                  ; a
        4 pushTemporary 0                     ; a
        6 popStoreTemporary 1                 ; b
        8 pushTemporary 1                     ; b
       10 pushLiteral 1                       ; 1
       12 sendSpecial 0                       ; #+
       14 popStoreTemporary 1                 ; b
       16 pushTemporary 1                     ; b
       18 returnMethod
' }
]
