"SequenceableCollection >> parallelSort: and Array >> asReadOnlyCopy (ADR-018 F.7; spec §6.9, §11):
the kernel's first use of the parallel collections. The elements are cut into read-only slices,
sorted by one structured callback each under the sort block converted to a safe callable, and
merged in the invoking process: the answer equals sorted:'s, stably, whatever the slicing and the
executor; the receiver is untouched; an empty or one-element receiver works; the sort block's
captures are judged before anything runs (InvalidCapture for an assigned cell); elements must be
values or shareable — a process-owned element is refused at the collection's admission
(BoundaryViolation), before any callback; an error in the sort block is a callback failure
(CollectionFailure). asReadOnlyCopy: a fresh read-only Array that crosses boundaries with its
elements validated one by one, copied with the caller's authority."
Class {
	#name : #ParallelSortTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ParallelSortTest >> scrambled: anInteger [
	"anInteger Integers in a scrambled order with repetitions: (i * 7919) \\ 1009 for i = 1 to
	anInteger."
	^ (1 to: anInteger) collect: [ :i | i * 7919 \\ 1009 ]
]

{ #category : #tests }
ParallelSortTest >> testSortsLikeSorted [
	"Three hundred elements, so five slices of 64 sorted in parallel callbacks and merged:
	the answer is sorted:'s, a new writable Array; the receiver is unchanged."
	| input sorted |
	input := (self scrambled: 300) asArray.
	sorted := input parallelSort: [ :a :b | a <= b ].
	self assert: (input sorted: [ :a :b | a <= b ]) equals: sorted.
	self deny: sorted isReadOnly.
	self deny: sorted == input.
	self assert: (self scrambled: 300) asArray equals: input.
	self assert: (input sorted: [ :a :b | a >= b ]) equals: (input parallelSort: [ :a :b | a >= b ]).
	self assert: (input sorted: [ :a :b | a <= b ]) equals: input parallelSort
]

{ #category : #tests }
ParallelSortTest >> testIsStable [
	"Associations (values) ordered by key only: elements with equal keys keep their input order,
	across slices too, as with sorted:."
	| input sorted |
	input := (1 to: 200) collect: [ :i | (i \\ 7) -> i ].
	sorted := input parallelSort: [ :a :b | a key <= b key ].
	self assert: (input sorted: [ :a :b | a key <= b key ]) equals: sorted.
	1 to: sorted size - 1 do: [ :i |
		(sorted at: i) key = (sorted at: i + 1) key ifTrue: [
			self assert: (sorted at: i) value < (sorted at: i + 1) value ] ]
]

{ #category : #tests }
ParallelSortTest >> testSmallAndOtherReceivers [
	"Empty and one-element receivers, an OrderedCollection, a read-only literal, Strings (values)
	and a SafeCallable as the sort block."
	| callable |
	self assert: #() asArray equals: #() parallelSort.
	self assert: #(42) asArray equals: #(42) parallelSort.
	self assert: #(1 2 3) asArray equals: (OrderedCollection new add: 3; add: 1; add: 2; yourself) parallelSort.
	self assert: #(1 2 3 4) asArray equals: #(4 3 2 1) parallelSort.
	self assert: #('apple' 'kiwi' 'pear') asArray equals: #('pear' 'apple' 'kiwi') parallelSort.
	callable := [ :a :b | a size <= b size ] asSafeCallable.
	self assert: #('kiwi' 'pear' 'apple') asArray equals: (#('apple' 'kiwi' 'pear') parallelSort: callable)
]

{ #category : #tests }
ParallelSortTest >> testTheSortBlockIsASafeCallable [
	"The sort block is converted with asSafeCallable before anything runs (§6.9.3): a block that
	assigns a captured cell is InvalidCapture; one that only reads immutable bindings sorts."
	<expectsBoundaryRejection>
	| var comparisons descending |
	comparisons := 0.
	self should: [ (self scrambled: 300) parallelSort: [ :a :b | comparisons := comparisons + 1. a <= b ] ] raise: InvalidCapture.
	self assert: 0 equals: comparisons.
	descending := true.
	self assert: #(3 2 1) asArray equals: (#(1 3 2) parallelSort: [ :a :b | descending ifTrue: [ a >= b ] ifFalse: [ a <= b ] ])
]

{ #category : #tests }
ParallelSortTest >> testElementsMustBeShareable [
	"The callbacks read the elements, so a process-owned element is refused at the collection's
	admission, before any callback (BoundaryViolation, §7, §11.2); an error of the sort block in
	a callback is a callback failure (CollectionFailure, §11.6)."
	| owned |
	owned := Array new: 1.
	self should: [ (Array with: 1 with: owned with: 3) parallelSort: [ :a :b | true ] ] raise: BoundaryViolation.
	self should: [ (Array with: 1 with: #two with: 3) parallelSort: [ :a :b | a <= b ] ] raise: CollectionFailure
]

{ #category : #tests }
ParallelSortTest >> testAReadOnlyCopy [
	"Array >> asReadOnlyCopy (ADR-018 F.7): a fresh read-only Array with the receiver's
	elements — ImmutableError on a store —, crossing into a future with its
	elements validated one by one: values pass, a process-owned element is refused. A copy of it is a
	new Array of this process, which can be written and doesn't cross (§28.2); its deep copy is
	itself (D174 (3))."
	| source copy writable owned |
	source := Array with: 3 with: #four with: 'five'.
	copy := source asReadOnlyCopy.
	self assert: copy isReadOnly.
	self deny: copy == source.
	self assert: source equals: copy.
	self should: [ copy at: 1 put: 0 ] raise: ImmutableError.
	{ copy copy. copy shallowCopy } do: [ :each |
		self deny: each == copy.
		self assert: Array equals: each class.
		self assert: copy equals: each.
		self deny: each isReadOnly ].
	writable := copy copy.
	writable at: 1 put: 0.
	self assert: { 0. #four. 'five' } equals: writable.
	self assert: source equals: copy.
	self should: [ [ writable ] future value ] raise: BoundaryViolation.
	self assert: #four equals: [ copy at: 2 ] future value.
	self assert: copy deepCopy == copy.
	self deny: (Array withAll: copy) isReadOnly.
	self deny: source isReadOnly.
	self assert: 3 equals: [ copy size ] future value.
	self assert: #four equals: [ copy at: 2 ] future value.
	owned := (Array with: (Array new: 1)) asReadOnlyCopy.
	self assert: #inadmissible equals: (owned boundaryAssessmentFor: #child mode: #repeatedSharing).
	self should: [ [ owned size ] future value ] raise: BoundaryViolation.
	self assert: 0 equals: #() asReadOnlyCopy size
]
