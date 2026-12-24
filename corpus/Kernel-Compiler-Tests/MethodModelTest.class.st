"The models of the compiler's interface (ADR-021 B.1, slice WS-B6.1): their construction as values
through the factories, their readers, and the model's own printer against the fixtures of
mt_bytecode::disassembler's tests — the method with a block, the decoding errors and unknown
names — character for character, so that B.4's report shows one format beside methodDisassemble;
the literal printing of mt_bytecode::model::Literal's Display; and the opcode table Bytecodes
(round trips, layouts, the ext prefix, the decoding errors, jump targets)."
Class {
	#name : #MethodModelTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
MethodModelTest >> join: lines [
	"The lines joined with LF, every line terminated."
	^ [ :builder | lines do: [ :each | builder nextPutAll: each; lf ]. builder contents ] value: StringBuilder new
]

{ #category : #helpers }
MethodModelTest >> innerBlock [
	^ BlockModel
		numArgs: 1
		numTemps: 1
		maxStack: 2
		temps: (Array with: (TempDecl name: #each kind: #argument))
		literals: (Array with: #foo:)
		bytecodes: #[2 1 1 1 0 32 0 1 26 1 1 5 66]
		manifest: (ManifestModel
			entries: (Array with: (ManifestModel entryNamed: #t kind: #mutableCell level: 1 index: 1) with: ManifestModel selfEntry)
			homeClassName: #Foo
			homeSelector: #bar:
			homeDepth: 1
			hasNonLocalReturn: true)
		hasNonLocalReturn: true
		homeDepth: 1
		sourceStart: 0
		sourceEnd: 0
]

{ #category : #helpers }
MethodModelTest >> methodWithBlock [
	^ MethodModel
		selector: #bar:
		className: #Foo
		numArgs: 1
		numTemps: 2
		maxStack: 3
		temps: (Array with: (TempDecl name: #x kind: #argument) with: (TempDecl name: #t kind: #temporary))
		literals: (Array with: 1 with: self innerBlock with: (BindingReference global: #Array) with: #with:)
		bytecodes: #[1 0 3 0 34 0 25 1 7 50 6 0 80 1 0 48 1 0 6 96 4 2 1 1 32 3 1 64]
		primitive: (PrimitiveModel name: #foo module: #Mod effect: #pure errorVariable: #ec)
		pragmas: (Array
			with: (PragmaModel selector: #conforms: arguments: #('F-1'))
			with: (PragmaModel selector: #flag arguments: #())
			with: (PragmaModel selector: #+ arguments: #(1)))
		sourceStart: 0
		sourceEnd: 0
]

{ #category : #tests }
MethodModelTest >> testDisassemblesAMethodWithABlock [
	| expected text |
	expected := self join: #(
		'method Foo>>bar:'
		'  arguments 1 temporaries 2 max-stack 3'
		'  temps x(argument) t(temporary)'
		'  primitive #foo module #Mod effect pure error ec'
		'  pragma <conforms: ''F-1''>'
		'  pragma <flag>'
		'  pragma <+ 1>'
		'  literals'
		'    0 1'
		'    1 <block>'
		'    2 Array (global)'
		'    3 #with:'
		'  code'
		'        0 pushTemporary 0                     ; x'
		'        2 pushLiteral 0                       ; 1'
		'        4 sendSpecial 0                       ; #+'
		'        6 popStoreTemporary 1                 ; t'
		'        8 pushTrue'
		'        9 jumpIfFalse 6                       ; -> 18'
		'       12 createBlock 1 0                     ; block 1'
		'       15 jump 1                              ; -> 19'
		'       18 pushNil'
		'       19 pop'
		'       20 pushGlobal 2                        ; Array (global)'
		'       22 pushTemporary 1                     ; t'
		'       24 send 3 1                            ; #with:'
		'       27 returnMethod'
		'  block 1 depth 1'
		'    arguments 1 temporaries 1 max-stack 2 nlr true'
		'    temps each(argument)'
		'    manifest t (mutable cell, level 1, index 1); self'
		'    literals'
		'      0 #foo:'
		'    code'
		'          0 pushOuterTemporary 1 1              ; t'
		'          3 pushTemporary 0                     ; each'
		'          5 send 0 1                            ; #foo:'
		'          8 popStoreOuterTemporary 1 1          ; t'
		'         11 pushSelf'
		'         12 returnNonLocal' ).
	text := self methodWithBlock printString.
	self assert: text equals: expected.
	self deny: (text substrings: (String with: Character lf)) isEmpty.
	(text substrings: (String with: Character lf)) do: [ :line | self deny: line last = Character space description: 'trailing space in ' , line ]
]

{ #category : #tests }
MethodModelTest >> testShowsDecodingErrorsAndUnknownNames [
	| var method var text emptyBlock |
	method := MethodModel
		selector: #x className: #'Foo class' numArgs: 0 numTemps: 0 maxStack: 1
		temps: #() literals: #() bytecodes: #[1 5 119]
		primitive: nil pragmas: #() sourceStart: 0 sourceEnd: 0.
	text := method printString.
	self assert: (text beginsWith: 'method Foo class>>x' , (String with: Character lf)) description: text.
	self assert: (text includesSubstring: '      0 pushTemporary 5' , (String with: Character lf)) description: text.
	self assert: (text includesSubstring: '      2 <unknown opcode 0x77>' , (String with: Character lf)) description: text.
	self deny: (text includesSubstring: 'temps').
	emptyBlock := BlockModel
		numArgs: 0 numTemps: 0 maxStack: 1 temps: #() literals: #()
		bytecodes: #[2 5 0 3 9 65]
		manifest: (ManifestModel entries: #() homeClassName: #Foo homeSelector: #x homeDepth: 1 hasNonLocalReturn: false)
		hasNonLocalReturn: false homeDepth: 1 sourceStart: 0 sourceEnd: 0.
	method := MethodModel
		selector: #x className: #'Foo class' numArgs: 0 numTemps: 0 maxStack: 1
		temps: #() literals: (Array with: emptyBlock) bytecodes: #[1 5 119]
		primitive: nil pragmas: #() sourceStart: 0 sourceEnd: 0.
	text := method printString.
	self assert: (text includesSubstring: '    manifest (none)' , (String with: Character lf)) description: text.
	self assert: (text includesSubstring: '          0 pushOuterTemporary 5 0' , (String with: Character lf)) description: text.
	self assert: (text includesSubstring: '          3 pushLiteral 9' , (String with: Character lf)) description: text.
	self assert: emptyBlock printString equals: (self join: #(
		'block 0 depth 1'
		'  arguments 0 temporaries 0 max-stack 1 nlr false'
		'  manifest (none)'
		'  literals'
		'  code'
		'        0 pushOuterTemporary 5 0'
		'        3 pushLiteral 9'
		'        5 returnBlock' ))
]

{ #category : #tests }
MethodModelTest >> testLiteralPrintingIsSmalltalkLike [
	| cases |
	cases := {
		{ 255. '255' }.
		{ 1500.0. '1500.0' }.
		{ 'it''s'. '''it''''s''' }.
		{ #at:put:. '#at:put:' }.
		{ #+. '#+' }.
		{ #'hello world'. '#''hello world''' }.
		{ #'it''s'. '#''it''''s''' }.
		{ '' asSymbol. '#''''' }.
		{ #'1abc'. '#''1abc''' }.
		{ #a:b. '#a:b' }.
		{ $a. '$a' }.
		{ Character space. 'Character space' }.
		{ Character tab. 'Character tab' }.
		{ Character cr. 'Character cr' }.
		{ Character lf. 'Character lf' }.
		{ Character value: 7. 'Character value: 7' }.
		{ Character value: 160. 'Character value: 160' }.
		{ #(1 #x #(nil true false) #[1 2]). '#(1 #x #(nil true false) #[1 2])' }.
		{ #[]. '#[]' }.
		{ nil. 'nil' }.
		{ true. 'true' }.
		{ BindingReference global: #Array. 'Array (global)' }.
		{ BindingReference classVariable: #Registry of: #Point. 'Point.Registry (class variable)' } }.
	cases do: [ :each |
		| printed |
		printed := [ :builder | MethodModel printLiteral: (each at: 1) on: builder. builder contents ] value: StringBuilder new.
		self assert: printed equals: (each at: 2) ].
	self assert: (BindingReference global: #Array) isGlobal.
	self assert: (BindingReference classVariable: #Registry of: #Point) isClassVariable.
	self assert: (BindingReference classVariable: #Registry of: #Point) className equals: #Point.
	self assert: (MethodModel printLiteral: self innerBlock on: StringBuilder new) notNil
]

{ #category : #tests }
MethodModelTest >> testModelsAreValuesWithTheirFields [
	| method block manifest primitive pragma |
	method := self methodWithBlock.
	self assert: method isValue.
	self assert: method reference equals: 'Foo>>bar:'.
	self assert: (Array with: method numArgs with: method numTemps with: method maxStack) equals: #(1 2 3) asArray.
	self assert: (method temps collect: [ :each | each kind ]) equals: #(#argument #temporary) asArray.
	self assert: method temps isReadOnly.
	self assert: method literals isReadOnly.
	self assert: method blocks size equals: 1.
	self assert: method blocks first == (method literals at: 2).
	self assert: method sourceStart equals: 0.
	block := self innerBlock.
	self assert: block isValue.
	self assert: block hasNonLocalReturn.
	self assert: block homeDepth equals: 1.
	self assert: block blocks isEmpty.
	manifest := block manifest.
	self assert: manifest isValue.
	self assert: manifest referencesSelf.
	self assert: (manifest entriesOfKind: #mutableCell) size equals: 1.
	self assert: manifest mutableCells equals: { #(#t 1 1) asArray }.
	self assert: manifest immutableBindings isEmpty.
	self assert: (manifest entryAtLevel: 1 index: 1) equals: #(#t #mutableCell 1 1) asArray.
	self assert: (manifest entryAtLevel: 0 index: 0) isNil.
	self assert: (Array with: manifest homeClassName with: manifest homeSelector with: manifest homeDepth) equals: #(#Foo #bar: 1) asArray.
	self deny: (ManifestModel entries: #() homeClassName: #A homeSelector: #b homeDepth: 1 hasNonLocalReturn: false) referencesSelf.
	primitive := method primitive.
	self assert: primitive isValue.
	self assert: (Array with: primitive name with: primitive module with: primitive effect with: primitive errorVariable) equals: #(#foo #Mod #pure #ec) asArray.
	self assert: (PrimitiveModel effectCategories includes: #reflectiveModification).
	self assert: PrimitiveModel effectCategories size equals: 11.
	pragma := method pragmas first.
	self assert: pragma isValue.
	self assert: pragma keywordParts equals: #('conforms:') asArray.
	self assert: (PragmaModel selector: #at:put: arguments: #(1 2)) printString equals: '<at: 1 put: 2>'.
	self assert: (TempDecl name: #x kind: #temporary) isMutable.
	self assert: (TempDecl name: #x kind: #binding) captureKind equals: #immutableBinding.
	self assert: (TempDecl name: #x kind: #temporary) captureKind equals: #mutableCell.
	self assert: (TempDecl name: #x kind: #argument) label equals: 'argument'.
	self assert: (TempDecl name: #x kind: #argument) = (TempDecl name: #x kind: #argument).
	self deny: (TempDecl name: #x kind: #argument) = (TempDecl name: #x kind: #binding)
]

{ #category : #tests }
MethodModelTest >> testTheOpcodeTable [
	| var decoded |
	self assert: Bytecodes opcodes size equals: 33.
	self assert: Bytecodes version equals: 2.
	Bytecodes opcodes do: [ :each |
		self assert: (Bytecodes mnemonicOf: (each at: 1)) equals: (each at: 2).
		self assert: (Bytecodes opcodeOf: (each at: 2)) equals: (each at: 1).
		self assert: (#(#none #byte #twoBytes #jump) includes: (Bytecodes layoutOf: (each at: 1))) ].
	self assert: (Bytecodes mnemonicOf: 119) isNil.
	self assert: (Bytecodes layoutOf: 1) equals: #byte.
	self assert: (Bytecodes layoutOf: 32) equals: #twoBytes.
	self assert: (Bytecodes layoutOf: 48) equals: #jump.
	self assert: (Bytecodes layoutOf: 5) equals: #none.
	self assert: Bytecodes specialSelectors size equals: 14.
	self assert: (Bytecodes specialSelectorIndexOf: #+) equals: 0.
	self assert: (Bytecodes specialSelectorIndexOf: #~~) equals: 13.
	self assert: (Bytecodes specialSelectorIndexOf: #foo:) isNil.
	self assert: (Bytecodes isSafepoint: #jumpBackward).
	self deny: (Bytecodes isSafepoint: #jump).
	decoded := Bytecodes decode: #[3 7] at: 0.
	self assert: decoded equals: #(#pushLiteral 7 0 2) asArray.
	decoded := Bytecodes decode: #[240 1 0 3 44] at: 0.
	self assert: decoded equals: #(#pushLiteral 300 0 5) asArray.
	decoded := Bytecodes decode: #[240 1 2 32 4 5] at: 0.
	self assert: decoded equals: #(#send 260 517 6) asArray.
	self assert: (Bytecodes decode: #[240 0 0 5] at: 0) equals: #(#error 'invalid ext prefix' nil nil) asArray.
	self assert: (Bytecodes decode: #[240 0 1 3 1] at: 0) equals: #(#error 'invalid ext prefix' nil nil) asArray.
	self assert: (Bytecodes decode: #[240 0 0 240 0 0 1 1] at: 0) equals: #(#error 'invalid ext prefix' nil nil) asArray.
	self assert: (Bytecodes decode: #[32 1] at: 0) equals: #(#error 'instruction runs past the end of the code' nil nil) asArray.
	self assert: (Bytecodes decode: #[119] at: 0) equals: #(#error 'unknown opcode 0x77' nil nil) asArray.
	self assert: (Bytecodes decode: #[34 20] at: 0) equals: #(#error 'unknown special selector 20' nil nil) asArray.
	self assert: (Bytecodes decode: #[48 2 1] at: 0) equals: #(#jump 258 0 3) asArray.
	self assert: (Bytecodes jumpTargetOf: #jump distance: 6 next: 12) equals: 18.
	self assert: (Bytecodes jumpTargetOf: #jumpBackward distance: 5 next: 12) equals: 7.
	self assert: (Bytecodes jumpTargetOf: #jumpBackward distance: 20 next: 12) isNil.
	self assert: (Bytecodes jumpTargetOf: #send distance: 1 next: 2) isNil.
	self assert: (Bytecodes operandCountOf: #pushSelf) equals: 0.
	self assert: (Bytecodes operandCountOf: #jumpIfTrue) equals: 1.
	self assert: (Bytecodes operandCountOf: #createBlock) equals: 2
]
