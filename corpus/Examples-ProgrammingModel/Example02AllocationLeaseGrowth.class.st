"Example 2 of spec §33.6: how an explicit allocation lease permits ordinary graph growth
(§4.21.1–4.21.5, §4.21.9, §4.21.11; ADR-018 B.3, C.1–C.4).

The insertion of example 1, with the plan of §4.21.11: the borrow of the receiving slot and an
allocation request into the owner's region, composed into the fork's one under: argument
(ADR-013):

	scope
		fork: [ :authority |
			(authority allocationNamed: #growth) allocateDuring: [
				parent childAt: 1 put: (ExampleGraphNode payload: #child slots: 1) ] ]
		under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth)

(the specification writes fork:snapshotting:borrowing:allocating:; with ADR-012 parent is an
immutable binding and needs no snapshot clause). The child, its borrow and its lease are
accepted together or not at all (§4.21.3). Inside allocateDuring: the lease is the default
allocation domain of the child's process (§4.21.4): every object the code allocates there — by the
constructor too — is fresh storage that belongs to the owner's region from allocation onward
(§4.21.5), reached only by the child while the lease lives; the child's blocks and exceptions stay
its own. So the store passes the barrier's
store validation — the node is an object of the slot's own domain (ADR-018 B.4 step 5) — and the
owner's graph grows by an ordinary assignment.

When the child settles, its borrow and lease return before its outcome is published (§4.21.9;
ADR-018 D.3). Nothing is copied or relabelled: the node the owner reads in its slot is the very
object the child allocated and answered (identity unchanged), it is a member of the owner's
region — the owner registers a range of it as of any other member —, and the owner mutates it
under ordinary ownership. Since the child here also asks for private allocation
(AllocationRequest private, §4.21.2), what it allocates outside allocateDuring: is its own
(§4.21.4: the binding applies only during the block), and a fresh node may not keep it; without
that request it would allocate under its default allocation lease (example 30). See
docs/understand/programming-model/02-allocation-lease-growth.md."
Class {
	#name : #Example02AllocationLeaseGrowth,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example02AllocationLeaseGrowth >> testAnAllocationLeasePermitsGraphGrowth [
	<conforms: 'E-33.6-02'>
	| region parent slot log installed |
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 2 ].
	slot := region registerRangeOf: parent from: 1 length: 1.
	log := SharedStorage size: 3 initial: nil.
	installed := TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [ :authority |
				| private |
				private := ExampleGraphNode payload: #private slots: 0.
				(authority allocationNamed: #growth) allocateDuring: [
					| node |
					node := ExampleGraphNode payload: #child slots: 1.
					log at: 1 put: (ExampleFault of: [ parent childAt: 1 put: node ]).
					"A fresh node may not keep the child's private object (§4.21.7)."
					log at: 2 put: (ExampleFault of: [ node childAt: 1 put: private ]).
					node ] ]
			under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth) , AllocationRequest private.
		scope join.
		child value ].
	self assert: #(#ok #BoundaryViolation nil) asArray equals: (ExampleFault cells: log).
	"The owner reads the node the child allocated and answered: the same object, in its graph."
	self assert: installed == (parent childAt: 1).
	self assert: #(#parent #child) asArray equals: parent payloads.
	"It is a member of the owner's region: a range of it registers, as of any member."
	self assert: (region registerRangeOf: installed from: 1 length: 1) isValid.
	"And the owner writes it under ordinary ownership."
	installed childAt: 1 put: (ExampleGraphNode payload: #grandchild slots: 0).
	self assert: #(#parent #child #grandchild) asArray equals: parent payloads
]
