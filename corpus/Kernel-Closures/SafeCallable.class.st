"I am a runtime-protected, repeatedly shareable handle to code plus an immutable capture
template (spec §6.9). I am constructed from a block with asSafeCallable, or asSafeCallableUnder:
with a CapturePlan naming the var cells to snapshot (ADR-013; snapshot entries only), and
invoked with value, value:, value:value:, value:value:value: or valueWithArguments:, always
synchronously in the invoking process (§6.9.5): the invocation uses the caller's dynamic
bindings, handlers, process-local state, cancellation state, transaction domain, allocation
domain and authority; it creates no child, scope, transaction or turn. Each invocation gets a
fresh private environment initialised from my template (§6.9.4); assignments never reach the
template, the source cells or other invocations. When my template holds immutable bindings only
— no snapshotted cell, nothing an invocation may assign — the runtime builds that environment
once, read-only, with the template, and every invocation runs in it (§6.8.2: logically separate,
physically one; ADR-011 D.1's amendment of slice WS-K91): invoking me then allocates nothing.

My protected representation (§6.9.2) holds no source closure, activation, handler stack or
continuation; reflection exposes my arity and capture names only (§6.9.7). Shareability is not
purity: my body may mutate, allocate, signal or suspend wherever that is otherwise permitted
(§6.9.8)."
Class {
	#name : #SafeCallable,
	#superclass : #IdentityObject,
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
SafeCallable class >> new [
	^ self shouldNotImplement
]

{ #category : #evaluating }
SafeCallable >> value [
	<primitive: #safeCallableValue>
	^ self numArgsError: 0
]

{ #category : #evaluating }
SafeCallable >> value: anObject [
	<primitive: #safeCallableValue>
	^ self numArgsError: 1
]

{ #category : #evaluating }
SafeCallable >> value: firstObject value: secondObject [
	<primitive: #safeCallableValue>
	^ self numArgsError: 2
]

{ #category : #evaluating }
SafeCallable >> value: firstObject value: secondObject value: thirdObject [
	<primitive: #safeCallableValue>
	^ self numArgsError: 3
]

{ #category : #evaluating }
SafeCallable >> valueWithArguments: anArray [
	<primitive: #safeCallableValueWithArguments>
	^ self numArgsError: anArray size
]

{ #category : #converting }
SafeCallable >> asSafeCallable [
	"I am already a safe callable: a protocol that takes a block or a callable converts either
	with asSafeCallable (SequenceableCollection >> parallelSort:)."
	^ self
]

{ #category : #accessing }
SafeCallable >> numArgs [
	<primitive: #safeCallableNumArgs>
	self primitiveFailed
]

{ #category : #accessing }
SafeCallable >> captureNames [
	"The names of the captured bindings in my template, as an Array of Symbols (§6.9.7)."
	<primitive: #safeCallableCaptureNames>
	self primitiveFailed
]

{ #category : #private }
SafeCallable >> numArgsError: anInteger [
	^ self error: 'This callable accepts ', self numArgs printString, ' argument(s), but was called with ', anInteger printString
]

{ #category : #printing }
SafeCallable >> printOn: aStream [
	aStream nextPutAll: 'a SafeCallable/'; print: self numArgs
]

{ #category : #copying }
SafeCallable >> deepCopyInto: copies [
	"A safe callable is a protocol object: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
SafeCallable >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
