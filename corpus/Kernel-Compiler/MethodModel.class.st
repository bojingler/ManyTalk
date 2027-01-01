"I am a compiled method before it is assembled into a CompiledMethod (ADR-021 B.1, B.2), the
mirror of mt_bytecode::model::CompiledMethod field by field and the interface between the compiler's
front end and back end, fixed in slice WS-B6.1 for WS-B6.2 to build against: selector (a Symbol),
className (the class the method is compiled for, as a Symbol: #Foo, or #'Foo class' for the class
side), numArgs (the arguments occupy temporary slots 0..numArgs - 1), numTemps (every slot,
arguments included: temps size), maxStack (the operand stack's deepest point), temps (TempDecls,
one per slot, a read-only Array), literals (the literal frame, a read-only Array of values —
Integers, Floats, ScaledDecimals (slice WS-L1a2), Characters, Strings, Symbols, ByteArrays, true,
false, nil, LiteralArrays, and since slice WS-B8.1 the CapturePlans of literal under: plans (ADR-022 J row 3:
mt_bytecode's Literal::CapturePlan, CapturePlan snapshotting: of the literal's Symbols built when
the method is compiled) —, BindingReferences for globals and class variables, and nested
BlockModels), bytecodes (a
ByteArray of bytecode version 2), primitive (a PrimitiveModel or nil: a header field, not an
instruction), pragmas (PragmaModels, a read-only Array) and sourceStart/sourceEnd (my range in the
source I was compiled from, a Rust Span).

