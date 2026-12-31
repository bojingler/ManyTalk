"I generate bytecode version 2 from a ProgramNode tree (ADR-005; ADR-021 B.1), the mirror of
mt_compiler::codegen::Compiler method for method: one generator compiles one method or doit for a
class context (ScopeAnalyser) under a temporaries policy, and answers a MethodModel with its
BlockModels — the model the Rust compiler produces for the same source, which the bootstrap
fixpoint proves (B.4). I keep a stack of real scopes (CodeScope: the method and every block that
becomes a closure), each owning its slot table, literal frame, code, stack-depth and capture
bookkeeping; inlined blocks (the ifTrue:-family, and:/or:, the while-forms, repeat, to:do:, the
binding blocks of the value:-family and valueWithArguments: of a literal array, ADR-004, and since
slice WS-K90 the ifNil:-family, an identity test with nil whose not-nil arm binds the receiver to
its parameter, ADR-004's amendment) open no scope: their parameters and temporaries become slots of the enclosing real scope, visible through a
frame pushed for the inlined body. Variable resolution walks frames innermost-first and scopes
innermost-first; a hit level scopes out is an outer access, and every scope between the use and the
owner records the dependency for its manifest (§6.8.3, ManifestBuilder). Inlining is decided by
inlineFormOf:, and what a closure is to the capture analysis by formForCaptures: beneath it. A form
whose blocks make no closure is inlined. Of the others, a to:do: whose loop variable a closure
captures, a binding block inside a loop whose parameter a closure captures, any re-executed inlined
block that declares a binding a closure captures (ADR-012: a captured binding is never rebound,
§6.8.4), and every to:by:do: compile as ordinary sends.

Temporaries follow ADR-012 §3 and §5 through BindingRules: an assign-once binding's one statement
is `expr popBindTemporary` (and pushTemporary when the statement's value is its block's), an
initialised binding is bound at the start of its scope in declaration order, an inlined block
resets its cells and bindings on every entry, a var cell (and every plain temporary under #classic)
is a #temporary slot written by the store instructions. Arithmetic and comparison selectors use
sendSpecial, super sends superSend; globals and class variables are BindingReferences read and
written with the global instructions; { a. b } is Array with:with: (up to six elements) or
Array new: n with at:put:; #( ) is a read-only identity Array. The plan argument of an under: form
(the last keyword under: after another, or one keyword <operation>Under:; planIndexOf:) written as
a literal array of Symbols is a capture-plan literal (ADR-022 J row 3; slice WS-B8.1): the
CapturePlan its standard form CapturePlan snapshotting: #( ... ) answers, built once, here
(planLiteralOf:selector:index:, mt_compiler::codegen::plan_literal) — the standard form itself, a
plan held in a variable and every other position keep their code. Equal literals share one slot (the
key is the literal's kind and source text, so 16rFF and 255 are two literals as they are to the Rust
compiler; a plan's key is its names; a String's or a Symbol's key is written into a StringBuilder,
in time linear in its length whatever its characters, slice WS-B8.2); blocks never. maxStack is the
deepest operand stack any path reaches.

The ManyTalk policy on top of the permissive grammar (ADR-004) is enforced here at the points the
Rust generator enforces it, with its messages: a statement after ^, a ^ in a brace array, a reserved
word as a unary selector, a store into a reserved word, an argument or a binding (named by its slot
kind — the loop-capture exclusion decides the word), a numbered primitive, super as a value, and
a method ==, ~~, ~= or identityHash in any class (#identityDefinition, §1.7.4: each is an operation
of the runtime, which answers it before any lookup), first of all; and
the generator's own errors: an undeclared variable (#undeclaredVariable), a duplicate declaration
(#duplicateVariable), a malformed primitive pragma (#invalidPragma: an unknown keyword, a wrong
argument, an unknown effect category, two primitives, a category that contradicts the primitive
table's — ScopeAnalyser primitiveEffectOf:, the VM's registry, which is also where a declaration
without effect: gets its category), a resource limit (#limit: 65535 slots or literals, a jump beyond 65535 bytes, maxCaptures,
maxNameBytes), a
literal the Rust lowering refuses (#unsupportedLiteral: a scaled decimal written with a radix or
with a scale above 1000, refused with the lowering's words), and the verifier's rejection of the generated code (#verifier, a defect
of mine). After a method compiled, the first binding violation of ADR-012 §2 is reported (BindingRules
firstViolation), as Compiler::compile_method reports it, so the earlier errors come first. PolicyRules
remains the standalone oracle of the same rules for the front end's tests.

The class-side forms of ADR-021 F.1 are desugared as mt_compiler::codegen desugars them (slice
WS-B6.3): a class variable — or, on the class side, a class-side instance variable — whose form
holds a facility (ScopeAnalyser classSideFormOf: answers #local, #dynamic or #once) is read as the
binding or slot followed by a value send (Cache is Cache value) and stored as the binding or slot,
the value and a value: send (Cache := e is Cache value: e, popped in statement position); a store
into a dynamic name is the policy error #storeIntoDynamicBinding with the Rust compiler's message;
value:during: sent to a dynamic name — alone, or as every message of a cascade — reaches the facility
itself (Current value: x during: [ ... ] binds an extent, F.1's table: unchanged); and the class-side
method initializeDeclaredBindings, which the boot and classDefine generate to bind the facilities,
compiles its names as plain bindings (recognised by its selector, as the Rust compiler recognises
it). Built by slice WS-B6.2; the forms' desugaring by WS-B6.3."
Class {
	#name : #CodeGenerator,
	#superclass : #IdentityObject,
	#instVars : [ 'context', 'className', 'selector', 'policy', 'analysis', 'scopes', 'source', 'bindsFacilities', 'inlineForms', 'captureCount', 'nameBytes' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
CodeGenerator class >> context: aScopeAnalyser policy: aSymbol [
	"A generator for the class context under the temporaries policy #immutable or #classic."
	^ self new setContext: aScopeAnalyser policy: aSymbol
]

{ #category : #compiling }
CodeGenerator class >> compile: aMethodNode in: aBehavior policy: aSymbol [
	"The MethodModel of a parsed method in the scope of aBehavior (mt_compiler::compile_method_with)."
	^ (self context: (ScopeAnalyser for: aBehavior) policy: aSymbol) compileMethod: aMethodNode
]

{ #category : #compiling }
CodeGenerator class >> compileDoIt: aDoItNode in: aBehavior policy: aSymbol [
	"The MethodModel (selector #DoIt) of a parsed doit in the scope of aBehavior
	(mt_compiler::compile_doit_with); a doit answers the value of its last statement."
	^ (self context: (ScopeAnalyser for: aBehavior) policy: aSymbol) compileDoIt: aDoItNode
]

{ #category : #constants }
CodeGenerator class >> maxSlots [
	"Slots and literals are addressed with 16-bit operands."
	^ 65535
]

{ #category : #constants }
CodeGenerator class >> maxCaptures [
	"The most entries that the manifests of a method have together for its variables (codegen's
	MAX_CAPTURES). A variable has an entry in every block between its use and its scope (§6.8.3), so
	blocks one in another, whose innermost uses the variables of all of them, have as many as the
	square of the depth."
	^ 1048576
]

{ #category : #constants }
CodeGenerator class >> maxNameBytes [
	"The most bytes of names that the code of a method keeps beside those in its source, counting each
	name of more than 64 wherever it is kept (codegen's MAX_NAMES): that of a variable in every block
	that captures it, the class's and the selector in every block, and that of the class that declares
	a class variable in every literal frame with the variable. A source has a long name once, and room
	for very many blocks beside it."
	^ 33554432
]

{ #category : #initialization }
CodeGenerator >> setContext: aScopeAnalyser policy: aSymbol [
	context := aScopeAnalyser.
	className := aScopeAnalyser methodClassName.
	policy := aSymbol.
	scopes := OrderedCollection new.
	bindsFacilities := false.
	inlineForms := Array with: IdentityDictionary new with: IdentityDictionary new.
	captureCount := 0.
	nameBytes := 0
]

{ #category : #constants }
CodeGenerator class >> declaredBindingsSelector [
	"The class-side method the boot and classDefine generate from a class header to bind the
	facilities of its local, dynamic and once names (mt_compiler::DECLARED_BINDINGS_SELECTOR;
	ADR-021 F.1): compiled without the desugaring."
	^ #initializeDeclaredBindings
]

{ #category : #constants }
CodeGenerator class >> dynamicExtentSelector [
	"The one message a class-side name declared dynamic receives as the facility rather than as
	its value (codegen's DYNAMIC_EXTENT_SELECTOR; ADR-021 F.1)."
	^ #value:during:
]

{ #category : #accessing }
CodeGenerator >> context [
	^ context
]

{ #category : #accessing }
CodeGenerator >> analysis [
	"The BindingRules analysis of the unit being compiled."
	^ analysis
]

{ #category : #compiling }
CodeGenerator >> compileMethod: aMethodNode [
	"The method, then the first binding violation (Compiler::compile_method): a violation of the
	assign-once rule is reported once the rest compiled, so other errors come first; a definition
	of a protected selector is refused before anything else (checkIdentityDefinition:)."
	| model |
	selector := aMethodNode selector.
	source := aMethodNode source.
	self checkIdentityDefinition: aMethodNode.
	bindsFacilities := context isMeta and: [ selector == self class declaredBindingsSelector ].
	analysis := BindingRules analyse: aMethodNode policy: policy.
	model := self method: aMethodNode.
	self checkBindings.
	^ model
]

{ #category : #compiling }
CodeGenerator >> compileDoIt: aDoItNode [
	"A doit compiles under its policy as a method named #DoIt without arguments, answering the
	value of its last statement (Compiler::compile_doit)."
	| model |
	selector := #DoIt.
	source := aDoItNode source.
	bindsFacilities := false.
	analysis := BindingRules analyse: aDoItNode policy: policy.
	model := self doit: aDoItNode.
	self checkBindings.
	^ model
]

{ #category : #compiling }
CodeGenerator >> checkBindings [
	analysis firstViolation ifNotNil: [ :violation | violation signal ]
]

{ #category : #compiling }
CodeGenerator >> checkIdentityDefinition: aMethodNode [
	"§1.7.4 (Compiler::check_identity_definition): ==, ~~, ~= and identityHash are operations of
	the runtime, answered before any lookup for every receiver, so a method of one of them is
	refused in every class — Object and the metaclasses included —, before anything else of the
	method is looked at, at the pattern's span, with the Rust compiler's message
	(#identityDefinition)."
	(Behavior protectedSelectors includes: selector) ifFalse: [ ^ self ].
	^ (PolicyError
		rule: #identityDefinition
		problem: selector asString , ' cannot be defined in ' , className asString , ': ==, ~~, ~= and identityHash are operations of the runtime, answered before any lookup, and no class defines them (§1.7.4)'
		start: aMethodNode start
		end: (aMethodNode arguments isEmpty
			ifTrue: [ aMethodNode start + selector size ]
			ifFalse: [ aMethodNode arguments last end ])
		in: source) signal
]

{ #category : #errors }
CodeGenerator >> compileError: aKind problem: aString at: aNode [
	"Signal a CompileError of aKind about aNode's span."
	^ (CompileError kind: aKind problem: aString start: aNode start end: aNode end in: source) signal
]

{ #category : #errors }
CodeGenerator >> policy: aRule problem: aString at: aNode [
	"Signal a PolicyError of aRule about aNode's span."
	^ (PolicyError rule: aRule problem: aString start: aNode start end: aNode end in: source) signal
]

{ #category : #errors }
CodeGenerator >> unsupportedLiteral: aLiteralNode [
	"A scaled decimal the lowering cannot build, one written with a radix or with a scale above
	ScaledDecimal maxScale: the lowering's words (LowerError::UnsupportedLiteral)."
	^ self compileError: #unsupportedLiteral problem: 'the scaled decimal ' , aLiteralNode text , ' is not decimal digits with a scale of at most ' , ScaledDecimal maxScale printString at: aLiteralNode
]

{ #category : #'entry points' }
CodeGenerator >> method: aMethodNode [
	"Compiler::method: pragmas, the method scope with its arguments, temporaries and the
	primitive's error variable, the initialisers, the body, then the model, verified."
	| declarations primitive pragmas scope model |
	declarations := self pragmasOf: aMethodNode pragmas.
	primitive := declarations at: 1.
	pragmas := declarations at: 2.
	self pushScope: false.
	self declare: aMethodNode arguments kind: #argument.
	self declareTemporaries: aMethodNode temporaries.
	(primitive notNil and: [ primitive errorVariable notNil and: [ (self scope lookup: primitive errorVariable) isNil ] ])
		ifTrue: [ self addSlot: primitive errorVariable kind: #temporary at: aMethodNode ].
	self initialise: aMethodNode temporaries.
	self methodBody: aMethodNode statements.
	scope := self popScope.
	model := MethodModel
		selector: selector
		className: className
		numArgs: aMethodNode arguments size
		numTemps: scope temps size
		maxStack: scope maxDepth
		temps: scope temps
		literals: scope literals
		bytecodes: scope bytecodes
		primitive: primitive
		pragmas: pragmas
		sourceStart: aMethodNode start
		sourceEnd: aMethodNode end.
	^ self verify: model at: aMethodNode
]

{ #category : #'entry points' }
CodeGenerator >> doit: aDoItNode [
	| scope model |
	self pushScope: false.
	self declareTemporaries: aDoItNode temporaries.
	self initialise: aDoItNode temporaries.
	self doitBody: aDoItNode statements.
	scope := self popScope.
	model := MethodModel
		selector: selector
		className: className
		numArgs: 0
		numTemps: scope temps size
		maxStack: scope maxDepth
		temps: scope temps
		literals: scope literals
		bytecodes: scope bytecodes
		primitive: nil
		pragmas: #()
		sourceStart: aDoItNode start
		sourceEnd: aDoItNode end.
	^ self verify: model at: aDoItNode
]

{ #category : #'entry points' }
CodeGenerator >> verify: aMethodModel at: aNode [
	"Every result passes the verifier (Compiler::verify); a rejection is a defect of mine."
	| error |
	error := BytecodeVerifier verify: aMethodModel instanceVariables: context instanceVariableCount.
	error isNil ifTrue: [ ^ aMethodModel ].
	^ self compileError: #verifier problem: 'generated code failed verification: ' , error messageText at: aNode
]

{ #category : #pragmas }
CodeGenerator >> pragmasOf: pragmaNodes [
	"{ the PrimitiveModel or nil. the other pragmas as PragmaModels } (Compiler::pragmas)."
	| var primitive others |
	primitive := nil.
	others := OrderedCollection new.
	pragmaNodes do: [ :each |
		each isPrimitive
			ifFalse: [ others add: (PragmaModel selector: each selector arguments: (each arguments collect: [ :argument | self literalValueOf: argument ])) ]
			ifTrue: [
				primitive isNil ifFalse: [ ^ self compileError: #invalidPragma problem: 'a method declares at most one primitive' at: each ].
				primitive := self primitiveOf: each ] ].
	^ Array with: primitive with: others asArray
]

{ #category : #pragmas }
CodeGenerator >> primitiveOf: aPragmaNode [
	"The PrimitiveModel of a primitive: pragma (Compiler::primitive): the name, module:, effect:
	and error: keywords, the registry's effect category over the declared one."
	| parts arguments first name var module var declaredEffect var errorVariable known effect |
	parts := PragmaModel keywordPartsOf: aPragmaNode selector.
	arguments := aPragmaNode arguments.
	arguments isEmpty ifTrue: [ ^ self compileError: #invalidPragma problem: 'primitive: needs a name' at: aPragmaNode ].
	first := arguments first.
	(first isLiteralNode and: [ first kind == #integer ]) ifTrue: [
		^ self policy: #numberedPrimitive
			problem: 'primitive ' , first text , ' is numbered; ManyTalk primitives are named (<primitive: #name module: #Module>)'
			at: aPragmaNode ].
	name := self primitiveName: first keyword: 'primitive:' at: aPragmaNode.
	module := nil.
	declaredEffect := nil.
	errorVariable := nil.
	2 to: (parts size min: arguments size) do: [ :index |
		| keyword argument |
		keyword := parts at: index.
		argument := arguments at: index.
		keyword = 'module:'
			ifTrue: [
				module := (argument isLiteralNode and: [ argument kind == #string and: [ argument value isEmpty ] ])
					ifTrue: [ nil ]
					ifFalse: [ self primitiveName: argument keyword: keyword at: aPragmaNode ] ]
			ifFalse: [
				keyword = 'effect:'
					ifTrue: [
						declaredEffect := self primitiveName: argument keyword: keyword at: aPragmaNode.
						(PrimitiveModel effectCategories includes: declaredEffect) ifFalse: [
							^ self compileError: #invalidPragma
								problem: 'unknown effect category #' , declaredEffect asString , '; expected one of ' , (self joinedEffectCategories)
								at: aPragmaNode ] ]
					ifFalse: [
						keyword = 'error:'
							ifTrue: [
								(argument isLiteralNode and: [ argument kind == #symbol and: [ argument value asString notEmpty ] ])
									ifTrue: [ errorVariable := self plainName: argument value keyword: keyword at: aPragmaNode ]
									ifFalse: [ ^ self compileError: #invalidPragma problem: 'error: expects a variable name, found ' , (self debugTextOf: argument) at: aPragmaNode ] ]
							ifFalse: [
								^ self compileError: #invalidPragma
									problem: 'unknown primitive pragma keyword ' , keyword , ' (expected module:, effect: or error:)'
									at: aPragmaNode ] ] ] ].
	known := context primitiveEffectOf: name.
	(declaredEffect notNil and: [ known notNil and: [ declaredEffect ~~ known ] ]) ifTrue: [
		^ self compileError: #invalidPragma
			problem: 'primitive ' , name asString , ' is declared #' , declaredEffect asString , ' but the primitive table says #' , known asString
			at: aPragmaNode ].
	effect := declaredEffect notNil ifTrue: [ declaredEffect ] ifFalse: [ known notNil ifTrue: [ known ] ifFalse: [ #unclassified ] ].
	^ PrimitiveModel name: name module: module effect: effect errorVariable: errorVariable
]

{ #category : #pragmas }
CodeGenerator >> primitiveName: aLiteralNode keyword: aKeyword at: aPragmaNode [
	"A non-empty Symbol or String argument as a Symbol (Compiler::primitive's name_of)."
	(aLiteralNode isLiteralNode and: [ (aLiteralNode kind == #symbol or: [ aLiteralNode kind == #string ]) and: [ aLiteralNode value asString notEmpty ] ])
		ifTrue: [ ^ self plainName: aLiteralNode value asSymbol keyword: aKeyword at: aPragmaNode ].
	^ self compileError: #invalidPragma problem: aKeyword , ' expects a symbol, found ' , (self debugTextOf: aLiteralNode) at: aPragmaNode
]

{ #category : #pragmas }
CodeGenerator >> plainName: aSymbol keyword: aKeyword at: aPragmaNode [
	"A name that the disassembly can write without quotes (Compiler::primitive's plain)."
	(MethodModel isPlainName: aSymbol) ifTrue: [ ^ aSymbol ].
	^ self compileError: #invalidPragma
		problem: aKeyword , ' expects a name without white space, control characters and ();''<>'
		at: aPragmaNode
]

{ #category : #pragmas }
CodeGenerator >> joinedEffectCategories [
	^ [ :builder |
		PrimitiveModel effectCategories do: [ :each | builder nextPutAll: each asString ] separatedBy: [ builder nextPutAll: ', ' ].
		builder contents ] value: StringBuilder new
]

{ #category : #pragmas }
CodeGenerator >> debugTextOf: aNode [
	"A literal node as Rust's Debug prints the AST literal, for the pragma messages."
	| kind |
	aNode isLiteralArrayNode ifTrue: [
		^ [ :builder |
			builder nextPutAll: 'Array(['.
			aNode elements do: [ :each | builder nextPutAll: (self debugTextOf: each) ] separatedBy: [ builder nextPutAll: ', ' ].
			builder nextPutAll: '])'.
			builder contents ] value: StringBuilder new ].
	kind := aNode kind.
	kind == #integer ifTrue: [
		^ 'Integer { text: "' , aNode text , '", value: ' ,
			((aNode value between: -9223372036854775808 and: 9223372036854775807) ifTrue: [ 'Some(' , aNode value printString , ')' ] ifFalse: [ 'None' ]) , ' }' ].
	kind == #float ifTrue: [ ^ 'Float { text: "' , aNode text , '", value: ' , aNode value printString , ' }' ].
	kind == #scaledDecimal ifTrue: [ ^ 'ScaledDecimal { text: "' , aNode text , '", scale: ' , aNode scale printString , ' }' ].
	kind == #string ifTrue: [ ^ 'String("' , aNode value , '")' ].
	kind == #symbol ifTrue: [ ^ 'Symbol("' , aNode value asString , '")' ].
	kind == #character ifTrue: [ ^ 'Character(''' , aNode value asString , ''')' ].
	kind == #byteArray ifTrue: [
		^ [ :builder |
			builder nextPutAll: 'ByteArray(['.
			aNode value do: [ :each | builder print: each ] separatedBy: [ builder nextPutAll: ', ' ].
			builder nextPutAll: '])'.
			builder contents ] value: StringBuilder new ].
	kind == #nil ifTrue: [ ^ 'Nil' ].
	kind == #true ifTrue: [ ^ 'True' ].
	^ 'False'
]

{ #category : #literals }
CodeGenerator >> literalValueOf: aNode [
	"The value a literal node puts in a literal frame (codegen::convert_literal): a
	LiteralArray for #( ... ), else the node's value; a scaled decimal the lowering refuses is
	refused."
	aNode isLiteralArrayNode ifTrue: [
		self checkArrayLiteral: aNode.
		^ aNode literalValue ].
	(aNode kind == #scaledDecimal and: [ aNode value isNil ]) ifTrue: [ ^ self unsupportedLiteral: aNode ].
	^ aNode value
]

{ #category : #literals }
CodeGenerator >> checkArrayLiteral: aLiteralArrayNode [
	aLiteralArrayNode elements do: [ :each |
		each isLiteralArrayNode
			ifTrue: [ self checkArrayLiteral: each ]
			ifFalse: [ (each kind == #scaledDecimal and: [ each value isNil ]) ifTrue: [ self unsupportedLiteral: each ] ] ]
]

{ #category : #literals }
CodeGenerator >> keyOfLiteralNode: aNode [
	"The deduplication key of a literal node: its kind and source text, so that two spellings of
	one value (16rFF, 255) stay two literals, as the Rust compiler's Debug-keyed frame keeps them."
	| kind |
	aNode isLiteralArrayNode ifTrue: [
		^ [ :builder |
			builder nextPutAll: 'array('.
			aNode elements do: [ :each | builder nextPutAll: (self keyOfLiteralNode: each) ] separatedBy: [ builder space ].
			builder nextPut: $).
			builder contents ] value: StringBuilder new ].
	kind := aNode kind.
	(kind == #integer or: [ kind == #float or: [ kind == #scaledDecimal ] ]) ifTrue: [ ^ kind asString , ':' , aNode text ].
	kind == #string ifTrue: [ ^ self keyOfString: aNode value ].
	kind == #symbol ifTrue: [ ^ self keyOfSymbol: aNode value ].
	kind == #character ifTrue: [ ^ 'character:' , aNode value codePoint printString ].
	kind == #byteArray ifTrue: [ ^ 'byteArray:' , aNode value printString ].
	^ kind asString
]

{ #category : #literals }
CodeGenerator >> keyOfString: aString [
	"The sharing key of a String literal, 'string', its size, a colon and its characters, written
	into a builder whose primitives append each part whole: the time is linear in the literal's
	length whatever its characters, where concatenating with , enumerated the String by index,
	quadratic in the length of a non-ASCII one (slice WS-B8.2)."
	^ StringBuilder new
		nextPutAll: 'string';
		nextPutAll: aString size printString;
		nextPut: $:;
		nextPutAll: aString;
		contents
]

{ #category : #literals }
CodeGenerator >> keyOfSymbol: aSymbol [
	"The sharing key of a Symbol literal or a selector, built as keyOfString: builds a String's."
	^ StringBuilder new
		nextPutAll: 'symbol';
		nextPutAll: aSymbol size printString;
		nextPut: $:;
		nextPutAll: aSymbol;
		contents
]

{ #category : #literals }
CodeGenerator >> keyOfInteger: anInteger [
	^ 'integer:' , anInteger printString
]

{ #category : #literals }
CodeGenerator >> keyOfBinding: aBindingReference [
	^ aBindingReference isGlobal
		ifTrue: [ 'global:' , aBindingReference name asString ]
		ifFalse: [ 'classVariable:' , aBindingReference className asString , '.' , aBindingReference name asString ]
]

{ #category : #literals }
CodeGenerator >> literalIndexOf: aLiteral key: aKeyOrNil at: aNode [
	"The index of the literal in the current frame, adding it when new (Compiler::literal_index):
	equal keys share one slot, a nil key (a block) never."
	| scope index |
	scope := self scope.
	aKeyOrNil isNil ifFalse: [ (scope literalKeys at: aKeyOrNil ifAbsent: [ nil ]) ifNotNil: [ :found | ^ found ] ].
	scope literals size >= self class maxSlots ifTrue: [
		^ self compileError: #limit problem: 'too many literals (at most ' , self class maxSlots printString , ')' at: aNode ].
	((aLiteral isKindOf: BindingReference) and: [ aLiteral className notNil ]) ifTrue: [
		self keepName: aLiteral className times: 1 at: aNode ].
	index := scope literals size.
	scope literals add: aLiteral.
	aKeyOrNil isNil ifFalse: [ scope literalKeys at: aKeyOrNil put: index ].
	^ index
]

{ #category : #literals }
CodeGenerator class >> planIndexOf: aSelector [
	"The argument (from 1) that takes the plan of an under: form (plans::under_index, ADR-013 §1):
	the last keyword under: after at least one other, or the one keyword <operation>Under:; nil
	for any other selector — a unary or binary one, or a private one, which is no operation."
	| keywords last |
	(aSelector isEmpty or: [ aSelector asString last ~= $: ]) ifTrue: [ ^ nil ].
	keywords := PragmaModel keywordPartsOf: aSelector.
	(keywords first beginsWith: 'private') ifTrue: [ ^ nil ].
	last := keywords size.
	(last > 1 and: [ (keywords at: last) = 'under:' ]) ifTrue: [ ^ last ].
	(last = 1 and: [ keywords first size > 'Under:' size and: [ keywords first endsWith: 'Under:' ] ]) ifTrue: [ ^ 1 ].
	^ nil
]

{ #category : #literals }
CodeGenerator >> planLiteralOf: aNode selector: aSelector index: anIndex [
	"The capture-plan literal the argument anIndex (from 1) of a message aSelector compiles to
	(codegen::plan_literal; ADR-022 J row 3), or nil: for the plan argument of an under: form
	(planIndexOf:) written as a literal array of Symbols, the CapturePlan its standard form
	CapturePlan snapshotting: #( ... ) answers — the names merged, first occurrence kept —,
	built once, here; nil for any other argument, a literal array with an element that is not a
	Symbol, and a plan that is not a literal (the standard form itself stays a send)."
	(self class planIndexOf: aSelector) = anIndex ifFalse: [ ^ nil ].
	aNode isLiteralArrayNode ifFalse: [ ^ nil ].
	(aNode elements allSatisfy: [ :each | each isLiteralNode and: [ each kind == #symbol ] ]) ifFalse: [ ^ nil ].
	^ CapturePlan snapshotting: aNode literalValue
]

{ #category : #literals }
CodeGenerator >> keyOfPlan: aCapturePlan [
	"The deduplication key of a capture-plan literal: its names in order, so equal plans of one
	frame share a slot, as Literal::CapturePlan's Debug-keyed slot is shared."
	^ [ :builder |
		builder nextPutAll: 'plan('.
		aCapturePlan snapshotting do: [ :each | builder nextPutAll: (self keyOfSymbol: each) ] separatedBy: [ builder space ].
		builder nextPut: $).
		builder contents ] value: StringBuilder new
]

{ #category : #literals }
CodeGenerator >> integerLiteral: anInteger at: aNode [
	"The index of an Integer literal the generator makes (a brace array's size or index, the 1 of
	to:do:), shared with a source literal of the same spelling."
	^ self literalIndexOf: anInteger key: (self keyOfInteger: anInteger) at: aNode
]

{ #category : #scopes }
CodeGenerator >> pushScope: aBoolean [
	scopes addLast: (CodeScope block: aBoolean)
]

{ #category : #scopes }
CodeGenerator >> popScope [
	^ scopes removeLast
]

{ #category : #scopes }
CodeGenerator >> scope [
	^ scopes last
]

{ #category : #scopes }
CodeGenerator >> depth [
	^ self scope depth
]

{ #category : #scopes }
CodeGenerator >> setDepth: anInteger [
	self scope depth: anInteger
]

{ #category : #scopes }
CodeGenerator >> pc [
	^ self scope pc
]

{ #category : #scopes }
CodeGenerator >> inLoop [
	^ self scope loopDepth > 0
]

{ #category : #scopes }
CodeGenerator >> markSelfUse [
	scopes do: [ :each | each isBlock ifTrue: [ each markSelfUse ] ]
]

{ #category : #scopes }
CodeGenerator >> markNonLocalReturn [
	scopes do: [ :each | each isBlock ifTrue: [ each markNonLocalReturn ] ]
]

{ #category : #slots }
CodeGenerator >> addSlot: aName kind: aKind at: aNode [
	"A new slot of the current scope, named in its current frame (Compiler::add_slot)."
	| scope slot |
	scope := self scope.
	scope temps size >= self class maxSlots ifTrue: [
		^ self compileError: #limit problem: 'too many temporaries (at most ' , self class maxSlots printString , ')' at: aNode ].
	slot := scope temps size.
	scope temps add: (TempDecl name: aName asSymbol kind: aKind).
	scope declareName: aName asSymbol slot: slot.
	^ slot
]

{ #category : #slots }
CodeGenerator >> hiddenSlot: aBase at: aNode [
	"A compiler-generated cell (limit#1), whose name no source can spell."
	^ self addSlot: (aBase , '#' , self scope nextHiddenNumber printString) asSymbol kind: #temporary at: aNode
]

{ #category : #slots }
CodeGenerator >> declare: variableNodes kind: aKind [
	"Declare variables in the current frame, rejecting a reserved word and a duplicate within the
	frame (Compiler::declare)."
	variableNodes do: [ :each |
		each isReservedWord ifTrue: [
			^ self policy: #cannotStoreIntoReservedWord problem: each name asString , ' cannot be declared as a variable' at: each ].
		(self scope lookupInCurrentFrame: each name) isNil ifFalse: [
			^ self compileError: #duplicateVariable problem: each name asString , ' is already declared in this scope' at: each ].
		self addSlot: each name kind: aKind at: each ]
]

{ #category : #slots }
CodeGenerator >> temporaryKind: aTemporaryNode [
	"#binding when the analysis says so (ADR-012), else #temporary: a var, a #classic plain
	temporary, or a violation, which is compiled as a cell and reported afterwards."
	^ (analysis isBinding: aTemporaryNode) ifTrue: [ #binding ] ifFalse: [ #temporary ]
]

{ #category : #slots }
CodeGenerator >> bindingTemporariesOf: aBlockNode [
	"The names of the block's own temporaries that are bindings."
	^ (aBlockNode temporaries select: [ :each | (self temporaryKind: each) == #binding ]) collect: [ :each | each name ]
]

{ #category : #slots }
CodeGenerator >> declareTemporaries: temporaryNodes [
	"A temporaries bar in the current frame with the kinds the analysis decided; an assign-once
	binding's slot is remembered for its one statement."
	temporaryNodes do: [ :each |
		self declare: (Array with: each variable) kind: (self temporaryKind: each).
		(analysis isBoundByStatement: each) ifTrue: [ self scope assignOnce add: (self scope lookup: each name) ] ]
]

{ #category : #slots }
CodeGenerator >> popInto: aSlot [
	"Store the top of the stack into the slot: a bind for a binding, a store for a cell."
	^ (self scope temps at: aSlot + 1) kind == #binding
		ifTrue: [ self emit: #popBindTemporary a: aSlot ]
		ifFalse: [ self emit: #popStoreTemporary a: aSlot ]
]

{ #category : #slots }
CodeGenerator >> initialise: temporaryNodes [
	"The initialisers of a real scope's temporaries, in declaration order (ADR-012 §3)."
	temporaryNodes do: [ :each |
		each initialiser isNil ifFalse: [ self initialiseSlot: (self scope lookup: each name) with: each initialiser ] ]
]

{ #category : #slots }
CodeGenerator >> initialiseSlot: aSlot with: anExpression [
	| depth |
	depth := self depth.
	(self expression: anExpression) == #value
		ifTrue: [ self popInto: aSlot ]
		ifFalse: [ self setDepth: depth ]
]

{ #category : #emitting }
CodeGenerator >> emit: aMnemonic [
	^ self emit: aMnemonic a: 0 b: 0
]

{ #category : #emitting }
CodeGenerator >> emit: aMnemonic a: anA [
	^ self emit: aMnemonic a: anA b: 0
]

{ #category : #emitting }
CodeGenerator >> emit: aMnemonic a: anA b: aB [
	"Append one instruction, keeping the stack depth and its maximum (Compiler::emit)."
	| effect |
	effect := Bytecodes stackEffectOf: aMnemonic a: anA b: aB.
	self scope adjustDepthPopping: (effect at: 1) pushing: (effect at: 2).
	Bytecodes encode: aMnemonic a: anA b: aB into: self scope code
]

{ #category : #emitting }
CodeGenerator >> emitJump: aMnemonic [
	"A forward jump with a placeholder distance; answers its pc for patching."
	| pc |
	pc := self pc.
	self emit: aMnemonic a: 0.
	^ pc
]

{ #category : #emitting }
CodeGenerator >> patchJump: aJumpPc at: aNode [
	"Make the forward jump at aJumpPc target the current pc."
	| distance code |
	distance := self pc - (aJumpPc + 3).
	distance > self class maxSlots ifTrue: [
		^ self compileError: #limit problem: 'jump of ' , distance printString , ' bytes exceeds the 65535-byte limit' at: aNode ].
	code := self scope code.
	code at: aJumpPc + 2 put: (distance bitAnd: 255).
	code at: aJumpPc + 3 put: ((distance bitShift: -8) bitAnd: 255)
]

{ #category : #emitting }
CodeGenerator >> emitJumpBackwardTo: aTarget at: aNode [
	| distance |
	distance := self pc + 3 - aTarget.
	distance > self class maxSlots ifTrue: [
		^ self compileError: #limit problem: 'backward jump of ' , distance printString , ' bytes exceeds the 65535-byte limit' at: aNode ].
	self emit: #jumpBackward a: distance
]

{ #category : #emitting }
CodeGenerator >> emitSend: aSelector arity: anArity super: aBoolean at: aNode [
	"sendSpecial for a binary special selector, else send or superSend of the interned selector
	(Compiler::emit_send)."
	(aBoolean not and: [ anArity = 1 and: [ (Bytecodes specialSelectorIndexOf: aSelector) notNil ] ])
		ifTrue: [ ^ self emit: #sendSpecial a: (Bytecodes specialSelectorIndexOf: aSelector) ].
	^ self emit: (aBoolean ifTrue: [ #superSend ] ifFalse: [ #send ])
		a: (self literalIndexOf: aSelector key: (self keyOfSymbol: aSelector) at: aNode)
		b: anArity
]

{ #category : #variables }
CodeGenerator >> resolve: aVariableNode [
	"How a name resolves (Compiler::resolve): { #temp. level. slot. kind } with the captures of
	every scope between the use and the owner recorded, { #instVar. index }, { #global. a
	BindingReference }, #(#self), #(#super), #(#thisContext) or { #constant. mnemonic }; else the
	variable is undeclared."
	| name innermost |
	name := aVariableNode name.
	name == #self ifTrue: [ ^ #(#self) ].
	name == #super ifTrue: [ ^ #(#super) ].
	name == #thisContext ifTrue: [ ^ #(#thisContext) ].
	name == #nil ifTrue: [ ^ #(#constant #pushNil) ].
	name == #true ifTrue: [ ^ #(#constant #pushTrue) ].
	name == #false ifTrue: [ ^ #(#constant #pushFalse) ].
	innermost := scopes size.
	innermost to: 1 by: -1 do: [ :owner |
		| slot |
		slot := (scopes at: owner) lookup: name.
		slot isNil ifFalse: [
			| declaration level |
			declaration := (scopes at: owner) temps at: slot + 1.
			level := innermost - owner.
			self captureLevel: level slot: slot kind: declaration captureKind at: aVariableNode.
			^ Array with: #temp with: level with: slot with: declaration kind ] ].
	(context indexOfInstanceVariable: name) ifNotNil: [ :index | ^ Array with: #instVar with: index ].
	(context classVariableNamed: name) ifNotNil: [ :reference | ^ Array with: #global with: reference ].
	(context isGlobal: name) ifTrue: [ ^ Array with: #global with: (BindingReference global: name) ].
	^ self compileError: #undeclaredVariable problem: 'undeclared variable ' , name asString at: aVariableNode
]

{ #category : #variables }
CodeGenerator >> captureLevel: aLevel slot: aSlot kind: aKind at: aVariableNode [
	"Every block between the use and the owner, aLevel levels out, depends on the slot (§6.8.3). Where
	one does already, so do those around it."
	| var level |
	level := aLevel.
	[ level > 0 and: [ (scopes at: scopes size - aLevel + level) captureLevel: level slot: aSlot kind: aKind ] ] whileTrue: [
		captureCount := captureCount + 1.
		level := level - 1 ].
	captureCount > self class maxCaptures ifTrue: [
		^ self compileError: #limit
			problem: 'too many captured variables (at most ' , self class maxCaptures printString , ', each counted in every block that captures it)'
			at: aVariableNode ].
	self keepName: aVariableNode name times: aLevel - level at: aVariableNode
]

{ #category : #variables }
CodeGenerator >> keepName: aSymbol times: anInteger at: aNode [
	"Count a name that the code keeps anInteger times (Compiler::keep_name; maxNameBytes). A Character
	is four bytes at most, so that a name of sixteen is short whatever they are."
	| bytes |
	(anInteger = 0 or: [ aSymbol size <= 16 ]) ifTrue: [ ^ self ].
	bytes := aSymbol asByteArray size.
	bytes <= 64 ifTrue: [ ^ self ].
	nameBytes := nameBytes + (bytes * anInteger).
	nameBytes > self class maxNameBytes ifTrue: [
		^ self compileError: #limit
			problem: 'names too long (at most ' , self class maxNameBytes printString , ' bytes together, one of more than 64 counted in every block that keeps it)'
			at: aNode ]
]

{ #category : #forms }
CodeGenerator >> facilityFormOf: aBinding [
	"The facility form of a resolved name (Compiler::facility_form; ADR-021 F.1): #local, #dynamic
	or #once when the name is a class variable or, on the class side, a class-side instance
	variable declared so — and the method is not the generated initializeDeclaredBindings, which
	binds the facilities themselves; nil for everything else."
	| kind form |
	bindsFacilities ifTrue: [ ^ nil ].
	kind := aBinding at: 1.
	form := (kind == #global and: [ (aBinding at: 2) isClassVariable ])
		ifTrue: [ context classSideFormOf: (aBinding at: 2) name ]
		ifFalse: [
			(kind == #instVar and: [ context isMeta ])
				ifTrue: [ context classSideFormOf: (context instanceVariables at: (aBinding at: 2) + 1) ]
				ifFalse: [ nil ] ].
	^ (ScopeAnalyser facilityForms includes: form) ifTrue: [ form ] ifFalse: [ nil ]
]

{ #category : #forms }
CodeGenerator >> pushFacility: aBinding at: aNode [
	"Push the binding or the slot a facility lives in (Compiler::push_facility): Cache itself, the
	receiver of its value and value:."
	(aBinding at: 1) == #global ifTrue: [
		^ self emit: #pushGlobal a: (self literalIndexOf: (aBinding at: 2) key: (self keyOfBinding: (aBinding at: 2)) at: aNode) ].
	self markSelfUse.
	^ self emit: #pushReceiverVariable a: (aBinding at: 2)
]

{ #category : #forms }
CodeGenerator >> receiver: aNode bindsExtent: aBoolean [
	"Push the receiver of a send (Compiler::receiver): a class-side name declared dynamic is the
	facility itself, not its value, when the message binds an extent — Current value: x during:
	[ ... ] (ADR-021 F.1's table: unchanged) —; everything else sent to Current is sent to Current
	value. Answers the receiver's flow."
	(aBoolean and: [ aNode isVariableNode and: [ aNode isReservedWord not ] ]) ifTrue: [
		| binding |
		binding := self resolve: aNode.
		(self facilityFormOf: binding) == #dynamic ifTrue: [
			self pushFacility: binding at: aNode.
			^ #value ] ].
	^ self expression: aNode
]

{ #category : #variables }
CodeGenerator >> pushVariable: aVariableNode [
	"ADR-004."
	| binding kind |
	binding := self resolve: aVariableNode.
	(self facilityFormOf: binding) notNil ifTrue: [
		"The shortcut's read: Cache is Cache value (ADR-021 F.1)."
		self pushFacility: binding at: aVariableNode.
		^ self emitSend: #value arity: 0 super: false at: aVariableNode ].
	kind := binding at: 1.
	kind == #temp ifTrue: [
		^ (binding at: 2) = 0
			ifTrue: [ self emit: #pushTemporary a: (binding at: 3) ]
			ifFalse: [ self emit: #pushOuterTemporary a: (binding at: 2) b: (binding at: 3) ] ].
	kind == #instVar ifTrue: [
		self markSelfUse.
		^ self emit: #pushReceiverVariable a: (binding at: 2) ].
	kind == #global ifTrue: [
		^ self emit: #pushGlobal a: (self literalIndexOf: (binding at: 2) key: (self keyOfBinding: (binding at: 2)) at: aVariableNode) ].
	kind == #self ifTrue: [
		self markSelfUse.
		^ self emit: #pushSelf ].
	kind == #super ifTrue: [
		^ self policy: #superAsValue problem: 'super can only be the receiver of a message; write self for the object' at: aVariableNode ].
	kind == #thisContext ifTrue: [ ^ self emit: #pushThisContext ].
	^ self emit: (binding at: 2)
]

{ #category : #variables }
CodeGenerator >> assignment: aTargetNode value: aValueNode forEffect: aBoolean [
	"target := value, leaving the value on the stack unless aBoolean (Compiler::assignment):
	the binding statement of an assign-once temporary is a popBindTemporary (ADR-012 §3), a
	store into an argument or a binding a policy error, a store into a local or once class-side
	name the facility's value: (ADR-021 F.1) and into a dynamic one a policy error, everything else
	a store. ADR-004."
	| binding kind depth form |
	aTargetNode isReservedWord ifTrue: [
		^ self policy: #cannotStoreIntoReservedWord problem: 'cannot store into ' , aTargetNode name asString at: aTargetNode ].
	binding := self resolve: aTargetNode.
	form := self facilityFormOf: binding.
	form notNil ifTrue: [
		| start |
		form == #dynamic ifTrue: [
			^ self policy: #storeIntoDynamicBinding
				problem: 'cannot store into ' , aTargetNode name asString , ': it is a dynamic binding (§6.3), bound for an extent with `' , aTargetNode name asString , ' value: x during: [ ... ]`, never stored into'
				at: aTargetNode ].
		"The shortcut's store: Cache := e is Cache value: e (ADR-021 F.1), the facility's answer
		being the value of the expression."
		start := self depth.
		self pushFacility: binding at: aTargetNode.
		(self expression: aValueNode) == #diverges ifTrue: [ self setDepth: start. ^ #diverges ].
		self emitSend: #value: arity: 1 super: false at: aTargetNode.
		aBoolean ifTrue: [ self emit: #pop ].
		^ #value ].
	kind := binding at: 1.
	(kind == #temp and: [ (binding at: 2) = 0 and: [ (binding at: 4) == #binding and: [ self scope assignOnce includes: (binding at: 3) ] ] ])
		ifTrue: [
			| start |
			start := self depth.
			(self expression: aValueNode) == #diverges ifTrue: [ self setDepth: start. ^ #diverges ].
			self emit: #popBindTemporary a: (binding at: 3).
			aBoolean ifFalse: [ self emit: #pushTemporary a: (binding at: 3) ].
			^ #value ].
	(kind == #temp and: [ (binding at: 4) ~~ #temporary ]) ifTrue: [
		^ self policy: #cannotStoreIntoArgument
			problem: 'cannot store into ' , ((binding at: 4) == #argument ifTrue: [ 'argument' ] ifFalse: [ 'binding (a binding-block parameter, an ifNotNil: parameter or a loop variable)' ]) , ' ' , aTargetNode name asString , ': it keeps its value (§6.8.4); use a temporary of your own'
			at: aTargetNode ].
	depth := self depth.
	(self expression: aValueNode) == #diverges ifTrue: [
		self setDepth: depth.
		"Nothing reaches the store, but the block captures the variable that its source names, as it does
		with a statement that nothing reaches; left out, the store would contradict the manifest."
		(kind == #temp and: [ (binding at: 2) > 0 ]) ifTrue: [
			self emit: #pushNil.
			self emit: #popStoreOuterTemporary a: (binding at: 2) b: (binding at: 3) ].
		^ #diverges ].
	kind == #temp ifTrue: [
		(binding at: 2) = 0
			ifTrue: [ self emit: (aBoolean ifTrue: [ #popStoreTemporary ] ifFalse: [ #storeTemporary ]) a: (binding at: 3) ]
			ifFalse: [ self emit: (aBoolean ifTrue: [ #popStoreOuterTemporary ] ifFalse: [ #storeOuterTemporary ]) a: (binding at: 2) b: (binding at: 3) ].
		^ #value ].
	kind == #instVar ifTrue: [
		self markSelfUse.
		self emit: (aBoolean ifTrue: [ #popStoreReceiverVariable ] ifFalse: [ #storeReceiverVariable ]) a: (binding at: 2).
		^ #value ].
	kind == #global ifTrue: [
		self emit: (aBoolean ifTrue: [ #popStoreGlobal ] ifFalse: [ #storeGlobal ])
			a: (self literalIndexOf: (binding at: 2) key: (self keyOfBinding: (binding at: 2)) at: aTargetNode).
		^ #value ].
	^ self error: 'a reserved word reached the store'
]

{ #category : #statements }
CodeGenerator >> checkReturns: statementNodes [
	"Nothing follows a ^ in a sequence (ManyTalk policy, ADR-004; Compiler::check_returns)."
	1 to: statementNodes size - 1 do: [ :index |
		(statementNodes at: index) isReturnNode ifTrue: [
			^ self policy: #statementAfterReturn problem: 'statement after ^ is unreachable: ^ ends the method; remove the statement or the ^' at: (statementNodes at: index + 1) ] ]
]

{ #category : #statements }
CodeGenerator >> effect: aNode [
	"An expression statement, leaving nothing on the stack."
	aNode isAssignmentNode ifTrue: [ ^ self assignment: aNode variable value: aNode value forEffect: true ].
	(self expression: aNode) == #value ifTrue: [ self emit: #pop ]
]

{ #category : #statements }
CodeGenerator >> methodBody: statementNodes [
	self checkReturns: statementNodes.
	statementNodes do: [ :each |
		each isReturnNode ifTrue: [
			(self expression: each value) == #value ifTrue: [ self emit: #returnMethod ].
			^ self ].
		self effect: each ].
	self emit: #pushSelf.
	self emit: #returnMethod
]

{ #category : #statements }
CodeGenerator >> doitBody: statementNodes [
	"A doit answers the value of its last statement (nil when empty)."
	| last |
	self checkReturns: statementNodes.
	statementNodes isEmpty ifTrue: [
		self emit: #pushNil.
		^ self emit: #returnMethod ].
	1 to: statementNodes size - 1 do: [ :index | self effect: (statementNodes at: index) ].
	last := statementNodes last.
	(self expression: (last isReturnNode ifTrue: [ last value ] ifFalse: [ last ])) == #value ifTrue: [ self emit: #returnMethod ]
]

{ #category : #statements }
CodeGenerator >> blockBody: statementNodes [
	"The body of a real block: its last statement's value is the block's."
	| last |
	self checkReturns: statementNodes.
	statementNodes isEmpty ifTrue: [
		self emit: #pushNil.
		^ self emit: #returnBlock ].
	1 to: statementNodes size - 1 do: [ :index | self effect: (statementNodes at: index) ].
	last := statementNodes last.
	last isReturnNode
		ifTrue: [ self nonLocalReturn: last value ]
		ifFalse: [ (self expression: last) == #value ifTrue: [ self emit: #returnBlock ] ]
]

{ #category : #statements }
CodeGenerator >> inlinedStatementsForEffect: statementNodes [
	"An inlined block whose value is discarded; #value means control continues past it."
	self checkReturns: statementNodes.
	statementNodes do: [ :each |
		each isReturnNode ifTrue: [
			self inlinedReturn: each value.
			^ #diverges ].
		self effect: each ].
	^ #value
]

{ #category : #statements }
CodeGenerator >> inlinedReturn: aValueNode [
	"^ inside an inlined block: a method return at method level, else a non-local return of the
	enclosing real block."
	scopes size > 1 ifTrue: [ ^ self nonLocalReturn: aValueNode ].
	(self expression: aValueNode) == #value ifTrue: [ self emit: #returnMethod ]
]

{ #category : #statements }
CodeGenerator >> nonLocalReturn: aValueNode [
	"^ value in a real block. The block contains the return as its source does (§6.9.6), also where the
	value is a loop without an end and nothing reaches the instruction: left out, it would contradict the
	block's flag (Compiler::non_local_return)."
	| depth |
	self markNonLocalReturn.
	depth := self depth.
	(self expression: aValueNode) == #diverges ifTrue: [
		self scope returnsHome ifTrue: [ ^ self ].
		self setDepth: depth.
		self emit: #pushNil ].
	self scope beReturningHome.
	self emit: #returnNonLocal
]

{ #category : #statements }
CodeGenerator >> inlinedStatements: statementNodes [
	"An inlined block whose last value stays on the stack."
	| last |
	self checkReturns: statementNodes.
	statementNodes isEmpty ifTrue: [
		self emit: #pushNil.
		^ #value ].
	1 to: statementNodes size - 1 do: [ :index | self effect: (statementNodes at: index) ].
	last := statementNodes last.
	last isReturnNode ifTrue: [
		self inlinedReturn: last value.
		^ #diverges ].
	^ self expression: last
]

{ #category : #expressions }
CodeGenerator >> expression: aNode [
	"Compile an expression; answers #value when one value is left on the stack, #diverges when
	control never continues past it (every path returned or loops forever)."
	aNode isLiteralNode ifTrue: [ ^ self literal: aNode ].
	aNode isLiteralArrayNode ifTrue: [ ^ self literalArray: aNode ].
	aNode isVariableNode ifTrue: [
		self pushVariable: aNode.
		^ #value ].
	aNode isAssignmentNode ifTrue: [ ^ self assignment: aNode variable value: aNode value forEffect: false ].
	aNode isSendNode ifTrue: [ ^ self send: aNode ].
	aNode isCascadeNode ifTrue: [ ^ self cascade: aNode ].
	aNode isBlockNode ifTrue: [ ^ self closure: aNode ].
	aNode isBraceArrayNode ifTrue: [ ^ self braceArray: aNode ].
	^ self error: 'unexpected node ' , aNode printString
]

{ #category : #expressions }
CodeGenerator >> literal: aLiteralNode [
	| kind |
	kind := aLiteralNode kind.
	kind == #nil ifTrue: [ self emit: #pushNil. ^ #value ].
	kind == #true ifTrue: [ self emit: #pushTrue. ^ #value ].
	kind == #false ifTrue: [ self emit: #pushFalse. ^ #value ].
	(kind == #scaledDecimal and: [ aLiteralNode value isNil ]) ifTrue: [ ^ self unsupportedLiteral: aLiteralNode ].
	self emit: #pushLiteral a: (self literalIndexOf: aLiteralNode value key: (self keyOfLiteralNode: aLiteralNode) at: aLiteralNode).
	^ #value
]

{ #category : #expressions }
CodeGenerator >> literalArray: aLiteralArrayNode [
	"#( ) is a LiteralArray, a completed value (spec §1.11; ADR-042), pushed, never constructed."
	self checkArrayLiteral: aLiteralArrayNode.
	self emit: #pushLiteral a: (self literalIndexOf: aLiteralArrayNode literalValue key: (self keyOfLiteralNode: aLiteralArrayNode) at: aLiteralArrayNode).
	^ #value
]

{ #category : #expressions }
CodeGenerator >> checkSelector: aSelector kind: aKind at: aNode [
	"true, false and nil are literals, not unary selectors (Compiler::check_selector). ADR-004."
	(aKind == #unary and: [ Scanner isLiteralWord: aSelector ]) ifTrue: [
		^ self policy: #reservedWordSelector problem: aSelector asString , ' is a literal, not a selector' at: aNode ]
]

{ #category : #expressions }
CodeGenerator >> send: aSendNode [
	| form depth isSuper |
	self checkSelector: aSendNode selector kind: aSendNode kind at: aSendNode.
	form := self inlineFormOf: aSendNode.
	form isNil ifFalse: [ ^ self inline: form at: aSendNode ].
	depth := self depth.
	isSuper := aSendNode isSuperSend.
	isSuper
		ifTrue: [
			self markSelfUse.
			self emit: #pushSelf ]
		ifFalse: [ (self receiver: aSendNode receiver bindsExtent: aSendNode selector == self class dynamicExtentSelector) == #diverges ifTrue: [ ^ #diverges ] ].
	aSendNode arguments doWithIndex: [ :each :index |
		(self argument: each of: aSendNode selector at: index) == #diverges ifTrue: [
			self setDepth: depth.
			^ #diverges ] ].
	self emitSend: aSendNode selector arity: aSendNode arguments size super: isSuper at: aSendNode.
	^ #value
]

{ #category : #expressions }
CodeGenerator >> argument: aNode of: aSelector at: anIndex [
	"Compile the argument anIndex (from 1) of a message aSelector (Compiler::argument): the plan
	argument of an under: form written as a literal array of Symbols as its capture-plan literal
	(ADR-022 J row 3; planLiteralOf:selector:index:), every other argument as the expression it is."
	| plan |
	plan := self planLiteralOf: aNode selector: aSelector index: anIndex.
	plan isNil ifTrue: [ ^ self expression: aNode ].
	self emit: #pushLiteral a: (self literalIndexOf: plan key: (self keyOfPlan: plan) at: aNode).
	^ #value
]

{ #category : #expressions }
CodeGenerator >> cascade: aCascadeNode [
	| depth isSuper messages |
	depth := self depth.
	isSuper := aCascadeNode isSuperSend.
	messages := aCascadeNode messages.
	isSuper
		ifTrue: [
			self markSelfUse.
			self emit: #pushSelf ]
		ifFalse: [
			(self receiver: aCascadeNode receiver bindsExtent: (messages allSatisfy: [ :each | each selector == self class dynamicExtentSelector ])) == #diverges
				ifTrue: [ ^ #diverges ] ].
	messages doWithIndex: [ :message :index |
		| last |
		last := index = messages size.
		self checkSelector: message selector kind: message kind at: message.
		last ifFalse: [ self emit: #dup ].
		message arguments doWithIndex: [ :each :argumentIndex |
			(self argument: each of: message selector at: argumentIndex) == #diverges ifTrue: [
				self setDepth: depth.
				^ #diverges ] ].
		self emitSend: message selector arity: message arguments size super: isSuper at: message.
		last ifFalse: [ self emit: #pop ] ].
	^ #value
]

{ #category : #expressions }
CodeGenerator >> braceArray: aBraceArrayNode [
	"{ a. b } is Array with: a with: b (up to six elements), else Array new: n and at:put: sends
	(ADR-004: sugar for a standard form)."
	| elements depth count |
	elements := aBraceArrayNode elements.
	elements do: [ :each |
		each isReturnNode ifTrue: [
			^ self policy: #returnInBraceArray problem: '^ cannot be an element of a brace array' at: each ] ].
	depth := self depth.
	self emit: #pushGlobal a: (self literalIndexOf: (BindingReference global: #Array) key: (self keyOfBinding: (BindingReference global: #Array)) at: aBraceArrayNode).
	count := elements size.
	count = 0 ifTrue: [
		self emitSend: #new arity: 0 super: false at: aBraceArrayNode.
		^ #value ].
	count <= 6 ifTrue: [
		elements do: [ :each |
			(self expression: each) == #diverges ifTrue: [
				self setDepth: depth.
				^ #diverges ] ].
		self emitSend: (self withSelectorOfArity: count) arity: count super: false at: aBraceArrayNode.
		^ #value ].
	self emit: #pushLiteral a: (self integerLiteral: count at: aBraceArrayNode).
	self emitSend: #new: arity: 1 super: false at: aBraceArrayNode.
	elements doWithIndex: [ :each :index |
		self emit: #dup.
		self emit: #pushLiteral a: (self integerLiteral: index at: aBraceArrayNode).
		(self expression: each) == #diverges ifTrue: [
			self setDepth: depth.
			^ #diverges ].
		self emitSend: #at:put: arity: 2 super: false at: aBraceArrayNode.
		self emit: #pop ].
	^ #value
]

{ #category : #expressions }
CodeGenerator >> withSelectorOfArity: anInteger [
	"with:, with:with:, ... up to six."
	^ ([ :builder | builder nextPutAll: 'with:' times: anInteger. builder contents ] value: StringBuilder new) asSymbol
]

{ #category : #closures }
CodeGenerator >> closure: aBlockNode [
	"A real block: its own scope, then a BlockModel literal with its manifest (ManifestBuilder)
	and createBlock (Compiler::closure)."
	| scope depth model |
	self pushScope: true.
	self declare: aBlockNode arguments kind: #argument.
	self declareTemporaries: aBlockNode temporaries.
	self initialise: aBlockNode temporaries.
	self blockBody: aBlockNode statements.
	scope := self popScope.
	scope hasNlr ifTrue: [ self scope beReturningHome ].
	depth := scopes size.
	self keepName: className times: 1 at: aBlockNode.
	self keepName: selector times: 1 at: aBlockNode.
	model := BlockModel
		numArgs: aBlockNode arguments size
		numTemps: scope temps size
		maxStack: scope maxDepth
		temps: scope temps
		literals: scope literals
		bytecodes: scope bytecodes
		manifest: (ManifestBuilder manifestFor: scope enclosing: scopes homeClassName: className homeSelector: selector homeDepth: depth)
		hasNonLocalReturn: scope hasNlr
		homeDepth: depth
		sourceStart: aBlockNode start
		sourceEnd: aBlockNode end.
	self emit: #createBlock a: (self literalIndexOf: model key: nil at: aBlockNode) b: 0.
	^ #value
]

{ #category : #inlining }
CodeGenerator >> literalBlock: aNode arity: anInteger [
	"The node when it is a block literal of the arity, else nil."
	^ (aNode isBlockNode and: [ aNode arguments size = anInteger ]) ifTrue: [ aNode ] ifFalse: [ nil ]
]

{ #category : #inlining }
CodeGenerator >> inlineFormOf: aSendNode [
	"The inline form of a send, or nil for an ordinary send (Compiler::inline_form). Two reasons are
	enough. In a form whose blocks make no closure nothing can outlive an evaluation, so nobody can
	tell. Every other form is inlined where it was before a to:by:do: could be (formForCaptures:):
	whether it is decides if a var cell in it is one for all evaluations or one for each, and a
	closure that keeps the cell answers accordingly.

	A form is an Array: { #ifTrue. cond. then }, { #ifFalse. cond. otherwise }, { #ifTrueIfFalse.
	cond. then. otherwise }, { #and. cond. then }, { #or. cond. otherwise }, { #while. cond.
	bodyOrNil. whileTrue }, { #repeat. body }, { #toDo. start. limit. body. stepOrNil },
	{ #bindingBlock. block. #expressions | #literals. arguments } or { #ifNil. receiver. firstArm.
	secondArmOrNil }, an arm being { block. whenNil } and the arms in source order (slice WS-K90)."
	^ (self formForCaptures: aSendNode) ifNil: [
		(self inlineShapeOf: aSendNode) ifNotNil: [ :form |
			(self makesClosure: form) ifTrue: [ nil ] ifFalse: [ form ] ] ]
]

{ #category : #inlining }
CodeGenerator >> formForCaptures: aSendNode [
	"The form of a send as the capture analysis takes it, or nil (Compiler::form_for_captures). For it
	a to:by:do: is always a send and its block a closure, although inlineFormOf: may inline it: a
	loop around it that was a send for the sake of that closure stays one while another closure is
	in it.

	The analysis asks this for every send that it walks over, and the answer walks over the blocks of
	the send in its turn. So the answer is kept, one for a send outside loops and one for a send
	inside: found anew each time, it would take twice the work, or more, for every level that inlined
	blocks nest."
	(self class inlinedSelectors includes: aSendNode selector) ifFalse: [ ^ nil ].
	^ (inlineForms at: (self inLoop ifTrue: [ 2 ] ifFalse: [ 1 ])) at: aSendNode ifAbsentPut: [
		(self inlineShapeOf: aSendNode) ifNotNil: [ :form |
			(self inlinesBesideClosures: form) ifTrue: [ form ] ifFalse: [ nil ] ] ]
]

{ #category : #inlining }
CodeGenerator >> inlinesBesideClosures: aForm [
	"Whether the form is inlined although its blocks may make closures: it is no to:by:do:, and
	inlining it would rebind nothing that a closure captured (Compiler::inlines_beside_closures)."
	((aForm at: 1) == #toDo and: [ (aForm at: 5) notNil ]) ifTrue: [ ^ false ].
	^ (self rebindsCapturedParameter: aForm) not and: [ (self rebindsCapturedBinding: aForm) not ]
]

{ #category : #inlining }
CodeGenerator >> inlineShapeOf: aSendNode [
	"The shape of an inline form, before the check of what inlining it would rebind
	(Compiler::inline_shape), or nil."
	| sel receiver arguments |
	sel := aSendNode selector.
	(self class inlinedSelectors includes: sel) ifFalse: [ ^ nil ].
	receiver := aSendNode receiver.
	arguments := aSendNode arguments.
	sel == #ifTrue: ifTrue: [ ^ (self literalBlock: arguments first arity: 0) ifNil: [ nil ] ifNotNil: [ :then | Array with: #ifTrue with: receiver with: then ] ].
	sel == #ifFalse: ifTrue: [ ^ (self literalBlock: arguments first arity: 0) ifNil: [ nil ] ifNotNil: [ :otherwise | Array with: #ifFalse with: receiver with: otherwise ] ].
	sel == #ifTrue:ifFalse: ifTrue: [
		| then otherwise |
		then := self literalBlock: arguments first arity: 0.
		otherwise := self literalBlock: (arguments at: 2) arity: 0.
		^ (then notNil and: [ otherwise notNil ]) ifTrue: [ Array with: #ifTrueIfFalse with: receiver with: then with: otherwise ] ifFalse: [ nil ] ].
	sel == #ifFalse:ifTrue: ifTrue: [
		| then otherwise |
		then := self literalBlock: (arguments at: 2) arity: 0.
		otherwise := self literalBlock: arguments first arity: 0.
		^ (then notNil and: [ otherwise notNil ]) ifTrue: [ Array with: #ifTrueIfFalse with: receiver with: then with: otherwise ] ifFalse: [ nil ] ].
	sel == #and: ifTrue: [ ^ (self literalBlock: arguments first arity: 0) ifNil: [ nil ] ifNotNil: [ :then | Array with: #and with: receiver with: then ] ].
	sel == #or: ifTrue: [ ^ (self literalBlock: arguments first arity: 0) ifNil: [ nil ] ifNotNil: [ :otherwise | Array with: #or with: receiver with: otherwise ] ].
	(sel == #whileTrue: or: [ sel == #whileFalse: ]) ifTrue: [
		| cond body |
		cond := self literalBlock: receiver arity: 0.
		body := self literalBlock: arguments first arity: 0.
		^ (cond notNil and: [ body notNil ]) ifTrue: [ Array with: #while with: cond with: body with: sel == #whileTrue: ] ifFalse: [ nil ] ].
	(sel == #whileTrue or: [ sel == #whileFalse ]) ifTrue: [
		^ (self literalBlock: receiver arity: 0) ifNil: [ nil ] ifNotNil: [ :cond | Array with: #while with: cond with: nil with: sel == #whileTrue ] ].
	sel == #repeat ifTrue: [ ^ (self literalBlock: receiver arity: 0) ifNil: [ nil ] ifNotNil: [ :body | Array with: #repeat with: body ] ].
	sel == #to:do: ifTrue: [
		| body |
		body := self literalBlock: (arguments at: 2) arity: 1.
		^ body isNil ifTrue: [ nil ] ifFalse: [ Array with: #toDo with: receiver with: arguments first with: body with: nil ] ].
	"super to: 9 by: 2 do: [ ... ] stays a super send, as super ifNil: [ ... ] does."
	(sel == #to:by:do: and: [ aSendNode isSuperSend not ]) ifTrue: [
		| step body |
		step := arguments at: 2.
		body := self literalBlock: (arguments at: 3) arity: 1.
		(body notNil and: [ self class isLiteralStep: step ]) ifFalse: [ ^ nil ].
		^ Array with: #toDo with: receiver with: arguments first with: body with: step ].
	(PolicyRules bindingBlockSelectors includes: sel) ifTrue: [
		| block |
		block := self literalBlock: receiver arity: arguments size.
		^ block isNil ifTrue: [ nil ] ifFalse: [ Array with: #bindingBlock with: block with: #expressions with: arguments ] ].
	sel == #valueWithArguments: ifTrue: [
		| array block |
		array := arguments first.
		array isLiteralArrayNode ifFalse: [ ^ nil ].
		block := self literalBlock: receiver arity: array elements size.
		^ block isNil ifTrue: [ nil ] ifFalse: [ Array with: #bindingBlock with: block with: #literals with: array ] ].
	"The ifNil:-family (slice WS-K90); super ifNil: [ ... ] stays a super send: inlined, super
	would be a value."
	((self class nilTestSelectors includes: sel) and: [ aSendNode isSuperSend not ]) ifTrue: [
		| first second |
		first := (sel == #ifNil: or: [ sel == #ifNil:ifNotNil: ])
			ifTrue: [ self nilArmOf: arguments first ]
			ifFalse: [ self notNilArmOf: arguments first ].
		first isNil ifTrue: [ ^ nil ].
		arguments size = 1 ifTrue: [ ^ Array with: #ifNil with: receiver with: first with: nil ].
		second := sel == #ifNil:ifNotNil:
			ifTrue: [ self notNilArmOf: (arguments at: 2) ]
			ifFalse: [ self nilArmOf: (arguments at: 2) ].
		second isNil ifTrue: [ ^ nil ].
		^ Array with: #ifNil with: receiver with: first with: second ].
	^ nil
]

{ #category : #inlining }
CodeGenerator class >> inlinedSelectors [
	"Every selector inlineFormOf: may compile inline, and no other: inlineShapeOf: answers nil at once
	for a selector not listed, so the list cannot fall behind the forms (ToolSession class >>
	inlinedSelectors is checked against it; slice WS-K90's review). The conditionals, and:/or:,
	the while-forms, repeat, to:do: and to:by:do:, the binding blocks' value-family and
	valueWithArguments:, and the ifNil:-family (nilTestSelectors)."
	^ #(#ifTrue: #ifFalse: #ifTrue:ifFalse: #ifFalse:ifTrue: #and: #or: #whileTrue: #whileFalse: #whileTrue #whileFalse #repeat #to:do: #to:by:do: #value #value: #value:value: #value:value:value: #value:value:value:value: #valueWithArguments: #ifNil: #ifNotNil: #ifNil:ifNotNil: #ifNotNil:ifNil:)
]

{ #category : #inlining }
CodeGenerator class >> nilTestSelectors [
	"The selectors compiled as an identity test with nil when their arguments are literal blocks
	(ADR-004's amendment of slice WS-K90; Compiler::inline_shape)."
	^ #(#ifNil: #ifNotNil: #ifNil:ifNotNil: #ifNotNil:ifNil:)
]

{ #category : #inlining }
CodeGenerator >> nilArmOf: aNode [
	"The nil arm of an ifNil: form, { block. true }, when the node is a literal block without
	parameters, else nil (Compiler::nil_arm)."
	^ (self literalBlock: aNode arity: 0) ifNil: [ nil ] ifNotNil: [ :block | Array with: block with: true ]
]

{ #category : #inlining }
CodeGenerator >> notNilArmOf: aNode [
	"The not-nil arm of an ifNil: form, { block. false }, when the node is a literal block without
	parameters or with one, the receiver's binding — x ifNotNil: [ :y | body ] is [ :y | body ]
	value: x when x is not nil, so the parameter follows the binding-block rule
	(rebindsCapturedParameter:) —, else nil (Compiler::not_nil_arm)."
	^ (aNode isBlockNode and: [ aNode arguments size <= 1 ]) ifTrue: [ Array with: aNode with: false ] ifFalse: [ nil ]
]

{ #category : #inlining }
CodeGenerator >> rebindsCapturedParameter: aForm [
	"Whether inlining the form would rebind a parameter a closure captured: the variable of a to:do:,
	or, inside a loop, a parameter of a binding block or of a not-nil arm
	(Compiler::rebinds_captured_parameter). The parameters are the block's own, so its body is examined
	directly."
	| kind |
	kind := aForm at: 1.
	(kind == #toDo or: [ self inLoop and: [ kind == #bindingBlock or: [ kind == #ifNil ] ] ]) ifFalse: [ ^ false ].
	^ (self inlinedBlocksOf: aForm) anySatisfy: [ :block |
		block arguments notEmpty and: [
			self bodyCaptures: block names: (block arguments collect: [ :each | each name ]) inClosure: false ] ]
]

{ #category : #inlining }
CodeGenerator class >> isLiteralStep: aNode [
	"Whether the node is a step whose to:by:do: may be inlined (codegen::literal_step): a literal
	SmallInteger or Float, whose sign the compiler sees. Zero, for which the method signals an
	error, is none."
	(aNode isLiteralNode and: [ aNode kind == #integer or: [ aNode kind == #float ] ]) ifFalse: [ ^ false ].
	(aNode kind == #integer and: [ (aNode value between: SmallInteger minVal and: SmallInteger maxVal) not ]) ifTrue: [ ^ false ].
	^ aNode value < 0 or: [ aNode value > 0 ]
]

{ #category : #inlining }
CodeGenerator >> makesClosure: aForm [
	"Whether a block in the blocks of the form is a closure whatever is decided: one that is no block
	of an inline form (Compiler::makes_closure). Where there is none, the innermost forms make no
	closure and are inlined, so those around them make none either, and so on outwards. The walk
	comes by the form's own blocks too, which are inlined."
	| own var blocks var inlined |
	own := self inlinedBlocksOf: aForm.
	blocks := 0.
	inlined := own size.
	own do: [ :block |
		BoundaryRules new visit: block do: [ :each |
			each isBlockNode ifTrue: [ blocks := blocks + 1 ].
			(each isSendNode and: [ each isCascadeMessage not ]) ifTrue: [
				(self inlineShapeOf: each) ifNotNil: [ :form | inlined := inlined + (self inlinedBlocksOf: form) size ] ] ] ].
	^ blocks > inlined
]

{ #category : #inlining }
CodeGenerator >> inlinedBlocksOf: aForm [
	"The blocks that the form inlines, in source order (Compiler::inlined_blocks)."
	| kind |
	kind := aForm at: 1.
	kind == #while ifTrue: [
		^ (aForm at: 3) isNil ifTrue: [ Array with: (aForm at: 2) ] ifFalse: [ Array with: (aForm at: 2) with: (aForm at: 3) ] ].
	kind == #toDo ifTrue: [ ^ Array with: (aForm at: 4) ].
	kind == #ifTrueIfFalse ifTrue: [ ^ Array with: (aForm at: 3) with: (aForm at: 4) ].
	kind == #ifNil ifTrue: [
		^ (aForm at: 4) isNil
			ifTrue: [ Array with: ((aForm at: 3) at: 1) ]
			ifFalse: [ Array with: ((aForm at: 3) at: 1) with: ((aForm at: 4) at: 1) ] ].
	(kind == #repeat or: [ kind == #bindingBlock ]) ifTrue: [ ^ Array with: (aForm at: 2) ].
	"#ifTrue, #ifFalse, #and and #or: the condition, then the block."
	^ Array with: (aForm at: 3)
]

{ #category : #inlining }
CodeGenerator >> reexecutedBlocksOf: aForm [
	"The inlined blocks of the form that run more than once per activation of the real scope:
	the blocks of a loop form, and every block of any form inside a loop."
	| kind |
	kind := aForm at: 1.
	^ (self inLoop or: [ kind == #while or: [ kind == #repeat or: [ kind == #toDo ] ] ])
		ifTrue: [ self inlinedBlocksOf: aForm ]
		ifFalse: [ #() ]
]

{ #category : #inlining }
CodeGenerator >> rebindsCapturedBinding: aForm [
	"Whether inlining the form would rebind a binding temporary a closure captured (§6.8.4,
	ADR-012): a re-executed block declaring a binding one of its closures references."
	analysis hasBindings ifFalse: [ ^ false ].
	^ (self reexecutedBlocksOf: aForm) anySatisfy: [ :block |
		| names |
		names := self bindingTemporariesOf: block.
		names notEmpty and: [ self bodyCaptures: block names: names inClosure: false ] ]
]

{ #category : #'capture analysis' }
CodeGenerator >> bodyCaptures: aBlockNode names: nameArray inClosure: aBoolean [
	"Whether code in the block's own body — its temporaries' initialisers and its statements —
	references one of the names from within a closure; the names are taken to be visible."
	^ (aBlockNode temporaries anySatisfy: [ :each | each initialiser notNil and: [ self expressionCaptures: each initialiser names: nameArray inClosure: aBoolean ] ])
		or: [ self statementsCapture: aBlockNode statements names: nameArray inClosure: aBoolean ]
]

{ #category : #'capture analysis' }
CodeGenerator >> blockCaptures: aBlockNode names: nameArray inClosure: aBoolean [
	"As bodyCaptures:names:inClosure:, honouring the block's own shadowing declarations."
	| visible |
	visible := nameArray reject: [ :name |
		(aBlockNode arguments anySatisfy: [ :each | each name == name ]) or: [ aBlockNode temporaries anySatisfy: [ :each | each name == name ] ] ].
	visible isEmpty ifTrue: [ ^ false ].
	^ self bodyCaptures: aBlockNode names: visible inClosure: aBoolean
]

{ #category : #'capture analysis' }
CodeGenerator >> statementsCapture: statementNodes names: nameArray inClosure: aBoolean [
	^ statementNodes anySatisfy: [ :each |
		self expressionCaptures: (each isReturnNode ifTrue: [ each value ] ifFalse: [ each ]) names: nameArray inClosure: aBoolean ]
]

{ #category : #'capture analysis' }
CodeGenerator >> expressionCaptures: aNode names: nameArray inClosure: aBoolean [
	"Whether the expression references one of the names from within a closure, seeing through
	inlining and shadowing (Compiler::expression_captures)."
	(aNode isLiteralNode or: [ aNode isLiteralArrayNode ]) ifTrue: [ ^ false ].
	aNode isVariableNode ifTrue: [ ^ aBoolean and: [ nameArray includes: aNode name ] ].
	aNode isAssignmentNode ifTrue: [
		^ (aBoolean and: [ nameArray includes: aNode variable name ])
			or: [ self expressionCaptures: aNode value names: nameArray inClosure: aBoolean ] ].
	aNode isSendNode ifTrue: [
		| form |
		form := self formForCaptures: aNode.
		form isNil ifFalse: [ ^ self formCaptures: form names: nameArray inClosure: aBoolean ].
		^ (self expressionCaptures: aNode receiver names: nameArray inClosure: aBoolean)
			or: [ aNode arguments anySatisfy: [ :each | self expressionCaptures: each names: nameArray inClosure: aBoolean ] ] ].
	aNode isCascadeNode ifTrue: [
		^ (self expressionCaptures: aNode receiver names: nameArray inClosure: aBoolean)
			or: [ aNode messages anySatisfy: [ :message | message arguments anySatisfy: [ :each | self expressionCaptures: each names: nameArray inClosure: aBoolean ] ] ] ].
	aNode isBlockNode ifTrue: [ ^ self blockCaptures: aNode names: nameArray inClosure: true ].
	aNode isBraceArrayNode ifTrue: [ ^ self statementsCapture: aNode elements names: nameArray inClosure: aBoolean ].
	^ false
]

{ #category : #'capture analysis' }
CodeGenerator >> formCaptures: aForm names: nameArray inClosure: aBoolean [
	| kind |
	kind := aForm at: 1.
	(kind == #ifTrue or: [ kind == #and or: [ kind == #ifFalse or: [ kind == #or ] ] ]) ifTrue: [
		^ (self expressionCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean)
			or: [ self blockCaptures: (aForm at: 3) names: nameArray inClosure: aBoolean ] ].
	kind == #ifTrueIfFalse ifTrue: [
		^ (self expressionCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean)
			or: [ (self blockCaptures: (aForm at: 3) names: nameArray inClosure: aBoolean)
			or: [ self blockCaptures: (aForm at: 4) names: nameArray inClosure: aBoolean ] ] ].
	kind == #while ifTrue: [
		^ (self blockCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean)
			or: [ (aForm at: 3) notNil and: [ self blockCaptures: (aForm at: 3) names: nameArray inClosure: aBoolean ] ] ].
	kind == #repeat ifTrue: [ ^ self blockCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean ].
	kind == #ifNil ifTrue: [
		^ (self expressionCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean)
			or: [ (self blockCaptures: ((aForm at: 3) at: 1) names: nameArray inClosure: aBoolean)
			or: [ (aForm at: 4) notNil and: [ self blockCaptures: ((aForm at: 4) at: 1) names: nameArray inClosure: aBoolean ] ] ] ].
	kind == #toDo ifTrue: [
		^ (self expressionCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean)
			or: [ (self expressionCaptures: (aForm at: 3) names: nameArray inClosure: aBoolean)
			or: [ self blockCaptures: (aForm at: 4) names: nameArray inClosure: aBoolean ] ] ].
	"#bindingBlock: the argument expressions (literals capture nothing), then the block."
	^ ((aForm at: 3) == #expressions and: [ (aForm at: 4) anySatisfy: [ :each | self expressionCaptures: each names: nameArray inClosure: aBoolean ] ])
		or: [ self blockCaptures: (aForm at: 2) names: nameArray inClosure: aBoolean ]
]

{ #category : #'inlined blocks' }
CodeGenerator >> beginInlined: aBlockNode paramKind: aKind [
	"Open a frame for an inlined block: parameters become aKind slots, temporaries slots of the
	kinds the analysis decided; answers { parameter slots. temporary slots }."
	| params temps |
	self scope pushFrame.
	params := aBlockNode arguments collect: [ :each |
		self declare: (Array with: each) kind: aKind.
		self scope lookup: each name ].
	self declareTemporaries: aBlockNode temporaries.
	temps := aBlockNode temporaries collect: [ :each | self scope lookup: each name ].
	^ Array with: params with: temps
]

{ #category : #'inlined blocks' }
CodeGenerator >> inlinedBody: aBlockNode frame: aFrame forEffect: aBoolean [
	"An inlined block's body: every temporary without an initialiser is reset to nil, then the
	initialisers run in declaration order, then the statements."
	| temps |
	temps := aFrame at: 2.
	aBlockNode temporaries doWithIndex: [ :each :index |
		each initialiser isNil ifTrue: [
			self emit: #pushNil.
			self popInto: (temps at: index) ] ].
	aBlockNode temporaries doWithIndex: [ :each :index |
		each initialiser isNil ifFalse: [ self initialiseSlot: (temps at: index) with: each initialiser ] ].
	^ aBoolean
		ifTrue: [ self inlinedStatementsForEffect: aBlockNode statements ]
		ifFalse: [ self inlinedStatements: aBlockNode statements ]
]

{ #category : #'inlined blocks' }
CodeGenerator >> endInlined [
	self scope popFrame
]

{ #category : #'inlined blocks' }
CodeGenerator >> inlinedBlock: aBlockNode [
	"A zero-argument block inlined as an expression."
	| frame flow |
	frame := self beginInlined: aBlockNode paramKind: #binding.
	flow := self inlinedBody: aBlockNode frame: frame forEffect: false.
	self endInlined.
	^ flow
]

{ #category : #'inlined blocks' }
CodeGenerator >> inlinedBlockForEffect: aBlockNode [
	"A zero-argument block inlined with its value discarded (a loop body)."
	| frame flow |
	frame := self beginInlined: aBlockNode paramKind: #binding.
	flow := self inlinedBody: aBlockNode frame: frame forEffect: true.
	self endInlined.
	^ flow
]

{ #category : #'inline forms' }
CodeGenerator >> inline: aForm at: aNode [
	| kind |
	kind := aForm at: 1.
	kind == #ifTrue ifTrue: [ ^ self conditional: (aForm at: 2) then: (aForm at: 3) otherwise: nil at: aNode ].
	kind == #ifFalse ifTrue: [ ^ self conditional: (aForm at: 2) then: nil otherwise: (aForm at: 3) at: aNode ].
	kind == #ifTrueIfFalse ifTrue: [ ^ self conditional: (aForm at: 2) then: (aForm at: 3) otherwise: (aForm at: 4) at: aNode ].
	kind == #and ifTrue: [ ^ self shortCircuit: (aForm at: 2) block: (aForm at: 3) isAnd: true at: aNode ].
	kind == #or ifTrue: [ ^ self shortCircuit: (aForm at: 2) block: (aForm at: 3) isAnd: false at: aNode ].
	kind == #while ifTrue: [ ^ self whileLoop: (aForm at: 2) body: (aForm at: 3) whileTrue: (aForm at: 4) at: aNode ].
	kind == #repeat ifTrue: [ ^ self repeat: (aForm at: 2) at: aNode ].
	kind == #toDo ifTrue: [ ^ self toDo: (aForm at: 2) limit: (aForm at: 3) step: (aForm at: 5) body: (aForm at: 4) at: aNode ].
	kind == #ifNil ifTrue: [ ^ self nilTest: (aForm at: 2) first: (aForm at: 3) second: (aForm at: 4) at: aNode ].
	^ self bind: (aForm at: 2) argsKind: (aForm at: 3) args: (aForm at: 4) at: aNode
]

{ #category : #'inline forms' }
CodeGenerator >> conditional: aCondNode then: thenOrNil otherwise: otherwiseOrNil at: aNode [
	"cond ifTrue: [then] ifFalse: [otherwise] and the one-armed forms (the missing arm answers nil)."
	| jump depth first second firstFlow jumpToEnd secondFlow |
	(self expression: aCondNode) == #diverges ifTrue: [ ^ #diverges ].
	jump := self emitJump: (thenOrNil notNil ifTrue: [ #jumpIfFalse ] ifFalse: [ #jumpIfTrue ]).
	depth := self depth.
	first := thenOrNil notNil ifTrue: [ thenOrNil ] ifFalse: [ otherwiseOrNil ].
	second := thenOrNil notNil ifTrue: [ otherwiseOrNil ] ifFalse: [ nil ].
	firstFlow := self inlinedBlock: first.
	jumpToEnd := firstFlow == #value ifTrue: [ self emitJump: #jump ] ifFalse: [ nil ].
	self setDepth: depth.
	self patchJump: jump at: aNode.
	secondFlow := second isNil
		ifTrue: [
			self emit: #pushNil.
			#value ]
		ifFalse: [ self inlinedBlock: second ].
	jumpToEnd isNil ifFalse: [ self patchJump: jumpToEnd at: aNode ].
	(firstFlow == #value or: [ secondFlow == #value ]) ifTrue: [
		self setDepth: depth + 1.
		^ #value ].
	self setDepth: depth.
	^ #diverges
]

{ #category : #'inline forms' }
CodeGenerator >> shortCircuit: aCondNode block: aBlockNode isAnd: aBoolean at: aNode [
	"cond and: [then] / cond or: [otherwise]."
	| jump depth flow jumpToEnd |
	(self expression: aCondNode) == #diverges ifTrue: [ ^ #diverges ].
	jump := self emitJump: (aBoolean ifTrue: [ #jumpIfFalse ] ifFalse: [ #jumpIfTrue ]).
	depth := self depth.
	flow := self inlinedBlock: aBlockNode.
	jumpToEnd := flow == #value ifTrue: [ self emitJump: #jump ] ifFalse: [ nil ].
	self setDepth: depth.
	self patchJump: jump at: aNode.
	self emit: (aBoolean ifTrue: [ #pushFalse ] ifFalse: [ #pushTrue ]).
	jumpToEnd isNil ifFalse: [ self patchJump: jumpToEnd at: aNode ].
	^ #value
]

{ #category : #'inline forms' }
CodeGenerator >> whileLoop: aCondBlock body: aBodyOrNil whileTrue: aBoolean at: aNode [
	"[cond] whileTrue: [body], whileFalse:, whileTrue, whileFalse; answers nil."
	| depth start result |
	depth := self depth.
	start := self pc.
	self scope enterLoop.
	result := self whileLoopInner: aCondBlock body: aBodyOrNil whileTrue: aBoolean at: aNode start: start depth: depth.
	self scope leaveLoop.
	^ result
]

{ #category : #'inline forms' }
CodeGenerator >> whileLoopInner: aCondBlock body: aBodyOrNil whileTrue: aBoolean at: aNode start: aStart depth: aDepth [
	| exit var continues |
	(self inlinedBlock: aCondBlock) == #diverges ifTrue: [ ^ #diverges ].
	exit := self emitJump: (aBoolean ifTrue: [ #jumpIfFalse ] ifFalse: [ #jumpIfTrue ]).
	continues := true.
	(aBodyOrNil notNil and: [ (self inlinedBlockForEffect: aBodyOrNil) == #diverges ]) ifTrue: [ continues := false ].
	continues ifTrue: [ self emitJumpBackwardTo: aStart at: aNode ].
	self setDepth: aDepth.
	self patchJump: exit at: aNode.
	self emit: #pushNil.
	^ #value
]

{ #category : #'inline forms' }
CodeGenerator >> repeat: aBodyBlock at: aNode [
	"[body] repeat never completes normally."
	| depth start flow |
	depth := self depth.
	start := self pc.
	self scope enterLoop.
	flow := self inlinedBlockForEffect: aBodyBlock.
	self scope leaveLoop.
	flow == #value ifTrue: [ self emitJumpBackwardTo: start at: aNode ].
	self setDepth: depth.
	^ #diverges
]

{ #category : #'inline forms' }
CodeGenerator >> toDo: aStartNode limit: aLimitNode step: aStepNodeOrNil body: aBodyBlock at: aNode [
	"start to: limit do: [:i | body] and start to: limit by: step do: [:i | body] with a literal step
	(Compiler::compile_to_do), answering the receiver like Number>>to:do:: the loop variable is a
	binding bound once per iteration, the limit evaluated once into a hidden cell unless it is a
	literal. The two forms differ in what is added, and in the comparison when the step is negative."
	| depth limitLiteral limitSlot frame variable startPc exit flow |
	depth := self depth.
	(self expression: aStartNode) == #diverges ifTrue: [ ^ #diverges ].
	limitLiteral := aLimitNode isLiteralNode ifTrue: [ aLimitNode ] ifFalse: [ nil ].
	limitSlot := limitLiteral isNil
		ifTrue: [
			(self expression: aLimitNode) == #diverges ifTrue: [
				self setDepth: depth.
				^ #diverges ].
			[ :slot |
				self emit: #popStoreTemporary a: slot.
				slot ] value: (self hiddenSlot: 'limit' at: aNode) ]
		ifFalse: [ nil ].
	frame := self beginInlined: aBodyBlock paramKind: #binding.
	variable := (frame at: 1) first.
	self emit: #dup.
	self emit: #popBindTemporary a: variable.
	startPc := self pc.
	self emit: #pushTemporary a: variable.
	limitLiteral isNil
		ifTrue: [ self emit: #pushTemporary a: limitSlot ]
		ifFalse: [ self emit: #pushLiteral a: (self literalIndexOf: (self literalValueOf: limitLiteral) key: (self keyOfLiteralNode: limitLiteral) at: limitLiteral) ].
	self emit: #sendSpecial a: (Bytecodes specialSelectorIndexOf: ((aStepNodeOrNil notNil and: [ aStepNodeOrNil value < 0 ]) ifTrue: [ #>= ] ifFalse: [ #<= ])).
	exit := self emitJump: #jumpIfFalse.
	self scope enterLoop.
	flow := self inlinedBody: aBodyBlock frame: frame forEffect: true.
	self scope leaveLoop.
	self endInlined.
	flow == #value ifTrue: [
		self emit: #pushTemporary a: variable.
		self emit: #pushLiteral a: (aStepNodeOrNil isNil
			ifTrue: [ self integerLiteral: 1 at: aNode ]
			ifFalse: [ self literalIndexOf: (self literalValueOf: aStepNodeOrNil) key: (self keyOfLiteralNode: aStepNodeOrNil) at: aStepNodeOrNil ]).
		self emit: #sendSpecial a: (Bytecodes specialSelectorIndexOf: #+).
		self emit: #popBindTemporary a: variable.
		self emitJumpBackwardTo: startPc at: aNode ].
	self setDepth: depth + 1.
	self patchJump: exit at: aNode.
	^ #value
]

{ #category : #'inline forms' }
CodeGenerator >> bind: aBlockNode argsKind: aKind args: anArgs at: aNode [
	"A binding block: the arguments are evaluated (or pushed as the literals of
	valueWithArguments:), bound to immutable slots and the body runs inline."
	| depth frame flow |
	depth := self depth.
	aKind == #expressions
		ifTrue: [
			anArgs do: [ :each |
				(self expression: each) == #diverges ifTrue: [
					self setDepth: depth.
					^ #diverges ] ] ]
		ifFalse: [ anArgs elements do: [ :each | self pushLiteralElement: each of: anArgs ] ].
	frame := self beginInlined: aBlockNode paramKind: #binding.
	(frame at: 1) reverseDo: [ :slot | self emit: #popBindTemporary a: slot ].
	flow := self inlinedBody: aBlockNode frame: frame forEffect: false.
	self endInlined.
	^ flow
]

{ #category : #'inline forms' }
CodeGenerator >> nilTest: aReceiverNode first: firstArm second: secondArmOrNil at: aNode [
	"x ifNil: [a], x ifNotNil: [:y | b] and the two-armed forms, the arms in source order
	(Compiler::nil_test; ADR-004's amendment of slice WS-K90): the receiver, dup pushNil
	sendSpecial == and a jump over the first arm — jumpIfFalse when it is the nil arm, jumpIfTrue
	when it is the not-nil arm —, a jump over the second arm when there is one. A nil arm pops the
	receiver, a not-nil arm binds it to its parameter or pops it, and a missing arm leaves the
	receiver as the answer, as Object >> ifNil: and UndefinedObject >> ifNotNil: answer self. No
	message is sent: the test answers what x == nil answers."
	| jump depth firstFlow jumpToEnd secondFlow |
	(self expression: aReceiverNode) == #diverges ifTrue: [ ^ #diverges ].
	self emit: #dup.
	self emit: #pushNil.
	self emit: #sendSpecial a: (Bytecodes specialSelectorIndexOf: #==).
	jump := self emitJump: ((firstArm at: 2) ifTrue: [ #jumpIfFalse ] ifFalse: [ #jumpIfTrue ]).
	depth := self depth.
	firstFlow := self nilTestArm: firstArm.
	jumpToEnd := (secondArmOrNil notNil and: [ firstFlow == #value ]) ifTrue: [ self emitJump: #jump ] ifFalse: [ nil ].
	self setDepth: depth.
	self patchJump: jump at: aNode.
	secondFlow := secondArmOrNil isNil ifTrue: [ #value ] ifFalse: [ self nilTestArm: secondArmOrNil ].
	jumpToEnd isNil ifFalse: [ self patchJump: jumpToEnd at: aNode ].
	(firstFlow == #value or: [ secondFlow == #value ]) ifTrue: [
		self setDepth: depth.
		^ #value ].
	self setDepth: depth - 1.
	^ #diverges
]

{ #category : #'inline forms' }
CodeGenerator >> nilTestArm: anArm [
	"One arm of nilTest:first:second:at:, entered with the receiver on the stack: a parameter binds
	it (popBindTemporary), else it is popped; the block's value is left (Compiler::nil_test_arm)."
	| frame flow |
	frame := self beginInlined: (anArm at: 1) paramKind: #binding.
	(frame at: 1) isEmpty
		ifTrue: [ self emit: #pop ]
		ifFalse: [ self emit: #popBindTemporary a: (frame at: 1) first ].
	flow := self inlinedBody: (anArm at: 1) frame: frame forEffect: false.
	self endInlined.
	^ flow
]

{ #category : #'inline forms' }
CodeGenerator >> pushLiteralElement: aLiteralNode of: anArrayNode [
	"One element of valueWithArguments:'s literal array pushed as an argument; a limit the
	array's span reports."
	(aLiteralNode isLiteralNode and: [ aLiteralNode kind == #nil ]) ifTrue: [ ^ self emit: #pushNil ].
	(aLiteralNode isLiteralNode and: [ aLiteralNode kind == #true ]) ifTrue: [ ^ self emit: #pushTrue ].
	(aLiteralNode isLiteralNode and: [ aLiteralNode kind == #false ]) ifTrue: [ ^ self emit: #pushFalse ].
	^ self emit: #pushLiteral a: (self literalIndexOf: (self literalValueOf: aLiteralNode) key: (self keyOfLiteralNode: aLiteralNode) at: anArrayNode)
]
