"Example 12 of spec §33.6: recursive graph construction through bounded descendant allocation
leases (§4.22.1–4.22.7, §4.22.11, §11.4; ADR-018 C.1, C.4, C.5, F.4; the pattern is TreeBuilder,
R-4.22.12.5-01).

The owner accepts a root lease of finite redelegation depth for one structured child — the
depth of the plan's tree, so that every builder with children may redelegate (the known-depth
policy of example 27):

	scope
		fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
		under: (AllocationRequest into: region named: #growth redelegationDepth: plan height)

Each builder allocates its node under its own lease and builds the children's subtrees in a
parallel collection whose one under: plan requests one descendant lease per callback,
AllocationRequest fromLease: growth named: #growth (§4.22.3: one level less deep; the
specification's illustrative selector is parallelCollect:allocatingFrom:named:). Every lease of
the tree has its own fresh storage — siblings, ancestors and the owner are excluded from it
while it lives (§4.22.5) — and every allocation belongs to the owner's region from allocation
on. When a callback settles, its lease returns and its fresh storage consolidates into its
builder's lease (§4.22.6), before the collection delivers its results (§4.22.7, ADR-018 D.3): so
each builder reads the nodes its children built — ExampleTreeNode >> children: counts the
subtree by reading every child node — and connects them to its own node. Only the return of the
outermost lease, at the owner's join, gives the owner the whole tree; nothing is copied or
relabelled on the way up, and the result collections are members of the region like the nodes.
See docs/programming-model/12-recursive-construction.md."
Class {
	#name : #Example12RecursiveConstruction,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example12RecursiveConstruction >> testATreeIsBuiltThroughBoundedDescendantLeases [
	<conforms: 'E-33.6-12'>
	| region plan leases root |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 3 fanOut: 2.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	root := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: plan height).
		scope join.
		builder value ].
	"After the outermost return the owner reads the whole tree: the plan's shape, fifteen nodes."
	self assert: plan shape equals: root shape.
	self assert: 15 equals: plan nodeCount.
	"Every builder counted its subtree by reading its children's nodes, under its lease once
	theirs had consolidated into it (§4.22.7)."
	root nodesDo: [ :node |
		self assert: (node children inject: 1 into: [ :sum :child | sum + child subtreeSize ]) equals: node subtreeSize ].
	self assert: 15 equals: root subtreeSize.
	"The depth sufficed at every level: every node was built by a callback process of its own."
	self assert: 15 equals: root builders size.
	"Nodes and result collections belong to the owner's region: ranges of the collections
	register, at the top and below."
	self assert: (region registerRangeOf: root children from: 1 length: 2) isValid.
	self assert: (region registerRangeOf: root children first children from: 1 length: 2) isValid.
	"Every lease of the tree has returned."
	self assert: leases equals: (RuntimeDiagnostics ledgerCounts at: 11)
]
