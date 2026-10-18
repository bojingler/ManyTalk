"The recursive graph-construction pattern of spec §4.22.11 and its explicit local fallback of
§4.22.12.5 (pattern R-4.22.12.5-01; examples 12, 13, 27 and 28 of §33.6, ADR-018 C.1–C.5, F.4).
An owner accepts a root allocation lease of finite redelegation depth into its region (an
AllocationRequest with redelegationDepth:) for a structured child, which builds a plan's tree
under it:

	build: plan allocating: growth
		^ growth allocateDuring: [
			| node children |
			node := ExampleTreeNode new.
			node payload: plan payload.
			children := growth remainingRedelegationDepth = 0
				ifTrue: [ plan children collect: [ :childPlan | self buildLocally: childPlan ] ]
				ifFalse: [
					plan children
						parallelCollect: [ :childPlan :authority |
							TreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) ]
						under: (AllocationRequest fromLease: growth named: #growth) ].
			node children: children.
			node ]

This is the specification's code with ADR-013's one plan per operation: where §4.22.11 writes
parallelCollect: [ ... ] allocatingFrom: growth named: #growth, the corpus passes the one
descendant request per callback as the under: argument (manytalk lint rewrites the illustrative
form, compatibility row 31). Every allocation of the block — the node, the children's result
Array the collection allocates in the invoker's selected domain (§11.4), the Arrays of the local
loop — belongs to the destination region from allocation on (§4.21.5); every callback selects
its own lease, which it finds in its ChildAuthority (authority allocationNamed: #growth), never
the parent's lease passed as data (a lease is holder-bound); the children's leases return, and
their fresh storage consolidates into the builder's lease, before the collection answers, so the
builder reads the children's nodes (§4.22.6–4.22.7; ExampleTreeNode >> children: counts them).
Only the outermost return gives the owner the whole tree.

The branch is the application's decision, taken before the alternative operation is accepted
(§4.22.12.5): with no depth left the builder does not request a descendant lease it would be
refused (AllocationDelegationDepthExceeded, §4.22.12.4) but builds its subtree with buildLocally:,
an ordinary synchronous recursion in its own logical process and its selected allocation domain —
under its own lease. The two branches build equal trees but are not equivalent for code that
observes process identity, dynamic context, handlers, non-local return or failure aggregation
(§4.22.12.6; docs/programming-model/28-local-construction.md). parallelBuild:allocating: is
§4.22.11 as written, without the fallback: every node with children redelegates, so a depth
below the plan's height is refused at the first builder that has none left (example 13)."
Class {
	#name : #TreeBuilder,
	#superclass : #Object,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #building }
TreeBuilder class >> build: plan allocating: growth [
	"The node of plan and its subtree, every object allocated under the allocation lease growth:
	the children in parallel callbacks, each holding a descendant lease of its own, while growth
	may redelegate; locally, in this process, once it may not (§4.22.12.5)."
	^ growth allocateDuring: [
		| node children |
		node := ExampleTreeNode new.
		node payload: plan payload.
		children := growth remainingRedelegationDepth = 0
			ifTrue: [ plan children collect: [ :childPlan | self buildLocally: childPlan ] ]
			ifFalse: [
				plan children
					parallelCollect: [ :childPlan :authority |
						TreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) ]
					under: (AllocationRequest fromLease: growth named: #growth) ].
		node children: children.
		node ]
]

{ #category : #building }
TreeBuilder class >> buildLocally: plan [
	"The ordinary synchronous recursive builder of §4.22.12.5: no structured child, the caller's
	logical process and its selected allocation domain."
	| node |
	node := ExampleTreeNode new.
	node payload: plan payload.
	node children: (plan children collect: [ :childPlan | self buildLocally: childPlan ]).
	^ node
]

{ #category : #building }
TreeBuilder class >> parallelBuild: plan allocating: growth [
	"§4.22.11 as written: every node with children builds them in parallel callbacks with
	descendant leases, whatever depth growth has left — so a lease without depth is refused
	before the collection is accepted (AllocationDelegationDepthExceeded, §4.22.12.4)."
	^ growth allocateDuring: [
		| node children |
		node := ExampleTreeNode new.
		node payload: plan payload.
		children := plan children
			parallelCollect: [ :childPlan :authority |
				TreeBuilder parallelBuild: childPlan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest fromLease: growth named: #growth).
		node children: children.
		node ]
]