I refer to classes and bindings by name and hold no heap object of the image, so I cross a
callback boundary as any value does (B.5: the fixpoint's parallelCollect: answers one of me per
method) and the assembly (compiledMethodAssemble, B.2) can lower me: the eleven header slots of
bytecode version 2 — NUM_ARGS, NUM_TEMPS, MAX_STACK, SELECTOR, CLASS, PRIMITIVE, BYTECODES, TEMPS,
PRAGMAS, SOURCE (the source compiled), CATEGORY (the Symbol given) — and the literal frame, Symbols
interned, BindingReferences resolved to the existing global_binding objects, BlockModels lowered to
CompiledBlocks with their CaptureManifests, the result re-verified by the Rust verifier. Construction
is a factory over basicNew, a setter and complete; a model has no = or hash of its own (a value's
are its fields'; the fixpoint compares slot by slot, B.4).

printOn: is the model's own printer, the text B.4's report shows beside methodDisassemble's: the
format of mt_bytecode::disassemble_method — the method line, the header counts, the temps, the
primitive and pragmas, the literal frame, the code decoded through Bytecodes with the disassembler's
annotations, then every block depth first with its manifest. Where the Rust disassembler prints a
numeric literal's source text (16rFF), I print the value (255): a model carries values, as a heap
method does."
Class {
	#name : #MethodModel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #selector, #className, #numArgs, #numTemps, #maxStack, #temps, #literals, #bytecodes, #primitive, #pragmas, #sourceStart, #sourceEnd ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
MethodModel class >> selector: aSymbol className: aClassName numArgs: anArgCount numTemps: aTempCount maxStack: aDepth temps: tempDecls literals: literalValues bytecodes: aByteArray primitive: aPrimitiveModelOrNil pragmas: pragmaModels sourceStart: aStart sourceEnd: anEnd [
	"The method with every field given; temps, literals and pragmas are copied read-only."
	^ self basicNew
		setSelector: aSymbol
			className: aClassName
			numArgs: anArgCount
			numTemps: aTempCount
			maxStack: aDepth
			temps: tempDecls asArray asReadOnlyCopy
			literals: literalValues asArray asReadOnlyCopy
			bytecodes: aByteArray
			primitive: aPrimitiveModelOrNil
			pragmas: pragmaModels asArray asReadOnlyCopy
			sourceStart: aStart
			sourceEnd: anEnd;
		complete
]

{ #category : #initialization }
MethodModel >> setSelector: aSymbol className: aClassName numArgs: anArgCount numTemps: aTempCount maxStack: aDepth temps: tempDecls literals: literalValues bytecodes: aByteArray primitive: aPrimitiveModelOrNil pragmas: pragmaModels sourceStart: aStart sourceEnd: anEnd [
	selector := aSymbol.
	className := aClassName.
	numArgs := anArgCount.
	numTemps := aTempCount.
	maxStack := aDepth.
	temps := tempDecls.
	literals := literalValues.
	bytecodes := aByteArray.
	primitive := aPrimitiveModelOrNil.
	pragmas := pragmaModels.
	sourceStart := aStart.
	sourceEnd := anEnd
]

{ #category : #accessing }
MethodModel >> selector [
	^ selector
]

{ #category : #accessing }
MethodModel >> className [
	"#Foo or #'Foo class'."
	^ className
]

{ #category : #accessing }
MethodModel >> numArgs [
	^ numArgs
]

{ #category : #accessing }
MethodModel >> numTemps [
	^ numTemps
]

{ #category : #accessing }
MethodModel >> maxStack [
	^ maxStack
]

{ #category : #accessing }
MethodModel >> temps [
	"The slot declarations, a read-only Array of TempDecls."
	^ temps
]

{ #category : #accessing }
MethodModel >> literals [
	"The literal frame, a read-only Array."
	^ literals
]

{ #category : #accessing }
MethodModel >> bytecodes [
	^ bytecodes
]

{ #category : #accessing }
MethodModel >> primitive [
	"The PrimitiveModel, or nil."
	^ primitive
]

{ #category : #accessing }
MethodModel >> pragmas [
	"The PragmaModels, a read-only Array."
	^ pragmas
]

{ #category : #accessing }
MethodModel >> sourceStart [
	^ sourceStart
]

{ #category : #accessing }
MethodModel >> sourceEnd [
	^ sourceEnd
]

{ #category : #accessing }
MethodModel >> reference [
	"Class>>selector (CompiledMethod::reference)."
	^ className asString , '>>' , selector asString
]

{ #category : #accessing }
MethodModel >> blocks [
	"The nested blocks, depth first in literal order (CompiledMethod::blocks)."
	^ self class blocksIn: literals
]

{ #category : #assembling }
MethodModel >> privateAssembleIn: aBehavior source: aStringOrNil category: aSymbolOrNil [
	"The CompiledMethod of aBehavior (a class or a metaclass) lowered from me by the runtime
	(ADR-021 B.2, slice WS-B6.2): the eleven header slots and the literal frame — Symbols
	interned, my BindingReferences resolved to the image's binding objects by name (a name bound
	nowhere is CompilationError: undeclared), my BlockModels lowered to CompiledBlocks with their
	CaptureManifests —, re-verified by the Rust verifier first (a rejection is CompilationError
	with the verifier's message), with aStringOrNil as its SOURCE and aSymbolOrNil as its
	CATEGORY; installed nowhere (Behavior >> addSelector:withMethod: installs, §28.3). I must name
	the class I am assembled in. Code modification: refused inside a transaction before effect.
	MethodCompiler compile:in:classified: is the façade. I name instance variables by their numbers:
	whoever compiled me while the class's variables may have changed asks
	privateAssembleIn:source:category:since:."
	^ self privateAssembleIn: aBehavior source: aStringOrNil category: aSymbolOrNil since: nil
]

{ #category : #assembling }
MethodModel >> privateAssembleIn: aBehavior source: aStringOrNil category: aSymbolOrNil since: anEpochOrNil [
	"The same, or nil where the instance variables of any class have changed (§28.3) since
	RuntimeDiagnostics layoutEpoch answered anEpochOrNil: my numbers may be old ones then, and the
	source has to be compiled again. nil takes me as I am."
	<primitive: #compiledMethodAssemble>
	^ CompilationError signal: 'cannot assemble ' , self reference , ' in ' , aBehavior printString
]

{ #category : #printing }
MethodModel >> printOn: aStream [
	"The disassembly of the method and its blocks (mt_bytecode::disassemble_method)."
	| chain |
	aStream nextPutAll: 'method '; nextPutAll: self reference; lf.
	aStream nextPutAll: '  arguments '; print: numArgs; nextPutAll: ' temporaries '; print: numTemps; nextPutAll: ' max-stack '; print: maxStack; lf.
	self class printTemps: temps indent: '  ' on: aStream.
	primitive isNil ifFalse: [ aStream nextPutAll: '  '; print: primitive; lf ].
	pragmas do: [ :each | aStream nextPutAll: '  pragma '; print: each; lf ].
	chain := Array with: temps.
	self class printLiterals: literals indent: '  ' on: aStream.
	self class printCode: bytecodes literals: literals chain: chain indent: '  ' on: aStream.
	self class printBlocksIn: literals chain: chain level: 1 on: aStream
]

{ #category : #printing }
MethodModel class >> blocksIn: literalValues [
	"The BlockModels among the literals, depth first, as an Array (model::collect_blocks)."
	| blocks |
	blocks := OrderedCollection new.
	self collectBlocksIn: literalValues into: blocks.
	^ blocks asArray
]

{ #category : #printing }
MethodModel class >> collectBlocksIn: literalValues into: anOrderedCollection [
	literalValues do: [ :each |
		(each isKindOf: BlockModel) ifTrue: [
			anOrderedCollection add: each.
			self collectBlocksIn: each literals into: anOrderedCollection ] ]
]

{ #category : #printing }
MethodModel class >> printLiteral: anObject on: aStream [
	"A literal as the disassembler prints it (the Display of mt_bytecode::model::Literal):
	'strings' with doubled quotes, #symbols quoted unless plain, $characters (Character space,
	Character tab, Character cr, Character lf and Character value: n for the others that are not
	printable), #( ... ) and #[ ... ] literals, CapturePlan(#a #b) for a capture-plan
	literal, nil, true, false, <block> for a nested BlockModel, and a BindingReference's own form;
	numbers print their value, a ScaledDecimal as its literal (printScaledDecimal:on:)."
	anObject isNil ifTrue: [ ^ aStream nextPutAll: 'nil' ].
	anObject == true ifTrue: [ ^ aStream nextPutAll: 'true' ].
	anObject == false ifTrue: [ ^ aStream nextPutAll: 'false' ].
	anObject isSymbol ifTrue: [ ^ self printSymbol: anObject on: aStream ].
	anObject isString ifTrue: [ ^ anObject printOn: aStream ].
	anObject isCharacter ifTrue: [ ^ self printCharacter: anObject on: aStream ].
	(anObject isNumber and: [ anObject isScaledDecimal ]) ifTrue: [ ^ self printScaledDecimal: anObject on: aStream ].
	anObject isNumber ifTrue: [ ^ anObject printOn: aStream ].
	(anObject isKindOf: BlockModel) ifTrue: [ ^ aStream nextPutAll: '<block>' ].
	(anObject isKindOf: BindingReference) ifTrue: [ ^ anObject printOn: aStream ].
	(anObject isKindOf: ByteArray) ifTrue: [
		aStream nextPutAll: '#['.
		anObject do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
		^ aStream nextPut: $] ].
	anObject isArray ifTrue: [
		aStream nextPutAll: '#('.
		anObject do: [ :each | self printLiteral: each on: aStream ] separatedBy: [ aStream space ].
		^ aStream nextPut: $) ].
	(anObject isKindOf: CapturePlan) ifTrue: [
		"A capture-plan literal (ADR-022 J row 3) as CapturePlan >> printOn: prints the value, its
		names as the disassembler prints Symbols."
		aStream nextPutAll: 'CapturePlan('.
		anObject snapshotting do: [ :each | self printSymbol: each on: aStream ] separatedBy: [ aStream space ].
		^ aStream nextPut: $) ].
	anObject printOn: aStream
]

{ #category : #printing }
MethodModel class >> printScaledDecimal: aScaledDecimal on: aStream [
	"A ScaledDecimal literal as the disassembler prints it (Number::scaled_decimal_text): its value
	with the fewest fraction digits that hold it exactly, then s and its scale — 1.5s2, -3.25s2,
	3s0, 0s2 —, which the lowering reads back to the same value and scale. A value no literal of
	its scale denotes (1s2 / 3, or 1/8 with the scale 2), which methodDisassemble refuses, prints
	its printString."
	| digits |
	digits := (0 to: aScaledDecimal scale)
		detect: [ :each | (10 raisedTo: each) \\ aScaledDecimal denominator = 0 ]
		ifNone: [ ^ aScaledDecimal printOn: aStream ].
	aStream nextPutAll: (aScaledDecimal asFraction printShowingDecimalPlaces: digits).
	aStream nextPut: $s.
	aScaledDecimal scale printOn: aStream base: 10
]

{ #category : #printing }
MethodModel class >> printSymbol: aSymbol on: aStream [
	"#foo for an identifier, keyword or binary selector, #'...' otherwise (model::symbol_is_plain)."
	(self isPlainSymbol: aSymbol)
		ifTrue: [ aStream nextPut: $#; nextPutAll: aSymbol asString ]
		ifFalse: [ aStream nextPut: $#. aSymbol asString printOn: aStream ]
]

{ #category : #printing }
MethodModel class >> isPlainSymbol: aSymbol [
	"Whether the symbol prints without quotes: a non-empty run of binary characters, or a letter
	or _ followed by letters, digits, _ and colons."
	| text first |
	text := aSymbol asString.
	text isEmpty ifTrue: [ ^ false ].
	(text allSatisfy: [ :each | Scanner isBinaryCodePoint: each codePoint ]) ifTrue: [ ^ true ].
	first := text first.
	((Scanner isLetterCodePoint: first codePoint) or: [ first = $_ ]) ifFalse: [ ^ false ].
	^ text allSatisfy: [ :each | (Scanner isLetterCodePoint: each codePoint) or: [ each isDigit or: [ each = $_ or: [ each = $: ] ] ] ]
]

{ #category : #printing }
MethodModel class >> printCharacter: aCharacter on: aStream [
	| codePoint |
	codePoint := aCharacter codePoint.
	codePoint = 32 ifTrue: [ ^ aStream nextPutAll: 'Character space' ].
	codePoint = 9 ifTrue: [ ^ aStream nextPutAll: 'Character tab' ].
	codePoint = 13 ifTrue: [ ^ aStream nextPutAll: 'Character cr' ].
	codePoint = 10 ifTrue: [ ^ aStream nextPutAll: 'Character lf' ].
	(codePoint < 32 or: [ (codePoint between: 127 and: 160) or: [ codePoint = 12 ] ]) ifTrue: [
		^ aStream nextPutAll: 'Character value: '; print: codePoint ].
	aStream nextPut: $$; nextPut: aCharacter
]

{ #category : #printing }
MethodModel class >> printTemps: tempDecls indent: anIndent on: aStream [
	"temps x(argument) t(temporary), or nothing without slots."
	tempDecls isEmpty ifTrue: [ ^ self ].
	aStream nextPutAll: anIndent; nextPutAll: 'temps'.
	tempDecls do: [ :each | aStream space; print: each ].
	aStream lf
]

{ #category : #printing }
MethodModel class >> printLiterals: literalValues indent: anIndent on: aStream [
	aStream nextPutAll: anIndent; nextPutAll: 'literals'; lf.
	literalValues doWithIndex: [ :each :index |
		aStream nextPutAll: anIndent; nextPutAll: '  '; print: index - 1; space.
		self printLiteral: each on: aStream.
		aStream lf ]
]

{ #category : #printing }
MethodModel class >> printCode: aByteArray literals: literalValues chain: tempChain indent: anIndent on: aStream [
	"The code section: pc right-aligned in five columns, the instruction padded to 36 columns
	and the annotation naming the temporary, literal, selector or jump target where it helps."
	aStream nextPutAll: anIndent; nextPutAll: 'code'; lf.
	Bytecodes instructionsOf: aByteArray do: [ :pc :decoded |
		aStream nextPutAll: anIndent; nextPutAll: '  '; nextPutAll: (self padLeft: pc printString to: 5); space.
		(decoded at: 1) == #error
			ifTrue: [ aStream nextPut: $<; nextPutAll: (decoded at: 2); nextPut: $> ]
			ifFalse: [
				| text annotation |
				text := self instructionText: decoded.
				annotation := self annotationFor: decoded literals: literalValues chain: tempChain.
				annotation isNil
					ifTrue: [ aStream nextPutAll: text ]
					ifFalse: [ aStream nextPutAll: (self padRight: text to: 36); nextPutAll: '; '; nextPutAll: annotation ] ].
		aStream lf ]
]

{ #category : #printing }
MethodModel class >> instructionText: decoded [
	"mnemonic, then its operands (Instruction's Display)."
	| mnemonic count |
	mnemonic := decoded at: 1.
	count := Bytecodes operandCountOf: mnemonic.
	count = 0 ifTrue: [ ^ mnemonic asString ].
	count = 1 ifTrue: [ ^ mnemonic asString , ' ' , (decoded at: 2) printString ].
	^ mnemonic asString , ' ' , (decoded at: 2) printString , ' ' , (decoded at: 3) printString
]

{ #category : #printing }
MethodModel class >> annotationFor: decoded literals: literalValues chain: tempChain [
	"The disassembler's annotation of one instruction, or nil (disassembler::annotate)."
	| mnemonic a |
	mnemonic := decoded at: 1.
	a := decoded at: 2.
	(mnemonic == #pushTemporary or: [ mnemonic == #storeTemporary or: [ mnemonic == #popStoreTemporary or: [ mnemonic == #popBindTemporary ] ] ])
		ifTrue: [ ^ self tempNameIn: tempChain level: 0 index: a ].
	(mnemonic == #pushOuterTemporary or: [ mnemonic == #storeOuterTemporary or: [ mnemonic == #popStoreOuterTemporary ] ])
		ifTrue: [ ^ self tempNameIn: tempChain level: a index: (decoded at: 3) ].
	(mnemonic == #pushLiteral or: [ mnemonic == #pushGlobal or: [ mnemonic == #storeGlobal or: [ mnemonic == #popStoreGlobal ] ] ])
		ifTrue: [ ^ self literalTextIn: literalValues at: a ].
	(mnemonic == #send or: [ mnemonic == #superSend ]) ifTrue: [ ^ self literalTextIn: literalValues at: a ].
	mnemonic == #sendSpecial ifTrue: [ ^ '#' , (Bytecodes specialSelectors at: a + 1) asString ].
	mnemonic == #createBlock ifTrue: [ ^ 'block ' , a printString ].
	(mnemonic == #jump or: [ mnemonic == #jumpIfTrue or: [ mnemonic == #jumpIfFalse or: [ mnemonic == #jumpBackward ] ] ]) ifTrue: [
		| target |
		target := Bytecodes jumpTargetOf: mnemonic distance: a next: (decoded at: 4).
		^ target isNil ifTrue: [ nil ] ifFalse: [ '-> ' , target printString ] ].
	^ nil
]

{ #category : #printing }
MethodModel class >> tempNameIn: tempChain level: aLevel index: anIndex [
	"The name of the slot anIndex of the scope aLevel levels out along the chain of temps
	Arrays (the method's first, the innermost block's last), or nil."
	| scope temps |
	scope := tempChain size - aLevel.
	scope < 1 ifTrue: [ ^ nil ].
	temps := tempChain at: scope.
	anIndex >= temps size ifTrue: [ ^ nil ].
	^ (temps at: anIndex + 1) name asString
]

{ #category : #printing }
MethodModel class >> literalTextIn: literalValues at: anIndex [
	anIndex >= literalValues size ifTrue: [ ^ nil ].
	^ [ :builder | self printLiteral: (literalValues at: anIndex + 1) on: builder. builder contents ] value: StringBuilder new
]

{ #category : #testing }
MethodModel class >> isPlainName: aString [
	"Whether the disassembly can write the name as it is, without quotes (disassembler::is_plain_name):
	it is not empty and has neither white space, a control character nor one of ( ) ; ' < >."
	^ aString notEmpty and: [
		aString asString allSatisfy: [ :each | | code |
			code := each codePoint.
			(code <= 32 or: [ (code between: 127 and: 160) or: [ ('();''<>' includes: each) or: [
				(code between: 8192 and: 8202) or: [ #(5760 8232 8233 8239 8287 12288) includes: code ] ] ] ]) not ] ]
]

{ #category : #printing }
MethodModel class >> indentation: aLevel [
	"What stands before a line (disassembler::indentation): two spaces for each level up to 40; a deeper
	line has the spaces of level 40 and then its own level, as in '[41] '. So the text does not grow with
	the square of the depth, and still says of every line how deep it is."
	| spaces |
	spaces := self spaces: (aLevel min: 40) * 2.
	^ aLevel <= 40 ifTrue: [ spaces ] ifFalse: [ spaces , '[' , aLevel printString , '] ' ]
]

{ #category : #printing }
MethodModel class >> printBlocksIn: literalValues chain: tempChain level: aLevel on: aStream [
	"Every block literal of a frame, in literal order, with its own blocks after it."
	literalValues doWithIndex: [ :each :index |
		(each isKindOf: BlockModel) ifTrue: [ self printBlock: each index: index - 1 chain: tempChain level: aLevel on: aStream ] ]
]

{ #category : #printing }
MethodModel class >> printBlock: aBlockModel index: anIndex chain: tempChain level: aLevel on: aStream [
	"block i depth d, the header counts with nlr, the temps, the manifest, the literals, the code
	and the nested blocks (disassembler::write_block). The first line is at aLevel, the others one deeper."
	| inner nestedChain |
	aStream nextPutAll: (self indentation: aLevel); nextPutAll: 'block '; print: anIndex; nextPutAll: ' depth '; print: aBlockModel homeDepth; lf.
	inner := self indentation: aLevel + 1.
	aStream nextPutAll: inner; nextPutAll: 'arguments '; print: aBlockModel numArgs; nextPutAll: ' temporaries '; print: aBlockModel numTemps; nextPutAll: ' max-stack '; print: aBlockModel maxStack; nextPutAll: ' nlr '; print: aBlockModel hasNonLocalReturn; lf.
	self printTemps: aBlockModel temps indent: inner on: aStream.
	aStream nextPutAll: inner; nextPutAll: 'manifest'; print: aBlockModel manifest; lf.
	nestedChain := tempChain copyWith: aBlockModel temps.
	self printLiterals: aBlockModel literals indent: inner on: aStream.
	self printCode: aBlockModel bytecodes literals: aBlockModel literals chain: nestedChain indent: inner on: aStream.
	self printBlocksIn: aBlockModel literals chain: nestedChain level: aLevel + 1 on: aStream
]

{ #category : #printing }
MethodModel class >> padLeft: aString to: aWidth [
	^ aString size >= aWidth
		ifTrue: [ aString ]
		ifFalse: [ (self spaces: aWidth - aString size) , aString ]
]

{ #category : #printing }
MethodModel class >> padRight: aString to: aWidth [
	^ aString size >= aWidth
		ifTrue: [ aString ]
		ifFalse: [ aString , (self spaces: aWidth - aString size) ]
]

{ #category : #printing }
MethodModel class >> spaces: anInteger [
	^ [ :builder | builder nextPutAll: ' ' times: anInteger. builder contents ] value: StringBuilder new
]
