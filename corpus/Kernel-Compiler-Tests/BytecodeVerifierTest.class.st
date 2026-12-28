"BytecodeVerifier against the tests of mt_bytecode::verifier (ADR-005; ADR-021 B.1, B.2; slice
WS-B6.2): every fixture of the Rust tests — a simple method accepted; the header inconsistencies;
bad decoding and bad operands (literal indices and kinds, temporary and receiver-variable indices,
outer scopes, jump targets, returns); stack underflow, overflow, falling off the end, inconsistent
joins, unreachable code, a loop; stores into arguments and bindings; blocks with their outer
accesses and manifests (missing self, a misclassified kind, a wrong name, unused entries, the path
of a nested block); block headers, home descriptors and non-local-return flags; createBlock's
copied values; a primitive method's body — built as models, accepted and rejected alike with the
same kind. Each verdict is also the verifier of record's: the same model assembled through
compiledMethodAssemble, which runs mt_bytecode::verify_method_with before anything reaches the
heap, is refused with 'generated code failed verification: ' and the in-image error's text, or
accepted when the in-image verifier accepts — the messages are the Rust verifier's, word for word.
The models are built for this class (method and home descriptors name BytecodeVerifierTest, the
Rust fixtures' Foo) so that the assembly can run them."
Class {
	#name : #BytecodeVerifierTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
BytecodeVerifierTest >> code: instructions [
	"The bytecodes of instructions given as { mnemonic } or { mnemonic. a } or { mnemonic. a. b }."
	| bytes |
	bytes := OrderedCollection new.
	instructions do: [ :each |
		Bytecodes
			encode: each first
			a: (each size > 1 ifTrue: [ each at: 2 ] ifFalse: [ 0 ])
			b: (each size > 2 ifTrue: [ each at: 3 ] ifFalse: [ 0 ])
			into: bytes ].
	^ ByteArray withAll: bytes
]

{ #category : #helpers }
BytecodeVerifierTest >> temps: pairs [
	^ pairs collect: [ :each | TempDecl name: each first kind: each last ]
]

{ #category : #helpers }
BytecodeVerifierTest >> argumentsIn: pairs [
	^ pairs count: [ :each | each last == #argument ]
]

{ #category : #helpers }
BytecodeVerifierTest >> method: tempPairs numArgs: anArgCount numTemps: aTempCount literals: literals bytecodes: aByteArray maxStack: aDepth primitive: aPrimitive [
	^ MethodModel
		selector: #foo:
		className: self class name asSymbol
		numArgs: anArgCount
		numTemps: aTempCount
		maxStack: aDepth
		temps: (self temps: tempPairs)
		literals: literals
		bytecodes: aByteArray
		primitive: aPrimitive
		pragmas: #()
		sourceStart: 0
		sourceEnd: 0
]

{ #category : #helpers }
BytecodeVerifierTest >> method: tempPairs literals: literals code: instructions maxStack: aDepth [
	"verifier.rs's method(): numArgs from the argument slots, numTemps from the slots."
	^ self method: tempPairs numArgs: (self argumentsIn: tempPairs) numTemps: tempPairs size literals: literals bytecodes: (self code: instructions) maxStack: aDepth primitive: nil
]

{ #category : #helpers }
BytecodeVerifierTest >> block: tempPairs literals: literals code: instructions maxStack: aDepth entries: entries depth: aLevel nlr: aBoolean manifestDepth: aManifestLevel manifestNlr: aManifestBoolean manifestSelector: aSelector [
	^ BlockModel
		numArgs: (self argumentsIn: tempPairs)
		numTemps: tempPairs size
		maxStack: aDepth
		temps: (self temps: tempPairs)
		literals: literals
		bytecodes: (self code: instructions)
		manifest: (ManifestModel entries: entries homeClassName: self class name asSymbol homeSelector: aSelector homeDepth: aManifestLevel hasNonLocalReturn: aManifestBoolean)
		hasNonLocalReturn: aBoolean
		homeDepth: aLevel
		sourceStart: 0
		sourceEnd: 0
]

{ #category : #helpers }
BytecodeVerifierTest >> block: tempPairs literals: literals code: instructions maxStack: aDepth entries: entries depth: aLevel nlr: aBoolean [
	"verifier.rs's block(): the home descriptor agrees with the block."
	^ self block: tempPairs literals: literals code: instructions maxStack: aDepth entries: entries depth: aLevel nlr: aBoolean manifestDepth: aLevel manifestNlr: aBoolean manifestSelector: #foo:
]

{ #category : #helpers }
BytecodeVerifierTest >> entry: aName kind: aKind level: aLevel index: anIndex [
	^ ManifestModel entryNamed: aName kind: aKind level: aLevel index: anIndex
]

{ #category : #helpers }
BytecodeVerifierTest >> assemblyVerdictOf: aModel [
	"nil when compiledMethodAssemble accepts the model (and assembles a method installed nowhere),
	else the text of its CompilationError."
	^ [ aModel privateAssembleIn: self class source: nil category: nil. nil ]
		on: CompilationError do: [ :error | error return: error messageText ]
]

{ #category : #helpers }
BytecodeVerifierTest >> assertAccepted: aModel [
	"Accepted by the in-image verifier and by the verifier of record."
	| error |
	error := BytecodeVerifier verify: aModel.
	self assert: error isNil description: (error isNil ifTrue: [ '' ] ifFalse: [ error messageText ]).
	self assert: (self assemblyVerdictOf: aModel) isNil description: (self assemblyVerdictOf: aModel) printString
]

{ #category : #helpers }
BytecodeVerifierTest >> kindOf: aModel [
	"The kind of the in-image verifier's rejection; the verifier of record rejects the same model
	with the same message, and every error's text holds its problem."
	| error |
	error := BytecodeVerifier verify: aModel.
	self assert: error notNil description: 'expected a verification error'.
	self assert: (error isKindOf: VerifyError).
	self assert: (error messageText includesSubstring: error problem).
	self assert: (self assemblyVerdictOf: aModel) equals: 'generated code failed verification: ' , error messageText.
	^ error kind
]

{ #category : #tests }
BytecodeVerifierTest >> testAcceptsASimpleMethod [
	"foo: x | t | t := x bar. ^ t + 1"
	| model |
	model := self
		method: #(#(#x #argument) #(#t #temporary))
		literals: #(#bar 1)
		code: #(#(#pushTemporary 0) #(#send 0 0) #(#popStoreTemporary 1) #(#pushTemporary 1) #(#pushLiteral 1) #(#sendSpecial 0) #(#returnMethod))
		maxStack: 2.
	self assertAccepted: model.
	self assert: (BytecodeVerifier verify: model instanceVariables: 0) isNil.
	self assert: (BytecodeVerifier check: model instanceVariables: nil) == model
]

{ #category : #tests }
BytecodeVerifierTest >> testRejectsHeaderInconsistencies [
	| body |
	body := self code: #(#(#pushSelf) #(#returnMethod)).
	self assert: (self kindOf: (self method: #(#(#x #argument)) numArgs: 1 numTemps: 3 literals: #() bytecodes: body maxStack: 1 primitive: nil)) equals: #Header.
	self assert: (self kindOf: (self method: #(#(#x #argument) #(#t #temporary)) numArgs: 2 numTemps: 2 literals: #() bytecodes: body maxStack: 1 primitive: nil)) equals: #Header.
	"An argument after a temporary."
	self assert: (self kindOf: (self method: #(#(#t #temporary) #(#x #argument)) literals: #() code: #(#(#pushSelf) #(#returnMethod)) maxStack: 1)) equals: #Header.
	self assert: (self kindOf: (self method: #() numArgs: 1 numTemps: 0 literals: #() bytecodes: body maxStack: 1 primitive: nil)) equals: #Header.
	self should: [ BytecodeVerifier check: (self method: #() numArgs: 1 numTemps: 0 literals: #() bytecodes: body maxStack: 1 primitive: nil) instanceVariables: nil ] raise: VerifyError
]

{ #category : #tests }
BytecodeVerifierTest >> testRejectsBadDecodingAndOperands [
	| temps check var model |
	model := self method: #() numArgs: 0 numTemps: 0 literals: #() bytecodes: #[16r77] maxStack: 1 primitive: nil.
	self assert: (self kindOf: model) equals: #Decode.
	model := self method: #() numArgs: 0 numTemps: 0 literals: #() bytecodes: #[1] maxStack: 1 primitive: nil.
	self assert: (self kindOf: model) equals: #Decode.
	temps := #(#(#x #argument) #(#t #temporary)).
	check := [ :instructions :literals :expected |
		self assert: (self kindOf: (self method: temps literals: literals code: instructions maxStack: 4)) equals: expected ].
	check value: #(#(#pushLiteral 0) #(#returnMethod)) value: #() value: #LiteralIndex.
	check value: #(#(#pushTemporary 2) #(#returnMethod)) value: #() value: #TemporaryIndex.
	check value: #(#(#pushSelf) #(#popStoreTemporary 5) #(#pushSelf) #(#returnMethod)) value: #() value: #TemporaryIndex.
	check value: #(#(#pushSelf) #(#send 0 0) #(#returnMethod)) value: #(nil) value: #LiteralKind.
	check value: #(#(#pushSelf) #(#superSend 0 0) #(#returnMethod)) value: #(nil) value: #LiteralKind.
	check value: #(#(#pushGlobal 0) #(#returnMethod)) value: #(nil) value: #LiteralKind.
	check value: #(#(#pushLiteral 0) #(#returnMethod)) value: { BindingReference global: #X } value: #LiteralKind.
	check value: #(#(#createBlock 0 0) #(#returnMethod)) value: #(nil) value: #LiteralKind.
	check value: #(#(#pushOuterTemporary 1 0) #(#returnMethod)) value: #() value: #OuterScope.
	check value: #(#(#pushSelf) #(#jump 7) #(#returnMethod)) value: #() value: #JumpTarget.
	check value: #(#(#pushSelf) #(#jump 1) #(#returnMethod)) value: #() value: #JumpTarget.
	check value: #(#(#pushSelf) #(#jumpBackward 9) #(#returnMethod)) value: #() value: #JumpTarget.
	"A jump into the middle of an ext-prefixed instruction."
	check value: #(#(#pushSelf) #(#jump 3) #(#pushLiteral 300) #(#returnMethod)) value: #() value: #JumpTarget.
	check value: #(#(#returnBlock)) value: #() value: #InvalidReturn.
	check value: #(#(#pushSelf) #(#returnNonLocal)) value: #() value: #InvalidReturn.
	"Receiver variables are checked only when the count is known."
	model := self method: #() literals: #() code: #(#(#pushReceiverVariable 3) #(#returnMethod)) maxStack: 1.
	self assert: (BytecodeVerifier verify: model) isNil.
	self assert: (BytecodeVerifier verify: model instanceVariables: 3) kind equals: #ReceiverVariableIndex.
	model := self method: #() literals: #() code: #(#(#pushSelf) #(#popStoreReceiverVariable 0) #(#pushSelf) #(#returnMethod)) maxStack: 1.
	self assert: (BytecodeVerifier verify: model instanceVariables: 0) kind equals: #ReceiverVariableIndex
]

{ #category : #tests }
BytecodeVerifierTest >> testRejectsStackMisuse [
	| check |
	check := [ :instructions :maxStack :expected |
		self assert: (self kindOf: (self method: #(#(#t #temporary)) literals: #(#bar:) code: instructions maxStack: maxStack)) equals: expected ].
	check value: #(#(#returnMethod)) value: 1 value: #StackUnderflow.
	check value: #(#(#pop) #(#pushSelf) #(#returnMethod)) value: 1 value: #StackUnderflow.
	check value: #(#(#pushSelf) #(#send 0 1) #(#returnMethod)) value: 2 value: #StackUnderflow.
	check value: #(#(#pushSelf) #(#pushSelf) #(#returnMethod)) value: 1 value: #StackOverflow.
	check value: #(#(#pushSelf) #(#dup) #(#returnMethod)) value: 1 value: #StackOverflow.
	check value: #(#(#pushSelf)) value: 1 value: #FallsOffEnd.
	check value: #(#(#pushSelf) #(#pop)) value: 1 value: #FallsOffEnd.
	check value: #() value: 0 value: #FallsOffEnd.
	"An if-join with different depths: the true branch pushes two values, the false one."
	check value: #(#(#pushTrue) #(#jumpIfFalse 2) #(#pushNil) #(#pushNil) #(#returnMethod)) value: 3 value: #InconsistentStackDepth.
	"A consistent join is fine."
	self assertAccepted: (self method: #() literals: #() code: #(#(#pushTrue) #(#jumpIfFalse 4) #(#pushNil) #(#jump 1) #(#pushTrue) #(#returnMethod)) maxStack: 1).
	"Unreachable code is not analysed for depth but is decoded and checked."
	self assertAccepted: (self method: #() literals: #() code: #(#(#pushNil) #(#returnMethod) #(#pop) #(#pop) #(#returnMethod)) maxStack: 1).
	self assert: (self kindOf: (self method: #() literals: #() code: #(#(#pushNil) #(#returnMethod) #(#pushTemporary 7)) maxStack: 1)) equals: #TemporaryIndex.
	"A loop: the depth is consistent at the backward target."
	self assertAccepted: (self method: #() literals: #() code: #(#(#pushTrue) #(#jumpIfFalse 5) #(#pushNil) #(#pop) #(#jumpBackward 9) #(#pushNil) #(#returnMethod)) maxStack: 1)
]

{ #category : #tests }
BytecodeVerifierTest >> testRejectsStoresIntoImmutableBindings [
	| temps check |
	temps := #(#(#x #argument) #(#t #temporary) #(#b #binding)).
	check := [ :instructions :expected |
		self assert: (self kindOf: (self method: temps literals: #() code: instructions maxStack: 2)) equals: expected ].
	check value: #(#(#pushNil) #(#storeTemporary 0) #(#returnMethod)) value: #ImmutableStore.
	check value: #(#(#pushNil) #(#popStoreTemporary 0) #(#pushNil) #(#returnMethod)) value: #ImmutableStore.
	check value: #(#(#pushNil) #(#popStoreTemporary 2) #(#pushNil) #(#returnMethod)) value: #ImmutableStore.
	check value: #(#(#pushNil) #(#popBindTemporary 0) #(#pushNil) #(#returnMethod)) value: #InvalidBind.
	check value: #(#(#pushNil) #(#popBindTemporary 1) #(#pushNil) #(#returnMethod)) value: #InvalidBind.
	"Binding and storing into the right slots is accepted."
	self assertAccepted: (self method: temps literals: #() code: #(#(#pushTemporary 0) #(#popBindTemporary 2) #(#pushTemporary 2) #(#storeTemporary 1) #(#returnMethod)) maxStack: 1)
]

{ #category : #tests }
BytecodeVerifierTest >> testChecksBlocksOuterAccessAndManifests [
	"foo: x | t | ^ [ :y | t := x. [ y. self ] ]"
	| innerOk outer methodWith goodEntries var error inner |
	innerOk := [ :instructions :entries |
		self block: #() literals: #() code: instructions maxStack: 1 entries: entries depth: 2 nlr: false ].
	outer := [ :innerBlock :entries |
		self block: #(#(#y #argument)) literals: { innerBlock }
			code: #(#(#pushOuterTemporary 1 0) #(#popStoreOuterTemporary 1 1) #(#createBlock 0 0) #(#returnBlock))
			maxStack: 1 entries: entries depth: 1 nlr: false ].
	methodWith := [ :outerBlock |
		self method: #(#(#x #argument) #(#t #temporary)) literals: { outerBlock } code: #(#(#createBlock 0 0) #(#returnMethod)) maxStack: 1 ].
	goodEntries := {
		self entry: #x kind: #immutableBinding level: 1 index: 0.
		self entry: #t kind: #mutableCell level: 1 index: 1.
		ManifestModel selfEntry }.
	inner := innerOk
		value: #(#(#pushOuterTemporary 1 0) #(#pop) #(#pushSelf) #(#returnBlock))
		value: { self entry: #y kind: #immutableBinding level: 1 index: 0. ManifestModel selfEntry }.
	self assertAccepted: (methodWith value: (outer value: inner value: goodEntries)).
	"Missing self (propagated from the nested block)."
	error := BytecodeVerifier verify: (methodWith value: (outer value: inner value: (goodEntries copyFrom: 1 to: 2))).
	self assert: error kind equals: #Manifest.
	self assert: error path equals: '0'.
	self assert: (error problem includesSubstring: 'lacks self').
	self assert: (self kindOf: (methodWith value: (outer value: inner value: (goodEntries copyFrom: 1 to: 2)))) equals: #Manifest.
	"A misclassified kind; a wrong name."
	self assert: (self kindOf: (methodWith value: (outer value: inner value: {
		self entry: #x kind: #mutableCell level: 1 index: 0. goodEntries at: 2. goodEntries at: 3 }))) equals: #Manifest.
	self assert: (self kindOf: (methodWith value: (outer value: inner value: {
		self entry: #z kind: #immutableBinding level: 1 index: 0. goodEntries at: 2. goodEntries at: 3 }))) equals: #Manifest.
	"An entry twice, an unused entry."
	error := BytecodeVerifier verify: (methodWith value: (outer value: inner value: goodEntries , { self entry: #x kind: #immutableBinding level: 1 index: 0 })).
	self assert: error kind equals: #Manifest.
	self assert: (error problem includesSubstring: 'twice').
	self assert: (self kindOf: (methodWith value: (outer value: inner value: goodEntries , { self entry: #x kind: #immutableBinding level: 1 index: 0 }))) equals: #Manifest.
	self assert: (self kindOf: (methodWith value: (outer value: inner value: goodEntries , { self entry: #extra kind: #mutableCell level: 1 index: 1 }))) equals: #Manifest.
	"The nested block's own manifest must be exact too, and errors carry the path."
	error := BytecodeVerifier verify: (methodWith value: (outer value: (innerOk
		value: #(#(#pushOuterTemporary 1 0) #(#pop) #(#pushSelf) #(#returnBlock))
		value: { self entry: #y kind: #immutableBinding level: 1 index: 0 }) value: goodEntries)).
	self assert: error kind equals: #Manifest.
	self assert: error path equals: '0/0'.
	self assert: (error messageText copyFrom: 1 to: 23) equals: 'Manifest in block 0/0: '.
	"An outer level beyond the chain, an outer index beyond the scope, a store into an outer
	argument, returnMethod inside a block."
	#(
		#(#(#(#pushOuterTemporary 3 0) #(#returnBlock)) #OuterScope)
		#(#(#(#pushOuterTemporary 2 2) #(#returnBlock)) #OuterScope)
		#(#(#(#pushNil) #(#storeOuterTemporary 2 0) #(#returnBlock)) #ImmutableStore)
		#(#(#(#pushNil) #(#returnMethod)) #InvalidReturn) ) do: [ :each |
			self
				assert: (self kindOf: (methodWith value: (outer value: (innerOk value: each first value: { self entry: #y kind: #immutableBinding level: 1 index: 0. ManifestModel selfEntry }) value: goodEntries)))
				equals: each last ]
]

{ #category : #tests }
BytecodeVerifierTest >> testChecksBlockHeadersAndNonLocalReturnFlags [
	| make makeWith inner outerWrong outerRight block |
	makeWith := [ :aBlock |
		self method: #() literals: { aBlock } code: #(#(#createBlock 0 0) #(#returnMethod)) maxStack: 1 ].
	make := [ :depth :nlr :instructions |
		makeWith value: (self block: #() literals: #() code: instructions maxStack: 1 entries: #() depth: depth nlr: nlr) ].
	self assertAccepted: (make value: 1 value: false value: #(#(#pushNil) #(#returnBlock))).
	self assertAccepted: (make value: 1 value: true value: #(#(#pushNil) #(#returnNonLocal))).
	self assert: (self kindOf: (make value: 2 value: false value: #(#(#pushNil) #(#returnBlock)))) equals: #Header.
	self assert: (self kindOf: (make value: 1 value: false value: #(#(#pushNil) #(#returnNonLocal)))) equals: #NonLocalReturnFlag.
	self assert: (self kindOf: (make value: 1 value: true value: #(#(#pushNil) #(#returnBlock)))) equals: #NonLocalReturnFlag.
	"Home descriptor disagreements: depth, the non-local-return flag, the selector."
	self assert: (self kindOf: (makeWith value: (self block: #() literals: #() code: #(#(#pushNil) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: false manifestDepth: 2 manifestNlr: false manifestSelector: #foo:))) equals: #Header.
	self assert: (self kindOf: (makeWith value: (self block: #() literals: #() code: #(#(#pushNil) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: false manifestDepth: 1 manifestNlr: true manifestSelector: #foo:))) equals: #Header.
	self assert: (self kindOf: (makeWith value: (self block: #() literals: #() code: #(#(#pushNil) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: false manifestDepth: 1 manifestNlr: false manifestSelector: #other))) equals: #Header.
	"A non-local return in a nested block propagates to the enclosing block's flag."
	inner := self block: #() literals: #() code: #(#(#pushNil) #(#returnNonLocal)) maxStack: 1 entries: #() depth: 2 nlr: true.
	outerWrong := self block: #() literals: { inner } code: #(#(#createBlock 0 0) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: false.
	self assert: (self kindOf: (makeWith value: outerWrong)) equals: #NonLocalReturnFlag.
	outerRight := self block: #() literals: { inner } code: #(#(#createBlock 0 0) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: true.
	self assertAccepted: (makeWith value: outerRight).
	"createBlock copies no value."
	block := self block: #() literals: #() code: #(#(#pushNil) #(#returnBlock)) maxStack: 1 entries: #() depth: 1 nlr: false.
	self assert: (self kindOf: (self method: #() literals: { block } code: #(#(#createBlock 0 1) #(#returnMethod)) maxStack: 1)) equals: #Count.
	self assert: (self kindOf: (self method: #() literals: { block } code: #(#(#pushSelf) #(#createBlock 0 1) #(#returnMethod)) maxStack: 1)) equals: #Count
]

{ #category : #tests }
BytecodeVerifierTest >> testASendHasItsSelectorsArguments [
	"To super as well; any Symbol has a count, also one that no source can send."
	{ #bar -> 0. #+ -> 1. #bar: -> 1. #bar:baz: -> 2. #änder -> 0. #ändere: -> 1. #ändere:zu: -> 2. #_x -> 0. #× -> 1. #'a b' -> 0. #'' -> 0 } do: [ :each |
		0 to: 3 do: [ :count |
			#(#send #superSend) do: [ :send | | model |
				model := self method: #() literals: { each key }
					code: { #(#pushSelf). #(#pushSelf). #(#pushSelf). #(#pushSelf). { send. 0. count }. #(#returnMethod) }
					maxStack: 4.
				count = each value
					ifTrue: [ self assertAccepted: model ]
					ifFalse: [ self assert: (self kindOf: model) equals: #Count ] ] ] ].
	self
		assert: 'Count at pc 1: send 1 0 has 0 arguments but #at:put: takes 2'
		equals: (BytecodeVerifier verify: (self method: #() literals: #(nil #at:put:) code: #(#(#pushSelf) #(#send 1 0) #(#returnMethod)) maxStack: 1)) messageText
]

{ #category : #tests }
BytecodeVerifierTest >> testAModelWithAnotherCountIsNotAssembled [
	"One byte of a compiled method's model changed, the count of a send's arguments: the assembly refuses
	it, in the process and in a future."
	#('counted ^ (Array new: 5) basicAt: 1 put: 2' 'counted ^ super basicAt: 1 put: 2' 'counted ^ [ 3 ] on: Error do: [ :e | e ]' 'counted ^ 3 max: 4') do: [ :source |
		| model own |
		model := MethodCompiler modelFor: source in: self class.
		own := model bytecodes at: model bytecodes size - 1.
		self assert: (self assemblyVerdictOf: model) isNil.
		(0 to: 3) do: [ :count |
			count = own ifFalse: [ | changed here there |
				changed := self model: model lastSendWith: count.
				here := self assemblyVerdictOf: changed.
				self assert: (here beginsWith: 'generated code failed verification: Count at pc ').
				there := [ [ changed privateAssembleIn: BytecodeVerifierTest source: nil category: nil. nil ]
					on: CompilationError do: [ :error | error return: error messageText ] ] future value.
				self assert: here equals: there ] ] ]
]

{ #category : #helpers }
BytecodeVerifierTest >> model: aModel lastSendWith: aCount [
	"aModel with aCount for the arguments of the send before its returnMethod."
	^ MethodModel
		selector: aModel selector
		className: aModel className
		numArgs: aModel numArgs
		numTemps: aModel numTemps
		maxStack: aModel maxStack
		temps: aModel temps
		literals: aModel literals
		bytecodes: ((aModel bytecodes copyFrom: 1 to: aModel bytecodes size - 2) , (ByteArray withAll: { aCount. aModel bytecodes last }))
		primitive: aModel primitive
		pragmas: aModel pragmas
		sourceStart: 0
		sourceEnd: 0
]

{ #category : #tests }
BytecodeVerifierTest >> testPrimitiveMethodsStillNeedABody [
	| primitive |
	primitive := PrimitiveModel name: #foo module: nil effect: #pure errorVariable: nil.
	self assertAccepted: (self method: #() numArgs: 0 numTemps: 0 literals: #() bytecodes: (self code: #(#(#pushSelf) #(#returnMethod))) maxStack: 1 primitive: primitive).
	self assert: (self kindOf: (self method: #() numArgs: 0 numTemps: 0 literals: #() bytecodes: #[] maxStack: 1 primitive: primitive)) equals: #FallsOffEnd
]

{ #category : #helpers }
BytecodeVerifierTest >> stepsToVerifyCapturesOf: anInteger [
	"The steps that this process takes to verify a block that captures anInteger variables of its method."
	| names entries block model before |
	names := (1 to: anInteger) collect: [ :i | ('t' , i printString) asSymbol ].
	entries := (1 to: anInteger) collect: [ :i | self entry: (names at: i) kind: #mutableCell level: 1 index: i - 1 ].
	block := self
		block: #()
		literals: #()
		code: ((1 to: anInteger) inject: #() into: [ :code :i | code , { { #pushOuterTemporary. 1. i - 1 }. #(#pop) } ]) , #(#(#pushNil) #(#returnBlock))
		maxStack: 1
		entries: entries
		depth: 1
		nlr: false.
	model := self method: (names collect: [ :each | { each. #temporary } ]) literals: { block } code: #(#(#createBlock 0 0) #(#returnMethod)) maxStack: 1.
	before := (RuntimeDiagnostics processes at: 1) at: 6.
	self assert: (BytecodeVerifier verify: model) isNil.
	^ ((RuntimeDiagnostics processes at: 1) at: 6) - before
]

{ #category : #tests }
BytecodeVerifierTest >> testAManifestIsComparedByLookups [
	"Twice the captured variables take twice the steps, and a little more where a Set grows. Each entry
	compared with every other one would take four times as many."
	| some twice |
	some := self stepsToVerifyCapturesOf: 200.
	twice := self stepsToVerifyCapturesOf: 400.
	self assert: some > 200.
	self assert: twice < (3 * some)
]

{ #category : #tests }
BytecodeVerifierTest >> testErrorsReadAsTheRustVerifierDisplaysThem [
	"Kind, the block path, the pc, the problem: `Kind in block 0/1 at pc 3: problem`."
	| error |
	error := BytecodeVerifier verify: (self method: #() literals: #() code: #(#(#pushSelf)) maxStack: 1).
	self assert: error kind equals: #FallsOffEnd.
	self assert: error pc equals: 0.
	self assert: error path isEmpty.
	self assert: error messageText equals: 'FallsOffEnd at pc 0: ' , error problem.
	self assert: error description equals: error messageText.
	self assert: VerifyError kinds size equals: 18.
	self assert: (VerifyError kinds includes: #Manifest)
]
