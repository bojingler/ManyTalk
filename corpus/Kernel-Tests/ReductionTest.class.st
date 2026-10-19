"The kernel's tests of parallel reductions (spec §12; ADR-018 F.6; WS-F3): the sequential fold in
input order, the fixed tree paired left to right with an unpaired last element promoted —
independent of the worker count —, the associative contract reducing over that tree, empty input
answering the initial value, intermediates and the root judged at the boundary (§12.6), a failed
node making its dependents unrunnable with nothing substituted (§12.7, F-34.3-070), a cancelled
node cancelling the reduction, and failures by fold position or left-to-right postorder."
Class {
	#name : #ReductionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ReductionTest >> testAFoldCombinesInInputOrder [
	"§12.2: accumulator i + 1 = block(accumulator i, input i), initial first."
	self assert: 123 equals: (#(1 2 3) parallelFold: [ :acc :each | acc * 10 + each ] initial: 0).
	self assert: 4321 equals: ((OrderedCollection withAll: #(4 3 2 1)) parallelFold: [ :acc :each | acc * 10 + each ] initial: 0)
]

{ #category : #tests }
ReductionTest >> testEmptyInputAnswersTheInitialValue [
	"§12.2–12.4, §12.7: no invocation, the initial value."
	self assert: 7 equals: (#() parallelFold: [ :a :b | 1 / 0 ] initial: 7).
	self assert: 7 equals: (#() parallelReduceFixed: [ :a :b | 1 / 0 ] initial: 7).
	self assert: 7 equals: (#() parallelReduce: [ :a :b | 1 / 0 ] initial: 7)
]

{ #category : #tests }
ReductionTest >> testTheFixedTreePairsLeftToRight [
	"§12.3: the leaves initial, a, b, c, d pair as ((initial a) (b c)) d — encoded here by a
	block that is neither associative nor commutative."
	self assert: 30304 equals: (#(1 2 3 4) parallelReduceFixed: [ :a :b | a * 100 + b ] initial: 0).
	self assert: 1 equals: (#(1) parallelReduceFixed: [ :a :b | a * 100 + b ] initial: 0).
	self assert: 5050 equals: ((1 to: 100) parallelReduceFixed: [ :a :b | a + b ] initial: 0)
]

{ #category : #tests }
ReductionTest >> testTheAssociativeContractReducesOverTheFixedTree [
	"§12.4, F.6: the tree M4 selects preserves leaf order — the fixed tree."
	self assert: 30304 equals: (#(1 2 3 4) parallelReduce: [ :a :b | a * 100 + b ] initial: 0).
	self assert: 500500 equals: ((1 to: 1000) parallelReduce: [ :a :b | a + b ] initial: 0)
]

{ #category : #tests }
ReductionTest >> testAFailedNodeMakesItsDependentsUnrunnable [
	"F-34.3-070's shape (§12.7): the fold step of input 2 (position 2) fails; positions 3 and 4
	never run and nothing substitutes an operand."
	| log failure |
	log := SharedStorage size: 4 initial: nil.
	failure := [ #(1 2 3 4) parallelFold: [ :acc :each |
			log at: each put: acc.
			each = 2 ifTrue: [ 1 / 0 ].
			acc + each ] initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #fold equals: failure kind.
	self assert: #(2) equals: failure positions.
	self assert: 0 equals: (log at: 1).
	self assert: 1 equals: (log at: 2).
	self assert: (log at: 3) isNil.
	self assert: (log at: 4) isNil
]

{ #category : #tests }
ReductionTest >> testTreeFailuresAreOrderedInPostorder [
	"§12.7: a fixed tree's failures by left-to-right postorder, 1-based: over initial, 1, 2, 3, 4
	the node (0 1) is position 1 and the node (2 3) position 2."
	| failure |
	failure := [ #(1 2 3 4) parallelReduceFixed: [ :a :b | a = 2 ifTrue: [ 1 / 0 ]. a + b ] initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #fixedTree equals: failure kind.
	self assert: #(2) equals: failure positions
]

{ #category : #tests }
ReductionTest >> testAnIntermediateMustCrossToItsConsumer [
	"§12.6, F.6: an intermediate that may not cross to the next invocation fails its node."
	| failure |
	failure := [ #(1 2 3) parallelFold: [ :acc :each | OrderedCollection new ] initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #(1) equals: failure positions.
	self assert: #BoundaryViolation equals: failure failures first className
]

{ #category : #tests }
ReductionTest >> testTheRootMustCrossToTheInvoker [
	"F.6: the final value passes validate_result as a collection's result does: under private
	allocation (§4.21.2) a child-owned mutable root fails the reduction, under the default
	allocation lease (§4.3; ADR-018 A9.1) it reaches the invoker."
	| failure root |
	failure := [ #(1) parallelReduceFixed: [ :a :b | OrderedCollection new ] initial: 0 under: AllocationRequest private ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #BoundaryViolation equals: failure failures first className.
	root := #(1) parallelReduceFixed: [ :a :b | OrderedCollection new add: b; yourself ] initial: 0.
	self assert: #(1) equals: root asArray
]

{ #category : #tests }
ReductionTest >> testACancelledNodeCancelsTheReduction [
	"§12.7, F-34.3-070's cancelled leg: a node observing a cancelled future cancels the
	reduction; its dependents never run and the invoker receives cancellation."
	| producer cancelled log task outcome |
	producer := Task execute: [ Checkpoint await: #neverArrivesForTheReduction ].
	cancelled := producer observation.
	3 timesRepeat: [ Processor yield ].
	producer cancel.
	[ cancelled isPending ] whileTrue: [ Processor yield ].
	log := SharedStorage size: 4 initial: nil.
	task := Task execute: [
		#(1 2 3 4) parallelFold: [ :acc :each |
			log at: each put: acc.
			each = 2 ifTrue: [ cancelled value ].
			acc + each ] initial: 0 ].
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: (log at: 3) isNil.
	self assert: (log at: 4) isNil
]
