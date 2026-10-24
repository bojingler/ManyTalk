"I run the bootstrap fixpoint (ADR-021 B.4, B.5; D2): every method of a package whose sourceCode is
not nil is recompiled in the image (MethodCompiler modelFor:in:policy: under the package's
temporaries policy) and the model compared with the installed method, in B.4's order and stopping
at the first difference per method — the header (numArgs, numTemps, maxStack, the primitive name;
the model carries no category, the assembly gives it), the bytecodes byte for byte, the temps'
kinds and names slot by slot, the literal frame entry by entry (SmallIntegers, LargeIntegers,
Characters and Booleans by =, Floats by IEEE bit pattern with the sign of zero, Strings, Symbols
and ByteArrays by =, read-only literal Arrays structurally and recursively, the image's binding
objects by name and declaring class — by identity once WS-A11.1's bindingAt: exists —,
CompiledBlocks recursively with their headers, temps, literals and manifests: every entry's name,
level and index, referencesSelf, hasNonLocalReturn, the home descriptor and the count of nested
dependencies) and the pragmas structurally. Also compared: the verifier's verdict (modelFor:
fails when the in-image BytecodeVerifier rejects what the Rust verifier accepted at the build)
and the boundary warnings (BoundaryRules finds none over the corpus, as the build finds none;
a warning counts as a difference).

fixpointReportFor: aPackageName answers the report (B.4): one line per difference —
`Class>>selector: <what>: image <x>, recompiled <y>` — followed by both disassemblies (the
installed method's disassembly, the model's printString), and the summary `fixpoint: N methods, M
blocks, D differences`. The per-package form of slice WS-B6.2 compiles serially; slice WS-B6.3 adds
the whole-corpus form over parallelCollect: (B.5), the headers leg and the forms. manytalk verify
<corpus> <image> --fixpoint --package P runs fixpointReportFor: in a process and exits 1 on a
difference."
Class {
	#name : #Recompiler,
	#superclass : #IdentityObject,
	#instVars : [ 'package', 'policy', 'table', 'lines', 'methods', 'blocks', 'differences', 'warnings' ],
	#category : 'Kernel-Compiler'
}

