"The kernel's tests of parallel reductions (spec §12; ADR-018 F.6; WS-F3): the fixed tree paired
left to right with an unpaired last element promoted — independent of the worker count —, the
associative contract reducing over that tree, empty input answering the initial value,
intermediates and the root judged at the boundary (§12.6), a failed node making its dependents
unrunnable with nothing substituted (§12.7, F-34.3-070), a cancelled node cancelling the
reduction, and failures by left-to-right postorder. There is no parallel sequential fold since the
Foundation revision of 2026-10-19 (§12.2): such a fold is inject:into:."
Class {
	#name : #ReductionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ReductionTest >> testEmptyInputAnswersTheInitialValue [
	"§12.3–12.4, §12.7: no invocation, the initial value."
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
	"F-34.3-070's shape (§12.7): over the leaves 0, 1, 2, 3, 4 the node (2 3) — position 2 in
	postorder — fails once the node (0 1) has run; the node pairing their results and the root
	never run, and nothing substitutes an operand. The log records each node's right operand
	under its left one."
	| log failure |
	log := SharedStorage size: 4 initial: nil.
	failure := [ #(1 2 3 4) parallelReduceFixed: [ :a :b |
			log at: a + 1 put: b.
			a = 2 ifTrue: [
				[ (log at: 1) isNil ] whileTrue: [ Processor yield ].
				1 / 0 ].
			a + b ] initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #fixedTree equals: failure kind.
	self assert: #(2) asArray equals: failure positions.
	self assert: 1 equals: (log at: 1).
	self assert: 3 equals: (log at: 3).
	self assert: (log at: 2) isNil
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
	self assert: #(2) asArray equals: failure positions
]

{ #category : #tests }
ReductionTest >> testAnIntermediateMustCrossToItsConsumer [
	"§12.6, F.6: an intermediate that may not cross to the node consuming it fails its node: over
	the leaves 0, 1, 2 the node (0 1) answers a mutable OrderedCollection to the root."
	| failure |
	failure := [ #(1 2) parallelReduceFixed: [ :a :b | OrderedCollection new ] initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #(1) asArray equals: failure positions.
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
	self assert: #(1) asArray equals: root asArray
]

{ #category : #tests }
ReductionTest >> testACancelledNodeCancelsTheReduction [
	"§12.7, F-34.3-070's cancelled leg: the node (2 3) holds until it is cancelled with its
	invoker; the reduction is cancelled, its dependents never run and the invoker ends cancelled."
	| log task outcome |
	log := SharedStorage size: 4 initial: nil.
	task := Task execute: [
		#(1 2 3 4) parallelReduceFixed: [ :a :b |
			log at: a + 1 put: b.
			a = 2 ifTrue: [ [ true ] whileTrue: [ Processor yield ] ].
			a + b ] initial: 0 ].
	[ (log at: 3) isNil ] whileTrue: [ Processor yield ].
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: (log at: 2) isNil
]
