"Example 30 of spec §33.6: graph growth under a structured child's default allocation lease, without
an allocation plan (§4.3, §4.21.1, §4.21.2, §4.21.5, §4.21.11; ADR-018 A9.1).

The insertion of examples 1 and 2 once more, with the borrow of the receiving slot alone:

	region allocateDuring: [
		TaskScope run: [ :scope |
			scope
				fork: [ parent childAt: 1 put: (ExampleGraphNode payload: #child slots: 1) ]
				under: (BorrowRequest exclusive: slot).
			scope join ] ]

Every structured child allocates under its default allocation lease: fresh storage of the
allocation domain its invoker had selected when the child was accepted — here the owner's region,
which the owner selects around the scope (§4.3). The node therefore belongs to the owner's domain
from allocation onward, the store into the borrowed slot passes the barrier's store validation (an
object of the slot's own domain, ADR-018 B.4 step 5), and the owner's graph grows by an ordinary
assignment. While the child runs, only it reaches the node (§4.21.5); once it settles, the default
lease ends and the owner reads, writes and registers the node as any member of its region.

The second test leaves the selection out: the child's default lease then lies in the owner's own
region, the domain the owner had selected, and the node installs all the same — it belongs to the
owner's domain — but it is not a member of the explicit region, so a range of it does not register
there. Example 1 shows what private allocation (AllocationRequest private) changes, example 2 the
explicit allocation lease for a region of the owner's choosing. See
docs/understand/programming-model/30-default-allocation-growth.md."
Class {
	#name : #Example30DefaultAllocationGrowth,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example30DefaultAllocationGrowth >> testAChildGrowsTheOwnersGraphWithoutAnAllocationPlan [
	<conforms: 'E-33.6-30'>
	| region parent slot log installed |
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 2 ].
	slot := region registerRangeOf: parent from: 1 length: 1.
	log := SharedStorage size: 2 initial: nil.
	installed := region allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [
					| node |
					node := ExampleGraphNode payload: #child slots: 1.
					log at: 1 put: (ExampleFault of: [ parent childAt: 1 put: node ]).
					log at: 2 put: AllocationDomain defaultLease notNil.
					node ]
				under: (BorrowRequest exclusive: slot).
			scope join.
			child value ] ].
	self assert: { #ok. true } equals: (ExampleFault cells: log).
	"The owner reads the node the child allocated and answered: the same object, in its graph."
	self assert: installed == (parent childAt: 1).
	self assert: #(#parent #child) asArray equals: parent payloads.
	"It is a member of the owner's region: a range of it registers, as of any member."
	self assert: (region registerRangeOf: installed from: 1 length: 1) isValid.
	"And the owner writes it under ordinary ownership."
	installed childAt: 1 put: (ExampleGraphNode payload: #grandchild slots: 0).
	self assert: #(#parent #child #grandchild) asArray equals: parent payloads
]

{ #category : #examples }
Example30DefaultAllocationGrowth >> testTheDefaultLeaseFollowsTheOwnersSelection [
	<conforms: 'E-33.6-30'>
	| region parent slot installed |
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 1 ].
	slot := region registerRangeOf: parent from: 1 length: 1.
	installed := TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [
				| node |
				node := ExampleGraphNode payload: #child slots: 1.
				parent childAt: 1 put: node.
				node ]
			under: (BorrowRequest exclusive: slot).
		scope join.
		child value ].
	"The node installed — it belongs to the owner's domain — and the owner reads and writes it."
	self assert: installed == (parent childAt: 1).
	installed childAt: 1 put: #ownerWrites.
	self assert: #ownerWrites equals: (installed childAt: 1).
	"But the owner had not selected the region: the node lies in the owner's own region instead."
	self should: [ region registerRangeOf: installed from: 1 length: 1 ] raise: InvalidFootprint
]
