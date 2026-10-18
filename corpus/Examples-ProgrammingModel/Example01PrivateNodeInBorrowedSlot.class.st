"Example 1 of spec §33.6: why storing a child-private allocation into a borrowed parent structure
may fail (§4.21.1, §4.21.7, §4.15; ADR-018 B.3, B.4 step 5).

An owner keeps its graph in an OwnedRegion — lendable storage lives in an explicit region, whose
control registers footprints (ADR-018 open question 13) —, registers the receiving slot of a
parent node, child slot 1, as a one-slot range and lends it to a structured child with
BorrowRequest exclusive:, the one under: plan of the fork (ADR-013). The borrow authorizes
mutation of that slot and of nothing else: the child stores a value there, but not into slot 2,
which is not lent (OwnershipError), and the owner's retained alias to the parent stays its own.

What the borrow does not authorize is the reference the child wants to store: a node the child
allocated itself, without an allocation plan, belongs to the child's own region — it is
child-private, ordinary allocation (§4.21.1: 'Ordinary borrowing authorizes access to existing
storage. It does not authorize allocating storage owned by the lender'). The slot belongs to the
owner's graph, and a store under a lease validates the stored reference for the domain that owns
the target (ADR-018 B.4 step 5): a reference into the writer's private region is refused with
BoundaryViolation before the store (§4.21.7: the baseline does not admit references to the
child's ordinary private allocations). Otherwise the owner would find, after the join, a node
it cannot read in its own graph, or the child's storage would leak out of the child's lifetime.
The slot is unchanged — the refusal comes before the store — and the child's own outcome is
whatever it makes of the BoundaryViolation: here it reports it and succeeds. Example 2 shows the
same insertion under an allocation lease, which makes the new node destination-owned. See
docs/programming-model/01-private-node-in-borrowed-slot.md."
Class {
	#name : #Example01PrivateNodeInBorrowedSlot,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example01PrivateNodeInBorrowedSlot >> testAChildPrivateNodeIsRefusedByTheBorrowedSlot [
	<conforms: 'E-33.6-01'>
	| region parent slot log |
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 2 ].
	slot := region registerRangeOf: parent from: 1 length: 1.
	log := SharedStorage size: 5 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				| node |
				"Allocated without an allocation plan: the child's own, private node."
				node := ExampleGraphNode payload: #child slots: 0.
				log at: 1 put: (ExampleFault of: [ parent childAt: 1 put: node ]).
				log at: 2 put: (parent childAt: 1).
				log at: 3 put: (ExampleFault of: [ parent childAt: 2 put: #elsewhere ]).
				log at: 4 put: (ExampleFault of: [ parent childAt: 1 put: #aValue ]).
				log at: 5 put: (ExampleFault of: [ parent childAt: 1 put: nil ]).
				node payload ]
			under: (BorrowRequest exclusive: slot).
		scope join ].
	"The private node is refused before the store; the slot still holds nil. Slot 2 is not lent.
	A value is admissible anywhere, so the borrow lets the child store one (and put nil back)."
	self assert: #(#BoundaryViolation nil #OwnershipError #ok #ok) equals: (ExampleFault cells: log).
	"After the join the owner's graph is as it was: nothing was installed."
	self assert: (parent childAt: 1) isNil.
	self assert: (parent childAt: 2) isNil.
	self assert: #(#parent) equals: parent payloads
]
