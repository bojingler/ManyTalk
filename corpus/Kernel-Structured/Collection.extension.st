Extension { #name : #Collection }

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollect: aBlock [
	"Evaluate aBlock once per element, each invocation a structured child of the current
	process, and answer an Array of the results in input-position order (spec §11.4; ADR-018
	F.1). The positions follow do:, snapshot at admission (§11.2); the callbacks' captures are
	validated once, each invocation gets private cells (§6.8.6); a callback's ^ is CannotReturn,
	a child failure (§11.5). Any failure delivers a CollectionFailure, a cancellation delivers
	cancellation without a partial result (§11.6)."
	^ self privateParallel: aBlock kind: #collect plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollect: aBlock under: aPlan [
	"parallelCollect: under one plan (ADR-013): snapshots, a borrow or allocation request for
	every invocation, or a disjoint plan giving footprint i to position i (§4.16.3)."
	^ self privateParallel: aBlock kind: #collect plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelDo: aBlock [
	"Evaluate aBlock once per element in parallel structured children and answer the receiver
	once every invocation has succeeded (§11.6; ADR-018 F.1)."
	^ self privateParallel: aBlock kind: #do plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelDo: aBlock under: aPlan [
	"parallelDo: under one plan (ADR-013)."
	^ self privateParallel: aBlock kind: #do plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectTransfer: aBlock [
	"Evaluate aBlock once per element, each answering a TransferResult, and answer an Array of
	the claimed roots in input order: after every callback succeeded, every unit leaves escrow
	for the invoker's domain at once, all or none (§11.9; ADR-018 F.5). Forbidden in a
	transaction (§11.9.6)."
	^ self privateParallel: aBlock kind: #collectTransfer plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelCollectTransfer: aBlock under: aPlan [
	"parallelCollectTransfer: under one plan (ADR-013)."
	^ self privateParallel: aBlock kind: #collectTransfer plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelFold: aBlock initial: anObject [
	"Fold the elements in input order, invocation i + 1 receiving the accumulator invocation i
	answered, anObject first, and answer the final accumulator (§12.2; ADR-018 F.6)."
	^ self privateReduce: aBlock initial: anObject structure: #fold plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelFold: aBlock initial: anObject under: aPlan [
	"parallelFold:initial: under one plan; a mutable accumulator uses sequential lending
	(BorrowRequest sequential:, §12.6)."
	^ self privateReduce: aBlock initial: anObject structure: #fold plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduceFixed: aBlock initial: anObject [
	"Reduce the leaves anObject, then the elements in order, pairwise left to right — an
	unpaired last element promoted — over a tree independent of the worker count, and answer
	its root (§12.3; ADR-018 F.6)."
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduceFixed: aBlock initial: anObject under: aPlan [
	"parallelReduceFixed:initial: under one plan (ADR-013)."
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduce: aBlock initial: anObject [
	"Reduce under the associative contract (§12.4): aBlock must be associative, and the runtime
	chooses a tree that preserves leaf order — the fixed tree in M4 (ADR-018 F.6)."
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: nil
]

{ #category : #'*Kernel-Structured' }
Collection >> parallelReduce: aBlock initial: anObject under: aPlan [
	"parallelReduce:initial: under one plan (ADR-013)."
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
Collection >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil [
	"The collectionRun primitive (ADR-018 F.2–F.5): one admission of every position — the
	common snapshots, the arguments validated per position, the plan's grants, the result
	Array, the pid block — then the invocations and the structured join. aSymbol is #collect,
	#do or #collectTransfer. Forbidden in a transaction. The primitive takes an Array, or an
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
	aSymbol is #fold, #fixedTree or #associative. Forbidden in a transaction. The primitive
	takes an Array: any other receiver is snapshot into one first, in its do: order."
	<primitive: #reductionRun>
	| array |
	array := self asArray.
	array == self ifTrue: [ ^ self primitiveFailed ].
	^ array privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil
]
