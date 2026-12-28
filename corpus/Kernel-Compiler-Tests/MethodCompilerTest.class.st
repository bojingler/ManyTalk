"MethodCompiler, the façade of the in-image compiler, and the assembly behind it (ADR-021 B.1, B.2;
§28.3; slices WS-B6.2 and WS-B6.3): Compiler compile:in:classified: — the browser's save — runs on it
since WS-B6.3 and agrees slot for slot with its Rust twin Compiler primCompile:in:classified:
(compilerCompile) and the installed methods over the class-side forms' fixture; a method compiled in
the image and assembled through compiledMethodAssemble
is a verified CompiledMethod installed nowhere, with its selector, class, category, arity and source,
slot for slot the method manytalk build installed from the same source (its disassembly, bytecodes,
temps and header; its literals the same objects — Symbols interned, the image's own binding
objects); a class side compiles in the metaclass's scope; syntax, scope and policy errors are the
CompilationError the Rust path (Compiler primCompile:in:classified:) signals, with the same text; the
assembly refuses a model compiled for another class, an undeclared binding and code the verifier
of record rejects; inside a transaction the compile is refused before effect
(TransactionEffectError) while modelFor:in: — and Compiler modelFor:in:, its façade — has no
effect and runs there; warningsFor:in: answers the boundary warnings over the image's declared
operations — since slice WS-K7 over the declarations of the selectors the method sends, which
warn as the whole image's table does over a handful of probe sources; and since slice WS-B8.2
ParserTest's synthetic sources of long literals compile to the Rust compiler's method in time
linear in their length."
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
		(mine isKindOf: CompiledBlock) ifTrue: [ self assert: mine disassembly equals: theirs disassembly ].
		"A capture-plan literal (ADR-022 J row 3): the same plan, field by field."
		(mine isKindOf: CapturePlan) ifTrue: [ self assert: (Recompiler new plan: theirs equals: mine) ] ]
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
	the sixteen runtime slots, literals of every kind, a primitive with an error variable, and the
	capture-plan literals of ADR-022 J row 3 (slice WS-B8.1), which the assembly and the Rust path
	(Compiler primCompile:in:classified:) build as the boot built them."
	#(#search: #registry #literals #adder: #counter #bindingInLoop #primitiveAt: #bindingCaptured #plans:with: #pairPlan) do: [ :selector |
		| installed |
		installed := CodeGeneratorFixture >> selector.
		self assert: (MethodCompiler compile: installed sourceCode in: CodeGeneratorFixture classified: installed category) isSlotForSlot: installed ].
	#(#plans:with: #pairPlan) do: [ :selector |
		| installed |
		installed := CodeGeneratorFixture >> selector.
		self assert: (installed literals anySatisfy: [ :each | each isKindOf: CapturePlan ]).
		self assert: (Compiler primCompile: installed sourceCode in: CodeGeneratorFixture classified: installed category) isSlotForSlot: installed ].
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
	self assert: method disassembly equals: (Compiler primCompile: 'answerSeven ^ 3 + 4' in: MethodCompilerTest class classified: nil) disassembly
]

