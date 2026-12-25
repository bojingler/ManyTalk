Extension { #name : #LiteralArray }

{ #category : #'*Kernel-Structured' }
LiteralArray >> parallelSort [
	"As SequenceableCollection >> parallelSort: a new Array of my elements in ascending order."
	^ self asArray parallelSort
]

{ #category : #'*Kernel-Structured' }
LiteralArray >> parallelSort: aSortBlock [
	"As SequenceableCollection >> parallelSort: a new Array of my elements ordered by aSortBlock."
	<boundaryBlock: 1 kind: #independent>
	^ self asArray parallelSort: aSortBlock
]
