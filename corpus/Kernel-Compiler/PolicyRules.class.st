"I apply the ManyTalk policy to a ProgramNode tree the permissive Parser accepted (ADR-004,
Consequences; ADR-021 B.1): the rules mt_compiler's code generator enforces on top of the grammar,
with its messages word for word, signalled as a PolicyError naming the rule —

	^ x. y                          #statementAfterReturn    statement after ^ is unreachable: ^ ends the method
	{ 1. ^ 2 }                      #returnInBraceArray      ^ cannot be an element of a brace array
	x true, x nil, x false          #reservedWordSelector    true is a literal, not a selector
	arg := 1, a binding-block parameter or loop variable assigned
	                                #cannotStoreIntoArgument cannot store into argument a: it keeps its value (§6.8.4)
	self := 1 (hand-built trees)    #cannotStoreIntoReservedWord
	<primitive: 60>                 #numberedPrimitive       primitive 60 is numbered; ManyTalk primitives are named
	t := super                      #superAsValue            super can only be the receiver of a message

— walking the tree in the order the code generator compiles it (pragmas, then arguments and
temporaries declared, the initialisers, the statements with a sequence's returns checked before its
statements, a send's selector before its receiver and arguments, a binding block's arguments before
its body), so that the first violation reported is the Rust compiler's. A store into a parameter is
named by its slot kind: a parameter of a real block or of the method is an argument, a parameter of
an inlined binding block ([:b | b := 2] value: 1, valueWithArguments: of a literal array), of an
inlined to:do: body or, since slice WS-K90, of an inlined ifNotNil: arm (x ifNotNil: [:v | v := 2])
is a binding; the exclusion by which a parameter a closure captures inside a
loop makes the form an ordinary send only changes that word, and is left to the back end. The
assign-once rule of plain temporaries (ADR-012 §2) is not mine: a store into a temporary is
BindingRules' decision (slice WS-B6.2), whatever the temporary's form.

check: answers its argument when the tree is acceptable; violationIn: answers the first PolicyError
without signalling it. I hold the scope chain of one check — the names declared, with their slot
kinds — and nothing else; a check is a pure computation over the tree (ADR-009 P8)."
Class {
	#name : #PolicyRules,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'scopes' ],
	#category : 'Kernel-Compiler'
}

