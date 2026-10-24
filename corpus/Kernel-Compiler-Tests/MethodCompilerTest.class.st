"MethodCompiler, the façade of the in-image compiler, and the assembly behind it (ADR-021 B.1, B.2;
§28.3; slice WS-B6.2): a method compiled in the image and assembled through compiledMethodAssemble
is a verified CompiledMethod installed nowhere, with its selector, class, category, arity and source,
slot for slot the method manytalk build installed from the same source (its disassembly, bytecodes,
temps and header; its literals the same objects — Symbols interned, the image's own binding
objects); a class side compiles in the metaclass's scope; syntax, scope and policy errors are the
CompilationError the Rust path (Compiler compile:in:classified:) signals, with the same text; the
assembly refuses a model compiled for another class, an undeclared binding and code the verifier
of record rejects; inside a transaction the compile is refused before effect
(TransactionEffectError) while modelFor:in: — and Compiler modelFor:in:, its façade — has no
effect and runs there; warningsFor:in: answers the boundary warnings over the image's declared
operations."
Class {
	#name : #MethodCompilerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
MethodCompilerTest >> errorTextOf: aBlock [
	^ aBlock on: CompilationError do: [ :error | error return: error messageText ]
]

{ #category : #helpers }
MethodCompilerTest >> assert: aMethod isSlotForSlot: anInstalledMethod [
	"The assembled method equals the installed one through the reflection primitives; its
	Symbols and its binding objects (the literals the global instructions name) are the same
	objects."
	| bindings |
	self assert: aMethod disassembly equals: anInstalledMethod disassembly.
	self assert: aMethod header equals: anInstalledMethod header.
	self assert: aMethod bytecodes equals: anInstalledMethod bytecodes.
	self assert: aMethod temps equals: anInstalledMethod temps.
	self assert: aMethod literals size equals: anInstalledMethod literals size.
	bindings := Set new.
	Bytecodes instructionsOf: aMethod bytecodes do: [ :pc :decoded |
		(#(#pushGlobal #storeGlobal #popStoreGlobal) includes: decoded first) ifTrue: [ bindings add: (decoded at: 2) + 1 ] ].
	aMethod literals doWithIndex: [ :mine :index |
		| theirs |
		theirs := anInstalledMethod literals at: index.
		(mine isSymbol or: [ bindings includes: index ]) ifTrue: [ self assert: mine == theirs ].
		(mine isKindOf: CompiledBlock) ifTrue: [ self assert: mine disassembly equals: theirs disassembly ] ]
]

{ #category : #tests }
MethodCompilerTest >> testCompilesAMethodWithoutInstallingIt [
	"A method with globals, a block and sends, compiled from the installed method's source."
	| installed source method |
	installed := OrderedCollection >> #addLast:.
	source := installed sourceCode.
	method := MethodCompiler compile: source in: OrderedCollection classified: installed category.
	self assert: (method isKindOf: CompiledMethod).
	self assert: method selector equals: #addLast:.
	self assert: method methodClass == OrderedCollection.
	self assert: method category equals: installed category.
	self deny: method category isNil.
	self assert: method numArgs equals: 1.
	self assert: method sourceCode equals: source.
	self deny: method == installed.
	self assert: (OrderedCollection >> #addLast:) == installed.
	self assert: method isSlotForSlot: installed
]

{ #category : #tests }
MethodCompilerTest >> testAssembledMethodsEqualTheInstalledOnes [
	"Blocks with manifests, class variables, a class side reading its instance variable behind
	the sixteen runtime slots, literals of every kind, a primitive with an error variable."
	#(#search: #registry #literals #adder: #counter #collectBindings #primitiveAt: #bindingCaptured) do: [ :selector |
		| installed |
		installed := CodeGeneratorFixture >> selector.
		self assert: (MethodCompiler compile: installed sourceCode in: CodeGeneratorFixture classified: installed category) isSlotForSlot: installed ].
	self
		assert: (MethodCompiler compile: (CodeGeneratorFixture class >> #count) sourceCode in: CodeGeneratorFixture class classified: (CodeGeneratorFixture class >> #count) category)
		isSlotForSlot: CodeGeneratorFixture class >> #count
]

{ #category : #tests }
MethodCompilerTest >> testCompilesAClassSideMethodInTheMetaclassScope [
	| method |
	method := MethodCompiler compile: 'answerSeven ^ 3 + 4' in: MethodCompilerTest class.
	self assert: method selector equals: #answerSeven.
	self assert: method methodClass == MethodCompilerTest class.
	self assert: method category isNil.
	self assert: method numArgs equals: 0.
	self assert: method sourceCode equals: 'answerSeven ^ 3 + 4'.
	self deny: (MethodCompilerTest class includesSelector: #answerSeven).
	self assert: method disassembly equals: (Compiler compile: 'answerSeven ^ 3 + 4' in: MethodCompilerTest class classified: nil) disassembly
]

{ #category : #tests }
MethodCompilerTest >> testCompileErrorsAreTheRustPathsCompilationErrors [
	"The same CompilationError with the same text as Compiler compile:in:classified:."
	#('broken ^ ' 'broken ^ undeclaredName' 'foo ^ self true' 'foo | x | x := 1. x := 2. ^ x' 'foo: a a := 1' 'foo <primitive: 7> ^ 1' 'foo | a a | ^ 1' 'foo ^ 1s2') do: [ :source |
		| rust mine |
		rust := self errorTextOf: [ Compiler compile: source in: Object classified: #broken ].
		mine := self errorTextOf: [ MethodCompiler compile: source in: Object classified: #broken ].
		self assert: rust isString description: source , ' compiled on the Rust path'.
		self assert: mine equals: rust ].
	self assert: (self errorTextOf: [ MethodCompiler compile: 'broken ^ undeclaredName' in: Object ]) equals: '1:10: undeclared variable undeclaredName'.
	self assert: (self errorTextOf: [ MethodCompiler compile: 42 in: Object ]) equals: (self errorTextOf: [ Compiler compile: 42 in: Object classified: nil ]).
	self assert: (self errorTextOf: [ MethodCompiler compile: 'fine ^ 1' in: 42 ]) equals: (self errorTextOf: [ Compiler compile: 'fine ^ 1' in: 42 classified: nil ]).
	self should: [ MethodCompiler modelFor: 'broken ^ ' in: Object ] raise: ParseError.
	self should: [ MethodCompiler modelFor: 'foo ^ self true' in: Object ] raise: PolicyError.
	self should: [ MethodCompiler modelFor: 'broken ^ undeclaredName' in: Object ] raise: CompileError
]

{ #category : #tests }
MethodCompilerTest >> testTheAssemblyRefusesWhatItCannotInstall [
	"compiledMethodAssemble: a model compiled for another class, a binding the image does not
	have, code the verifier of record rejects — each a CompilationError, nothing assembled."
	| var model bad |
	model := MethodCompiler modelFor: 'size ^ 0' in: Array.
	self assert: (self errorTextOf: [ model privateAssembleIn: Object source: nil category: nil ]) equals: 'the model is compiled for Array, not Object'.
	model := MethodModel
		selector: #zork className: #Object numArgs: 0 numTemps: 0 maxStack: 1 temps: #()
		literals: { BindingReference global: #NoSuchGlobalAnywhere }
		bytecodes: (Bytecodes encode: #pushGlobal a: 0 b: 0) , (Bytecodes encode: #returnMethod a: 0 b: 0)
		primitive: nil pragmas: #() sourceStart: 0 sourceEnd: 0.
	self assert: (BytecodeVerifier verify: model) isNil.
	self assert: (self errorTextOf: [ model privateAssembleIn: Object source: nil category: nil ]) equals: 'undeclared variable NoSuchGlobalAnywhere'.
	bad := MethodModel
		selector: #zork className: #Object numArgs: 0 numTemps: 0 maxStack: 1 temps: #() literals: #()
		bytecodes: (Bytecodes encode: #pushSelf a: 0 b: 0)
		primitive: nil pragmas: #() sourceStart: 0 sourceEnd: 0.
	self
		assert: (self errorTextOf: [ bad privateAssembleIn: Object source: nil category: nil ])
		equals: 'generated code failed verification: ' , (BytecodeVerifier verify: bad) messageText.
	self deny: (Object includesSelector: #zork)
]

{ #category : #tests }
MethodCompilerTest >> testCompileIsRefusedInsideATransaction [
	"Before effect and before compiling, as the Rust path's effect gate refuses: a source that does
	not compile is refused as one that does."
	self
		should: [ Transaction atomic: [ MethodCompiler compile: 'fine ^ 1' in: Object ] ]
		raise: TransactionEffectError.
	self
		should: [ Transaction atomic: [ MethodCompiler compile: 'broken ^ ' in: Object ] ]
		raise: TransactionEffectError.
	self
		should: [ Transaction atomic: [ Compiler compile: 'broken ^ ' in: Object classified: nil ] ]
		raise: TransactionEffectError.
	self
		should: [ Transaction atomic: [ (MethodCompiler modelFor: 'fine ^ 1' in: Object) privateAssembleIn: Object source: nil category: nil ] ]
		raise: TransactionEffectError
]

{ #category : #tests }
MethodCompilerTest >> testModelForHasNoEffect [
	"The model is a value computed without any effect: it runs inside a transaction, installs
	nothing, and the in-image-only façade Compiler modelFor:in: answers the same."
	| model |
	model := Transaction atomic: [ MethodCompiler modelFor: 'fine ^ 1' in: Object ].
	self assert: (model isKindOf: MethodModel).
	self assert: model selector equals: #fine.
	self assert: model className equals: #Object.
	self deny: (Object includesSelector: #fine).
	self assert: (Compiler modelFor: 'fine ^ 1' in: Object) printString equals: model printString.
	self assert: (MethodCompiler modelFor: 'fine ^ 1' in: Object policy: #classic) printString equals: model printString.
	self assert: (MethodCompiler modelFor: 'count | n | n := 1. ^ n' in: Object policy: #classic) temps first kind equals: #temporary.
	self assert: (MethodCompiler modelFor: 'count | n | n := 1. ^ n' in: Object) temps first kind equals: #binding
]

{ #category : #tests }
MethodCompilerTest >> testWarningsForTheImagesBoundaryOperations [
	"BlockClosure >> future is declared <boundaryBlock: 0 kind: #independent>: a block capturing
	self of an identity object is reported with the build's line:column text."
	| warnings |
	warnings := MethodCompiler warningsFor: 'projection ^ [ self yourself ] future' in: CodeGeneratorFixture.
	self assert: warnings size equals: 1.
	self assert: (warnings first copyFrom: 1 to: 6) equals: '1:14: '.
	self assert: (warnings first includesSubstring: 'the block of #future captures self').
	self assert: (MethodCompiler warningsFor: 'projection | s | s := self. ^ [ 3 + 4 ] future' in: CodeGeneratorFixture) isEmpty.
	self assert: (MethodCompiler warningsFor: 'projection ^ [ self yourself ] future' in: BoundaryWarning) isEmpty.
	self assert: (MethodCompiler warningsFor: 'broken ^ ' in: CodeGeneratorFixture) isEmpty
]
