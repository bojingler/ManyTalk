Extension { #name : #SafeCallable }

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: anObject [
	"The entry of one invocation of a parallel collection (ADR-018 F.3, I): the runtime
	materialises the invocation's process here, over the operation's common callable and the
	position's input. The arrival at #callbackStarted comes first — a cancellation the operation
	received before the invocation began is delivered there, before the callback runs (Companion
	§4.5) —, then the callback with a fresh private environment (§6.8.6)."
	Checkpoint reach: #callbackStarted.
	^ self value: anObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: firstObject with: secondObject [
	"The entry of an invocation taking two arguments: a reduction's two operands (§12.2–12.3), or
	a collection's input and its ChildAuthority."
	Checkpoint reach: #callbackStarted.
	^ self value: firstObject value: secondObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: firstObject with: secondObject with: thirdObject [
	"The entry of a reduction's invocation whose block also takes its ChildAuthority."
	Checkpoint reach: #callbackStarted.
	^ self value: firstObject value: secondObject value: thirdObject
]
