Extension { #name : #ValueSequence }

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollect: aBlock [
	"As Collection >> parallelCollect: (spec §11.4; ADR-018 F.1): an immutable sequence, such as
	(1 to: n), is a receiver too."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collect plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollect: aBlock under: aPlan [
	"As Collection >> parallelCollect:under:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collect plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollect: aBlock answering: anAnswerPlan [
	"As Collection >> parallelCollect:answering:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollect: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectSupervised: aBlock [
	"As Collection >> parallelCollectSupervised:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollect: aBlock under: CapturePlan supervised
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelDo: aBlock [
	"As Collection >> parallelDo:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #do plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelDo: aBlock under: aPlan [
	"As Collection >> parallelDo:under:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #do plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelDo: aBlock answering: anAnswerPlan [
	"As Collection >> parallelDo:answering:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelDo: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectTransfer: aBlock [
	"As Collection >> parallelCollectTransfer:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collectTransfer plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectTransfer: aBlock under: aPlan [
	"As Collection >> parallelCollectTransfer:under:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateParallel: aBlock kind: #collectTransfer plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelCollectTransfer: aBlock answering: anAnswerPlan [
	"As Collection >> parallelCollectTransfer:answering:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelCollectTransfer: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduceFixed: aBlock initial: anObject [
	"As Collection >> parallelReduceFixed:initial:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduceFixed: aBlock initial: anObject under: aPlan [
	"As Collection >> parallelReduceFixed:initial:under:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #fixedTree plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduceFixed: aBlock initial: anObject answering: anAnswerPlan [
	"As Collection >> parallelReduceFixed:initial:answering:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelReduceFixed: aBlock initial: anObject under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduce: aBlock initial: anObject [
	"As Collection >> parallelReduce:initial:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: nil
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduce: aBlock initial: anObject under: aPlan [
	"As Collection >> parallelReduce:initial:under:."
	<boundaryBlock: 1 kind: #structured>
	^ self privateReduce: aBlock initial: anObject structure: #associative plan: (TaskScope plan: aPlan for: #collection)
]

{ #category : #'*Kernel-Structured' }
ValueSequence >> parallelReduce: aBlock initial: anObject answering: anAnswerPlan [
	"As Collection >> parallelReduce:initial:answering:."
	<boundaryBlock: 1 kind: #structured>
	^ self parallelReduce: aBlock initial: anObject under: (CapturePlan answering: anAnswerPlan)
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
