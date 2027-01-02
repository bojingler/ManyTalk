"I am an ordinary closure (spec §6.8.1): code plus the lexical environment of my home activation,
an owned identity object of the process that created me. My slots are written by the runtime
alone, so I stay bound to the compiled block, the home activation and the receiver I was made
over, and my copy to the same ones (§6.8.1, §28.2; a closure grants no authority over another
activation): a reflective store into them (basicAt:put:, instVarAt:put:) signals
OwnershipError, and no method a closure runs stores into an instance variable — not one of mine,
of IdentityObject's or of Object's, nor one a super send reaches —, since none of us declares
one and a method is installed only in the class it was compiled for or a subclass of it (§28.3;
D141). value and its arity variants evaluate me synchronously in the invoking process (one
primitive, blockValue, dispatching on the sending method's arity). whileTrue: and friends are
real methods for non-literal receivers; the compiler inlines the literal-block forms. A literal
block that is sent value is no such form: I am made, and evaluated as an activation of my own (§28.1).

Crossing an execution boundary as code uses my compiled block's capture manifest (§6.8.3); as
data I am rejected (§6.8.11) unless converted first with asSafeCallable or asSafeCallableUnder:
(a CapturePlan naming the var cells to snapshot, ADR-013), which construct a SafeCallable (§6.9)
and reject a lexical non-local return anywhere in my body.

I am clean (ADR-T01 F row H10; decision T18) when nothing but my captured values
ties me to my home activation: my code and every block nested in it refer to no self, super,
instance or class-side variable and no thisContext, capture no var cell of an outer scope and
make no non-local return; cleanRefusal names the first reason that holds, or answers nil, and
isClean tests it. A clean closure taken apart, cleanParts, is a read-only { homeMethod.
blockIndex. copiedValues } — the CompiledMethod my block belongs to, my block's index among its
blocks (CompiledMethod >> blocks) and my captured values in my manifest's order of immutable
bindings —, and CompiledMethod >> cleanBlockAt:copying: makes an equal closure from those parts,
in this process or in another actor that finds the method by its class and selector. TESSERA
ships a block request so (TESSERA §1.2, edition 18 R2's block value)."
Class {
	#name : #BlockClosure,
	#superclass : #IdentityObject,
	#category : 'Kernel-Closures'
}

{ #category : #evaluating }
BlockClosure >> value [
	<primitive: #blockValue>
	^ self numArgsError: 0
]

{ #category : #evaluating }
BlockClosure >> value: anObject [
	<primitive: #blockValue>
	^ self numArgsError: 1
]

{ #category : #evaluating }
BlockClosure >> value: firstObject value: secondObject [
	<primitive: #blockValue>
	^ self numArgsError: 2
]

{ #category : #evaluating }
BlockClosure >> value: firstObject value: secondObject value: thirdObject [
	<primitive: #blockValue>
	^ self numArgsError: 3
]

{ #category : #evaluating }
BlockClosure >> value: firstObject value: secondObject value: thirdObject value: fourthObject [
	<primitive: #blockValue>
	^ self numArgsError: 4
]

{ #category : #evaluating }
BlockClosure >> valueWithArguments: anArray [
	<primitive: #blockValueWithArguments>
	^ self numArgsError: anArray size
]

{ #category : #evaluating }
BlockClosure >> cull: anObject [
	"Evaluate with anObject if the receiver takes an argument, without it otherwise."
	^ self numArgs = 0 ifTrue: [ self value ] ifFalse: [ self value: anObject ]
]

{ #category : #evaluating }
BlockClosure >> cull: firstObject cull: secondObject [
	self numArgs = 0 ifTrue: [ ^ self value ].
	self numArgs = 1 ifTrue: [ ^ self value: firstObject ].
	^ self value: firstObject value: secondObject
]

{ #category : #accessing }
BlockClosure >> numArgs [
	<primitive: #blockNumArgs>
	self primitiveFailed
]

{ #category : #accessing }
BlockClosure >> argumentCount [
	"ANSI's name for numArgs (§5.4.1)."
	^ self numArgs
]

{ #category : #assertions }
BlockClosure >> assert [
	"Signal an AssertionFailure unless the receiver answers true."
	self assert: self
]

{ #category : #accessing }
BlockClosure >> home [
	"The activation of the method that I am written in, a Context, which may have ended, for the process
	that has made me. For another process, and where I was made in the body of a child, a
	HomeDescriptor, which only tells the method (§6.8.11)."
	^ self primHome ifNil: [ HomeDescriptor ofBlock: self compiledBlock ]
]

{ #category : #private }
BlockClosure >> primHome [
	"My home, or nil where it isn't this process's."
	<primitive: #blockHome>
	self primitiveFailed
]

{ #category : #accessing }
BlockClosure >> variableNames [
	"The names of the variables that I use of the scopes around me, Symbols: those that I can't store into first. They are the code's, so everybody may ask."
	| manifest |
	manifest := self captureManifest.
	^ manifest immutableBindingNames , manifest mutableCellNames
]

{ #category : #accessing }
BlockClosure >> variableNamed: aName [
	"What that variable holds now. InvalidArgument without one, and OwnershipError for another process than the one that has made me (§6.8.11)."
	| index |
	index := self variableNames indexOf: aName asSymbol.
	index = 0 ifTrue: [ ^ InvalidArgument signal: 'the block uses no variable ' , aName asString , ' of the scopes around it' ].
	^ self primVariableAt: index
]

{ #category : #private }
BlockClosure >> primVariableAt: anInteger [
	<primitive: #blockVariableAt>
	self primitiveFailed
]

{ #category : #accessing }
BlockClosure >> compiledBlock [
	"The CompiledBlock whose code I run."
	<primitive: #blockCompiledBlock>
	self primitiveFailed
]

{ #category : #accessing }
BlockClosure >> captureManifest [
	^ self compiledBlock captureManifest
]

{ #category : #'clean blocks' }
BlockClosure >> cleanRefusal [
	"nil when I am clean; otherwise the Symbol of the first reason I am not, in this order:
	#receiver (I or a block nested in me refer to self, super or an instance variable),
	#classVariable (to a class-side variable), #thisContext, #mutableCell (I capture a var cell
	of an outer scope), #nonLocalReturn (a ^); #notARuntimeBlock for a closure over a block or a
	context the runtime did not make (ADR-T01 F row H10)."
	<primitive: #blockCleanRefusal>
	self primitiveFailed
]

{ #category : #'clean blocks' }
BlockClosure >> isClean [
	"Whether cleanParts takes me apart (ADR-T01 F row H10)."
	^ self cleanRefusal isNil
]

{ #category : #'clean blocks' }
BlockClosure >> cleanParts [
	"A fresh read-only Array { homeMethod. blockIndex. copiedValues }: the CompiledMethod my block
	belongs to, my block's index among its blocks (CompiledMethod >> blocks, from 1) and a fresh
	read-only Array of the values I captured, in the order of my manifest's immutable bindings
	(captureManifest immutableBindings: by scope level, then slot). CompiledMethod >>
	cleanBlockAt:copying: rebuilds me from them. Whether the values may cross a boundary is the
	caller's affair. CleanBlockError naming why when I am not clean (ADR-T01 F row H10)."
	<primitive: #blockCleanParts>
	^ CleanBlockError signalReason: (self cleanRefusal ifNil: [ #notARuntimeBlock ])
]

{ #category : #controlling }
BlockClosure >> whileTrue: aBlock [
	[ self value ] whileTrue: [ aBlock value ]
]

{ #category : #controlling }
BlockClosure >> whileFalse: aBlock [
	[ self value ] whileFalse: [ aBlock value ]
]

{ #category : #controlling }
BlockClosure >> whileTrue [
	[ self value ] whileTrue
]

{ #category : #controlling }
BlockClosure >> whileFalse [
	[ self value ] whileFalse
]

{ #category : #controlling }
BlockClosure >> repeat [
	[ self value. true ] whileTrue
]

{ #category : #converting }
BlockClosure >> asSafeCallable [
	"Construct a SafeCallable from the receiver without a plan (§6.9.3, §6.9.9): every binding
	it captures is an immutable binding (ADR-012), copied after validation for repeated
	sharing; a mutable cell needs asSafeCallableUnder:. InvalidCapture otherwise, before any
	handle exists."
	<boundaryBlock: 0 kind: #independent>
	^ self privateSafeCallableUnder: #()
]

{ #category : #converting }
BlockClosure >> asSafeCallableUnder: aPlan [
	"Construct a SafeCallable from the receiver under aPlan (ADR-013: anything that answers
	asCapturePlan — a CapturePlan, or the shorthand Array of Symbols naming var cells):
	immutable bindings are copied after validation, the mutable cells the plan names are
	snapshotted into the template (§6.9.3–6.9.4), and any other mutable cell, captured source
	closure, borrowed binding, lease, capability or context is rejected, as is a lexical
	non-local return in the receiver's body (§6.9.6), and a plan name the capture manifest does
	not have. A safe callable is no child: a plan with borrow or allocation requests, an answer
	plan or supervision is InvalidCapture before construction (CapturePlan >> asCallablePlan,
	§4.21.2, §19.12.6, §19.12.8). The handle is established as one operation or not at all."
	<boundaryBlock: 0 kind: #independent>
	^ self privateSafeCallableUnder: aPlan asCapturePlan asCallablePlan
]

{ #category : #private }
BlockClosure >> privateSafeCallableUnder: aCapturePlan [
	"The safeCallableCreate primitive (§6.9.9): resolve aCapturePlan — a CapturePlan, or the
	empty Array of the plain form — against the receiver's capture manifest (ADR-011 D.1),
	validate the captures, record them in an immutable template and allocate the handle; any
	rejection fails into InvalidCapture."
	<primitive: #safeCallableCreate>
	^ InvalidCapture signal: 'the block cannot be made a safe callable under ', aCapturePlan printString
]

{ #category : #testing }
BlockClosure >> isBlock [
	^ true
]

{ #category : #private }
BlockClosure >> numArgsError: anInteger [
	^ self error: 'This block accepts ', self numArgs printString, ' argument(s), but was called with ', anInteger printString
]

{ #category : #printing }
BlockClosure >> printOn: aStream [
	aStream nextPutAll: 'a BlockClosure/'; print: self numArgs
]
