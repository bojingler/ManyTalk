"Example 27 of spec §33.6: known-depth and parallelism-budget allocation policies
(§4.22.12.1–4.22.12.3, §4.22.12.5; ADR-018 C.5).

A redelegation depth bounds lease edges below the accepted lease, nothing else — not recursion,
graph depth, allocations, siblings or memory (§4.22.12.1) — and an accepted lease's depth is
never extended in place (§4.22.12.2). The owner chooses it before the build, with one of two
policies:

- Known depth: the input's structure is known, so the owner authorizes exactly the depth the
  build needs — the plan's height. TreeBuilder >> build:allocating: then redelegates at every
  level and never finds its depth exhausted: every node is built by a callback process of its
  own.
- Parallelism budget: the owner authorizes a depth chosen for the parallelism it wants — here 1,
  below the eventual height, which it need not know. The root builder builds its children in
  parallel callbacks with depth 0, and those, finding no depth left, build their subtrees
  locally under their own leases (§4.22.12.5): three logical builder processes for the fifteen
  nodes.

Both build the same tree, every node belonging to the owner's region; the policies differ in how
much structured parallelism, and how many leases, the build uses. The depth a builder has left
answers remainingRedelegationDepth, to the lease's holder only (§4.22.12.3); creating siblings
does not decrease it. See docs/programming-model/27-delegation-policies.md."
Class {
	#name : #Example27DelegationPolicies,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #building }
Example27DelegationPolicies >> build: plan in: region depth: anInteger [
	"plan's tree, built by TreeBuilder in a structured child under a root lease into region of
	redelegation depth anInteger; answered after the outermost return."
	^ TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: anInteger).
		scope join.
		builder value ]
]

{ #category : #examples }
Example27DelegationPolicies >> testKnownDepthAndParallelismBudgetPolicies [
	<conforms: 'E-33.6-27'>
	| region plan known budget |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 3 fanOut: 2.
	"Known depth: the plan's height, so the depth is never exhausted."
	known := self build: plan in: region depth: plan height.
	"Parallelism budget: depth 1, below the eventual height."
	budget := self build: plan in: region depth: 1.
	"Both build the plan's tree."
	self assert: plan shape equals: known shape.
	self assert: known shape equals: budget shape.
	"Known depth: every node is built by a callback process of its own."
	self assert: 15 equals: known builders size.
	known nodesDo: [ :node |
		node children do: [ :child | self deny: child builder == node builder ] ].
	"Budget: the root's builder and its two children's; below them every subtree is built
	locally, in the process of its child of the root."
	self assert: 3 equals: budget builders size.
	budget children do: [ :child |
		self deny: child builder == budget builder.
		child nodesDo: [ :node | self assert: node builder == child builder ] ]
]
