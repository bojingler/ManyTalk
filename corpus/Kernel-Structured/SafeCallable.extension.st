Extension { #name : #SafeCallable }

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: anObject [
	"The entry of one invocation of a parallel collection (ADR-018 F.3, I): the runtime
	materialises the invocation's process here, over the operation's common callable and the
	position's input. The arrival at #callbackStarted comes first — a cancellation the operation
	received before the invocation began is delivered there, before the callback runs (Companion
	§4.5) —, then, for an operation that lends a footprint sequentially, #leaseGranted (its grant
	was made as it was materialised, ADR-018 B.7), then the callback with a fresh private
	environment (§6.8.6)."
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	^ self value: anObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: firstObject with: secondObject [
	"The entry of an invocation taking two arguments: a reduction's two operands (§12.2–12.3), or
	a collection's input and its ChildAuthority."
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	^ self value: firstObject value: secondObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateCallback: firstObject with: secondObject with: thirdObject [
	"The entry of a reduction's invocation whose block also takes its ChildAuthority."
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	^ self value: firstObject value: secondObject value: thirdObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateGovernedBy: anAnswerPlan with: aChildAuthority [
	"As privateGovernedBy:, for a fork whose block takes its ChildAuthority."
	<primitive: #planMarker>
	| counts |
	counts := anAnswerPlan privateCounts.
	^ self value: aChildAuthority
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateGovernedBy: anAnswerPlan callback: anObject [
	"As privateCallback:, for an invocation that anAnswerPlan governs (spec §19.12.6; ADR-041 E, G): my
	activation carries the plan and the counts as that of BlockClosure >> privateGovernedBy: does. The base
	of a closed child, inside a transaction, is an abort boundary, where the plan comes before the
	default action."
	<primitive: #planMarker>
	| counts |
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	counts := anAnswerPlan privateCounts.
	^ self value: anObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateGovernedBy: anAnswerPlan callback: firstObject with: secondObject [
	"As privateCallback:with:, for an invocation that anAnswerPlan governs."
	<primitive: #planMarker>
	| counts |
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	counts := anAnswerPlan privateCounts.
	^ self value: firstObject value: secondObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateGovernedBy: anAnswerPlan callback: firstObject with: secondObject with: thirdObject [
	"As privateCallback:with:with:, for an invocation that anAnswerPlan governs."
	<primitive: #planMarker>
	| counts |
	Checkpoint reach: #callbackStarted.
	self privateLeaseGranted.
	counts := anAnswerPlan privateCounts.
	^ self value: firstObject value: secondObject value: thirdObject
]

{ #category : #'*Kernel-Structured' }
SafeCallable >> privateLeaseGranted [
	"An invocation of an operation that lends a footprint sequentially (BorrowRequest sequential:,
	ADR-018 B.7) arrives at the runtime-internal checkpoint #leaseGranted as it starts — its grant
	was made as it was materialised, once its predecessor had settled and returned; any other
	process passes at once (callbackLeaseGranted). Inside a transaction a member of a family sends
	it inside its own attempt (ADR-020 H.1); any other process there is refused."
	<primitive: #callbackLeaseGranted>
	^ self
]
