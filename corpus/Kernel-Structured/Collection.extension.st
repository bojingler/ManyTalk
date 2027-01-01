Extension { #name : #Collection }

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollect: aBlock [
	"Evaluate aBlock once per element, each invocation a structured child of the current
	process, and answer an Array of the results in input-position order (spec §11.4; ADR-018
	F.1). The positions follow do:, snapshot at admission (§11.2); the callbacks' captures are
	validated once, each invocation gets private cells (§6.8.6); a callback's ^ is CannotReturn,
	a child failure (§11.5). Any failure delivers a CollectionFailure, a cancellation delivers
	cancellation without a partial result (§11.6). An empty receiver runs no callback and answers
	an empty Array, and is refused for whatever would refuse a receiver of one element: a capture,
	the plan, the selected allocation domain (§11.2). Inside a transaction each invocation is a
	closed child transaction, a member of a family whose outcomes the transaction establishes in
	input order: its writes and allocations join the transaction when it is established and are
	published by the outer commit, a failed or cancelled invocation's are discarded (§20.1–20.10;
	ADR-020 H). Later invocations run ahead of their predecessors' establishment as candidates, up
	to manytalk --speculation-window positions (16 by default; 0 runs them one after another): each
	is validated at its turn against what its predecessors did and runs again when they contradict
	what it read, so the outcome is the one of input order (ADR-020 J.2–J.3). A plan that lends or
	issues authority grants it there transaction-locally, for the transaction, each invocation's
	grants returned at its establishment (ADR-020 H.2, I.6).

	A result is examined, what it reaches is not (§4.21.5, §7.5). An object of a region that the
	callback created is refused as a result, and wrapping it only makes the refusal late:

		direct := items parallelCollect: [ :item |
			OwnedRegion create allocateDuring: [ Widget on: item ] ].
		wrapped := items parallelCollect: [ :item |
			{ OwnedRegion create allocateDuring: [ Widget on: item ] } ].

	direct signals CollectionFailure, a BoundaryViolation at each position that failed. wrapped succeeds, and
	every access to a widget is an OwnershipError for good: its region ended with the callback. It
	is not an AccessSuspended, which a retry can cure. Write instead: no region, so that the widget
	lies under the callback's default allocation lease and is the invoker's; or
	parallelCollectTransfer: with TransferResult build:, which examines every member of a unit; or
	answer a completed value (§33.6; Example39WrappedPrivateResult).

	While a shared region is selected, the result collection is an object of that region, and holds only what may be
	shared (§4.21.2): another element is a BoundaryViolation at its position. A callback that answers a mutable object
	allocates it in the region, with allocateDuring: of its own."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collect plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollect: aBlock under: aPlan [
	"parallelCollect: under one plan (ADR-013): snapshots, a borrow or allocation request for
	every invocation, or a disjoint plan giving footprint i to position i (§4.16.3)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collect plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollect: aBlock answering: anAnswerPlan [
	"parallelCollect:, each invocation governed by anAnswerPlan on its own (spec §19.12.6; ADR-041 G):
	where an exception finds no handler in the callback, the first applicable entry of the plan is
	applied and that invocation goes on, while its siblings run and the invoker runs nothing. An
	argument of the plan that may not enter an invocation is BoundaryViolation before any callback, for
	an empty receiver too."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollect: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectSupervised: aBlock [
	"parallelCollect: supervised by the current process (§19.12.8, §19.12.12): when nobody handles an
	exception in a callback and restarts are on offer, the callback waits, and RestartOffered is
	signalled around the operation:

		[ files parallelCollectSupervised: [ :file | self load: file ] ]
			on: RestartOffered
			do: [ :offered | offered answer: #skipFile ]

	A handler that does not answer but returns ends the operation: the other callbacks are cancelled
	and settled first. Refused inside a transaction (TransactionEffectError)."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollect: aBlock under: CapturePlan supervised
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelDo: aBlock [
	"Evaluate aBlock once per element in parallel structured children and answer the receiver
	once every invocation has succeeded (§11.6; ADR-018 F.1). Inside a transaction its invocations
	are closed child transactions, as parallelCollect:'s (§20.1; ADR-020 H)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #do plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelDo: aBlock under: aPlan [
	"parallelDo: under one plan (ADR-013)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #do plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelDo: aBlock answering: anAnswerPlan [
	"parallelDo:, each invocation governed by anAnswerPlan (parallelCollect:answering:)."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelDo: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectTransfer: aBlock [
	"Evaluate aBlock once per element, each answering a TransferResult, and answer an Array of
	the claimed roots in input order: after every callback succeeded, every unit leaves escrow
	for the invoker's domain at once, all or none (§11.9; ADR-018 F.5). Refused inside a
	transaction, its empty input included, with TransactionEffectError: region construction,
	escrow publication and the handoff are no closed-child merge (§11.9.6; ADR-020 H.7).
	The Array is allocated in the selected allocation domain, so I am refused before any callback,
	for empty input too, where that domain cannot hold the roots (§11.9.9): in a selected shared
	region or explicit allocation lease with BoundaryViolation, in a region that is sealed
	(RegionSealed), was handed over (OwnershipError) or is lent as a whole (AccessSuspended).
	Select a region of the invoker's own around me, or use parallelCollect:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collectTransfer plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectTransfer: aBlock under: aPlan [
	"parallelCollectTransfer: under one plan (ADR-013)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collectTransfer plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectTransfer: aBlock answering: anAnswerPlan [
	"parallelCollectTransfer:, each invocation governed by anAnswerPlan (parallelCollect:answering:)."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollectTransfer: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduceFixed: aBlock initial: anObject [
	"Reduce the leaves anObject, then the elements in order, pairwise left to right — an
	unpaired last element promoted — over a tree independent of the worker count, and answer
	its root (§12.3; ADR-018 F.6). An empty receiver answers anObject itself, which must be
	admissible to a combining invocation all the same (§11.2). Inside a transaction each combining invocation is a closed child
	transaction, established in the tree's left-to-right postorder (§12.5, §20.1; ADR-020 H.1); a
	node starts once its two operands are established results, ahead of unrelated earlier nodes
	within the speculation window (ADR-020 K.4, J.2).

	An operand and the answer are examined, what they reach is not, as a result of
	parallelCollect:, whose comment gives the forms to write instead (§4.21.5, §33.6):

		[ :left :right | OwnedRegion create allocateDuring: [ Sum of: left and: right ] ]
		[ :left :right | { OwnedRegion create allocateDuring: [ Sum of: left and: right ] } ]

	The first fails its node with BoundaryViolation, and the reduction with ReductionFailure. The
	second succeeds, and whoever opens the array, the next node or the invoker, meets an
	OwnershipError at the sum that is no AccessSuspended and that no retry cures."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduceFixed: aBlock initial: anObject under: aPlan [
	"parallelReduceFixed:initial: under one plan (ADR-013)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduceFixed: aBlock initial: anObject answering: anAnswerPlan [
	"parallelReduceFixed:initial:, each combining invocation governed by anAnswerPlan
	(parallelCollect:answering:)."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelReduceFixed: aBlock initial: anObject under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduce: aBlock initial: anObject [
	"Reduce under the associative contract (§12.4): aBlock must be associative, and the runtime
	chooses a tree that preserves leaf order — the fixed tree in M4 (ADR-018 F.6). Inside a
	transaction as parallelReduceFixed:initial: (§12.5; ADR-020 H.1). As there, an object of a
	region that aBlock created is refused as a result with BoundaryViolation, and inside an array it
	is delivered and signals OwnershipError at its first use:

		[ :left :right | OwnedRegion create allocateDuring: [ Sum of: left and: right ] ]
		[ :left :right | { OwnedRegion create allocateDuring: [ Sum of: left and: right ] } ]

	Create no region, or answer a value (§4.21.5, §33.6; parallelCollect:)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduce: aBlock initial: anObject under: aPlan [
	"parallelReduce:initial: under one plan (ADR-013)."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduce: aBlock initial: anObject answering: anAnswerPlan [
	"parallelReduce:initial:, each combining invocation governed by anAnswerPlan
	(parallelCollect:answering:)."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelReduce: aBlock initial: anObject under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
Collection >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil [
	"The collectionRun primitive (ADR-018 F.2–F.5): one admission of every position — the
	common snapshots, the arguments validated per position, the plan's grants, the result
	Array, the pid block — then the invocations and the structured join. aSymbol is #collect,
	#do or #collectTransfer. Inside a transaction the admission founds a family of closed
	children whose outcomes the join establishes in order (ADR-020 H.2–H.4), the positions within
	the speculation window past the earliest unestablished one running ahead as candidates (J.2;
	a candidate admits an operation of its own only at its turn, H.6); #collectTransfer is
	refused there (§11.9.6). The primitive takes an Array, or an
	Interval of small integers, which it enumerates itself (ADR-018 G.5): any other receiver is
	snapshot into one first, in its do: order (§11.2) — and #do answers the receiver itself, not
	the snapshot."
	<primitive: #collectionRun>
	| array answer |
	array := self asArray.
	array == self ifTrue: [ ^ self primitiveFailed ].
	answer := array privateParallel: aBlock kind: aSymbol plan: aPlanOrNil.
	^ aSymbol == #do
		ifTrue: [ self ]
		ifFalse: [ answer ]
]

{ #category : #'*Kernel-Structured' }
Collection >> privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil [
	"The reductionRun primitive (ADR-018 F.6): the admission of collectionRun with readiness;
	aSymbol is #fixedTree or #associative. Inside a transaction its nodes are members of a
	family, established in postorder, a node ready once its operands are established and it lies
	within the speculation window (ADR-020 H.1, J.2, K.4). The primitive takes an Array: any other
	receiver is snapshot into one first, in its do: order."
	<primitive: #reductionRun>
	| array |
	array := self asArray.
	array == self ifTrue: [ ^ self primitiveFailed ].
	^ array privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil
]