{ #category : #tests }
MethodCompilerTest >> testNoClassDefinesAProtectedSelector [
	"§1.7.4 (F-34.3-350's source half): a method ==, ~~, ~= or identityHash, in any class, Object and the metaclasses included,
	is the policy error #identityDefinition of both compilers — the Rust path (Compiler
	primCompile:in:classified:, the live compiler's) and mine (Compiler compile:in:classified:, the
	browser's save) — with the same text at the pattern."
	{ #('== anObject' '== anObject ^ true'). #('~~ anObject' '~~ anObject ^ false'). #('~= anObject' '~= anObject ^ false'). #('identityHash' 'identityHash "a comment" ^ 7') } do: [ :pair |
		| pattern source selector |
		pattern := pair at: 1.
		source := pair at: 2.
		selector := (pattern subStrings: ' ') first asSymbol.
		{ MethodCompilerTest. MethodCompilerTest class. Object. Object class. IdentityObject. UndefinedObject } do: [ :behavior |
			| rust mine error |
			rust := self errorTextOf: [ Compiler primCompile: source in: behavior classified: #comparing ].
			mine := self errorTextOf: [ MethodCompiler compile: source in: behavior classified: #comparing ].
			self assert: rust isString description: source , ' compiled on the Rust path in ' , behavior name.
			self assert: mine equals: rust.
			self assert: rust equals: '1:1: ' , selector , ' cannot be defined in ' , behavior name , ': ==, ~~, ~= and identityHash are operations of the runtime, answered before any lookup, and no class defines them (§1.7.4)'.
			error := [ MethodCompiler modelFor: source in: behavior. nil ] on: PolicyError do: [ :e | e return: e ].
			self assert: #identityDefinition equals: error rule.
			self assert: (PolicyError definitionRules includes: error rule).
			self assert: (source copyFrom: error start + 1 to: error end) equals: pattern ] ]
]

{ #category : #tests }
MethodCompilerTest >> testCompileErrorsAreTheRustPathsCompilationErrors [
	"The same CompilationError with the same text as the Rust path, Compiler
	primCompile:in:classified: (compilerCompile); Compiler compile:in:classified: answers mine
	since slice WS-B6.3."
	#('broken ^ ' 'broken ^ undeclaredName' 'foo ^ self true' 'foo | x | x := 1. x := 2. ^ x' 'foo: a a := 1' 'foo <primitive: 7> ^ 1' 'foo | a a | ^ 1' 'foo ^ 16r1Fs2') do: [ :source |
		| rust mine |
		rust := self errorTextOf: [ Compiler primCompile: source in: Object classified: #broken ].
		mine := self errorTextOf: [ MethodCompiler compile: source in: Object classified: #broken ].
		self assert: rust isString description: source , ' compiled on the Rust path'.
		self assert: mine equals: rust.
		self assert: (self errorTextOf: [ Compiler compile: source in: Object classified: #broken ]) equals: mine ].
	self assert: (self errorTextOf: [ MethodCompiler compile: 'broken ^ undeclaredName' in: Object ]) equals: '1:10: undeclared variable undeclaredName'.
	self assert: (self errorTextOf: [ MethodCompiler compile: 42 in: Object ]) equals: (self errorTextOf: [ Compiler primCompile: 42 in: Object classified: nil ]).
	self assert: (self errorTextOf: [ MethodCompiler compile: 'fine ^ 1' in: 42 ]) equals: (self errorTextOf: [ Compiler primCompile: 'fine ^ 1' in: 42 classified: nil ]).
	self should: [ MethodCompiler modelFor: 'broken ^ ' in: Object ] raise: ParseError.
	self should: [ MethodCompiler modelFor: 'foo ^ self true' in: Object ] raise: PolicyError.
	self should: [ MethodCompiler modelFor: 'broken ^ undeclaredName' in: Object ] raise: CompileError
]

{ #category : #tests }
MethodCompilerTest >> testTheBrowsersSaveCompilesInTheImage [
	"ADR-021 B.1 (slice WS-B6.3): Compiler compile:in:classified: — the browser's save — is the
	in-image compiler, one method body without a primitive; primCompile:in:classified: keeps the
	Rust primitive compilerCompile. Both answer the same method slot for slot, the installed one's,
	for a method reading and storing a local class variable through its facility (F.1), a
	dynamic extent, a once binding read and stored (WS-C8.1's WriteOnce), and the generated
	initializeDeclaredBindings, under the class's package policy."
	self assert: ((Compiler class >> #compile:in:classified:) header at: 4) isNil.
	self assert: ((Compiler class >> #primCompile:in:classified:) header at: 4) equals: #compilerCompile.
	{ ClassSideFormsFixture class -> #cacheAt:put:. ClassSideFormsFixture class -> #cache:. ClassSideFormsFixture class -> #current:during:. ClassSideFormsFixture class -> #default. ClassSideFormsFixture class -> #chosen:. ClassSideFormsFixture class -> #initializeDeclaredBindings. ClassSideFormsFixture class -> #tally:. ClassSideFormsFixture -> #current } do: [ :pair |
		| installed mine rust |
		installed := pair key >> pair value.
		mine := Compiler compile: installed sourceCode in: pair key classified: installed category.
		rust := Compiler primCompile: installed sourceCode in: pair key classified: installed category.
		self assert: mine isSlotForSlot: installed.
		self assert: rust isSlotForSlot: installed.
		self assert: mine category equals: installed category ]
]

{ #category : #tests }
MethodCompilerTest >> testTheAssemblyRefusesANameThatIsNone [
	"The disassembly writes a name as it is, so a character that ends it there would give two methods one
	text. A name that the compiler makes itself, limit#1, passes. A pragma may be binary, so its selector
	may have < and >."
	| code assemble block refuse kinds |
	code := [ :first :second | (Bytecodes encode: first a: 0 b: 0) , (Bytecodes encode: second a: 0 b: 0) ].
	assemble := [ :temps :literals :pragmas :primitive |
		(MethodModel
			selector: #zork className: #Object numArgs: 0 numTemps: temps size maxStack: 1 temps: temps literals: literals
			bytecodes: (code value: #pushSelf value: #returnMethod)
			primitive: primitive pragmas: pragmas sourceStart: 0 sourceEnd: 0) privateAssembleIn: Object source: nil category: nil ].
	block := [ :temps :entries |
		BlockModel
			numArgs: 0 numTemps: temps size maxStack: 1 temps: temps literals: #() bytecodes: (code value: #pushNil value: #returnBlock)
			manifest: (ManifestModel entries: entries homeClassName: #Object homeSelector: #zork homeDepth: 1 hasNonLocalReturn: false)
			hasNonLocalReturn: false homeDepth: 1 sourceStart: 0 sourceEnd: 0 ].
	refuse := [ :what :characters :name :aBlock |
		self
			assert: (self errorTextOf: aBlock)
			equals: what , ' is empty or has white space, a control character or one of ' , characters ].
	kinds := {
		'a temporary''s name' -> [ :name | assemble value: { TempDecl name: name kind: #temporary } value: #() value: #() value: nil ].
		'a temporary''s name' -> [ :name | assemble value: #() value: { block value: { TempDecl name: name kind: #temporary } value: #() } value: #() value: nil ].
		'a capture''s name' -> [ :name | assemble value: #() value: { block value: #() value: { ManifestModel entryNamed: name kind: #immutableBinding level: 1 index: 0 } } value: #() value: nil ].
		'a binding''s name' -> [ :name | assemble value: #() value: { BindingReference global: name } value: #() value: nil ].
		'a binding''s name' -> [ :name | assemble value: #() value: { BindingReference classVariable: name of: #Object } value: #() value: nil ].
		'a binding''s class' -> [ :name | assemble value: #() value: { BindingReference classVariable: #Known of: name } value: #() value: nil ].
		'the primitive name' -> [ :name | assemble value: #() value: #() value: #() value: (PrimitiveModel name: name module: nil effect: #pure errorVariable: nil) ].
		'the primitive module' -> [ :name | assemble value: #() value: #() value: #() value: (PrimitiveModel name: #a module: name effect: #pure errorVariable: nil) ].
		'the error variable' -> [ :name | assemble value: #() value: #() value: #() value: (PrimitiveModel name: #a module: nil effect: #pure errorVariable: name) ].
		'a pragma selector' -> [ :name | assemble value: #() value: #() value: { PragmaModel selector: name arguments: #() } value: nil ] }.
	(self class charactersThatEndAName , { '' }) do: [ :each |
		{ 'a' , each. each , 'a'. 'a' , each , 'b' } do: [ :text | | name |
			name := (each isEmpty ifTrue: [ '' ] ifFalse: [ text ]) asSymbol.
			kinds do: [ :kind |
				kind key = 'a pragma selector'
					ifFalse: [ refuse value: kind key value: '();''<>' value: name value: [ kind value value: name ] ]
					ifTrue: [
						(each notEmpty and: [ '<>' includesSubstring: each ]) ifFalse: [
							refuse value: kind key value: '();''' value: name value: [ kind value value: name ] ] ] ] ] ].
	{ 'limit#1'. 'a_1'. 'größe' } do: [ :name |
		self assert: ((assemble value: { TempDecl name: name asSymbol kind: #temporary } value: #() value: #() value: nil) disassembly
			includesSubstring: '  temps ' , name , '(temporary)') ].
	#(#< #> #>=) do: [ :selector |
		self assert: ((assemble value: #() value: #() value: { PragmaModel selector: selector arguments: #(1) } value: nil) disassembly
			includesSubstring: '  pragma <' , selector , ' 1>') ]
]

{ #category : #fixture }
MethodCompilerTest class >> charactersThatEndAName [
	"Strings of one: what the disassembly writes behind a name, control characters, and white space."
	^ (#(0 9 10 13 31 32 39 40 41 59 60 62 127 133 159 160 5760 8192 8202 8232 8233 8239 8287 12288)
		collect: [ :each | String with: (Character value: each) ]) asArray
]

{ #category : #tests }
MethodCompilerTest >> testBothCompilersRefuseAPrimitivesNameThatIsNone [
	"In a source only the names of a primitive: pragma may be any Symbols. Two methods, one with the
	name 'a module #b' and one with the module b, had one text."
	| refusalOf |
	refusalOf := [ :source | | inImage inRust |
		inImage := self errorTextOf: [ Compiler compile: source in: MethodCompilerTest classified: nil. 'compiled' ].
		inRust := self errorTextOf: [ Compiler primCompile: source in: MethodCompilerTest classified: nil. 'compiled' ].
		self assert: inImage equals: inRust.
		inRust ].
	(self class charactersThatEndAName) do: [ :each | | name |
		name := '''a' , (each = '''' ifTrue: [ '''''' ] ifFalse: [ each ]) , 'b'''.
		{ 'primitive:' -> ('p <primitive: #' , name , ' effect: #pure> ^ 1').
			'primitive:' -> ('p <primitive: ' , name , '> ^ 1').
			'module:' -> ('p <primitive: #a module: #' , name , '> ^ 1').
			'module:' -> ('p <primitive: #a module: ' , name , '> ^ 1').
			'error:' -> ('p <primitive: #a error: #' , name , '> ^ 1') } do: [ :case |
				self
					assert: (refusalOf value: case value)
					equals: '1:3: ' , case key , ' expects a name without white space, control characters and ();''<>' ] ].
	{ 'p <primitive: #a module: #b effect: #pure> ^ 1'. 'p <primitive: ''a#b'' module: ''b.c''> ^ 1'. 'p <primitive: #größe error: ec> ^ ec' } do: [ :source |
		self assert: (refusalOf value: source) equals: 'compiled' ]
]

{ #category : #tests }
MethodCompilerTest >> testTheAssemblyRefusesAPlanOfMoreThanNames [
	"A capture-plan literal holds the names alone, so whatever else a plan says would be lost."
	| assemble |
	assemble := [ :plan |
		self errorTextOf: [
			(MethodModel
				selector: #zork className: #Object numArgs: 0 numTemps: 0 maxStack: 1 temps: #() literals: { plan }
				bytecodes: (Bytecodes encode: #pushLiteral a: 0 b: 0) , (Bytecodes encode: #returnMethod a: 0 b: 0)
				primitive: nil pragmas: #() sourceStart: 0 sourceEnd: 0) privateAssembleIn: Object source: nil category: nil.
			'assembled' ] ].
	self assert: (assemble value: (CapturePlan snapshotting: #(#a))) equals: 'assembled'.
	{ CapturePlan supervised. CapturePlan answering: (AnswerPlan on: ZeroDivide choose: #return with: #(0)) } do: [ :plan |
		self
			assert: (assemble value: plan)
			equals: 'a capture-plan literal holds snapshot names only, no answer plan and no supervision' ]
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
MethodCompilerTest >> testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime [
	<runsAlone>
	"Slice WS-B8.2: ParserTest's synthetic sources — a comment, a string literal, a quoted symbol
	and a symbol, each beginning with é, the quoted ones with a doubled quote every 64 bytes —
	compile in the image to the model of the method the Rust compiler compiles from them
	(Recompiler compare:with:, the fixpoint's comparison: every literal equal and of the same ASCII
	kind, B.4); and a method of a 64 KB string literal and a 64 KB symbol (ParserTest keysSourceOf:)
	compiles within two and a half times what 64 methods of a 64th of its size take together, the
	best of three rounds, where the quadratic paths took 7.6 times (main cfc388f: 6780 against 890
	ms): the code generator writes a literal frame's sharing keys into a StringBuilder
	(keyOfString:, keyOfSymbol:), where concatenating with , enumerated a non-ASCII literal by
	index, and the parser builds the values from the source's bytes."
	| large small times |
	{ ParserTest literalsSourceOf: 8192. ParserTest literalsSourceOf: 64 } do: [ :source |
		self assert: (Recompiler compare: (Compiler primCompile: source in: MethodCompilerTest classified: nil) with: (MethodCompiler modelFor: source in: MethodCompilerTest)) isNil ].
	large := ParserTest keysSourceOf: 65536.
	small := ParserTest keysSourceOf: 1024.
	times := ParserTest
		bestOf: 3
		large: [ MethodCompiler modelFor: large in: MethodCompilerTest ]
		small: [ 64 timesRepeat: [ MethodCompiler modelFor: small in: MethodCompilerTest ] ].
	self
		assert: 2 * (times at: 1) <= ((5 * (times at: 2)) max: 100)
		description: 'the 64 KB literals compiled in ' , (times at: 1) rounded printString , ' ms, 64 sources of 1 KB in ' , (times at: 2) rounded printString , ' ms'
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

{ #category : #tests }
MethodCompilerTest >> testWarningsOverTheMethodsOwnSendsAreTheWholeImagesWarnings [
	"Slice WS-K7: warningsFor:in: reads the boundary declarations of the selectors the method sends alone (BoundaryRules tableFromImageFor: of selectorsSentIn:) and warns exactly as the analysis over the whole image's table (tableFromImage) warns — slice WS-E8.2 compared the two over 174 probe sources, this test over a handful from an identity class: an independent operation (future) in the positions that set covered — a statement, a brace element, an assignment, a block, an initialised temporary, a cascade —, an independent one with a literal plan that leaves a var cell out (futureUnder:), a structured one without a plan (parallelCollect:), and a method sending none. For every selector the method sends, the restricted table declares what the whole table declares, and it declares nothing else."
	| whole policy scope warned |
	whole := BoundaryRules tableFromImage.
	policy := ScopeAnalyser temporariesPolicyOf: CodeGeneratorFixture.
	scope := ScopeAnalyser for: CodeGeneratorFixture.
	warned := (#(
		'probe ^ [ self yourself ] future'
		'probe ^ { nil printString. [ self yourself ] future }'
		'probe | x | x := [ self yourself ] future. ^ x'
		'probe ^ [ :y | [ self yourself ] future ] value: 1'
		'probe | z := ([ self yourself ] future) | ^ z'
		'probe ^ [ self yourself ] yourself; future'
		'probe | var n | n := 0. ^ [ n ] futureUnder: #()'
		'probe ^ #(1 2) parallelCollect: [ :each | self yourself ]'
		'probe ^ [ 3 + 4 ] value') collect: [ :source |
			| pair sent restricted expected actual |
			pair := MethodCompiler nodeAndModelFor: source in: CodeGeneratorFixture policy: policy.
			sent := BoundaryRules selectorsSentIn: (pair at: 1).
			restricted := BoundaryRules tableFromImageFor: sent.
			sent do: [ :selector |
				self assert: (whole at: selector ifAbsent: [ nil ]) equals: (restricted at: selector ifAbsent: [ nil ]) ].
			restricted keysAndValuesDo: [ :selector :spec | self assert: (sent includes: selector) ].
			expected := ((BoundaryRules warningsOf: (pair at: 1) model: (pair at: 2) scope: scope table: whole)
				collect: [ :each | each textIn: source ]) asArray.
			actual := (MethodCompiler warningsFor: source in: CodeGeneratorFixture) asArray.
			self assert: expected equals: actual.
			actual size ]) asArray.
	self assert: #(1 1 1 1 1 1 1 1 0) asArray equals: warned
]
