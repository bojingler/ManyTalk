"I enforce the assign-once rule of plain temporaries (ADR-012 §2; ADR-021 B.1), the mirror of
mt_compiler::bindings — the analysis that decides, per declared temporary, whether it is a mutable
cell (TempDecl kind #temporary), an assign-once binding bound by one statement of its own scope, an
initialised binding (both #binding), or a violation of the rule. Under the package policy
#temporaries : #immutable a plain | x | must satisfy three rules: exactly one assignment statement
`x := expr` among its scope's own statements and no other assignment anywhere (a second statement
#reassignedBinding, an assignment inside any block nested in the scope — inlined or not —
#assignmentInsideBlock, an assignment that is not a statement of its own #assignmentInExpression);
every read, in the scope or in a nested block, after the end of that statement (#useBeforeAssignment,
or #captureBeforeAssignment inside a nested block, which would capture nil); and at least one
assignment (#unassignedBinding). An initialised binding | x := expr | is bound at the end of its
initialiser under both policies: any assignment to it is #reassignedBinding or
#assignmentInsideBlock, and a read in its own or an earlier initialiser is a use before
assignment. A | var x | cell has no restriction; under #classic every plain temporary is such a
cell (one branch, B.6); the variable a primitive's error: keyword names is a cell too. Every
message names the fix (declare | var x |), word for word the Rust compiler's, as a PolicyError.

analyse:policy: walks a MethodNode or DoItNode with lexical shadowing (a nested block's own
parameters and temporaries hide outer ones; a parameter shadows and is not analysed), recording
every read and assignment of each declared temporary with its span and whether it lies in a nested
block, and decides the verdicts (BindingReport). The code generator reads the kinds through
isBinding: and isBoundByStatement:, and MethodCompiler reports firstViolation — the first in source
order — after code generation succeeded, as mt_compiler's check_bindings does, so that an
undeclared or duplicate variable and the policy errors of the generator come first. The rule is
syntactic and local to one method, so this analysis and the Rust one agree, which the fixpoint (B.4)
proves; the inlining exclusions that follow from it (a re-executed inlined block whose binding a
closure captures compiles as an ordinary send) are the CodeGenerator's (rebindsCapturedBinding:)."
Class {
	#name : #BindingRules,
	#superclass : #IdentityObject,
	#instVars : [ 'policy', 'source', 'declarations', 'frames', 'byStart' ],
	#category : 'Kernel-Compiler'
}

{ #category : #analysing }
BindingRules class >> analyse: aNode policy: aSymbol [
	"The analysis of a MethodNode or DoItNode under the temporaries policy #immutable or
	#classic (bindings::analyse_method, analyse_doit)."
	^ self new analyse: aNode policy: aSymbol
]

{ #category : #constants }
BindingRules class >> policies [
	"The two temporaries policies of ADR-012 §6."
	^ #(#immutable #classic)
]

{ #category : #analysing }
BindingRules class >> primitiveErrorVariableOf: pragmaNodes [
	"The variable the error: keyword of a primitive: pragma names, as a Symbol, or nil
	(bindings::primitive_error_variable)."
	| pragma parts |
	pragma := pragmaNodes detect: [ :each | each isPrimitive ] ifNone: [ ^ nil ].
	parts := PragmaModel keywordPartsOf: pragma selector.
	1 to: (parts size min: pragma arguments size) do: [ :index |
		| argument |
		argument := pragma arguments at: index.
		((parts at: index) = 'error:' and: [ argument isLiteralNode and: [ argument kind == #symbol and: [ argument value asString notEmpty ] ] ])
			ifTrue: [ ^ argument value ] ].
	^ nil
]

{ #category : #analysing }
BindingRules >> analyse: aNode policy: aSymbol [
	(self class policies includes: aSymbol) ifFalse: [ ^ self error: 'unknown temporaries policy ' , aSymbol printString ].
	policy := aSymbol.
	source := aNode source.
	declarations := OrderedCollection new.
	frames := OrderedCollection new.
	aNode isMethodNode
		ifTrue: [
			self scopeOf: aNode arguments temporaries: aNode temporaries statements: aNode statements
				exempt: (self class primitiveErrorVariableOf: aNode pragmas) ]
		ifFalse: [ self scopeOf: #() temporaries: aNode temporaries statements: aNode statements exempt: nil ].
	byStart := Dictionary new.
	declarations do: [ :each |
		each decideIn: source.
		byStart at: each declarationStart put: each ].
	^ self
]

{ #category : #accessing }
BindingRules >> policy [
	^ policy
]

{ #category : #accessing }
BindingRules >> reports [
	"Every declared temporary's BindingReport, in declaration (source) order."
	^ declarations asArray
]

{ #category : #accessing }
BindingRules >> reportOf: aTemporaryNode [
	"The report of a declaration, found by the span of its name, or nil."
	^ byStart at: aTemporaryNode variable start ifAbsent: [ nil ]
]

{ #category : #accessing }
BindingRules >> verdictOf: aTemporaryNode [
	"#cell, #bound, #initialised, #violation, or nil for a declaration the analysis does not know."
	| report |
	report := self reportOf: aTemporaryNode.
	^ report isNil ifTrue: [ nil ] ifFalse: [ report verdict ]
]

{ #category : #testing }
BindingRules >> isBinding: aTemporaryNode [
	"Whether the temporary compiles to an immutable binding slot; a violation is a cell, which
	the generator compiles and the compiler reports afterwards."
	| report |
	report := self reportOf: aTemporaryNode.
	^ report notNil and: [ report isBinding ]
]

{ #category : #testing }
BindingRules >> isBoundByStatement: aTemporaryNode [
	"Whether the temporary is an assign-once binding bound by its one assignment statement."
	| report |
	report := self reportOf: aTemporaryNode.
	^ report notNil and: [ report isBoundByStatement ]
]

{ #category : #testing }
BindingRules >> hasBindings [
	"Whether any declared temporary is a binding (the inlining exclusions need a check only
	then)."
	^ declarations anySatisfy: [ :each | each isBinding ]
]

{ #category : #accessing }
BindingRules >> violations [
	"Every violation as an unsignalled PolicyError, in source order of the offending span."
	^ ((declarations select: [ :each | each isViolation ]) collect: [ :each | each violation ])
		asArray sorted: [ :a :b | a start < b start or: [ a start = b start and: [ a end <= b end ] ] ]
]

{ #category : #accessing }
BindingRules >> firstViolation [
	"The violation the compiler reports: the first in source order, or nil."
	| violations |
	violations := self violations.
	^ violations isEmpty ifTrue: [ nil ] ifFalse: [ violations first ]
]

{ #category : #walking }
BindingRules >> currentFrame [
	^ frames size - 1
]

{ #category : #walking }
BindingRules >> resolve: aSymbol [
	"The report of the innermost visible declaration of the name, or nil: for an undeclared
	name, or for a parameter, which shadows but is not analysed."
	frames reverseDo: [ :frame |
		frame reverseDo: [ :each | (each key == aSymbol) ifTrue: [ ^ each value ] ] ].
	^ nil
]

{ #category : #walking }
BindingRules >> record: aVariableNode kind: aKind start: aStart end: anEnd [
	| report |
	report := self resolve: aVariableNode name.
	report isNil ifTrue: [ ^ self ].
	report recordEvent: aKind start: aStart end: anEnd nested: self currentFrame > report frame
]

{ #category : #walking }
BindingRules >> scopeOf: parameterNodes temporaries: temporaryNodes statements: statementNodes exempt: exemptOrNil [
	"A scope: parameters, the temporaries bar (initialisers in declaration order, all names
	visible), then the statements (Walker::scope)."
	| frame names var followsInitialiser |
	frame := frames size.
	names := OrderedCollection new.
	parameterNodes do: [ :each | names add: each name -> nil ].
	followsInitialiser := false.
	temporaryNodes do: [ :each |
		| form candidate report |
		form := each form == #cell ifTrue: [ #var ] ifFalse: [ each form == #initialised ifTrue: [ #initialised ] ifFalse: [ #plain ] ].
		candidate := form == #plain and: [ policy == #immutable and: [ exemptOrNil ~~ each name ] ].
		report := BindingReport
			name: each name
			declarationStart: each variable start
			declarationEnd: each variable end
			form: form
			candidate: candidate
			boundAt: (each initialiser isNil ifTrue: [ nil ] ifFalse: [ each initialiser end ])
			followsInitialiser: followsInitialiser
			frame: frame.
		declarations add: report.
		names add: each name -> report.
		followsInitialiser := form == #initialised ].
	frames addLast: names.
	temporaryNodes do: [ :each | each initialiser isNil ifFalse: [ self expression: each initialiser ] ].
	statementNodes do: [ :each |
		each isAssignmentNode
			ifTrue: [
				self expression: each value.
				self record: each variable kind: #assignmentStatement start: each start end: each end ]
			ifFalse: [
				each isReturnNode
					ifTrue: [ self expression: each value ]
					ifFalse: [ self expression: each ] ] ].
	frames removeLast
]

{ #category : #walking }
BindingRules >> block: aBlockNode [
	self scopeOf: aBlockNode arguments temporaries: aBlockNode temporaries statements: aBlockNode statements exempt: nil
]

{ #category : #walking }
BindingRules >> expression: aNode [
	aNode isLiteralNode ifTrue: [ ^ self ].
	aNode isLiteralArrayNode ifTrue: [ ^ self ].
	aNode isVariableNode ifTrue: [ ^ self record: aNode kind: #read start: aNode start end: aNode end ].
	aNode isAssignmentNode ifTrue: [
		self expression: aNode value.
		^ self record: aNode variable kind: #assignmentExpression start: aNode start end: aNode end ].
	aNode isSendNode ifTrue: [
		aNode isCascadeMessage ifFalse: [ self expression: aNode receiver ].
		^ aNode arguments do: [ :each | self expression: each ] ].
	aNode isCascadeNode ifTrue: [
		self expression: aNode receiver.
		^ aNode messages do: [ :message | message arguments do: [ :each | self expression: each ] ] ].
	aNode isBlockNode ifTrue: [ ^ self block: aNode ].
	aNode isBraceArrayNode ifTrue: [
		^ aNode elements do: [ :each | each isReturnNode ifTrue: [ self expression: each value ] ifFalse: [ self expression: each ] ] ].
	aNode isReturnNode ifTrue: [ ^ self expression: aNode value ]
]
