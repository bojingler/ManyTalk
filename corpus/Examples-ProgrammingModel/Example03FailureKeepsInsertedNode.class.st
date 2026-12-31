"Example 3 of spec §33.6: why ordinary child failure does not undo an inserted node (§4.21.8,
§5.1, §10.5; ADR-018 C.2–C.4, E.5).

The child of example 2 inserts its node under its allocation lease and then fails: it signals
an Error. The scope settles the child — its borrow and lease return before the outcome is
published — and the join delivers a ScopeFailure carrying the child's failure. Afterwards the
owner finds the inserted node in its graph: allocation delegation does not introduce rollback
into ordinary execution (§4.21.8). An exception unwinds control, it does not undo the
assignments that preceded it (§5.1), and the graph shows the ordinary partial progress of the
failed computation; there is no implicit adoption decision, no success-only publication and no
automatic removal of inserted nodes. Cleanup still runs: the child's ensure: block logs before
the failure is delivered. Rolling the insertion back is what a transaction does (example 4,
Example04TransactionDiscardsInsertedNode: the same insertion inside Transaction atomic:); a
program that wants it here removes the node itself, which the owner may do after the join. See docs/understand/programming-model/03-failure-keeps-inserted-node.md."
Class {
	#name : #Example03FailureKeepsInsertedNode,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example03FailureKeepsInsertedNode >> testAFailedChildLeavesItsInsertedNode [
	<conforms: 'E-33.6-03'>
	| region parent slot log failure |
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 1 ].
	slot := region registerRangeOf: parent from: 1 length: 1.
	log := SharedStorage size: 2 initial: nil.
	failure := TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				[ (authority allocationNamed: #growth) allocateDuring: [
					parent childAt: 1 put: (ExampleGraphNode payload: #inserted slots: 0) ].
				  log at: 1 put: #inserted.
				  Error signal: 'the child fails after its insertion' ]
					ensure: [ log at: 2 put: #cleanedUp ] ]
			under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth).
		[ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ] ].
	"The join delivered the child's failure, after the child's cleanup ran."
	self assert: (failure isKindOf: ScopeFailure).
	self assert: #(1) asArray equals: failure positions.
	self assert: 'the child fails after its insertion' equals: failure failures first messageText.
	self assert: #(#inserted #cleanedUp) asArray equals: (ExampleFault cells: log).
	"Nothing was rolled back: the inserted node is in the owner's graph, the owner's to use."
	self assert: #(#parent #inserted) asArray equals: parent payloads.
	self assert: #inserted equals: (parent childAt: 1) payload.
	parent childAt: 1 put: nil.
	self assert: #(#parent) asArray equals: parent payloads
]
