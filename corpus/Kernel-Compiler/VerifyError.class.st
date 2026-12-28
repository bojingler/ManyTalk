"I am the BytecodeVerifier's rejection of a MethodModel (ADR-005; ADR-021 B.1), the mirror of
mt_bytecode::verifier::VerifyError: the rule violated (kind, the Symbol of the VerifyErrorKind
variant — #Header, #Decode, #LiteralIndex, #LiteralKind, #Count, #TemporaryIndex, #ReceiverVariableIndex,
#OuterScope, #JumpTarget, #StackUnderflow, #StackOverflow, #InconsistentStackDepth,
#FallsOffEnd, #ImmutableStore, #InvalidBind, #InvalidReturn, #NonLocalReturnFlag, #Manifest), the
pc of the instruction concerned or nil, the path of literal indices from the method to the block
the error is in ('0/1', empty for the method's own code) and what went wrong (problem). My
messageText is the Rust error's Display: `Kind in block 0/1 at pc 3: problem`, the words a
CompileError of kind #verifier and compiledMethodAssemble's CompilationError carry. The verifier
signals me to stop at the first error and answers me unsignalled from verify:instanceVariables:
(as PolicyRules violationIn: does); an Error with a typed escape schema, reference-free."
Class {
	#name : #VerifyError,
	#superclass : #Error,
	#instVars : [ 'kind', 'pc', 'path', 'problem' ],
	#escapeSchema : { #tag : #VerifyError, #delivery : #typed, #fields : { #messageText : #immutableText, #kind : #completedValue, #pc : #completedValue, #path : #immutableText, #problem : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
VerifyError class >> kind: aSymbol pc: anIntegerOrNil path: aPathString problem: aString [
	"An unsignalled rejection; the caller sends signal."
	^ self new setKind: aSymbol pc: anIntegerOrNil path: aPathString problem: aString
]

{ #category : #constants }
VerifyError class >> kinds [
	"Every rule, in VerifyErrorKind's order."
	^ #(#Header #Decode #LiteralIndex #LiteralKind #Count #TemporaryIndex #ReceiverVariableIndex #OuterScope #JumpTarget #StackUnderflow #StackOverflow #InconsistentStackDepth #FallsOffEnd #ImmutableStore #InvalidBind #InvalidReturn #NonLocalReturnFlag #Manifest)
]

{ #category : #initialization }
VerifyError >> setKind: aSymbol pc: anIntegerOrNil path: aPathString problem: aString [
	kind := aSymbol.
	pc := anIntegerOrNil.
	path := aPathString.
	problem := aString.
	messageText := [ :builder |
		builder nextPutAll: aSymbol asString.
		aPathString isEmpty ifFalse: [ builder nextPutAll: ' in block '; nextPutAll: aPathString ].
		anIntegerOrNil isNil ifFalse: [ builder nextPutAll: ' at pc '; print: anIntegerOrNil ].
		builder nextPutAll: ': '; nextPutAll: aString.
		builder contents ] value: StringBuilder new
]

{ #category : #accessing }
VerifyError >> kind [
	"The rule violated, a Symbol named after the VerifyErrorKind variant."
	^ kind
]

{ #category : #accessing }
VerifyError >> pc [
	"The instruction's offset within its code unit, or nil when the error concerns none."
	^ pc
]

{ #category : #accessing }
VerifyError >> path [
	"The literal indices from the method to the block the error is in, joined with /; empty for
	the method's own code."
	^ path
]

{ #category : #accessing }
VerifyError >> problem [
	"What went wrong, without the kind and position."
	^ problem
]

{ #category : #accessing }
VerifyError >> description [
	^ messageText
]

{ #category : #accessing }
VerifyError >> signalerText [
	"None beside the description: my messageText is my whole description, which a report shows
	without my class's name (PackageManager's refusals, ToolSession's failure texts; slice
	WS-L1a)."
	^ nil
]

{ #category : #printing }
VerifyError >> printOn: aStream [
	aStream nextPutAll: 'VerifyError('; nextPutAll: messageText; nextPut: $)
]
