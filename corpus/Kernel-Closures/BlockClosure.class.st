"I am an ordinary closure (spec §6.8.1): code plus the lexical environment of my home activation,
an owned identity object of the process that created me. value and its arity variants evaluate
me synchronously in the invoking process (one primitive, blockValue, dispatching on the sending
method's arity). whileTrue: and friends are real methods for non-literal receivers; the compiler
inlines the literal-block forms, as it inlines a literal block receiver of value:-family messages
(binding blocks, ADR-004).

Crossing an execution boundary as code uses my compiled block's capture manifest (§6.8.3); as
data I am rejected (§6.8.11) unless converted first with asSafeCallableSnapshotting:, which
constructs a SafeCallable (§6.9) and rejects a lexical non-local return anywhere in my body."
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
BlockClosure >> compiledBlock [
	"The CompiledBlock whose code I run."
	<primitive: #blockCompiledBlock>
	self primitiveFailed
]

{ #category : #accessing }
BlockClosure >> captureManifest [
	^ self compiledBlock captureManifest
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
BlockClosure >> asSafeCallableSnapshotting: bindingNames [
	"Construct a SafeCallable from the receiver (§6.9.3, §6.9.9): immutable bindings are copied
	after validation, the mutable cells named in bindingNames (an Array of Symbols resolved
	against the capture manifest) are snapshotted, any other mutable cell, captured source
	closure, borrowed binding, lease, capability or context is rejected, as is a lexical
	non-local return in the receiver's body (§6.9.6). The handle is established as one
	operation or not at all; failure is InvalidCapture."
	<primitive: #safeCallableCreate>
	^ InvalidCapture signal: 'the block cannot be made a safe callable with plan ', bindingNames printString
]

{ #category : #converting }
BlockClosure >> asSafeCallable [
	^ self asSafeCallableSnapshotting: #()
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