{ #category : #checking }
PolicyRules class >> check: aNode [
	"Signal the first violation of the ManyTalk policy in the MethodNode or DoItNode as a
	PolicyError, or answer aNode."
	^ self new checkTree: aNode
]

{ #category : #checking }
PolicyRules class >> violationIn: aNode [
	"The first violation in the tree as an unsignalled PolicyError, or nil."
	^ [ self check: aNode. nil ] on: PolicyError do: [ :error | error return: error ]
]

{ #category : #constants }
PolicyRules class >> inlinedConditionals [
	"The selectors whose literal-block arguments the code generator inlines without parameters."
	^ #(#ifTrue: #ifFalse: #ifTrue:ifFalse: #ifFalse:ifTrue: #and: #or:)
]

{ #category : #constants }
PolicyRules class >> bindingBlockSelectors [
	"The value:-family: a literal block receiver of matching arity is a binding block (ADR-004)."
	^ #(#value #value: #value:value: #value:value:value: #value:value:value:value:)
]

{ #category : #checking }
PolicyRules >> checkTree: aNode [
	"Check a MethodNode or a DoItNode."
	source := aNode source.
	scopes := OrderedCollection new.
	aNode isMethodNode
		ifTrue: [ self checkMethod: aNode ]
		ifFalse: [ self checkDoIt: aNode ].
	^ aNode
]

{ #category : #checking }
PolicyRules >> checkMethod: aMethodNode [
	aMethodNode pragmas do: [ :each | self checkPragma: each ].
	self pushScope.
	aMethodNode arguments do: [ :each | self declare: each as: #argument ].
	self declareTemporaries: aMethodNode temporaries.
	self checkInitialisers: aMethodNode temporaries.
	self checkStatements: aMethodNode statements.
	self popScope
]

{ #category : #checking }
PolicyRules >> checkDoIt: aDoItNode [
	self pushScope.
	self declareTemporaries: aDoItNode temporaries.
	self checkInitialisers: aDoItNode temporaries.
	self checkStatements: aDoItNode statements.
	self popScope
]

{ #category : #checking }
PolicyRules >> checkPragma: aPragmaNode [
	"A numbered primitive is refused: ManyTalk primitives are named and declared (ADR-004)."
	| first |
	aPragmaNode isPrimitive ifFalse: [ ^ self ].
	aPragmaNode arguments isEmpty ifTrue: [ ^ self ].
	first := aPragmaNode arguments first.
	(first isLiteralNode and: [ first kind == #integer ]) ifTrue: [
		self violate: #numberedPrimitive
			problem: 'primitive ' , first text , ' is numbered; ManyTalk primitives are named (<primitive: #name module: #Module>)'
			at: aPragmaNode ]
]

{ #category : #scopes }
PolicyRules >> pushScope [
	scopes add: Dictionary new
]

{ #category : #scopes }
PolicyRules >> popScope [
	scopes removeLast
]

{ #category : #scopes }
PolicyRules >> declare: aVariableNode as: aKind [
	"Declare a name in the innermost scope with its slot kind (#argument, #binding or
	#temporary); a reserved word cannot be declared (Compiler::declare)."
	aVariableNode isReservedWord ifTrue: [
		^ self violate: #cannotStoreIntoReservedWord
			problem: aVariableNode name asString , ' cannot be declared as a variable'
			at: aVariableNode ].
	scopes last at: aVariableNode name put: aKind
]

{ #category : #scopes }
PolicyRules >> declareTemporaries: temporaryNodes [
	temporaryNodes do: [ :each | self declare: each variable as: #temporary ]
]

{ #category : #scopes }
PolicyRules >> kindOf: aSymbol [
	"The slot kind of the innermost declaration of the name, or nil for an undeclared name
	(an instance variable, a class variable or a global, which the back end resolves)."
	scopes reverseDo: [ :each | (each includesKey: aSymbol) ifTrue: [ ^ each at: aSymbol ] ].
	^ nil
]

{ #category : #checking }
PolicyRules >> checkInitialisers: temporaryNodes [
	temporaryNodes do: [ :each | each initialiser isNil ifFalse: [ self checkExpression: each initialiser ] ]
]

{ #category : #checking }
PolicyRules >> checkStatements: anArray [
	"A sequence: nothing follows a ^ (Compiler::check_returns), then every statement."
	self checkReturns: anArray.
	anArray do: [ :each |
		each isReturnNode
			ifTrue: [ self checkExpression: each value ]
			ifFalse: [ self checkExpression: each ] ]
]

{ #category : #checking }
PolicyRules >> checkReturns: anArray [
	"ADR-004."
	1 to: anArray size - 1 do: [ :index |
		(anArray at: index) isReturnNode ifTrue: [
			^ self violate: #statementAfterReturn
				problem: 'statement after ^ is unreachable: ^ ends the method; remove the statement or the ^'
				at: (anArray at: index + 1) ] ]
]

{ #category : #checking }
PolicyRules >> checkExpression: aNode [
	aNode isVariableNode ifTrue: [ ^ self checkVariable: aNode ].
	aNode isAssignmentNode ifTrue: [ ^ self checkAssignment: aNode ].
	aNode isSendNode ifTrue: [ ^ self checkSend: aNode ].
	aNode isCascadeNode ifTrue: [ ^ self checkCascade: aNode ].
	aNode isBlockNode ifTrue: [ ^ self checkBlock: aNode parametersAs: #argument ].
	aNode isBraceArrayNode ifTrue: [ ^ self checkBraceArray: aNode ].
	aNode isReturnNode ifTrue: [ ^ self checkExpression: aNode value ]
]

{ #category : #checking }
PolicyRules >> checkVariable: aVariableNode [
	"super is a receiver, never a value (Compiler::push_variable). ADR-004."
	(aVariableNode isVariableNamed: #super) ifTrue: [
		self violate: #superAsValue
			problem: 'super can only be the receiver of a message; write self for the object'
			at: aVariableNode ]
]

{ #category : #checking }
PolicyRules >> checkAssignment: anAssignmentNode [
	"A store into a reserved word, an argument or a binding is refused before the value is
	looked at (Compiler::assignment)."
	| target kind |
	target := anAssignmentNode variable.
	target isReservedWord ifTrue: [
		^ self violate: #cannotStoreIntoReservedWord problem: 'cannot store into ' , target name asString at: target ].
	kind := self kindOf: target name.
	kind == #argument ifTrue: [ ^ self refuseStoreInto: target as: 'argument' ].
	kind == #binding ifTrue: [ ^ self refuseStoreInto: target as: 'binding (a binding-block parameter, an ifNotNil: parameter or a loop variable)' ].
	self checkExpression: anAssignmentNode value
]

{ #category : #checking }
PolicyRules >> refuseStoreInto: aVariableNode as: aString [
	"ADR-004."
	self violate: #cannotStoreIntoArgument
		problem: 'cannot store into ' , aString , ' ' , aVariableNode name asString , ': it keeps its value (§6.8.4); use a temporary of your own'
		at: aVariableNode
]

{ #category : #checking }
PolicyRules >> checkSelector: aSymbol kind: aKind at: aNode [
	"true, false and nil are literals, not unary selectors (Compiler::check_selector). ADR-004."
	(aKind == #unary and: [ Scanner isLiteralWord: aSymbol ]) ifTrue: [
		self violate: #reservedWordSelector
			problem: aSymbol asString , ' is a literal, not a selector'
			at: aNode ]
]

{ #category : #checking }
PolicyRules >> checkSend: aSendNode [
	"The selector, then the inline form's parts or the receiver and the arguments
	(Compiler::send)."
	self checkSelector: aSendNode selector kind: aSendNode kind at: aSendNode.
	(self checkInlinedSend: aSendNode) ifTrue: [ ^ self ].
	aSendNode isSuperSend ifFalse: [ self checkExpression: aSendNode receiver ].
	aSendNode arguments do: [ :each | self checkExpression: each ]
]

{ #category : #checking }
PolicyRules >> checkInlinedSend: aSendNode [
	"Whether the send is one of the forms the code generator inlines (Compiler::inline_form),
	checked as the generator compiles it: the conditionals and and:/or: with literal blocks
	without parameters, the while-forms and repeat, to:do: with its loop variable a binding,
	to:by:do: with a literal step likewise to any receiver but super,
	the binding blocks of the value:-family and valueWithArguments: of a literal array, and the
	ifNil:-family to any receiver but super, its nil arms without parameters and its not-nil arms
	without or with one, a binding, the arms in source order (slice WS-K90)."
	| selector receiver arguments |
	selector := aSendNode selector.
	receiver := aSendNode receiver.
	arguments := aSendNode arguments.
	(self class inlinedConditionals includes: selector) ifTrue: [
		(arguments allSatisfy: [ :each | self isLiteralBlock: each arity: 0 ]) ifFalse: [ ^ false ].
		self checkExpression: receiver.
		selector == #ifFalse:ifTrue:
			ifTrue: [ arguments reverseDo: [ :each | self checkInlinedBlock: each parametersAs: #binding ] ]
			ifFalse: [ arguments do: [ :each | self checkInlinedBlock: each parametersAs: #binding ] ].
		^ true ].
	(selector == #whileTrue: or: [ selector == #whileFalse: ]) ifTrue: [
		((self isLiteralBlock: receiver arity: 0) and: [ self isLiteralBlock: arguments first arity: 0 ]) ifFalse: [ ^ false ].
		self checkInlinedBlock: receiver parametersAs: #binding.
		self checkInlinedBlock: arguments first parametersAs: #binding.
		^ true ].
	(selector == #whileTrue or: [ selector == #whileFalse or: [ selector == #repeat ] ]) ifTrue: [
		(self isLiteralBlock: receiver arity: 0) ifFalse: [ ^ false ].
		self checkInlinedBlock: receiver parametersAs: #binding.
		^ true ].
	selector == #to:do: ifTrue: [
		(self isLiteralBlock: (arguments at: 2) arity: 1) ifFalse: [ ^ false ].
		self checkExpression: receiver.
		self checkExpression: arguments first.
		self checkInlinedBlock: (arguments at: 2) parametersAs: #binding.
		^ true ].
	(selector == #to:by:do: and: [ aSendNode isSuperSend not ]) ifTrue: [
		((CodeGenerator isLiteralStep: (arguments at: 2)) and: [ self isLiteralBlock: (arguments at: 3) arity: 1 ]) ifFalse: [ ^ false ].
		self checkExpression: receiver.
		self checkExpression: arguments first.
		self checkInlinedBlock: (arguments at: 3) parametersAs: #binding.
		^ true ].
	(self class bindingBlockSelectors includes: selector) ifTrue: [
		(self isLiteralBlock: receiver arity: arguments size) ifFalse: [ ^ false ].
		arguments do: [ :each | self checkExpression: each ].
		self checkInlinedBlock: receiver parametersAs: #binding.
		^ true ].
	selector == #valueWithArguments: ifTrue: [
		| array |
		array := arguments first.
		(array isLiteralArrayNode and: [ self isLiteralBlock: receiver arity: array elements size ]) ifFalse: [ ^ false ].
		self checkInlinedBlock: receiver parametersAs: #binding.
		^ true ].
	((CodeGenerator nilTestSelectors includes: selector) and: [ aSendNode isSuperSend not ]) ifTrue: [
		(self areNilTestArms: arguments of: selector) ifFalse: [ ^ false ].
		self checkExpression: receiver.
		arguments do: [ :each | self checkInlinedBlock: each parametersAs: #binding ].
		^ true ].
	^ false
]

{ #category : #checking }
PolicyRules >> areNilTestArms: arguments of: aSelector [
	"Whether the arguments of an ifNil:-family send are arms the code generator inlines: a nil
	arm a literal block without parameters, a not-nil arm one without or with one (CodeGenerator
	nilArmOf:, notNilArmOf:)."
	| nilArm notNilArm |
	nilArm := [ :each | self isLiteralBlock: each arity: 0 ].
	notNilArm := [ :each | each isBlockNode and: [ each numArgs <= 1 ] ].
	aSelector == #ifNil: ifTrue: [ ^ nilArm value: arguments first ].
	aSelector == #ifNotNil: ifTrue: [ ^ notNilArm value: arguments first ].
	aSelector == #ifNil:ifNotNil: ifTrue: [ ^ (nilArm value: arguments first) and: [ notNilArm value: (arguments at: 2) ] ].
	^ (notNilArm value: arguments first) and: [ nilArm value: (arguments at: 2) ]
]

{ #category : #checking }
PolicyRules >> isLiteralBlock: aNode arity: anInteger [
	^ aNode isBlockNode and: [ aNode numArgs = anInteger ]
]

{ #category : #checking }
PolicyRules >> checkInlinedBlock: aBlockNode parametersAs: aKind [
	"An inlined block's parameters are bindings of the enclosing scope; its temporaries and
	statements are checked like any sequence (Compiler::inlined_statements)."
	^ self checkBlock: aBlockNode parametersAs: aKind
]

{ #category : #checking }
PolicyRules >> checkBlock: aBlockNode parametersAs: aKind [
	"A block's parameters declared as aKind (#argument for a real closure, #binding for an
	inlined block), its temporaries, initialisers and statements."
	self pushScope.
	aBlockNode arguments do: [ :each | self declare: each as: aKind ].
	self declareTemporaries: aBlockNode temporaries.
	self checkInitialisers: aBlockNode temporaries.
	self checkStatements: aBlockNode statements.
	self popScope
]

{ #category : #checking }
PolicyRules >> checkCascade: aCascadeNode [
	"The receiver, then every message's selector and arguments (Compiler::cascade)."
	aCascadeNode isSuperSend ifFalse: [ self checkExpression: aCascadeNode receiver ].
	aCascadeNode messages do: [ :each |
		self checkSelector: each selector kind: each kind at: each.
		each arguments do: [ :argument | self checkExpression: argument ] ]
]

{ #category : #checking }
PolicyRules >> checkBraceArray: aBraceArrayNode [
	"No ^ among the elements (Compiler::brace_array), then the elements. ADR-004."
	aBraceArrayNode elements do: [ :each |
		each isReturnNode ifTrue: [
			^ self violate: #returnInBraceArray
				problem: '^ cannot be an element of a brace array'
				at: each ] ].
	aBraceArrayNode elements do: [ :each | self checkExpression: each ]
]

{ #category : #errors }
PolicyRules >> violate: aRule problem: aString at: aNode [
	"Signal the violation of aRule at aNode's span."
	^ (PolicyError rule: aRule problem: aString start: aNode start end: aNode end in: source) signal
]
