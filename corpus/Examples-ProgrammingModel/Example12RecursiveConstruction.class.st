"Example 12 of spec §33.6: recursive graph construction through descendant allocation leases
(§4.3, §4.22.1–4.22.7, §4.22.11, §11.4; ADR-018 C.1, C.4, A9.1, F.4; the pattern is TreeBuilder,
R-4.22.11-02).

The owner selects its region and forks one builder there:

	region allocateDuring: [
		TaskScope run: [ :scope |
			| builder |
			builder := scope fork: [ TreeBuilder build: plan ].
			scope join.
			builder value ] ]

No allocation plan is written. The builder is a structured child: it allocates under its default
allocation lease in the region its owner had selected when the fork was accepted (§4.3), and so
does every callback of the parallel collections it starts, each beneath its invoker's lease
(§4.22.1). Every lease has its own fresh storage — siblings, ancestors and the owner are excluded
from it while it lives (§4.22.5) — and every allocation belongs to the owner's region from
allocation on. When a callback settles, its lease ends and its fresh storage consolidates into its
builder's (§4.22.6), before the collection delivers its results (§4.22.7, ADR-018 D.3): so each
builder reads the nodes its children built — ExampleTreeNode >> children: counts the subtree by
reading every child node — and connects them to its own node. The owner's join gives it the whole
tree; nothing is copied or relabelled on the way up, and the result collections are members of
the region like the nodes.

The second test builds the same tree into another region through an explicit root lease and
explicit descendant requests (TreeBuilder >> build:allocating:), with the same outcome. See
docs/understand/programming-model/12-recursive-construction.md."
Class {
	#name : #Example12RecursiveConstruction,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example12RecursiveConstruction >> assertTree: root of: plan in: region [
	"The checks both constructions share: the plan's shape, every builder having counted its
	subtree by reading its children's nodes once they had consolidated into its storage (§4.22.7),
	one callback process per node, and the nodes and result collections members of region."
	self assert: plan shape equals: root shape.
	self assert: 15 equals: plan nodeCount.
	root nodesDo: [ :node |
		self assert: (node children inject: 1 into: [ :sum :child | sum + child subtreeSize ]) equals: node subtreeSize ].
	self assert: 15 equals: root subtreeSize.
	self assert: 15 equals: root builders size.
	self assert: (region registerRangeOf: root children from: 1 length: 2) isValid.
	self assert: (region registerRangeOf: root children first children from: 1 length: 2) isValid
]

{ #category : #examples }
Example12RecursiveConstruction >> testATreeIsBuiltThroughDescendantLeases [
	<conforms: 'E-33.6-12'>
	<conforms: 'R-4.22.11-02'>
	| region plan root |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 3 fanOut: 2.
	root := region allocateDuring: [
		TaskScope run: [ :scope |
			| builder |
			builder := scope fork: [ TreeBuilder build: plan ].
			scope join.
			builder value ] ].
	self assertTree: root of: plan in: region
]

{ #category : #examples }
Example12RecursiveConstruction >> testATreeIsBuiltIntoAnotherRegionThroughExplicitLeases [
	<conforms: 'E-33.6-12'>
	<conforms: 'R-4.22.11-02'>
	| region plan leases root |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 3 fanOut: 2.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	root := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		builder value ].
	self assertTree: root of: plan in: region.
	"Every explicit lease of the tree has returned."
	self assert: leases equals: (RuntimeDiagnostics ledgerCounts at: 11)
]
