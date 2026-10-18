"The builder of F-34.3-141 (spec §4.22.11–4.22.12.6; ADR-018 C.5): §4.22.12.5's explicit local
fallback over ConformanceGraphNodes, distinct from WS-C5's TreeBuilder, the corpus pattern of
R-4.22.12.5-01. A plan is a read-only literal pair #(payload childPlans).

build:allocating:log: allocates the plan's node under the allocation lease it is given and, while
that lease's remaining redelegation depth allows, builds the child plans in parallel callbacks,
each holding a descendant lease of its own (AllocationRequest fromLease:named:, one per
invocation, ADR-018 B.7); once the depth is spent it builds them with buildLocally:log:, the
ordinary synchronous recursion in the invoking process and its selected allocation domain. The
branch is an application decision taken before the collection's acceptance, not a conversion of
an accepted parallel operation (§4.22.12.5). Every node logs its payload, then the Process that
built it, so a test tells the distinct logical callback processes of the parallel branch from the
invoking process of the local one (§4.22.12.6). The callbacks of one collection run at once and an
append is not atomic (three cell accesses until M5), so each callback logs its subtree into a log
of its own, which its node carries in its link, and the builder appends those logs to its own, in
input order, once the collection has answered."
Class {
	#name : #ConformanceTreeBuilder,
	#superclass : #IdentityObject,
	#category : 'Conformance-Allocation'
}

{ #category : #building }
ConformanceTreeBuilder class >> build: aPlan allocating: growth log: aLog [
	"The node of aPlan and its subtree, every object allocated under growth: the children in
	parallel callbacks with descendant leases while growth may redelegate, locally otherwise."
	^ growth allocateDuring: [
		| node children |
		node := self nodeFor: aPlan log: aLog.
		children := growth remainingRedelegationDepth = 0
			ifTrue: [ (aPlan at: 2) collect: [ :childPlan | self buildLocally: childPlan log: aLog ] ]
			ifFalse: [
				| built |
				built := (aPlan at: 2)
					parallelCollect: [ :childPlan :authority |
						| childLog child |
						childLog := SharedStorage size: 64 initial: 0.
						child := ConformanceTreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) log: childLog.
						child link: childLog.
						child ]
					under: (AllocationRequest fromLease: growth named: #growth).
				built do: [ :child |
					| childLog |
					childLog := child link.
					1 to: (childLog at: 1) do: [ :i | ConformanceAllocationCase logEntry: (childLog at: i + 1) in: aLog ].
					child link: nil ].
				built ].
		node children: children.
		node ]
]

{ #category : #building }
ConformanceTreeBuilder class >> buildLocally: aPlan log: aLog [
	"The ordinary synchronous recursive builder of §4.22.12.5: no structured child, the caller's
	logical process and its selected allocation domain."
	| node |
	node := self nodeFor: aPlan log: aLog.
	node children: ((aPlan at: 2) collect: [ :childPlan | self buildLocally: childPlan log: aLog ]).
	^ node
]

{ #category : #building }
ConformanceTreeBuilder class >> nodeFor: aPlan log: aLog [
	"A fresh node for aPlan, after logging its payload and the Process that builds it."
	ConformanceAllocationCase logEntry: (aPlan at: 1) in: aLog.
	ConformanceAllocationCase logEntry: Processor activeProcess in: aLog.
	^ ConformanceGraphNode payload: (aPlan at: 1)
]
