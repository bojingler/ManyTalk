"Bounded allocation redelegation (spec §4.22, §4.21.4–4.21.9, §27.6.3; ADR-018 C.1–C.6, C.8; the
§34.3 bullets of 'Recursive allocation delegation' and two of 'Required illustrative outcome'): an
owner-issued allocation lease of finite depth d lets its holder issue descendant leases of depth at
most d - 1 (AllocationRequest fromLease:named:) to its own structured children; each lease has its
own fresh-storage footprint, siblings and ancestors are excluded from it, a returning lease
consolidates into its issuer's and only the outermost return gives the destination owner the
surviving graph back, without changing an object's identity or ownership.

- F-34.3-140, F-34.3-141: the depth bounds lease edges only — not allocations, recursion, graph
  depth, siblings or memory —, and the explicit local fallback of §4.22.12.5 keeps logical
  callback processes apart from the invoking process (ConformanceTreeBuilder).
- F-34.3-158, F-34.3-159, F-34.3-160, F-34.3-161: depth zero refuses redelegation; each level
  decreases the remaining depth; a lease never reaches a descendant, captured, as input or inside
  a request; a failed compound acceptance establishes no descendant authority.
- F-34.3-162, F-34.3-164, F-34.3-166, F-34.3-167: no access to ancestor or borrowed storage
  without a grant; consolidation keeps identity; results are consumed only after settlement;
  ordinary failure keeps valid partial mutations.
- Interleavings, one method per order: F-34.3-163 siblingReadsDescendantFreshNode, F-34.3-165
  ownerExcludedUntilOutermostReturn, F-34.3-170 cancelTreeWhileDescendantsHold; their scripts
  bind the runtime-internal #leaseReturned of one role's first return
  (checkpoint:for:occurrence:, ADR-018 I).
- F-34.3-171, F-34.3-172: one quota for the whole lease tree; whole-region grants and sealing keep
  excluding growth at every depth.

