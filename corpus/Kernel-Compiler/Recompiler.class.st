"I run the bootstrap fixpoint (ADR-021 B.4, B.5; D2): every method of the image whose sourceCode is
not nil is recompiled in the image (MethodCompiler under its class's package's temporaries policy)
and the model compared with the installed method, in B.4's order and stopping at the first
difference per method — the header (numArgs, numTemps, maxStack, the primitive name;
the model carries no category, the assembly gives it), the bytecodes byte for byte, the temps'
kinds and names slot by slot, the literal frame entry by entry (SmallIntegers, LargeIntegers,
Characters and Booleans by =, Floats by IEEE bit pattern with the sign of zero, ScaledDecimals by
representation identity (==: the class, the value and the scale; slice WS-L1a2), Strings, Symbols
and ByteArrays by = — Strings and ByteArrays with their format kind, the ASCII kind of ADR-021
E.4 b that both compilers' completions give literals of ASCII bytes (sameKind:as:, slice
WS-A11.3) —, LiteralArrays structurally and recursively, the CapturePlans of literal
under: plans field by field (ADR-022 J row 3; slice WS-B8.1), the image's binding
objects by name and declaring class — by identity once WS-A11.1's bindingAt: exists —,
CompiledBlocks recursively with their headers, temps, literals and manifests: every entry's name,
level and index, referencesSelf, hasNonLocalReturn, the home descriptor and the count of nested
dependencies) and the pragmas structurally. Also compared: the verifier's verdict (modelFor:
fails when the in-image BytecodeVerifier rejects what the Rust verifier accepted at the build)
and the boundary warnings (BoundaryRules finds none over the corpus, as the build finds none;
a warning counts as a difference).

