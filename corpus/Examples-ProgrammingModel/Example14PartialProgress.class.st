"Example 14 of spec §33.6: ordinary recursive-construction failure preserving partial progress
(§4.22.8, §4.21.8, §4.23.1–4.23.5, §11.6; ADR-018 C.4, C.7, F.4).

A recursive construction that installs every node as soon as it exists, instead of assembling
the children's results as TreeBuilder does (§4.22.11). The owner lends its builder one slot of a
holder node and a root lease; the builder allocates the root node under its lease,
installs it into the lent slot at once, and builds the children: it describes each child slot of
its own fresh root node as a temporary footprint (§4.23: allocation redelegation is not needed to
initialize an ancestor-created object) and lends slot i to callback i together with a descendant
lease, in one plan composed while it allocates:

	(1 to: plan children size)
		parallelDo: [ :i :authority | ... install child i into node's slot i ... ]
		under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest fromLease: growth named: #growth)

Each callback installs its node into its slot and then builds its own subtree locally, under its
lease. One of them — the builder of #b — fails after installing its node
and its first child: the collection delivers a CollectionFailure naming input position 2
(§11.6), which the root builder catches as any exception. Failure rolls nothing back (§4.22.8):
every lease returns and consolidates, the failed builder's surviving nodes included, and after
the outermost return the owner finds in its graph the nodes the successful builders installed
and the nodes the failed builder installed before it failed — #b with #b1, without #b2 and #b3.

The failing builder waits until its siblings have installed their nodes before it fails, so that
the example shows partial progress of both kinds whatever the schedule: a failure requests
cancellation of the unfinished siblings (§11.6), and a sibling cancelled before it installs
anything would leave its slot empty — ordinary too, but not what this example is about. See
docs/understand/programming-model/14-partial-progress.md.

The test is also the ordinary partial-progress leg of §4.22.11's required pattern (R-4.22.11-02,
linked by slice M6.0, ADR-020 R.2), whose transactional rollback is Example15TransactionalRollback."
Class {
	#name : #Example14PartialProgress,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #building }
Example14PartialProgress class >> failingPayload [
	"The payload whose builder fails after installing its node and its first child."
	^ #b
]

{ #category : #building }
Example14PartialProgress class >> buildRoot: plan into: holder allocating: growth log: log [
	"The root builder: allocate the root node under growth, install it into holder's slot 1 at
	once, then build its children in parallel; a failure of a child's builder is caught and its
	position and message logged (cells 1 and 2)."
	| node |
	node := growth allocateDuring: [ ExampleGraphNode payload: plan payload slots: plan children size ].
	holder childAt: 1 put: node.
	[ self buildChildrenOf: node plan: plan allocating: growth ]
		on: CollectionFailure
		do: [ :failure |
			log at: 1 put: failure positions.
			log at: 2 put: failure failures first messageText.
			failure return: node ].
	^ node
]

{ #category : #building }
Example14PartialProgress class >> buildChildrenOf: node plan: plan allocating: growth [
	"Lend child slot i of node — fresh storage of growth — to callback i as a temporary footprint
	(§4.23.4–4.23.5) with a descendant lease of its own (§4.22.3); each installs child i. The plan
	is composed under the selected lease, where every plan is made in the process's own region."
	| count slots done |
	count := plan children size.
	slots := growth temporaryDisjointRangesOf: node specifications: ((1 to: count) collect: [ :i | Array with: i with: 1 ]).
	done := SharedStorage size: count initial: false.
	growth allocateDuring: [
		(1 to: count)
			parallelDo: [ :i :authority |
				Example14PartialProgress
					install: (plan children at: i)
					into: node
					at: i
					allocating: (authority allocationNamed: #growth)
					done: done ]
			under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest fromLease: growth named: #growth) ]
]

{ #category : #building }
Example14PartialProgress class >> install: plan into: parent at: index allocating: growth done: done [
	"Allocate plan's node under growth, install it into parent's slot index (lent to this
	callback), then its children one by one, locally; record in done that it has. The failing
	payload's builder fails after its first child, once its siblings are done."
	| node |
	node := growth allocateDuring: [ ExampleGraphNode payload: plan payload slots: plan children size ].
	parent childAt: index put: node.
	plan children doWithIndex: [ :childPlan :i |
		node childAt: i put: (growth allocateDuring: [ ExampleGraphNode payload: childPlan payload slots: 0 ]).
		plan payload == self failingPayload ifTrue: [
			[ (1 to: done size) allSatisfy: [ :j | j = index or: [ done at: j ] ] ] whileFalse: [ Processor yield ].
			Error signal: 'the builder of #', plan payload, ' fails after installing its first child' ] ].
	done at: index put: true
]

{ #category : #examples }
Example14PartialProgress >> testAFailedBuilderLeavesWhatItInstalled [
	<conforms: 'E-33.6-14'>
	<conforms: 'R-4.22.11-02'>
	| region holder slot plan log leases |
	region := OwnedRegion create.
	holder := region allocateDuring: [ ExampleGraphNode payload: #holder slots: 1 ].
	slot := region registerRangeOf: holder from: 1 length: 1.
	plan := ExampleTreePlan payload: #root children: {
		ExampleTreePlan leaf: #a.
		ExampleTreePlan payload: #b children: { ExampleTreePlan leaf: #b1. ExampleTreePlan leaf: #b2. ExampleTreePlan leaf: #b3 }.
		ExampleTreePlan leaf: #c }.
	log := SharedStorage size: 2 initial: nil.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				Example14PartialProgress buildRoot: plan into: holder allocating: (authority allocationNamed: #growth) log: log.
				#built ]
			under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth).
		scope join ].
	"The collection named the failed builder's input position."
	self assert: #(2) asArray equals: (log at: 1).
	self assert: 'the builder of #b fails after installing its first child' equals: (log at: 2).
	"After the outermost return the owner finds every node that was installed: the successful
	builders' and the failed builder's own, #b with #b1 — nothing was rolled back."
	self assert: #(#holder #root #a #b #b1 #c) asArray equals: holder payloads.
	self assert: 3 equals: (holder childAt: 1) slotCount.
	self assert: (((holder childAt: 1) childAt: 2) childAt: 2) isNil.
	self assert: leases equals: (RuntimeDiagnostics ledgerCounts at: 11)
]
