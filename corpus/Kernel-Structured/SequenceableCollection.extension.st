Extension { #name : #SequenceableCollection }

{ #category : #'*Kernel-Structured' }
SequenceableCollection >> parallelSort [
	"A new Array of my elements in ascending order (<=), sorted by structured children: see
	parallelSort:."
	^ self parallelSort: [ :a :b | a <= b ]
]

{ #category : #'*Kernel-Structured' }
SequenceableCollection >> parallelSort: aSortBlock [
	"A new Array of my elements ordered by aSortBlock — true when its first argument may precede
	its second, as for sorted: —, sorted by structured children (ADR-018 F.7; spec §6.9, §11).
	The kernel's first use of the parallel collections. The sort block is converted with
	asSafeCallable, so every callback and the merge invoke one immutable template (§6.9): a
	block that assigns a captured cell is InvalidCapture before anything runs, and one that does
	not take two arguments InvalidArgument, however many elements I have. My elements are
	cut into at most 64 slices of at least 64 elements, each a read-only copy (Array >>
	asReadOnlyCopy); the slices are sorted by parallelCollect:, one callback per slice answering
	its slice sorted (the stable merge sort of sorted:) as a read-only copy, and the sorted
	slices are merged in the invoking process, pairwise, into a new Array: a stable sort, like
	sorted:. Nothing is sorted in place and no region is created, so an actor's turn may sort and
	the actor can still be saved (ADR-018 L).

	The callbacks read my elements, so they must be values or shareable objects (numbers,
	Strings, Symbols, read-only literals, SharedReferences, ...): a slice holding a process-owned
	object is refused at the collection's admission with BoundaryViolation, before any callback
	runs (§7, §11.2). An error of the sort block in a callback is a callback failure, delivered
	as the CollectionFailure of §11.6; a cancellation of the invoking process is delivered as
	usual, without a partial result."
	<boundaryBlock: 1 kind: #independent>
	| comparator elements sliceSize slices sorted |
	aSortBlock numArgs = 2
		ifFalse: [ ^ InvalidArgument signal: 'parallelSort: takes a block of two arguments' ].
	comparator := aSortBlock asSafeCallable.
	elements := self asArray.
	sliceSize := elements size + 63 // 64 max: 64.
	slices := (1 to: elements size by: sliceSize) collect: [ :start |
		(elements copyFrom: start to: (start + sliceSize - 1 min: elements size)) asReadOnlyCopy ].
	sorted := slices parallelCollect: [ :slice | (slice sorted: comparator) asReadOnlyCopy ].
	^ self mergeSortedSlices: sorted using: comparator
]

{ #category : #'*Kernel-Structured' }
SequenceableCollection >> mergeSortedSlices: sortedSlices using: aSortBlock [
	"The sorted Arrays of sortedSlices merged pairwise, in the invoking process, into one new
	writable Array (the stable merge of mergeSorted:with:using:, an earlier slice first)."
	| var runs |
	runs := sortedSlices.
	runs isEmpty ifTrue: [ ^ Array new: 0 ].
	[ runs size > 1 ] whileTrue: [
		runs := (1 to: runs size by: 2) collect: [ :i |
			i = runs size
				ifTrue: [ runs at: i ]
				ifFalse: [ self mergeSorted: (runs at: i) with: (runs at: i + 1) using: aSortBlock ] ] ].
	^ runs first isReadOnly
		ifTrue: [ Array withAll: runs first ]
		ifFalse: [ runs first ]
]
