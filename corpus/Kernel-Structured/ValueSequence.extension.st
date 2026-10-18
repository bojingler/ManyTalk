Extension { #name : #ValueSequence }

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollect: aBlock [
	"As Collection >> parallelCollect: (spec §11.4; ADR-018 F.1): an immutable sequence, such as
	(1 to: n), is a receiver too."
	^ self privateParallel: aBlock kind: #collect plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollect: aBlock under: aPlan [
	"As Collection >> parallelCollect:under:."
	^ self privateParallel: aBlock kind: #collect plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelDo: aBlock [
	"As Collection >> parallelDo:."
	^ self privateParallel: aBlock kind: #do plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelDo: aBlock under: aPlan [
	"As Collection >> parallelDo:under:."
	^ self privateParallel: aBlock kind: #do plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectTransfer: aBlock [
	"As Collection >> parallelCollectTransfer:."
	^ self privateParallel: aBlock kind: #collectTransfer plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectTransfer: aBlock under: aPlan [
	"As Collection >> parallelCollectTransfer:under:."
	^ self privateParallel: aBlock kind: #collectTransfer plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelFold: aBlock initial: anObject [
	"As Collection >> parallelFold:initial:."
	^ self privateReduce: aBlock initial: anObject structure: #fold plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelFold: aBlock initial: anObject under: aPlan [
	"As Collection >> parallelFold:initial:under:."
	^ self privateReduce: aBlock initial: anObject structure: #fold plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduceFixed: aBlock initial: anObject [
	"As Collection >> parallelReduceFixed:initial:."
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduceFixed: aBlock initial: anObject under: aPlan [
	"As Collection >> parallelReduceFixed:initial:under:."
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduce: aBlock initial: anObject [
	"As Collection >> parallelReduce:initial:."
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduce: aBlock initial: anObject under: aPlan [
	"As Collection >> parallelReduce:initial:under:."
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> privateParallel: aBlock kind: aSymbol plan: aPlanOrNil [
	"The collectionRun primitive (ADR-018 F.2–F.5), as for Collection."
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
ValueSequence >> privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil [
	"The reductionRun primitive (ADR-018 F.6), as for Collection."
	<primitive: #reductionRun>
	| array |
	array := self asArray.
	array == self ifTrue: [ ^ self primitiveFailed ].
	^ array privateReduce: aBlock initial: anObject structure: aSymbol plan: aPlanOrNil
]