The builders run in class-side methods, so a child captures only the logs and the storage its plan
lends it. Skeletons of WS-D4 (round 1, ADR-018 N): every test skips until redelegation and
consolidation (WS-A8.2), quotas (WS-A8.3), temporary footprints (WS-A8.4), the grants they borrow
through (WS-A6) and plans in structured operations (WS-F3.6) land."
Class {
	#name : #ConformanceRedelegationTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #diagnostics }
ConformanceRedelegationTest class >> isProcess: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (the class-side form of
	isProcessNamed:waitingOn:, for a watcher task that cannot use the test case)."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #fixtures }
ConformanceRedelegationTest class >> chainOf: anInteger [
	"A chain of anInteger fresh nodes linked by recursive synchronous calls, in the caller's
	selected allocation domain."
	| node |
	anInteger = 0 ifTrue: [ ^ nil ].
	node := ConformanceGraphNode payload: anInteger.
	node link: (self chainOf: anInteger - 1).
	^ node
]

{ #category : #fixtures }
ConformanceRedelegationTest class >> lengthOf: aNode [
	"The number of nodes on the link chain from aNode."
	aNode isNil ifTrue: [ ^ 0 ].
	^ 1 + (self lengthOf: aNode link)
]

{ #category : #builders }
ConformanceRedelegationTest class >> exerciseDepthZero: growth log: aLog [
	"F-34.3-140's depth-0 holder: a thousand allocations, a chain built by 300 recursive calls,
	temporary footprints and twenty plain forks all work; only a descendant lease is refused."
	| nodes chain ranges sum refusal |
	nodes := growth allocateDuring: [ (1 to: 1000) collect: [ :i | ConformanceGraphNode payload: i ] ].
	chain := growth allocateDuring: [ self chainOf: 300 ].
	ranges := growth temporaryDisjointRangesOf: nodes specifications: #(#(1 500) #(501 500)).
	sum := TaskScope run: [ :scope |
		| results |
		results := scope forkAll: ((1 to: 20) collect: [ :i | [ i ] ]).
		scope join.
		results inject: 0 into: [ :total :each | total + each value ] ].
	refusal := TaskScope run: [ :scope |
		ConformanceAllocationCase faultOf: [
			scope fork: [ #deeper ] under: (AllocationRequest fromLease: growth named: #growth) ] ].
	ConformanceAllocationCase logEntry: nodes size in: aLog.
	ConformanceAllocationCase logEntry: (self lengthOf: chain) in: aLog.
	ConformanceAllocationCase logEntry: ranges size in: aLog.
	ConformanceAllocationCase logEntry: sum in: aLog.
	ConformanceAllocationCase logEntry: refusal in: aLog.
	ConformanceAllocationCase logEntry: growth remainingRedelegationDepth in: aLog.
	^ #exercised
]

{ #category : #builders }
ConformanceRedelegationTest class >> spawnSiblingsFrom: growth log: aLog [
	"F-34.3-140's depth-1 holder: twenty sibling descendant leases, twice, each of depth 0, and its
	own depth still 1 afterwards; a sibling asking for depth 1 is refused."
	| depths nodes refusal |
	depths := (1 to: 20)
		parallelCollect: [ :i :authority | (authority allocationNamed: #growth) remainingRedelegationDepth ]
		under: (AllocationRequest fromLease: growth named: #growth).
	nodes := (1 to: 20)
		parallelCollect: [ :i :authority | (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: i ] ]
		under: (AllocationRequest fromLease: growth named: #growth).
	refusal := ConformanceAllocationCase faultOf: [
		(1 to: 2)
			parallelDo: [ :i :authority | i ]
			under: (AllocationRequest fromLease: growth named: #growth redelegationDepth: 1) ].
	ConformanceAllocationCase logEntry: depths size in: aLog.
	ConformanceAllocationCase logEntry: (depths allSatisfy: [ :each | each = 0 ]) in: aLog.
	ConformanceAllocationCase logEntry: (nodes collect: [ :each | each payload ]) asArray = (1 to: 20) asArray in: aLog.
	ConformanceAllocationCase logEntry: growth remainingRedelegationDepth in: aLog.
	ConformanceAllocationCase logEntry: refusal in: aLog.
	^ #siblings
]

{ #category : #builders }
ConformanceRedelegationTest class >> refuseRedelegationFrom: growth log: aLog [
	"F-34.3-158's holder of a depth-0 lease: every redelegation is refused before acceptance and
	nothing else changes."
	| before |
	ConformanceAllocationCase logEntry: growth remainingRedelegationDepth in: aLog.
	before := RuntimeDiagnostics ledgerCounts at: 11.
	^ TaskScope run: [ :scope |
		| earlier |
		earlier := scope fork: [ #earlier ].
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope
					fork: [ ConformanceAllocationCase logEntry: #forkRan in: aLog ]
					under: (AllocationRequest fromLease: growth named: #growth) ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				#(1 2 3)
					parallelDo: [ :each | ConformanceAllocationCase logEntry: #callbackRan in: aLog ]
					under: (AllocationRequest fromLease: growth named: #growth) ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope
					fork: [ ConformanceAllocationCase logEntry: #forkRan in: aLog ]
					under: (AllocationRequest fromLease: growth named: #growth redelegationDepth: 0) ])
			in: aLog.
		ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
		scope join.
		ConformanceAllocationCase logEntry: earlier value in: aLog.
		ConformanceAllocationCase logEntry: growth isReturned in: aLog.
		ConformanceAllocationCase logEntry: growth remainingRedelegationDepth in: aLog.
		growth allocateDuring: [ ConformanceGraphNode payload: #stillAllocating ].
		ConformanceAllocationCase logEntry: #allocated in: aLog.
		#refused ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> descendFrom: growth log: aLog [
	"F-34.3-159: log growth's remaining depth and, while it is positive, descend one level — a
	child under AllocationRequest fromLease: growth named: #growth does the same with its own
	lease. Answers the depth."
	| depth |
	depth := growth remainingRedelegationDepth.
	ConformanceAllocationCase logEntry: depth in: aLog.
	depth > 0 ifTrue: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceRedelegationTest descendFrom: (authority allocationNamed: #growth) log: aLog ]
				under: (AllocationRequest fromLease: growth named: #growth).
			scope join ] ].
	^ depth
]

{ #category : #builders }
ConformanceRedelegationTest class >> explicitDepthsFrom: growth log: aLog [
	"F-34.3-159's explicit requests from a lease of depth 3: depth 1 is accepted, depth 3 is not."
	^ TaskScope run: [ :scope |
		| accepted |
		accepted := scope
			fork: [ :authority | (authority allocationNamed: #growth) remainingRedelegationDepth ]
			under: (AllocationRequest fromLease: growth named: #growth redelegationDepth: 1).
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope fork: [ #tooDeep ] under: (AllocationRequest fromLease: growth named: #growth redelegationDepth: 3) ])
			in: aLog.
		scope join.
		ConformanceAllocationCase logEntry: accepted value in: aLog.
		ConformanceAllocationCase logEntry: growth remainingRedelegationDepth in: aLog.
		#explicit ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> passLeaseFrom: growth log: aLog [
	"F-34.3-160's holder of depth 1 tries to hand its own lease to a descendant in every way a
	reference could travel; each is refused before acceptance, and the accepted descendant holds a
	lease of its own."
	| before request |
	before := RuntimeDiagnostics ledgerCounts at: 11.
	request := AllocationRequest fromLease: growth named: #growth.
	^ TaskScope run: [ :scope |
		| own |
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope
					fork: [ growth allocateDuring: [ ConformanceAllocationCase logEntry: #selectedACopy in: aLog ] ]
					under: request ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				(Array with: growth)
					parallelDo: [ :lease | lease allocateDuring: [ ConformanceAllocationCase logEntry: #selectedAnInput in: aLog ] ] ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope
					fork: [ TaskScope run: [ :inner | inner fork: [ #grandchild ] under: request. inner join ] ]
					under: (AllocationRequest fromLease: growth named: #growth) ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				(growth allocateDuring: [ ConformanceGraphNode payload: #holder ]) link: growth ])
			in: aLog.
		ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
		own := scope
			fork: [ :authority |
				| lease |
				lease := authority allocationNamed: #growth.
				lease allocateDuring: [ ConformanceGraphNode payload: #own ].
				lease remainingRedelegationDepth ]
			under: request.
		scope join.
		ConformanceAllocationCase logEntry: own value in: aLog.
		#passed ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> failCompoundFrom: growth log: aLog [
	"F-34.3-161's holder of depth 1 offers a slot of its fresh node with descendant requests: a
	plan with one request too deep, and one with a repeated name, establish nothing; without the
	faulty request the plan is accepted whole."
	| node slots before |
	node := growth allocateDuring: [ ConformanceGraphNode payload: #offered ].
	slots := growth temporarySlotsOf: node indices: #(1).
	before := RuntimeDiagnostics ledgerCounts at: 11.
	^ TaskScope run: [ :scope |
		| accepted |
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [
				scope
					fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: aLog ]
					under: (CapturePlan
						snapshotting: nil
						borrowing: { BorrowRequest exclusive: (slots at: 1) }
						allocating: {
							AllocationRequest fromLease: growth named: #left.
							AllocationRequest fromLease: growth named: #right redelegationDepth: 5 }) ])
			in: aLog.
		ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: #stillMine ]) in: aLog.
		ConformanceAllocationCase
			logEntry: ([ scope
					fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: aLog ]
					under: (CapturePlan
						snapshotting: nil
						borrowing: { BorrowRequest exclusive: (slots at: 1) }
						allocating: {
							AllocationRequest fromLease: growth named: #twice.
							AllocationRequest fromLease: growth named: #twice }).
				#accepted ] on: InvalidArgument do: [ :e | e return: #InvalidArgument ])
			in: aLog.
		ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
		accepted := scope
			fork: [ :authority |
				node payload: #lent.
				authority leases size ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: (slots at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #left }).
		scope join.
		ConformanceAllocationCase logEntry: accepted value in: aLog.
		ConformanceAllocationCase logEntry: node payload in: aLog.
		#compound ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> withholdAncestorStorageFrom: growth existing: anArray log: aLog [
	"F-34.3-162's builder, holding growth of depth 1 and an exclusive borrow of anArray's slot 1:
	it installs references to its own fresh node and to anArray in a holder node, lends only the
	holder's children and link slots (read-only) to a first descendant and its own node's payload
	slot to a second one."
	| own holder links payloads |
	own := growth allocateDuring: [ ConformanceGraphNode payload: #builder ].
	holder := growth allocateDuring: [ ConformanceGraphNode payload: #holder ].
	holder link: own.
	holder children: anArray.
	links := growth temporarySlotsOf: holder indices: #(2 3).
	payloads := growth temporarySlotsOf: own indices: #(1).
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| mine |
				mine := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #descendant ].
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ holder link payload ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ holder link payload: #taken ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ holder children at: 1 put: #taken ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ holder children at: 2 ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ holder payload ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ mine payload: #reached ]) in: aLog.
				#withheld ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest readOnly: (links at: 1). BorrowRequest readOnly: (links at: 2) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		scope join ].
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ own payload: #granted ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ own children ]) in: aLog.
				#granted ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: (payloads at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		scope join ].
	ConformanceAllocationCase logEntry: own payload in: aLog.
	^ #withheld
]

{ #category : #builders }
ConformanceRedelegationTest class >> lendInstalledNodeFrom: growth log: aLog [
	"F-34.3-163's builder of depth 1: a first descendant installs its fresh node in the holder's
	link slot it borrows, returns that borrow and holds; a second one, lent the slot read-only,
	reads the reference and faults on the node."
	| holder links |
	Processor activeProcess name: 'builder163'.
	holder := growth allocateDuring: [ ConformanceGraphNode payload: #holder ].
	links := growth temporarySlotsOf: holder indices: #(3).
	^ TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| mine |
				Processor activeProcess name: 'descendant163a'.
				mine := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #first ].
				holder link: mine.
				(authority leases detect: [ :each | each isKindOf: BorrowLease ]) return.
				Checkpoint reach: #firstHoldsItsNode.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ mine payload ]) in: aLog.
				#first ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: (links at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		Checkpoint reach: #lendToSibling.
		scope
			fork: [ :authority |
				| seen |
				Processor activeProcess name: 'descendant163b'.
				seen := holder link.
				ConformanceAllocationCase logEntry: seen notNil in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ seen payload ]) in: aLog.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ seen payload: #second ]) in: aLog.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [
						(authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #second ] ])
					in: aLog.
				Checkpoint reach: #siblingProbed.
				#second ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest readOnly: (links at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		scope join.
		ConformanceAllocationCase logEntry: holder link payload in: aLog.
		#lent ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> consolidateFrom: growth log: aLog [
	"F-34.3-164's builder of depth 1: a descendant installs a fresh node in the holder slot it
	borrows and answers it; after its return the builder reaches the same object."
	| holder links handed |
	holder := growth allocateDuring: [ ConformanceGraphNode payload: #holder ].
	links := growth temporarySlotsOf: holder indices: #(3).
	handed := TaskScope run: [ :scope |
		| descendant |
		descendant := scope
			fork: [ :authority |
				| own node |
				own := authority allocationNamed: #growth.
				node := own allocateDuring: [ ConformanceGraphNode payload: #descendant ].
				holder link: node.
				ConformanceAllocationCase logEntry: node identityHash in: aLog.
				ConformanceAllocationCase logEntry: own destination regionId in: aLog.
				node ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: (links at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		scope join.
		descendant value ].
	ConformanceAllocationCase logEntry: handed == holder link in: aLog.
	ConformanceAllocationCase logEntry: handed identityHash in: aLog.
	ConformanceAllocationCase logEntry: growth destination regionId in: aLog.
	ConformanceAllocationCase logEntry: handed payload in: aLog.
	handed payload: #consolidated.
	^ handed
]

{ #category : #builders }
ConformanceRedelegationTest class >> installConsolidatedNodeFrom: authority in: anArray log: aLog [
	"F-34.3-165's root, holding an exclusive borrow of anArray's slot 1 and a lease of depth 1: a
	descendant builds a node, the root installs it in the owner's slot, returns that borrow and
	holds while the owner looks."
	| growth node |
	Processor activeProcess name: 'root165'.
	growth := authority allocationNamed: #growth.
	node := TaskScope run: [ :scope |
		| descendant |
		descendant := scope
			fork: [ :inner |
				Processor activeProcess name: 'descendant165'.
				(inner allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #descendant ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		scope join.
		descendant value ].
	anArray at: 1 put: node.
	(authority leases detect: [ :each | each isKindOf: BorrowLease ]) return.
	Checkpoint reach: #releaseRoot.
	^ #installed
]

{ #category : #builders }
ConformanceRedelegationTest class >> consumeAfterSettlementFrom: growth flag: aFlag log: aLog [
	"F-34.3-166's builder of depth 1: a descendant's result is not observable before its scope
	has settled; once it is, the builder reaches it at once, as it reaches a collection's
	results."
	^ TaskScope run: [ :scope |
		| pending node nodes |
		pending := scope
			fork: [ :authority |
				| own |
				own := authority allocationNamed: #growth.
				[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
				own allocateDuring: [ ConformanceGraphNode payload: #late ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		ConformanceAllocationCase logEntry: ([ pending value. #early ] on: ScopeStateError do: [ :e | e return: #ScopeStateError ]) in: aLog.
		ConformanceAllocationCase logEntry: ([ pending outcome. #early ] on: ScopeStateError do: [ :e | e return: #ScopeStateError ]) in: aLog.
		aFlag at: 1 put: 1.
		scope join.
		Checkpoint reach: #parentConsumes.
		node := pending value.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: #consumed ]) in: aLog.
		ConformanceAllocationCase logEntry: pending outcome isSucceeded in: aLog.
		nodes := (1 to: 3)
			parallelCollect: [ :i :authority | (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: i ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		ConformanceAllocationCase logEntry: (nodes collect: [ :each | each payload ]) asArray = #(1 2 3) in: aLog.
		#consumed ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> failAfterInstallingFrom: growth log: aLog [
	"F-34.3-167's builder of depth 1: a descendant installs its fresh node in the holder slot it
	borrows and then fails; the builder catches the join failure and finds the node in place."
	| holder links |
	holder := growth allocateDuring: [ ConformanceGraphNode payload: #holder ].
	links := growth temporarySlotsOf: holder indices: #(3).
	TaskScope run: [ :scope |
		| failing |
		failing := scope
			fork: [ :authority |
				| node |
				node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #installedBeforeFailure ].
				holder link: node.
				Error signal: 'the descendant fails after installing its node' ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: (links at: 1) }
				allocating: { AllocationRequest fromLease: growth named: #growth }).
		ConformanceAllocationCase
			logEntry: ([ scope join. #joined ] on: ScopeFailure do: [ :e | e return: e failures size ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: ([ failing value. #value ] on: NoResult do: [ :e | e return: e isFailed ])
			in: aLog ].
	ConformanceAllocationCase logEntry: holder link payload in: aLog.
	holder link payload: #reachedByTheBuilder.
	^ holder link
]

{ #category : #builders }
ConformanceRedelegationTest class >> growTreeFrom: authority in: anArray log: aLog [
	"F-34.3-170's root (lease depth 2, an exclusive borrow of anArray's slot 1): install its fresh
	node for the owner, give that slot back, and grow a child, which grows a grandchild, each
	under fromLease: and lending its own node's link slot downwards."
	| growth node links |
	Processor activeProcess name: 'root170'.
	growth := authority allocationNamed: #growth.
	node := growth allocateDuring: [ ConformanceGraphNode payload: #root ].
	anArray at: 1 put: node.
	(authority leases detect: [ :each | each isKindOf: BorrowLease ]) return.
	links := growth temporarySlotsOf: node indices: #(3).
	^ [ TaskScope run: [ :scope |
			scope
				fork: [ :inner | ConformanceRedelegationTest growChildFrom: inner under: node ]
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusive: (links at: 1) }
					allocating: { AllocationRequest fromLease: growth named: #growth }).
			scope join ] ]
		ensure: [ Checkpoint reach: #rootCleanup ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> growChildFrom: authority under: aParentNode [
	"F-34.3-170's child (depth 1): install its fresh node in its parent's link slot and grow the
	grandchild."
	| growth node links |
	Processor activeProcess name: 'child170'.
	growth := authority allocationNamed: #growth.
	node := growth allocateDuring: [ ConformanceGraphNode payload: #child ].
	aParentNode link: node.
	links := growth temporarySlotsOf: node indices: #(3).
	^ [ TaskScope run: [ :scope |
			scope
				fork: [ :inner | ConformanceRedelegationTest growGrandchildFrom: inner under: node ]
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusive: (links at: 1) }
					allocating: { AllocationRequest fromLease: growth named: #growth }).
			scope join ] ]
		ensure: [ Checkpoint reach: #childCleanup ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> growGrandchildFrom: authority under: aParentNode [
	"F-34.3-170's grandchild (depth 0): install its fresh node and hold its leases until it is
	cancelled; its cleanup arrives at #grandchildCleanup, where the script holds it."
	| node |
	Processor activeProcess name: 'grandchild170'.
	node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #grandchild ].
	aParentNode link: node.
	^ [ Checkpoint reach: #grandchildHolding.
		[ true ] whileTrue: [ Processor yield ] ]
		ensure: [ Checkpoint reach: #grandchildCleanup ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> watchTreeLog: aLog [
	"F-34.3-170's watcher, an independent task: once the script holds the cancelled grandchild in
	its cleanup and the child and the root have parked in their joins, which accepted the
	cancellation and keep waiting (§10.7), no lease of the tree has returned; after the
	grandchild's first lease return fewer leases are live. A runtime that let an ancestor settle
	first never parks it here, and the test times out."
	| before |
	Processor activeProcess name: 'watcher170'.
	Checkpoint await: #grandchildHolding.
	before := RuntimeDiagnostics ledgerCounts at: 11.
	[ (self isProcess: 'grandchild170' waitingOn: #checkpoint)
		and: [ (self isProcess: 'child170' waitingOn: #scope)
		and: [ self isProcess: 'root170' waitingOn: #scope ] ] ] whileFalse: [ Processor yield ].
	ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
	ConformanceAllocationCase
		logEntry: ((self isProcess: 'child170' waitingOn: #scope) and: [ self isProcess: 'root170' waitingOn: #scope ])
		in: aLog.
	Checkpoint reach: #watcherChecked.
	Checkpoint reach: #watcherSawReturn.
	ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) < before in: aLog.
	^ #watched
]

{ #category : #builders }
ConformanceRedelegationTest class >> shareQuotaFrom: growth log: aLog [
	"F-34.3-171's holder of a quoted lease of depth 1: two descendants, one after the other,
	allocate 600 words each against the one quota of 1000; the holder's own allocations charge
	the same counter."
	| first second |
	first := TaskScope run: [ :scope |
		| spender |
		spender := scope
			fork: [ :authority |
				ConformanceAllocationCase faultOf: [ (authority allocationNamed: #growth) allocateDuring: [ Array new: 600 ] ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		scope join.
		spender value ].
	second := TaskScope run: [ :scope |
		| spender |
		spender := scope
			fork: [ :authority |
				ConformanceAllocationCase faultOf: [ (authority allocationNamed: #growth) allocateDuring: [ Array new: 600 ] ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		scope join.
		spender value ].
	ConformanceAllocationCase logEntry: first in: aLog.
	ConformanceAllocationCase logEntry: second in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth allocateDuring: [ Array new: 600 ] ]) in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth allocateDuring: [ Array new: 100 ] ]) in: aLog.
	^ #shared
]

{ #category : #builders }
ConformanceRedelegationTest class >> holdTreeFrom: growth flag: aFlag log: aLog [
	"F-34.3-172's holder of depth 1: a descendant allocates under its own lease and holds it until
	aFlag reaches 2."
	^ TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				(authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #descendant ].
				ConformanceAllocationCase logEntry: #treeHolding in: aLog.
				[ (aFlag at: 1) < 2 ] whileTrue: [ Processor yield ].
				#released ]
			under: (AllocationRequest fromLease: growth named: #growth).
		scope join.
		#held ]
]

{ #category : #support }
ConformanceRedelegationTest >> positionsOf: aSymbol in: aTrace [
	"The indices at which aTrace, a checkpoint trace, holds aSymbol."
	^ ((1 to: aTrace size) select: [ :i | (aTrace at: i) == aSymbol ]) asArray
]

{ #category : #tests }
ConformanceRedelegationTest >> testDepthZeroLeaseStillAllocatesRecursesAndForks [
	<conforms: 'F-34.3-140'>
	| region log |
	"§34.3 'finite allocation depth not being mistaken for a memory or child-count quota';
	§4.22.12.1: the depth bounds allocation-lease delegation edges below the accepted lease, not
	recursive synchronous calls, object-graph depth, the number of allocations, sibling count or
	memory, and a depth-zero lease still allocates, uses its fresh storage, establishes temporary
	footprints and computes locally (ADR-018 C.5). A child holding a depth-0 lease allocates a
	thousand nodes, links a chain of 300 by 300 recursive calls, describes two ranges of its node
	Array and forks twenty plain children, whose results add up; only a descendant lease is
	refused (AllocationDelegationDepthExceeded), and its depth is still 0."
	self skip: 'needs WS-A8.2, WS-A8.4 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest exerciseDepthZero: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #(1000 300 2 210 #AllocationDelegationDepthExceeded 0) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testSiblingDescendantsLeaveTheRemainingDepthUnchanged [
	<conforms: 'F-34.3-140'>
	| region log |
	"§34.3 'finite allocation depth not being mistaken for a memory or child-count quota';
	§4.22.12.1: the depth does not bound sibling count; §4.22.12.3: the depth does not decrease
	because siblings are created, each descendant receiving its own permitted depth (ADR-018 B.7:
	one descendant lease per invocation; C.5). A child holding a lease of depth 1 runs twenty
	callbacks under fromLease:, each seeing depth 0, then twenty more that each allocate a node it
	receives back; its own depth is still 1, and a sibling asking for depth 1 is refused."
	self skip: 'needs WS-A8.2, WS-F3.3 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest spawnSiblingsFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join ].
	self assert: #(20 true true 1 #AllocationDelegationDepthExceeded) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testParallelBranchRunsInDistinctCallbackProcesses [
	<conforms: 'F-34.3-141'>
	| region log root entries processOf |
	"§34.3 'explicit local fallback preserving the distinction from logical parallel callbacks';
	§4.22.12.5: the fallback is an application branch on remainingRedelegationDepth, taken before
	the alternative operation's acceptance; §4.22.12.6: the parallel branch creates distinct
	logical callback processes, the local one runs in the invoking process, and a scheduler
	running callbacks on one worker is not the fallback (§11.1; ADR-018 F.3). ConformanceTreeBuilder
	builds a root with two children of one leaf each under a lease of depth 1: the children are
	built in parallel callbacks with descendant leases of depth 0, so their leaves are built
	locally. The root's builder, the two callbacks and the owner are four distinct processes; each
	leaf is built in its parent's callback process; the owner receives the whole tree."
	self skip: 'needs WS-A8.2, WS-F3.3 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	root := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority |
				ConformanceTreeBuilder
					build: #(#root #(#(#left #(#(#leftLeaf #()))) #(#right #(#(#rightLeaf #())))))
					allocating: (authority allocationNamed: #growth)
					log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join.
		builder value ].
	entries := self entriesOf: log.
	processOf := [ :payload | entries at: (entries indexOf: payload) + 1 ].
	self deny: (processOf value: #root) == Processor activeProcess.
	self deny: (processOf value: #left) == (processOf value: #root).
	self deny: (processOf value: #right) == (processOf value: #root).
	self deny: (processOf value: #left) == (processOf value: #right).
	self assert: (processOf value: #leftLeaf) == (processOf value: #left).
	self assert: (processOf value: #rightLeaf) == (processOf value: #right).
	self assert: #(#left #right) equals: (root children collect: [ :each | each payload ]) asArray.
	self assert: #leftLeaf equals: ((root childAt: 1) childAt: 1) payload.
	self assert: #rightLeaf equals: ((root childAt: 2) childAt: 1) payload
]

{ #category : #tests }
ConformanceRedelegationTest >> testLocalBranchRunsInTheInvokingProcess [
	<conforms: 'F-34.3-141'>
	| region log root entries processes |
	"§34.3 'explicit local fallback preserving the distinction from logical parallel callbacks';
	§4.22.12.5: with remainingRedelegationDepth 0 the builder takes the ordinary synchronous
	branch, which creates no structured child and inherits the caller's selected allocation
	domain; §4.22.12.6: it runs in the invoking logical process. Under a lease of depth 0 every
	node of the same tree is built by the root builder's own process, not the owner's, and the
	owner receives the tree once the lease has returned."
	self skip: 'needs WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	root := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority |
				ConformanceTreeBuilder
					build: #(#root #(#(#left #(#(#leftLeaf #()))) #(#right #(#(#rightLeaf #())))))
					allocating: (authority allocationNamed: #growth)
					log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		builder value ].
	entries := self entriesOf: log.
	processes := (1 to: entries size // 2) collect: [ :i | entries at: 2 * i ].
	self assert: 5 equals: processes size.
	self assert: (processes allSatisfy: [ :each | each == processes first ]).
	self deny: processes first == Processor activeProcess.
	self assert: #(#root #left #leftLeaf #right #rightLeaf) equals: ((1 to: entries size // 2) collect: [ :i | entries at: 2 * i - 1 ]) asArray.
	self assert: #(#left #right) equals: (root children collect: [ :each | each payload ]) asArray
]

{ #category : #tests }
ConformanceRedelegationTest >> testDepthZeroLeaseRejectsRedelegation [
	<conforms: 'F-34.3-158'>
	| region log |
	"§34.3 'depth-zero leases rejecting redelegation'; §4.21.4: a lease of depth zero is
	nondelegable; §4.22.12.4: a request beyond the accepted depth signals the distinguishable
	AllocationDelegationDepthExceeded — not memory exhaustion — before any child or lease of the
	failed operation is accepted, without invalidating the issuer's lease, undoing prior effects
	or cancelling unrelated children (ADR-018 C.1). A child holding a depth-0 lease (into:named:'s
	default) asks for a descendant lease for a fork, for every invocation of a collection, and
	explicitly with depth 0: each request is refused, no block or callback runs and the live
	leases are as before; a plain child forked earlier runs to its end, and the lease, unreturned
	and still of depth 0, keeps allocating."
	self skip: 'needs WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest refuseRedelegationFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(0 #AllocationDelegationDepthExceeded #AllocationDelegationDepthExceeded #AllocationDelegationDepthExceeded true #earlier false 0 #allocated)
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testEachDescendantLeaseDecreasesTheRemainingDepth [
	<conforms: 'F-34.3-159'>
	| region log |
	"§34.3 'descendant leases decreasing the remaining depth'; §4.22.2: a lease of remaining depth
	d > 0 issues descendant requests of depth at most d - 1; §4.22.3: d - 1 by default;
	§4.22.12.3: remainingRedelegationDepth answers the accepted remaining depth to its holder
	(ADR-018 C.1, C.5). Under a root lease of depth 3 each level forks one child under
	fromLease:named: until the depth is spent: the holders see 3, 2, 1 and 0. Under a second root
	lease of depth 3 an explicit request of depth 1 is accepted with depth 1, one of depth 3 is
	refused with AllocationDelegationDepthExceeded, and the root still sees 3."
	self skip: 'needs WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest descendFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 3).
		scope join ].
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest explicitDepthsFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 3).
		scope join ].
	self assert: #(3 2 1 0 #AllocationDelegationDepthExceeded 1 3) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testCopiedSourceLeasesStayUnusableByDescendants [
	<conforms: 'F-34.3-160'>
	| region log |
	"§34.3 'copied source leases remaining unusable by descendants'; §4.21.4: retaining or copying
	the ancestor's lease never permits a descendant to select it; §4.22.3: only the issuing
	lease's designated execution may redelegate through it; §7.5 and §6.8.7: a lease is usable
	only by its designated execution; §4.21.7: no owner-bound capability disguised as data (ADR-018
	A.2 holder-bound handles, B.4 step 5, C.2). A child holding a lease of depth 1 tries to pass the
	lease itself to a descendant — captured by the fork block, as the input of a collection,
	inside a fromLease: request captured by a block — and to store it in its fresh node: each is
	refused with BoundaryViolation before acceptance or before the store, no block runs and the
	live leases are as before; the request used by its creator is accepted, and the descendant
	allocates under a lease of its own, of depth 0."
	self skip: 'needs WS-A8.1, WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest passLeaseFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join ].
	self
		assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation #BoundaryViolation true 0)
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testFailedCompoundAcceptanceEstablishesNoDescendantAuthority [
	<conforms: 'F-34.3-161'>
	| region log |
	"§34.3 'compound acceptance failure establishing no partial descendant authority'; §4.22.4:
	descendant leases are accepted atomically with every other grant of the plan, and a failure
	before acceptance establishes no descendant lease and no child; §4.15.3, §4.21.3 (ADR-018 B.3,
	C.1: names are unique within a plan). A child holding a lease of depth 1 offers a temporary
	slot of its fresh node with two descendant requests, one asking for depth 5:
	AllocationDelegationDepthExceeded, the block does not run, no lease is established and the
	child still writes the slot it offered; with two requests of one name the plan is
	InvalidArgument, with the same absence of effect; without the faulty request the plan is
	accepted whole and the descendant holds two leases, its borrow and its allocation lease."
	self skip: 'needs WS-A8.2, WS-A8.4, WS-A6.1 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest failCompoundFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join ].
	self
		assert: #(#AllocationDelegationDepthExceeded true #ok #InvalidArgument true 2 #lent)
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testDescendantsReachNoAncestorStorageWithoutAGrant [
	<conforms: 'F-34.3-162'>
	| region existing range log |
	"§34.3 'descendants receiving no access to ancestor fresh storage without a separate grant';
	§4.22.5: redelegation gives a descendant no access to pre-existing region members, the issuing
	execution's fresh allocations or existing borrowed storage — that takes a separate borrow;
	§4.21.7: reading an installed reference does not authorize its referent (ADR-018 B.4 steps
	2-4, B.8: a borrow is not delegated by default). The owner lends a child one slot of an Array
	of its region with a lease of depth 1. The child installs, in a holder node of its fresh
	storage, references to a fresh node of its own and to the owner's Array, and lends only the
	holder's children and link slots, read-only, to a descendant with a lease of its own: the
	descendant reads both references but faults on the child's node (read and write), on the
	Array's slot 1 (the child's borrow) and slot 2 (a pre-existing member) and on the holder's
	payload, and reaches its own fresh node. A second descendant, lent the child node's payload
	slot, writes it and still faults on the node's other slots; the child then reads what it wrote."
	self skip: 'needs WS-A8.2, WS-A8.4, WS-A6.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	existing := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: existing from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest withholdAncestorStorageFrom: (authority allocationNamed: #growth) existing: existing log: log ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: range }
				allocating: { AllocationRequest into: region named: #growth redelegationDepth: 1 }).
		scope join ].
	self
		assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError #OwnershipError #ok #ok #OwnershipError #granted)
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testSiblingReadsDescendantFreshNode [
	<conforms: 'F-34.3-163'>
	| region log script |
	"§34.3 'siblings remaining excluded from one another's fresh footprints'; §4.22.5: allocations
	through a descendant lease are accessible only under its fresh-storage grant, not to siblings
	sharing its owner or ancestor lease; §4.21.5, §4.21.7 (ADR-018 B.4 step 2, C.1: distinct fresh
	subdivisions). Order siblingReadsDescendantFreshNode: a builder of depth 1 lends the link slot of
	a holder node to a first descendant, which installs its fresh node there, returns that borrow
	explicitly (its first #leaseReturned) and holds its allocation lease. Only then does the
	builder lend the slot read-only to a second descendant: it reads the installed reference, faults
	on the node (read and write) and allocates under its own lease. Released, the first descendant
	reaches its node; after both returned, the builder reaches the consolidated node."
	self skip: 'needs WS-A8.2, WS-A8.4, WS-A6.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	script := ScheduleScript named: #siblingReadsDescendantFreshNode.
	script checkpoint: #leaseReturned for: 'descendant163a' occurrence: 1.
	script checkpoint: #lendToSibling for: 'builder163'.
	script checkpoint: #siblingProbed for: 'descendant163b'.
	script checkpoint: #firstHoldsItsNode for: 'descendant163a'.
	script order: #leaseReturned before: #lendToSibling.
	script order: #siblingProbed before: #firstHoldsItsNode.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceRedelegationTest lendInstalledNodeFrom: (authority allocationNamed: #growth) log: log ]
				under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
			scope join ] ].
	self assert: #(true #OwnershipError #OwnershipError #ok #ok #first) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testDescendantReturnConsolidatesWithoutChangingIdentity [
	<conforms: 'F-34.3-164'>
	| region log result entries |
	"§34.3 'descendant return consolidating authority without changing ownership or identity';
	§4.22.6: a returning descendant lease consolidates authority over its surviving fresh
	allocations into the live issuing lease, without changing ownership, region membership or
	identity; §4.21.9 (ADR-018 C.4: the fresh subdivision already hangs under the issuer's, nothing
	is relabelled). A descendant of a builder of depth 1 installs a fresh node in the builder's
	holder slot it borrows and answers it. After its return the builder holds the very same object
	— the answered result is the installed reference, its identity hash unchanged, the destination
	region the same — and reads and writes it; after the builder's own return the owner reaches it
	with the same identity hash and the contents both wrote."
	self skip: 'needs WS-A8.2, WS-A8.4 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	result := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | ConformanceRedelegationTest consolidateFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join.
		builder value ].
	entries := self entriesOf: log.
	self assert: 6 equals: entries size.
	self assert: (entries at: 3).
	self assert: (entries at: 1) equals: (entries at: 4).
	self assert: (entries at: 1) equals: result identityHash.
	self assert: region descriptor regionId equals: (entries at: 2).
	self assert: region descriptor regionId equals: (entries at: 5).
	self assert: #descendant equals: (entries at: 6).
	self assert: #consolidated equals: result payload.
	result payload: #owner.
	self assert: #owner equals: result payload
]

{ #category : #tests }
ConformanceRedelegationTest >> testOwnerExcludedUntilOutermostReturn [
	<conforms: 'F-34.3-165'>
	| region existing range log script |
	"§34.3 'the destination owner remaining excluded until outermost return'; §4.22.6: the
	destination owner stays excluded wherever a surviving ancestor grant excludes it, and only the
	outermost return restores its access to the whole surviving footprint (ADR-018 C.4). Order
	ownerExcludedUntilOutermostReturn: the owner lends a root child one slot of its Array with a
	lease of depth 1; a descendant builds a node, which consolidates into the root's lease when it
	returns; the root installs it in the owner's slot and returns that borrow (its first
	#leaseReturned). The owner then reads the slot — its own again — but faults on the node, read
	and write, while the root still holds; released, the root returns its lease with its
	settlement, and the owner reaches the node."
	self skip: 'needs WS-A8.2, WS-A6.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	existing := region allocateDuring: [ Array new: 1 ].
	range := region registerRangeOf: existing from: 1 length: 1.
	log := self newLog.
	script := ScheduleScript named: #ownerExcludedUntilOutermostReturn.
	script checkpoint: #leaseReturned for: 'root165' occurrence: 1.
	script thread: 'owner165' sequence: #(#ownerProbes #ownerProbed).
	script checkpoint: #releaseRoot for: 'root165'.
	script order: #leaseReturned before: #ownerProbes.
	script order: #ownerProbed before: #releaseRoot.
	Processor activeProcess name: 'owner165'.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceRedelegationTest installConsolidatedNodeFrom: authority in: existing log: log ]
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusive: range }
					allocating: { AllocationRequest into: region named: #growth redelegationDepth: 1 }).
			Checkpoint reach: #ownerProbes.
			self log: (self class faultOf: [ (existing at: 1) payload ]) in: log.
			self log: (self class faultOf: [ (existing at: 1) payload: #owner ]) in: log.
			Checkpoint reach: #ownerProbed.
			scope join ].
		self log: (existing at: 1) payload in: log.
		(existing at: 1) payload: #owner.
		self log: (existing at: 1) payload in: log ].
	self assert: #(#OwnershipError #OwnershipError #descendant #owner) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testParentConsumesResultsOnlyAfterSettlement [
	<conforms: 'F-34.3-166'>
	| region log flag trace |
	"§34.3 'parent result consumption waiting for settlement and outcome establishment'; §4.22.7:
	result delivery must not precede the required authority transition, and result handles do not
	extend a lease's lifetime; §10.3, §11.4 (ADR-018 C.4, D.3: authority returns before the outcome
	becomes visible; E.7: value before settlement is ScopeStateError). A builder of depth 1 forks a
	descendant that waits on a flag: its ScopedResult answers ScopeStateError for value and outcome
	while it runs. Released and joined, the descendant's lease has returned (#leaseReturned passes
	before the builder's #parentConsumes) and the builder writes the answered node at once, the
	outcome succeeded; the nodes of a parallelCollect: under fromLease: are reachable as soon as
	it answers."
	self skip: 'needs WS-A8.2, WS-F3.3 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest consumeAfterSettlementFrom: (authority allocationNamed: #growth) flag: flag log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join ].
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: #(#ScopeStateError #ScopeStateError #ok true true) equals: (self entriesOf: log).
	self assert: (trace includes: #leaseReturned).
	self assert: (trace includes: #parentConsumes).
	self assert: (trace indexOf: #leaseReturned) < (trace indexOf: #parentConsumes)
]

{ #category : #tests }
ConformanceRedelegationTest >> testDescendantFailurePreservesItsInstalledNode [
	<conforms: 'F-34.3-167'>
	| region log result |
	"§34.3 'ordinary descendant failure preserving valid partial mutations'; §4.22.8: ordinary
	failure rolls back no descendant allocation or valid mutation, and a failed descendant's
	surviving allocations still consolidate; §4.21.8 (ADR-018 C.3, C.4). A descendant of a builder
	of depth 1 installs a fresh node in the holder slot it borrows and then signals an Error. The
	builder's join signals a ScopeFailure with one child failure, which it catches, and the
	descendant's ScopedResult signals NoResult (failed); the installed node is still in the slot,
	readable and writable by the builder once consolidated, and reaches the owner with its
	contents."
	self skip: 'needs WS-A8.2, WS-A8.4 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	result := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | ConformanceRedelegationTest failAfterInstallingFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		scope join.
		builder value ].
	self assert: #(1 true #installedBeforeFailure) equals: (self entriesOf: log).
	self assert: #reachedByTheBuilder equals: result payload
]

{ #category : #tests }
ConformanceRedelegationTest >> testCancelTreeWhileDescendantsHold [
	<conforms: 'F-34.3-170'>
	| region existing range log script |
	"§34.3 'cancellation settling the entire lease tree before restoring owner access'; §4.22.8:
	cancellation does not immediately restore ancestor or owner access, settlement and return stay
	mandatory, and an ancestor cannot finish returning while a descendant can still allocate,
	redelegate or access; §4.22.6: returns follow the lease tree from the descendants toward the
	owner; §10.5, §10.8 (ADR-018 B.6, C.4, D.3, E.4-E.6). Order cancelTreeWhileDescendantsHold: the
	owner lends a root child one slot of its Array with a lease of depth 2; the root installs its
	node there and returns that borrow, then grows a child, which grows a grandchild, each under
	fromLease: and linking its node into its parent's. The owner finds the root's node faulting and
	its body fails: the scope cancels the root and the cancellation travels down; the script holds
	the grandchild in its cleanup while a watcher sees no lease returned and the child and the root
	waiting in their joins. Released, the grandchild returns first (the watcher's bound
	#leaseReturned), then the child, then the root — their cleanups and #leaseReturned passes
	interleave in that order in the trace —; the owner's ScopeFailure carries its own error and no
	child failure, and only then does it reach the root, child and grandchild nodes."
	self skip: 'needs WS-A8.2, WS-A8.4, WS-A6.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	existing := region allocateDuring: [ Array new: 1 ].
	range := region registerRangeOf: existing from: 1 length: 1.
	log := self newLog.
	script := ScheduleScript named: #cancelTreeWhileDescendantsHold.
	script checkpoint: #grandchildCleanup for: 'grandchild170'.
	script thread: 'watcher170' sequence: #(#watcherChecked #watcherSawReturn).
	script checkpoint: #leaseReturned for: 'grandchild170' occurrence: 1.
	script order: #watcherChecked before: #grandchildCleanup.
	script order: #grandchildCleanup before: #leaseReturned.
	script order: #leaseReturned before: #watcherSawReturn.
	self runSchedule: script during: [
		| watcher failure trace returns fails grandchild child root owner |
		watcher := Task execute: [ ConformanceRedelegationTest watchTreeLog: log ].
		failure := [ TaskScope run: [ :scope |
				scope
					fork: [ :authority | ConformanceRedelegationTest growTreeFrom: authority in: existing log: log ]
					under: (CapturePlan
						snapshotting: nil
						borrowing: { BorrowRequest exclusive: range }
						allocating: { AllocationRequest into: region named: #growth redelegationDepth: 2 }).
				Checkpoint await: #grandchildHolding.
				self log: (self class faultOf: [ (existing at: 1) payload ]) in: log.
				Checkpoint reach: #ownerFails.
				Error signal: 'the owner gives up' ] ]
			on: ScopeFailure
			do: [ :e | e return: e ].
		self assert: #watched equals: watcher observation value.
		Checkpoint reach: #ownerAccess.
		trace := RuntimeDiagnostics checkpointTrace.
		self assert: 'the owner gives up' equals: failure cause messageText.
		self assert: failure failures isEmpty.
		returns := self positionsOf: #leaseReturned in: trace.
		fails := trace indexOf: #ownerFails.
		grandchild := trace indexOf: #grandchildCleanup.
		child := trace indexOf: #childCleanup.
		root := trace indexOf: #rootCleanup.
		owner := trace indexOf: #ownerAccess.
		self assert: (fails < grandchild and: [ grandchild < child and: [ child < root and: [ root < owner ] ] ]).
		self assert: (returns noneSatisfy: [ :i | i > fails and: [ i < grandchild ] ]).
		self assert: (returns anySatisfy: [ :i | i > grandchild and: [ i < child ] ]).
		self assert: (returns anySatisfy: [ :i | i > child and: [ i < root ] ]).
		self assert: (returns anySatisfy: [ :i | i > root and: [ i < owner ] ]).
		self log: (existing at: 1) payload in: log.
		self log: (existing at: 1) link payload in: log.
		self log: (existing at: 1) link link payload in: log ].
	self assert: #(#OwnershipError true true true #root #child #grandchild) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testQuotaIsSharedByTheWholeLeaseTree [
	<conforms: 'F-34.3-171'>
	| region log |
	"§34.3 'quota accounting not being multiplied by redelegation'; §4.22.2: a selected resource
	limit follows its aggregate accounting protocol and redelegation must not multiply an
	ancestor's quota by copying it to each descendant; §27.6.3 (ADR-018 C.6: withQuota: on the
	owner's request, one counter in the root lease, exhaustion a catchable ResourceExhausted). The
	owner grants a child a lease of depth 1 with a quota of 1000 words. A first descendant
	allocates an Array of 600 slots; a second one, asking for as much, is refused with
	ResourceExhausted and survives it, as does the holder's own request of 600; a request of 100
	still fits, so a refused allocation charged nothing."
	self skip: 'needs WS-A8.3, WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest shareQuotaFrom: (authority allocationNamed: #growth) log: log ]
			under: ((AllocationRequest into: region named: #growth redelegationDepth: 1) withQuota: 1000).
		scope join ].
	self assert: #(#ok #ResourceExhausted #ResourceExhausted #ok) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testWholeRegionGrantsExcludeLeasesAtEveryDepth [
	<conforms: 'F-34.3-172'>
	| region whole log flag grow |
	"§34.3 'whole-region grants and sealing restrictions remaining effective'; §4.22.10:
	redelegation cannot evade an incompatible whole-region grant; §4.21.6: a read-only grant whose
	contract prohibits membership growth cannot coexist with it (ADR-018 B.3, C.1). While a child
	holds a read-only borrow of the region's whole footprint, a fork with a lease into the region,
	of depth 1, is refused with BorrowConflict and its block never runs. Once that borrow has
	returned the lease is accepted and its holder's descendant allocates under a descendant lease;
	while that tree holds, read-only and exclusive borrows of the whole region are refused with
	BorrowConflict; after the tree has returned a read-only borrow is accepted."
	self skip: 'needs WS-A8.2, WS-A6.1 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	whole := region control wholeRegionFootprint.
	log := self newLog.
	flag := self newFlag.
	grow := AllocationRequest into: region named: #growth redelegationDepth: 1.
	TaskScope run: [ :scope |
		scope
			fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #read ]
			under: (BorrowRequest readOnly: whole).
		self log: (self class faultOf: [ scope fork: [ ConformanceAllocationCase logEntry: #grew in: log ] under: grow ]) in: log.
		flag at: 1 put: 1.
		scope join ].
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest holdTreeFrom: (authority allocationNamed: #growth) flag: flag log: log ]
			under: grow.
		self waitUntil: [ (self entriesOf: log) includes: #treeHolding ].
		self log: (self class faultOf: [ scope fork: [ ConformanceAllocationCase logEntry: #read in: log ] under: (BorrowRequest readOnly: whole) ]) in: log.
		self log: (self class faultOf: [ scope fork: [ ConformanceAllocationCase logEntry: #read in: log ] under: (BorrowRequest exclusive: whole) ]) in: log.
		flag at: 1 put: 2.
		scope join ].
	TaskScope run: [ :scope |
		scope fork: [ ConformanceAllocationCase logEntry: #readAfterwards in: log ] under: (BorrowRequest readOnly: whole).
		scope join ].
	self assert: #(#BorrowConflict #treeHolding #BorrowConflict #BorrowConflict #readAfterwards) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testSealingAndLeasesExcludeEachOther [
	<conforms: 'F-34.3-172'>
	| region sealed unit log flag |
	"§34.3 'whole-region grants and sealing restrictions remaining effective'; §4.22.10: no
	redelegation allocates into a sealed region or defines a transfer unit; §4.21.2: the
	destination must be unsealed; §4.17.1 (ADR-018 C.1, C.8: TransferUnit define: fails with
	BorrowConflict while an allocation lease covers the storage). An allocation request into a
	region sealed by a transfer unit is refused at acceptance (RegionSealed) and no child runs, and
	the owner's own allocation into it is refused at selection. While a lease tree of depth 1 holds
	the other region, sealing it is refused with BorrowConflict; once the tree has returned the
	region seals."
	self skip: 'needs WS-A8.1, WS-A8.2 and WS-F3.6 (ADR-018 N)'.
	region := OwnedRegion create.
	sealed := OwnedRegion create.
	unit := TransferUnit define: sealed.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		self log: ([ scope
				fork: [ ConformanceAllocationCase logEntry: #grewSealed in: log ]
				under: (AllocationRequest into: sealed named: #growth).
			#accepted ] on: RegionSealed do: [ :e | e return: #RegionSealed ]) in: log.
		self log: ([ sealed allocateDuring: [ Array new: 1 ]. #allocated ] on: RegionSealed do: [ :e | e return: #RegionSealed ]) in: log.
		scope
			fork: [ :authority | ConformanceRedelegationTest holdTreeFrom: (authority allocationNamed: #growth) flag: flag log: log ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: 1).
		self waitUntil: [ (self entriesOf: log) includes: #treeHolding ].
		self log: (self class faultOf: [ TransferUnit define: region ]) in: log.
		flag at: 1 put: 2.
		scope join ].
	self log: (self class faultOf: [ TransferUnit define: region ]) in: log.
	self assert: #(#RegionSealed #RegionSealed #treeHolding #BorrowConflict #ok) equals: (self entriesOf: log).
	self assert: region isSealed.
	unit unseal.
	self deny: sealed isSealed
]
