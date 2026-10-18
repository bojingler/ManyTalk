"Example 13 of spec §33.6: depth exhaustion without partial child or lease acceptance
(§4.22.12.1, §4.22.12.4, §4.22.4; ADR-018 C.1, C.5; F-34.3-158 tests the rule in
Conformance-Allocation).

The owner grants a builder an allocation lease without a redelegation depth — AllocationRequest
into:named: has depth 0 (§4.22.1: the default lease is nondelegable). The builder reads its
remaining depth (remainingRedelegationDepth answers 0, to its holder only, §4.22.12.3) and, as
§4.22.11's builder does (TreeBuilder >> parallelBuild:allocating:), asks for one descendant lease
per child plan anyway. The request exceeds the accepted depth, so the collection is refused
before its acceptance with AllocationDelegationDepthExceeded — a distinguishable condition,
never reported as memory exhaustion (§4.22.12.4): no callback runs, and no lease, invocation or
scope record is established (RuntimeDiagnostics ledgerCounts' leases and scopes unchanged). The
refusal does not invalidate the builder's own lease: the builder still allocates under it, and
building the same subtree locally in its own process — §4.22.12.5's explicit fallback, which
TreeBuilder >> build:allocating: takes when the depth is 0 (example 28) — succeeds. A depth
bounds lease edges only, not allocations, recursion or the size of what a lease builds
(§4.22.12.1). See docs/programming-model/13-depth-exhaustion.md."
Class {
	#name : #Example13DepthExhaustion,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example13DepthExhaustion >> testRedelegationBeyondTheDepthAcceptsNothing [
	<conforms: 'E-33.6-13'>
	| region plan log |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 2 fanOut: 2.
	log := SharedStorage size: 8 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| growth before |
				growth := authority allocationNamed: #growth.
				log at: 1 put: growth remainingRedelegationDepth.
				before := RuntimeDiagnostics ledgerCounts.
				"§4.22.11 as written: every node with children redelegates."
				log at: 2 put: (ExampleFault of: [ TreeBuilder parallelBuild: plan allocating: growth ]).
				"The same request with a callback that would log: it never runs."
				log at: 3 put: (ExampleFault of: [
					plan children
						parallelCollect: [ :childPlan :each | log at: 8 put: #callbackRan. childPlan payload ]
						under: (AllocationRequest fromLease: growth named: #growth) ]).
				log at: 4 put: (RuntimeDiagnostics ledgerCounts at: 11) = (before at: 11).
				log at: 5 put: (RuntimeDiagnostics ledgerCounts at: 13) = (before at: 13).
				"The builder's own lease is intact: it allocates, and builds the subtree locally."
				log at: 6 put: growth isReturned.
				log at: 7 put: (TreeBuilder build: plan allocating: growth) subtreeSize.
				#done ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(0 #AllocationDelegationDepthExceeded #AllocationDelegationDepthExceeded true true false 7 nil)
		equals: (ExampleFault cells: log)
]