{ #category : #reporting }
Recompiler class >> fixpointReportFor: aPackageName [
	"The fixpoint report over every class of the package (B.4), as a String."
	^ (self forPackage: aPackageName) report
]

{ #category : #'instance creation' }
Recompiler class >> forPackage: aPackageName [
	"A recompiler under the package's temporaries policy that has compared nothing yet:
	recompilePackage walks the package, recompile:in:source: compares one method with the model
	of a source (the same or another: a planted difference), reportText reports."
	^ self new setPackage: aPackageName
]

{ #category : #reporting }
Recompiler class >> classesOf: aPackageName [
	"The classes of the image loaded from the package, in name order."
	^ (Smalltalk allClasses select: [ :each | each package == aPackageName asSymbol ]) asArray
		sorted: [ :a :b | a name asString <= b name asString ]
]

{ #category : #comparing }
Recompiler class >> compare: aCompiledMethod with: aMethodModel [
	"The first difference between an installed method and a model in B.4's order, as
	`<what>: image <x>, recompiled <y>`, or nil when they agree."
	^ self new compareMethod: aCompiledMethod with: aMethodModel
]

{ #category : #initialization }
Recompiler >> setPackage: aPackageName [
	package := aPackageName asSymbol.
	policy := ScopeAnalyser temporariesPolicyOfPackage: package.
	lines := OrderedCollection new.
	methods := 0.
	blocks := 0.
	differences := 0.
	warnings := 0.
	table := BoundaryRules tableFromImage
]

{ #category : #accessing }
Recompiler >> methods [
	^ methods
]

{ #category : #accessing }
Recompiler >> blocks [
	^ blocks
]

{ #category : #accessing }
Recompiler >> differences [
	^ differences
]

{ #category : #accessing }
Recompiler >> policy [
	^ policy
]

{ #category : #reporting }
Recompiler >> report [
	"Recompile every method of the package and answer the report."
	self recompilePackage.
	^ self reportText
]

{ #category : #recompiling }
Recompiler >> recompilePackage [
	"Every method with a source of every class of the package, instance side then class side,
	the classes and the selectors in name order."
	| classes |
	classes := self class classesOf: package.
	classes isEmpty ifTrue: [ lines add: 'no class of the image belongs to the package ' , package asString ].
	classes do: [ :each |
		self recompileBehavior: each.
		self recompileBehavior: each class ]
]

{ #category : #reporting }
Recompiler >> reportText [
	"The lines so far — each difference with both disassemblies — and the summary, every line
	terminated."
	^ [ :builder |
		lines do: [ :each | builder nextPutAll: each; lf ].
		builder nextPutAll: self summary; lf.
		builder contents ] value: StringBuilder new
]

{ #category : #reporting }
Recompiler >> summary [
	^ 'fixpoint: ' , methods printString , ' methods, ' , blocks printString , ' blocks, ' , differences printString , ' differences'
		, (warnings = 0 ifTrue: [ '' ] ifFalse: [ ' (' , warnings printString , ' boundary warnings among them)' ])
]

{ #category : #recompiling }
Recompiler >> recompileBehavior: aBehavior [
	| dictionary |
	dictionary := aBehavior methodDictionary.
	(dictionary keys asArray sorted: [ :a :b | a asString <= b asString ]) do: [ :selector |
		| method |
		method := dictionary at: selector.
		method sourceCode ifNotNil: [ :source | self recompile: method in: aBehavior source: source ] ]
]

{ #category : #recompiling }
Recompiler >> recompile: aCompiledMethod in: aBehavior source: aString [
	| prefix nodeAndModel model difference |
	methods := methods + 1.
	prefix := aBehavior name asString , '>>' , aCompiledMethod selector asString , ': '.
	nodeAndModel := [ MethodCompiler nodeAndModelFor: aString in: aBehavior policy: policy ] on: CompileError do: [ :error |
		self difference: prefix , 'compile error: image compiled, recompiled ' , error messageText disassemblies: (Array with: aCompiledMethod disassembly).
		^ self ].
	model := nodeAndModel at: 2.
	blocks := blocks + model blocks size.
	difference := self compareMethod: aCompiledMethod with: model.
	difference isNil ifFalse: [
		self difference: prefix , difference disassemblies: (Array with: aCompiledMethod disassembly with: model printString) ].
	(BoundaryRules warningsOf: (nodeAndModel at: 1) model: model scope: (ScopeAnalyser for: aBehavior) table: table) do: [ :warning |
		warnings := warnings + 1.
		self difference: prefix , 'boundary warning: image none, recompiled ' , (warning textIn: aString) disassemblies: #() ]
]

{ #category : #recompiling }
Recompiler >> difference: aLine disassemblies: texts [
	differences := differences + 1.
	lines add: aLine.
	texts do: [ :each | lines add: each ]
]

{ #category : #comparing }
Recompiler >> describe: anObject [
	^ anObject printString
]

{ #category : #comparing }
Recompiler >> differenceOf: aWhat image: imageValue recompiled: modelValue [
	^ aWhat , ': image ' , (self describe: imageValue) , ', recompiled ' , (self describe: modelValue)
]

{ #category : #comparing }
Recompiler >> compareMethod: aCompiledMethod with: aMethodModel [
	"B.4's order: header, bytecodes, temps, literals, pragmas; nil when equal."
	| header primitiveName |
	header := aCompiledMethod header.
	(header at: 1) = aMethodModel numArgs ifFalse: [ ^ self differenceOf: 'numArgs' image: (header at: 1) recompiled: aMethodModel numArgs ].
	(header at: 2) = aMethodModel numTemps ifFalse: [ ^ self differenceOf: 'numTemps' image: (header at: 2) recompiled: aMethodModel numTemps ].
	(header at: 3) = aMethodModel maxStack ifFalse: [ ^ self differenceOf: 'maxStack' image: (header at: 3) recompiled: aMethodModel maxStack ].
	primitiveName := aMethodModel primitive isNil ifTrue: [ nil ] ifFalse: [ aMethodModel primitive name ].
	(header at: 4) == primitiveName ifFalse: [ ^ self differenceOf: 'primitive' image: (header at: 4) recompiled: primitiveName ].
	(self compareCode: aCompiledMethod with: aMethodModel prefix: '') ifNotNil: [ :difference | ^ difference ].
	^ self comparePragmas: aCompiledMethod pragmas with: aMethodModel pragmas
]

{ #category : #comparing }
Recompiler >> compareCode: aCompiledCode with: aModel prefix: aPrefix [
	"Bytecodes, temps and literals of a method or block; nil when equal."
	| imageTemps modelTemps imageLiterals modelLiterals |
	aCompiledCode bytecodes = aModel bytecodes ifFalse: [ ^ self differenceOf: aPrefix , 'bytecodes' image: aCompiledCode bytecodes recompiled: aModel bytecodes ].
	imageTemps := aCompiledCode temps.
	modelTemps := aModel temps.
	imageTemps size = modelTemps size ifFalse: [ ^ self differenceOf: aPrefix , 'temps' image: imageTemps size recompiled: modelTemps size ].
	imageTemps doWithIndex: [ :pair :index |
		| decl |
		decl := modelTemps at: index.
		(pair at: 2) == decl kind ifFalse: [ ^ self differenceOf: aPrefix , 'temp ' , (index - 1) printString , ' kind' image: (pair at: 2) recompiled: decl kind ].
		(pair at: 1) == decl name ifFalse: [ ^ self differenceOf: aPrefix , 'temp ' , (index - 1) printString , ' name' image: (pair at: 1) recompiled: decl name ] ].
	imageLiterals := aCompiledCode literals.
	modelLiterals := aModel literals.
	imageLiterals size = modelLiterals size ifFalse: [ ^ self differenceOf: aPrefix , 'literals' image: imageLiterals size recompiled: modelLiterals size ].
	imageLiterals doWithIndex: [ :literal :index |
		(self compareLiteral: literal with: (modelLiterals at: index) prefix: aPrefix , 'literal ' , (index - 1) printString) ifNotNil: [ :difference | ^ difference ] ].
	^ nil
]

{ #category : #comparing }
Recompiler >> compareLiteral: imageLiteral with: modelLiteral prefix: aPrefix [
	"One literal frame entry, B.4's equalities; nil when equal."
	(modelLiteral isKindOf: BlockModel) ifTrue: [
		(imageLiteral isKindOf: CompiledBlock) ifFalse: [ ^ self differenceOf: aPrefix image: imageLiteral recompiled: modelLiteral ].
		^ self compareBlock: imageLiteral with: modelLiteral prefix: aPrefix , ' block ' ].
	(modelLiteral isKindOf: BindingReference) ifTrue: [
		^ (self isBinding: imageLiteral of: modelLiteral) ifTrue: [ nil ] ifFalse: [ self differenceOf: aPrefix image: imageLiteral recompiled: modelLiteral ] ].
	^ (self literal: imageLiteral equals: modelLiteral) ifTrue: [ nil ] ifFalse: [ self differenceOf: aPrefix image: imageLiteral recompiled: modelLiteral ]
]

{ #category : #comparing }
Recompiler >> literal: imageLiteral equals: modelLiteral [
	"B.4's equalities for a plain literal: numbers by value (Floats by IEEE bit pattern with the
	sign of zero), Characters, Booleans and nil by identity, Strings, Symbols and ByteArrays by =,
	read-only Arrays structurally and recursively."
	modelLiteral isNil ifTrue: [ ^ imageLiteral isNil ].
	(modelLiteral == true or: [ modelLiteral == false ]) ifTrue: [ ^ imageLiteral == modelLiteral ].
	(modelLiteral isNumber and: [ modelLiteral isFloat ]) ifTrue: [
		^ (imageLiteral isNumber and: [ imageLiteral isFloat ])
			and: [ (imageLiteral ieeeEquals: modelLiteral) and: [ imageLiteral isNegativeZero = modelLiteral isNegativeZero ] ] ].
	modelLiteral isInteger ifTrue: [ ^ imageLiteral isInteger and: [ imageLiteral = modelLiteral ] ].
	modelLiteral isCharacter ifTrue: [ ^ imageLiteral == modelLiteral ].
	modelLiteral isSymbol ifTrue: [ ^ imageLiteral isSymbol and: [ imageLiteral == modelLiteral ] ].
	modelLiteral isString ifTrue: [ ^ imageLiteral isString and: [ imageLiteral isSymbol not and: [ imageLiteral = modelLiteral ] ] ].
	(modelLiteral isKindOf: ByteArray) ifTrue: [ ^ (imageLiteral isKindOf: ByteArray) and: [ imageLiteral = modelLiteral ] ].
	modelLiteral isArray ifTrue: [
		(imageLiteral isArray and: [ imageLiteral isReadOnly and: [ imageLiteral size = modelLiteral size ] ]) ifFalse: [ ^ false ].
		imageLiteral doWithIndex: [ :each :index | (self literal: each equals: (modelLiteral at: index)) ifFalse: [ ^ false ] ].
		^ true ].
	^ imageLiteral = modelLiteral
]

{ #category : #comparing }
Recompiler >> isBinding: imageLiteral of: aBindingReference [
	"Whether the image's literal is the binding object the reference names: the binding's KEY
	is the name and, for a global, the binding is Smalltalk's, for a class variable one the
	declaring class declares — compared by identity through bindingAt: once WS-A11.1 provides it."
	| name |
	name := aBindingReference name.
	(imageLiteral isArray and: [ imageLiteral size = 3 and: [ (imageLiteral at: 1) == name ] ]) ifFalse: [ ^ false ].
	aBindingReference isGlobal ifTrue: [
		(Smalltalk respondsTo: #bindingAt:) ifTrue: [ ^ (Smalltalk bindingAt: name) == imageLiteral ].
		^ Smalltalk includesKey: name ].
	^ (Smalltalk at: aBindingReference className ifAbsent: [ nil ])
		ifNil: [ false ]
		ifNotNil: [ :declaring |
			(declaring respondsTo: #classVariableBindingAt:)
				ifTrue: [ (declaring classVariableBindingAt: name) == imageLiteral ]
				ifFalse: [ declaring classVariableNames anySatisfy: [ :each | each asSymbol == name ] ] ]
]

{ #category : #comparing }
Recompiler >> compareBlock: aCompiledBlock with: aBlockModel prefix: aPrefix [
	"A nested block: header, code and manifest (B.4); nil when equal."
	| header manifest model nested |
	header := aCompiledBlock header.
	(header at: 1) = aBlockModel numArgs ifFalse: [ ^ self differenceOf: aPrefix , 'numArgs' image: (header at: 1) recompiled: aBlockModel numArgs ].
	(header at: 2) = aBlockModel numTemps ifFalse: [ ^ self differenceOf: aPrefix , 'numTemps' image: (header at: 2) recompiled: aBlockModel numTemps ].
	(header at: 3) = aBlockModel maxStack ifFalse: [ ^ self differenceOf: aPrefix , 'maxStack' image: (header at: 3) recompiled: aBlockModel maxStack ].
	(header at: 4) = aBlockModel homeDepth ifFalse: [ ^ self differenceOf: aPrefix , 'homeDepth' image: (header at: 4) recompiled: aBlockModel homeDepth ].
	(header at: 5) = aBlockModel hasNonLocalReturn ifFalse: [ ^ self differenceOf: aPrefix , 'hasNonLocalReturn' image: (header at: 5) recompiled: aBlockModel hasNonLocalReturn ].
	(self compareCode: aCompiledBlock with: aBlockModel prefix: aPrefix) ifNotNil: [ :difference | ^ difference ].
	manifest := aCompiledBlock captureManifest.
	model := aBlockModel manifest.
	manifest immutableBindings = model immutableBindings ifFalse: [ ^ self differenceOf: aPrefix , 'manifest immutable bindings' image: manifest immutableBindings recompiled: model immutableBindings ].
	manifest mutableCells = model mutableCells ifFalse: [ ^ self differenceOf: aPrefix , 'manifest mutable cells' image: manifest mutableCells recompiled: model mutableCells ].
	manifest referencesSelf = model referencesSelf ifFalse: [ ^ self differenceOf: aPrefix , 'manifest referencesSelf' image: manifest referencesSelf recompiled: model referencesSelf ].
	manifest hasNonLocalReturn = model hasNonLocalReturn ifFalse: [ ^ self differenceOf: aPrefix , 'manifest hasNonLocalReturn' image: manifest hasNonLocalReturn recompiled: model hasNonLocalReturn ].
	manifest homeDescriptor = (Array with: model homeClassName with: model homeSelector with: model homeDepth with: model hasNonLocalReturn)
		ifFalse: [ ^ self differenceOf: aPrefix , 'manifest home descriptor' image: manifest homeDescriptor recompiled: (Array with: model homeClassName with: model homeSelector with: model homeDepth with: model hasNonLocalReturn) ].
	nested := aBlockModel literals count: [ :each | each isKindOf: BlockModel ].
	manifest nestedDependencies size = nested ifFalse: [ ^ self differenceOf: aPrefix , 'manifest nested dependencies' image: manifest nestedDependencies size recompiled: nested ].
	^ nil
]

{ #category : #comparing }
Recompiler >> comparePragmas: imagePragmas with: modelPragmas [
	"The pragmas: selector and argument array, structurally; nil when equal."
	imagePragmas size = modelPragmas size ifFalse: [ ^ self differenceOf: 'pragmas' image: imagePragmas size recompiled: modelPragmas size ].
	imagePragmas doWithIndex: [ :association :index |
		| pragma |
		pragma := modelPragmas at: index.
		association key == pragma selector ifFalse: [ ^ self differenceOf: 'pragma ' , (index - 1) printString image: association key recompiled: pragma selector ].
		(self literal: association value equals: pragma arguments) ifFalse: [ ^ self differenceOf: 'pragma ' , (index - 1) printString , ' arguments' image: association value recompiled: pragma arguments ] ].
	^ nil
]