The compile runs in parallel (B.5; slice WS-B6.3): the methods of one package are the
{ class. selector. source } triples — read-only Arrays of shareable values — of one plain
parallelCollect:, whose callbacks (compiled:policy:table:, a class-side method, so the block
captures the class, the policy Symbol and the boundary table's shareable form, nothing owned)
parse, compile, verify and check each source and answer values — { the MethodModel. the boundary
warnings' texts }, or the CompileError's text when the in-image compiler refuses the source, a
difference —; they lend nothing and allocate under their default leases. The invoker then compares
the answers with the installed methods serially, in B.4's order: the classes by name, the instance
side before the class side, the selectors by name.

fixpointReport answers the whole corpus's report (manytalk verify <corpus> <image> --fixpoint): every
class of the image, package by package — the packages of Smalltalk packages in load order, then
any package the image has no record of by name, then the classes of no package —, one
parallelCollect: per package under that package's policy. fixpointReportFor: aPackageName answers
one package's (--fixpoint --package P), the classes whose package is P under P's policy. The
report (B.4): one line per difference — `Class>>selector: <what>: image <x>, recompiled <y>` —
followed by both disassemblies (the installed method's disassembly, the model's printString), and
the summary `fixpoint: N methods, M blocks, D differences`; manytalk verify runs it in a process and
exits 1 on a difference. recompile:in:source: compares one installed method with the model of a
source (the same or another: a planted difference). The headers leg of B.4 is
Kernel-Compiler-Tests' CorpusParseTest >> testEveryClassHeaderReadsBack. Built by slices WS-B6.2
(the per-package form, serially) and WS-B6.3 (the whole corpus over parallelCollect:)."
Class {
	#name : #Recompiler,
	#superclass : #IdentityObject,
	#instVars : [ 'package', 'policy', 'sharedTable', 'lines', 'methods', 'blocks', 'differences', 'warnings' ],
	#category : 'Kernel-Compiler'
}

{ #category : #reporting }
Recompiler class >> fixpointReport [
	"The fixpoint report over every class of the image (B.4, B.5), as a String."
	^ self forImage report
]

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

{ #category : #'instance creation' }
Recompiler class >> forImage [
	"A recompiler over every class of the image that has compared nothing yet: recompileImage
	walks the packages, each under its own policy."
	^ self new setPackage: nil
]

{ #category : #recompiling }
Recompiler class >> compiledAll: triples policy: aSymbol table: aSharedTable [
	"The parallel compile of B.5: one plain parallelCollect: over the { class. selector. source }
	triples, each callback answering the value compiled:policy:table: makes of its triple, in input
	order. The block captures the receiver — this class, shared — and the two arguments, values;
	it takes no plan (ADR-013: nothing beyond the immutable bindings crosses)."
	^ triples parallelCollect: [ :triple | self compiled: triple policy: aSymbol table: aSharedTable ]
]

{ #category : #recompiling }
Recompiler class >> compiled: aTriple policy: aSymbol table: aSharedTable [
	"One callback of the parallel compile (B.5): the source of aTriple — { behavior. selector.
	source } — parsed, compiled and verified in the image under the temporaries policy aSymbol, and
	its boundary warnings checked against the shareable table (BoundaryRules shareableTable:),
	answered as values: { the MethodModel. the warnings' texts } as a read-only Array, or the
	CompileError's text when the in-image compiler refuses the source. Reads the class and the
	image's metadata, installs nothing."
	| behavior source nodeAndModel warnings |
	behavior := aTriple at: 1.
	source := aTriple at: 3.
	nodeAndModel := [ MethodCompiler nodeAndModelFor: source in: behavior policy: aSymbol ]
		on: CompileError do: [ :error | ^ error messageText ].
	warnings := BoundaryWarning
		textsOf: (BoundaryRules warningsOf: (nodeAndModel at: 1) model: (nodeAndModel at: 2) scope: (ScopeAnalyser for: behavior) table: aSharedTable)
		in: source.
	^ (Array with: (nodeAndModel at: 2) with: warnings asArray asReadOnlyCopy) asReadOnlyCopy
]

{ #category : #reporting }
Recompiler class >> packageGroupsOfImage [
	"The classes of the image grouped by package, each group { package name or nil. its classes in
	name order }: the packages of Smalltalk packages in load order, then the packages the image has
	no record of in name order, then the classes of no package (defined at run time). The classes
	are those of Smalltalk allClasses, which is Object withAllSubclasses sorted by name: they are
	taken in Object withAllSubclasses' order and every group is sorted by name (sortedByName:, a
	stable sort, which puts classes of one name in that order as allClasses' stable sort did), so
	the groups are the ones allClasses' order gave, without sorting every class first (slice
	WS-C9.1: under restricted Level 0 an attempt of this method computed that sort and threw it
	away at its first guard; RecompilerTest compares the groups with allClasses' grouping)."
	| byPackage unpackaged groups unrecorded |
	byPackage := Dictionary new.
	unpackaged := OrderedCollection new.
	(Behavior withAllSubclassesOf: Object) do: [ :each |
		(Behavior packageOf: each) isNil
			ifTrue: [ unpackaged add: each ]
			ifFalse: [ (byPackage at: (Behavior packageOf: each) ifAbsentPut: [ OrderedCollection new ]) add: each ] ].
	groups := OrderedCollection new.
	Smalltalk packages do: [ :record |
		(byPackage includesKey: record name) ifTrue: [
			groups add: (Array with: record name with: (self sortedByName: (byPackage removeKey: record name))) ] ].
	unrecorded := byPackage keys asArray sorted: [ :a :b | a asString <= b asString ].
	unrecorded do: [ :name | groups add: (Array with: name with: (self sortedByName: (byPackage at: name))) ].
	unpackaged isEmpty ifFalse: [ groups add: (Array with: nil with: (self sortedByName: unpackaged)) ].
	^ groups asArray
]

{ #category : #reporting }
Recompiler class >> sortedByName: classes [
	^ classes asArray sorted: [ :a :b | (Behavior nameOf: a) asString <= (Behavior nameOf: b) asString ]
]

{ #category : #reporting }
Recompiler class >> classesOf: aPackageName [
	"The classes of the image loaded from the package, in name order: Smalltalk allClasses'
	classes of the package, selected from Object withAllSubclasses — allClasses' classes in
	another order — and sorted by name (sortedByName:, stable), as allClasses' order sorted them,
	without sorting every class first (slice WS-C9.1)."
	^ self sortedByName: ((Behavior withAllSubclassesOf: Object) select: [ :each | (Behavior packageOf: each) == aPackageName asSymbol ])
]

{ #category : #comparing }
Recompiler class >> compare: aCompiledMethod with: aMethodModel [
	"The first difference between an installed method and a model in B.4's order, as
	`<what>: image <x>, recompiled <y>`, or nil when they agree."
	^ self new compareMethod: aCompiledMethod with: aMethodModel
]

{ #category : #initialization }
Recompiler >> setPackage: aPackageNameOrNil [
	"nil: the whole image, each package under its own policy."
	package := aPackageNameOrNil isNil ifTrue: [ nil ] ifFalse: [ aPackageNameOrNil asSymbol ].
	policy := ScopeAnalyser temporariesPolicyOfPackage: package.
	lines := OrderedCollection new.
	methods := 0.
	blocks := 0.
	differences := 0.
	warnings := 0.
	"The image's boundary operations, once per recompiler, in the form the callbacks capture."
	sharedTable := BoundaryRules shareableTable: BoundaryRules tableFromImage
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
	"Recompile every method of the package — of the image for a recompiler forImage — and answer
	the report."
	package isNil
		ifTrue: [ self recompileImage ]
		ifFalse: [ self recompilePackage ].
	^ self reportText
]

{ #category : #recompiling }
Recompiler >> recompilePackage [
	"Every method with a source of every class of the package, instance side then class side,
	the classes and the selectors in name order, compiled by one parallelCollect: (B.5)."
	| classes |
	classes := self class classesOf: package.
	classes isEmpty ifTrue: [ lines add: 'no class of the image belongs to the package ' , package asString ].
	self recompileClasses: classes policy: policy
]

{ #category : #recompiling }
Recompiler >> recompileImage [
	"Every method with a source of every class of the image, package by package
	(packageGroupsOfImage), each package's methods compiled by one parallelCollect: under the
	package's temporaries policy (B.4's scope, B.5)."
	self class packageGroupsOfImage do: [ :group |
		self recompileClasses: (group at: 2) policy: (ScopeAnalyser temporariesPolicyOfPackage: (group at: 1)) ]
]

{ #category : #recompiling }
Recompiler >> recompileClasses: classes policy: aSymbol [
	"The methods with a source of the classes — each class's instance side, then its class side,
	the selectors in name order — compiled in parallel by the callbacks of one plain
	parallelCollect: under the temporaries policy aSymbol (B.5), then compared with the installed
	methods serially in that order (B.4)."
	| installed triples results |
	installed := OrderedCollection new.
	classes do: [ :each |
		self methodsOf: each into: installed.
		self methodsOf: each class into: installed ].
	triples := (installed collect: [ :each | (Array with: (each at: 1) with: (each at: 2) selector with: (each at: 3)) asReadOnlyCopy ]) asArray.
	results := self class compiledAll: triples policy: aSymbol table: sharedTable.
	installed doWithIndex: [ :each :index |
		self compare: (each at: 2) in: (each at: 1) source: (each at: 3) result: (results at: index) ]
]

{ #category : #recompiling }
Recompiler >> methodsOf: aBehavior into: aCollection [
	"Add { aBehavior. the method. its source } for every method of aBehavior that has a source,
	the selectors in name order."
	| dictionary |
	dictionary := Behavior methodDictionaryOf: aBehavior.
	(dictionary keys asArray sorted: [ :a :b | a asString <= b asString ]) do: [ :selector |
		| method |
		method := dictionary at: selector.
		method sourceCode ifNotNil: [ :source | aCollection add: (Array with: aBehavior with: method with: source) ] ]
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
	"Every method with a source of one class or metaclass, in selector order, serially."
	| installed |
	installed := OrderedCollection new.
	self methodsOf: aBehavior into: installed.
	installed do: [ :each | self recompile: (each at: 2) in: aBehavior source: (each at: 3) ]
]

{ #category : #recompiling }
Recompiler >> recompile: aCompiledMethod in: aBehavior source: aString [
	"Compare one installed method with the model of aString compiled in aBehavior under the
	recompiler's policy — the method's own source, or another (a planted difference) —, serially
	through the callback's own compile."
	self
		compare: aCompiledMethod
		in: aBehavior
		source: aString
		result: (self class compiled: (Array with: aBehavior with: aCompiledMethod selector with: aString) asReadOnlyCopy policy: policy table: sharedTable)
]

{ #category : #recompiling }
Recompiler >> compare: aCompiledMethod in: aBehavior source: aString result: aResult [
	"Count the method and report what differs between it and the callback's answer aResult
	(compiled:policy:table:): the compile error, the first difference in B.4's order with both
	disassemblies, then every boundary warning."
	| prefix model difference |
	methods := methods + 1.
	prefix := (Behavior nameOf: aBehavior) asString , '>>' , aCompiledMethod selector asString , ': '.
	aResult isString ifTrue: [
		^ self difference: prefix , 'compile error: image compiled, recompiled ' , aResult disassemblies: (Array with: aCompiledMethod disassembly) ].
	model := aResult at: 1.
	blocks := blocks + model blocks size.
	difference := self compareMethod: aCompiledMethod with: model.
	difference isNil ifFalse: [
		self difference: prefix , difference disassemblies: (Array with: aCompiledMethod disassembly with: model printString) ].
	(aResult at: 2) do: [ :text |
		warnings := warnings + 1.
		self difference: prefix , 'boundary warning: image none, recompiled ' , text disassemblies: #() ]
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
	sign of zero, ScaledDecimals by representation identity, their scales too), Characters,
	Booleans and nil by identity, Strings, Symbols and ByteArrays by =
	— Strings and ByteArrays with the same format kind as well, the ASCII kind of ADR-021 E.4 b
	that completion gives both compilers' literals of ASCII bytes (slice WS-A11.3; a Symbol is
	the image's one by identity) —, array literals (and a pragma's read-only argument Array)
	structurally and recursively, both of one class."
	modelLiteral isNil ifTrue: [ ^ imageLiteral isNil ].
	(modelLiteral == true or: [ modelLiteral == false ]) ifTrue: [ ^ imageLiteral == modelLiteral ].
	(modelLiteral isNumber and: [ modelLiteral isFloat ]) ifTrue: [
		^ (imageLiteral isNumber and: [ imageLiteral isFloat ])
			and: [ (imageLiteral ieeeEquals: modelLiteral) and: [ imageLiteral isNegativeZero = modelLiteral isNegativeZero ] ] ].
	modelLiteral isInteger ifTrue: [ ^ imageLiteral isInteger and: [ imageLiteral = modelLiteral ] ].
	(modelLiteral isNumber and: [ modelLiteral isScaledDecimal ]) ifTrue: [ ^ imageLiteral == modelLiteral ].
	modelLiteral isCharacter ifTrue: [ ^ imageLiteral == modelLiteral ].
	modelLiteral isSymbol ifTrue: [ ^ imageLiteral isSymbol and: [ imageLiteral == modelLiteral ] ].
	modelLiteral isString ifTrue: [ ^ imageLiteral isString and: [ imageLiteral isSymbol not and: [ imageLiteral = modelLiteral and: [ self sameKind: imageLiteral as: modelLiteral ] ] ] ].
	(modelLiteral isKindOf: ByteArray) ifTrue: [ ^ (imageLiteral isKindOf: ByteArray) and: [ imageLiteral = modelLiteral and: [ self sameKind: imageLiteral as: modelLiteral ] ] ].
	modelLiteral isArray ifTrue: [
		(imageLiteral class == modelLiteral class and: [ imageLiteral isReadOnly and: [ imageLiteral size = modelLiteral size ] ]) ifFalse: [ ^ false ].
		imageLiteral doWithIndex: [ :each :index | (self literal: each equals: (modelLiteral at: index)) ifFalse: [ ^ false ] ].
		^ true ].
	(modelLiteral isKindOf: CapturePlan) ifTrue: [ ^ self plan: imageLiteral equals: modelLiteral ].
	^ imageLiteral = modelLiteral
]

{ #category : #comparing }
Recompiler >> plan: imageLiteral equals: aCapturePlan [
	"A capture-plan literal (ADR-022 J row 3; slice WS-B8.1), field by field: the image's is a
	CapturePlan, a completed value, whose every field equals the model's by B.4's equalities —
	the snapshot LiteralArray with the same names in the same order, the two request facets
	empty LiteralArrays, the snapshot key String by = and its format kind, the request key
	nil —, so the Rust lowering and CapturePlan snapshotting: built the same plan."
	((imageLiteral isKindOf: CapturePlan) and: [ imageLiteral isReadOnly ]) ifFalse: [ ^ false ].
	1 to: CapturePlan allInstanceVariableNames size do: [ :index |
		(self literal: (imageLiteral instVarAt: index) equals: (aCapturePlan instVarAt: index)) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
Recompiler >> sameKind: imageLiteral as: modelLiteral [
	"Whether two equal byte literals have the same format kind (ADR-021 E.4 b): the image's,
	completed by the Rust builder, and the model's, by the in-image compiler's path, are both of
	the ASCII kind or both not — the bootstrap fixpoint's check that the two compilers mark the
	same literals (slice WS-A11.3)."
	^ (RuntimeDiagnostics isAscii: imageLiteral) = (RuntimeDiagnostics isAscii: modelLiteral)
]

{ #category : #comparing }
Recompiler >> isBinding: imageLiteral of: aBindingReference [
	"Whether the image's literal is the binding object the reference names: the binding's KEY
	is the name and, for a global, the binding is Smalltalk's, for a class variable one the
	declaring class declares — compared by identity through bindingAt: once WS-A11.1 provides it."
	| name |
	name := aBindingReference name.
	((imageLiteral isKindOf: Array) and: [ imageLiteral size = 3 and: [ (imageLiteral at: 1) == name ] ]) ifFalse: [ ^ false ].
	aBindingReference isGlobal ifTrue: [
		(Smalltalk respondsTo: #bindingAt:) ifTrue: [ ^ (Smalltalk bindingAt: name) == imageLiteral ].
		^ Smalltalk includesKey: name ].
	^ (Smalltalk at: aBindingReference className ifAbsent: [ nil ])
		ifNil: [ false ]
		ifNotNil: [ :declaring |
			(Behavior isClass: declaring)
				ifTrue: [ (Behavior classVariableBindingOf: declaring at: name) == imageLiteral ]
				ifFalse: [ false ] ]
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
