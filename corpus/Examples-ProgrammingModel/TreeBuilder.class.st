"The recursive graph-construction pattern of spec §4.22.11 (pattern R-4.22.11-02; example 12 of
§33.6; ADR-018 C.1, C.4, A9.1, F.4). A builder needs no allocation plan:

	build: plan
		| node |
		node := ExampleTreeNode new.
		node payload: plan payload.
		node children: (plan children parallelCollect: [ :childPlan | TreeBuilder build: childPlan ]).
		^ node

Every callback of the collection is a structured child and allocates under its default allocation
lease, in the allocation domain its invoker selected when the collection was accepted (§4.3): the
owner's region for the top builder's callbacks — the owner selects the region around the
construction —, and beneath its own invoking callback's default lease for every one below
(§4.22.1). Each lease has its own fresh storage, which siblings, ancestors and the owner are
excluded from while it lives (§4.22.5); when a callback settles its lease ends and its storage
consolidates into its invoker's, before the collection answers, so every builder reads the nodes
its children built (§4.22.6–4.22.7; ExampleTreeNode >> children: counts them) and connects them
to its own node. Nothing is copied or relabelled on the way up, and the result collections —
allocated in the invoking builder's default domain (§11.4) — belong to the destination like the
nodes.

build:allocating: is the same construction into another region of the owner, through an explicit
root lease and explicit descendant requests (the second demonstration §4.22.11 asks for): the
owner grants a lease into the region (AllocationRequest into:named:), every builder allocates under
the lease it holds and gives each callback a descendant lease of its own (AllocationRequest
fromLease:named: in the collection's one under: plan, ADR-013 — the specification's illustrative
form was parallelCollect:allocatingFrom:named:, which manytalk lint rewrites, compatibility row
31). A callback finds its lease in its ChildAuthority (authority allocationNamed: #growth), never
the parent's lease passed as data: a lease is holder-bound."
Class {
	#name : #TreeBuilder,
	#superclass : #IdentityObject,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #building }
TreeBuilder class >> build: plan [
	"The node of plan and its subtree, the children built in parallel callbacks under the default
	allocation leases they receive (§4.22.11 as revised): in the caller's selected allocation
	domain, all of it."
	| node |
	node := ExampleTreeNode new.
	node payload: plan payload.
	node children: (plan children parallelCollect: [ :childPlan | TreeBuilder build: childPlan ]).
	^ node
]

{ #category : #building }
TreeBuilder class >> build: plan allocating: growth [
	"The node of plan and its subtree, every object allocated under the allocation lease growth:
	the children in parallel callbacks, each holding a descendant lease of its own (§4.22.3)."
	^ growth allocateDuring: [
		| node children |
		node := ExampleTreeNode new.
		node payload: plan payload.
		children := plan children
			parallelCollect: [ :childPlan :authority |
				TreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest fromLease: growth named: #growth).
		node children: children.
		node ]
]
